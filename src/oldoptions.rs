//! The one-time move of a v1 options.ini into the files that hold its options now (`stores`).

use crate::firststart::is_minimal;
use crate::gamekeys::{apply_sizes, installed_sizes, validate_game_value};
use crate::i18n;
use crate::ini;
use crate::options;
use crate::stores::{file_err, plain_value, read_or_empty, store_path, validate_start, Store, FRAME_RATE_MARKER};
use std::path::{Path, PathBuf};

const OPTIONS_FILE: &str = "options.ini";

const OPTIONS_BACKUP: &str = "options.ini.bak";

/// The settings.ini section of resolution, hud_placement and frame_rate.
const PICTURE: &str = "picture";

/// The v1 options.ini keys the stock launch.ps1 does not know, and where each goes. The stock
/// keys (frame_rate, stream_budget) stay in options.ini.
const MOVES: &[(&str, Store)] = &[
    ("resolution", Store::Settings),
    ("hud_placement", Store::Settings),
    ("display_mode", Store::Menu),
    ("hdr", Store::Launcher),
    ("hdr_max_nits", Store::Launcher),
    ("hdr_paper_white", Store::Launcher),
    ("pipeline_wait", Store::Launcher),
];

/// A (section, key, value) the options.ini migration adds to a store.
type Entry = (String, String, String);

/// Moves the options of a v1 options.ini into the stores they now live in, so that the stock
/// launch.ps1 can read options.ini again and F10 and the launcher share the values. Returns
/// the keys taken out of options.ini (in file order), or None when there was nothing to move.
///
/// - A run happens while options.ini holds a key of `MOVES`. Its value (lower-cased, as
///   launch.ps1 reads it) goes to its store when the v1 rules accept it; `default` for a
///   Settings or Menu key means "what the game or F10 holds", so nothing is written for it.
///   Launcher keys are written as they are. An invalid value is dropped (the backup keeps it).
/// - settings.ini is never created here (the launcher may make one before larp's first start, `firststart`;
///   `main::migrate` then waits for `larp_has_run`): while it is missing,
///   resolution and hud_placement stay in options.ini, pending, and move on a later run.
/// - The stock keys stay in options.ini and are copied once, as launch.ps1 made them win:
///   frame_rate to settings.ini `[picture]` in the run that moves the Settings keys (or the
///   first run, when settings.ini exists then), stream_budget (unless `default`) to
///   menu_style.ini in the first run.
/// - The first run backs options.ini up to options.ini.bak (an existing backup is kept).
///   options.ini loses the moved keys' lines with their comments; everything else stays.
/// - Order: every store, then the backup, then options.ini. A failed store write leaves
///   neither a backup nor a changed options.ini, so the next run is a first run again and
///   redoes all of it (store writes of values already there change nothing). A second run
///   after success finds nothing to move: None.
///
/// Messages are in English (`i18n::FALLBACK`); the caller logs them.
pub fn migrate_options(install: &Path) -> Result<Option<Vec<String>>, String> {
    let lang = i18n::FALLBACK;
    let opt_path = install.join(OPTIONS_FILE);
    let text = read_or_empty(&opt_path).map_err(|e| file_err(lang, "err.read_file", OPTIONS_FILE, e))?;
    let parsed = ini::parse(&text);
    // the output sizes the installed larp takes: no other one is moved, whatever a file lists
    let sizes = installed_sizes(install);
    let value_of = |key: &str| {
        parsed
            .iter()
            .rev()
            .find(|s| s.section.is_empty() && s.key.eq_ignore_ascii_case(key))
            .map(|s| s.value.trim().to_lowercase())
            .filter(|v| options::validate_option(lang, key, v).is_ok())
            .filter(|v| !key.eq_ignore_ascii_case("resolution") || sizes.contains(v))
    };

    let settings_path = store_path(install, Store::Settings);
    let game_available = settings_path.is_file();
    let mut moving: Vec<(&'static str, Store)> = Vec::new();
    for s in parsed.iter().filter(|s| s.section.is_empty()) {
        if let Some(&(key, store)) = MOVES.iter().find(|(k, _)| k.eq_ignore_ascii_case(&s.key)) {
            let pending = store == Store::Settings && !game_available;
            if !pending && !moving.iter().any(|(k, _)| *k == key) {
                moving.push((key, store));
            }
        }
    }
    if moving.is_empty() {
        return Ok(None);
    }

    let backup = install.join(OPTIONS_BACKUP);
    let first = !backup.exists();
    // per store: (section, key, value) to add
    let mut to: Vec<(Store, Vec<Entry>)> = vec![(Store::Settings, Vec::new()), (Store::Menu, Vec::new()), (Store::Launcher, Vec::new())];
    let mut add = |store: Store, key: &str, value: String| {
        let section = if store == Store::Settings { PICTURE } else { "" };
        if let Some((_, list)) = to.iter_mut().find(|(s, _)| *s == store) {
            list.push((section.to_string(), key.to_string(), value));
        }
    };
    for &(key, store) in &moving {
        match value_of(key) {
            Some(v) if store == Store::Launcher || v != "default" => add(store, key, v),
            _ => {}
        }
    }
    let settings_moving = moving.iter().any(|(_, s)| *s == Store::Settings);
    if game_available && (settings_moving || first) {
        if let Some(v) = value_of("frame_rate") {
            add(Store::Settings, "frame_rate", v);
        }
    }
    if first {
        if let Some(v) = value_of("stream_budget").filter(|v| v != "default") {
            add(Store::Menu, "stream_budget", v);
        }
    }

    // the new texts first, written only once all are known
    let mut writes: Vec<(PathBuf, &'static str, String)> = Vec::new();
    for (store, list) in &to {
        if list.is_empty() {
            continue;
        }
        let path = store_path(install, *store);
        let old = read_or_empty(&path).map_err(|e| file_err(lang, "err.read_file", store.file_name(), e))?;
        let list: Vec<_> = if *store == Store::Settings {
            // a key settings.ini lists values for takes only those, and a value the user chose
            // there (anything but `default`) is never replaced, except the stock frame_rate
            let mut current = ini::parse(&old);
            apply_sizes(&mut current, &sizes);
            // the launcher's own file holds only the user's choices: the stock frame_rate wins
            // in larp's own file only
            let larps_own = !is_minimal(&old);
            list.iter()
                .filter(|(sec, key, v)| {
                    current.iter().rev().find(|s| &s.section == sec && &s.key == key).is_none_or(|s| {
                        // the stock frame_rate wins as launch.ps1 made it (once, `first`)
                        ((larps_own && key == "frame_rate") || s.value.trim().eq_ignore_ascii_case("default"))
                            && validate_game_value(lang, s, v).is_ok()
                    })
                })
                .cloned()
                .collect()
        } else {
            // larp's own range can be narrower than v1's (stream_budget)
            list.iter().filter(|(_, key, v)| validate_start(lang, key, v).is_ok()).cloned().collect()
        };
        let new = ini::set_values(&old, &list);
        if new != old {
            writes.push((path, store.file_name(), new));
        }
    }
    let keys: Vec<&str> = moving.iter().map(|(k, _)| *k).collect();
    let reduced = ini::remove_keys(&text, "", &keys);

    for (path, file, text) in writes {
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir).map_err(|e| file_err(lang, "err.write_file", file, e))?;
        }
        crate::durable::write_atomic(&path, text.as_bytes()).map_err(|e| file_err(lang, "err.write_file", file, e))?;
    }
    // the backup only once every store is written: until then the next run is a first run
    // again and redoes the first run's copies
    if first {
        std::fs::copy(&opt_path, &backup).map_err(|e| file_err(lang, "err.write_file", OPTIONS_BACKUP, e))?;
    }
    if reduced != text {
        crate::durable::write_atomic(&opt_path, reduced.as_bytes()).map_err(|e| file_err(lang, "err.write_file", OPTIONS_FILE, e))?;
    }
    Ok(Some(keys.into_iter().map(String::from).collect()))
}

/// The stock launch.ps1 forced `LARP_FRAME_RATE` from options.ini (60 when absent); the launcher
/// does not set it, so `settings.ini` `[picture]` `frame_rate` decides. Once settings.ini exists
/// and its frame_rate is `default` or missing, options.ini's frame_rate (60 when it has none or
/// an invalid one) is copied there, so a stock user keeps the cap. A missing options.ini copies
/// nothing: larp's own default stays.
///
/// "Once": launcher-options.ini gets `frame_rate_copied = true` whenever settings.ini existed at
/// the check (whether a value was copied or the user's own was kept), so a later `default`
/// chosen in F10 or the launcher is never overwritten. Without settings.ini nothing is written
/// and no marker set; the check repeats until it exists.
///
/// The caller skips this while larp runs (strict check). Returns true when a value was copied.
/// Messages are in English (`i18n::FALLBACK`); the caller logs them.
pub fn copy_stock_frame_rate(install: &Path) -> Result<bool, String> {
    let lang = i18n::FALLBACK;
    let settings_path = store_path(install, Store::Settings);
    if !settings_path.is_file() {
        return Ok(false);
    }
    let launcher_path = store_path(install, Store::Launcher);
    let launcher_old = read_or_empty(&launcher_path).map_err(|e| file_err(lang, "err.read_file", Store::Launcher.file_name(), e))?;
    if plain_value(&ini::parse(&launcher_old), FRAME_RATE_MARKER).is_some() {
        return Ok(false);
    }
    let settings_old = read_or_empty(&settings_path).map_err(|e| file_err(lang, "err.read_file", Store::Settings.file_name(), e))?;
    let current = ini::parse(&settings_old).into_iter().rev().find(|s| s.section == PICTURE && s.key == "frame_rate");
    let is_default = current.as_ref().is_none_or(|s| s.value.trim().eq_ignore_ascii_case("default"));

    let mut copied = false;
    if is_default {
        let opt_path = install.join(OPTIONS_FILE);
        if opt_path.is_file() {
            let text = read_or_empty(&opt_path).map_err(|e| file_err(lang, "err.read_file", OPTIONS_FILE, e))?;
            let value = ini::parse(&text)
                .into_iter()
                .rev()
                .find(|s| s.section.is_empty() && s.key.eq_ignore_ascii_case("frame_rate"))
                .map(|s| s.value.trim().to_lowercase())
                .filter(|v| options::validate_option(lang, "frame_rate", v).is_ok())
                .unwrap_or_else(|| "60".to_string());
            let ok = current.as_ref().is_none_or(|s| validate_game_value(lang, s, &value).is_ok());
            if ok {
                let new = ini::set_values(&settings_old, &[(PICTURE.to_string(), "frame_rate".to_string(), value)]);
                if new != settings_old {
                    crate::durable::write_atomic(&settings_path, new.as_bytes())
                        .map_err(|e| file_err(lang, "err.write_file", Store::Settings.file_name(), e))?;
                    copied = true;
                }
            }
        }
    }
    // the marker last: a failed settings write retries the whole check
    let marked = ini::set_values(&launcher_old, &[(String::new(), FRAME_RATE_MARKER.to_string(), "true".to_string())]);
    crate::durable::write_atomic(&launcher_path, marked.as_bytes())
        .map_err(|e| file_err(lang, "err.write_file", Store::Launcher.file_name(), e))?;
    Ok(copied)
}
