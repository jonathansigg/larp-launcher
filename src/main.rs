#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
// Windows-only features (page file, PresentMon, uninstaller, ...) are built but not offered elsewhere.
#![cfg_attr(not(windows), allow(dead_code))]

mod adapted;
mod aiagents;
mod aifix;
mod aihelp;
mod backup;
mod build;
mod bundle;
mod cachebackup;
mod catalog;
mod controls;
mod crash;
mod custom_mods;
mod debugmode;
mod diag;
mod durable;
mod firststart;
mod gamedir;
mod gamepads;
mod gdrive;
mod hardware;
mod i18n;
mod ini;
mod install;
mod installs;
mod issue;
mod joblock;
mod launch;
#[cfg(target_os = "linux")]
mod linux;
mod lmb;
mod lmb_backup;
mod lmb_build;
mod lmb_controls;
#[cfg(target_os = "linux")]
mod lmb_cross;
#[cfg(target_os = "linux")]
mod lmb_linux;
mod lmb_mods;
mod lmb_pages;
mod lmb_presets;
mod lmb_settings;
#[cfg(target_os = "linux")]
mod lmb_tools;
mod loadorder;
mod logs;
mod modgit;
mod modhost;
mod mods;
mod nvheap;
mod options;
mod pagefile;
mod paths;
mod perf;
mod prepare;
mod presentmon;
mod procs;
mod rebar;
mod recommend;
mod releases;
mod runtimes;
mod screen;
mod selfupdate;
mod settings;
mod share;
mod share_pages;
mod share_settings;
mod source;
mod stores;
mod stuck;
mod titlevalues;
mod uninstall;
mod update;
mod vise_scripts;

use i18n::{tr, trf};
use serde::Serialize;
use settings::{AllSettings, Change};
use source::{Git, Source, SystemGit, UiGit};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use tauri::{AppHandle, Emitter};

/// True while a job (an install or a build), a restore or a tidy runs in this process: one at
/// a time. Across processes (two launcher windows) the larp folder's lock file (`joblock`)
/// keeps them apart.
static UPDATING: AtomicBool = AtomicBool::new(false);

/// Keys the options.ini migration moved since the launcher started.
static MIGRATED: Mutex<Vec<String>> = Mutex::new(Vec::new());

/// Why the last options.ini migration failed; None after one that did not fail.
static MIGRATION_ERROR: Mutex<Option<String>> = Mutex::new(None);

/// The larp folder: `LARP_LAUNCHER_DIR` if set, else the current installation's
/// (`installs::effective_dir`: launcher.json's, else the default). Everything that acts on "the
/// larp folder" goes through here.
fn larp_dir(state: &paths::LauncherState) -> PathBuf {
    paths::larp_dir_override().unwrap_or_else(|| installs::effective_dir(state, paths::default_larp_dir))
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

/// Err `err.not_larp_dir` unless `dir` is a larp folder: nothing writes settings into a folder
/// that is still waiting for its first install (it would no longer be empty).
fn need_larp(lang: &str, dir: &Path) -> Result<(), String> {
    if paths::is_larp_dir(dir) {
        Ok(())
    } else {
        Err(trf(lang, "err.not_larp_dir", &[("p", &dir.display().to_string())]))
    }
}

/// Err `err.updating` while a job runs: an install, build or mod job may write the same files
/// (a mod install sets a menu_style.ini option), so a settings save waits for it.
fn need_no_job(lang: &str) -> Result<(), String> {
    if UPDATING.load(Ordering::SeqCst) {
        Err(tr(lang, "err.updating").to_string())
    } else {
        Ok(())
    }
}

/// Runs blocking work off the async runtime.
async fn blocking<T: Send + 'static>(f: impl FnOnce() -> T + Send + 'static) -> Result<T, String> {
    tauri::async_runtime::spawn_blocking(f).await.map_err(|e| trf(&lang(), "err.internal", &[("e", &e.to_string())]))
}

#[derive(Serialize)]
struct StateInfo {
    larp_dir: String,
    /// The engine PLAY and the pages are about, "larp" or "lmb" (`selected_engine`).
    engine: &'static str,
    /// None until the UI has picked a language.
    lang: Option<String>,
    build: String,
    /// The sidebar pill's short text (`procs::build_label`); `build` is its tooltip.
    build_short: String,
    running: bool,
    /// `running` is a larp that ended but does not go away; only restarting Windows helps
    /// (`procs::larp_stuck`).
    stuck: bool,
    updating: bool,
    /// The larp folder has `bin\larp.exe`; false before a first install.
    installed: bool,
    /// Why a first install cannot go into the larp folder (`paths::check_target`); None when it
    /// is installed or can take a first install.
    target_error: Option<String>,
    /// The larp folder exists (also before a first install), so it can be opened.
    dir_exists: bool,
    /// A larp folder that lost `bin\larp.exe` (`paths::is_damaged_larp_dir`): the UI offers a
    /// repair instead of the welcome of a first install.
    damaged: bool,
    /// "larp Launcher 0.3.0", the window title (the sidebar shows it).
    launcher: String,
    /// "linux" or "windows": the UI leaves out what the other one has (`os-linux` on <body>).
    os: &'static str,
    /// The last run did not end cleanly, so larp's next start is in Safe Mode (`prepare::was_killed`).
    safe_next: bool,
}

#[tauri::command]
async fn get_state() -> Result<StateInfo, String> {
    blocking(|| {
        let st = paths::load_state();
        let dir = larp_dir(&st);
        state_of(&st, &dir, procs::larp_running())
    })
    .await
}

/// `get_state` for the larp folder `dir`.
fn state_of(st: &paths::LauncherState, dir: &Path, running: bool) -> StateInfo {
    let installed = paths::is_larp_dir(dir);
    StateInfo {
        build: procs::current_build(dir),
        build_short: procs::build_label(dir),
        larp_dir: dir.to_string_lossy().into_owned(),
        engine: selected_engine(st, dir),
        // during a job the folder is its working state (a first install fills it)
        target_error: if installed || UPDATING.load(Ordering::SeqCst) { None } else { paths::check_target(st.lang(), dir).err() },
        installed,
        dir_exists: dir.is_dir(),
        damaged: !installed && paths::is_damaged_larp_dir(dir),
        lang: st.lang.clone(),
        running,
        stuck: running && procs::larp_stuck(),
        updating: UPDATING.load(Ordering::SeqCst),
        launcher: window_title(),
        os: std::env::consts::OS,
        safe_next: installed && !running && prepare::was_killed(&paths::larp_cache_dir(dir)),
    }
}

const LARP: &str = "larp";
const LMB: &str = "lmb";

/// The chosen engine; without a choice larp, or larp-more-better where only that is installed.
/// `dir`: the larp folder.
fn selected_engine(st: &paths::LauncherState, dir: &Path) -> &'static str {
    match st.engine.as_deref() {
        Some(LMB) => LMB,
        Some(_) => LARP,
        None if !paths::is_larp_dir(dir) && lmb::installed_version(&lmb_dir_of(st)).is_some() => LMB,
        None => LARP,
    }
}

/// Err unless `engine` is the chosen one: the settings files of the other are never changed, also
/// not by a page that still shows it.
fn need_engine(engine: &str) -> Result<(), String> {
    let st = paths::load_state();
    engine_or_err(&st, &larp_dir(&st), engine)
}

fn engine_or_err(st: &paths::LauncherState, dir: &Path, engine: &str) -> Result<(), String> {
    if selected_engine(st, dir) == engine {
        return Ok(());
    }
    Err(tr(st.lang(), if engine == LARP { "err.engine_lmb" } else { "err.engine_larp" }).to_string())
}

/// Stores the engine, "larp" or "lmb"; it need not be installed yet.
#[tauri::command]
async fn set_engine(engine: String) -> Result<(), String> {
    blocking(move || {
        let _l = lock(&STATE_LOCK);
        let mut st = paths::load_state();
        let lang = st.lang().to_string();
        need_no_job(&lang)?;
        st.engine = Some(if engine == LMB { LMB } else { LARP }.to_string());
        save_state_locked(&lang, &st)
    })
    .await?
}

/// Stores the UI language: one of `i18n::LANGS`.
#[tauri::command]
fn set_lang(lang: String) -> Result<(), String> {
    let _l = lock(&STATE_LOCK);
    let mut st = paths::load_state();
    let Some(code) = i18n::supported(&lang) else {
        return Err(trf(st.lang(), "err.unknown_lang", &[("lang", &lang)]));
    };
    st.lang = Some(code.to_string());
    paths::save_state(&st).map_err(|e| trf(code, "err.save_lang", &[("e", &e.to_string())]))
}

/// Stores the larp folder; an empty path goes back to the default folder. A larp folder, or a
/// place for a first install (missing with an existing parent, or empty), see
/// `paths::check_target`. Nothing is created here: the first install creates the folder.
#[tauri::command]
fn set_larp_dir(p: String) -> Result<(), String> {
    let _l = lock(&STATE_LOCK);
    let mut st = paths::load_state();
    let lang = st.lang().to_string();
    let old = larp_dir(&st);
    st.larp_dir = checked_larp_dir(&lang, &p)?;
    // the current installation moves along (installs::retarget)
    let new = larp_dir(&st);
    installs::retarget(&mut st, &old, &new);
    paths::save_state(&st).map_err(|e| trf(&lang, "err.save_dir", &[("e", &e.to_string())]))
}

/// The larp folder `set_larp_dir` stores for the typed `p` (quotes and blanks stripped; None for
/// an empty one), or why it is refused.
fn checked_larp_dir(lang: &str, p: &str) -> Result<Option<String>, String> {
    // a running job keeps working in the old folder: no switch under its feet
    if UPDATING.load(Ordering::SeqCst) {
        return Err(tr(lang, "err.updating").to_string());
    }
    let p = p.trim().trim_matches('"').trim();
    if p.is_empty() {
        return Ok(None);
    }
    paths::check_target(lang, Path::new(p))?;
    Ok(Some(p.to_string()))
}

/// For "Choose folder …": when the picked folder `p` cannot take larp because other files are
/// in it (D:\Games, say), the folder `<p>\Larp` if that one can. None for anything else,
/// and for a folder that looks like a damaged larp folder (`bin` or `BUILD.txt` in it, say
/// larp.exe was quarantined): larp is not nested into the user's real install.
#[tauri::command]
fn suggest_target(p: String) -> Option<String> {
    let p = p.trim().trim_matches('"').trim().to_string();
    suggested_target(&lang(), Path::new(&p)).map(|d| d.display().to_string())
}

fn suggested_target(lang: &str, p: &Path) -> Option<PathBuf> {
    let real_dir = std::fs::symlink_metadata(p).is_ok_and(|m| m.is_dir() && !m.file_type().is_symlink());
    let damaged = p.join("bin").exists() || p.join("BUILD.txt").exists();
    if !real_dir || damaged || paths::is_larp_dir(p) || paths::is_fresh_dir(p) {
        return None;
    }
    let sub = p.join("Larp");
    paths::check_target(lang, &sub).is_ok().then_some(sub)
}

// ---------------------------------------------------------------- install source

/// Set by `cancel_job`; read by the running job until its copy or extract step starts.
static CANCEL: AtomicBool = AtomicBool::new(false);

/// Why a restore is pending in a larp folder, as far as this session knows.
#[derive(Clone)]
enum PendingWhy {
    /// A restore failed (the "restore previous version" action, or the automatic restore
    /// after a failed install or build copy): its error.
    RestoreFailed(String),
    /// An install or build copy succeeded but could not set the older backup aside: the
    /// `err.install_commit` text.
    CommitFailed(String),
}

/// `PendingWhy` per larp folder (`source::install_key`), until a restore or discard succeeds.
static PENDING_WHY: Mutex<BTreeMap<String, PendingWhy>> = Mutex::new(BTreeMap::new());

fn pending_why(dir: &Path) -> Option<PendingWhy> {
    lock(&PENDING_WHY).get(&source::install_key(dir)).cloned()
}

fn set_pending_why(dir: &Path, why: Option<PendingWhy>) {
    let key = source::install_key(dir);
    let mut m = lock(&PENDING_WHY);
    match why {
        Some(w) => m.insert(key, w),
        None => m.remove(&key),
    };
}

/// Keys of the larp folders whose source was set up by the migration in this session.
static MIGRATED_SOURCES: Mutex<Vec<String>> = Mutex::new(Vec::new());

/// One update check at a time (they share the build folder's private check ref).
static CHECK_LOCK: Mutex<()> = Mutex::new(());

/// Serializes every read-modify-write of launcher.json (language, folder, sources).
static STATE_LOCK: Mutex<()> = Mutex::new(());

fn lock<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

fn vendor() -> hardware::Vendor {
    hardware_cached().hw.vendor
}

/// The source of the larp folder `dir`; on first use it is migrated (`source::migrate`) and
/// saved. The flag: it was set up by the migration in this session.
fn source_of(lang: &str, dir: &Path) -> (Source, bool) {
    let _l = lock(&STATE_LOCK);
    let key = source::install_key(dir);
    let mut st = paths::load_state();
    if let Some(s) = paths::source_for(&st, dir) {
        return (s, lock(&MIGRATED_SOURCES).contains(&key));
    }
    let s = source::migrate(lang, dir, &UiGit(lang), vendor());
    paths::set_source(&mut st, dir, s.clone());
    match paths::save_state(&st) {
        Ok(()) => lock(&MIGRATED_SOURCES).push(key),
        Err(e) => eprintln!("source migration not saved: {e}"),
    }
    (s, true)
}

/// Changes the stored source of `dir` with `f` and saves it.
fn update_source(lang: &str, dir: &Path, f: impl FnOnce(&mut Source)) -> Result<Source, String> {
    let _l = lock(&STATE_LOCK);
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

/// The installed release tag, or None while a local build is installed (BUILD-LOCAL.txt) or
/// the folder is no larp folder.
fn installed_release(dir: &Path, src: &Source) -> Option<String> {
    // no larp there (yet): a tag recorded for an install that was moved away does not count
    if !paths::is_larp_dir(dir) || dir.join("BUILD-LOCAL.txt").is_file() {
        return None;
    }
    releases::installed_tag(build_txt_tag(dir).as_deref(), src.release_tag.as_deref())
}

/// Whether an install, build copy or restore stopped half-way, so the user must restore or set
/// the backup aside: exactly when a restore is pending (`install::restore_pending`). A staging
/// folder alone (killed during extraction, no live file touched) and a lone `previous.old`
/// (healed by the next restore or install) are not. False while a job runs, since then these
/// are its own working state, and false while another launcher window runs a job there.
fn interrupted(dir: &Path) -> bool {
    !UPDATING.load(Ordering::SeqCst) && install::restore_pending(dir) && !joblock::held_elsewhere(dir)
}

/// The refusal text while a restore is pending, by cause: a failed restore, a backup that
/// could not be set aside, or else an interrupted install.
fn interrupted_text(lang: &str, dir: &Path) -> String {
    match pending_why(dir) {
        Some(PendingWhy::RestoreFailed(_)) => tr(lang, "err.restore_pending").to_string(),
        Some(PendingWhy::CommitFailed(w)) => w,
        None => tr(lang, "err.install_interrupted").to_string(),
    }
}

/// Best-effort cleanup of the launcher's own leftovers in a larp folder: the
/// `bin\previous.trash-*` folders and a stale staging folder (`install::clear_stale_staging`).
/// Holds the job slot meanwhile, so it never runs during a job of this or another launcher
/// window; never while larp runs, nor outside a larp folder. Takes the slot only when there is
/// something to tidy.
fn tidy(dir: &Path) {
    tidy_new(&lang(), dir);
    if UPDATING.load(Ordering::SeqCst) || !paths::is_larp_dir(dir) || !has_leftovers(dir) {
        return;
    }
    let lang = lang();
    let Ok(Some(_slot)) = take_slot(&lang, dir) else { return };
    if procs::larp_running_strict() {
        return;
    }
    remove_trash(dir);
    let _ = install::clear_stale_staging(&lang, dir);
}

/// Removes the folder a killed first install left beside `dir` (`install::clear_stale_new`),
/// never while a job runs, in this window (the slot) or another (the folder's lock). True when
/// one was removed.
fn tidy_new(lang: &str, dir: &Path) -> bool {
    let own = install::new_dir_of(dir).is_some_and(|n| n.join(install::NEW_MARKER).is_file());
    if !own || UPDATING.load(Ordering::SeqCst) {
        return false;
    }
    let Ok(Some(slot)) = take_slot(lang, dir) else { return false };
    // another window's first install holds the lock of the folder it fills
    if dir.is_dir() && lock(&slot.folder_lock).is_none() {
        let Ok(l) = folder_lock(lang, dir) else { return false };
        *lock(&slot.folder_lock) = Some(l);
    }
    install::clear_stale_new(lang, dir).unwrap_or(false)
}

/// Whether `dir` has a staging folder or a `bin\previous.trash-*` folder.
fn has_leftovers(dir: &Path) -> bool {
    std::fs::symlink_metadata(dir.join(install::STAGING)).is_ok()
        || std::fs::read_dir(dir.join("bin"))
            .is_ok_and(|es| es.flatten().any(|e| e.file_name().to_string_lossy().to_lowercase().starts_with("previous.trash-")))
}

/// Deletes the `bin\previous.trash-*` folders. `previous.abandoned-*` folders are the user's
/// to delete and stay. A `bin` that is a link is left alone. The caller makes sure no job and
/// no larp runs (or is the job).
fn remove_trash(dir: &Path) {
    let bin = dir.join("bin");
    if !std::fs::symlink_metadata(&bin).is_ok_and(|m| m.is_dir()) {
        return;
    }
    let Ok(entries) = std::fs::read_dir(&bin) else { return };
    for e in entries.flatten() {
        let name = e.file_name().to_string_lossy().to_lowercase();
        // symlink_metadata: a junction is not followed
        if name.starts_with("previous.trash-") && std::fs::symlink_metadata(e.path()).is_ok_and(|m| m.is_dir()) {
            let _ = std::fs::remove_dir_all(e.path());
        }
    }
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
    /// The launcher-managed clone of the repo (used when no build folder is picked).
    managed_build_dir: String,
    /// The build folder in use (picked or managed) exists, so it can be opened.
    build_dir_exists: bool,
    /// The branch source changed since the installed build (`source::needs_rebuild`).
    needs_rebuild: bool,
    /// The repo is larpcity/larp (`source::is_official_repo`); the card warns otherwise.
    official_repo: bool,
}

fn source_info(lang: &str, dir: &Path, refresh_prereqs: bool) -> SourceInfo {
    tidy(dir);
    let (src, migrated) = source_of(lang, dir);
    let local_build = local_build_of(dir);
    SourceInfo {
        installed_tag: installed_release(dir, &src),
        needs_rebuild: source::needs_rebuild(&src, local_build.as_ref()),
        official_repo: source::is_official_repo(&src.repo),
        local_build,
        prereqs: build::check_prereqs(refresh_prereqs),
        has_previous: install::has_previous(dir),
        line: releases::effective_line(&src, vendor()),
        interrupted: interrupted(dir),
        restore_error: match pending_why(dir) {
            Some(PendingWhy::RestoreFailed(e)) => Some(e),
            _ => None,
        },
        migrated,
        managed_build_dir: source::managed_build_dir(&src.repo).display().to_string(),
        build_dir_exists: build::plan(&src).dir.is_dir(),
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
        // owner/repo and GitHub URLs (also with /tree/<branch>, which picks that branch)
        let typed = source::normalize_repo(&lang, &s.repo, s.mode)?;
        s.repo = typed.repo;
        if let (source::Mode::Branch, Some(b)) = (s.mode, typed.branch) {
            s.branch = b;
        }
        let branch_err = |b: &str| trf(&lang, "err.branch_invalid", &[("branch", b)]);
        s.branch = s.branch.trim().to_string();
        if !build::branch_ok(&s.branch) {
            return Err(branch_err(&s.branch));
        }
        for x in &mut s.extras {
            let typed = source::normalize_repo(&lang, &x.repo, source::Mode::Branch)?;
            x.repo = typed.repo;
            x.branch = x.branch.trim().to_string();
            if x.branch.is_empty() {
                x.branch = typed.branch.unwrap_or_default();
            }
            if !build::branch_ok(&x.branch) {
                return Err(branch_err(&x.branch));
            }
        }
        s.extras = source::dedup_extras(std::mem::take(&mut s.extras));
        s.build_dir = s.build_dir.map(|d| d.trim().trim_matches('"').trim().to_string()).filter(|d| !d.is_empty());
        if let Some(d) = &s.build_dir {
            let p = Path::new(d);
            if !p.is_dir() {
                return Err(trf(&lang, "err.dir_not_found", &[("p", d)]));
            }
            // without git the build refuses anyway; the prerequisites row says why
            if build::check_prereqs(false).git && SystemGit.run(p, &["rev-parse", "--is-inside-work-tree"]).ok().as_deref() != Some("true")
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

/// The release list of the source's line and repo, cached (`modhost::source_releases`).
fn releases_of(lang: &str, src: &Source, refresh: bool) -> Result<(Vec<releases::Release>, bool), String> {
    let (json, fallback) = modhost::source_releases(lang, &src.repo, refresh)?;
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
    blocking(move || {
        let l = lang();
        build::list_branches(&l, &UiGit(&l), &repo)
    })
    .await?
}

/// A typed extra repo (owner/repo or a repo URL) normalized, with the branch a GitHub
/// `/tree/<branch>` URL names.
#[tauri::command]
fn parse_repo(input: String) -> Result<source::RepoInput, String> {
    source::normalize_repo(&lang(), &input, source::Mode::Branch)
}

/// Opens the web page of an extra branch (`source::branch_url`) in the browser.
#[tauri::command]
async fn open_branch_page(repo: String, branch: String) -> Result<(), String> {
    blocking(move || {
        let lang = lang();
        let url = source::branch_url(&repo, &branch)
            .filter(|_| build::branch_ok(&branch))
            .ok_or_else(|| tr(&lang, "err.repo_github").to_string())?;
        crash::open_url(&url).map_err(|e| trf(&lang, "err.open_chat", &[("e", &e)]))
    })
    .await?
}

/// Opens the build folder in use (the picked one or the managed clone) when it exists.
#[tauri::command]
async fn open_build_folder() -> Result<(), String> {
    blocking(|| {
        let (dir, lang) = current();
        let build_dir = build::plan(&source_of(&lang, &dir).0).dir;
        if !build_dir.is_dir() {
            return Err(trf(&lang, "err.dir_not_found", &[("p", &build_dir.display().to_string())]));
        }
        crash::open_url(&build_dir.to_string_lossy()).map_err(|e| trf(&lang, "err.open_folder", &[("e", &e)]))
    })
    .await?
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

/// The job slot: clears `UPDATING` and lets go of the larp folder's lock file when dropped,
/// also on an early return or a panic.
struct UpdatingGuard {
    /// Shared with a first install, which lets go of it for the moment it replaces the folder
    /// (`install::install_first`).
    folder_lock: SharedLock,
    /// A folder this job created for a first install: removed when it is empty again (the job
    /// failed or was cancelled), after the lock file is gone.
    remove_if_empty: Option<PathBuf>,
}

/// A job's folder lock, see `UpdatingGuard::folder_lock`.
type SharedLock = std::sync::Arc<Mutex<Option<joblock::FolderLock>>>;

impl Drop for UpdatingGuard {
    fn drop(&mut self) {
        drop(lock(&self.folder_lock).take());
        if let Some(d) = self.remove_if_empty.take() {
            let _ = std::fs::remove_dir(d); // only succeeds when empty
        }
        UPDATING.store(false, Ordering::SeqCst);
    }
}

/// Takes the one-job slot for the larp folder `dir`: this process's flag, then the folder's
/// lock file (`joblock`). Ok(None): a job (or a restore) already runs in this window.
/// Err(`err.other_launcher`): another launcher window runs one in this folder. A folder that
/// is no larp folder gets no lock file (the job's own checks refuse it); a damaged one (larp.exe
/// gone, `bin\previous` or larp's parts still there) does: its repair or restore runs under it.
fn take_slot(lang: &str, dir: &Path) -> Result<Option<UpdatingGuard>, String> {
    if UPDATING.swap(true, Ordering::SeqCst) {
        return Ok(None);
    }
    let guard = UpdatingGuard { folder_lock: SharedLock::default(), remove_if_empty: None };
    if paths::is_larp_dir(dir) || paths::is_damaged_larp_dir(dir) {
        *lock(&guard.folder_lock) = Some(folder_lock(lang, dir)?);
    }
    Ok(Some(guard))
}

/// The lock file of `dir` (`joblock`); Err `err.other_launcher` while another window holds it.
fn folder_lock(lang: &str, dir: &Path) -> Result<joblock::FolderLock, String> {
    match joblock::acquire(dir) {
        Ok(l) => Ok(l),
        Err(joblock::LockError::Busy) => Err(tr(lang, "err.other_launcher").to_string()),
        Err(joblock::LockError::Io(e)) => {
            let file = dir.join(joblock::LOCK_FILE).display().to_string();
            Err(trf(lang, "err.write_file", &[("file", &file), ("e", &e.to_string())]))
        }
    }
}

/// Gets a first install's folder ready, with the job slot taken: creates it (its parent exists,
/// `check_target` said so), takes its lock file, and checks again that it is still empty, now
/// that no other window can start there. A folder this created is removed again when the job
/// leaves it empty (`UpdatingGuard`).
fn prepare_fresh(lang: &str, dir: &Path, guard: UpdatingGuard) -> Result<UpdatingGuard, String> {
    let guard = lock_target(lang, dir, guard)?;
    if paths::check_target(lang, dir)? != paths::Target::Fresh {
        return Err(trf(lang, "err.target_not_empty", &[("p", &dir.display().to_string())]));
    }
    Ok(guard)
}

/// Creates the folder of a job if it is missing (gone again if the job leaves it empty) and
/// takes its lock file.
fn lock_target(lang: &str, dir: &Path, mut guard: UpdatingGuard) -> Result<UpdatingGuard, String> {
    if !dir.exists() {
        std::fs::create_dir(dir)
            .map_err(|e| trf(lang, "err.write_file", &[("file", &dir.display().to_string()), ("e", &e.to_string())]))?;
        guard.remove_if_empty = Some(dir.to_path_buf());
    }
    *lock(&guard.folder_lock) = Some(folder_lock(lang, dir)?);
    Ok(guard)
}

/// What every install and build checks before it starts: larp not running (strict), a larp
/// folder, nothing interrupted. Also tidies the leftover trash folders. `allow_fresh` (release
/// installs, and a build asked for as a first install, see `build_precheck_dir`): a place for a
/// first install (`paths::check_target`) is fine too. Ok(true): it is one.
fn job_precheck(lang: &str, dir: &Path, allow_fresh: bool) -> Result<bool, String> {
    if procs::larp_running_strict() {
        return Err(procs::running_text(lang).into());
    }
    job_precheck_dir(lang, dir, allow_fresh)
}

/// `job_precheck` without the running check.
fn job_precheck_dir(lang: &str, dir: &Path, allow_fresh: bool) -> Result<bool, String> {
    if !paths::is_larp_dir(dir) {
        // an install may also repair a damaged larp folder (bin\larp.exe gone): the checks of
        // a larp folder below apply to it
        let target = if allow_fresh { paths::check_target(lang, dir)? } else { paths::Target::Larp };
        match target {
            paths::Target::Fresh => return Ok(true),
            paths::Target::Damaged => {}
            paths::Target::Larp => return Err(trf(lang, "err.not_larp_dir", &[("p", &dir.display().to_string())])),
        }
    }
    // the slot is taken, so `interrupted` would say false: ask directly
    if install::restore_pending(dir) {
        return Err(interrupted_text(lang, dir));
    }
    remove_trash(dir);
    // a staging folder alone is an install killed during extraction; install_zip would clear
    // it too
    let _ = install::clear_stale_staging(lang, dir);
    Ok(false)
}

/// What a job that succeeded reports.
struct JobOk {
    msg: String,
    warnings: Vec<String>,
    /// The older backup could not be set aside (`err.install_commit`); also in the warnings.
    commit_warning: Option<String>,
}

/// Runs `f`; a panic becomes `Err(err.internal)` in `lang`.
fn run_caught<T>(lang: &str, f: impl FnOnce() -> Result<T, String>) -> Result<T, String> {
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(f)).unwrap_or_else(|p| Err(trf(lang, "err.internal", &[("e", &panic_text(&*p))])))
}

/// The text of a panic payload.
fn panic_text(p: &(dyn std::any::Any + Send)) -> String {
    p.downcast_ref::<&str>().map(|s| s.to_string()).or_else(|| p.downcast_ref::<String>().cloned()).unwrap_or_else(|| "panic".into())
}

/// Runs `job` on the blocking pool and reports it as `job-done`. A failed job that left a
/// restore pending (its automatic restore failed) keeps the error as `restore_error`.
fn spawn_job(
    app: AppHandle,
    guard: UpdatingGuard,
    lang: String,
    dir: PathBuf,
    job: impl FnOnce(&AppHandle) -> Result<JobOk, String> + Send + 'static,
) {
    tauri::async_runtime::spawn_blocking(move || {
        // a panic ends the job like an error, so the UI always gets its job-done
        let result = run_caught(&lang, || job(&app));
        // a new installation takes over the settings and saves it was created with
        let result = result.map(|mut ok| {
            // the job panel lists it with the job's remarks
            if let Some(line) = installs::pending_copy(&lang, &dir) {
                ok.warnings.push(line);
            }
            // and the shader and pipeline cache, with progress in the job panel
            if let Some(line) = pending_cache(&app, &lang, &dir) {
                ok.warnings.push(line);
            }
            ok
        });
        if install::restore_pending(&dir) {
            match &result {
                Ok(ok) => {
                    let w = ok.commit_warning.clone().unwrap_or_else(|| tr(&lang, "err.install_interrupted").into());
                    set_pending_why(&dir, Some(PendingWhy::CommitFailed(w)));
                }
                Err(e) => set_pending_why(&dir, Some(PendingWhy::RestoreFailed(e.clone()))),
            }
        }
        drop(guard);
        let done = match result {
            Ok(ok) => JobDone { ok: true, msg: ok.msg, warnings: ok.warnings },
            Err(msg) => {
                // install_zip's and the build copy's "restore pending" wording fits a failed
                // restore only
                let msg = if msg == tr(&lang, "err.restore_pending") { interrupted_text(&lang, &dir) } else { msg };
                JobDone { ok: false, msg, warnings: Vec::new() }
            }
        };
        let _ = app.emit("job-done", done);
    });
}

/// One line of the job log: the launcher's own (in the UI language) or, `raw`, a line of git's
/// or cargo's output as the program wrote it (see `procs::raw_line`).
#[derive(Serialize, Clone)]
struct JobLine<'a> {
    text: &'a str,
    raw: bool,
}

fn emit_line(app: &AppHandle, line: &str) {
    let (raw, text) = procs::split_raw(line);
    let _ = app.emit("job-line", JobLine { text, raw });
}

/// A release asset name as a plain file name for the download folder.
fn safe_asset_name(name: &str) -> bool {
    !name.is_empty()
        && name != "."
        && name != ".."
        && !name.ends_with('.')
        && !name.chars().any(|c| c.is_control() || "/\\:*?\"<>|".contains(c))
}

/// The release `tag` of the source and the zip an install of it uses (true: the FULL zip; always
/// for a `fresh` first install).
fn resolve_release(lang: &str, dir: &Path, tag: &str, full: bool) -> Result<(releases::Release, releases::Asset, bool), String> {
    let (src, _) = source_of(lang, dir);
    let (all, _) = releases_of(lang, &src, false)?;
    let vis = releases::visible(&all, releases::effective_line(&src, vendor()), src.show_test);
    // only a release the list offers
    let release = vis
        .iter()
        .find(|r| releases::same_tag(&r.tag, tag))
        .map(|r| (*r).clone())
        .ok_or_else(|| trf(lang, "err.release_not_found", &[("tag", tag)]))?;
    let installed = installed_release(dir, &src);
    let package = if full { releases::Package::Full } else { releases::choose_package(installed.as_deref(), &release, &vis) };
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

/// Download (or reuse a verified earlier download), install, record the tag.
fn run_install(
    app: &AppHandle,
    lang: &str,
    dir: &Path,
    release: &releases::Release,
    asset: &releases::Asset,
    from_full: bool,
    // a first install, with the job's folder lock (see `install_first`)
    fresh: Option<&SharedLock>,
) -> Result<JobOk, String> {
    let dl = paths::cache_dir().ok_or_else(|| tr(lang, "err.state_path").to_string())?.join("dl");
    std::fs::create_dir_all(&dl).map_err(|e| trf(lang, "err.write_file", &[("file", &dl.display().to_string()), ("e", &e.to_string())]))?;
    let zip = dl.join(&asset.name);
    // a zip verified by an earlier, failed install is used again
    let reuse = zip.is_file() && install::verify_file(lang, &zip, asset.size, asset.sha256.as_deref()).is_ok();
    if reuse {
        emit_line(app, &trf(lang, "msg.install_cached", &[("name", &asset.name)]));
    } else {
        install::check_download_space(lang, &dl, dir, asset.size)?;
        emit_line(app, &trf(lang, "msg.install_download", &[("name", &asset.name)]));
        // from the source's own site, or larp's (its list stands in for an empty one), else from GitHub
        let host = [source_of(lang, dir).0.repo.as_str(), source::DEFAULT_REPO]
            .iter()
            .filter_map(|r| source::split_https(r).ok())
            .map(|(h, _)| h)
            .find(|h| install::https_host(&asset.url).as_ref() == Some(h))
            .unwrap_or_else(|| modhost::GITHUB.to_string());
        if asset.sha256.is_none() {
            emit_line(app, &trf(lang, "msg.install_no_checksum", &[("name", &asset.name)]));
        }
        let progress = |done: u64, total: u64| {
            let _ = app.emit("job-progress", JobProgress { done, total });
        };
        install::download_from(&host, lang, asset, &zip, &progress, &CANCEL)?;
    }
    if CANCEL.load(Ordering::SeqCst) {
        return Err(tr(lang, "err.download_cancelled").into());
    }
    // from here on cancel is ignored
    let _ = app.emit("job-cancellable", false);
    // install_zip checks larp again before it extracts and before it writes; on an error the
    // verified zip stays for a retry
    let manifest = match fresh {
        Some(held) => {
            let mut unlock = || drop(lock(held).take());
            let m = install::install_first(lang, dir, &zip, from_full, &mut unlock, &|l| emit_line(app, l))?;
            // the new folder holds the lock again until the job ends (best effort)
            *lock(held) = folder_lock(lang, dir).ok();
            m
        }
        None => install::install_zip(lang, dir, &zip, from_full, &|l| emit_line(app, l))?,
    };
    let _ = std::fs::remove_file(&zip);
    let mut warnings: Vec<String> = manifest.commit_warning.iter().cloned().collect();
    if let Err(e) = install::finish_release_install(dir, release) {
        let file = dir.join("BUILD-LOCAL.txt").display().to_string();
        warnings.push(trf(lang, "err.write_file", &[("file", &file), ("e", &e.to_string())]));
    }
    // a first install is a release install: the source follows
    let recorded = update_source(lang, dir, |s| {
        s.release_tag = Some(release.tag.clone());
        if fresh.is_some() {
            s.mode = source::Mode::Release;
        }
    });
    if let Err(e) = recorded {
        warnings.push(e);
    }
    Ok(JobOk { msg: trf(lang, "msg.install_done", &[("tag", &release.tag)]), warnings, commit_warning: manifest.commit_warning })
}

/// Installs the release `tag` into the current larp folder as a job (`job-line`,
/// `job-progress`, `job-cancellable`, `job-done`). Ok(false): a job already runs. Err: refused
/// before anything started (larp runs, interrupted install, unknown release, ...).
#[tauri::command]
async fn start_install(app: AppHandle, tag: String) -> Result<bool, String> {
    let (dir, lang) = blocking(current).await?;
    let (d, l) = (dir.clone(), lang.clone());
    let Some(guard) = blocking(move || take_slot(&l, &d)).await?? else { return Ok(false) };
    CANCEL.store(false, Ordering::SeqCst);
    let (d, l) = (dir.clone(), lang.clone());
    let (release, asset, from_full, fresh) = blocking(move || {
        let fresh = job_precheck(&l, &d, true)?;
        // a first install and a repair take the full package
        let (release, asset, from_full) = resolve_release(&l, &d, &tag, fresh || paths::is_damaged_larp_dir(&d))?;
        Ok::<_, String>((release, asset, from_full, fresh))
    })
    .await??;
    // a first install: the folder is created and locked now, after the checks
    let (d, l) = (dir.clone(), lang.clone());
    let guard = if fresh { blocking(move || prepare_fresh(&l, &d, guard)).await?? } else { guard };
    let held = guard.folder_lock.clone();
    let _ = app.emit("job-cancellable", true);
    spawn_job(app, guard, lang.clone(), dir.clone(), move |app| {
        run_install(app, &lang, &dir, &release, &asset, from_full, fresh.then_some(&held))
    });
    Ok(true)
}

/// The larp-more-better card (`src/lmb.rs`).
#[derive(Serialize)]
struct LmbInfo {
    /// The chosen folder, else the suggested one.
    dir: String,
    installed: Option<String>,
    /// The newest release, of the pre-releases too if they are shown.
    latest: Option<String>,
    /// `latest` is offered as an update (`lmb::update_offered`).
    update: bool,
    /// The user chose the installed version although `latest` is newer.
    kept: bool,
    /// What can be installed, newest first.
    releases: Vec<LmbRelease>,
    /// The first version that can be, when there are older ones; those are not in `releases`.
    first: Option<&'static str>,
    /// Their setup has run: PLAY starts the game.
    ready: bool,
    /// Why the release list could not be read.
    error: Option<String>,
    /// None on Windows, where their own setup does this.
    linux: Option<LmbLinux>,
    /// Release or a branch built here (`src/lmb_build.rs`).
    source: Source,
    /// What the installed version was built from; None: a release.
    built: Option<lmb_build::Built>,
}

#[derive(Serialize)]
struct LmbRelease {
    version: String,
    prerelease: bool,
    published: String,
    size: u64,
    /// Lower than the installed version: the UI asks first.
    older: bool,
}

/// What larp-more-better needs on Linux besides its release (`src/lmb_linux.rs`).
#[derive(Serialize)]
#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
struct LmbLinux {
    /// The chosen game folder, else larp's; empty when there is none.
    game_dir: String,
    /// The programs that setting up and playing need and this PC does not have.
    missing: Vec<String>,
    /// What building a branch needs (`src/lmb_cross.rs`).
    #[cfg(target_os = "linux")]
    build: lmb_cross::Prereqs,
    /// Our setup is complete, for the installed release and this game folder.
    set_up: bool,
}

#[cfg(target_os = "linux")]
fn lmb_linux_info(st: &paths::LauncherState, dir: &Path, installed: Option<&str>) -> Option<LmbLinux> {
    let game_dir = lmb_game_dir_of(st);
    let set_up = installed.is_some_and(|v| lmb_linux::set_up(dir, v, Path::new(&game_dir)));
    Some(LmbLinux { game_dir, missing: lmb_tools::missing(), build: lmb_cross::prereqs(), set_up })
}

#[cfg(not(target_os = "linux"))]
fn lmb_linux_info(_: &paths::LauncherState, _: &Path, _: Option<&str>) -> Option<LmbLinux> {
    None
}

#[cfg(target_os = "linux")]
fn lmb_game_dir_of(st: &paths::LauncherState) -> String {
    st.lmb_game_dir.clone().unwrap_or_else(|| launch::game_dir_setting(&larp_dir(st)))
}

fn lmb_dir_of(st: &paths::LauncherState) -> PathBuf {
    match &st.lmb_dir {
        Some(d) => PathBuf::from(d),
        None => larp_dir(st).with_file_name("larp-more-better"),
    }
}

/// The folders larp-more-better must keep apart from: the larp installations', larp's own data
/// folder and the launcher's.
fn lmb_taken(st: &paths::LauncherState) -> Vec<PathBuf> {
    let local = std::env::var_os("LOCALAPPDATA").filter(|v| !v.is_empty()).map(PathBuf::from);
    let mut taken: Vec<PathBuf> = st.installations.iter().map(|i| PathBuf::from(&i.dir)).collect();
    taken.push(larp_dir(st));
    taken.extend(local.iter().flat_map(|l| [l.join("larp"), l.join("larp-launcher")]));
    taken.extend(paths::cache_dir().and_then(|c| c.parent().map(Path::to_path_buf)));
    #[cfg(target_os = "linux")]
    taken.extend([linux::data_root(), linux::cache_root(), lmb_tools::folder()].into_iter().flatten());
    taken
}

/// Remembers the folder `dir` typed or picked for larp-more-better, checked by
/// `lmb::check_target`; an empty one goes back to the suggested folder. Nothing is created.
#[tauri::command]
async fn lmb_set_dir(dir: String) -> Result<(), String> {
    blocking(move || {
        let _state = lock(&STATE_LOCK);
        let mut st = paths::load_state();
        let lang = st.lang().to_string();
        need_no_job(&lang)?;
        st.lmb_dir = checked_lmb_dir(&lang, &st, &dir)?;
        save_state_locked(&lang, &st)
    })
    .await?
}

fn checked_lmb_dir(lang: &str, st: &paths::LauncherState, dir: &str) -> Result<Option<String>, String> {
    let dir = dir.trim().trim_matches('"').trim();
    if dir.is_empty() {
        return Ok(None);
    }
    lmb::check_target(lang, Path::new(dir), &lmb_taken(st))?;
    Ok(Some(dir.to_string()))
}

fn lmb_releases(lang: &str, refresh: bool) -> Result<lmb::Releases, String> {
    let all = lmb::releases(&releases::fetch_repo_releases(lang, lmb::OWNER, lmb::REPO, refresh)?);
    if all.list.is_empty() {
        return Err(trf(lang, "err.releases_fetch", &[("e", "no release with a checksum")]));
    }
    Ok(all)
}

/// The release `version`, which the user picked, or else the newest one, of the pre-releases too
/// if `test`.
fn lmb_release(lang: &str, version: Option<&str>, test: bool) -> Result<lmb::Release, String> {
    let all = lmb_releases(lang, false)?;
    let found = match version {
        Some(v) => all.get(v),
        None => all.latest(test),
    };
    found.cloned().ok_or_else(|| match version {
        Some(v) => trf(lang, "err.release_not_found", &[("tag", v)]),
        None => trf(lang, "err.releases_fetch", &[("e", "no release with a checksum")]),
    })
}

#[tauri::command]
async fn lmb_info(refresh: bool, local: Option<bool>) -> Result<LmbInfo, String> {
    blocking(move || {
        let st = paths::load_state();
        let dir = lmb_dir_of(&st);
        let installed = lmb::installed_version(&dir);
        let source = lmb_source_of(&st);
        // `local`: only what is on this PC (the Start page's engine switch), no release list
        let (all, error) = match (!local.unwrap_or(false)).then(|| lmb_releases(st.lang(), refresh)) {
            Some(Ok(all)) => (all, None),
            Some(Err(e)) => (lmb::Releases::default(), Some(e)),
            None => (lmb::Releases::default(), None),
        };
        let latest = all.latest(source.show_test).map(|r| r.version.clone());
        let is = |v: &str| installed.as_deref().is_some_and(|i| releases::same_tag(i, v));
        let rows = all.list.iter().filter(|r| source.show_test || !r.prerelease || is(&r.version)).map(|r| LmbRelease {
            older: installed.as_deref().is_some_and(|i| lmb::newer(i, &r.version)),
            version: r.version.clone(),
            prerelease: r.prerelease,
            published: r.published.clone(),
            size: r.asset.size,
        });
        let pair = latest.as_deref().zip(installed.as_deref());
        let update = pair.is_some_and(|(l, i)| lmb::update_offered(l, i, source.release_tag.as_deref()));
        LmbInfo {
            update,
            kept: !update && pair.is_some_and(|(l, i)| lmb::newer(l, i)),
            releases: rows.collect(),
            first: all.older.then_some(lmb::FIRST),
            ready: installed.is_some() && lmb_ready(&dir),
            linux: lmb_linux_info(&st, &dir, installed.as_deref()),
            source,
            built: installed.as_ref().and_then(|_| lmb_build::installed(&dir)),
            dir: dir.to_string_lossy().into_owned(),
            installed,
            latest,
            error,
        }
    })
    .await
}

/// Installs release `version` of larp-more-better in `dir` as a job, also over a newer one; None:
/// the newest. Ok(false): a job already runs.
#[tauri::command]
async fn start_lmb_install(app: AppHandle, dir: String, version: Option<String>) -> Result<bool, String> {
    let dir = PathBuf::from(dir.trim().trim_matches('"').trim());
    let (_, lang) = blocking(current).await?;
    let (d, l) = (dir.clone(), lang.clone());
    let Some(guard) = blocking(move || take_slot(&l, &d)).await?? else { return Ok(false) };
    CANCEL.store(false, Ordering::SeqCst);
    let (d, l) = (dir.clone(), lang.clone());
    let (release, guard) = blocking(move || {
        need_engine(LMB)?;
        if procs::larp_running_strict() {
            return Err(procs::running_text(&l).to_string());
        }
        let taken = lmb_taken(&paths::load_state());
        lmb::check_target(&l, &d, &taken)?;
        lmb::check_idle(&l, &d)?;
        let release = lmb_release(&l, version.as_deref(), lmb_source_of(&paths::load_state()).show_test)?;
        let guard = lock_target(&l, &d, guard)?;
        // again, now that no other window can start there
        lmb::check_target(&l, &d, &taken)?;
        let _state = lock(&STATE_LOCK);
        let mut st = paths::load_state();
        st.lmb_dir = Some(d.to_string_lossy().into_owned());
        save_state_locked(&l, &st)?;
        Ok::<_, String>((release, guard))
    })
    .await??;
    let _ = app.emit("job-cancellable", true);
    spawn_job(app, guard, lang.clone(), dir.clone(), move |app| run_lmb_install(app, &lang, &dir, &release));
    Ok(true)
}

fn run_lmb_install(app: &AppHandle, lang: &str, dir: &Path, release: &lmb::Release) -> Result<JobOk, String> {
    let zip = lmb_download(app, lang, release)?;
    let before = lmb::installed_version(dir);
    let (version, update) = lmb_put(app, lang, dir, &zip)?;
    let _ = std::fs::remove_file(&zip);
    let mut warnings = Vec::new();
    if before.is_some_and(|b| lmb::newer(&b, &version)) {
        warnings.push(tr(lang, "msg.lmb_older").to_string());
    }
    if let Err(e) = lmb_keep_choice(lang, &version) {
        warnings.push(e);
    }
    let done = if update { "msg.lmb_updated" } else { "msg.install_done" };
    Ok(JobOk { msg: trf(lang, done, &[("tag", &version)]), warnings, commit_warning: None })
}

/// Remembers the just installed `version` as the user's choice if there was a newer one to take,
/// so that no update is offered for it; the newest one is followed by its updates.
fn lmb_keep_choice(lang: &str, version: &str) -> Result<(), String> {
    let all = lmb_releases(lang, false).unwrap_or_default();
    let _state = lock(&STATE_LOCK);
    let mut st = paths::load_state();
    let mut src = lmb_source_of(&st);
    let chosen = all.latest(src.show_test).is_some_and(|l| lmb::newer(&l.version, version)).then(|| version.to_string());
    if src.release_tag == chosen {
        return Ok(());
    }
    src.release_tag = chosen;
    st.lmb_source = Some(src);
    save_state_locked(lang, &st)
}

/// The release's zip, checked against its sha256; one that is there already is taken.
fn lmb_download(app: &AppHandle, lang: &str, release: &lmb::Release) -> Result<PathBuf, String> {
    let asset = &release.asset;
    if !safe_asset_name(&asset.name) {
        return Err(tr(lang, "err.zip_layout").into());
    }
    let dl = paths::cache_dir().ok_or_else(|| tr(lang, "err.state_path").to_string())?.join("dl");
    let zip = dl.join(&asset.name);
    if !(zip.is_file() && install::verify_file(lang, &zip, asset.size, asset.sha256.as_deref()).is_ok()) {
        std::fs::create_dir_all(&dl)
            .map_err(|e| trf(lang, "err.write_file", &[("file", &dl.display().to_string()), ("e", &e.to_string())]))?;
        emit_line(app, &trf(lang, "msg.install_download", &[("name", &asset.name)]));
        let progress = |done: u64, total: u64| {
            let _ = app.emit("job-progress", JobProgress { done, total });
        };
        install::download(lang, asset, &zip, &progress, &CANCEL)?;
    }
    if CANCEL.load(Ordering::SeqCst) {
        return Err(tr(lang, "err.download_cancelled").into());
    }
    Ok(zip)
}

/// Backs up the saves and settings and installs `zip`: the version, and whether larp-more-better
/// was there before.
fn lmb_put(app: &AppHandle, lang: &str, dir: &Path, zip: &Path) -> Result<(String, bool), String> {
    let _ = app.emit("job-cancellable", false);
    if procs::larp_running_strict() {
        return Err(procs::running_text(lang).into());
    }
    lmb::check_idle(lang, dir)?;
    // nothing of theirs is in a new folder yet that could take the locks
    let names: &[&str] = if lmb::is_lmb_dir(dir) { &[lmb::START_LOCK, lmb::SETUP_LOCK] } else { &[] };
    let _theirs = lmb::lock(lang, dir, names)?;
    if let Some(to) = lmb::backup(lang, dir, launch::unix_now())? {
        emit_line(app, &trf(lang, "msg.lmb_backup", &[("p", &to.display().to_string())]));
    }
    // also when an update that did not finish is made up for
    let update = lmb::installed_version(dir).is_some() || lmb::ready(dir);
    let version = lmb::install_zip(lang, dir, zip)?;
    if !update {
        lmb_first_settings(app, lang, dir);
    }
    Ok((version, update))
}

/// Gives larp-more-better the settings recommended for this PC while it has none. Without them it
/// starts with its defaults, so a failure is only a line in the log.
fn lmb_first_settings(app: &AppHandle, lang: &str, dir: &Path) {
    match share_settings::first_settings(lang, dir, &hardware_cached().hw) {
        Ok(true) => emit_line(app, tr(lang, "msg.lmb_recommended")),
        Ok(false) => {}
        Err(e) => emit_line(app, &e),
    }
}

fn lmb_source_of(st: &paths::LauncherState) -> Source {
    st.lmb_source.clone().unwrap_or_else(lmb_build::default_source)
}

/// Changes where larp-more-better comes from; a field left out stays (`lmb_build::change`).
#[tauri::command]
async fn lmb_set_source(
    mode: Option<source::Mode>,
    repo: Option<String>,
    branch: Option<String>,
    show_test: Option<bool>,
) -> Result<(), String> {
    blocking(move || {
        let _state = lock(&STATE_LOCK);
        let mut st = paths::load_state();
        let lang = st.lang().to_string();
        engine_or_err(&st, &larp_dir(&st), LMB)?;
        need_no_job(&lang)?;
        let mut src = lmb_build::change(&lang, lmb_source_of(&st), mode, repo.as_deref(), branch.as_deref())?;
        src.show_test = show_test.unwrap_or(src.show_test);
        st.lmb_source = Some(src);
        save_state_locked(&lang, &st)
    })
    .await?
}

/// Builds the chosen branch of larp-more-better and installs it in `dir` as a job, with the rest
/// from the newest release. Ok(false): a job already runs.
#[tauri::command]
async fn start_lmb_build(app: AppHandle, dir: String) -> Result<bool, String> {
    let dir = PathBuf::from(dir.trim().trim_matches('"').trim());
    let (_, lang) = blocking(current).await?;
    let (d, l) = (dir.clone(), lang.clone());
    let Some(guard) = blocking(move || take_slot(&l, &d)).await?? else { return Ok(false) };
    CANCEL.store(false, Ordering::SeqCst);
    let (d, l) = (dir.clone(), lang.clone());
    let (release, src, guard) = blocking(move || {
        need_engine(LMB)?;
        if procs::larp_running_strict() {
            return Err(procs::running_text(&l).to_string());
        }
        let src = lmb_source_of(&paths::load_state());
        let taken = lmb_taken(&paths::load_state());
        lmb::check_target(&l, &d, &taken)?;
        lmb::check_idle(&l, &d)?;
        // nothing is downloaded or created before the build could run
        #[cfg(target_os = "linux")]
        let refusal = lmb_cross::refusal(&l);
        #[cfg(not(target_os = "linux"))]
        let refusal = prereq_refusal(&l, current_prereqs());
        let release = first_branch_ready(&l, refusal, &UiGit(&l), &src, || lmb_release(&l, None, false))?;
        let guard = lock_target(&l, &d, guard)?;
        // again, now that no other window can start there
        lmb::check_target(&l, &d, &taken)?;
        let _state = lock(&STATE_LOCK);
        let mut st = paths::load_state();
        st.lmb_dir = Some(d.to_string_lossy().into_owned());
        save_state_locked(&l, &st)?;
        Ok::<_, String>((release, src, guard))
    })
    .await??;
    let _ = app.emit("job-cancellable", true);
    spawn_job(app, guard, lang.clone(), dir.clone(), move |app| run_lmb_build(app, &lang, &dir, &release, &src));
    Ok(true)
}

fn run_lmb_build(app: &AppHandle, lang: &str, dir: &Path, release: &lmb::Release, src: &Source) -> Result<JobOk, String> {
    let line = |l: &str| emit_line(app, l);
    let git = UiGit(lang);
    // before the long build, and kept for the next one
    let base = lmb_download(app, lang, release)?;
    let plan = build::plan(src);
    let local = lmb_build::prepare(lang, &git, &plan, lmb_build::installed(dir).as_ref(), &line, &CANCEL)?;
    let mut warnings = Vec::new();
    if lmb_build::hal_changed(&git, &plan.dir, lmb_build::REPO, &format!("v{}", release.version), &CANCEL) == Some(true) {
        warnings.push(tr(lang, "msg.lmb_build_hal").to_string());
    }
    lmb_build::compile(lang, &plan.dir, &line, &CANCEL)?;
    #[cfg(target_os = "linux")]
    {
        // the setup runs on Linux itself, with this branch's own tools
        let version = lmb_build::version(&release.version, &local.short);
        let run = lmb_linux::Run { lang, cancel: &CANCEL, on_line: &line, cancellable: &|_| {}, proc: Path::new("/proc") };
        run.say("msg.lmb_tools", &[("tag", &version)]);
        lmb_tools::tools_of_build(&run, &plan.dir, &version)?;
    }
    line(tr(lang, "msg.lmb_build_package"));
    let zip = lmb_build::package(lang, &base, &plan.dir, &local)?;
    if CANCEL.load(Ordering::SeqCst) {
        return Err(tr(lang, "err.build_cancelled").into());
    }
    let put = lmb_put(app, lang, dir, &zip);
    let _ = std::fs::remove_file(&zip);
    let (version, _) = put?;
    let done = if cfg!(target_os = "linux") { "msg.lmb_built_linux" } else { "msg.lmb_built" };
    Ok(JobOk { msg: trf(lang, done, &[("tag", &version), ("branch", &src.branch)]), warnings, commit_warning: None })
}

/// Whether the game can be started: a setup of ours that stopped halfway must run again first.
fn lmb_ready(dir: &Path) -> bool {
    #[cfg(target_os = "linux")]
    if lmb_linux::is_interrupted(dir) {
        return false;
    }
    lmb::ready(dir)
}

/// Remembers the user's game folder for `start_lmb_setup`; an empty one goes back to larp's. It is
/// only read, here and later.
#[cfg(target_os = "linux")]
#[tauri::command]
async fn lmb_set_game_dir(dir: String) -> Result<(), String> {
    blocking(move || {
        let lang = paths::load_state().lang().to_string();
        let dir = dir.trim().trim_matches('"').trim();
        if !dir.is_empty() {
            lmb_linux::find_source(&lang, Path::new(dir))?;
        }
        let _state = lock(&STATE_LOCK);
        need_no_job(&lang)?;
        let mut st = paths::load_state();
        st.lmb_game_dir = Some(dir.to_string()).filter(|d| !d.is_empty());
        save_state_locked(&lang, &st)
    })
    .await?
}

/// Sets the installed larp-more-better up from the user's game files as a job: builds its tools
/// if needed, converts and bakes. Ok(false): a job already runs.
#[cfg(target_os = "linux")]
#[tauri::command]
async fn start_lmb_setup(app: AppHandle) -> Result<bool, String> {
    let (dir, lang) = blocking(lmb_installed).await??;
    let (d, l) = (dir.clone(), lang.clone());
    let Some(guard) = blocking(move || take_slot(&l, &d)).await?? else { return Ok(false) };
    CANCEL.store(false, Ordering::SeqCst);
    let (d, l) = (dir.clone(), lang.clone());
    let (game, version, plan, guard) = blocking(move || {
        need_engine(LMB)?;
        if procs::larp_running_strict() {
            return Err(procs::running_text(&l).to_string());
        }
        let st = paths::load_state();
        lmb::check_target(&l, &d, &lmb_taken(&st))?;
        lmb::check_idle(&l, &d)?;
        let game = lmb_game_dir_of(&st);
        if game.is_empty() {
            return Err(tr(&l, "err.no_game_dir").to_string());
        }
        let guard = lock_target(&l, &d, guard)?;
        // again, now that no other window can work there
        let version = lmb::installed_version(&d).ok_or_else(|| trf(&l, "err.dir_not_found", &[("p", &d.display().to_string())]))?;
        let plan = lmb_linux::check(&l, &d, Path::new(&game))?;
        Ok::<_, String>((PathBuf::from(game), version, plan, guard))
    })
    .await??;
    let _ = app.emit("job-cancellable", true);
    spawn_job(app, guard, lang.clone(), dir.clone(), move |app| {
        let run = lmb_linux::Run {
            lang: &lang,
            cancel: &CANCEL,
            on_line: &|l| emit_line(app, l),
            cancellable: &|on| {
                let _ = app.emit("job-cancellable", on);
            },
            proc: Path::new("/proc"),
        };
        let tools = lmb_tools::tools(&run, &UiGit(&lang), &version)?;
        // building took a while
        lmb::check_idle(&lang, &dir)?;
        let _theirs = lmb::lock(&lang, &dir, &[lmb::START_LOCK, lmb::SETUP_LOCK])?;
        lmb_linux::setup(&run, &plan, &tools, &version, &game)?;
        lmb_first_settings(app, &lang, &dir);
        Ok(JobOk { msg: trf(&lang, "msg.lmb_set_up", &[("tag", &version)]), warnings: Vec::new(), commit_warning: None })
    });
    Ok(true)
}

/// The installed folder, for a button of the card.
fn lmb_installed() -> Result<(PathBuf, String), String> {
    let st = paths::load_state();
    let dir = lmb_dir_of(&st);
    let lang = st.lang().to_string();
    if lmb::installed_version(&dir).is_none() {
        return Err(trf(&lang, "err.dir_not_found", &[("p", &dir.display().to_string())]));
    }
    Ok((dir, lang))
}

/// `play`: start the game (`--play`) if their setup has run; else their window.
#[tauri::command]
async fn lmb_open(app: AppHandle, play: bool) -> Result<(), String> {
    blocking(move || {
        let (dir, lang) = lmb_installed()?;
        if UPDATING.load(Ordering::SeqCst) {
            return Err(tr(&lang, "err.updating").to_string());
        }
        if joblock::held_elsewhere(&dir) {
            return Err(tr(&lang, "err.other_launcher").to_string());
        }
        if procs::larp_running() {
            return Err(procs::running_text(&lang).to_string());
        }
        let play = play && lmb_ready(&dir);
        #[cfg(target_os = "linux")]
        {
            // not while a restore or a mod change of ours is at work: on Windows their launcher waits
            // for this lock, but in Wine it does not see ours
            let _theirs = lmb::lock(&lang, &dir, &[lmb::START_LOCK])?;
            lmb_tools::start(&lang, &dir, play, move |text| {
                let _ = app.emit("lmb-failed", text);
            })
        }
        #[cfg(not(target_os = "linux"))]
        {
            // their launcher shows a crash itself there
            let _ = app;
            let mut cmd = std::process::Command::new(dir.join(lmb::EXE));
            cmd.current_dir(&dir);
            if play {
                cmd.arg("--play");
            }
            cmd.spawn().map(drop).map_err(|e| trf(&lang, "err.lmb_start", &[("e", &e.to_string())]))
        }
    })
    .await?
}

/// The backup's folder; None when there are no saves or settings yet.
#[tauri::command]
async fn lmb_backup() -> Result<Option<String>, String> {
    blocking(|| {
        let (dir, lang) = lmb_installed()?;
        if procs::larp_running_strict() {
            return Err(procs::running_text(&lang).to_string());
        }
        need_no_job(&lang)?;
        // Wine's file locks and ours do not see each other, so their programs must not run
        #[cfg(target_os = "linux")]
        lmb::check_idle(&lang, &dir)?;
        // their launcher changes saves only while it holds this one
        let _theirs = lmb::lock(&lang, &dir, &[lmb::START_LOCK])?;
        lmb::backup(&lang, &dir, launch::unix_now()).map(|p| p.map(|p| p.display().to_string()))
    })
    .await?
}

#[tauri::command]
async fn lmb_open_folder() -> Result<(), String> {
    blocking(|| {
        let (dir, lang) = lmb_installed()?;
        crash::open_url(&dir.to_string_lossy()).map_err(|e| trf(&lang, "err.open_folder", &[("e", &e)]))
    })
    .await?
}

/// larp-more-better's settings and presets, from its `lmb.toml`. Only reads.
#[tauri::command]
async fn lmb_load_settings() -> Result<lmb_settings::Loaded, String> {
    blocking(|| lmb_installed().map(|(dir, lang)| lmb_settings::load(&lang, &dir))).await?
}

/// The installed folder for a change to its files: only while larp-more-better is selected and
/// neither the game nor a job runs.
fn lmb_writable() -> Result<(PathBuf, String), String> {
    need_engine(LMB)?;
    let (dir, lang) = lmb_installed()?;
    need_no_job(&lang)?;
    if joblock::held_elsewhere(&dir) {
        return Err(tr(&lang, "err.other_launcher").to_string());
    }
    if procs::larp_running_strict() {
        return Err(procs::running_text(&lang).to_string());
    }
    Ok((dir, lang))
}

/// Writes them, never while the game, a job or one of larp-more-better's programs runs.
#[tauri::command]
async fn lmb_save_settings(changes: Vec<lmb_settings::Change>) -> Result<(), String> {
    blocking(move || {
        let (dir, lang) = lmb_writable()?;
        lmb_settings::save(&lang, &dir, &changes)
    })
    .await?
}

/// The prerequisites of a branch build, checked again when the cached answer misses one
/// (installed since the last check?).
fn current_prereqs() -> build::Prereqs {
    let p = build::check_prereqs(false);
    if p.git && p.cargo && p.msvc {
        p
    } else {
        build::check_prereqs(true)
    }
}

/// Why a branch build cannot run with the prerequisites `p`: the first missing tool, or None.
fn prereq_refusal(lang: &str, p: build::Prereqs) -> Option<String> {
    let key = if !p.git {
        "err.git_missing"
    } else if !p.cargo {
        "err.cargo_missing"
    } else if !p.msvc {
        "err.msvc_missing"
    } else {
        return None;
    };
    Some(tr(lang, key).to_string())
}

/// What a build checks before it starts (`job_precheck_dir`, without the running check). A plain
/// build needs a larp folder. `first` (Branch chosen before the first install): a place for a
/// first install is fine too, Ok(true): the job installs the base release first. A damaged larp
/// folder is no first install: a release install repairs it, a build cannot.
fn build_precheck_dir(lang: &str, dir: &Path, first: bool) -> Result<bool, String> {
    if first && !paths::is_larp_dir(dir) && paths::check_target(lang, dir)? == paths::Target::Damaged {
        return Err(trf(lang, "err.not_larp_dir", &[("p", &dir.display().to_string())]));
    }
    job_precheck_dir(lang, dir, first)
}

/// What a first install with Branch checks before anything is downloaded or created: the build
/// prerequisites (`refusal`: why it cannot run), then that the branch exists in the repo. Only then `base` (resolving the
/// base release, which leads to its download) runs.
fn first_branch_ready<T>(
    lang: &str,
    refusal: Option<String>,
    git: &dyn Git,
    src: &Source,
    base: impl FnOnce() -> Result<T, String>,
) -> Result<T, String> {
    if let Some(e) = refusal {
        return Err(e);
    }
    if build::remote_tip(lang, git, &src.repo, &src.branch)?.is_none() {
        return Err(trf(lang, "err.branch_missing", &[("branch", &src.branch)]));
    }
    base()
}

/// The release whose FULL package a first install with Branch puts in first: the newest
/// release of the source's line that is no test release (`releases::visible` without them).
fn base_release(lang: &str, dir: &Path) -> Result<(releases::Release, releases::Asset, bool), String> {
    let (src, _) = source_of(lang, dir);
    let (all, _) = releases_of(lang, &src, false)?;
    let line = releases::effective_line(&src, vendor());
    let tag = releases::visible(&all, line, false).first().map(|r| r.tag.clone()).ok_or_else(|| {
        let name = match line {
            source::Line::Nvidia => "NVIDIA",
            source::Line::Amd => "AMD",
            source::Line::Linux => "Linux",
        };
        trf(lang, "err.no_base_release", &[("line", name)])
    })?;
    resolve_release(lang, dir, &tag, true)
}

/// How a build job runs, besides what it builds.
struct BuildRun<'a> {
    git: &'a dyn Git,
    /// Stops a running clone, fetch or cargo run; ignored from the copy step on.
    cancel: &'a AtomicBool,
    on_line: &'a dyn Fn(&str),
    /// Called right before the copy step, from which on a cancel is ignored.
    copying: &'a dyn Fn(),
    /// Builds in the given folder: `build::cargo_build` (tests: a stand-in).
    cargo: &'a dyn Fn(&Path) -> Result<(), String>,
}

/// Builds the branch of `src` and copies it into the larp folder `dir`. An extra branch that
/// could not be fetched or merged gives a warning.
fn run_build(lang: &str, dir: &Path, src: &Source, r: &BuildRun) -> Result<JobOk, String> {
    let cancelled = || r.cancel.load(Ordering::SeqCst);
    let plan = build::plan(src);
    let recorded = build::recorded_commit(dir);
    // a cancel stops a running clone or fetch (`Git::run_net`)
    let built = build::prepare_cancellable(lang, r.git, &plan, recorded.as_deref(), r.on_line, r.cancel)?;
    if cancelled() {
        return Err(build::cancelled_text(lang));
    }
    (r.cargo)(&plan.dir)?;
    if cancelled() {
        return Err(build::cancelled_text(lang));
    }
    (r.copying)();
    let commit_warning = build::copy_outputs(lang, dir, &plan.dir, &built, r.on_line)?;
    let mut warnings: Vec<String> = built.skipped.iter().map(|b| trf(lang, "msg.build_without", &[("branch", b)])).collect();
    warnings.extend(commit_warning.iter().cloned());
    let commit = format!("{} {}", built.short, built.subject);
    Ok(JobOk { msg: trf(lang, "msg.build_done", &[("commit", commit.trim())]), warnings, commit_warning })
}

/// What a first install with Branch installs: the base release `tag`, the `branch` built on
/// top, in the larp folder `dir`.
struct FirstBranch<'a> {
    tag: &'a str,
    branch: &'a str,
    dir: &'a Path,
}

/// The job of a first install with Branch chosen, in one go:
/// 1. `install_base`: the FULL package of the base release `tag` (the first install of
///    `run_install`); a failure or cancel here is the first install's own, nothing stays;
/// 2. `build`: the branch built and copied on top; a failure or cancel here keeps the release
///    install and ends with `err.first_branch_failed` / `err.first_branch_cancelled`, which
///    name the release and the way to try the build again. The cause goes in without its "nothing
///    in the larp folder changed" note (`build::without_unchanged`): the release is in it now.
///    A copy step whose restore failed (a restore pending in `dir`) reports its own error, which
///    `spawn_job` turns into the interrupted-install text;
/// 3. `save_branch`: the source saved as Branch, only after the build succeeded (until then it
///    is Release, as the first install left it). A failed save is a warning.
fn run_first_branch(
    lang: &str,
    job: &FirstBranch,
    on_line: &dyn Fn(&str),
    install_base: impl FnOnce() -> Result<JobOk, String>,
    build: impl FnOnce() -> Result<JobOk, String>,
    save_branch: impl FnOnce() -> Result<(), String>,
) -> Result<JobOk, String> {
    let tag = job.tag;
    on_line(&trf(lang, "msg.first_branch_base", &[("tag", tag)]));
    let base = install_base()?;
    on_line(&trf(lang, "msg.first_branch_build", &[("branch", job.branch)]));
    let built = build().map_err(|e| {
        if install::restore_pending(job.dir) {
            e
        } else if e == build::cancelled_text(lang) {
            trf(lang, "err.first_branch_cancelled", &[("tag", tag)])
        } else {
            trf(lang, "err.first_branch_failed", &[("tag", tag), ("e", &build::without_unchanged(lang, &e))])
        }
    })?;
    let mut warnings = base.warnings;
    warnings.extend(built.warnings);
    if let Err(e) = save_branch() {
        warnings.push(e);
    }
    Ok(JobOk {
        msg: trf(lang, "msg.first_branch_done", &[("build", &built.msg), ("tag", tag)]),
        warnings,
        commit_warning: built.commit_warning.or(base.commit_warning),
    })
}

/// Builds the source's branch and copies it into the current larp folder as a job (see
/// `start_install`). `first`: Branch was chosen before the first install; when the larp folder
/// is still a place for one, the same job first installs the base files from the newest release
/// (`run_first_branch`). Without it a build needs a larp folder.
#[tauri::command]
async fn start_build(app: AppHandle, first: Option<bool>) -> Result<bool, String> {
    let first = first.unwrap_or(false);
    let (dir, lang) = blocking(current).await?;
    let (d, l) = (dir.clone(), lang.clone());
    let Some(guard) = blocking(move || take_slot(&l, &d)).await?? else { return Ok(false) };
    CANCEL.store(false, Ordering::SeqCst);
    let (d, l) = (dir.clone(), lang.clone());
    let (src, base) = blocking(move || {
        if procs::larp_running_strict() {
            return Err(procs::running_text(&l).to_string());
        }
        let fresh = build_precheck_dir(&l, &d, first)?;
        let src = source_of(&l, &d).0;
        if fresh {
            // nothing is downloaded or created before the build could run
            let base = first_branch_ready(&l, prereq_refusal(&l, current_prereqs()), &UiGit(&l), &src, || base_release(&l, &d))?;
            return Ok((src, Some(base)));
        }
        match prereq_refusal(&l, current_prereqs()) {
            Some(e) => Err(e),
            None => Ok((src, None)),
        }
    })
    .await??;
    let Some((release, asset, _)) = base else {
        let _ = app.emit("job-cancellable", true);
        spawn_job(app, guard, lang.clone(), dir.clone(), move |app| {
            let line = |l: &str| emit_line(app, l);
            let copying = || {
                let _ = app.emit("job-cancellable", false);
            };
            let cargo = |d: &Path| build::cargo_build(&lang, d, &line, &CANCEL);
            let run = BuildRun { git: &UiGit(&lang), cancel: &CANCEL, on_line: &line, copying: &copying, cargo: &cargo };
            run_build(&lang, &dir, &src, &run)
        });
        return Ok(true);
    };
    // the folder is created and locked now, after the checks
    let (d, l) = (dir.clone(), lang.clone());
    let guard = blocking(move || prepare_fresh(&l, &d, guard)).await??;
    let held = guard.folder_lock.clone();
    let _ = app.emit("job-cancellable", true);
    spawn_job(app, guard, lang.clone(), dir.clone(), move |app| {
        let line = |l: &str| emit_line(app, l);
        let build = || {
            // the first install takes the lock again in the new folder (best effort): the build
            // needs it
            if lock(&held).is_none() {
                *lock(&held) = Some(folder_lock(&lang, &dir)?);
            }
            let _ = app.emit("job-cancellable", true);
            let copying = || {
                let _ = app.emit("job-cancellable", false);
            };
            let cargo = |d: &Path| build::cargo_build(&lang, d, &line, &CANCEL);
            let run = BuildRun { git: &UiGit(&lang), cancel: &CANCEL, on_line: &line, copying: &copying, cargo: &cargo };
            run_build(&lang, &dir, &src, &run)
        };
        run_first_branch(
            &lang,
            &FirstBranch { tag: &release.tag, branch: &src.branch, dir: &dir },
            &line,
            || run_install(app, &lang, &dir, &release, &asset, true, Some(&held)),
            build,
            || update_source(&lang, &dir, |s| s.mode = source::Mode::Branch).map(|_| ()),
        )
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
        let Some(_guard) = take_slot(&lang, &dir)? else { return Err(tr(&lang, "err.updating").to_string()) };
        if procs::larp_running_strict() {
            return Err(procs::running_text(&lang).into());
        }
        // a staging folder alone (an install killed during extraction) changed nothing; it
        // goes, and the restore below is only refused for want of a backup
        let cleared = install::clear_stale_staging(&lang, &dir)?;
        match install::restore(&lang, &dir) {
            Ok(()) => {
                set_pending_why(&dir, None);
                let _ = install::clear_stale_staging(&lang, &dir);
                // the install record follows the BUILD.txt that came back
                let tag = build_txt_tag(&dir);
                let _ = update_source(&lang, &dir, |s| s.release_tag = tag);
                Ok(())
            }
            Err(e) if cleared && e == tr(&lang, "err.nothing_to_restore") => Ok(()),
            Err(e) => {
                if install::restore_pending(&dir) {
                    set_pending_why(&dir, Some(PendingWhy::RestoreFailed(e.clone())));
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
        let Some(_guard) = take_slot(&lang, &dir)? else { return Err(tr(&lang, "err.updating").to_string()) };
        if procs::larp_running_strict() {
            return Err(procs::running_text(&lang).into());
        }
        install::discard_previous(&lang, &dir)?;
        set_pending_why(&dir, None);
        install::clear_stale_staging(&lang, &dir).map(|_| ())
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

/// Opens the fixed download page of a missing prerequisite (`build::prereq_url`: git, rust,
/// msvc, or winget's App Installer) in the default browser.
#[tauri::command]
async fn open_prereq_link(name: String) -> Result<(), String> {
    blocking(move || {
        let lang = lang();
        let url = build::prereq_url(&name).ok_or_else(|| trf(&lang, "err.unknown_link", &[("name", &name)]))?;
        crash::open_url(url).map_err(|e| trf(&lang, "err.open_chat", &[("e", &e)]))
    })
    .await?
}

/// Installs a missing prerequisite with winget (`build::winget_command`: git, rust or msvc, no
/// other command) in a new visible PowerShell window, so the user sees the progress and the UAC
/// prompts. Refused when winget is missing. The Source card checks again when the launcher gets
/// the focus back.
#[tauri::command]
async fn install_prereq_with_winget(name: String) -> Result<(), String> {
    blocking(move || {
        let lang = lang();
        let mut cmd = build::winget_console(&name).ok_or_else(|| trf(&lang, "err.unknown_link", &[("name", &name)]))?;
        if !build::check_prereqs(true).winget {
            return Err(tr(&lang, "err.winget_missing").to_string());
        }
        cmd.spawn().map(drop).map_err(|e| trf(&lang, "err.winget_start", &[("e", &e.to_string())]))
    })
    .await?
}

/// The update check of the source: Release mode compares the installed release with the list,
/// Branch mode the built tips with the remote (and lists the new commits). Its fetch goes into
/// a private ref of the build folder (see `update::branch_check`), never FETCH_HEAD, so a build
/// starting meanwhile is not affected; checks run one at a time.
#[tauri::command]
async fn check_source_updates() -> Result<update::UpdateInfo, String> {
    blocking(|| {
        let (dir, lang) = current();
        let _one = lock(&CHECK_LOCK);
        let (src, _) = source_of(&lang, &dir);
        match src.mode {
            source::Mode::Release => {
                let (all, _) = releases_of(&lang, &src, false)?;
                let vis = releases::visible(&all, releases::effective_line(&src, vendor()), src.show_test);
                Ok(update::release_check(installed_release(&dir, &src).as_deref(), &vis))
            }
            source::Mode::Branch => {
                let plan = build::plan(&src);
                update::branch_check(&lang, &UiGit(&lang), &src, local_build_of(&dir).as_ref(), &plan.dir)
            }
        }
    })
    .await?
}

// ---------------------------------------------------------------- mods

/// A catalog mod as the Mods card shows it.
#[derive(Serialize)]
struct ModRow {
    id: &'static str,
    name: &'static str,
    url: String,
    /// The host the project is on, as the UI names it (`modhost::Repo::label`).
    host: String,
    license: &'static str,
    desc_key: &'static str,
    nvidia_only: bool,
    experimental: bool,
    /// The file name in its folder.
    target: &'static str,
    /// The target with its folder, as the user reads it: `mods\worldsmith.dll`, `mfg\winmm.dll`.
    file: String,
    #[serde(flatten)]
    state: mods::ModState,
    /// Why Install is refused on this PC (an NVIDIA-only mod on another GPU); None when it may.
    gpu_block: Option<String>,
}

#[derive(Serialize)]
struct ModsInfo {
    mods: Vec<ModRow>,
    /// Other `.dll` and `.asi` files in `mods\`, listed only.
    others: Vec<String>,
}

/// The detected GPU vendor; None when no GPU was detected (nothing is refused for it).
fn known_vendor() -> Option<hardware::Vendor> {
    let hw = &hardware_cached().hw;
    (!hw.gpu_name.trim().is_empty()).then_some(hw.vendor)
}

fn mod_entry(lang: &str, id: &str) -> Result<&'static mods::ModEntry, String> {
    mods::find(id).ok_or_else(|| trf(lang, "err.mod_unknown", &[("id", id)]))
}

fn mod_record_of(dir: &Path, id: &str) -> Option<mods::ModRecord> {
    paths::mod_record(&paths::load_state(), dir, id)
}

/// Stores (Some) or forgets (None) the record of the mod `id` in `dir`.
fn save_mod_record(lang: &str, dir: &Path, id: &str, rec: Option<mods::ModRecord>) -> Result<(), String> {
    let _l = lock(&STATE_LOCK);
    let mut st = paths::load_state();
    paths::set_mod_record(&mut st, dir, id, rec);
    paths::save_state(&st).map_err(|e| trf(lang, "err.save_choice", &[("e", &e.to_string())]))
}

/// The catalog with each mod's state in the current larp folder, and the other mod files there.
/// Local only (no network); the release lists come from `mod_releases`.
#[tauri::command]
async fn list_mods() -> Result<ModsInfo, String> {
    blocking(|| {
        let (dir, lang) = current();
        need_larp(&lang, &dir)?;
        let st = paths::load_state();
        let vendor = known_vendor();
        let mut managed = Vec::new();
        let rows = mods::CATALOG
            .iter()
            .map(|m| {
                let rec = paths::mod_record(&st, &dir, m.id);
                let state = mods::mod_state(&dir, m, rec.as_ref());
                managed.extend(mods::managed_names(m, &state, rec.as_ref()));
                ModRow {
                    id: m.id,
                    name: m.name,
                    url: m.url(),
                    host: m.project().label().to_string(),
                    license: m.license,
                    desc_key: m.desc_key,
                    nvidia_only: m.nvidia_only,
                    experimental: m.experimental,
                    target: m.target(),
                    file: m.shown_target(),
                    state,
                    gpu_block: mods::gpu_check(&lang, m, vendor).err(),
                }
            })
            .collect();
        // the files of own mods are managed too (custom_mods.rs)
        managed.extend(
            custom_mods::customs_of(&st, &dir)
                .into_iter()
                .filter(|c| c.kind == custom_mods::ModKind::Mods)
                .flat_map(|c| c.files)
                .map(|f| f.name),
        );
        Ok(ModsInfo { mods: rows, others: mods::other_mod_files(&dir, &managed) })
    })
    .await?
}

/// A release of a mod, for the Mods card (newest first).
#[derive(Serialize)]
struct ModReleaseRow {
    tag: String,
    published: String,
    size: u64,
}

/// The releases of the mod `id` that have its recipe's asset (`mods::parse_releases`), cached
/// like the larp release list (`modhost::releases`; `refresh`: ask its host again
/// unless the list is younger than 30 s).
fn mod_releases_of(lang: &str, entry: &mods::ModEntry, refresh: bool) -> Result<Vec<mods::ModRelease>, String> {
    let json = modhost::releases(lang, entry.repo, None, refresh)?;
    Ok(mods::parse_releases(entry, &json))
}

#[tauri::command]
async fn mod_releases(id: String, refresh: bool) -> Result<Vec<ModReleaseRow>, String> {
    blocking(move || {
        let lang = lang();
        let entry = mod_entry(&lang, &id)?;
        Ok(mod_releases_of(&lang, entry, refresh)?
            .into_iter()
            .map(|r| ModReleaseRow { tag: r.tag, published: r.published, size: r.asset.size })
            .collect())
    })
    .await?
}

/// Downloads a release asset of a mod on `host` into the download folder (or reuses a verified
/// one).
fn mod_download(app: &AppHandle, lang: &str, host: &str, dl: &Path, id: &str, asset: &releases::Asset) -> Result<PathBuf, String> {
    if !safe_asset_name(&asset.name) {
        return Err(trf(lang, "err.download", &[("e", &asset.name)]));
    }
    let dest = dl.join(format!("mod-{id}-{}", asset.name));
    // a cached file is reused only when a sha256 can prove it is this asset (not size alone)
    if dest.is_file() && asset.sha256.is_some() && install::verify_file(lang, &dest, asset.size, asset.sha256.as_deref()).is_ok() {
        emit_line(app, &trf(lang, "msg.install_cached", &[("name", &asset.name)]));
        return Ok(dest);
    }
    emit_line(app, &trf(lang, "msg.mod_download", &[("name", &asset.name)]));
    // only GitHub names a file's checksum itself (`modhost::notes_sums`)
    if host != modhost::GITHUB && asset.sha256.is_some() {
        emit_line(app, &trf(lang, "msg.mod_sum_from_notes", &[("host", host), ("name", &asset.name)]));
    }
    let progress = |done: u64, total: u64| {
        let _ = app.emit("job-progress", JobProgress { done, total });
    };
    install::download_from(host, lang, asset, &dest, &progress, &CANCEL)?;
    Ok(dest)
}

/// The mod install job: download (sha256 required), checks, write and record (no file is left
/// unrecorded: `mods::install_downloaded`), then the mod's menu_style.ini start option.
fn run_mod_install(
    app: &AppHandle,
    lang: &str,
    dir: &Path,
    entry: &'static mods::ModEntry,
    release: &mods::ModRelease,
    repair: bool,
) -> Result<JobOk, String> {
    let dl = paths::cache_dir().ok_or_else(|| tr(lang, "err.state_path").to_string())?.join("dl");
    std::fs::create_dir_all(&dl).map_err(|e| trf(lang, "err.write_file", &[("file", &dl.display().to_string()), ("e", &e.to_string())]))?;
    let host = entry.project().host;
    let file = mod_download(app, lang, &host, &dl, entry.id, &release.asset)?;
    let sums = match &release.sums {
        Some(a) => {
            let p = mod_download(app, lang, &host, &dl, entry.id, a)?;
            let text = std::fs::read_to_string(&p).map_err(|e| trf(lang, "err.download", &[("e", &e.to_string())]))?;
            let _ = std::fs::remove_file(&p);
            Some(text)
        }
        None => None,
    };
    if CANCEL.load(Ordering::SeqCst) {
        return Err(tr(lang, "err.download_cancelled").into());
    }
    let _ = app.emit("job-cancellable", false);
    if procs::larp_running_strict() {
        return Err(procs::running_text(lang).into());
    }
    let rec = mod_record_of(dir, entry.id);
    let dl = mods::Downloaded { path: &file, asset_name: &release.asset.name, sums: sums.as_deref() };
    let save = |r: Option<&mods::ModRecord>| save_mod_record(lang, dir, entry.id, r.cloned());
    let recording = mods::Recording { old: rec.as_ref(), repair, save: &save };
    let new_rec = mods::install_downloaded(lang, dir, entry, &release.tag, &dl, &recording, &|l| emit_line(app, l))?;
    let _ = std::fs::remove_file(&file);
    let mut warnings = Vec::new();
    if entry.dir == mods::MODS_DIR {
        warnings.extend(settle_load_order(
            app,
            lang,
            dir,
            loadorder::Folder::Mods,
            rec.as_ref().map_or(&[][..], |r| &r.files),
            &new_rec.files,
        ));
    }
    // larp loads the external DLL only while its start option is on (F10's own write); only a
    // first install turns it on: after Update, Reinstall or an older version it stays as the user
    // set it (the card's experimental note says to turn it off when larp does not start)
    if let Some(key) = entry.menu_key.filter(|_| rec.is_none()) {
        if procs::larp_running_strict() {
            warnings.push(trf(lang, "msg.mod_option_not_set", &[("key", key)]));
        } else {
            match settings::set_menu_flag(lang, dir, key, "1") {
                Ok(true) => emit_line(app, &trf(lang, "msg.mod_option_on", &[("key", key)])),
                Ok(false) => emit_line(app, &trf(lang, "msg.mod_option_was_on", &[("key", key)])),
                Err(e) => warnings.push(e),
            }
        }
    }
    Ok(JobOk { msg: trf(lang, "msg.mod_installed", &[("name", entry.name), ("tag", &release.tag)]), warnings, commit_warning: None })
}

/// Installs the mod `id` (its newest release, or `tag`) into its folder of the current larp
/// folder, as a job like `start_install` (job-line, job-progress, job-cancellable, job-done).
/// `repair`: the user confirmed replacing a recorded file that was changed since, or a file
/// under the mod's own name put there by hand (kept as `.bak`). Ok(false): a
/// job already runs. Err: refused before anything started (larp runs, NVIDIA-only on another
/// GPU, a foreign file under the target name, no such release, no sha256, ...).
#[tauri::command]
async fn start_mod_install(app: AppHandle, id: String, tag: Option<String>, repair: Option<bool>) -> Result<bool, String> {
    let repair = repair.unwrap_or(false);
    let (dir, lang) = blocking(current).await?;
    let (d, l) = (dir.clone(), lang.clone());
    let Some(guard) = blocking(move || take_slot(&l, &d)).await?? else { return Ok(false) };
    CANCEL.store(false, Ordering::SeqCst);
    let (d, l) = (dir.clone(), lang.clone());
    let (entry, release) = blocking(move || {
        // a mod can set an option in larp's menu_style.ini
        need_engine(LARP)?;
        job_precheck(&l, &d, false)?;
        let entry = mod_entry(&l, &id)?;
        mods::gpu_check(&l, entry, known_vendor())?;
        mods::target_check(&l, &d, entry, mod_record_of(&d, entry.id).as_ref(), repair)?;
        let list = mod_releases_of(&l, entry, false)?;
        let release = match tag.as_deref().map(str::trim).filter(|t| !t.is_empty()) {
            Some(t) => list
                .into_iter()
                .find(|r| releases::same_tag(&r.tag, t))
                .ok_or_else(|| trf(&l, "err.mod_release_not_found", &[("name", entry.name), ("tag", t)]))?,
            None => list.into_iter().next().ok_or_else(|| trf(&l, "err.mod_no_release", &[("name", entry.name)]))?,
        };
        mods::need_checksum(&l, &release.asset)?;
        Ok::<_, String>((entry, release))
    })
    .await??;
    let _ = app.emit("job-cancellable", true);
    spawn_job(app, guard, lang.clone(), dir.clone(), move |app| run_mod_install(app, &lang, &dir, entry, &release, repair));
    Ok(true)
}

/// Deletes the mod `id` from its folder as a job: exactly the files the launcher recorded, while
/// unchanged (a changed one is kept and reported). A file it did not write (a manual install) is
/// never deleted (`err.mod_manual_delete`). A record whose files are all gone is dropped. Its menu_style.ini start
/// option stays as the user has it (a hint says what it does now). Refused while larp runs.
#[tauri::command]
async fn start_mod_delete(app: AppHandle, id: String) -> Result<bool, String> {
    let (dir, lang) = blocking(current).await?;
    let (d, l) = (dir.clone(), lang.clone());
    let Some(guard) = blocking(move || take_slot(&l, &d)).await?? else { return Ok(false) };
    CANCEL.store(false, Ordering::SeqCst);
    let (d, l) = (dir.clone(), lang.clone());
    let entry = blocking(move || {
        need_engine(LARP)?;
        job_precheck(&l, &d, false)?;
        mod_entry(&l, &id)
    })
    .await??;
    let _ = app.emit("job-cancellable", false);
    spawn_job(app, guard, lang.clone(), dir.clone(), move |app| {
        let rec = mod_record_of(&dir, entry.id);
        let done = match mods::delete(&lang, &dir, entry, rec.as_ref(), &|l| emit_line(app, l)) {
            Ok(d) => d,
            Err(e) => {
                // nothing of it is left: a stale record goes too
                if rec.is_some() && !mods::mod_state(&dir, entry, rec.as_ref()).installed {
                    let _ = save_mod_record(&lang, &dir, entry.id, None);
                }
                return Err(e);
            }
        };
        let mut warnings: Vec<String> = done.kept.iter().map(|f| trf(&lang, "msg.mod_kept", &[("file", &entry.shown(f))])).collect();
        if rec.is_some() {
            if let Err(e) = save_mod_record(&lang, &dir, entry.id, None) {
                warnings.push(e);
            }
        }
        if entry.menu_key.is_some() && !done.removed.is_empty() {
            emit_line(app, tr(&lang, "msg.mod_mfg_deleted_hint"));
        }
        Ok(JobOk { msg: trf(&lang, "msg.mod_deleted", &[("name", entry.name)]), warnings, commit_warning: None })
    });
    Ok(true)
}

/// Opens the fixed project page of the catalog mod `id` in the default browser.
#[tauri::command]
async fn open_mod_link(id: String) -> Result<(), String> {
    blocking(move || {
        let lang = lang();
        let entry = mods::find(&id).ok_or_else(|| trf(&lang, "err.unknown_link", &[("name", &id)]))?;
        crash::open_url(&entry.url()).map_err(|e| trf(&lang, "err.open_chat", &[("e", &e)]))
    })
    .await?
}

// ---------------------------------------------------------------- graphics runtimes

#[derive(Serialize)]
struct RuntimeList {
    runtimes: Vec<runtimes::Status>,
    /// An external MFG Unlocker is where larp looks for one (installed on the Mods page).
    mfg_unlocker: bool,
}

/// The graphics runtimes of the current larp folder, each file compared with the official one.
#[tauri::command]
async fn list_runtimes() -> Result<RuntimeList, String> {
    blocking(|| {
        let (dir, lang) = current();
        if !paths::is_larp_dir(&dir) {
            return Err(trf(&lang, "err.not_larp_dir", &[("p", &dir.display().to_string())]));
        }
        let mfg_unlocker =
            ["mfg/winmm.dll", "mfg/MFGUnlocker.dll", "bin/mfg/winmm.dll", "bin/mfg/MFGUnlocker.dll"].iter().any(|f| dir.join(f).is_file());
        Ok(RuntimeList { runtimes: runtimes::list(&dir, known_vendor()), mfg_unlocker })
    })
    .await?
}

/// Takes the job slot for the runtime `id` (install or removal). Ok(None): a job already runs.
async fn runtime_job(id: String) -> Result<Option<(UpdatingGuard, &'static runtimes::Runtime, PathBuf, String)>, String> {
    let (dir, lang) = blocking(current).await?;
    let (d, l) = (dir.clone(), lang.clone());
    let Some(guard) = blocking(move || take_slot(&l, &d)).await?? else { return Ok(None) };
    CANCEL.store(false, Ordering::SeqCst);
    let (d, l) = (dir.clone(), lang.clone());
    let rt = blocking(move || {
        job_precheck(&l, &d, false)?;
        runtimes::find(&id).ok_or_else(|| trf(&l, "err.mod_unknown", &[("id", &id)]))
    })
    .await??;
    Ok(Some((guard, rt, dir, lang)))
}

/// Fetches the missing and different files of the runtime `id` as a job like
/// `start_mod_install`. Ok(false): a job already runs. Refused while larp runs.
#[tauri::command]
async fn start_runtime_install(app: AppHandle, id: String) -> Result<bool, String> {
    let Some((guard, rt, dir, lang)) = runtime_job(id).await? else { return Ok(false) };
    let _ = app.emit("job-cancellable", true);
    spawn_job(app, guard, lang.clone(), dir.clone(), move |app| {
        let dl = paths::cache_dir().ok_or_else(|| tr(&lang, "err.state_path").to_string())?.join("dl");
        std::fs::create_dir_all(&dl).map_err(|e| mods::write_err(&lang, &dl, &e))?;
        let need = runtimes::status(&dir, rt, None).download;
        install::check_download_space(&lang, &dl, &dir, need)?;
        let hooks = runtimes::Hooks {
            line: &|l| emit_line(app, l),
            progress: &|done, total| {
                let _ = app.emit("job-progress", JobProgress { done, total });
            },
            cancel: &CANCEL,
            before_write: &|| {
                if CANCEL.load(Ordering::SeqCst) {
                    return Err(tr(&lang, "err.download_cancelled").into());
                }
                let _ = app.emit("job-cancellable", false);
                if procs::larp_running_strict() {
                    return Err(procs::running_text(&lang).into());
                }
                Ok(())
            },
        };
        runtimes::install(&lang, &dir, rt, &dl, &hooks)?;
        Ok(JobOk {
            msg: trf(&lang, "msg.mod_installed", &[("name", rt.name), ("tag", rt.version)]),
            warnings: Vec::new(),
            commit_warning: None,
        })
    });
    Ok(true)
}

/// Removes the optional runtime `id` (files that were changed are kept and reported).
#[tauri::command]
async fn start_runtime_delete(app: AppHandle, id: String) -> Result<bool, String> {
    let Some((guard, rt, dir, lang)) = runtime_job(id).await? else { return Ok(false) };
    if rt.included {
        return Err(trf(&lang, "err.mod_unknown", &[("id", rt.id)]));
    }
    let _ = app.emit("job-cancellable", false);
    spawn_job(app, guard, lang.clone(), dir.clone(), move |_| {
        let kept = runtimes::remove(&lang, &dir, rt)?;
        let warnings = kept.iter().map(|f| trf(&lang, "msg.mod_kept", &[("file", &format!("{}/{f}", rt.dir))])).collect();
        Ok(JobOk { msg: trf(&lang, "msg.mod_deleted", &[("name", rt.name)]), warnings, commit_warning: None })
    });
    Ok(true)
}

/// Opens the fixed project page of the runtime `id` in the default browser.
#[tauri::command]
async fn open_runtime_link(id: String) -> Result<(), String> {
    blocking(move || {
        let lang = lang();
        let rt = runtimes::find(&id).ok_or_else(|| trf(&lang, "err.unknown_link", &[("name", &id)]))?;
        crash::open_url(rt.page).map_err(|e| trf(&lang, "err.open_chat", &[("e", &e)]))
    })
    .await?
}

// ---------------------------------------------------------------- launcher self-update

/// The launcher check (the sidebar's "Nach Updates suchen" and the check at start): the newest
/// stable release of the launcher's repository against this version (`selfupdate`).
#[tauri::command]
async fn check_launcher_update(app: AppHandle, refresh: Option<bool>) -> Result<selfupdate::LauncherCheck, String> {
    blocking(move || {
        let checked = selfupdate::check(&lang(), refresh.unwrap_or(false))?;
        // why no update is offered goes to the job log (the launcher's log)
        if let Some(note) = &checked.note {
            emit_line(&app, note);
        }
        Ok(checked)
    })
    .await?
}

/// Updates the launcher to the release `tag`: downloads it next to the exe, swaps the files,
/// starts the new exe and closes this one. Refused while a job or larp runs. `page`: the exe's
/// folder is not writable, so the release page was opened in the browser instead.
#[tauri::command]
async fn install_launcher_update(app: AppHandle, tag: String) -> Result<selfupdate::Applied, String> {
    let handle = app.clone();
    let done = blocking(move || {
        let lang = lang();
        // the job slot of this process, so no install or build starts during the swap
        if UPDATING.swap(true, Ordering::SeqCst) {
            return Err(tr(&lang, "err.updating").to_string());
        }
        let _slot = UpdatingGuard { folder_lock: SharedLock::default(), remove_if_empty: None };
        let applied = selfupdate::apply(
            &lang,
            &tag,
            &|done, total| {
                let _ = handle.emit("selfupdate-progress", JobProgress { done, total });
            },
            &|| procs::larp_running_strict().then(|| procs::running_text(&lang).to_string()),
            &selfupdate::start_exe,
        )?;
        if applied == selfupdate::Applied::NotWritable {
            let url = selfupdate::release_url(&tag).unwrap_or_else(|| selfupdate::REPO_URL.to_string());
            crash::open_url(&url).map_err(|e| trf(&lang, "err.open_chat", &[("e", &e)]))?;
        }
        Ok(applied)
    })
    .await??;
    if done == selfupdate::Applied::Started {
        app.exit(0);
    }
    Ok(done)
}

/// Opens the release page of the launcher version `tag` in the browser (the update question's
/// link to the notes). Only a plain version tag gives a page.
#[tauri::command]
async fn open_launcher_release(tag: String) -> Result<(), String> {
    blocking(move || {
        let lang = lang();
        let url = selfupdate::release_url(&tag).ok_or_else(|| trf(&lang, "err.unknown_link", &[("name", &tag)]))?;
        crash::open_url(&url).map_err(|e| trf(&lang, "err.open_chat", &[("e", &e)]))
    })
    .await?
}

/// "☕ Unterstützen": opens the fixed Buy Me a Coffee page (`selfupdate::SUPPORT_URL`); no URL
/// comes from the UI.
#[tauri::command]
async fn open_support_link() -> Result<(), String> {
    blocking(|| {
        let lang = lang();
        crash::open_url(selfupdate::SUPPORT_URL).map_err(|e| trf(&lang, "err.open_chat", &[("e", &e)]))
    })
    .await?
}

// ---------------------------------------------------------------- mod load order (loadorder.rs)

/// Saves launcher.json for the load order (the caller holds `STATE_LOCK`).
fn save_state_locked(lang: &str, st: &paths::LauncherState) -> Result<(), String> {
    paths::save_state(st).map_err(|e| trf(lang, "err.save_choice", &[("e", &e.to_string())]))
}

/// After a mod install into `mods\` or an own VISE plugin's install (inside its job):
/// `loadorder::settle`. Warnings only.
fn settle_load_order(
    app: &AppHandle,
    lang: &str,
    dir: &Path,
    folder: loadorder::Folder,
    old: &[mods::ModFile],
    new: &[mods::ModFile],
) -> Vec<String> {
    let _l = lock(&STATE_LOCK);
    let mut st = paths::load_state();
    loadorder::settle(lang, dir, folder, (old, new), &mut st, &|s| save_state_locked(lang, s), &|l| emit_line(app, l))
}

/// The files larp loads from `mods\`, in its order (`loadorder::view`). Local only.
#[tauri::command]
async fn get_load_order() -> Result<loadorder::View, String> {
    load_order_view(loadorder::Folder::Mods).await
}

/// The VISE plugins VISE loads from `bin\plugins\`, in its order (`loadorder::view`). Local only.
#[tauri::command]
async fn get_vise_load_order() -> Result<loadorder::View, String> {
    load_order_view(loadorder::Folder::VisePlugins).await
}

async fn load_order_view(folder: loadorder::Folder) -> Result<loadorder::View, String> {
    blocking(move || {
        let (dir, lang) = current();
        need_larp(&lang, &dir)?;
        Ok(loadorder::view(&paths::load_state(), &dir, folder))
    })
    .await?
}

/// What a move did: the new list, and whether it is the order asked for.
#[derive(Serialize)]
struct LoadOrderMoved {
    view: loadorder::View,
    exact: bool,
}

/// Moves the launcher's mod file `file` one place up or down by renaming the managed files
/// (`loadorder::move_file`). Refused while larp runs or a job runs.
#[tauri::command]
async fn move_load_order(file: String, up: bool) -> Result<LoadOrderMoved, String> {
    move_in_order(loadorder::Folder::Mods, file, up).await
}

/// Moves the own VISE plugin `file` (an `.asi` in `bin\plugins\`) one place up or down in the
/// order VISE loads in (`loadorder::move_file`). Refused while larp runs or a job runs.
#[tauri::command]
async fn move_vise_load_order(file: String, up: bool) -> Result<LoadOrderMoved, String> {
    move_in_order(loadorder::Folder::VisePlugins, file, up).await
}

async fn move_in_order(folder: loadorder::Folder, file: String, up: bool) -> Result<LoadOrderMoved, String> {
    blocking(move || {
        need_engine(LARP)?;
        let (dir, lang) = current();
        need_larp(&lang, &dir)?;
        let Some(_guard) = take_slot(&lang, &dir)? else { return Err(tr(&lang, "err.updating").to_string()) };
        if procs::larp_running_strict() {
            return Err(procs::running_text(&lang).to_string());
        }
        let _l = lock(&STATE_LOCK);
        let mut st = paths::load_state();
        let exact = loadorder::move_file(&lang, &dir, folder, &mut st, &file, up, &|s| save_state_locked(&lang, s))?;
        Ok(LoadOrderMoved { view: loadorder::view(&st, &dir, folder), exact })
    })
    .await?
}

// ---------------------------------------------------------------- own mods, VISE, mod updates

/// Stores (Some) or forgets (None) the own mod `repo` of `dir` in launcher.json.
fn save_custom(lang: &str, dir: &Path, repo: &str, rec: Option<custom_mods::CustomMod>) -> Result<(), String> {
    let _l = lock(&STATE_LOCK);
    let mut st = paths::load_state();
    custom_mods::set_custom(&mut st, dir, repo, rec);
    paths::save_state(&st).map_err(|e| trf(lang, "err.save_choice", &[("e", &e.to_string())]))
}

/// Stores (Some) or forgets (None) the VISE record of `dir` in launcher.json.
fn save_bundle(lang: &str, dir: &Path, rec: Option<bundle::BundleRecord>) -> Result<(), String> {
    let _l = lock(&STATE_LOCK);
    let mut st = paths::load_state();
    bundle::set_record(&mut st, dir, rec);
    paths::save_state(&st).map_err(|e| trf(lang, "err.save_choice", &[("e", &e.to_string())]))
}

/// An own mod as the Mods page shows it.
#[derive(Serialize)]
struct CustomRow {
    id: String,
    repo: String,
    url: String,
    /// The host the project is on, as the UI names it (`modhost::Repo::label`).
    host: String,
    /// The asset name pattern the update check follows.
    asset: String,
    /// The recorded files as the user reads them: `mods\cool.dll`, `bin\plugins\x.asi`.
    files: Vec<String>,
    /// `mods` or `vise_plugin`.
    kind: custom_mods::ModKind,
    /// A VISE plugin's switch (its `.asi` not in `plugins\.disabled\`); always true otherwise.
    enabled: bool,
    #[serde(flatten)]
    state: mods::ModState,
}

/// VISE as its card shows it.
#[derive(Serialize)]
struct ViseRow {
    id: &'static str,
    name: &'static str,
    url: String,
    license: &'static str,
    /// Own VISE plugins with recorded files: they stay when VISE is deleted.
    plugins: usize,
    /// The scripts of `bin\scripts\` and its `.disabled\` (vise_scripts.rs).
    scripts: Vec<vise_scripts::ScriptInfo>,
    /// The unchanged demo trainer was switched off just now, once (`bundle::trainer_off_once`).
    trainer_switched_off: bool,
    #[serde(flatten)]
    state: bundle::BundleState,
}

/// The keys of the PC mapping (controls.ini) with their action, for the scripts' conflicts;
/// none when the file cannot be read.
fn bound_keys(lang: &str, dir: &Path) -> Vec<(String, String)> {
    let Ok((view, _)) = controls::load_file(lang, dir) else { return Vec::new() };
    view.bindings
        .iter()
        .flat_map(|b| b.keys.iter().map(move |k| (controls::normalize_key(k).unwrap_or_else(|| k.clone()), b.action.to_string())))
        .collect()
}

/// `bundle::trainer_off_once` while nothing else runs (no job, larp not running): otherwise, and
/// on an error, it waits for the next list. Ok(true): switched off now.
fn trainer_off_once_now(lang: &str, dir: &Path) -> bool {
    if !bundle::record_of(&paths::load_state(), dir).is_some_and(|r| !r.trainer_checked) || procs::larp_running_strict() {
        return false;
    }
    let Ok(Some(_guard)) = take_slot(lang, dir) else { return false };
    let _l = lock(&STATE_LOCK);
    let mut st = paths::load_state();
    bundle::trainer_off_once(lang, dir, &mut st, &|s| save_state_locked(lang, s)).unwrap_or(false)
}

#[derive(Serialize)]
struct ModsExtra {
    custom: Vec<CustomRow>,
    vise: ViseRow,
}

/// The own mods and VISE with their state in the current larp folder. Local only.
#[tauri::command]
async fn list_mods_extra() -> Result<ModsExtra, String> {
    blocking(|| {
        let (dir, lang) = current();
        need_larp(&lang, &dir)?;
        let trainer_switched_off = trainer_off_once_now(&lang, &dir);
        let st = paths::load_state();
        let customs = custom_mods::customs_of(&st, &dir);
        let plugins = customs.iter().filter(|c| c.kind == custom_mods::ModKind::VisePlugin && !c.files.is_empty()).count();
        let custom = customs
            .into_iter()
            .map(|c| CustomRow {
                id: c.id(),
                url: custom_mods::repo_url(&c.repo),
                host: modhost::Repo::from_key(&c.repo).label().to_string(),
                files: c.files.iter().map(|f| custom_mods::shown_in(c.kind, &mods::display_name(&f.name))).collect(),
                state: custom_mods::custom_state(&dir, &c),
                enabled: custom_mods::plugin_enabled(&dir, &c),
                kind: c.kind,
                repo: c.repo,
                asset: c.asset,
            })
            .collect();
        let rec = bundle::record_of(&st, &dir);
        let vise = ViseRow {
            id: bundle::VISE_ID,
            name: bundle::VISE_NAME,
            url: bundle::url(),
            license: bundle::VISE_LICENSE,
            plugins,
            scripts: vise_scripts::list_scripts(&dir, &bound_keys(&lang, &dir)),
            trainer_switched_off,
            state: bundle::bundle_state(&dir, rec.as_ref()),
        };
        Ok(ModsExtra { custom, vise })
    })
    .await?
}

/// An asset the add dialog offers.
#[derive(Serialize)]
struct LookupAsset {
    name: String,
    size: u64,
    /// The asset's digest or the release's checksum list can check it.
    checked: bool,
}

/// The newest release of a repo the user wants to add.
#[derive(Serialize)]
struct CustomLookup {
    repo: String,
    url: String,
    tag: String,
    published: String,
    assets: Vec<LookupAsset>,
}

/// The project (`modhost`) of the user's address, refused for a curated mod or one in the list with files
/// (an entry without files, e.g. added by a lookup whose install failed, may be added again).
fn custom_new_repo(lang: &str, dir: &Path, input: &str) -> Result<String, String> {
    let repo = modhost::parse_input(lang, input)?;
    if let Some(name) = custom_mods::curated_conflict(&repo) {
        return Err(trf(lang, "err.mod_custom_curated", &[("name", name)]));
    }
    if custom_mods::custom_of(&paths::load_state(), dir, &repo).is_some_and(|c| !c.files.is_empty()) {
        return Err(trf(lang, "err.mod_custom_exists", &[("repo", &repo)]));
    }
    Ok(repo)
}

/// Reads the newest release of the project the user typed (`modhost::parse_input`) and its `.dll`, `.asi` and `.zip` assets. A repo not in the list yet is stored
/// as a not installed entry (`custom_mods::lookup_entry`), so its row shows at once and stays
/// when the install fails.
#[tauri::command]
async fn custom_mod_lookup(input: String) -> Result<CustomLookup, String> {
    blocking(move || {
        let (dir, lang) = current();
        need_larp(&lang, &dir)?;
        let repo = custom_new_repo(&lang, &dir, &input)?;
        let known = custom_mods::custom_of(&paths::load_state(), &dir, &repo);
        let forge = match known.as_ref().and_then(|c| c.forge) {
            Some(f) => Some(f),
            None => modhost::detect(&lang, &repo)?,
        };
        let r = custom_mods::newest(&lang, &repo, &modhost::releases_or_files(&lang, &repo, forge, true)?)?;
        if known.is_none() {
            save_custom(&lang, &dir, &repo, Some(custom_mods::lookup_entry(&repo, forge, &r)))?;
        }
        let sums = r.sums.is_some();
        Ok(CustomLookup {
            url: custom_mods::repo_url(&repo),
            repo,
            tag: r.tag,
            published: r.published,
            assets: r.assets.into_iter().map(|a| LookupAsset { checked: sums || a.sha256.is_some(), name: a.name, size: a.size }).collect(),
        })
    })
    .await?
}

/// The install job of an own mod: download (and the checksum list), checks, write and record.
fn run_custom_install(
    app: &AppHandle,
    lang: &str,
    dir: &Path,
    repo: &str,
    release: &custom_mods::CustomRelease,
    asset: &releases::Asset,
    // replace changed recorded files; the user picked the asset (it sets the stored pattern)
    (repair, picked): (bool, bool),
) -> Result<JobOk, String> {
    let dl = paths::cache_dir().ok_or_else(|| tr(lang, "err.state_path").to_string())?.join("dl");
    std::fs::create_dir_all(&dl).map_err(|e| trf(lang, "err.write_file", &[("file", &dl.display().to_string()), ("e", &e.to_string())]))?;
    // no host and no project path holds a "+", so two projects cannot collide
    let id = format!("custom-{}", repo.replace('/', "+"));
    let host = modhost::Repo::from_key(repo).host;
    let file = if modgit::is_blob(&asset.url) {
        if !safe_asset_name(&asset.name) {
            return Err(trf(lang, "err.download", &[("e", &asset.name)]));
        }
        emit_line(app, &trf(lang, "msg.mod_download", &[("name", &asset.name)]));
        let dest = dl.join(format!("mod-{id}-{}", asset.name));
        modgit::fetch(lang, &modhost::Repo::from_key(repo), asset, &dest, &CANCEL)?;
        dest
    } else {
        mod_download(app, lang, &host, &dl, &id, asset)?
    };
    let sums = match &release.sums {
        Some(a) => {
            let p = mod_download(app, lang, &host, &dl, &id, a)?;
            let text = std::fs::read_to_string(&p).map_err(|e| trf(lang, "err.download", &[("e", &e.to_string())]))?;
            let _ = std::fs::remove_file(&p);
            Some(text)
        }
        None => None,
    };
    if CANCEL.load(Ordering::SeqCst) {
        return Err(tr(lang, "err.download_cancelled").into());
    }
    let _ = app.emit("job-cancellable", false);
    let download = custom_mods::files_from_download(lang, &file, &asset.name, sums.as_deref())?;
    if download.kind == custom_mods::ModKind::VisePlugin {
        emit_line(app, &trf(lang, "msg.mod_vise_plugin", &[("name", repo)]));
    }
    if !download.skipped.is_empty() {
        emit_line(app, &custom_mods::skipped_line(lang, &download.skipped));
    }
    if asset.sha256.is_none() && sums.is_none() {
        emit_line(app, &trf(lang, "msg.mod_custom_unchecked", &[("name", &asset.name)]));
    }
    if procs::larp_running_strict() {
        return Err(procs::running_text(lang).into());
    }
    let st = paths::load_state();
    let old = custom_mods::custom_of(&st, dir, repo);
    // the asset the user picked sets the pattern; else the stored one (if there is one)
    let pattern = match old.as_ref().map(|o| o.asset.clone()).filter(|a| !picked && !a.is_empty()) {
        Some(a) => a,
        None => custom_mods::asset_pattern_for(&asset.name, &release.tag),
    };
    let protected = match download.kind {
        custom_mods::ModKind::VisePlugin => custom_mods::vise_protected(bundle::record_of(&st, dir).as_ref()),
        custom_mods::ModKind::Mods => Vec::new(),
    };
    let save = |r: Option<&custom_mods::CustomMod>| match r {
        Some(r) => save_custom(lang, dir, repo, Some(r.clone())),
        // put back what was there (an add that failed leaves no entry)
        None => save_custom(lang, dir, repo, None),
    };
    let ci = custom_mods::CustomInstall {
        repo,
        pattern: &pattern,
        tag: &release.tag,
        old: old.as_ref(),
        repair,
        save: &save,
        kind: download.kind,
        protected: &protected,
    };
    let rec = custom_mods::install_custom(lang, dir, &download.files, &ci, &|l| emit_line(app, l))?;
    let _ = std::fs::remove_file(&file);
    // a VISE plugin's files the user changed stay: named
    let mut warnings: Vec<String> = custom_mods::custom_state(dir, &rec)
        .changed
        .iter()
        .map(|f| trf(lang, "msg.mod_kept", &[("file", &custom_mods::shown_in(rec.kind, f))]))
        .collect();
    let folder = match rec.kind {
        custom_mods::ModKind::Mods => loadorder::Folder::Mods,
        custom_mods::ModKind::VisePlugin => loadorder::Folder::VisePlugins,
    };
    let old_files = old.as_ref().filter(|o| o.kind == rec.kind).map_or(&[][..], |o| &o.files);
    warnings.extend(settle_load_order(app, lang, dir, folder, old_files, &rec.files));
    Ok(JobOk { msg: trf(lang, "msg.mod_installed", &[("name", repo), ("tag", &release.tag)]), warnings, commit_warning: None })
}

/// Installs an own mod as a job. `asset`: the asset the user picked when adding the repo (the
/// repo must not be in the list yet); None: the newest release's asset that fits the stored
/// pattern (update or reinstall of a listed one). `trust`: the user ticked "Ich vertraue diesem
/// Mod" for an asset that cannot be checked. `repair`: replace recorded files changed since.
#[tauri::command]
async fn start_custom_mod_install(
    app: AppHandle,
    repo: String,
    asset: Option<String>,
    trust: Option<bool>,
    repair: Option<bool>,
) -> Result<bool, String> {
    let (trust, repair) = (trust.unwrap_or(false), repair.unwrap_or(false));
    let (dir, lang) = blocking(current).await?;
    let (d, l) = (dir.clone(), lang.clone());
    let Some(guard) = blocking(move || take_slot(&l, &d)).await?? else { return Ok(false) };
    CANCEL.store(false, Ordering::SeqCst);
    let (d, l) = (dir.clone(), lang.clone());
    let picked = asset.as_deref().is_some_and(|a| !a.trim().is_empty());
    let (repo, release, chosen) = blocking(move || {
        need_engine(LARP)?;
        job_precheck(&l, &d, false)?;
        let (repo, release, chosen) = match asset.as_deref().map(str::trim).filter(|a| !a.is_empty()) {
            Some(name) => {
                let repo = custom_new_repo(&l, &d, &repo)?;
                let forge = custom_mods::custom_of(&paths::load_state(), &d, &repo).and_then(|c| c.forge);
                let r = custom_mods::newest(&l, &repo, &modhost::releases_or_files(&l, &repo, forge, false)?)?;
                let a = r
                    .assets
                    .iter()
                    .find(|a| a.name == name)
                    .cloned()
                    .ok_or_else(|| trf(&l, "err.mod_custom_asset_gone", &[("asset", name), ("tag", &r.tag)]))?;
                (repo, r, a)
            }
            None => {
                let entry = custom_mods::custom_of(&paths::load_state(), &d, repo.trim())
                    .ok_or_else(|| trf(&l, "err.mod_custom_unknown", &[("repo", repo.trim())]))?;
                let list = custom_mods::parse_releases(&modhost::releases_or_files(&l, &entry.repo, entry.forge, false)?);
                let (r, a) = custom_mods::latest_matching(&list, &entry.asset).map(|(r, a)| (r.clone(), a.clone())).ok_or_else(|| {
                    // added from a release with several files, none picked yet
                    let key = if entry.asset.is_empty() && !list.is_empty() { "err.mod_custom_pick" } else { "err.mod_custom_no_release" };
                    trf(&l, key, &[("repo", &entry.repo)])
                })?;
                (entry.repo, r, a)
            }
        };
        custom_mods::need_trust(&l, &chosen.name, chosen.sha256.is_some() || release.sums.is_some(), trust)?;
        Ok::<_, String>((repo, release, chosen))
    })
    .await??;
    let _ = app.emit("job-cancellable", true);
    spawn_job(app, guard, lang.clone(), dir.clone(), move |app| {
        run_custom_install(app, &lang, &dir, &repo, &release, &chosen, (repair, picked))
    });

    Ok(true)
}

/// Deletes an own mod's recorded files as a job (a changed one is kept and reported). `forget`:
/// "Aus Liste entfernen", the entry goes too; else it stays without files.
#[tauri::command]
async fn start_custom_mod_delete(app: AppHandle, repo: String, forget: bool) -> Result<bool, String> {
    let (dir, lang) = blocking(current).await?;
    let (d, l) = (dir.clone(), lang.clone());
    let Some(guard) = blocking(move || take_slot(&l, &d)).await?? else { return Ok(false) };
    CANCEL.store(false, Ordering::SeqCst);
    let (d, l) = (dir.clone(), lang.clone());
    let entry = blocking(move || {
        need_engine(LARP)?;
        job_precheck(&l, &d, false)?;
        custom_mods::custom_of(&paths::load_state(), &d, repo.trim())
            .ok_or_else(|| trf(&l, "err.mod_custom_unknown", &[("repo", repo.trim())]))
    })
    .await??;
    let _ = app.emit("job-cancellable", false);
    spawn_job(app, guard, lang.clone(), dir.clone(), move |app| {
        let done = custom_mods::delete_custom(&lang, &dir, &entry, &|l| emit_line(app, l))?;
        let mut warnings: Vec<String> =
            done.kept.iter().map(|f| trf(&lang, "msg.mod_kept", &[("file", &custom_mods::shown_in(entry.kind, f))])).collect();
        let rec = (!forget).then(|| custom_mods::CustomMod { tag: None, files: Vec::new(), ..entry.clone() });
        if let Err(e) = save_custom(&lang, &dir, &entry.repo, rec) {
            warnings.push(e);
        }
        Ok(JobOk { msg: trf(&lang, "msg.mod_deleted", &[("name", &entry.repo)]), warnings, commit_warning: None })
    });
    Ok(true)
}

/// The switch of an own VISE plugin: moves its `.asi` files to `bin\plugins\.disabled\` (off)
/// or back (on). Refused while larp runs or a job runs.
#[tauri::command]
async fn set_custom_plugin_enabled(repo: String, on: bool) -> Result<(), String> {
    blocking(move || {
        need_engine(LARP)?;
        let (dir, lang) = current();
        need_larp(&lang, &dir)?;
        let Some(_guard) = take_slot(&lang, &dir)? else { return Err(tr(&lang, "err.updating").to_string()) };
        if procs::larp_running_strict() {
            return Err(procs::running_text(&lang).to_string());
        }
        let entry = custom_mods::custom_of(&paths::load_state(), &dir, repo.trim())
            .ok_or_else(|| trf(&lang, "err.mod_custom_unknown", &[("repo", repo.trim())]))?;
        custom_mods::set_plugin_enabled(&lang, &dir, &entry, on)
    })
    .await?
}

/// PortWatch's mod directory (`catalog`), when the user opens it on the Mods page.
#[tauri::command]
async fn mod_catalog(refresh: bool) -> Result<Vec<catalog::Entry>, String> {
    blocking(move || catalog::list(&lang(), refresh)).await?
}

/// Opens the project page of the directory's entry `repo`, or without one the directory itself.
#[tauri::command]
async fn open_catalog_link(repo: Option<String>) -> Result<(), String> {
    blocking(move || {
        let lang = lang();
        let url = match repo {
            None => catalog::PAGE.to_string(),
            Some(r) => catalog::list(&lang, false)?
                .into_iter()
                .find(|e| e.repo == r)
                .map(|e| modhost::Repo::from_key(&e.repo).url())
                .ok_or_else(|| trf(&lang, "err.unknown_link", &[("name", &r)]))?,
        };
        crash::open_url(&url).map_err(|e| trf(&lang, "err.open_chat", &[("e", &e)]))
    })
    .await?
}

/// Opens the project page of the listed own mod `repo`.
#[tauri::command]
async fn open_custom_mod_link(repo: String) -> Result<(), String> {
    blocking(move || {
        let (dir, lang) = current();
        let entry = custom_mods::custom_of(&paths::load_state(), &dir, repo.trim())
            .ok_or_else(|| trf(&lang, "err.unknown_link", &[("name", repo.trim())]))?;
        crash::open_url(&custom_mods::repo_url(&entry.repo)).map_err(|e| trf(&lang, "err.open_chat", &[("e", &e)]))
    })
    .await?
}

/// "Nach Updates suchen" on the Mods page: every installed mod (catalog, own, VISE) against its
/// repo's newest fitting release, one request per repo (refresh, with the cache's 30 s floor),
/// an error per row. Installs nothing.
#[tauri::command]
async fn check_mod_updates() -> Result<Vec<custom_mods::UpdateRow>, String> {
    blocking(|| {
        let (dir, lang) = current();
        need_larp(&lang, &dir)?;
        let st = paths::load_state();
        let mut items = Vec::new();
        for m in mods::CATALOG {
            let rec = paths::mod_record(&st, &dir, m.id);
            let state = mods::mod_state(&dir, m, rec.as_ref());
            if state.installed {
                items.push(custom_mods::UpdateItem {
                    id: m.id.into(),
                    repo: m.repo.into(),
                    forge: None,
                    installed: state.tag,
                    rule: custom_mods::Rule::Curated(m),
                });
            }
        }
        // every listed own mod: one deleted or missing a file gets its newest release too, so
        // its row can install or repair it (installed None never counts as an update)
        items.extend(custom_mods::update_items(&dir, &custom_mods::customs_of(&st, &dir)));
        let rec = bundle::record_of(&st, &dir);
        let vs = bundle::bundle_state(&dir, rec.as_ref());
        if vs.installed {
            items.push(custom_mods::UpdateItem {
                id: bundle::VISE_ID.into(),
                repo: bundle::VISE_REPO.into(),
                forge: None,
                installed: vs.tag,
                rule: custom_mods::Rule::Bundle,
            });
        }
        Ok(custom_mods::check_updates(&items, &mut |it| match it.rule {
            custom_mods::Rule::Custom(_) => modhost::releases_or_files(&lang, &it.repo, it.forge, true),
            _ => modhost::releases(&lang, &it.repo, it.forge, true),
        }))
    })
    .await?
}

/// The newest VISE release, for its card.
#[derive(Serialize)]
struct ViseRelease {
    tag: String,
    published: String,
    size: u64,
}

fn vise_releases(lang: &str, refresh: bool) -> Result<Vec<bundle::BundleRelease>, String> {
    let (owner, repo) = bundle::VISE_REPO.split_once('/').unwrap_or((bundle::VISE_REPO, ""));
    Ok(bundle::parse_releases(&releases::fetch_repo_releases(lang, owner, repo, refresh)?))
}

#[tauri::command]
async fn vise_release(refresh: bool) -> Result<Option<ViseRelease>, String> {
    blocking(move || {
        let lang = lang();
        Ok(vise_releases(&lang, refresh)?.into_iter().next().map(|r| ViseRelease {
            tag: r.tag,
            published: r.published,
            size: r.asset.size,
        }))
    })
    .await?
}

/// The VISE install job: download zip and SHA256SUMS.txt, check (`bundle::prepare`), write and
/// record under `bin\`.
fn run_vise_install(
    app: &AppHandle,
    lang: &str,
    dir: &Path,
    release: &bundle::BundleRelease,
    confirm_proxy: bool,
) -> Result<JobOk, String> {
    let dl = paths::cache_dir().ok_or_else(|| tr(lang, "err.state_path").to_string())?.join("dl");
    std::fs::create_dir_all(&dl).map_err(|e| trf(lang, "err.write_file", &[("file", &dl.display().to_string()), ("e", &e.to_string())]))?;
    let file = mod_download(app, lang, modhost::GITHUB, &dl, bundle::VISE_ID, &release.asset)?;
    let p = mod_download(app, lang, modhost::GITHUB, &dl, bundle::VISE_ID, &release.sums)?;
    let sums = std::fs::read_to_string(&p).map_err(|e| trf(lang, "err.download", &[("e", &e.to_string())]))?;
    let _ = std::fs::remove_file(&p);
    if CANCEL.load(Ordering::SeqCst) {
        return Err(tr(lang, "err.download_cancelled").into());
    }
    let _ = app.emit("job-cancellable", false);
    let prep = bundle::prepare(lang, &file, &release.asset.name, &sums)?;
    emit_line(app, &trf(lang, "msg.mod_sums_ok", &[("name", &release.asset.name)]));
    if procs::larp_running_strict() {
        return Err(procs::running_text(lang).into());
    }
    let old = bundle::record_of(&paths::load_state(), dir);
    let save = |r: Option<&bundle::BundleRecord>| save_bundle(lang, dir, r.cloned());
    let inst = bundle::Install { tag: &release.tag, old: old.as_ref(), confirm_proxy, save: &save };
    let done = bundle::install_bundle(lang, dir, &prep, &inst, &|l| emit_line(app, l))?;
    let _ = std::fs::remove_file(&file);
    let warnings =
        done.kept.iter().map(|f| trf(lang, "msg.mod_kept", &[("file", &format!("{}\\{}", bundle::BIN, f.replace('/', "\\")))])).collect();
    Ok(JobOk {
        msg: trf(lang, "msg.mod_installed", &[("name", bundle::VISE_NAME), ("tag", &done.record.tag)]),
        warnings,
        commit_warning: None,
    })
}

/// Installs or updates VISE (its newest release) as a job. `confirm_proxy`: the user confirmed
/// moving a foreign `bin\xinput1_4.dll` to `xinput1_4.dll.pre-vise.bak`.
#[tauri::command]
async fn start_vise_install(app: AppHandle, confirm_proxy: Option<bool>) -> Result<bool, String> {
    let confirm_proxy = confirm_proxy.unwrap_or(false);
    let (dir, lang) = blocking(current).await?;
    let (d, l) = (dir.clone(), lang.clone());
    let Some(guard) = blocking(move || take_slot(&l, &d)).await?? else { return Ok(false) };
    CANCEL.store(false, Ordering::SeqCst);
    let (d, l) = (dir.clone(), lang.clone());
    let release = blocking(move || {
        need_engine(LARP)?;
        job_precheck(&l, &d, false)?;
        let rec = bundle::record_of(&paths::load_state(), &d);
        let st = bundle::bundle_state(&d, rec.as_ref());
        // switched off, the update goes to xinput1_4.dll.off and a foreign proxy stays
        if st.proxy_foreign && !st.disabled && !confirm_proxy {
            return Err(tr(&l, "err.vise_proxy_foreign").to_string());
        }
        vise_releases(&l, false)?.into_iter().next().ok_or_else(|| tr(&l, "err.vise_no_release").to_string())
    })
    .await??;
    let _ = app.emit("job-cancellable", true);
    spawn_job(app, guard, lang.clone(), dir.clone(), move |app| run_vise_install(app, &lang, &dir, &release, confirm_proxy));
    Ok(true)
}

/// Removes VISE as a job: the recorded unchanged files; changed ones stay and are named; a
/// foreign proxy that was moved aside comes back.
#[tauri::command]
async fn start_vise_delete(app: AppHandle) -> Result<bool, String> {
    let (dir, lang) = blocking(current).await?;
    let (d, l) = (dir.clone(), lang.clone());
    let Some(guard) = blocking(move || take_slot(&l, &d)).await?? else { return Ok(false) };
    CANCEL.store(false, Ordering::SeqCst);
    let (d, l) = (dir.clone(), lang.clone());
    let rec = blocking(move || {
        need_engine(LARP)?;
        job_precheck(&l, &d, false)?;
        bundle::record_of(&paths::load_state(), &d).ok_or_else(|| trf(&l, "err.mod_not_installed", &[("name", bundle::VISE_NAME)]))
    })
    .await??;
    let _ = app.emit("job-cancellable", false);
    spawn_job(app, guard, lang.clone(), dir.clone(), move |app| {
        let done = bundle::remove_bundle(&lang, &dir, &rec, &|l| emit_line(app, l))?;
        let mut warnings: Vec<String> = done
            .kept
            .iter()
            .map(|f| trf(&lang, "msg.mod_kept", &[("file", &format!("{}\\{}", bundle::BIN, f.replace('/', "\\")))]))
            .collect();
        if let Err(e) = save_bundle(&lang, &dir, None) {
            warnings.push(e);
        }
        Ok(JobOk { msg: trf(&lang, "msg.mod_deleted", &[("name", bundle::VISE_NAME)]), warnings, commit_warning: None })
    });
    Ok(true)
}

/// VISE's switch: renames its `bin\xinput1_4.dll` to `.off` (off) or back (on). Refused while
/// larp runs or a job runs.
#[tauri::command]
async fn set_vise_enabled(on: bool) -> Result<(), String> {
    blocking(move || {
        need_engine(LARP)?;
        let (dir, lang) = current();
        need_larp(&lang, &dir)?;
        let Some(_guard) = take_slot(&lang, &dir)? else { return Err(tr(&lang, "err.updating").to_string()) };
        if procs::larp_running_strict() {
            return Err(procs::running_text(&lang).to_string());
        }
        let rec = bundle::record_of(&paths::load_state(), &dir)
            .ok_or_else(|| trf(&lang, "err.mod_not_installed", &[("name", bundle::VISE_NAME)]))?;
        bundle::set_enabled(&lang, &dir, &rec, on)
    })
    .await?
}

/// A VISE script's switch: moves `bin\scripts\<name>` to `scripts\.disabled\` (off) or back
/// (on), never over an existing file. Refused while larp runs or a job runs.
#[tauri::command]
async fn set_vise_script_enabled(name: String, on: bool) -> Result<(), String> {
    blocking(move || {
        need_engine(LARP)?;
        let (dir, lang) = current();
        need_larp(&lang, &dir)?;
        let Some(_guard) = take_slot(&lang, &dir)? else { return Err(tr(&lang, "err.updating").to_string()) };
        if procs::larp_running_strict() {
            return Err(procs::running_text(&lang).to_string());
        }
        vise_scripts::set_script_enabled(&lang, &dir, &name, on)
    })
    .await?
}

/// Opens VISE's GitHub page (`which` = "github").
#[tauri::command]
async fn open_vise_link(which: String) -> Result<(), String> {
    blocking(move || {
        let lang = lang();
        let url = match which.as_str() {
            "github" => bundle::url(),
            _ => return Err(trf(&lang, "err.unknown_link", &[("name", &which)])),
        };
        crash::open_url(&url).map_err(|e| trf(&lang, "err.open_chat", &[("e", &e)]))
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
/// `no_mods`: this start only, with `LARP_NO_MODS=1` (the start card's "start without mods").
/// `no_safe`: a normal start although the last run did not end cleanly.
#[tauri::command]
async fn play(app: AppHandle, no_mods: Option<bool>, no_safe: Option<bool>) -> Result<presentmon::Start, String> {
    blocking(move || start_larp(app, no_mods.unwrap_or(false), no_safe.unwrap_or(false), false)).await?
}

/// PLAY and the shader preparation.
fn start_larp(app: AppHandle, no_mods: bool, no_safe: bool, prepare: bool) -> Result<presentmon::Start, String> {
    let st = paths::load_state();
    let (dir, lang) = (larp_dir(&st), st.lang().to_string());
    if UPDATING.load(Ordering::SeqCst) {
        return Err(tr(&lang, "err.updating").into());
    }
    need_larp(&lang, &dir)?;
    // the start writes larp's settings
    engine_or_err(&st, &dir, LARP)?;
    if joblock::held_elsewhere(&dir) {
        return Err(tr(&lang, "err.other_launcher").into());
    }
    if procs::larp_running() || lock(&PREPARING).is_some() {
        return Err(procs::running_text(&lang).into());
    }
    if no_safe {
        prepare::skip_safe_mode(&paths::larp_cache_dir(&dir));
    }
    migrate(&dir);
    let run = RUN.fetch_add(1, Ordering::SeqCst) + 1;
    let install = dir.clone();
    let ended = dir.clone();
    let ended_app = app.clone();
    // a preparation reported as stuck that ends after all: the user has heard about it
    let reported = Arc::new(AtomicBool::new(false));
    let was_reported = Arc::clone(&reported);
    let on_end = move |code: Option<i32>| {
        debugmode::end(&ended);
        if prepare::all_made(&play_log_text(&ended)) {
            prepare::note_ready(&ended, &prepare::build_of(&ended), launch::unix_now());
        }
        if prepare {
            was_reported.store(!end_preparation(&ended_app, &ended, run, code), Ordering::SeqCst);
            return;
        }
        store_title_values(&ended);
        auto_backup_after_run(&ended_app, &ended);
        logs::after_run(&ended_app, &ended);
    };
    let mode =
        launch::Mode { no_mods, prepare, frames: if prepare { None } else { frame_recorder(&st) }, screen: game_screen(&st, prepare) };
    // held until the preparation is noted, so its end (on another thread) finds it
    let mut preparing = lock(&PREPARING);
    let failed_app = app.clone();
    let started = launch::start(&lang, &dir, mode, on_end, move |f: launch::Failure| {
        // a preparation the user stopped did not fail
        if prepare && (PREPARE_STOPPED.load(Ordering::SeqCst) || reported.load(Ordering::SeqCst)) {
            return;
        }
        let ctx = crash::capture(&install, &hardware_cached().hw, f.code, f.started_unix);
        *LAST_CRASH.lock().unwrap_or_else(|e| e.into_inner()) = Some((run, ctx));
        let _ = failed_app.emit("play-failed", f.message);
    })?;
    if prepare {
        PREPARE_STOPPED.store(false, Ordering::SeqCst);
        *preparing = Some(Preparation { run, dir: dir.clone(), pid: started.pid, started_unix: started.started_unix });
        let (app, dir, pid) = (app.clone(), dir.clone(), started.pid);
        std::thread::spawn(move || end_hung_preparation(&app, &dir, run, pid));
    }
    drop(preparing);
    // from now on larp has run from this folder (`stores::larp_has_run`)
    if let Err(e) = stores::record_larp_start(&dir) {
        eprintln!("larp start record: {e}");
    }
    installs::note_start(&dir);
    // started: an older run's crash is no longer the last one
    let mut last = LAST_CRASH.lock().unwrap_or_else(|e| e.into_inner());
    if last.as_ref().is_some_and(|(r, _)| *r != run) {
        *last = None;
    }
    Ok(started.frames)
}

// ---------------------------------------------------------------- shader preparation

/// The shader preparation that runs (`prepare`).
struct Preparation {
    /// `RUN` at its start.
    run: u64,
    dir: PathBuf,
    pid: u32,
    started_unix: u64,
}

static PREPARING: Mutex<Option<Preparation>> = Mutex::new(None);
/// The user stopped the preparation that runs or ran last.
static PREPARE_STOPPED: AtomicBool = AtomicBool::new(false);

fn play_log_text(dir: &Path) -> String {
    String::from_utf8_lossy(&std::fs::read(dir.join("logs").join("play.log")).unwrap_or_default()).into_owned()
}

/// Ends a preparation that is through but hangs while ending (`prepare::left`). larp gets some
/// seconds to end by itself; everything is on disk by then. Watches it until it is gone or stuck
/// (Windows, `procs::is_stuck`), whoever ended it: a stuck larp never reaches `end_preparation`.
fn end_hung_preparation(app: &AppHandle, dir: &Path, run: u64, pid: u32) {
    const GRACE: std::time::Duration = std::time::Duration::from_secs(5);
    const STEP: std::time::Duration = std::time::Duration::from_secs(1);
    let runs = || lock(&PREPARING).as_ref().is_some_and(|p| p.run == run);
    while runs() && !prepare::left(&play_log_text(dir)) {
        if procs::is_stuck(pid) {
            return report_stuck_preparation(app, dir, run);
        }
        std::thread::sleep(STEP);
    }
    std::thread::sleep(GRACE);
    if !runs() {
        return;
    }
    if procs::stop_larp(pid) == stuck::Stop::Refused {
        let _ = app.emit("prepare-stop-failed", tr(&lang(), "err.stop_failed"));
    }
    // Wine's other programs may hold run.sh up
    #[cfg(target_os = "linux")]
    {
        std::thread::sleep(GRACE * 2);
        if runs() {
            linux::kill_group(pid);
        }
    }
    #[cfg(not(target_os = "linux"))]
    while runs() {
        if procs::is_stuck(pid) {
            return report_stuck_preparation(app, dir, run);
        }
        std::thread::sleep(STEP);
    }
}

/// Ends a preparation whose larp is stuck for the launcher: `prepare-done` with `stuck`. larp's
/// files stay as they are (Safe Mode marker included), they may still be in use.
fn report_stuck_preparation(app: &AppHandle, dir: &Path, run: u64) {
    if lock(&PREPARING).take_if(|p| p.run == run).is_none() {
        return;
    }
    if prepare::all_made(&play_log_text(dir)) {
        prepare::note_ready(dir, &prepare::build_of(dir), launch::unix_now());
    }
    let _ = app.emit("prepare-done", PrepareDone { ok: false, stopped: PREPARE_STOPPED.load(Ordering::SeqCst), stuck: true });
}

/// Reports a preparation's end as `prepare-done` once larp is gone, so that PLAY can follow.
/// False, and nothing done, when `run` was reported as stuck before: a newer preparation may run.
fn end_preparation(app: &AppHandle, dir: &Path, run: u64, code: Option<i32>) -> bool {
    if lock(&PREPARING).as_ref().is_none_or(|p| p.run != run) {
        return false;
    }
    let stopped = PREPARE_STOPPED.load(Ordering::SeqCst);
    for _ in 0..40 {
        if !procs::larp_running() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(250));
    }
    let Some(p) = lock(&PREPARING).take_if(|p| p.run == run) else { return false };
    // code 0 on Windows may be a run that `end_hung_preparation` killed once it was through
    // (`prepare::exit_code`); one that ended by itself has taken its marker away
    if stopped || (cfg!(windows) && code == Some(0)) {
        prepare::forget_kill(&paths::larp_cache_dir(dir), p.started_unix);
    }
    let _ = app.emit("prepare-done", PrepareDone { ok: code == Some(0) && !stopped, stopped, stuck: false });
    true
}

#[derive(Serialize, Clone)]
struct PrepareDone {
    ok: bool,
    stopped: bool,
    /// larp ended but its process does not go away: Windows must be restarted.
    stuck: bool,
}

/// Starts larp's preload run: it makes the shaders and ends by itself. Refused like PLAY.
#[tauri::command]
async fn prepare_start(app: AppHandle, no_mods: Option<bool>, no_safe: Option<bool>) -> Result<(), String> {
    blocking(move || start_larp(app, no_mods.unwrap_or(false), no_safe.unwrap_or(false), true).map(|_| ())).await?
}

#[derive(Serialize)]
struct PrepareState {
    /// None: no preparation runs.
    progress: Option<prepare::Progress>,
    /// Seconds since its start.
    elapsed_s: u64,
    /// The shaders of the installed larp were made before.
    ready: bool,
    /// A preparation runs on an invisible screen; else larp's window opens.
    hidden: bool,
}

#[tauri::command]
async fn prepare_status() -> Result<PrepareState, String> {
    blocking(|| {
        #[cfg(target_os = "linux")]
        let hidden = linux::can_hide();
        #[cfg(not(target_os = "linux"))]
        let hidden = false;
        let running = lock(&PREPARING).as_ref().map(|p| (p.dir.clone(), p.started_unix));
        if let Some((dir, started)) = running {
            let progress = Some(prepare::progress(&play_log_text(&dir)));
            return PrepareState { progress, elapsed_s: launch::unix_now().saturating_sub(started), ready: false, hidden };
        }
        let (dir, _) = current();
        let ready = prepare::is_ready(&dir, &paths::larp_cache_dir(&dir), &prepare::build_of(&dir));
        PrepareState { progress: None, elapsed_s: 0, ready, hidden }
    })
    .await
}

/// Stops the preparation; what is made so far stays in larp's cache. False: none runs, or larp
/// itself has not started yet (Proton's folder may be in the making). Err when larp could not be
/// ended and runs on. True although it is still there while Windows ends it: `prepare-done`
/// follows, with `stuck` if it never goes.
#[tauri::command]
async fn prepare_cancel() -> Result<bool, String> {
    blocking(|| {
        let pid = {
            let preparing = lock(&PREPARING);
            let Some(p) = preparing.as_ref() else { return Ok(false) };
            if !prepare::progress(&play_log_text(&p.dir)).can_cancel {
                return Ok(false);
            }
            PREPARE_STOPPED.store(true, Ordering::SeqCst);
            p.pid
        };
        if procs::stop_larp(pid) == stuck::Stop::Refused {
            PREPARE_STOPPED.store(false, Ordering::SeqCst);
            return Err(tr(&lang(), "err.stop_failed").to_string());
        }
        Ok(true)
    })
    .await?
}

/// The chosen screen for PLAY when it is connected. A preparation has nothing to look at.
fn game_screen(st: &paths::LauncherState, prepare: bool) -> Option<(screen::Screen, Option<String>)> {
    let choice = st.screen.as_ref().filter(|_| !prepare)?;
    let screen = screen::chosen(Some(choice), &screen::list())?.clone();
    Some((screen, choice.resolution.clone()))
}

/// The PresentMon exe for PLAY's recording: None while the switch is off, Err (English, for
/// the toast) when it is on but the checked exe is missing.
fn frame_recorder(st: &paths::LauncherState) -> Option<Result<PathBuf, String>> {
    if !st.presentmon {
        return None;
    }
    Some(presentmon::tools_dir().and_then(|d| presentmon::checked_exe(&d)).ok_or_else(|| tr(st.lang(), "err.pm_missing").to_string()))
}

// ---------------------------------------------------------------- PresentMon and the export

/// What the PresentMon switch shows.
#[derive(Serialize)]
struct PresentMonState {
    enabled: bool,
    /// The checked exe is in the tools folder.
    installed: bool,
    version: &'static str,
    license: &'static str,
    project: &'static str,
    url: &'static str,
    size: u64,
    dir: String,
}

fn presentmon_view(st: &paths::LauncherState) -> PresentMonState {
    let dir = presentmon::tools_dir();
    PresentMonState {
        enabled: st.presentmon,
        installed: dir.as_deref().and_then(presentmon::checked_exe).is_some(),
        version: presentmon::VERSION,
        license: presentmon::LICENSE,
        project: presentmon::PROJECT,
        url: presentmon::URL,
        size: presentmon::SIZE,
        dir: dir.map(|d| d.display().to_string()).unwrap_or_default(),
    }
}

#[tauri::command]
async fn presentmon_state() -> Result<PresentMonState, String> {
    blocking(|| presentmon_view(&paths::load_state())).await
}

#[derive(Serialize)]
struct ScreenView {
    #[serde(flatten)]
    screen: screen::Screen,
    /// The output sizes to pick from, the largest first.
    sizes: Vec<String>,
    /// The size a start uses when none is picked; settings.ini's value when it stays.
    auto: String,
}

/// The "Screen" choice on the Start page.
#[derive(Serialize)]
struct Screens {
    /// Empty on Linux.
    screens: Vec<ScreenView>,
    /// The stored choice, also while that screen is not connected; None: automatic.
    chosen: Option<screen::Choice>,
}

#[tauri::command]
async fn screens() -> Result<Screens, String> {
    blocking(|| {
        let (dir, _) = current();
        let (now, all) = (launch::current_resolution(&dir), settings::installed_sizes(&dir));
        let view = |s: screen::Screen| ScreenView {
            sizes: screen::sizes_for(&s, &all),
            auto: screen::resolution_for(&s, None, &now, &all).unwrap_or_else(|| now.clone()),
            screen: s,
        };
        Screens { screens: screen::list().into_iter().map(view).collect(), chosen: paths::load_state().screen }
    })
    .await
}

/// Stores the screen the game opens on; None: automatic.
#[tauri::command]
async fn screen_set(choice: Option<screen::Choice>) -> Result<(), String> {
    blocking(|| {
        let _l = lock(&STATE_LOCK);
        let mut st = paths::load_state();
        st.screen = choice;
        paths::save_state(&st).map_err(|e| e.to_string())
    })
    .await?
}

/// Switches the frame-time recording on: downloads the pinned PresentMon once (checked by its
/// SHA-256, refused on a mismatch), then stores the switch. Never runs the file.
#[tauri::command]
async fn presentmon_enable() -> Result<PresentMonState, String> {
    blocking(|| {
        let lang = lang();
        let dir = presentmon::tools_dir().ok_or_else(|| tr(&lang, "err.state_path").to_string())?;
        presentmon::download(&dir).map_err(|e| match e {
            presentmon::GetError::Hash => tr(&lang, "err.pm_hash").to_string(),
            presentmon::GetError::Download(e) => trf(&lang, "err.pm_download", &[("e", &e)]),
            presentmon::GetError::Write(e) => trf(&lang, "err.pm_download", &[("e", &e)]),
        })?;
        let _l = lock(&STATE_LOCK);
        let mut st = paths::load_state();
        st.presentmon = true;
        paths::save_state(&st).map_err(|e| e.to_string())?;
        Ok(presentmon_view(&st))
    })
    .await?
}

/// Switches the frame-time recording off (PresentMon stays in the tools folder).
#[tauri::command]
async fn presentmon_disable() -> Result<PresentMonState, String> {
    blocking(|| {
        let _l = lock(&STATE_LOCK);
        let mut st = paths::load_state();
        st.presentmon = false;
        paths::save_state(&st).map_err(|e| e.to_string())?;
        Ok(presentmon_view(&st))
    })
    .await?
}

/// The export's save-dialog default: `<Documents>\larp-diagnostics-<date>.zip`.
#[tauri::command]
async fn diag_default_path() -> Result<String, String> {
    blocking(|| {
        let (dir, _) = current();
        let (date, _, _) = backup::now_stamps();
        let name = diag::default_name(&date);
        uninstall::Env::real(dir).documents.map(|d| d.join(&name)).unwrap_or_else(|| PathBuf::from(&name)).display().to_string()
    })
    .await
}

#[derive(Serialize)]
struct DiagDone {
    path: String,
    files: usize,
    values: Vec<diag::ReportValue>,
    /// The frame-time CSV's name in the zip, when there is one.
    frametimes: Option<String>,
    screenshots: usize,
}

/// The current settings.ini values the report takes when play.log has no settings line.
fn current_report_settings(lang: &str, dir: &Path) -> BTreeMap<String, String> {
    settings::load_all(lang, dir)
        .map(|a| {
            a.game
                .into_iter()
                .filter(|s| diag::SETTING_KEYS.contains(&s.key.as_str()) || s.key == "ray_tracing")
                .map(|s| (s.key, s.value))
                .collect()
        })
        .unwrap_or_default()
}

/// The PresentMon CSV of the session: the run record's, if it is still there.
fn session_csv(dir: &Path, session: Option<&diag::Session>) -> Option<PathBuf> {
    let name = session?.frametimes.as_deref()?;
    let p = presentmon::frametimes_dir(dir).join(name);
    p.is_file().then_some(p)
}

/// Writes the diagnostics zip of the last session to `path` (`diag`): summary.md and .json,
/// play.log, the session's screenshots and its frame-time CSV; names masked. Returns the
/// report values for the card.
#[tauri::command]
async fn diag_export(path: String) -> Result<DiagDone, String> {
    blocking(move || {
        let st = paths::load_state();
        let (dir, lang) = (larp_dir(&st), st.lang().to_string());
        need_larp(&lang, &dir)?;
        let play = logs::resolve(&dir, "logs/play.log").filter(|e| e.exists).ok_or_else(|| tr(&lang, "err.diag_no_log").to_string())?;
        let play_path = PathBuf::from(&play.path);
        let log = read_log(&play_path);
        let figures = perf::figures(&log);
        let now = launch::unix_now();
        let last = diag::load_last_run(&dir);
        let session = diag::session(last.as_ref(), &figures, play.modified, now);
        if session.as_ref().is_some_and(|s| s.open) && procs::larp_running() {
            return Err(procs::running_text(&lang).to_string());
        }
        let shots = session
            .as_ref()
            .map(|s| debugmode::find_screenshots(&debugmode::screenshot_dirs(&dir), s.start_unix, s.end_unix))
            .unwrap_or_default();
        let csv = session_csv(&dir, session.as_ref());
        let crashes_log = read_log(&stores::store_path(&dir, stores::Store::Settings).with_file_name("crashes.log"));
        let crash_entries = session.as_ref().map_or(0, |s| diag::crashes_in(&crashes_log, s.start_unix, s.end_unix));
        let base = debug_inputs(&st, &dir, None, &log);
        let mut inputs = diag::Inputs {
            versions: base.versions,
            sys: base.sys,
            settings: diag::report_settings(&figures, &current_report_settings(&lang, &dir)),
            figures,
            session,
            crash_entries,
            frametimes: csv.as_deref().and_then(presentmon::read_csv),
            screenshots: Vec::new(),
            files: Vec::new(),
        };
        let rest = diag::entries(&play_path, &shots, csv.as_deref(), &mask_personal);
        let all = diag::all_entries(&mut inputs, rest);
        let mut target = PathBuf::from(&path);
        if !target.extension().is_some_and(|e| e.eq_ignore_ascii_case("zip")) {
            target.set_extension("zip");
        }
        let files = debugmode::write_bundle(&target, &all, &mask_personal).map_err(|e| trf(&lang, "err.diag_export", &[("e", &e)]))?;
        let values = diag::report_values(&inputs)
            .into_iter()
            .map(|mut v| {
                v.value = v.value.map(|t| mask_personal(&t));
                v
            })
            .collect();
        Ok(DiagDone {
            path: target.display().to_string(),
            files,
            values,
            frametimes: inputs.frametimes.as_ref().map(|f| format!("frametimes/{}", f.file)),
            screenshots: inputs.screenshots.len(),
        })
    })
    .await?
}

/// After a run of larp: the title's own values from its play.log replace the stored ones of
/// `dir` (a run without the line, e.g. an older larp or a failed start, keeps them).
fn store_title_values(dir: &Path) {
    let Some(values) = titlevalues::from_play_log(dir) else { return };
    let _l = lock(&STATE_LOCK);
    let mut st = paths::load_state();
    if titlevalues::stored(&st, dir).as_ref() == Some(&values) {
        return;
    }
    titlevalues::set_stored(&mut st, dir, values);
    if let Err(e) = paths::save_state(&st) {
        eprintln!("title values not saved: {e}");
    }
}

/// The stored title values of `dir`, after taking over those of its play.log (`store_title_values`):
/// a play.log an earlier run left before any were stored, and the run that just ended even when
/// the UI reloads before `play`'s end callback has stored them.
fn title_values_of(dir: &Path) -> std::collections::BTreeMap<String, String> {
    store_title_values(dir);
    titlevalues::stored(&paths::load_state(), dir).unwrap_or_default()
}

/// The known cause in the UI language.
#[derive(Serialize)]
struct CauseText {
    title: String,
    fix: String,
    /// For an administrator PowerShell, when one helps.
    command: Option<String>,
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
                fix: ctx.fix(&lang).unwrap_or_default(),
                command: ctx.command().map(str::to_string),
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

/// The installed mods of the larp folder `dir` as the help prompt names them: the catalog's
/// and the own mods (with their release), then other files in `mods\`.
fn installed_mod_names(st: &paths::LauncherState, dir: &Path) -> Vec<String> {
    let with_tag = |name: &str, tag: Option<String>| match tag {
        Some(t) => format!("{name} {t}"),
        None => name.to_string(),
    };
    let mut names = Vec::new();
    let mut managed = Vec::new();
    for m in mods::CATALOG {
        let rec = paths::mod_record(st, dir, m.id);
        let state = mods::mod_state(dir, m, rec.as_ref());
        managed.extend(mods::managed_names(m, &state, rec.as_ref()));
        if state.installed {
            names.push(with_tag(m.name, state.tag));
        }
    }
    for c in custom_mods::customs_of(st, dir) {
        let state = custom_mods::custom_state(dir, &c);
        managed.extend(c.files.iter().map(|f| f.name.clone()));
        if state.installed {
            names.push(with_tag(&format!("own mod {}", c.repo), state.tag));
        }
    }
    names.extend(mods::other_mod_files(dir, &managed).into_iter().map(|f| format!("{f} (not installed by the launcher)")));
    names
}

/// The "ask AI for help" prompt for a failed action (`aihelp::build_prompt`): `action` in
/// English, the `error` the user saw, the action's job `log`. Nothing is sent anywhere.
#[tauri::command]
async fn ai_help_prompt(action: String, error: String, log: Vec<String>) -> Result<String, String> {
    blocking(move || {
        let st = paths::load_state();
        let dir = larp_dir(&st);
        let installed = paths::is_larp_dir(&dir);
        let hw = &hardware_cached().hw;
        let inputs = aihelp::HelpInputs {
            lang: st.lang().to_string(),
            action,
            error,
            log,
            launcher_version: env!("CARGO_PKG_VERSION").to_string(),
            build: if installed { procs::build_label(&dir) } else { "not installed".into() },
            larp_dir: dir.display().to_string(),
            windows: format!("{} ({})", hw.windows, if hw.x64 { "64-bit" } else { "not 64-bit" }),
            gpu: hw.gpu_name.clone(),
            vise_installed: installed.then(|| bundle::bundle_state(&dir, bundle::record_of(&st, &dir).as_ref()).installed),
            mods: installed.then(|| installed_mod_names(&st, &dir)),
            user: paths::user_name(),
            pc: paths::pc_name(),
            profile: paths::profile_dir(),
        };
        aihelp::build_prompt(&inputs)
    })
    .await
}

// ---------------------------------------------------------------- debug mode (debugmode.rs, issue.rs)

/// User and computer names masked in `text` (`aihelp::redact`).
fn mask_personal(text: &str) -> String {
    aihelp::redact(text, &paths::user_name(), &paths::pc_name(), &paths::profile_dir())
}

#[derive(Serialize)]
struct DebugOptionView {
    id: &'static str,
    env: &'static str,
    on: bool,
    default_on: bool,
    slow: bool,
    cache_neutral: bool,
}

#[derive(Serialize)]
struct DebugSessionView {
    started_unix: u64,
    ended_unix: Option<u64>,
    /// Not ended and larp runs.
    running: bool,
    /// `running` is a larp that only a restart of Windows removes (`procs::larp_stuck`).
    stuck: bool,
    env: Vec<(String, String)>,
}

/// What the debug card shows.
#[derive(Serialize)]
struct DebugState {
    installed: bool,
    enabled: bool,
    options: Vec<DebugOptionView>,
    session: Option<DebugSessionView>,
    /// Screenshots changed during the last session (none without one).
    screenshots: Vec<debugmode::Shot>,
    /// The source repo is the official one, so an issue may be prepared.
    issue_allowed: bool,
    repo: String,
    /// The save dialog's default: `<Documents>\larp-debug-<time>.zip`.
    bundle_default: String,
}

/// The source repo of the larp folder `dir`.
fn source_repo(st: &paths::LauncherState, dir: &Path) -> String {
    paths::source_for(st, dir).unwrap_or_default().repo
}

#[tauri::command]
async fn debug_state() -> Result<DebugState, String> {
    blocking(|| {
        let st = paths::load_state();
        let dir = larp_dir(&st);
        let f = debugmode::load(&dir);
        let now = launch::unix_now();
        let screenshots = f
            .session
            .as_ref()
            .map(|s| debugmode::find_screenshots(&debugmode::screenshot_dirs(&dir), s.started_unix, debugmode::session_end(s, now)))
            .unwrap_or_default();
        let repo = source_repo(&st, &dir);
        let (_, stamp, _) = backup::now_stamps();
        let name = format!("larp-debug-{stamp}.zip");
        DebugState {
            installed: paths::is_larp_dir(&dir),
            enabled: f.config.enabled,
            options: debugmode::OPTIONS
                .iter()
                .map(|o| DebugOptionView {
                    id: o.id,
                    env: o.env,
                    on: f.config.is_on(o),
                    default_on: o.default_on,
                    slow: o.slow,
                    cache_neutral: o.cache_neutral,
                })
                .collect(),
            session: f.session.as_ref().map(|s| {
                let running = s.ended_unix.is_none() && procs::larp_running();
                DebugSessionView {
                    started_unix: s.started_unix,
                    ended_unix: s.ended_unix,
                    running,
                    stuck: running && procs::larp_stuck(),
                    env: s.env.clone(),
                }
            }),
            screenshots,
            issue_allowed: issue::is_official_repo(&repo),
            repo,
            bundle_default: uninstall::Env::real(dir.clone())
                .documents
                .map(|d| d.join(&name))
                .unwrap_or_else(|| PathBuf::from(&name))
                .display()
                .to_string(),
        }
    })
    .await
}

/// Stores the debug switch and the options (for the next PLAY).
#[tauri::command]
async fn set_debug_mode(enabled: bool, options: BTreeMap<String, bool>) -> Result<(), String> {
    blocking(move || {
        let (dir, lang) = current();
        need_larp(&lang, &dir)?;
        debugmode::set_config(&dir, enabled, options)
    })
    .await?
}

/// The facts report.md and the issue take, for `session` (None: the last ordinary run) with
/// the play.log text `log`.
fn debug_inputs(st: &paths::LauncherState, dir: &Path, session: Option<debugmode::Session>, log: &str) -> debugmode::ReportInputs {
    let hw = &hardware_cached().hw;
    let (cpu, driver) = debugmode::cpu_and_driver(&hw.gpu_name);
    let monitor = hw
        .monitor
        .as_ref()
        .map(|m| format!("{}x{} @ {} Hz, HDR {}", m.width, m.height, m.refresh_hz, if m.hdr_on { "on" } else { "off" }))
        .unwrap_or_default();
    let src = paths::source_for(st, dir).unwrap_or_default();
    let release = std::fs::read(dir.join("BUILD.txt")).ok().and_then(|b| source::parse_build_txt(&String::from_utf8_lossy(&b))).map(|r| {
        match r.commit {
            Some(c) => format!("{} ({})", r.tag, &c[..c.len().min(10)]),
            None => r.tag,
        }
    });
    let mode = match src.mode {
        source::Mode::Release => format!("release{}", src.release_tag.as_deref().map(|t| format!(" {t}")).unwrap_or_default()),
        source::Mode::Branch => format!("branch {}", src.branch),
    };
    let start = stores::load_start(i18n::FALLBACK, dir).unwrap_or_default();
    let value = |key: &str| start.iter().find(|s| s.setting.key == key).map(|s| s.setting.value.clone()).unwrap_or_default();
    let rows = debugmode::parse_frame_rows(log);
    debugmode::ReportInputs {
        sys: debugmode::SysInfo {
            gpu: hw.gpu_name.clone(),
            driver,
            vram_gib: hw.vram_gib,
            cpu,
            cores: hw.cores,
            ram_gib: hw.ram_gib,
            windows: format!("{} ({})", hw.windows, if hw.x64 { "64-bit" } else { "not 64-bit" }),
            monitor,
            rebar: debugmode::rebar_from_log(log).unwrap_or_default(),
        },
        versions: debugmode::Versions {
            launcher: env!("CARGO_PKG_VERSION").to_string(),
            larp: procs::build_label(dir),
            build: procs::current_build(dir),
            release,
            repo: src.repo.clone(),
            mode,
            extras: src.extras.iter().map(|e| format!("{} {}", e.repo, e.branch)).collect(),
        },
        console: value("console"),
        input: value("controls"),
        mods: installed_mod_names(st, dir),
        session,
        stats: debugmode::frame_stats(&rows),
        device_removed: debugmode::device_removed(log),
        screenshots: Vec::new(),
        files: Vec::new(),
    }
}

/// The last debug session of `dir`, Err when there is none.
fn last_session(lang: &str, dir: &Path) -> Result<debugmode::Session, String> {
    debugmode::load(dir).session.ok_or_else(|| tr(lang, "err.dbg_no_session").to_string())
}

/// The text of a play.log ("" when missing).
fn read_log(p: &Path) -> String {
    String::from_utf8_lossy(&std::fs::read(p).unwrap_or_default()).into_owned()
}

/// report.md of the last debug session (masked), for the clipboard.
#[tauri::command]
async fn debug_report() -> Result<String, String> {
    blocking(|| {
        let st = paths::load_state();
        let (dir, lang) = (larp_dir(&st), st.lang().to_string());
        let session = last_session(&lang, &dir)?;
        let log = read_log(&debugmode::session_play_log(&dir, &session));
        Ok(mask_personal(&debugmode::render_report(&debug_inputs(&st, &dir, Some(session), &log))))
    })
    .await?
}

#[derive(Serialize)]
struct BundleDone {
    path: String,
    files: usize,
}

/// Writes the debug package of the last session to `path`, with the screenshots of
/// `screenshots` (paths `debug_state` listed; any other path is ignored).
#[tauri::command]
async fn debug_bundle(path: String, screenshots: Vec<String>) -> Result<BundleDone, String> {
    blocking(move || {
        let st = paths::load_state();
        let (dir, lang) = (larp_dir(&st), st.lang().to_string());
        need_larp(&lang, &dir)?;
        let session = last_session(&lang, &dir)?;
        if session.ended_unix.is_none() && procs::larp_running() {
            return Err(procs::running_text(&lang).to_string());
        }
        let end = debugmode::session_end(&session, launch::unix_now());
        let shots: Vec<debugmode::Shot> = debugmode::find_screenshots(&debugmode::screenshot_dirs(&dir), session.started_unix, end)
            .into_iter()
            .filter(|s| screenshots.contains(&s.path))
            .collect();
        let log = read_log(&debugmode::session_play_log(&dir, &session));
        let rows = debugmode::parse_frame_rows(&log);
        let csv = (!rows.is_empty()).then(|| debugmode::frame_csv(&rows));
        let entries = debugmode::bundle_entries(&dir, &session, end, csv, &shots, &mask_personal);
        let mut inputs = debug_inputs(&st, &dir, Some(session), &log);
        inputs.screenshots = entries.iter().filter_map(|e| e.name.strip_prefix("screenshots/")).map(str::to_string).collect();
        inputs.files = std::iter::once("report.md".to_string()).chain(entries.iter().map(|e| e.name.clone())).collect();
        let mut all =
            vec![debugmode::Entry { name: "report.md".into(), content: debugmode::Content::Made(debugmode::render_report(&inputs)) }];
        all.extend(entries);
        let mut target = PathBuf::from(&path);
        if !target.extension().is_some_and(|e| e.eq_ignore_ascii_case("zip")) {
            target.set_extension("zip");
        }
        let files = debugmode::write_bundle(&target, &all, &mask_personal).map_err(|e| trf(&lang, "err.dbg_bundle", &[("e", &e)]))?;
        Ok(BundleDone { path: target.display().to_string(), files })
    })
    .await?
}

/// Err `err.issue_not_official` unless the source repo of `dir` is the official one.
fn need_official(lang: &str, st: &paths::LauncherState, dir: &Path) -> Result<(), String> {
    let repo = source_repo(st, dir);
    if issue::is_official_repo(&repo) {
        Ok(())
    } else {
        Err(trf(lang, "err.issue_not_official", &[("repo", &repo)]))
    }
}

/// The prefilled issue for the preview dialog (masked). From the debug card (`exit_code`
/// None): the last debug session's play.log, else the current one. From the crash help: the
/// crashed run's play.log, with the session's options only when that run was the session.
#[tauri::command]
async fn issue_draft(exit_code: Option<i32>) -> Result<issue::IssueFields, String> {
    blocking(move || {
        let st = paths::load_state();
        let (dir, lang) = (larp_dir(&st), st.lang().to_string());
        need_official(&lang, &st, &dir)?;
        let session = debugmode::load(&dir).session;
        let (session, log_path) = match (session, exit_code) {
            (Some(s), None) => {
                let p = debugmode::session_play_log(&dir, &s);
                (Some(s), p)
            }
            // a crash right after a debug session's start: its end was noted moments ago
            (Some(s), Some(_)) if s.ended_unix.is_some_and(|e| launch::unix_now().saturating_sub(e) < 600) => {
                (Some(s), dir.join("logs").join("play.log"))
            }
            _ => (None, dir.join("logs").join("play.log")),
        };
        let log = read_log(&log_path);
        let inputs = debug_inputs(&st, &dir, session, &log);
        let lines: Vec<String> = issue::relevant_log_lines(&log, issue::LOG_LINES).iter().map(|l| mask_personal(l)).collect();
        let f = issue::draft(&inputs, &lines, exit_code);
        Ok(issue::IssueFields {
            title: mask_personal(&f.title),
            version: mask_personal(&f.version),
            hardware: mask_personal(&f.hardware),
            summary: mask_personal(&f.summary),
            settings: mask_personal(&f.settings),
            logs: f.logs,
        })
    })
    .await?
}

/// Opens GitHub's new-issue page of the official repo with `fields` prefilled (the URL capped
/// at `issue::URL_MAX`). Nothing is posted. Ok(true) when something had to be cut.
#[tauri::command]
async fn open_issue(fields: issue::IssueFields) -> Result<bool, String> {
    blocking(move || {
        let st = paths::load_state();
        let (dir, lang) = (larp_dir(&st), st.lang().to_string());
        need_official(&lang, &st, &dir)?;
        let (url, cut) = issue::issue_url(&fields, issue::URL_MAX);
        crash::open_url(&url).map_err(|e| trf(&lang, "err.open_chat", &[("e", &e)]))?;
        Ok(cut)
    })
    .await?
}

/// Moves a v1 options.ini's keys into their stores and, once, its frame_rate into settings.ini (never while larp runs or when that cannot
/// be checked) and notes the moved keys for the UI. A failed migration does not stop
/// loading: its message is kept for the UI, and it is retried next time. Not while
/// larp-more-better is the chosen engine.
fn migrate(dir: &std::path::Path) {
    if need_engine(LARP).is_ok() {
        migrate_larp(dir);
    }
}

fn migrate_larp(dir: &std::path::Path) {
    // not before larp has run: a settings.ini the launcher made for it is no sign of that, and
    // the v1 values wait in options.ini until larp has written its own file
    if !paths::is_larp_dir(dir) || procs::larp_running_strict() || !stores::larp_has_run(dir) {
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
        all.title_values = title_values_of(&dir);
        Ok(all)
    })
    .await?
}

#[tauri::command]
async fn save_settings(changes: Vec<Change>) -> Result<(), String> {
    blocking(move || {
        need_engine(LARP)?;
        let (dir, lang) = current();
        save_settings_in(&lang, &dir, &changes, procs::larp_running_strict())
    })
    .await?
}

/// `save_settings` for the larp folder `dir`; `running`: larp runs (or that cannot be checked),
/// which refuses the save before anything is read or written, also the one that creates
/// settings.ini before larp's first start.
fn save_settings_in(lang: &str, dir: &Path, changes: &[Change], running: bool) -> Result<(), String> {
    need_larp(lang, dir)?;
    need_no_job(lang)?;
    if running {
        return Err(procs::running_text(lang).into());
    }
    // settings.ini keys the file lacks that load_settings offers (missing_appendable)
    let text = stores::read_or_empty(&stores::store_path(dir, stores::Store::Settings))
        .map_err(|e| stores::file_err(lang, "err.read_file", stores::Store::Settings.file_name(), e))?;
    let added = recommend::missing_appendable(&ini::parse(&text));
    settings::save_with(lang, dir, changes, &added)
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

/// The last Resizable BAR check (rebar.rs); `rebar_check` runs it once, again on "Erneut prüfen".
static REBAR: Mutex<Option<rebar::Report>> = Mutex::new(None);

/// Whether Resizable BAR is on, whether it can be turned on and how. Read locally (nvidia-smi
/// or D3D12, the registry); nothing is sent. `refresh` reads again.
#[tauri::command]
async fn rebar_check(refresh: bool) -> Result<rebar::Report, String> {
    blocking(move || {
        let mut last = REBAR.lock().unwrap_or_else(|e| e.into_inner());
        if refresh || last.is_none() {
            let hw = &hardware_cached().hw;
            *last = Some(rebar::report(&hw.gpu_name, hw.vendor));
        }
        last.clone().expect("set above")
    })
    .await
}

/// Opens the board maker's support search (or a Google search) for the detected board. The URL
/// is built here from the registry's board name, never taken from the UI.
#[tauri::command]
async fn open_rebar_link() -> Result<(), String> {
    blocking(|| {
        let lang = lang();
        let board = {
            let last = REBAR.lock().unwrap_or_else(|e| e.into_inner());
            last.as_ref().map(|r| r.detected.board.clone())
        };
        let board = board.unwrap_or_else(|| rebar::detect(&hardware_cached().hw.gpu_name, hardware_cached().hw.vendor).board);
        let url = rebar::support_link(&board).ok_or_else(|| trf(&lang, "err.open_chat", &[("e", "no board")]))?;
        crash::open_url(&url).map_err(|e| trf(&lang, "err.open_chat", &[("e", &e)]))
    })
    .await?
}

/// The adapted recommendations of `dir` that still hold (stale ones are removed and saved),
/// the settings reference they are checked against and the PC state now; None outside a larp
/// folder.
fn adapted_layer(lang: &str, dir: &Path) -> Option<(adapted::AdaptedMap, Vec<aifix::SettingRef>, adapted::Basis)> {
    let (full, hw) = aifix::schema(lang, dir)?;
    let refs = aifix::refs(&full, &hw, &Default::default());
    let map = adapted::current(dir, &refs);
    Some((map, refs, adapted::basis_now(dir)))
}

/// The recommendations for this PC that would change a value, with the current values; an
/// adapted recommendation (logs, AI answers) over the hardware one of its row, which stays the
/// row's standard. Before larp's first start the settings.ini values are offered for the keys of
/// larp's key table.
#[tauri::command]
async fn preview_recommendations() -> Result<Vec<recommend::Preview>, String> {
    blocking(|| {
        let (dir, lang) = current();
        let all = settings::load_all(&lang, &dir)?;
        let recs = recommend::recommend_for(&hardware_cached().hw, &all);
        let layer = adapted_layer(&lang, &dir);
        let layer = layer.as_ref().map(|(adapted, refs, now)| recommend::Layer { adapted, refs, now });
        Ok(recommend::preview_adapted(&all, recs, layer))
    })
    .await?
}

/// Every recommendation for this PC the files can take, also those already set, for the
/// marks on the recommended choices.
#[tauri::command]
async fn recommended_values() -> Result<Vec<recommend::RecMark>, String> {
    blocking(|| {
        let (dir, lang) = current();
        let all = settings::load_all(&lang, &dir)?;
        let recs = recommend::recommended(&all, recommend::recommend_for(&hardware_cached().hw, &all));
        // the adapted recommendations (logs, AI answers) over the hardware ones
        let adapted = match aifix::schema(&lang, &dir) {
            Some((full, hw)) => adapted::current(&dir, &aifix::refs(&full, &hw, &Default::default())),
            None => Default::default(),
        };
        Ok(recommend::merge_adapted(recs, &adapted))
    })
    .await?
}

/// Writes the rows the user ticked (key and the value the dialog shows: the adapted one or the
/// standard), taken from a fresh preview so that nothing outside it and no other value is
/// written; never while larp runs (strict check).
#[tauri::command]
async fn apply_recommendations(picks: Vec<recommend::Pick>) -> Result<(), String> {
    blocking(move || {
        need_engine(LARP)?;
        let (dir, lang) = current();
        need_larp(&lang, &dir)?;
        need_no_job(&lang)?;
        if procs::larp_running_strict() {
            return Err(procs::running_text(&lang).into());
        }
        let layer = adapted_layer(&lang, &dir);
        let layer = layer.as_ref().map(|(adapted, refs, now)| recommend::Layer { adapted, refs, now });
        recommend::apply_selected(&lang, &dir, &hardware_cached().hw, layer, &picks)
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

/// The game folders found on this PC and the one game-dir.txt names now.
#[derive(Serialize)]
struct GameDirs {
    /// The folder game-dir.txt names ("" when none).
    current: String,
    /// game-dir.txt names a folder with the game in it.
    current_ok: bool,
    /// Folders with game_scarlett_master.exe (`gamedir::detect_game_dirs`).
    found: Vec<String>,
}

/// Looks for the game in the usual places (bounded, see `gamedir`), for the game folder row.
#[tauri::command]
async fn detect_game_dirs() -> Result<GameDirs, String> {
    blocking(|| {
        let (dir, lang) = current();
        let current = launch::game_dir_setting(&dir);
        GameDirs {
            current_ok: launch::game_exe(&lang, &dir).is_ok(),
            current,
            found: gamedir::detect_game_dirs().iter().map(|p| p.to_string_lossy().into_owned()).collect(),
        }
    })
    .await
}

/// The configure step: writes game-dir.txt for the game folder `p` (it must hold the game), the
/// way larp's configure.ps1 does. Needs a larp folder; refused while larp runs or a job runs.
/// Returns the folder written.
#[tauri::command]
async fn set_game_dir(p: String) -> Result<String, String> {
    blocking(move || {
        let (dir, lang) = current();
        if UPDATING.load(Ordering::SeqCst) {
            return Err(tr(&lang, "err.updating").to_string());
        }
        need_larp(&lang, &dir)?;
        if joblock::held_elsewhere(&dir) {
            return Err(tr(&lang, "err.other_launcher").into());
        }
        if procs::larp_running_strict() {
            return Err(procs::running_text(&lang).into());
        }
        gamedir::set_game_dir(&lang, &dir, &p).map(|d| d.to_string_lossy().into_owned())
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
        need_engine(LARP)?;
        let (dir, lang) = current();
        need_larp(&lang, &dir)?;
        need_no_job(&lang)?;
        if procs::larp_running_strict() {
            return Err(procs::running_text(&lang).into());
        }
        controls::save(&lang, &dir, &ops)
    })
    .await?
}

// ---------------------------------------------------------------- uninstall

/// What the uninstaller would remove, for its dialog (`uninstall::inventory`). Reads only.
#[tauri::command]
async fn uninstall_inventory() -> Result<uninstall::Inventory, String> {
    blocking(|| {
        let (dir, lang) = current();
        uninstall::inventory(&lang, &uninstall::Env::real(dir))
    })
    .await
}

/// The size of one listed item, and whether the deep check refuses it (the game inside).
#[tauri::command]
async fn uninstall_size(path: String) -> Result<uninstall::Size, String> {
    blocking(move || {
        let (dir, lang) = current();
        uninstall::size_of(&lang, &uninstall::Env::real(dir), &path)
    })
    .await?
}

/// Where the last uninstall put the saves, for "Ordner öffnen".
static SAVES_DIR: Mutex<Option<PathBuf>> = Mutex::new(None);

#[derive(Clone, Serialize)]
struct UninstallDone {
    /// false: refused or stopped before anything was deleted (`msg` says why), or stopped by an
    /// internal error midway (`partial`).
    ok: bool,
    msg: String,
    /// Stopped midway by an internal error: some of it may already be gone.
    partial: bool,
    saves_dir: Option<String>,
    /// What could not be removed, and why: the user deletes it by hand.
    failures: Vec<uninstall::Failure>,
    /// Removed once the launcher has closed.
    after_exit: Vec<String>,
    /// Left on purpose, and why (the user's own files in a larp folder, a launcher.json beside
    /// the exe).
    kept: Vec<uninstall::Failure>,
}

/// Takes the job slot for the uninstall, a backup's import and the deletion of an installation:
/// refused while larp runs or a job runs, in this window
/// or (the larp folder's lock file) another one.
fn uninstall_slot(lang: &str, dir: &Path) -> Result<UpdatingGuard, String> {
    if procs::larp_running_strict() {
        return Err(procs::running_text(lang).into());
    }
    if UPDATING.swap(true, Ordering::SeqCst) {
        return Err(tr(lang, "err.updating").into());
    }
    let guard = UpdatingGuard { folder_lock: SharedLock::default(), remove_if_empty: None };
    // as `take_slot`: only a larp folder gets the lock file (another window locks only those);
    // `uninstall::run` lets go of it before the folder holding it goes, whatever its kind
    if paths::is_larp_dir(dir) || paths::is_damaged_larp_dir(dir) {
        *lock(&guard.folder_lock) = Some(folder_lock(lang, dir)?);
    }
    Ok(guard)
}

/// Uninstalls the items `paths` from the dialog (`uninstall::run`), keeping the saves when
/// `keep_saves`, as a job: `uninstall-line` per step, then `uninstall-done`. What the launcher
/// still uses goes into the cleanup script, started now; it waits until the launcher closed.
/// Err: refused before anything started.
#[tauri::command]
async fn start_uninstall(app: AppHandle, paths: Vec<String>, keep_saves: bool) -> Result<(), String> {
    let (dir, lang) = blocking(current).await?;
    // Windows only (the UI does not offer it elsewhere): its path rules and cleanup script are
    if cfg!(target_os = "linux") {
        return Err(trf(&lang, "err.internal", &[("e", "Windows only")]));
    }
    let (d, l) = (dir.clone(), lang.clone());
    let guard = blocking(move || uninstall_slot(&l, &d)).await??;
    tauri::async_runtime::spawn_blocking(move || {
        let env = uninstall::Env::real(dir);
        let held = guard.folder_lock.clone();
        let stamp = build::local_now().replace(':', "-");
        let line = |l: &str| {
            let _ = app.emit("uninstall-line", JobLine { text: l, raw: false });
        };
        // a panic midway is not "nothing deleted": it is told apart (`partial`)
        let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            uninstall::run(&lang, &env, &paths, keep_saves, &stamp, &mut || drop(lock(&held).take()), &line)
        }))
        .map_err(|p| trf(&lang, "err.internal", &[("e", &panic_text(&*p))]));
        drop(guard);
        let stopped = |msg: String, partial: bool| UninstallDone {
            ok: false,
            msg,
            partial,
            saves_dir: None,
            failures: Vec::new(),
            after_exit: Vec::new(),
            kept: Vec::new(),
        };
        let done = match result {
            Err(msg) => stopped(msg, true),
            Ok(Err(msg)) => stopped(msg, false),
            Ok(Ok(mut out)) => {
                // the launcher's own data goes: its Google sign-in too
                let state_dir = env.appdata.as_ref().map(|a| a.join("larp-launcher").display().to_string());
                if state_dir.is_some_and(|d| paths.iter().any(|p| p.trim_end_matches('\\').eq_ignore_ascii_case(&d))) {
                    forget_google_sign_in();
                }
                if !out.after_exit.is_empty() || !out.after_exit_empty.is_empty() {
                    let temp = env.temp.clone().unwrap_or_else(std::env::temp_dir);
                    if let Err(e) = uninstall::start_cleanup(&temp, &out.after_exit, &out.after_exit_empty) {
                        let reason = trf(&lang, "err.uninst_script", &[("e", &e.to_string())]);
                        for p in out.after_exit.drain(..) {
                            out.failures.push(uninstall::Failure { path: p.display().to_string(), reason: reason.clone() });
                        }
                    }
                }
                *lock(&SAVES_DIR) = out.saves_dir.clone();
                UninstallDone {
                    ok: true,
                    msg: String::new(),
                    partial: false,
                    kept: out.kept,
                    saves_dir: out.saves_dir.map(|p| p.display().to_string()),
                    failures: out.failures,
                    after_exit: out.after_exit.iter().map(|p| p.display().to_string()).collect(),
                }
            }
        };
        let _ = app.emit("uninstall-done", done);
    });
    Ok(())
}

/// Opens the folder the last uninstall put the saves in.
#[tauri::command]
async fn open_saves_folder() -> Result<(), String> {
    blocking(|| {
        let lang = lang();
        let dir = lock(&SAVES_DIR).clone().ok_or_else(|| tr(&lang, "err.uninst_no_saves").to_string())?;
        crash::open_url(&dir.to_string_lossy()).map_err(|e| trf(&lang, "err.open_folder", &[("e", &e)]))
    })
    .await?
}

// ---------------------------------------------------------------- backup and restore

/// What the Backup page shows.
#[derive(Serialize)]
struct BackupInfo {
    /// The export dialog's default: `<Documents>\larp-backup-YYYY-MM-DD.zip`.
    export_default: String,
    /// `<larp>\backups`, where the pre-import backups go.
    backups_dir: String,
    auto: backup::AutoBackup,
    /// The newest backup that worked (the Start page's backup status, the menu dot).
    last: Option<backup::LastBackup>,
}

/// Remembers a backup of `kind` ("file", "folder", "drive") that just worked
/// (`backup::LastBackup`). A failure to save it is only logged: the backup itself worked.
fn note_backup(kind: &str) {
    let Some(last) = backup::LastBackup::now(kind) else { return };
    let _l = lock(&STATE_LOCK);
    let mut st = paths::load_state();
    st.last_backup = Some(last);
    if let Err(e) = paths::save_state(&st) {
        eprintln!("last backup: {e}");
    }
}

#[tauri::command]
async fn backup_info() -> Result<BackupInfo, String> {
    blocking(|| {
        let st = paths::load_state();
        let dir = larp_dir(&st);
        let (day, _, _) = backup::now_stamps();
        let name = format!("larp-backup-{day}.zip");
        let docs = uninstall::Env::real(dir.clone()).documents;
        BackupInfo {
            export_default: docs.map(|d| d.join(&name)).unwrap_or_else(|| PathBuf::from(&name)).display().to_string(),
            backups_dir: dir.join(backup::BACKUPS_DIR).display().to_string(),
            auto: st.auto_backup.clone(),
            last: st.last_backup.clone(),
        }
    })
    .await
}

/// Refused while larp runs (strict) or a job runs, and in a folder that is no larp folder.
fn backup_precheck(lang: &str, dir: &Path) -> Result<(), String> {
    need_larp(lang, dir)?;
    need_no_job(lang)?;
    if procs::larp_running_strict() {
        return Err(procs::running_text(lang).into());
    }
    Ok(())
}

#[derive(Serialize)]
struct ExportDone {
    path: String,
    files: usize,
    /// Files left out: their name is no portable path.
    skipped: Vec<String>,
}

/// Writes a backup of the chosen parts (`backup::export`) to `path`, from the save dialog.
#[tauri::command]
async fn backup_export(path: String, settings: bool, saves: bool) -> Result<ExportDone, String> {
    blocking(move || {
        let st = paths::load_state();
        let (dir, lang) = (larp_dir(&st), st.lang().to_string());
        backup_precheck(&lang, &dir)?;
        let prefs = backup::prefs_of(&st, &dir);
        let (_, _, created) = backup::now_stamps();
        let out = backup::export(&lang, &dir, backup::Parts { settings, saves }, Some(&prefs), &created, Path::new(&path))?;
        note_backup("file");
        Ok(ExportDone { path, files: out.manifest.files.len(), skipped: out.skipped })
    })
    .await?
}

/// Checks the backup `path` and says what an import would do (`backup::preview`). Reads only.
#[tauri::command]
async fn backup_preview(path: String) -> Result<backup::Preview, String> {
    blocking(move || {
        let st = paths::load_state();
        let (dir, lang) = (larp_dir(&st), st.lang().to_string());
        backup::preview(&lang, Path::new(&path), &dir, Some(&backup::prefs_of(&st, &dir)))
    })
    .await?
}

#[derive(Serialize)]
struct ImportDone {
    /// The backup of the files as they were before.
    pre_backup: String,
    files: usize,
    /// The launcher's preferences were taken over (the UI reloads its language and source).
    prefs: bool,
    warnings: Vec<String>,
}

/// Imports the chosen parts of the backup `path` (`backup::import`) with the job slot held:
/// refused while larp runs or a job runs, in this window or another one. The backup's launcher
/// preferences go into launcher.json afterwards.
#[tauri::command]
async fn backup_import(path: String, settings: bool, saves: bool, source: Option<bool>) -> Result<ImportDone, String> {
    blocking(move || {
        need_engine(LARP)?;
        let (dir, lang) = current();
        need_larp(&lang, &dir)?;
        // the uninstall's slot: larp not running, no job, the folder's lock file
        let guard = uninstall_slot(&lang, &dir)?;
        let prefs = backup::prefs_of(&paths::load_state(), &dir);
        let (_, stamp, created) = backup::now_stamps();
        let parts = backup::Parts { settings, saves };
        let backups = dir.join(backup::BACKUPS_DIR);
        // the install source only when ticked in the dialog
        let take_source = source.unwrap_or(false);
        let result = run_caught(&lang, || {
            let zip = Path::new(&path);
            if take_source {
                backup::import_with(&lang, zip, &dir, parts, true, Some(&prefs), &backups, &stamp, &created)
            } else {
                backup::import(&lang, zip, &dir, parts, Some(&prefs), &backups, &stamp, &created)
            }
        });
        drop(guard);
        let out = result?;
        let mut warnings = Vec::new();
        if let Some(p) = &out.prefs {
            let _l = lock(&STATE_LOCK);
            let mut st = paths::load_state();
            warnings.extend(backup::apply_prefs(&lang, &mut st, &dir, p));
            if let Err(e) = paths::save_state(&st) {
                warnings.push(trf(&lang, "err.save_choice", &[("e", &e.to_string())]));
            }
        }
        Ok(ImportDone { pre_backup: out.pre_backup.display().to_string(), files: out.files, prefs: out.prefs.is_some(), warnings })
    })
    .await?
}

/// Opens `<larp>\backups` (`which` = "pre") or the automatic backup's folder ("auto").
#[tauri::command]
async fn open_backup_folder(which: String) -> Result<(), String> {
    blocking(move || {
        let st = paths::load_state();
        let lang = st.lang().to_string();
        let dir = if which == "auto" {
            st.auto_backup.dir.clone().map(PathBuf::from).ok_or_else(|| tr(&lang, "err.backup_no_dir").to_string())?
        } else {
            larp_dir(&st).join(backup::BACKUPS_DIR)
        };
        if !dir.is_dir() {
            return Err(trf(&lang, "err.dir_not_found", &[("p", &dir.display().to_string())]));
        }
        crash::open_url(&dir.to_string_lossy()).map_err(|e| trf(&lang, "err.open_folder", &[("e", &e)]))
    })
    .await?
}

/// Stores the automatic backup's settings in launcher.json. On needs a folder and a part.
#[tauri::command]
async fn set_auto_backup(enabled: bool, dir: Option<String>, settings: bool, saves: bool) -> Result<backup::AutoBackup, String> {
    blocking(move || {
        let _l = lock(&STATE_LOCK);
        let mut st = paths::load_state();
        let lang = st.lang().to_string();
        let dir = dir.map(|d| d.trim().to_string()).filter(|d| !d.is_empty());
        let parts = backup::Parts { settings, saves };
        if enabled && dir.is_none() {
            return Err(tr(&lang, "err.backup_no_dir").to_string());
        }
        if enabled && !parts.any() {
            return Err(tr(&lang, "err.backup_no_parts").to_string());
        }
        st.auto_backup = backup::AutoBackup { enabled, dir, parts };
        paths::save_state(&st).map_err(|e| trf(&lang, "err.save_choice", &[("e", &e.to_string())]))?;
        Ok(st.auto_backup.clone())
    })
    .await?
}

#[derive(Clone, Serialize)]
struct AutoBackupDone {
    ok: bool,
    msg: String,
    path: Option<String>,
    /// Older automatic backups deleted (the newest `backup::AUTO_KEEP` stay).
    deleted: usize,
}

/// Waits (at most `limit`) until no job runs in this window and no other window holds the
/// folder's lock file.
fn wait_for_no_job(dir: &Path, limit: std::time::Duration) {
    let until = std::time::Instant::now() + limit;
    while (UPDATING.load(Ordering::SeqCst) || joblock::held_elsewhere(dir)) && std::time::Instant::now() < until {
        std::thread::sleep(std::time::Duration::from_secs(1));
    }
}

/// After a run of larp: the automatic backup into the chosen folder, when it is on
/// (`backup::auto_backup`), and the one into Google Drive, when that is on
/// (`drive_backup_after_run`). A failure (the folder missing, say) is logged and told as
/// `auto-backup-done` / `gdrive-backup-done`; it never stops anything else.
fn auto_backup_after_run(app: &AppHandle, dir: &Path) {
    let st = paths::load_state();
    let auto = st.auto_backup.clone();
    if let Some(target) = auto.dir.as_deref().filter(|_| auto.enabled) {
        let lang = st.lang().to_string();
        let prefs = backup::prefs_of(&st, dir);
        let (_, stamp, created) = backup::now_stamps();
        let result = with_backup_slot(&lang, dir, || {
            run_caught(&lang, || backup::auto_backup(&lang, dir, Path::new(target), auto.parts, Some(&prefs), &stamp, &created))
        });
        let done = match result {
            Ok(out) => {
                note_backup("folder");
                AutoBackupDone { ok: true, msg: String::new(), path: Some(out.path.display().to_string()), deleted: out.deleted.len() }
            }
            Err(e) => {
                eprintln!("automatic backup: {e}");
                AutoBackupDone { ok: false, msg: e, path: None, deleted: 0 }
            }
        };
        let _ = app.emit("auto-backup-done", done);
    }
    drive_backup_after_run(app, dir);
}

/// Runs `f` with the job slot held (`backup::with_slot`), so a backup never reads while a job
/// (or another window) works in the folder; waits up to 30 minutes for a running job.
fn with_backup_slot<T>(lang: &str, dir: &Path, f: impl FnOnce() -> Result<T, String>) -> Result<T, String> {
    let try_take = || match take_slot(lang, dir) {
        Ok(Some(g)) => backup::Slot::Held(g),
        _ => backup::Slot::Busy,
    };
    let wait = || wait_for_no_job(dir, std::time::Duration::from_secs(30 * 60));
    backup::with_slot(lang, try_take, wait, f)
}

// ---------------------------------------------------------------- Google Drive backup

/// Set while a Google sign-in waits for the browser (one at a time).
static GDRIVE_SIGNING_IN: AtomicBool = AtomicBool::new(false);
/// "Abbrechen" of a waiting sign-in.
static GDRIVE_CANCEL: AtomicBool = AtomicBool::new(false);

/// What the Google Drive part of the backup card shows.
#[derive(Serialize)]
struct DriveInfo {
    /// This build has an OAuth client (`gdrive::client`).
    available: bool,
    /// Signed in: an account in launcher.json and its refresh token in the Credential Manager.
    connected: bool,
    email: Option<String>,
    auto: bool,
    signing_in: bool,
    /// "Behalten": backups without a label kept in Drive; 0: all.
    keep: u32,
}

fn drive_info_of(st: &paths::LauncherState) -> DriveInfo {
    let available = gdrive::client().is_some();
    let g = &st.google_drive;
    let connected = available && g.email.is_some() && gdrive::Secrets::read(&gdrive::CredStore).is_some();
    DriveInfo {
        available,
        connected,
        email: g.email.clone().filter(|_| connected),
        auto: g.auto && connected,
        signing_in: GDRIVE_SIGNING_IN.load(Ordering::SeqCst),
        keep: gdrive::keep_or_default(g.keep),
    }
}

/// Changes the Drive part of launcher.json under the state lock.
fn update_drive(lang: &str, f: impl FnOnce(&mut gdrive::DriveState)) -> Result<paths::LauncherState, String> {
    let _l = lock(&STATE_LOCK);
    let mut st = paths::load_state();
    f(&mut st.google_drive);
    paths::save_state(&st).map_err(|e| trf(lang, "err.save_choice", &[("e", &e.to_string())]))?;
    Ok(st)
}

fn drive_client(lang: &str) -> Result<gdrive::Client, String> {
    gdrive::client().ok_or_else(|| tr(lang, "err.gdrive_unavailable").to_string())
}

/// A valid access token; a refresh token Google no longer takes signs the account out here.
fn drive_token(lang: &str, http: &dyn gdrive::Http) -> Result<String, String> {
    let c = drive_client(lang)?;
    let mut expired = false;
    let r = gdrive::access_token(lang, http, c, &gdrive::CredStore, &mut expired);
    if expired {
        let _ = update_drive(lang, |g| {
            *g = gdrive::DriveState { parts: g.parts, keep: g.keep, cache_limit_mb: g.cache_limit_mb, ..Default::default() }
        });
    }
    r
}

/// Our backup folder's id (found or made, remembered in launcher.json).
fn drive_folder(lang: &str, http: &dyn gdrive::Http, token: &str) -> Result<String, String> {
    let known = paths::load_state().google_drive.folder_id;
    let id = gdrive::ensure_folder(lang, http, token, known.as_deref())?;
    if known.as_deref() != Some(id.as_str()) {
        let keep = id.clone();
        update_drive(lang, move |g| g.folder_id = Some(keep))?;
    }
    Ok(id)
}

/// `%TEMP%\larp-launcher-gdrive\<sub>`, emptied: where a backup waits for its upload or a
/// download for its import.
fn drive_tmp(lang: &str, sub: &str) -> Result<PathBuf, String> {
    let d = std::env::temp_dir().join("larp-launcher-gdrive").join(sub);
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).map_err(|e| trf(lang, "err.write_file", &[("file", &d.display().to_string()), ("e", &e.to_string())]))?;
    Ok(d)
}

#[derive(Clone, Serialize)]
struct DriveBackupDone {
    ok: bool,
    msg: String,
    /// The backup's name in Drive.
    name: Option<String>,
    files: usize,
    /// Older backups moved to the Drive trash (the newest "Behalten" stay, labeled ones too).
    deleted: usize,
}

/// Writes the backup of `parts` to a temp zip (`backup::export`, the automatic backup's name).
fn drive_export(
    lang: &str,
    dir: &Path,
    parts: backup::Parts,
    prefs: &backup::LauncherPrefs,
    sub: &str,
) -> Result<(PathBuf, usize), String> {
    let (_, stamp, created) = backup::now_stamps();
    let zip = drive_tmp(lang, sub)?.join(backup::auto_name(&stamp));
    let out = backup::export(lang, dir, parts, Some(prefs), &created, &zip)?;
    Ok((zip, out.manifest.files.len()))
}

/// Uploads the temp zip `zip` with `props` into our Drive folder and prunes the older ones
/// ("Behalten"); the temp zip is removed either way.
fn drive_send(lang: &str, zip: &Path, files: usize, props: &gdrive::BackupProps) -> Result<DriveBackupDone, String> {
    let r = (|| {
        let http = gdrive::Ureq;
        let token = drive_token(lang, &http)?;
        let folder = drive_folder(lang, &http, &token)?;
        let name = zip.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        let up = gdrive::upload(lang, &http, &token, &folder, &name, zip, props)?;
        note_backup("drive");
        let keep = gdrive::keep_or_default(paths::load_state().google_drive.keep);
        let deleted = gdrive::prune(lang, &http, &token, &folder, keep).unwrap_or_else(|e| {
            eprintln!("google drive prune: {e}");
            0
        });
        Ok(DriveBackupDone { ok: true, msg: String::new(), name: Some(up.name), files, deleted })
    })();
    let _ = std::fs::remove_file(zip);
    r
}

/// After a run: the backup into Google Drive when that is on and an account is connected.
/// Reads the folder with the job slot held; the upload runs after it is let go.
fn drive_backup_after_run(app: &AppHandle, dir: &Path) {
    let st = paths::load_state();
    let info = drive_info_of(&st);
    if !info.auto || !st.google_drive.parts.any() {
        return;
    }
    let lang = st.lang().to_string();
    let prefs = backup::prefs_of(&st, dir);
    let parts = st.google_drive.parts;
    let result =
        with_backup_slot(&lang, dir, || run_caught(&lang, || drive_export(&lang, dir, parts, &prefs, "auto"))).and_then(|(zip, files)| {
            let props = gdrive::BackupProps { parts, auto: true, label: None };
            run_caught(&lang, || drive_send(&lang, &zip, files, &props))
        });
    let done = result.unwrap_or_else(|e| {
        eprintln!("google drive backup: {e}");
        DriveBackupDone { ok: false, msg: e, name: None, files: 0, deleted: 0 }
    });
    let _ = app.emit("gdrive-backup-done", done);
}

#[tauri::command]
async fn gdrive_info() -> Result<DriveInfo, String> {
    blocking(|| drive_info_of(&paths::load_state())).await
}

/// Clears the sign-in flag when the sign-in ends, however it ends.
struct SigningIn;

impl Drop for SigningIn {
    fn drop(&mut self) {
        GDRIVE_SIGNING_IN.store(false, Ordering::SeqCst);
    }
}

/// "Mit Google anmelden": opens Google's sign-in in the browser (PKCE, loopback redirect on a
/// free port), waits up to 5 minutes for the redirect, exchanges the code, stores the refresh
/// token in the Credential Manager and the account's email in launcher.json.
#[tauri::command]
async fn gdrive_sign_in() -> Result<DriveInfo, String> {
    blocking(|| {
        let lang = lang();
        let c = drive_client(&lang)?;
        if GDRIVE_SIGNING_IN.swap(true, Ordering::SeqCst) {
            return Err(tr(&lang, "err.gdrive_busy").to_string());
        }
        let _flag = SigningIn;
        GDRIVE_CANCEL.store(false, Ordering::SeqCst);
        let listen_err = |e: &dyn std::fmt::Display| trf(&lang, "err.gdrive_listen", &[("e", &e.to_string())]);
        let listener = std::net::TcpListener::bind(("127.0.0.1", 0)).map_err(|e| listen_err(&e))?;
        let port = listener.local_addr().map_err(|e| listen_err(&e))?.port();
        let redirect = gdrive::redirect_uri(port);
        let verifier = gdrive::new_verifier().map_err(|e| listen_err(&e))?;
        let state = gdrive::new_state().map_err(|e| listen_err(&e))?;
        let url = gdrive::auth_url(c.id, &redirect, &gdrive::pkce_challenge(&verifier), &state);
        // only Google's own sign-in page is opened
        if !url.starts_with("https://accounts.google.com/") {
            return Err(trf(&lang, "err.gdrive_browser", &[("e", "url")]));
        }
        crash::open_url(&url).map_err(|e| trf(&lang, "err.gdrive_browser", &[("e", &e)]))?;
        let deadline = std::time::Instant::now() + gdrive::LOGIN_TIMEOUT;
        let code = gdrive::wait_for_code(&lang, &listener, &state, deadline, &GDRIVE_CANCEL).map_err(|e| match e {
            gdrive::LoginError::Denied(_) => tr(&lang, "err.gdrive_denied").to_string(),
            gdrive::LoginError::Timeout => tr(&lang, "err.gdrive_timeout").to_string(),
            gdrive::LoginError::Cancelled => tr(&lang, "err.gdrive_cancelled").to_string(),
            gdrive::LoginError::Io(e) => listen_err(&e),
        })?;
        drop(listener);
        let http = gdrive::Ureq;
        let t = gdrive::exchange_code(&lang, &http, c, &code, &verifier, &redirect)?;
        if !gdrive::has_drive_scope(t.scope.as_deref()) {
            let _ = gdrive::revoke(&http, t.refresh_token.as_deref().unwrap_or(&t.access_token));
            return Err(tr(&lang, "err.gdrive_scope").to_string());
        }
        let rt = t.refresh_token.clone().ok_or_else(|| tr(&lang, "err.gdrive_no_refresh").to_string())?;
        gdrive::Secrets::write(&gdrive::CredStore, &rt)
            .map_err(|e| trf(&lang, if cfg!(target_os = "linux") { "err.gdrive_keyring" } else { "err.gdrive_cred" }, &[("e", &e)]))?;
        gdrive::remember_access(&t);
        let email = gdrive::account_email(&http, &t).unwrap_or_else(|| "Google".to_string());
        // another account may have another folder
        let st = update_drive(&lang, move |g| {
            g.email = Some(email);
            g.folder_id = None;
        })?;
        Ok(drive_info_of(&st))
    })
    .await?
}

/// Stops a sign-in that waits for the browser.
#[tauri::command]
fn gdrive_cancel_sign_in() {
    GDRIVE_CANCEL.store(true, Ordering::SeqCst);
}

/// Revokes the stored refresh token at Google (best effort) and deletes it from the
/// Credential Manager; the access token in memory goes too.
fn forget_google_sign_in() {
    if let Some(rt) = gdrive::Secrets::read(&gdrive::CredStore) {
        if let Err(e) = gdrive::revoke(&gdrive::Ureq, &rt) {
            eprintln!("google sign-out: revoke failed: {e}");
        }
    }
    gdrive::Secrets::delete(&gdrive::CredStore);
    gdrive::forget_access();
}

/// "Abmelden": revokes the refresh token at Google (best effort), deletes it from the
/// Credential Manager and forgets the account in launcher.json.
#[tauri::command]
async fn gdrive_sign_out() -> Result<DriveInfo, String> {
    blocking(|| {
        let lang = lang();
        forget_google_sign_in();
        let st = update_drive(&lang, |g| {
            *g = gdrive::DriveState { parts: g.parts, keep: g.keep, cache_limit_mb: g.cache_limit_mb, ..Default::default() }
        })?;
        Ok(drive_info_of(&st))
    })
    .await?
}

/// "Nach jedem Spielende auch in Google Drive sichern", with the card's ticks.
#[tauri::command]
async fn gdrive_set_auto(on: bool, settings: bool, saves: bool) -> Result<DriveInfo, String> {
    blocking(move || {
        let lang = lang();
        let parts = backup::Parts { settings, saves };
        if on && !parts.any() {
            return Err(tr(&lang, "err.backup_no_parts").to_string());
        }
        let st = update_drive(&lang, move |g| {
            g.auto = on;
            g.parts = parts;
        })?;
        Ok(drive_info_of(&st))
    })
    .await?
}

/// "Behalten": how many backups without a label stay in Drive (5, 10, 20, 50; 0: all).
#[tauri::command]
async fn gdrive_set_keep(keep: u32) -> Result<DriveInfo, String> {
    blocking(move || {
        let lang = lang();
        let keep = gdrive::keep_or_default(keep);
        let st = update_drive(&lang, move |g| g.keep = keep)?;
        Ok(drive_info_of(&st))
    })
    .await?
}

/// "Jetzt in Google Drive sichern": the backup of the chosen parts with the optional label
/// ("Bezeichnung"), uploaded.
#[tauri::command]
async fn gdrive_backup_now(settings: bool, saves: bool, label: Option<String>) -> Result<DriveBackupDone, String> {
    blocking(move || {
        let st = paths::load_state();
        let (dir, lang) = (larp_dir(&st), st.lang().to_string());
        drive_client(&lang)?;
        backup_precheck(&lang, &dir)?;
        let prefs = backup::prefs_of(&st, &dir);
        let parts = backup::Parts { settings, saves };
        let props = gdrive::BackupProps { parts, auto: false, label: label.as_deref().and_then(gdrive::sanitize_label) };
        let (zip, files) = drive_export(&lang, &dir, parts, &prefs, "upload")?;
        drive_send(&lang, &zip, files, &props)
    })
    .await?
}

/// Our backups in Drive, newest first, with what they hold.
#[tauri::command]
async fn gdrive_list() -> Result<Vec<gdrive::DriveItem>, String> {
    blocking(|| {
        let lang = lang();
        let http = gdrive::Ureq;
        let token = drive_token(&lang, &http)?;
        let folder = drive_folder(&lang, &http, &token)?;
        Ok(gdrive::list(&lang, &http, &token, &folder)?.iter().map(gdrive::item_of).collect())
    })
    .await?
}

/// "Löschen": moves our backup `id` (in our folder, made by the launcher) to the Drive trash.
#[tauri::command]
async fn gdrive_delete(id: String) -> Result<(), String> {
    blocking(move || {
        let lang = lang();
        let http = gdrive::Ureq;
        let token = drive_token(&lang, &http)?;
        let folder = drive_folder(&lang, &http, &token)?;
        gdrive::delete(&lang, &http, &token, &folder, &id)
    })
    .await?
}

/// Downloads our backup `id` to a temp file for the import (`backup_preview`, `backup_import`);
/// returns its path. Only a backup of ours in our folder is downloaded.
#[tauri::command]
async fn gdrive_download(id: String) -> Result<String, String> {
    blocking(move || {
        let lang = lang();
        let http = gdrive::Ureq;
        let token = drive_token(&lang, &http)?;
        let folder = drive_folder(&lang, &http, &token)?;
        let file = gdrive::list(&lang, &http, &token, &folder)?
            .into_iter()
            .find(|f| f.id == id)
            .ok_or_else(|| tr(&lang, "err.gdrive_not_found").to_string())?;
        // `list` keeps only names of the pattern, so the name is a plain file name
        let dest = drive_tmp(&lang, "restore")?.join(&file.name);
        gdrive::download(&lang, &http, &token, &file.id, &dest)?;
        Ok(dest.display().to_string())
    })
    .await?
}

// ---------------------------------------------------------------- shader and pipeline cache backup

/// "Abbrechen" of a running cache backup, restore or upload.
static CACHE_CANCEL: AtomicBool = AtomicBool::new(false);
/// This PC's GPU and driver, read once per launcher start.
static CACHE_GPU: OnceLock<cachebackup::GpuId> = OnceLock::new();
/// The Drive quota and when it was asked, so the card's ticks do not ask Drive each time.
static DRIVE_QUOTA: Mutex<Option<(std::time::Instant, Option<gdrive::Quota>)>> = Mutex::new(None);

fn cache_gpu() -> &'static cachebackup::GpuId {
    CACHE_GPU.get_or_init(cachebackup::detect_gpu)
}

/// What the cache part of the backup card shows.
#[derive(Serialize)]
struct CacheInfo {
    /// The save dialog's default: `<Documents>\larp-cache-<gpu>-<driver>-<larp>-<day>.zip`.
    default_path: String,
    gpu: cachebackup::GpuId,
    larp: cachebackup::LarpId,
    /// The subfolders ticked first.
    defaults: [&'static str; 2],
    /// The largest cache backup offered for Google Drive, in MiB.
    drive_limit_mb: u64,
}

#[tauri::command]
async fn cache_info() -> Result<CacheInfo, String> {
    blocking(|| {
        let st = paths::load_state();
        let dir = larp_dir(&st);
        let (day, _, _) = backup::now_stamps();
        let gpu = cache_gpu().clone();
        let larp = cachebackup::larp_id(&dir);
        let name = cachebackup::default_name(&gpu, &larp, &day);
        let docs = uninstall::Env::real(dir.clone()).documents;
        CacheInfo {
            default_path: docs.map(|d| d.join(&name)).unwrap_or_else(|| PathBuf::from(&name)).display().to_string(),
            gpu,
            larp,
            defaults: cachebackup::DEFAULT_PARTS,
            drive_limit_mb: gdrive::cache_limit_or_default(st.google_drive.cache_limit_mb),
        }
    })
    .await
}

/// The size of each cache subfolder (reads only; takes a few seconds for 15 GB).
#[tauri::command]
async fn cache_sizes() -> Result<Vec<cachebackup::SubSize>, String> {
    blocking(|| cachebackup::sizes(&current().0)).await
}

#[derive(Clone, Serialize)]
struct CacheProgress {
    /// `backup`, `restore` or `upload`.
    phase: &'static str,
    done: u64,
    total: u64,
    /// Bytes per second since the phase started.
    rate: u64,
}

#[derive(Clone, Serialize, Default)]
struct CacheDone {
    ok: bool,
    /// `backup` or `restore`.
    op: &'static str,
    msg: String,
    path: Option<String>,
    files: usize,
    bytes: u64,
    /// Files left out of a backup (no portable name).
    skipped: usize,
    /// The subfolders restored.
    parts: Vec<String>,
    /// The backup's name in Google Drive, when uploaded.
    drive: Option<String>,
    /// Why the upload failed or was left out; the local backup is fine then.
    drive_error: Option<String>,
}

/// `cache-progress` events of `phase`, with the rate since now.
fn cache_reporter(app: AppHandle, phase: &'static str) -> impl Fn(u64, u64) {
    let start = std::time::Instant::now();
    move |done, total| {
        let secs = start.elapsed().as_secs_f64();
        let rate = if secs > 0.2 { (done as f64 / secs) as u64 } else { 0 };
        let _ = app.emit("cache-progress", CacheProgress { phase, done, total, rate });
    }
}

/// The job slot for a cache backup or restore: a larp folder, larp not running (strict), no
/// job in this window or another one.
fn cache_slot(lang: &str, dir: &Path) -> Result<UpdatingGuard, String> {
    need_larp(lang, dir)?;
    if procs::larp_running_strict() {
        return Err(procs::running_text(lang).into());
    }
    take_slot(lang, dir)?.ok_or_else(|| tr(lang, "err.updating").to_string())
}

/// The Drive quota, asked at most every 5 minutes (None: Drive does not tell it).
fn drive_quota(http: &dyn gdrive::Http, token: &str) -> Option<gdrive::Quota> {
    let mut q = lock(&DRIVE_QUOTA);
    if let Some((at, v)) = *q {
        if at.elapsed() < std::time::Duration::from_secs(300) {
            return v;
        }
    }
    let v = gdrive::quota(http, token);
    *q = Some((std::time::Instant::now(), v));
    v
}

/// Whether a cache backup of `size` bytes may go to Drive now (`gdrive::cache_gate`).
fn cache_gate_now(http: &dyn gdrive::Http, token: &str, size: u64) -> gdrive::CacheGate {
    let limit = gdrive::cache_limit_or_default(paths::load_state().google_drive.cache_limit_mb) * 1024 * 1024;
    gdrive::cache_gate(size, limit, drive_quota(http, token).as_ref())
}

/// The text of a gate that says no.
fn cache_gate_text(lang: &str, g: &gdrive::CacheGate) -> String {
    let size = install::fmt_size(g.size);
    if g.reason == Some("no_space") {
        let free = install::fmt_size(g.free.unwrap_or(0));
        trf(lang, "err.cache_drive_full", &[("size", &size), ("free", &free)])
    } else {
        trf(lang, "err.cache_drive_too_big", &[("size", &size), ("limit", &install::fmt_size(g.limit))])
    }
}

/// Uploads the cache backup `zip` into our Drive folder in chunks (`gdrive::upload_chunked`),
/// after the size gate; returns its name in Drive.
fn cache_upload(app: &AppHandle, lang: &str, zip: &Path, m: &cachebackup::CacheManifest) -> Result<String, String> {
    let http = gdrive::Ureq;
    let token = drive_token(lang, &http)?;
    let size = std::fs::metadata(zip).map(|x| x.len()).unwrap_or(0);
    let gate = cache_gate_now(&http, &token, size);
    if !gate.ok {
        return Err(cache_gate_text(lang, &gate));
    }
    let folder = drive_folder(lang, &http, &token)?;
    let file_name = zip.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    let name = if cachebackup::is_cache_name(&file_name) {
        file_name
    } else {
        cachebackup::default_name(&m.gpu, &m.larp, m.created.get(..10).unwrap_or(""))
    };
    let props =
        gdrive::CacheProps { gpu: m.gpu.name.clone(), driver: m.gpu.driver.clone(), larp: m.larp.version.clone().unwrap_or_default() };
    let meta = gdrive::cache_metadata(&name, &folder, &props);
    let report = cache_reporter(app.clone(), "upload");
    let opts =
        gdrive::Chunked { chunk: gdrive::CACHE_CHUNK, retries: 5, progress: &report, cancel: &CACHE_CANCEL, pause: &gdrive::backoff };
    let up = gdrive::upload_chunked(lang, &http, &token, &meta, zip, &opts)?;
    // the quota changed
    *lock(&DRIVE_QUOTA) = None;
    Ok(up.name)
}

/// "Cache sichern …": writes the cache backup of `parts` to `path` (save dialog) as a job with
/// `cache-progress` and `cache-done`; with `drive`, uploads it afterwards (the slot is let go
/// before). Ok(true): started. Err: refused (larp runs, a job runs, ...).
#[tauri::command]
async fn cache_backup_start(app: AppHandle, path: String, parts: Vec<String>, drive: bool) -> Result<bool, String> {
    let (dir, lang) = blocking(current).await?;
    let (d, l) = (dir.clone(), lang.clone());
    let guard = blocking(move || cache_slot(&l, &d)).await??;
    CACHE_CANCEL.store(false, Ordering::SeqCst);
    tauri::async_runtime::spawn_blocking(move || {
        let (_, _, created) = backup::now_stamps();
        let gpu = cache_gpu().clone();
        let larp = cachebackup::larp_id(&dir);
        let report = cache_reporter(app.clone(), "backup");
        let progress = cachebackup::Progress { cancel: &CACHE_CANCEL, report: &report };
        let dest = PathBuf::from(&path);
        let result = run_caught(&lang, || cachebackup::backup(&lang, &dir, &parts, &gpu, &larp, &created, &dest, &progress));
        drop(guard);
        let done = match result {
            Ok(out) => {
                let mut done = CacheDone {
                    ok: true,
                    op: "backup",
                    path: Some(path.clone()),
                    files: out.manifest.files.len(),
                    bytes: out.bytes,
                    skipped: out.skipped.len(),
                    ..Default::default()
                };
                if drive {
                    match run_caught(&lang, || cache_upload(&app, &lang, &dest, &out.manifest)) {
                        Ok(name) => done.drive = Some(name),
                        Err(e) => done.drive_error = Some(e),
                    }
                }
                done
            }
            Err(msg) => CacheDone { ok: false, op: "backup", msg, ..Default::default() },
        };
        let _ = app.emit("cache-done", done);
    });
    Ok(true)
}

/// Checks the cache backup `path` and compares it with this PC (`cachebackup::preview`).
#[tauri::command]
async fn cache_preview(path: String) -> Result<cachebackup::Preview, String> {
    blocking(move || {
        let (dir, lang) = current();
        let larp = cachebackup::larp_id(&dir);
        cachebackup::preview(&lang, Path::new(&path), &dir, cache_gpu(), &larp)
    })
    .await?
}

/// Whether `path` is a download of `gdrive_cache_download` (removed after its restore).
fn is_cache_download(path: &Path) -> bool {
    let tmp = std::env::temp_dir().join("larp-launcher-gdrive").join("cache-restore");
    path.parent().is_some_and(|p| p == tmp)
}

/// "Wiederherstellen": restores the subfolders `parts` of the cache backup `path` as a job
/// (`cache-progress`, `cache-done`). Ok(true): started.
#[tauri::command]
async fn cache_restore_start(app: AppHandle, path: String, parts: Vec<String>) -> Result<bool, String> {
    blocking(|| need_engine(LARP)).await??;
    let (dir, lang) = blocking(current).await?;
    let (d, l) = (dir.clone(), lang.clone());
    let guard = blocking(move || cache_slot(&l, &d)).await??;
    CACHE_CANCEL.store(false, Ordering::SeqCst);
    tauri::async_runtime::spawn_blocking(move || {
        let (_, stamp, _) = backup::now_stamps();
        let report = cache_reporter(app.clone(), "restore");
        let progress = cachebackup::Progress { cancel: &CACHE_CANCEL, report: &report };
        let zip = PathBuf::from(&path);
        let result = run_caught(&lang, || cachebackup::restore(&lang, &zip, &dir, &parts, &stamp, &progress));
        drop(guard);
        let done = match result {
            Ok(out) => {
                if is_cache_download(&zip) {
                    let _ = std::fs::remove_file(&zip);
                }
                CacheDone {
                    ok: true,
                    op: "restore",
                    path: Some(path),
                    files: out.files,
                    bytes: out.bytes,
                    parts: out.parts,
                    ..Default::default()
                }
            }
            Err(msg) => CacheDone { ok: false, op: "restore", msg, ..Default::default() },
        };
        let _ = app.emit("cache-done", done);
    });
    Ok(true)
}

/// What the new-installation dialog shows for "Also copy the shader & pipeline cache": the
/// current installation's cache (`cachebackup::copy_plan`), whether its pipeline blobs fit this
/// PC's driver, and the free space at `target`.
#[derive(Serialize)]
struct CacheCopyCheck {
    /// The current installation is a larp folder with a cache to copy.
    available: bool,
    bytes: u64,
    files: usize,
    /// The bytes with 10 % to spare (`cachebackup::need_with_margin`).
    need: u64,
    /// Free bytes at `target`; None when unknown.
    free: Option<u64>,
    space_ok: bool,
    driver: cachebackup::DriverCheck,
    /// The larp version of the current installation, for the hint.
    larp: cachebackup::LarpId,
}

#[tauri::command]
async fn cache_copy_check(target: String) -> Result<CacheCopyCheck, String> {
    blocking(move || {
        let (dir, _) = current();
        let gpu = cache_gpu();
        let installed = paths::is_larp_dir(&dir);
        let plan = if installed { cachebackup::copy_plan(&dir, gpu) } else { Vec::new() };
        let bytes: u64 = plan.iter().map(|(_, _, s)| s).sum();
        let need = cachebackup::need_with_margin(bytes);
        let target = target.trim().trim_matches('"').trim();
        let free = if target.is_empty() { None } else { cachebackup::free_bytes(Path::new(target)) };
        CacheCopyCheck {
            available: !plan.is_empty(),
            bytes,
            files: plan.len(),
            need,
            free,
            space_ok: cachebackup::space_ok(need, free),
            driver: cachebackup::driver_check(&cachebackup::blob_drivers(&dir), gpu),
            larp: cachebackup::larp_id(&dir),
        }
    })
    .await
}

/// After a successful job in `dir`: the pending copy of another installation's shader and
/// pipeline cache (`installs::take_pending_cache`), as the job's last step with progress and
/// Cancel. Left out (with the reason) when larp would not use it. Its log line, if one was
/// pending.
fn pending_cache(app: &AppHandle, lang: &str, dir: &Path) -> Option<String> {
    let from = {
        let _l = lock(&STATE_LOCK);
        let mut st = paths::load_state();
        let from = installs::take_pending_cache(&mut st, dir)?;
        if let Err(e) = paths::save_state(&st) {
            eprintln!("installation not saved: {e}");
        }
        from
    };
    let shown = from.display().to_string();
    let gpu = cache_gpu();
    if let Some(d) = cachebackup::copy_blocker(&from, gpu, &cachebackup::larp_id(&from), &cachebackup::larp_id(dir)) {
        let key = if d.what == "driver" { "msg.inst_cache_skip_driver" } else { "msg.inst_cache_skip_larp" };
        let unknown = tr(lang, "msg.inst_cache_unknown");
        let or_unknown = |v: &str| if v.trim().is_empty() { unknown.to_string() } else { v.to_string() };
        return Some(trf(lang, key, &[("from", &or_unknown(&d.from)), ("to", &or_unknown(&d.to))]));
    }
    emit_line(app, &trf(lang, "msg.inst_cache_copying", &[("p", &shown)]));
    CANCEL.store(false, Ordering::SeqCst);
    let _ = app.emit("job-cancellable", true);
    let report = |done: u64, total: u64| {
        let _ = app.emit("job-progress", JobProgress { done, total });
    };
    let progress = cachebackup::Progress { cancel: &CANCEL, report: &report };
    let result = run_caught(lang, || cachebackup::copy_cache(lang, &from, dir, gpu, &progress));
    let _ = app.emit("job-cancellable", false);
    Some(match result {
        Ok(out) if out.files == 0 => trf(lang, "msg.inst_cache_kept", &[("p", &shown)]),
        Ok(out) => {
            trf(lang, "msg.inst_cache_copied", &[("n", &out.files.to_string()), ("size", &install::fmt_size(out.bytes)), ("p", &shown)])
        }
        Err(e) => trf(lang, "err.inst_cache_copy", &[("p", &shown), ("e", &e)]),
    })
}

/// "Abbrechen" of the running cache backup, restore or upload.
#[tauri::command]
fn cache_cancel() {
    CACHE_CANCEL.store(true, Ordering::SeqCst);
}

/// Whether a cache backup of about `size` bytes may go to Google Drive (size limit and the
/// Drive's free quota, when Drive tells it).
#[tauri::command]
async fn cache_drive_gate(size: u64) -> Result<gdrive::CacheGate, String> {
    blocking(move || {
        let lang = lang();
        let http = gdrive::Ureq;
        let token = drive_token(&lang, &http)?;
        Ok(cache_gate_now(&http, &token, size))
    })
    .await?
}

/// The largest cache backup offered for Drive (1, 2, 5, 10 or 20 GB, in MiB).
#[tauri::command]
async fn gdrive_set_cache_limit(mb: u64) -> Result<u64, String> {
    blocking(move || {
        let lang = lang();
        let mb = gdrive::cache_limit_or_default(mb);
        update_drive(&lang, move |g| g.cache_limit_mb = mb)?;
        Ok(mb)
    })
    .await?
}

/// Our cache backups in Drive, newest first (apart from the settings and saves backups).
#[tauri::command]
async fn gdrive_cache_list() -> Result<Vec<gdrive::CacheItem>, String> {
    blocking(|| {
        let lang = lang();
        let http = gdrive::Ureq;
        let token = drive_token(&lang, &http)?;
        let folder = drive_folder(&lang, &http, &token)?;
        Ok(gdrive::list_cache(&lang, &http, &token, &folder)?.iter().map(gdrive::cache_item_of).collect())
    })
    .await?
}

/// Downloads our cache backup `id` to a temp file for `cache_preview` / `cache_restore_start`;
/// returns its path. Checks the free space in the temp folder first.
#[tauri::command]
async fn gdrive_cache_download(id: String) -> Result<String, String> {
    blocking(move || {
        let lang = lang();
        let http = gdrive::Ureq;
        let token = drive_token(&lang, &http)?;
        let folder = drive_folder(&lang, &http, &token)?;
        let file = gdrive::list_cache(&lang, &http, &token, &folder)?
            .into_iter()
            .find(|f| f.id == id)
            .ok_or_else(|| tr(&lang, "err.gdrive_not_found").to_string())?;
        let dir = drive_tmp(&lang, "cache-restore")?;
        cachebackup::check_space(&lang, &dir, file.size)?;
        // `list_cache` keeps only cache names, so the name is a plain file name
        let dest = dir.join(&file.name);
        gdrive::download_cache(&lang, &http, &token, &file.id, &dest, file.size.saturating_add(1024 * 1024))?;
        Ok(dest.display().to_string())
    })
    .await?
}

/// "Löschen" of a cache backup in Drive: to the Drive trash.
#[tauri::command]
async fn gdrive_cache_delete(id: String) -> Result<(), String> {
    blocking(move || {
        let lang = lang();
        let http = gdrive::Ureq;
        let token = drive_token(&lang, &http)?;
        let folder = drive_folder(&lang, &http, &token)?;
        gdrive::delete_cache(&lang, &http, &token, &folder, &id)
    })
    .await?
}

/// Closes the launcher after an uninstall (its cleanup script then removes what it still used).
#[tauri::command]
fn quit_launcher(app: AppHandle) {
    app.exit(0);
}

/// "larp Launcher 0.3.0": the window title with the version from Cargo.toml.
fn window_title() -> String {
    format!("larp Launcher {}", env!("CARGO_PKG_VERSION"))
}

/// The window's size at start (tauri.conf.json) and its least size there.
const WINDOW_SIZE: (f64, f64) = (1440.0, 900.0);
const WINDOW_MIN: (f64, f64) = (900.0, 640.0);

/// The start size on a monitor whose work area (logical pixels) is `work`: the configured size,
/// shrunk to the work area less a margin of 5 % when that is smaller, never below the least size.
fn fitted_window_size(work: (f64, f64)) -> (f64, f64) {
    let fit = |want: f64, room: f64, min: f64| want.min((room * 0.95).floor()).max(min);
    (fit(WINDOW_SIZE.0, work.0, WINDOW_MIN.0), fit(WINDOW_SIZE.1, work.1, WINDOW_MIN.1))
}

/// Shrinks the window to the current monitor's work area when 1440x900 does not fit, and centres
/// it (on that work area, so the taskbar does not cover it).
fn fit_window(w: &tauri::WebviewWindow) {
    let Ok(Some(m)) = w.current_monitor() else { return };
    let scale = m.scale_factor();
    let area = m.work_area();
    let work = (f64::from(area.size.width) / scale, f64::from(area.size.height) / scale);
    let (width, height) = fitted_window_size(work);
    if (width, height) != WINDOW_SIZE {
        let _ = w.set_size(tauri::LogicalSize::new(width, height));
    }
    let Ok(outer) = w.outer_size() else { return };
    let x = area.position.x + (area.size.width as i32 - outer.width as i32).max(0) / 2;
    let y = area.position.y + (area.size.height as i32 - outer.height as i32).max(0) / 2;
    let _ = w.set_position(tauri::PhysicalPosition::new(x, y));
}

fn main() {
    // WebKit's DMA-BUF renderer shows an empty window with NVIDIA's driver; nothing else runs yet,
    // so setting a variable is safe
    #[cfg(target_os = "linux")]
    if Path::new("/proc/driver/nvidia").exists() && std::env::var_os("WEBKIT_DISABLE_DMABUF_RENDERER").is_none() {
        std::env::set_var("WEBKIT_DISABLE_DMABUF_RENDERER", "1");
    }
    // the default installation (★) is the current one at the start
    installs::startup();
    // leftover trash of an earlier backup swap, before any job can start
    std::thread::spawn(|| tidy(&current().0));
    // the .old of the launcher that just updated to this one
    std::thread::spawn(selfupdate::clean_up_old);
    tauri::Builder::default()
        // the Source card's build-folder picker
        .plugin(tauri_plugin_dialog::init())
        // the version in the title bar, so the user can tell which launcher is open
        .setup(|app| {
            use tauri::Manager;
            if let Some(w) = app.get_webview_window("main") {
                let _ = w.set_title(&window_title());
                fit_window(&w);
            }
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            get_state,
            set_lang,
            set_larp_dir,
            suggest_target,
            installs::list_installations,
            installs::installation_size,
            installs::rename_installation,
            installs::set_default_installation,
            installs::use_installation,
            installs::suggest_installation,
            installs::create_installation,
            installs::remove_installation,
            installs::open_installation_folder,
            get_source,
            set_source,
            list_releases,
            list_branches,
            parse_repo,
            open_branch_page,
            open_build_folder,
            start_install,
            start_build,
            cancel_job,
            restore_previous,
            discard_previous,
            open_install_folder,
            lmb_info,
            lmb_set_dir,
            start_lmb_install,
            lmb_set_source,
            start_lmb_build,
            #[cfg(target_os = "linux")]
            lmb_set_game_dir,
            #[cfg(target_os = "linux")]
            start_lmb_setup,
            lmb_open,
            lmb_backup,
            lmb_open_folder,
            lmb_load_settings,
            lmb_pages::lmb_load_controls,
            lmb_pages::lmb_save_controls,
            lmb_pages::lmb_mods,
            lmb_pages::lmb_mod_install,
            lmb_pages::lmb_mod_set,
            lmb_pages::lmb_mod_remove,
            lmb_pages::lmb_backups,
            lmb_pages::lmb_restore,
            lmb_pages::lmb_export,
            lmb_pages::lmb_import,
            lmb_pages::lmb_drive_upload,
            lmb_pages::lmb_drive_list,
            lmb_pages::lmb_drive_get,
            lmb_pages::lmb_drive_delete,
            share_pages::share_state,
            share_pages::share_set,
            share_pages::share_sync,
            share_pages::share_settings_offer,
            share_pages::share_settings_larp,
            lmb_save_settings,
            set_engine,
            open_prereq_link,
            install_prereq_with_winget,
            check_source_updates,
            list_mods,
            mod_releases,
            start_mod_install,
            start_mod_delete,
            get_load_order,
            move_load_order,
            get_vise_load_order,
            move_vise_load_order,
            open_mod_link,
            check_launcher_update,
            install_launcher_update,
            open_launcher_release,
            open_support_link,
            list_mods_extra,
            custom_mod_lookup,
            mod_catalog,
            open_catalog_link,
            start_custom_mod_install,
            start_custom_mod_delete,
            open_custom_mod_link,
            check_mod_updates,
            vise_release,
            start_vise_install,
            start_vise_delete,
            set_vise_enabled,
            set_vise_script_enabled,
            set_custom_plugin_enabled,
            open_vise_link,
            play,
            prepare_start,
            prepare_status,
            prepare_cancel,
            load_settings,
            save_settings,
            hardware_info,
            rebar_check,
            list_runtimes,
            start_runtime_install,
            start_runtime_delete,
            open_runtime_link,
            open_rebar_link,
            package_check,
            game_check,
            detect_game_dirs,
            set_game_dir,
            preview_recommendations,
            recommended_values,
            apply_recommendations,
            load_controls,
            save_controls,
            gamepads::list_gamepads,
            crash_report,
            open_chat,
            ai_help_prompt,
            debug_state,
            set_debug_mode,
            debug_report,
            debug_bundle,
            diag_default_path,
            diag_export,
            presentmon_state,
            screens,
            screen_set,
            presentmon_enable,
            presentmon_disable,
            issue_draft,
            open_issue,
            uninstall_inventory,
            uninstall_size,
            start_uninstall,
            open_saves_folder,
            backup_info,
            backup_export,
            backup_preview,
            backup_import,
            open_backup_folder,
            set_auto_backup,
            gdrive_info,
            gdrive_sign_in,
            gdrive_cancel_sign_in,
            gdrive_sign_out,
            gdrive_set_auto,
            gdrive_backup_now,
            gdrive_list,
            gdrive_download,
            gdrive_delete,
            gdrive_set_keep,
            cache_info,
            cache_sizes,
            cache_backup_start,
            cache_preview,
            cache_restore_start,
            cache_cancel,
            cache_copy_check,
            cache_drive_gate,
            gdrive_set_cache_limit,
            gdrive_cache_list,
            gdrive_cache_download,
            gdrive_cache_delete,
            logs::logs_list,
            logs::logs_read,
            logs::logs_mask,
            logs::logs_save,
            logs::logs_open_folder,
            logs::logs_follow,
            logs::logs_unfollow,
            logs::perf_analyze,
            pagefile::pagefile_check,
            pagefile::pagefile_apply,
            pagefile::pagefile_restart,
            aiagents::ai_agents_list,
            aiagents::ai_agents_set,
            aiagents::ai_perf_prompt,
            aiagents::ai_run,
            aifix::ai_instructions,
            aifix::ai_user_instructions_set,
            aifix::ai_parse_answer,
            aifix::adapted_reset,
            aiagents::ai_cancel,
            aiagents::ai_open_docs,
            quit_launcher
        ])
        .run(tauri::generate_context!())
        .unwrap_or_else(|e| panic!("{}: {e}", tr(&lang(), "err.app_start")));
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Saving settings before larp's first start (it creates settings.ini) is refused while larp
    /// runs, or when that cannot be checked, like every other write.
    /// The options.ini migration and the stock frame-rate copy wait until larp has run: a
    /// settings.ini the launcher made before the first start is not a reason to touch it.
    #[test]
    fn migration_waits_for_larp_to_have_run() {
        let d = tmp("migrate-wait");
        make_larp(&d);
        let title = d.join("data").join("7952987A");
        std::fs::create_dir_all(&title).unwrap();
        let ini = title.join("settings.ini");
        let own = "[picture]\nresolution = 1920x1080\n";
        std::fs::write(&ini, own).unwrap();
        let opts = d.join("options.ini");
        std::fs::write(&opts, "resolution = 5120x1440\r\nframe_rate = 40\r\n").unwrap();
        migrate_larp(&d);
        assert_eq!(std::fs::read_to_string(&ini).unwrap(), own, "the user's file is untouched");
        assert_eq!(std::fs::read_to_string(&opts).unwrap(), "resolution = 5120x1440\r\nframe_rate = 40\r\n");
        assert!(!d.join("launcher-options.ini").exists(), "no frame-rate marker either");
        // larp ran: the chosen resolution stays
        std::fs::write(title.join("crashes.log"), "x").unwrap();
        migrate_larp(&d);
        assert!(std::fs::read_to_string(&ini).unwrap().contains("resolution = 1920x1080"));
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn a_settings_save_is_refused_while_larp_runs() {
        let _one = lock(&SLOT_TESTS); // UPDATING must be free for the check to reach the running test
        let d = std::env::temp_dir().join(format!("larp-launcher-t13-running-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(d.join("bin")).unwrap();
        std::fs::write(d.join("bin").join("larp.exe"), b"").unwrap();
        let change = Change { store: stores::Store::Settings, section: "picture".into(), key: "reflex".into(), value: "on".into() };
        let e = save_settings_in("en", &d, &[change], true).unwrap_err();
        assert_eq!(e, tr("en", "err.running"));
        assert!(!stores::store_path(&d, stores::Store::Settings).exists());
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn window_title_names_the_version() {
        assert_eq!(window_title(), format!("larp Launcher {}", env!("CARGO_PKG_VERSION")));
        assert!(window_title().ends_with(env!("CARGO_PKG_VERSION")));
    }

    #[test]
    fn a_panicking_job_becomes_a_translated_error() {
        assert_eq!(run_caught("en", || Ok::<_, String>(7)), Ok(7));
        assert_eq!(run_caught::<()>("en", || Err("no".into())), Err("no".to_string()));
        let e = run_caught::<()>("de", || panic!("boom")).unwrap_err();
        assert_eq!(e, trf("de", "err.internal", &[("e", "boom")]));
        let n = 3;
        let e = run_caught::<()>("en", || panic!("index {n}")).unwrap_err();
        assert_eq!(e, "Internal error: index 3");
    }

    /// Tests that take or drop the job slot (`UPDATING`) run one at a time.
    static SLOT_TESTS: Mutex<()> = Mutex::new(());

    fn tmp(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("larp-launcher-main-{}-{}", name, std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    fn make_larp(d: &Path) {
        std::fs::create_dir_all(d.join("bin")).unwrap();
        std::fs::write(d.join("bin").join("larp.exe"), b"").unwrap();
    }

    #[test]
    fn set_larp_dir_takes_larp_missing_and_empty_folders_only() {
        let _one = lock(&SLOT_TESTS); // refused while a job slot is taken
        let root = tmp("setdir");
        let larp = root.join("Old");
        make_larp(&larp);
        let empty = root.join("Empty");
        std::fs::create_dir_all(&empty).unwrap();
        let ok = |p: &Path| checked_larp_dir("de", &format!(" \"{}\" ", p.display()));
        assert_eq!(ok(&larp), Ok(Some(larp.display().to_string())));
        assert_eq!(ok(&root.join("Larp")), Ok(Some(root.join("Larp").display().to_string())));
        assert_eq!(ok(&empty), Ok(Some(empty.display().to_string())));
        assert_eq!(checked_larp_dir("de", "  "), Ok(None), "empty: back to the default");
        assert!(!root.join("Larp").exists(), "nothing is created");
        // a folder with other files, the game folder, Program Files
        let docs = root.join("Documents");
        std::fs::create_dir_all(&docs).unwrap();
        std::fs::write(docs.join("a.txt"), b"").unwrap();
        let shown = |p: &Path| p.display().to_string();
        assert_eq!(ok(&docs), Err(trf("de", "err.target_not_empty", &[("p", &shown(&docs))])));
        let game = root.join("GTA");
        std::fs::create_dir_all(&game).unwrap();
        std::fs::write(game.join(launch::GAME_EXE), b"").unwrap();
        assert_eq!(ok(&game), Err(trf("de", "err.target_game", &[("p", &shown(&game))])));
        if let Some(pf) = std::env::var_os("ProgramFiles") {
            let p = PathBuf::from(pf).join("Larp-test-not-created");
            assert_eq!(ok(&p), Err(trf("de", "err.target_system", &[("p", &shown(&p))])));
        }
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn precheck_allows_a_fresh_target_for_release_installs_only() {
        let root = tmp("precheck");
        let fresh = root.join("Larp");
        // release install: a first install
        assert_eq!(job_precheck_dir("en", &fresh, true), Ok(true));
        // a build needs a larp folder
        let shown = fresh.display().to_string();
        assert_eq!(job_precheck_dir("en", &fresh, false), Err(trf("en", "err.not_larp_dir", &[("p", &shown)])));
        // a folder with other files is refused for both
        let docs = root.join("Docs");
        std::fs::create_dir_all(&docs).unwrap();
        std::fs::write(docs.join("a.txt"), b"").unwrap();
        assert!(job_precheck_dir("en", &docs, true).is_err());
        // a larp folder: a normal install or build
        let larp = root.join("Old");
        make_larp(&larp);
        assert_eq!(job_precheck_dir("en", &larp, true), Ok(false));
        assert_eq!(job_precheck_dir("en", &larp, false), Ok(false));
        // a damaged larp folder (larp.exe gone): a release install repairs it, a build cannot
        let damaged = root.join("Damaged");
        make_larp(&damaged);
        std::fs::create_dir_all(damaged.join("bin").join("dlss")).unwrap();
        std::fs::remove_file(damaged.join("bin").join("larp.exe")).unwrap();
        assert_eq!(job_precheck_dir("en", &damaged, true), Ok(false));
        let shown = damaged.display().to_string();
        assert_eq!(job_precheck_dir("en", &damaged, false), Err(trf("en", "err.not_larp_dir", &[("p", &shown)])));
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn a_build_asked_for_as_a_first_install_takes_a_fresh_target_only() {
        let root = tmp("build-precheck");
        let fresh = root.join("Larp");
        let shown = |p: &Path| p.display().to_string();
        // Branch chosen before the first install: the combined job
        assert_eq!(build_precheck_dir("en", &fresh, true), Ok(true));
        // a plain build on a missing folder is still refused
        assert_eq!(build_precheck_dir("en", &fresh, false), Err(trf("en", "err.not_larp_dir", &[("p", &shown(&fresh))])));
        assert!(!fresh.exists(), "the checks create nothing");
        // a larp folder: a plain build either way
        let larp = root.join("Old");
        make_larp(&larp);
        assert_eq!(build_precheck_dir("en", &larp, true), Ok(false));
        assert_eq!(build_precheck_dir("en", &larp, false), Ok(false));
        // a damaged larp folder is no first install: repaired by a release install first
        let damaged = root.join("Damaged");
        make_larp(&damaged);
        std::fs::create_dir_all(damaged.join("bin").join("previous")).unwrap();
        std::fs::remove_file(damaged.join("bin").join("larp.exe")).unwrap();
        for first in [true, false] {
            assert_eq!(build_precheck_dir("en", &damaged, first), Err(trf("en", "err.not_larp_dir", &[("p", &shown(&damaged))])));
        }
        // a folder with other files
        let docs = root.join("Docs");
        std::fs::create_dir_all(&docs).unwrap();
        std::fs::write(docs.join("a.txt"), b"").unwrap();
        assert!(build_precheck_dir("en", &docs, true).is_err());
        let _ = std::fs::remove_dir_all(&root);
    }

    /// git that answers `ls-remote` with `heads` (or fails with `fail`) and records every call.
    struct FakeRemote {
        heads: &'static str,
        fail: bool,
        calls: std::cell::RefCell<Vec<String>>,
    }

    impl Git for FakeRemote {
        fn run(&self, _dir: &Path, args: &[&str]) -> Result<String, String> {
            self.calls.borrow_mut().push(args.join(" "));
            if self.fail {
                Err("fatal: unable to access".into())
            } else {
                Ok(self.heads.to_string())
            }
        }
    }

    #[test]
    fn a_first_branch_install_checks_tools_and_branch_before_any_download() {
        let root = tmp("first-ready");
        let dir = root.join("Larp");
        let src = Source { mode: source::Mode::Branch, branch: "fix".into(), ..Source::default_for(hardware::Vendor::Nvidia) };
        let tip = format!("{}\trefs/heads/fix\n", "a".repeat(40));
        let heads: &'static str = Box::leak(tip.into_boxed_str());
        let git = |heads: &'static str, fail: bool| FakeRemote { heads, fail, calls: Default::default() };
        let downloads = std::cell::Cell::new(0);
        let base = || {
            downloads.set(downloads.get() + 1);
            Ok::<_, String>("v1.2.4")
        };
        // a missing tool: refused with the prerequisite's own text, before git and the download
        for (p, key) in [
            (build::Prereqs { git: false, ..build::Prereqs::all() }, "err.git_missing"),
            (build::Prereqs { cargo: false, ..build::Prereqs::all() }, "err.cargo_missing"),
            (build::Prereqs { msvc: false, ..build::Prereqs::all() }, "err.msvc_missing"),
        ] {
            let g = git(heads, false);
            assert_eq!(first_branch_ready("de", prereq_refusal("de", p), &g, &src, base), Err(tr("de", key).to_string()));
            assert!(g.calls.borrow().is_empty());
        }
        // the branch is gone, or the remote cannot be asked
        let g = git("", false);
        assert_eq!(first_branch_ready("en", None, &g, &src, base), Err(trf("en", "err.branch_missing", &[("branch", "fix")])));
        assert!(first_branch_ready("en", None, &git(heads, true), &src, base).is_err());
        assert_eq!(downloads.get(), 0, "nothing was downloaded");
        assert!(!dir.exists(), "no folder was created");
        // everything there: the base release is resolved (and then downloaded)
        let g = git(heads, false);
        assert_eq!(first_branch_ready("en", None, &g, &src, base), Ok("v1.2.4"));
        assert_eq!(downloads.get(), 1);
        assert!(g.calls.borrow()[0].starts_with("ls-remote --heads"), "{:?}", g.calls.borrow());
        let _ = std::fs::remove_dir_all(&root);
    }

    /// git for a test setup, with an identity.
    fn sh(dir: &Path, args: &[&str]) -> String {
        let mut all = vec![
            "-c",
            "user.name=test",
            "-c",
            "user.email=test@localhost",
            "-c",
            "commit.gpgsign=false",
            "-c",
            "init.defaultBranch=main",
            "-c",
            "core.autocrlf=false",
        ];
        all.extend_from_slice(args);
        SystemGit.run(dir, &all).unwrap_or_else(|e| panic!("git {args:?}: {e}"))
    }

    /// Everything a first install with Branch needs, on disk: a bare remote with `main`, a work
    /// tree cloned from it (the picked build folder), the base release's FULL zip and the
    /// source. Returns (root, larp folder, zip, source).
    fn first_branch_setup(name: &str) -> (PathBuf, PathBuf, PathBuf, Source) {
        build::hooks::LOCAL_REPOS.with(|c| c.set(true));
        let root = tmp(name);
        let remote = root.join("remote.git");
        let seed = root.join("seed");
        sh(&root, &["init", "-q", "--bare", &remote.to_string_lossy()]);
        sh(&root, &["init", "-q", &seed.to_string_lossy()]);
        std::fs::write(seed.join("Cargo.toml"), "[workspace]\n").unwrap();
        std::fs::write(seed.join(".gitignore"), "target/\n").unwrap();
        sh(&seed, &["add", "."]);
        sh(&seed, &["commit", "-qm", "the branch"]);
        sh(&seed, &["push", "-q", &remote.to_string_lossy(), "main"]);
        let work = root.join("work");
        sh(&root, &["clone", "-q", &remote.to_string_lossy(), &work.to_string_lossy()]);
        let zip = root.join("Larp-v1.2.4-full.zip");
        let mut w = zip::ZipWriter::new(std::fs::File::create(&zip).unwrap());
        let opt = zip::write::SimpleFileOptions::default();
        for (name, data) in [
            ("Larp/bin/larp.exe", "release exe"),
            ("Larp/bin/configure.cmd", "configure"),
            ("Larp/bin/D3D12/D3D12Core.dll", "dll"),
            ("Larp/bin/shader-replace/a.hlsl", "release a"),
            ("Larp/BUILD.txt", "LARP v1.2.4 (FULL - Windows NVIDIA (main))\r\n"),
            ("Larp/data/defaults.ini", "defaults"),
        ] {
            w.start_file(name, opt).unwrap();
            std::io::Write::write_all(&mut w, data.as_bytes()).unwrap();
        }
        w.finish().unwrap();
        let src = Source {
            repo: remote.to_string_lossy().into_owned(),
            mode: source::Mode::Branch,
            branch: "main".into(),
            build_dir: Some(work.to_string_lossy().into_owned()),
            ..Source::default_for(hardware::Vendor::Nvidia)
        };
        let dir = root.join("Larp");
        (root, dir, zip, src)
    }

    /// cargo's stand-in: the outputs a real build leaves in `<dir>\target`, or `fail`.
    fn fake_cargo(dir: &Path, fail: Option<&str>) -> Result<(), String> {
        if let Some(e) = fail {
            return Err(e.to_string());
        }
        let t = dir.join("target");
        std::fs::create_dir_all(t.join("release")).unwrap();
        std::fs::create_dir_all(t.join("shader-replace")).unwrap();
        std::fs::write(t.join("release").join("larp.exe"), "built exe").unwrap();
        std::fs::write(t.join("shader-replace").join("a.hlsl"), "built a").unwrap();
        Ok(())
    }

    /// `run_first_branch` with the real engines: `install::install_first` from the zip, the
    /// branch prepared with real git, `cargo` as given, copied by `build::copy_outputs`. Returns
    /// the result, the log lines and the mode the source was saved with (None: not saved).
    fn first_branch_job(
        dir: &Path,
        zip: &Path,
        src: &Source,
        cancel: &AtomicBool,
        cargo: &dyn Fn(&Path) -> Result<(), String>,
    ) -> (Result<JobOk, String>, Vec<String>, Option<source::Mode>) {
        let lines = std::cell::RefCell::new(Vec::<String>::new());
        let saved = std::cell::Cell::new(None);
        let line = |l: &str| lines.borrow_mut().push(l.to_string());
        let r = run_first_branch(
            "en",
            &FirstBranch { tag: "v1.2.4", branch: &src.branch, dir },
            &line,
            || {
                install::install_first("en", dir, zip, true, &mut || {}, &line)?;
                Ok(JobOk { msg: String::new(), warnings: Vec::new(), commit_warning: None })
            },
            || {
                let run = BuildRun { git: &SystemGit, cancel, on_line: &line, copying: &|| {}, cargo };
                run_build("en", dir, src, &run)
            },
            || {
                saved.set(Some(source::Mode::Branch));
                Ok(())
            },
        );
        (r, lines.into_inner(), saved.get())
    }

    #[test]
    fn a_first_install_with_branch_installs_the_release_and_builds_on_top() {
        let (root, dir, zip, src) = first_branch_setup("first-branch-ok");
        let cancel = AtomicBool::new(false);
        let (r, lines, saved) = first_branch_job(&dir, &zip, &src, &cancel, &|d| fake_cargo(d, None));
        let ok = r.unwrap();
        // the release's files, larp.exe and the shaders from the build
        let read = |rel: &str| std::fs::read_to_string(dir.join(rel)).unwrap();
        assert_eq!(read("bin/configure.cmd"), "configure");
        assert_eq!(read("bin/D3D12/D3D12Core.dll"), "dll");
        assert_eq!(read("data/defaults.ini"), "defaults");
        assert!(read("BUILD.txt").contains("v1.2.4"));
        assert_eq!(read("bin/larp.exe"), "built exe");
        assert_eq!(read("bin/shader-replace/a.hlsl"), "built a");
        let built = local_build_of(&dir).expect("BUILD-LOCAL.txt");
        assert_eq!(built.branch.as_deref(), Some("main"));
        assert!(paths::is_larp_dir(&dir));
        assert!(!install::new_dir_of(&dir).unwrap().exists(), "the folder beside it is gone");
        // saved as Branch, after the build
        assert_eq!(saved, Some(source::Mode::Branch));
        assert!(ok.msg.contains("v1.2.4") && ok.msg.contains(&built.short), "{}", ok.msg);
        // both phases in the log, in order
        let step1 = lines.iter().position(|l| *l == trf("en", "msg.first_branch_base", &[("tag", "v1.2.4")])).unwrap();
        let step2 = lines.iter().position(|l| *l == trf("en", "msg.first_branch_build", &[("branch", "main")])).unwrap();
        let extract = lines.iter().position(|l| l == tr("en", "msg.install_extract")).unwrap();
        let copy = lines.iter().position(|l| l == tr("en", "msg.build_copy")).unwrap();
        assert!(step1 < extract && extract < step2 && step2 < copy, "{lines:?}");
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn a_failed_or_cancelled_branch_build_keeps_the_release_install() {
        for cancelled in [false, true] {
            let (root, dir, zip, src) = first_branch_setup(if cancelled { "first-branch-cancel" } else { "first-branch-fail" });
            let cancel = AtomicBool::new(false);
            let cargo = |_: &Path| {
                if cancelled {
                    cancel.store(true, Ordering::SeqCst);
                    Err(build::cancelled_text("en"))
                } else {
                    Err(build::with_unchanged("en", &trf("en", "err.cargo_failed", &[("code", "101")])))
                }
            };
            let (r, _, saved) = first_branch_job(&dir, &zip, &src, &cancel, &cargo);
            let e = r.err().unwrap();
            if cancelled {
                assert_eq!(e, trf("en", "err.first_branch_cancelled", &[("tag", "v1.2.4")]));
            } else {
                // only the cause: the release is in the folder now, "nothing changed" would be wrong
                let cargo_e = trf("en", "err.cargo_failed", &[("code", "101")]);
                assert_eq!(e, trf("en", "err.first_branch_failed", &[("tag", "v1.2.4"), ("e", &cargo_e)]));
                assert!(!e.contains(tr("en", "err.larp_unchanged")), "{e}");
            }
            assert!(e.contains("v1.2.4"));
            // the release install stays, working, and the source is not saved as Branch
            assert!(paths::is_larp_dir(&dir));
            assert_eq!(std::fs::read_to_string(dir.join("bin/larp.exe")).unwrap(), "release exe");
            assert_eq!(std::fs::read_to_string(dir.join("bin/configure.cmd")).unwrap(), "configure");
            assert!(!dir.join("BUILD-LOCAL.txt").exists());
            assert!(!install::restore_pending(&dir));
            assert_eq!(saved, None);
            let _ = std::fs::remove_dir_all(&root);
        }
    }

    #[test]
    fn a_plain_build_says_the_folder_is_unchanged_and_a_first_install_does_not() {
        for lang in i18n::LANGS {
            let cargo = trf(lang, "err.cargo_failed", &[("code", "101")]);
            let plain = build::with_unchanged(lang, &cargo);
            // a plain build that stopped before its copy step: nothing changed, and it says so
            assert!(plain.starts_with(&cargo) && plain.ends_with(tr(lang, "err.larp_unchanged")), "{plain}");
            assert!(build::cancelled_text(lang).ends_with(tr(lang, "err.larp_unchanged")));
            // a first install: only the cause
            assert_eq!(build::without_unchanged(lang, &plain), cargo);
            let other = tr(lang, "err.running").to_string();
            assert_eq!(build::without_unchanged(lang, &other), other, "other causes stay as they are");
        }
    }

    #[test]
    fn a_branch_build_whose_restore_failed_reports_the_pending_restore() {
        let root = tmp("first-branch-pending");
        let dir = root.join("Larp");
        make_larp(&dir);
        let r = run_first_branch(
            "en",
            &FirstBranch { tag: "v1.2.4", branch: "main", dir: &dir },
            &|_| {},
            || Ok(JobOk { msg: String::new(), warnings: Vec::new(), commit_warning: None }),
            || {
                // the copy failed and so did its restore: bin\previous stays pending
                let prev = dir.join("bin").join("previous");
                std::fs::create_dir_all(&prev).unwrap();
                std::fs::write(prev.join("manifest.json"), r#"{"replaced":["bin/larp.exe"],"added":[],"build_files":[]}"#).unwrap();
                std::fs::write(prev.join("RESTORE-PENDING"), b"").unwrap();
                Err(tr("en", "err.restore_pending").to_string())
            },
            || Ok(()),
        );
        // unwrapped, so spawn_job shows the interrupted-install text for it
        assert!(install::restore_pending(&dir));
        assert_eq!(r.err(), Some(tr("en", "err.restore_pending").to_string()));
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn a_failed_base_install_stops_the_job_before_the_build() {
        let lines = std::cell::RefCell::new(Vec::<String>::new());
        let built = std::cell::Cell::new(false);
        let saved = std::cell::Cell::new(false);
        let r = run_first_branch(
            "de",
            &FirstBranch { tag: "v1.2.4", branch: "main", dir: Path::new("C:/not-there") },
            &|l| lines.borrow_mut().push(l.to_string()),
            || Err(tr("de", "err.download_cancelled").to_string()),
            || {
                built.set(true);
                Ok(JobOk { msg: String::new(), warnings: Vec::new(), commit_warning: None })
            },
            || {
                saved.set(true);
                Ok(())
            },
        );
        // the first install's own error, as Task 8 reports it
        assert_eq!(r.err(), Some(tr("de", "err.download_cancelled").to_string()));
        assert!(!built.get() && !saved.get());
        assert_eq!(lines.into_inner(), vec![trf("de", "msg.first_branch_base", &[("tag", "v1.2.4")])]);
    }

    #[test]
    fn the_window_fits_small_work_areas_and_keeps_its_size_on_large_ones() {
        assert_eq!(fitted_window_size((2560.0, 1400.0)), (1440.0, 900.0));
        assert_eq!(fitted_window_size((1536.0, 816.0)), (1440.0, 775.0));
        assert_eq!(fitted_window_size((1280.0, 680.0)), (1216.0, 646.0));
        assert_eq!(fitted_window_size((800.0, 560.0)), (900.0, 640.0));
    }

    #[test]
    fn a_damaged_larp_folder_is_reported_and_locked_for_its_repair() {
        let _one = lock(&SLOT_TESTS);
        let root = tmp("damaged");
        let st = paths::LauncherState::default();
        let dir = root.join("Larp");
        make_larp(&dir);
        std::fs::create_dir_all(dir.join("bin").join("previous")).unwrap();
        std::fs::remove_file(dir.join("bin").join("larp.exe")).unwrap();
        let s = state_of(&st, &dir, false);
        assert!(!s.installed && s.damaged && s.target_error.is_none());
        // the repair (or a restore of bin\previous) holds the folder's lock file
        let guard = take_slot("en", &dir).unwrap().unwrap();
        assert!(lock(&guard.folder_lock).is_some());
        // settings wait while a job runs
        assert_eq!(need_no_job("en"), Err(tr("en", "err.updating").to_string()));
        drop(guard);
        assert_eq!(need_no_job("en"), Ok(()));
        // a fresh folder is neither
        let s = state_of(&st, &root.join("New"), false);
        assert!(!s.installed && !s.damaged);
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn state_says_not_installed_for_a_fresh_folder() {
        let _one = lock(&SLOT_TESTS); // target_error is None while a job slot is taken
        let root = tmp("state");
        let st = paths::LauncherState { lang: Some("de".into()), ..Default::default() };
        let s = state_of(&st, &root.join("Larp"), false);
        assert!(!s.installed);
        assert_eq!(s.target_error, None);
        // the sidebar's version line is the window title
        assert_eq!(s.launcher, window_title());
        let docs = root.join("Docs");
        std::fs::create_dir_all(&docs).unwrap();
        std::fs::write(docs.join("a.txt"), b"").unwrap();
        let s = state_of(&st, &docs, false);
        assert!(!s.installed);
        assert_eq!(s.target_error, Some(trf("de", "err.target_not_empty", &[("p", &docs.display().to_string())])));
        make_larp(&root.join("Old"));
        let s = state_of(&st, &root.join("Old"), false);
        assert!(s.installed && s.target_error.is_none());
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn a_picked_folder_with_other_files_suggests_a_larp_subfolder_only_when_safe() {
        let root = tmp("suggest");
        let games = root.join("Games");
        std::fs::create_dir_all(&games).unwrap();
        std::fs::write(games.join("other.txt"), b"").unwrap();
        assert_eq!(suggested_target("en", &games), Some(games.join("Larp")));
        // an empty or missing folder, or a larp folder, is taken as it is: nothing to suggest
        assert_eq!(suggested_target("en", &root.join("Missing")), None);
        std::fs::create_dir_all(root.join("Empty")).unwrap();
        assert_eq!(suggested_target("en", &root.join("Empty")), None);
        make_larp(&root.join("Old"));
        assert_eq!(suggested_target("en", &root.join("Old")), None);
        // a damaged larp folder (larp.exe gone): never nested into
        let broken = root.join("Broken");
        std::fs::create_dir_all(broken.join("bin")).unwrap();
        std::fs::write(broken.join("options.ini"), b"").unwrap();
        assert_eq!(suggested_target("en", &broken), None);
        // its Larp subfolder is taken too: nothing
        std::fs::create_dir_all(games.join("Larp")).unwrap();
        std::fs::write(games.join("Larp").join("x.txt"), b"").unwrap();
        assert_eq!(suggested_target("en", &games), None);
        // the game folder
        let gta = root.join("GTA");
        std::fs::create_dir_all(&gta).unwrap();
        std::fs::write(gta.join(launch::GAME_EXE), b"").unwrap();
        assert_eq!(suggested_target("en", &gta), None);
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn the_larp_folder_cannot_change_while_a_job_runs() {
        let _one = lock(&SLOT_TESTS);
        let root = tmp("setdir-busy");
        let guard = take_slot("en", &root.join("Larp")).unwrap().expect("slot");
        assert_eq!(checked_larp_dir("en", &root.join("Other").display().to_string()), Err(tr("en", "err.updating").to_string()));
        drop(guard);
        assert!(checked_larp_dir("en", &root.join("Other").display().to_string()).is_ok());
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn a_killed_first_install_is_cleared_at_the_next_start_but_never_during_a_job() {
        let _one = lock(&SLOT_TESTS);
        let root = tmp("tidy-new");
        let dir = root.join("Larp");
        let leftover = install::new_dir_of(&dir).unwrap();
        let make = || {
            std::fs::create_dir_all(leftover.join("Larp").join("bin")).unwrap();
            std::fs::write(leftover.join(install::NEW_MARKER), b"").unwrap();
            std::fs::write(leftover.join("Larp").join("bin").join("larp.exe"), b"").unwrap();
        };
        make();
        // a job runs in this window: kept
        let guard = take_slot("en", &dir).unwrap().unwrap();
        assert!(!tidy_new("en", &dir) && leftover.exists());
        drop(guard);
        // another window's first install holds the lock of the folder it fills: kept
        std::fs::create_dir_all(&dir).unwrap();
        let other = joblock::acquire(&dir).unwrap();
        assert!(!tidy_new("en", &dir) && leftover.exists());
        drop(other);
        // nothing runs: removed, the (empty) target is left as it is
        assert!(tidy_new("en", &dir));
        assert!(!leftover.exists() && dir.is_dir());
        assert!(!UPDATING.load(Ordering::SeqCst));
        // the target missing: removed too, nothing created
        std::fs::remove_dir(&dir).unwrap();
        make();
        assert!(tidy_new("en", &dir));
        assert!(!leftover.exists() && !dir.exists());
        // without the marker it is not ours
        std::fs::create_dir_all(&leftover).unwrap();
        std::fs::write(leftover.join("keep.txt"), b"k").unwrap();
        assert!(!tidy_new("en", &dir) && leftover.join("keep.txt").is_file());
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn a_recorded_tag_without_larp_is_not_installed() {
        let root = tmp("tag");
        let src = Source { release_tag: Some("v1.2.3".into()), ..Source::default_for(hardware::Vendor::Nvidia) };
        assert_eq!(installed_release(&root.join("moved-away"), &src), None);
        make_larp(&root.join("Old"));
        assert_eq!(installed_release(&root.join("Old"), &src).as_deref(), Some("v1.2.3"));
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn the_other_engines_settings_are_refused() {
        let root = tmp("engine");
        let (larp, two) = (root.join("Larp"), root.join("lmb"));
        let mut st = paths::LauncherState { lmb_dir: Some(two.display().to_string()), ..Default::default() };
        // nothing chosen, nothing installed: larp
        assert_eq!(selected_engine(&st, &larp), LARP);
        std::fs::create_dir_all(&two).unwrap();
        std::fs::write(two.join("release-manifest.json"), r#"{"package_format":"moonshot-v1","version":"0.9.1"}"#).unwrap();
        std::fs::write(two.join(lmb::EXE), "").unwrap();
        assert_eq!(selected_engine(&st, &larp), LMB, "the only one installed");
        make_larp(&larp);
        assert_eq!(selected_engine(&st, &larp), LARP);

        for (chosen, other) in [(LARP, LMB), (LMB, LARP)] {
            st.engine = Some(chosen.into());
            assert_eq!(engine_or_err(&st, &larp, chosen), Ok(()));
            assert!(engine_or_err(&st, &larp, other).is_err());
        }
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn the_lmb_folder_keeps_apart_from_larp() {
        let root = tmp("lmbdir");
        let mut st = paths::LauncherState { larp_dir: Some(root.join("Larp").display().to_string()), ..Default::default() };
        installs::add(&mut st, "en", "Two", &root.join("Two"), None, "").unwrap();
        let check = |p: &str| checked_lmb_dir("en", &st, p);
        let new = root.join("lmb").display().to_string();
        assert_eq!(check(&format!(" \"{new}\" ")), Ok(Some(new)));
        assert_eq!(check("  "), Ok(None), "back to the suggested folder");
        for taken in ["Larp", "Two", "Two/data"] {
            assert!(check(&root.join(taken).display().to_string()).is_err(), "{taken}");
        }
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn prepare_fresh_creates_locks_and_cleans_up() {
        let _one = lock(&SLOT_TESTS);
        let root = tmp("prepare");
        let dir = root.join("Larp");
        // a folder it created goes again when the job leaves it empty (failed or cancelled)
        let guard = take_slot("en", &dir).unwrap().expect("slot");
        let guard = prepare_fresh("en", &dir, guard).unwrap();
        assert!(dir.is_dir() && dir.join(joblock::LOCK_FILE).exists());
        assert!(lock(&guard.folder_lock).is_some());
        drop(guard);
        assert!(!dir.exists());
        assert!(!UPDATING.load(Ordering::SeqCst));
        // after a successful install the folder stays
        let guard = prepare_fresh("en", &dir, take_slot("en", &dir).unwrap().unwrap()).unwrap();
        make_larp(&dir);
        drop(guard);
        assert!(paths::is_larp_dir(&dir) && !dir.join(joblock::LOCK_FILE).exists());
        // an empty folder that was there stays, empty
        let empty = root.join("Empty");
        std::fs::create_dir_all(&empty).unwrap();
        drop(prepare_fresh("en", &empty, take_slot("en", &empty).unwrap().unwrap()).unwrap());
        assert!(empty.is_dir());
        assert_eq!(std::fs::read_dir(&empty).unwrap().count(), 0);
        // filled meanwhile (between the check and the lock): refused, nothing removed
        let filled = root.join("Filled");
        std::fs::create_dir_all(&filled).unwrap();
        std::fs::write(filled.join("a.txt"), b"keep").unwrap();
        let e = prepare_fresh("en", &filled, take_slot("en", &filled).unwrap().unwrap()).err();
        assert_eq!(e, Some(trf("en", "err.target_not_empty", &[("p", &filled.display().to_string())])));
        assert!(filled.join("a.txt").is_file());
        assert!(!UPDATING.load(Ordering::SeqCst));
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn a_second_launcher_window_is_refused_by_the_folder_lock() {
        let _one = lock(&SLOT_TESTS);
        let d = std::env::temp_dir().join(format!("larp-launcher-slot-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(d.join("bin")).unwrap();
        std::fs::write(d.join("bin").join("larp.exe"), b"").unwrap();
        // another window holds the folder (the same lock file, opened without sharing)
        let other = joblock::acquire(&d).unwrap();
        assert_eq!(take_slot("de", &d).err(), Some(tr("de", "err.other_launcher").to_string()));
        assert!(!UPDATING.load(Ordering::SeqCst), "a refused slot is not left taken");
        // the other window's job blocks this window's tidy too, and hides its working state
        std::fs::create_dir_all(d.join(install::STAGING)).unwrap();
        tidy(&d);
        assert!(d.join(install::STAGING).is_dir(), "tidy never clears another job's staging");
        drop(other);
        // free again: one slot per process
        let slot = take_slot("en", &d).unwrap().expect("taken");
        assert!(take_slot("en", &d).unwrap().is_none());
        assert!(joblock::held_elsewhere(&d), "held while the slot is");
        drop(slot);
        assert!(!UPDATING.load(Ordering::SeqCst));
        assert!(!d.join(joblock::LOCK_FILE).exists());
        let _ = std::fs::remove_dir_all(&d);
    }
}
