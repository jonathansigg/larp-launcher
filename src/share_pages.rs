//! The commands for what larp and larp-more-better share: the saves (`share`) and the settings
//! (`share_settings`). The saves are the one place where a click with one engine selected changes
//! the other one's files; the settings are only read from the engine that is not selected.

use super::*;
use share::{Dirs, Side};

/// `share.json` beside `launcher.json`.
fn state_file(lang: &str) -> Result<PathBuf, String> {
    let cache = paths::cache_dir().ok_or_else(|| tr(lang, "err.state_path").to_string())?;
    Ok(cache.with_file_name("share.json"))
}

/// Both folders, if both engines are installed.
fn both(st: &paths::LauncherState) -> Option<Dirs> {
    let dirs = Dirs { larp: larp_dir(st), lmb: lmb_dir_of(st) };
    (paths::is_larp_dir(&dirs.larp) && lmb::installed_version(&dirs.lmb).is_some()).then_some(dirs)
}

#[derive(Serialize)]
pub(crate) struct ShareState {
    /// Both engines are installed.
    available: bool,
    enabled: bool,
    at: Option<u64>,
}

#[tauri::command]
pub(crate) async fn share_state() -> Result<ShareState, String> {
    blocking(|| {
        let st = paths::load_state();
        let state = share::load(&state_file(st.lang())?);
        Ok(ShareState { available: both(&st).is_some(), enabled: state.enabled, at: state.at })
    })
    .await?
}

/// Switches the sync before every start on or off; nothing is copied by that.
#[tauri::command]
pub(crate) async fn share_set(on: bool) -> Result<(), String> {
    blocking(move || {
        let _state = lock(&STATE_LOCK);
        let lang = lang();
        need_no_job(&lang)?;
        let file = state_file(&lang)?;
        let mut state = share::load(&file);
        state.enabled = on;
        share::store(&lang, &file, &state)
    })
    .await?
}

/// `share::Outcome`, or why there was none.
#[derive(Serialize)]
pub(crate) struct ShareAnswer {
    /// Besides `share::Outcome`'s: "off" (nothing to do before a start) and "failed" (nothing was
    /// changed; the game can still be started without).
    status: &'static str,
    error: Option<String>,
    outcome: Option<share::Outcome>,
}

/// Brings the saves of both engines to the same state: on a click, or before the `start` of the
/// selected one if that is switched on. Err also when a start would be wrong: something runs, or
/// a copy that broke off could not be undone.
#[tauri::command]
pub(crate) async fn share_sync(start: bool, choice: Option<share::Choice>) -> Result<ShareAnswer, String> {
    blocking(move || {
        let answer = |status, error, outcome| Ok(ShareAnswer { status, error, outcome });
        let st = paths::load_state();
        let lang = st.lang().to_string();
        let Some(dirs) = both(&st) else {
            return if start { answer("off", None, None) } else { Err(tr(&lang, "err.share_missing").to_string()) };
        };
        let file = state_file(&lang)?;
        let on = !start || share::load(&file).enabled;
        if !on && !share::interrupted(&dirs) {
            return answer("off", None, None);
        }
        if procs::larp_running_strict() {
            return Err(procs::running_text(&lang).to_string());
        }
        // against jobs and starts in this window, other windows, and larp-more-better's own launcher
        let _slot = take_slot(&lang, &dirs.larp)?.ok_or_else(|| tr(&lang, "err.updating").to_string())?;
        let _other = folder_lock(&lang, &dirs.lmb)?;
        let _theirs = lmb::lock(&lang, &dirs.lmb, &[lmb::START_LOCK, lmb::SETUP_LOCK])?;
        lmb::check_idle(&lang, &dirs.lmb)?;
        if procs::larp_running_strict() {
            return Err(procs::running_text(&lang).to_string());
        }
        let now = launch::unix_now();
        share::recover_all(&lang, &dirs, now)?;
        if !on {
            return answer("off", None, None);
        }
        let engine = if selected_engine(&st, &dirs.larp) == LMB { Side::Lmb } else { Side::Larp };
        match share::sync(&lang, &dirs, &file, choice.as_ref(), start.then_some(engine), now) {
            Ok(o) => answer(o.status, None, Some(o)),
            Err(e) if start && !share::interrupted(&dirs) => answer("failed", Some(e), None),
            Err(e) => Err(e),
        }
    })
    .await?
}

/// Both installed folders and which engine is selected.
fn sides() -> Result<(Dirs, String, bool), String> {
    let st = paths::load_state();
    let lang = st.lang().to_string();
    let dirs = both(&st).ok_or_else(|| tr(&lang, "err.share_missing").to_string())?;
    let lmb = selected_engine(&st, &dirs.larp) == LMB;
    Ok((dirs, lang, lmb))
}

fn lmb_options(lang: &str, dir: &Path) -> Result<Vec<lmb_settings::OptionInfo>, String> {
    let loaded = lmb_settings::load(lang, dir);
    loaded.error.map_or(Ok(loaded.options), Err)
}

/// What the selected engine would get: the other one's settings, or, for larp-more-better, the
/// `recommended` ones. Only reads.
#[tauri::command]
pub(crate) async fn share_settings_offer(recommended: bool) -> Result<share_settings::Offer, String> {
    blocking(move || {
        if recommended {
            need_engine(LMB)?;
            let (dir, lang) = lmb_installed()?;
            return Ok(share_settings::recommended_rows(&hardware_cached().hw, &lmb_options(&lang, &dir)?));
        }
        let (dirs, lang, lmb) = sides()?;
        let (all, options) = (settings::load_all(&lang, &dirs.larp)?, lmb_options(&lang, &dirs.lmb)?);
        Ok(if lmb { share_settings::larp_to_lmb(&all, &options) } else { share_settings::lmb_to_larp(&options, &all) })
    })
    .await?
}

/// Writes the rows the user kept into larp's settings; returns the backup of them. For
/// larp-more-better that is `lmb_save_settings`, which copies its file first too.
#[tauri::command]
pub(crate) async fn share_settings_larp(changes: Vec<settings::Change>) -> Result<Option<String>, String> {
    blocking(move || {
        need_engine(LARP)?;
        let (dir, lang) = current();
        need_larp(&lang, &dir)?;
        if procs::larp_running_strict() {
            return Err(procs::running_text(&lang).to_string());
        }
        let _slot = take_slot(&lang, &dir)?.ok_or_else(|| tr(&lang, "err.updating").to_string())?;
        share_settings::save_larp(&lang, &dir, &changes).map(|p| p.map(|p| p.display().to_string()))
    })
    .await?
}
