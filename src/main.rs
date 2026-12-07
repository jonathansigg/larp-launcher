#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod ini;
mod options;
mod paths;
mod procs;
mod settings;

use serde::Serialize;
use settings::{AllSettings, Change, RUNNING_MSG};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use tauri::{AppHandle, Emitter};

/// True while update-from-git.ps1 runs.
static UPDATING: AtomicBool = AtomicBool::new(false);

const UPDATING_MSG: &str = "Update läuft – bitte warten";

fn larp_dir(state: &paths::LauncherState) -> PathBuf {
    state
        .larp_dir
        .as_deref()
        .map(PathBuf::from)
        .unwrap_or_else(paths::default_larp_dir)
}

fn current_dir() -> PathBuf {
    larp_dir(&paths::load_state())
}

/// Runs blocking work off the async runtime.
async fn blocking<T: Send + 'static>(f: impl FnOnce() -> T + Send + 'static) -> Result<T, String> {
    tauri::async_runtime::spawn_blocking(f)
        .await
        .map_err(|e| format!("Interner Fehler: {e}"))
}

#[derive(Serialize)]
struct StateInfo {
    larp_dir: String,
    series: String,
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
            series: st.series,
            running: procs::larp_running(),
            updating: UPDATING.load(Ordering::SeqCst),
        }
    })
    .await
}

fn store_series(series: &str) -> Result<(), String> {
    if series != "x" && series != "s" {
        return Err(format!("Unbekannte Konsole: {series}"));
    }
    let mut st = paths::load_state();
    st.series = series.to_string();
    paths::save_state(&st).map_err(|e| format!("Auswahl konnte nicht gespeichert werden: {e}"))
}

#[tauri::command]
fn set_series(s: String) -> Result<(), String> {
    store_series(&s)
}

/// Stores the larp folder; an empty path goes back to the default folder.
#[tauri::command]
fn set_larp_dir(p: String) -> Result<(), String> {
    let p = p.trim().trim_matches('"').trim();
    let mut st = paths::load_state();
    if p.is_empty() {
        st.larp_dir = None;
    } else {
        let dir = PathBuf::from(p);
        if !dir.is_dir() {
            return Err(format!("Ordner nicht gefunden: {p}"));
        }
        if !dir.join("bin").join("launch.ps1").is_file() {
            return Err(format!("Kein larp-Ordner (bin\\launch.ps1 fehlt): {p}"));
        }
        st.larp_dir = Some(p.to_string());
    }
    paths::save_state(&st).map_err(|e| format!("Ordner konnte nicht gespeichert werden: {e}"))
}

#[tauri::command]
async fn check_updates() -> Result<Vec<String>, String> {
    blocking(|| {
        let script = current_dir().join("bin").join("update-from-git.ps1");
        let src = std::fs::read_to_string(script)
            .ok()
            .and_then(|t| paths::build_src(&t))
            .ok_or_else(|| "Kein Build-Ordner gefunden".to_string())?;
        procs::check_updates(&src)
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

#[tauri::command]
async fn start_update(app: AppHandle) -> Result<(), String> {
    if UPDATING.swap(true, Ordering::SeqCst) {
        return Err(UPDATING_MSG.into());
    }
    let guard = UpdatingGuard;
    if blocking(procs::larp_running).await? {
        return Err(RUNNING_MSG.into());
    }
    let dir = current_dir();
    tauri::async_runtime::spawn_blocking(move || {
        let lines = app.clone();
        let result = procs::run_update(&dir, move |line| {
            let _ = lines.emit("update-line", line);
        });
        drop(guard);
        let done = match result {
            Ok(()) => UpdateDone { ok: true, msg: "Fertig – larp ist aktuell".into() },
            Err(msg) => UpdateDone { ok: false, msg },
        };
        let _ = app.emit("update-done", done);
    });
    Ok(())
}

/// Stores the series choice, then starts the game. A non-zero exit of launch.ps1 (a failed
/// start or the game's own exit code) is reported later as a `play-failed` event.
#[tauri::command]
async fn play(app: AppHandle, series: String) -> Result<(), String> {
    blocking(move || {
        store_series(&series)?;
        if UPDATING.load(Ordering::SeqCst) {
            return Err(UPDATING_MSG.into());
        }
        if procs::larp_running() {
            return Err(RUNNING_MSG.into());
        }
        procs::launch(&current_dir(), series == "s", move |msg| {
            let _ = app.emit("play-failed", msg);
        })
            .map_err(|e| format!("Spiel konnte nicht gestartet werden: {e}"))
    })
    .await?
}

#[tauri::command]
async fn load_settings() -> Result<AllSettings, String> {
    blocking(|| settings::load(&current_dir())).await?
}

#[tauri::command]
async fn save_settings(options_changes: Vec<Change>, game_changes: Vec<Change>) -> Result<(), String> {
    blocking(move || {
        if procs::larp_running() {
            return Err(RUNNING_MSG.into());
        }
        settings::save(&current_dir(), &options_changes, &game_changes)
    })
    .await?
}

fn main() {
    tauri::Builder::default()
        .invoke_handler(tauri::generate_handler![
            get_state,
            set_series,
            set_larp_dir,
            check_updates,
            start_update,
            play,
            load_settings,
            save_settings
        ])
        .run(tauri::generate_context!())
        .expect("larp Launcher konnte nicht gestartet werden");
}
