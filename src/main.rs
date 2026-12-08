#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod controls;
mod build;
mod crash;
mod hardware;
mod i18n;
mod install;
mod ini;
mod launch;
mod options;
mod paths;
mod procs;
mod recommend;
mod releases;
mod settings;
mod source;
mod stores;
mod update;

use serde::Serialize;
use i18n::{tr, trf};
use settings::{AllSettings, Change};
use source::{Git, Source, SystemGit};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Mutex, OnceLock};
use tauri::{AppHandle, Emitter};

/// True while a job (an install or a build) or a restore runs: one at a time.
static UPDATING: AtomicBool = AtomicBool::new(false);

/// Keys the options.ini migration moved since the launcher started.
static MIGRATED: Mutex<Vec<String>> = Mutex::new(Vec::new());

/// Why the last options.ini migration failed; None after one that did not fail.
static MIGRATION_ERROR: Mutex<Option<String>> = Mutex::new(None);

/// The larp folder: `LARP_LAUNCHER_DIR` if set, else launcher.json's, else the default.
fn larp_dir(state: &paths::LauncherState) -> PathBuf {
    paths::larp_dir_override().unwrap_or_else(|| {
        state
            .larp_dir
            .as_deref()
            .map(PathBuf::from)
            .unwrap_or_else(paths::default_larp_dir)
    })
}

/// The larp folder and the language for messages, from launcher.json.
fn current() -> (PathBuf, String) {
    let st = paths::load_state();
    (larp_dir(&st), st.lang().to_string())
}

/// The language for messages, from launcher.json.
fn lang() -> String {
    paths::load_state().lang().to_string()
}

/// Runs blocking work off the async runtime.
async fn blocking<T: Send + 'static>(f: impl FnOnce() -> T + Send + 'static) -> Result<T, String> {
    tauri::async_runtime::spawn_blocking(f)
        .await
        .map_err(|e| trf(&lang(), "err.internal", &[("e", &e.to_string())]))
}

#[derive(Serialize)]
struct StateInfo {
    larp_dir: String,
    /// None until the UI has picked a language.
    lang: Option<String>,
    build: String,
    running: bool,
    updating: bool,
}

#[tauri::command]
async fn get_state() -> Result<StateInfo, String> {
    blocking(|| {
        let st = paths::load_state();
        let dir = larp_dir(&st);
        StateInfo {
            build: procs::current_build(&dir),
            larp_dir: dir.to_string_lossy().into_owned(),
            lang: st.lang,
            running: procs::larp_running(),
            updating: UPDATING.load(Ordering::SeqCst),
        }
    })
    .await
}

/// Stores the UI language: one of `i18n::LANGS`.
#[tauri::command]
fn set_lang(lang: String) -> Result<(), String> {
    let mut st = paths::load_state();
    let Some(code) = i18n::supported(&lang) else {
        return Err(trf(st.lang(), "err.unknown_lang", &[("lang", &lang)]));
    };
    st.lang = Some(code.to_string());
    paths::save_state(&st).map_err(|e| trf(code, "err.save_lang", &[("e", &e.to_string())]))
}

/// Stores the larp folder; an empty path goes back to the default folder.
#[tauri::command]
fn set_larp_dir(p: String) -> Result<(), String> {
    let p = p.trim().trim_matches('"').trim();
    let mut st = paths::load_state();
    let lang = st.lang().to_string();
    if p.is_empty() {
        st.larp_dir = None;
    } else {
        let dir = PathBuf::from(p);
        if !dir.is_dir() {
            return Err(trf(&lang, "err.dir_not_found", &[("p", p)]));
        }
        if !paths::is_larp_dir(&dir) {
            return Err(trf(&lang, "err.not_larp_dir", &[("p", p)]));
        }
        st.larp_dir = Some(p.to_string());
    }
    paths::save_state(&st).map_err(|e| trf(&lang, "err.save_dir", &[("e", &e.to_string())]))
}

// ---------------------------------------------------------------- install source

/// Set by `cancel_job`; read by the running job until its copy or extract step starts.
static CANCEL: AtomicBool = AtomicBool::new(false);

/// The last error of a restore (the "restore previous version" action, or the automatic
/// restore after a failed install or build copy), until a restore or discard succeeds.
static RESTORE_ERROR: Mutex<Option<String>> = Mutex::new(None);

/// Keys of the larp folders whose source was set up by the migration in this session.
static MIGRATED_SOURCES: Mutex<Vec<String>> = Mutex::new(Vec::new());

/// Serializes the read-modify-write of launcher.json's sources.
static SOURCES_LOCK: Mutex<()> = Mutex::new(());

fn lock<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

fn vendor() -> hardware::Vendor {
    hardware_cached().hw.vendor
}

/// The source of the larp folder `dir`; on first use it is migrated (`source::migrate`) and
/// saved. The flag: it was set up by the migration in this session.
fn source_of(lang: &str, dir: &Path) -> (Source, bool) {
    let _l = lock(&SOURCES_LOCK);
    let key = source::install_key(dir);
    let mut st = paths::load_state();
    if let Some(s) = paths::source_for(&st, dir) {
        return (s, lock(&MIGRATED_SOURCES).contains(&key));
    }
    let s = source::migrate(lang, dir, &SystemGit, vendor());
    paths::set_source(&mut st, dir, s.clone());
    match paths::save_state(&st) {
        Ok(()) => lock(&MIGRATED_SOURCES).push(key),
        Err(e) => eprintln!("source migration not saved: {e}"),
    }
    (s, true)
}

/// Changes the stored source of `dir` with `f` and saves it.
fn update_source(lang: &str, dir: &Path, f: impl FnOnce(&mut Source)) -> Result<Source, String> {
    let _l = lock(&SOURCES_LOCK);
    let mut st = paths::load_state();
    let mut s = paths::source_for(&st, dir).unwrap_or_else(|| Source::default_for(vendor()));
    f(&mut s);
    paths::set_source(&mut st, dir, s.clone());
    paths::save_state(&st).map_err(|e| trf(lang, "err.save_choice", &[("e", &e.to_string())]))?;
    Ok(s)
}

fn read_text(p: &Path) -> Option<String> {
    std::fs::read(p).ok().map(|b| String::from_utf8_lossy(&b).into_owned())
}

fn local_build_of(dir: &Path) -> Option<source::LocalBuild> {
    read_text(&dir.join("BUILD-LOCAL.txt")).and_then(|t| source::parse_build_local(&t))
}

fn build_txt_tag(dir: &Path) -> Option<String> {
    read_text(&dir.join("BUILD.txt")).and_then(|t| source::parse_build_txt(&t)).map(|b| b.tag)
}

/// The installed release tag, or None while a local build is installed (BUILD-LOCAL.txt).
fn installed_release(dir: &Path, src: &Source) -> Option<String> {
    if dir.join("BUILD-LOCAL.txt").is_file() {
        return None;
    }
    releases::installed_tag(build_txt_tag(dir).as_deref(), src.release_tag.as_deref())
}

/// Whether an install, build copy or restore stopped half-way: a restore is pending, an older
/// backup sits in `bin\previous.old\`, or the staging folder was left behind. False while a
/// job runs, since then these are its own working state.
fn interrupted(dir: &Path) -> bool {
    !UPDATING.load(Ordering::SeqCst)
        && (install::restore_pending(dir)
            || dir.join("bin").join("previous.old").exists()
            || dir.join(install::STAGING).exists())
}

/// The refusal text for an interrupted state: a failed restore keeps its own wording, anything
/// else is an interrupted install.
fn interrupted_text(lang: &str) -> String {
    if lock(&RESTORE_ERROR).is_some() {
        tr(lang, "err.restore_pending").to_string()
    } else {
        tr(lang, "err.install_interrupted").to_string()
    }
}

/// Deletes the leftover `bin\previous.trash-*` folders (best effort; never while a job runs).
/// `previous.abandoned-*` folders are the user's to delete and stay.
fn tidy(dir: &Path) {
    if !UPDATING.load(Ordering::SeqCst) {
        remove_trash(dir);
    }
}

/// See `tidy`; the caller makes sure no job runs (or is the job).
fn remove_trash(dir: &Path) {
    let Ok(entries) = std::fs::read_dir(dir.join("bin")) else { return };
    for e in entries.flatten() {
        let name = e.file_name().to_string_lossy().to_lowercase();
        // symlink_metadata: a junction is not followed
        if name.starts_with("previous.trash-") && std::fs::symlink_metadata(e.path()).is_ok_and(|m| m.is_dir()) {
            let _ = std::fs::remove_dir_all(e.path());
        }
    }
}

/// Removes the staging folder an interrupted install left behind, when no restore needs it.
fn remove_staging(lang: &str, dir: &Path) -> Result<(), String> {
    let staging = dir.join(install::STAGING);
    if std::fs::symlink_metadata(&staging).is_ok() {
        std::fs::remove_dir_all(&staging).map_err(|e| {
            trf(lang, "err.write_file", &[("file", &staging.display().to_string()), ("e", &e.to_string())])
        })?;
    }
    Ok(())
}

#[derive(Serialize)]
struct SourceInfo {
    source: Source,
    /// The source was set up from the old update script or BUILD.txt in this session.
    migrated: bool,
    /// The installed release; None while a local build is installed.
    installed_tag: Option<String>,
    local_build: Option<source::LocalBuild>,
    prereqs: build::Prereqs,
    has_previous: bool,
    line: source::Line,
    /// An install, build copy or restore stopped half-way: offer restore or discard.
    interrupted: bool,
    restore_error: Option<String>,
}

fn source_info(lang: &str, dir: &Path, refresh_prereqs: bool) -> SourceInfo {
    tidy(dir);
    let (src, migrated) = source_of(lang, dir);
    SourceInfo {
        installed_tag: installed_release(dir, &src),
        local_build: local_build_of(dir),
        prereqs: build::check_prereqs(refresh_prereqs),
        has_previous: install::has_previous(dir),
        line: releases::effective_line(&src, vendor()),
        interrupted: interrupted(dir),
        restore_error: lock(&RESTORE_ERROR).clone(),
        migrated,
        source: src,
    }
}

/// The source of the current larp folder (migrated on first use) and what the Source card
/// shows with it. `refresh`: check the prerequisites again.
#[tauri::command]
async fn get_source(refresh: Option<bool>) -> Result<SourceInfo, String> {
    blocking(move || {
        let (dir, lang) = current();
        source_info(&lang, &dir, refresh.unwrap_or(false))
    })
    .await
}

/// Checks and stores the source. The repo URL is normalized; extra repos and branch names are
/// checked; a picked build folder must be a git work tree. `release_tag` is the launcher's own
/// install record and is kept as stored. Allowed while larp runs (launcher.json is not in the
/// larp folder).
#[tauri::command]
async fn set_source(source: Source) -> Result<SourceInfo, String> {
    blocking(move || {
        let (dir, lang) = current();
        let mut s = source;
        s.repo = source::validate_repo(&lang, &s.repo, s.mode)?;
        let branch_err = |b: &str| trf(&lang, "err.branch_invalid", &[("branch", b)]);
        s.branch = s.branch.trim().to_string();
        if !build::branch_ok(&s.branch) {
            return Err(branch_err(&s.branch));
        }
        for x in &mut s.extras {
            x.repo = source::validate_repo(&lang, &x.repo, source::Mode::Branch)?;
            x.branch = x.branch.trim().to_string();
            if !build::branch_ok(&x.branch) {
                return Err(branch_err(&x.branch));
            }
        }
        s.build_dir = s.build_dir.map(|d| d.trim().trim_matches('"').trim().to_string()).filter(|d| !d.is_empty());
        if let Some(d) = &s.build_dir {
            let p = Path::new(d);
            if !p.is_dir() {
                return Err(trf(&lang, "err.dir_not_found", &[("p", d)]));
            }
            // without git the build refuses anyway; the prerequisites row says why
            if build::check_prereqs(false).git
                && SystemGit.run(p, &["rev-parse", "--is-inside-work-tree"]).ok().as_deref() != Some("true")
            {
                return Err(trf(&lang, "err.not_git", &[("p", d)]));
            }
        }
        update_source(&lang, &dir, |stored| {
            let tag = stored.release_tag.take();
            *stored = s;
            stored.release_tag = tag;
        })?;
        Ok(source_info(&lang, &dir, false))
    })
    .await?
}

#[derive(Serialize)]
struct ReleaseRow {
    tag: String,
    name: String,
    prerelease: bool,
    published: String,
    notes_excerpt: String,
    size_update: Option<u64>,
    size_full: u64,
    package: releases::Package,
    impact: releases::CacheImpact,
    impact_certain: bool,
    installed: bool,
}

#[derive(Serialize)]
struct ReleaseList {
    releases: Vec<ReleaseRow>,
    /// The repo has no releases; these are larpcity/larp's.
    fallback: bool,
}

/// Characters of the release notes a row carries.
const NOTES_EXCERPT: usize = 600;

/// The release list of the source's line and repo, cached (`fetch_releases`).
fn releases_of(lang: &str, src: &Source, refresh: bool) -> Result<(Vec<releases::Release>, bool), String> {
    let (owner, repo) = releases::release_repo(src).ok_or_else(|| tr(lang, "err.repo_github").to_string())?;
    let (json, fallback) = releases::fetch_releases(lang, &owner, &repo, refresh)?;
    Ok((releases::parse_releases(&json), fallback))
}

/// The releases to offer, newest first, each with the zip an install would use and its
/// shader-cache impact. `refresh`: ask GitHub again (a list younger than 30 s is reused).
#[tauri::command]
async fn list_releases(refresh: bool) -> Result<ReleaseList, String> {
    blocking(move || {
        let (dir, lang) = current();
        let (src, _) = source_of(&lang, &dir);
        let (all, fallback) = releases_of(&lang, &src, refresh)?;
        let vis = releases::visible(&all, releases::effective_line(&src, vendor()), src.show_test);
        let local = dir.join("BUILD-LOCAL.txt").is_file();
        let installed = installed_release(&dir, &src);
        let inst = installed.as_deref();
        let rows = vis
            .iter()
            .map(|r| {
                let (impact, impact_certain) = releases::path_cache_impact(inst, r, &vis, local);
                ReleaseRow {
                    tag: r.tag.clone(),
                    name: r.name.clone(),
                    prerelease: r.prerelease,
                    published: r.published.clone(),
                    notes_excerpt: r.notes.chars().take(NOTES_EXCERPT).collect(),
                    size_update: r.update.as_ref().map(|a| a.size),
                    size_full: r.full.as_ref().map_or(0, |a| a.size),
                    package: releases::choose_package(inst, r, &vis),
                    impact,
                    impact_certain,
                    installed: inst.is_some_and(|i| releases::same_tag(&r.tag, i)),
                }
            })
            .collect();
        Ok(ReleaseList { releases: rows, fallback })
    })
    .await?
}

/// The branches of `repo` (`git ls-remote`), `main` first.
#[tauri::command]
async fn list_branches(repo: String) -> Result<Vec<String>, String> {
    blocking(move || build::list_branches(&lang(), &SystemGit, &repo)).await?
}

#[derive(Clone, Serialize)]
struct JobProgress {
    done: u64,
    total: u64,
}

#[derive(Clone, Serialize)]
struct JobDone {
    ok: bool,
    msg: String,
    /// The job succeeded, with these remarks (an extra branch built without, a backup that
    /// could not be set aside, ...).
    warnings: Vec<String>,
}

/// Clears `UPDATING` when dropped, also on an early return or a panic.
struct UpdatingGuard;

impl Drop for UpdatingGuard {
    fn drop(&mut self) {
        UPDATING.store(false, Ordering::SeqCst);
    }
}

/// Takes the one-job slot: None when a job (or a restore) already runs.
fn take_slot() -> Option<UpdatingGuard> {
    (!UPDATING.swap(true, Ordering::SeqCst)).then_some(UpdatingGuard)
}

/// What every install and build checks before it starts: larp not running (strict), a larp
/// folder, nothing interrupted. Also tidies the leftover trash folders.
fn job_precheck(lang: &str, dir: &Path) -> Result<(), String> {
    if procs::larp_running_strict() {
        return Err(tr(lang, "err.running").into());
    }
    if !paths::is_larp_dir(dir) {
        return Err(trf(lang, "err.not_larp_dir", &[("p", &dir.display().to_string())]));
    }
    // the slot is taken, so `interrupted` would say false: check the parts directly
    if install::restore_pending(dir)
        || dir.join("bin").join("previous.old").exists()
        || dir.join(install::STAGING).exists()
    {
        return Err(interrupted_text(lang));
    }
    remove_trash(dir);
    Ok(())
}

/// Runs `job` on the blocking pool and reports it as `job-done`. A failed job that left a
/// restore pending (its automatic restore failed) keeps the error as `restore_error`.
fn spawn_job(
    app: AppHandle,
    guard: UpdatingGuard,
    lang: String,
    dir: PathBuf,
    job: impl FnOnce(&AppHandle) -> Result<(String, Vec<String>), String> + Send + 'static,
) {
    tauri::async_runtime::spawn_blocking(move || {
        let result = job(&app);
        if result.is_err() && install::restore_pending(&dir) {
            *lock(&RESTORE_ERROR) = result.as_ref().err().cloned();
        }
        drop(guard);
        let done = match result {
            Ok((msg, warnings)) => JobDone { ok: true, msg, warnings },
            Err(msg) => {
                // install_zip's and the build copy's "restore pending" wording fits a failed
                // restore only
                let msg = if msg == tr(&lang, "err.restore_pending") { interrupted_text(&lang) } else { msg };
                JobDone { ok: false, msg, warnings: Vec::new() }
            }
        };
        let _ = app.emit("job-done", done);
    });
}

fn emit_line(app: &AppHandle, line: &str) {
    let _ = app.emit("job-line", line);
}

/// A release asset name as a plain file name for the download folder.
fn safe_asset_name(name: &str) -> bool {
    !name.is_empty()
        && name != "."
        && name != ".."
        && !name.ends_with('.')
        && !name.chars().any(|c| c.is_control() || "/\\:*?\"<>|".contains(c))
}

/// The release `tag` of the source and the zip an install of it uses (true: the FULL zip).
fn resolve_release(lang: &str, dir: &Path, tag: &str) -> Result<(releases::Release, releases::Asset, bool), String> {
    let (src, _) = source_of(lang, dir);
    let (all, _) = releases_of(lang, &src, false)?;
    let vis = releases::visible(&all, releases::effective_line(&src, vendor()), src.show_test);
    let release = all
        .iter()
        .find(|r| releases::same_tag(&r.tag, tag))
        .cloned()
        .ok_or_else(|| trf(lang, "err.release_not_found", &[("tag", tag)]))?;
    let installed = installed_release(dir, &src);
    let package = releases::choose_package(installed.as_deref(), &release, &vis);
    let asset = match package {
        releases::Package::Update => release.update.clone(),
        releases::Package::Full => release.full.clone(),
    }
    .ok_or_else(|| trf(lang, "err.release_not_found", &[("tag", tag)]))?;
    if !safe_asset_name(&asset.name) {
        return Err(trf(lang, "err.download", &[("e", &asset.name)]));
    }
    Ok((release, asset, package == releases::Package::Full))
}

/// Download (or reuse a verified earlier download), install, record the tag. Ok: the warnings.
fn run_install(
    app: &AppHandle,
    lang: &str,
    dir: &Path,
    release: &releases::Release,
    asset: &releases::Asset,
    from_full: bool,
) -> Result<Vec<String>, String> {
    let dl = paths::cache_dir().ok_or_else(|| tr(lang, "err.state_path").to_string())?.join("dl");
    std::fs::create_dir_all(&dl)
        .map_err(|e| trf(lang, "err.write_file", &[("file", &dl.display().to_string()), ("e", &e.to_string())]))?;
    let zip = dl.join(&asset.name);
    // a zip verified by an earlier, failed install is used again
    let reuse = zip.is_file() && install::verify_file(lang, &zip, asset.size, asset.sha256.as_deref()).is_ok();
    if reuse {
        emit_line(app, &trf(lang, "msg.install_cached", &[("name", &asset.name)]));
    } else {
        install::check_download_space(lang, &dl, dir, asset.size)?;
        emit_line(app, &trf(lang, "msg.install_download", &[("name", &asset.name)]));
        let progress = |done: u64, total: u64| {
            let _ = app.emit("job-progress", JobProgress { done, total });
        };
        install::download(lang, asset, &zip, &progress, &CANCEL)?;
    }
    if CANCEL.load(Ordering::SeqCst) {
        return Err(tr(lang, "err.download_cancelled").into());
    }
    // from here on cancel is ignored
    let _ = app.emit("job-cancellable", false);
    // install_zip checks larp again before it extracts and before it writes; on an error the
    // verified zip stays for a retry
    let manifest = install::install_zip(lang, dir, &zip, from_full, &|l| emit_line(app, l))?;
    let _ = std::fs::remove_file(&zip);
    let mut warnings = Vec::new();
    if let Some(w) = manifest.commit_warning {
        warnings.push(w);
    }
    if let Err(e) = install::finish_release_install(dir, release) {
        let file = dir.join("BUILD-LOCAL.txt").display().to_string();
        warnings.push(trf(lang, "err.write_file", &[("file", &file), ("e", &e.to_string())]));
    }
    if let Err(e) = update_source(lang, dir, |s| s.release_tag = Some(release.tag.clone())) {
        warnings.push(e);
    }
    Ok(warnings)
}

/// Installs the release `tag` into the current larp folder as a job (`job-line`,
/// `job-progress`, `job-cancellable`, `job-done`). Ok(false): a job already runs. Err: refused
/// before anything started (larp runs, interrupted install, unknown release, ...).
#[tauri::command]
async fn start_install(app: AppHandle, tag: String) -> Result<bool, String> {
    let Some(guard) = take_slot() else { return Ok(false) };
    CANCEL.store(false, Ordering::SeqCst);
    let (dir, lang) = blocking(current).await?;
    let (d, l) = (dir.clone(), lang.clone());
    let (release, asset, from_full) = blocking(move || {
        job_precheck(&l, &d)?;
        resolve_release(&l, &d, &tag)
    })
    .await??;
    let _ = app.emit("job-cancellable", true);
    spawn_job(app, guard, lang.clone(), dir.clone(), move |app| {
        let warnings = run_install(app, &lang, &dir, &release, &asset, from_full)?;
        Ok((trf(&lang, "msg.install_done", &[("tag", &release.tag)]), warnings))
    });
    Ok(true)
}

/// Builds the source's branch and copies it into the current larp folder as a job (see
/// `start_install`). An extra branch that could not be fetched or merged gives a warning.
#[tauri::command]
async fn start_build(app: AppHandle) -> Result<bool, String> {
    let Some(guard) = take_slot() else { return Ok(false) };
    CANCEL.store(false, Ordering::SeqCst);
    let (dir, lang) = blocking(current).await?;
    let (d, l) = (dir.clone(), lang.clone());
    let src = blocking(move || {
        job_precheck(&l, &d)?;
        let mut p = build::check_prereqs(false);
        if !(p.git && p.cargo && p.msvc) {
            p = build::check_prereqs(true); // installed since the last check?
        }
        let missing = if !p.git {
            Some("err.git_missing")
        } else if !p.cargo {
            Some("err.cargo_missing")
        } else if !p.msvc {
            Some("err.msvc_missing")
        } else {
            None
        };
        if let Some(key) = missing {
            return Err(tr(&l, key).to_string());
        }
        Ok(source_of(&l, &d).0)
    })
    .await??;
    let _ = app.emit("job-cancellable", true);
    spawn_job(app, guard, lang.clone(), dir.clone(), move |app| {
        let line = |l: &str| emit_line(app, l);
        let plan = build::plan(&src);
        let recorded = build::recorded_commit(&dir);
        let built = build::prepare(&lang, &SystemGit, &plan, recorded.as_deref(), &line)?;
        build::cargo_build(&lang, &plan.dir, &line, &CANCEL)?;
        if CANCEL.load(Ordering::SeqCst) {
            return Err(tr(&lang, "err.build_cancelled").into());
        }
        let _ = app.emit("job-cancellable", false);
        let commit_warning = build::copy_outputs(&lang, &dir, &plan.dir, &built, &line)?;
        let mut warnings: Vec<String> =
            built.skipped.iter().map(|b| trf(&lang, "msg.build_without", &[("branch", b)])).collect();
        warnings.extend(commit_warning);
        let commit = format!("{} {}", built.short, built.subject);
        Ok((trf(&lang, "msg.build_done", &[("commit", commit.trim())]), warnings))
    });
    Ok(true)
}

/// Asks the running job to stop. Ignored once its copy or extract step has started
/// (`job-cancellable` false).
#[tauri::command]
fn cancel_job() {
    if UPDATING.load(Ordering::SeqCst) {
        CANCEL.store(true, Ordering::SeqCst);
    }
}

/// "Restore previous version": puts back what the last install or build copy replaced. Also
/// the way out of an interrupted install. Refused while larp runs or a job runs.
#[tauri::command]
async fn restore_previous() -> Result<(), String> {
    blocking(|| {
        let (dir, lang) = current();
        let Some(_guard) = take_slot() else { return Err(tr(&lang, "err.updating").to_string()) };
        if procs::larp_running_strict() {
            return Err(tr(&lang, "err.running").into());
        }
        // only a staging folder left: the install stopped before it changed anything
        if !install::has_previous(&dir) && dir.join(install::STAGING).exists() {
            return remove_staging(&lang, &dir);
        }
        match install::restore(&lang, &dir) {
            Ok(()) => {
                *lock(&RESTORE_ERROR) = None;
                let _ = remove_staging(&lang, &dir);
                // the install record follows the BUILD.txt that came back
                let tag = build_txt_tag(&dir);
                let _ = update_source(&lang, &dir, |s| s.release_tag = tag);
                Ok(())
            }
            Err(e) => {
                if e != tr(&lang, "err.nothing_to_restore") && e != tr(&lang, "err.running") {
                    *lock(&RESTORE_ERROR) = Some(e.clone());
                }
                Err(e)
            }
        }
    })
    .await?
}

/// Sets the backup aside (`bin\previous.abandoned-<ts>\`, nothing is deleted) and removes a
/// leftover staging folder: the way out of an interrupted install when the current files are
/// to stay. For a confirmed UI button. Refused while larp runs or a job runs.
#[tauri::command]
async fn discard_previous() -> Result<(), String> {
    blocking(|| {
        let (dir, lang) = current();
        let Some(_guard) = take_slot() else { return Err(tr(&lang, "err.updating").to_string()) };
        if procs::larp_running_strict() {
            return Err(tr(&lang, "err.running").into());
        }
        install::discard_previous(&lang, &dir)?;
        *lock(&RESTORE_ERROR) = None;
        remove_staging(&lang, &dir)
    })
    .await?
}

/// Opens the current larp folder in Explorer.
#[tauri::command]
async fn open_install_folder() -> Result<(), String> {
    blocking(|| {
        let (dir, lang) = current();
        if !dir.is_dir() {
            return Err(trf(&lang, "err.dir_not_found", &[("p", &dir.display().to_string())]));
        }
        crash::open_url(&dir.to_string_lossy()).map_err(|e| trf(&lang, "err.open_folder", &[("e", &e)]))
    })
    .await?
}

/// The update check of the source: Release mode compares the installed release with the list,
/// Branch mode the built tips with the remote (and lists the new commits). Refused while a job
/// runs, since it fetches in the build folder.
#[tauri::command]
async fn check_source_updates() -> Result<update::UpdateInfo, String> {
    blocking(|| {
        let (dir, lang) = current();
        if UPDATING.load(Ordering::SeqCst) {
            return Err(tr(&lang, "err.updating").to_string());
        }
        let (src, _) = source_of(&lang, &dir);
        match src.mode {
            source::Mode::Release => {
                let (all, _) = releases_of(&lang, &src, false)?;
                let vis = releases::visible(&all, releases::effective_line(&src, vendor()), src.show_test);
                Ok(update::release_check(installed_release(&dir, &src).as_deref(), &vis))
            }
            source::Mode::Branch => {
                let plan = build::plan(&src);
                update::branch_check(&lang, &SystemGit, &src, local_build_of(&dir).as_ref(), &plan.dir)
            }
        }
    })
    .await?
}

/// Counts the starts of larp, so that a start does not clear its own crash.
static RUN: AtomicU64 = AtomicU64::new(0);

/// The context of the last failed run (with its run number), for `crash_report`; kept until
/// the next start.
static LAST_CRASH: Mutex<Option<(u64, crash::CrashContext)>> = Mutex::new(None);

/// Starts the game; the console comes from larp's menu_style.ini. A non-zero exit of larp (a failed start or the game's own exit
/// code) is reported later as a `play-failed` event; its context is kept for `crash_report`
/// first.
#[tauri::command]
async fn play(app: AppHandle) -> Result<(), String> {
    blocking(move || {
        let (dir, lang) = current();
        if UPDATING.load(Ordering::SeqCst) {
            return Err(tr(&lang, "err.updating").into());
        }
        if procs::larp_running() {
            return Err(tr(&lang, "err.running").into());
        }
        migrate(&dir);
        let run = RUN.fetch_add(1, Ordering::SeqCst) + 1;
        let install = dir.clone();
        launch::start(&lang, &dir, move |f: launch::Failure| {
            let ctx = crash::capture(&install, &hardware_cached().hw, f.code, f.started_unix);
            *LAST_CRASH.lock().unwrap_or_else(|e| e.into_inner()) = Some((run, ctx));
            let _ = app.emit("play-failed", f.message);
        })?;
        // started: an older run's crash is no longer the last one
        let mut last = LAST_CRASH.lock().unwrap_or_else(|e| e.into_inner());
        if last.as_ref().is_some_and(|(r, _)| *r != run) {
            *last = None;
        }
        Ok(())
    })
    .await?
}

/// The known cause in the UI language.
#[derive(Serialize)]
struct CauseText {
    title: String,
    fix: String,
}

#[derive(Serialize)]
struct CrashReport {
    exit_code: Option<i32>,
    cause: Option<CauseText>,
    /// For the clipboard: user and computer names redacted.
    prompt: String,
}

/// The crash help for the last failed run, or None when there is none since the last start.
#[tauri::command]
async fn crash_report() -> Result<Option<CrashReport>, String> {
    blocking(|| {
        let lang = lang();
        let last = LAST_CRASH.lock().unwrap_or_else(|e| e.into_inner());
        last.as_ref().map(|(_, ctx)| CrashReport {
            exit_code: ctx.exit_code,
            cause: ctx.cause.as_ref().map(|c| CauseText {
                title: tr(&lang, &c.title_key).to_string(),
                fix: tr(&lang, &c.fix_key).to_string(),
            }),
            prompt: crash::build_prompt(&lang, ctx),
        })
    })
    .await
}

/// Opens a chat site (claude, chatgpt or gemini) in the default browser; nothing is sent.
#[tauri::command]
async fn open_chat(site: String) -> Result<(), String> {
    blocking(move || crash::open_chat(&lang(), &site)).await?
}

/// Moves a v1 options.ini's keys into their stores and, once, its frame_rate into settings.ini (never while larp runs or when that cannot
/// be checked) and notes the moved keys for the UI. A failed migration does not stop
/// loading: its message is kept for the UI, and it is retried next time.
fn migrate(dir: &std::path::Path) {
    if procs::larp_running_strict() {
        return;
    }
    let result = stores::migrate_options(dir);
    *MIGRATION_ERROR.lock().unwrap_or_else(|e| e.into_inner()) = result.as_ref().err().cloned();
    match result {
        Ok(Some(keys)) => {
            let mut all = MIGRATED.lock().unwrap_or_else(|e| e.into_inner());
            for k in keys {
                if !all.contains(&k) {
                    all.push(k);
                }
            }
        }
        Ok(None) => {}
        Err(e) => eprintln!("options.ini migration: {e}"),
    }
    if let Err(e) = stores::copy_stock_frame_rate(dir) {
        eprintln!("frame_rate copy: {e}");
    }
}

/// Loads every store, after the options.ini migration (so it runs when the UI first loads).
#[tauri::command]
async fn load_settings() -> Result<AllSettings, String> {
    blocking(|| {
        let (dir, lang) = current();
        migrate(&dir);
        let mut all = settings::load_all(&lang, &dir)?;
        if all.game_available {
            // keys larp adds since v1.2.3 that an older file lacks: offered, appended on save
            let missing = recommend::missing_appendable(&all.game);
            all.game.extend(missing);
        }
        all.migrated = MIGRATED.lock().unwrap_or_else(|e| e.into_inner()).clone();
        all.migration_error = MIGRATION_ERROR.lock().unwrap_or_else(|e| e.into_inner()).clone();
        Ok(all)
    })
    .await?
}

#[tauri::command]
async fn save_settings(changes: Vec<Change>) -> Result<(), String> {
    blocking(move || {
        let (dir, lang) = current();
        if procs::larp_running_strict() {
            return Err(tr(&lang, "err.running").into());
        }
        // settings.ini keys the file lacks that load_settings offers (missing_appendable)
        let text = stores::read_or_empty(&stores::store_path(&dir, stores::Store::Settings))
            .map_err(|e| stores::file_err(&lang, "err.read_file", stores::Store::Settings.file_name(), e))?;
        let added = recommend::missing_appendable(&ini::parse(&text));
        settings::save_with(&lang, &dir, &changes, &added)
    })
    .await?
}

/// The hardware facts and their VRAM tier, for the X/S badge, the recommendations and the
/// crash help.
#[derive(Clone, Serialize)]
struct HardwareInfo {
    #[serde(flatten)]
    hw: hardware::Hardware,
    vram_tier: hardware::VramTier,
}

/// Detection runs once per launcher start.
static HARDWARE: OnceLock<HardwareInfo> = OnceLock::new();

fn hardware_cached() -> &'static HardwareInfo {
    HARDWARE.get_or_init(|| {
        let hw = hardware::detect();
        HardwareInfo { vram_tier: hardware::vram_tier(hw.vram_gib), hw }
    })
}

#[tauri::command]
async fn hardware_info() -> Result<HardwareInfo, String> {
    blocking(|| hardware_cached().clone()).await
}

/// The recommendations for this PC that would change a value, with the current values.
/// Without settings.ini only the Menu and Launcher values are offered.
#[tauri::command]
async fn preview_recommendations() -> Result<Vec<recommend::Preview>, String> {
    blocking(|| {
        let (dir, lang) = current();
        let all = settings::load_all(&lang, &dir)?;
        let recs = recommend::recommend(&hardware_cached().hw, all.game_available);
        Ok(recommend::preview(&all, recs))
    })
    .await?
}

/// Writes the recommendations the user ticked (by key), taken from a fresh preview so that
/// nothing outside it is written; never while larp runs (strict check).
#[tauri::command]
async fn apply_recommendations(keys: Vec<String>) -> Result<(), String> {
    blocking(move || {
        let (dir, lang) = current();
        if procs::larp_running_strict() {
            return Err(tr(&lang, "err.running").into());
        }
        recommend::apply_selected(&lang, &dir, &hardware_cached().hw, &keys)
    })
    .await?
}

/// Which parts of the larp package the larp folder has (system check).
#[tauri::command]
async fn package_check() -> Result<Vec<paths::PackageItem>, String> {
    blocking(|| paths::package_check(&current().0)).await
}

/// The game's exe that game-dir.txt points to, or why it is not found (system check).
#[tauri::command]
async fn game_check() -> Result<String, String> {
    blocking(|| {
        let (dir, lang) = current();
        launch::game_exe(&lang, &dir).map(|p| p.to_string_lossy().into_owned())
    })
    .await?
}

/// controls.ini for the key-mapping editor, with what the editor needs to show it.
#[derive(Serialize)]
struct ControlsInfo {
    view: controls::ControlsView,
    /// False until the first save creates controls.ini.
    file_exists: bool,
    actions: &'static [controls::Action],
    groups: &'static [&'static str],
    key_names: &'static [&'static str],
    sensitivity_range: (f64, f64),
    auto_center_values: &'static [&'static str],
    /// The Classic preset (`[key, keys]` pairs), so the editor can show a profile change
    /// before it is saved.
    classic: &'static [(&'static str, &'static str)],
}

/// Reads controls.ini; a missing file is not created.
#[tauri::command]
async fn load_controls() -> Result<ControlsInfo, String> {
    blocking(|| {
        let (dir, lang) = current();
        let (view, file_exists) = controls::load_file(&lang, &dir)?;
        Ok(ControlsInfo {
            view,
            file_exists,
            actions: controls::ACTIONS,
            groups: controls::GROUPS,
            key_names: controls::KEY_NAMES,
            sensitivity_range: controls::SENSITIVITY_RANGE,
            auto_center_values: controls::AUTO_CENTER_VALUES,
            classic: controls::CLASSIC,
        })
    })
    .await?
}

/// Applies the editor's edits to controls.ini (never while larp runs, strict check) and
/// returns the new view.
#[tauri::command]
async fn save_controls(ops: Vec<controls::ControlOp>) -> Result<controls::ControlsView, String> {
    blocking(move || {
        let (dir, lang) = current();
        if procs::larp_running_strict() {
            return Err(tr(&lang, "err.running").into());
        }
        controls::save(&lang, &dir, &ops)
    })
    .await?
}

fn main() {
    // leftover trash of an earlier backup swap, before any job can start
    std::thread::spawn(|| tidy(&current().0));
    tauri::Builder::default()
        .invoke_handler(tauri::generate_handler![
            get_state,
            set_lang,
            set_larp_dir,
            get_source,
            set_source,
            list_releases,
            list_branches,
            start_install,
            start_build,
            cancel_job,
            restore_previous,
            discard_previous,
            open_install_folder,
            check_source_updates,
            play,
            load_settings,
            save_settings,
            hardware_info,
            package_check,
            game_check,
            preview_recommendations,
            apply_recommendations,
            load_controls,
            save_controls,
            crash_report,
            open_chat
        ])
        .run(tauri::generate_context!())
        .expect(tr(&lang(), "err.app_start"));
}
