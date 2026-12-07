#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod controls;
mod crash;
mod hardware;
mod i18n;
mod ini;
mod launch;
mod options;
mod paths;
mod procs;
mod recommend;
mod settings;
mod stores;

use serde::Serialize;
use i18n::{tr, trf};
use settings::{AllSettings, Change};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Mutex, OnceLock};
use tauri::{AppHandle, Emitter};

/// True while update-from-git.ps1 runs.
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

#[tauri::command]
async fn check_updates() -> Result<Vec<String>, String> {
    blocking(|| {
        let (dir, lang) = current();
        let script = dir.join("bin").join("update-from-git.ps1");
        let src = std::fs::read_to_string(script)
            .ok()
            .and_then(|t| paths::build_src(&t))
            .ok_or_else(|| tr(&lang, "err.no_build_dir").to_string())?;
        procs::check_updates(&lang, &src)
    })
    .await?
}

#[derive(Clone, Serialize)]
struct UpdateDone {
    ok: bool,
    msg: String,
}

/// Clears `UPDATING` when dropped, also on an early return or a panic.
struct UpdatingGuard;

impl Drop for UpdatingGuard {
    fn drop(&mut self) {
        UPDATING.store(false, Ordering::SeqCst);
    }
}

/// Starts update-from-git.ps1. Ok(false), a stable marker the UI checks, means an update
/// already runs and nothing was started.
#[tauri::command]
async fn start_update(app: AppHandle) -> Result<bool, String> {
    if UPDATING.swap(true, Ordering::SeqCst) {
        return Ok(false);
    }
    let guard = UpdatingGuard;
    let (dir, lang) = blocking(current).await?;
    if blocking(procs::larp_running).await? {
        return Err(tr(&lang, "err.running").into());
    }
    tauri::async_runtime::spawn_blocking(move || {
        let lines = app.clone();
        let result = procs::run_update(&lang, &dir, move |line| {
            let _ = lines.emit("update-line", line);
        });
        drop(guard);
        let done = match result {
            Ok(()) => UpdateDone { ok: true, msg: tr(&lang, "msg.update_done").into() },
            Err(msg) => UpdateDone { ok: false, msg },
        };
        let _ = app.emit("update-done", done);
    });
    Ok(true)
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

/// Writes the recommendations the user confirmed; never while larp runs (strict check).
#[tauri::command]
async fn apply_recommendations(recs: Vec<recommend::Rec>) -> Result<(), String> {
    blocking(move || {
        let (dir, lang) = current();
        if procs::larp_running_strict() {
            return Err(tr(&lang, "err.running").into());
        }
        recommend::apply(&lang, &dir, &recs)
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

/// The other actions of `action`'s layer that `key` is bound to now (for the capture's
/// conflict warning).
#[tauri::command]
async fn control_conflicts(action: String, key: String) -> Result<Vec<&'static str>, String> {
    blocking(move || {
        let (dir, lang) = current();
        let (view, _) = controls::load_file(&lang, &dir)?;
        Ok(controls::conflicts(&view, &action, &key))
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
    tauri::Builder::default()
        .invoke_handler(tauri::generate_handler![
            get_state,
            set_lang,
            set_larp_dir,
            check_updates,
            start_update,
            play,
            load_settings,
            save_settings,
            hardware_info,
            package_check,
            game_check,
            preview_recommendations,
            apply_recommendations,
            load_controls,
            control_conflicts,
            save_controls,
            crash_report,
            open_chat
        ])
        .run(tauri::generate_context!())
        .expect(tr(&lang(), "err.app_start"));
}
