//! Where each option lives. The launcher and larp's in-game menu (F10) share larp's own files,
//! so a change in one shows up in the other:
//!
//! - `Settings`: `data\7952987A\settings.ini` (the title's and the layer's settings)
//! - `Menu`: `data\7952987A\menu_style.ini`, the F10 menu's own file: plain `key = value`
//!   lines without sections, read by `larp run` before the title starts
//! - `Controls`: `controls.ini` (mouse and keys)
//! - `Launcher`: `launcher-options.ini`, for what larp has no file for (HDR, pipeline wait,
//!   intro); the launcher passes these as environment variables at the start
//!
//! Keys and values are copied from larp main (larp-daily commit ffc3e9c):
//! - `crates/larp-hle/src/settings/extra.rs` `STARTS`, the `Store::Menu` rows (controls,
//!   prompts, ds_triggers, display_mode, stream_budget); the first value is the default
//! - `crates/larp-hle/src/settings/menu.rs` (`series_s`, `switch_console`): `console` is
//!   `series-x` or `series-s`
//! - `crates/larp-hle/src/settings.rs` (`menu_path`: menu_style.ini beside settings.ini;
//!   `menu_values`: `key = value` lines, an empty value counts as unset)
//! - `apps/larp/src/run.rs` `menu_choices` reads stream_budget through `parse_budget_mb`
//!   (`apps/larp/src/main.rs`): any whole number of MB from 1 to `MAX_BUDGET_MB` (1048576).
//!   F10 itself only cycles 2000 to 6000 and shows another number as its default.
//!
//! larp leaves a Menu key out when it holds the default; the launcher writes the default value
//! instead (`stream_budget = default`), which larp reads the same way.

use crate::i18n::{self, trf};
use crate::ini::{self, Setting};
use crate::options;
use serde::{Deserialize, Serialize};
use std::io;
use std::path::{Path, PathBuf};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Store {
    Settings,
    Menu,
    Controls,
    Launcher,
}

impl Store {
    /// The file's name, for messages.
    pub fn file_name(self) -> &'static str {
        match self {
            Store::Settings => "settings.ini",
            Store::Menu => "menu_style.ini",
            Store::Controls => "controls.ini",
            Store::Launcher => "launcher-options.ini",
        }
    }
}

/// The title's data folder inside the larp folder.
fn title_dir(install: &Path) -> PathBuf {
    crate::paths::data_dir(install).join("7952987A")
}

pub fn store_path(install: &Path, s: Store) -> PathBuf {
    match s {
        Store::Settings | Store::Menu => title_dir(install).join(s.file_name()),
        Store::Controls | Store::Launcher => install.join(s.file_name()),
    }
}

/// An option the launcher offers that is kept in the Menu or the Launcher store.
pub struct StartOption {
    pub key: &'static str,
    pub store: Store,
    /// Its fixed words.
    pub values: &'static [&'static str],
    /// A whole number from min to max, written without leading zeros, besides the words.
    pub range: Option<(u32, u32)>,
    /// The value when the file has none.
    pub default: &'static str,
}

/// larp's `MAX_BUDGET_MB` (apps/larp/src/main.rs).
const MAX_BUDGET_MB: u32 = 1_048_576;

pub const START_OPTIONS: &[StartOption] = &[
    // ---- Menu: menu_style.ini, as F10 keeps it ----
    StartOption { key: "console", store: Store::Menu, values: &["series-x", "series-s"], range: None, default: "series-x" },
    StartOption { key: "controls", store: Store::Menu, values: &["auto", "mnk", "pad"], range: None, default: "auto" },
    StartOption {
        key: "prompts",
        store: Store::Menu,
        values: &["auto", "xbox", "playstation", "keys"],
        range: None,
        default: "auto",
    },
    StartOption { key: "ds_triggers", store: Store::Menu, values: &["auto", "1", "0"], range: None, default: "auto" },
    StartOption {
        key: "display_mode",
        store: Store::Menu,
        values: &["windowed", "borderless"],
        range: None,
        default: "windowed",
    },
    StartOption {
        key: "stream_budget",
        store: Store::Menu,
        values: &["default"],
        range: Some((1, MAX_BUDGET_MB)),
        default: "default",
    },
    // ---- Launcher: launcher-options.ini; the rules of the v1 options.ini (options.rs) ----
    StartOption { key: "hdr", store: Store::Launcher, values: &["off", "on"], range: None, default: "off" },
    StartOption {
        key: "hdr_max_nits",
        store: Store::Launcher,
        values: &["default"],
        range: Some((200, 10000)),
        default: "default",
    },
    StartOption {
        key: "hdr_paper_white",
        store: Store::Launcher,
        values: &["default"],
        range: Some((80, 500)),
        default: "default",
    },
    StartOption { key: "pipeline_wait", store: Store::Launcher, values: &["off"], range: Some((1, 99)), default: "off" },
    StartOption { key: "intro", store: Store::Launcher, values: &["off", "on"], range: None, default: "off" },
];

pub fn start_option(key: &str) -> Option<&'static StartOption> {
    START_OPTIONS.iter().find(|o| o.key == key)
}

/// Ok if `value` is allowed for the start option `key`; else a message in `lang`.
pub fn validate_start(lang: &str, key: &str, value: &str) -> Result<(), String> {
    if value.contains(['\r', '\n']) {
        return Err(trf(lang, "err.value_newline", &[("key", key)]));
    }
    let o = start_option(key).ok_or_else(|| trf(lang, "err.unknown_option", &[("key", key)]))?;
    if o.values.contains(&value) {
        return Ok(());
    }
    let words = o.values.join(", ");
    if let Some((min, max)) = o.range {
        if options::int_in(value, min, max) {
            return Ok(());
        }
        return Err(trf(
            lang,
            "err.invalid_words_or_range",
            &[
                ("key", o.key),
                ("value", value),
                ("words", &words),
                ("min", &min.to_string()),
                ("max", &max.to_string()),
            ],
        ));
    }
    Err(trf(
        lang,
        "err.invalid_allowed",
        &[("key", o.key), ("value", value), ("allowed", &words)],
    ))
}

/// The value of `key` in a sectionless store file: its last line wins, and an empty value
/// counts as unset (as larp's `menu_values` reads it).
fn plain_value(parsed: &[Setting], key: &str) -> Option<String> {
    parsed
        .iter()
        .rev()
        .find(|s| s.section.is_empty() && s.key == key)
        .map(|s| s.value.clone())
        .filter(|v| !v.is_empty())
}

/// A start option as loaded, with the store it is kept in.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct StartSetting {
    pub store: Store,
    /// The option's documented default (`START_OPTIONS`): the UI's reset goes back to it.
    pub default: String,
    #[serde(flatten)]
    pub setting: Setting,
}

/// The file's text, or "" when it does not exist.
pub fn read_or_empty(path: &Path) -> io::Result<String> {
    match std::fs::read_to_string(path) {
        Ok(t) => Ok(t.trim_start_matches('\u{feff}').to_string()),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(String::new()),
        Err(e) => Err(e),
    }
}

/// `key`'s message (read or write error) for `file`.
pub fn file_err(lang: &str, key: &str, file: &str, e: io::Error) -> String {
    trf(lang, key, &[("file", file), ("e", &e.to_string())])
}

/// Every start option with its value from its file (the default for a missing file or key).
pub fn load_start(lang: &str, install: &Path) -> Result<Vec<StartSetting>, String> {
    let read = |s: Store| {
        read_or_empty(&store_path(install, s))
            .map(|t| ini::parse(&t))
            .map_err(|e| file_err(lang, "err.read_file", s.file_name(), e))
    };
    let menu = read(Store::Menu)?;
    let launcher = read(Store::Launcher)?;
    Ok(START_OPTIONS
        .iter()
        .map(|o| {
            let parsed = if o.store == Store::Menu { &menu } else { &launcher };
            StartSetting {
                store: o.store,
                default: o.default.to_string(),
                setting: Setting {
                    section: String::new(),
                    key: o.key.to_string(),
                    value: plain_value(parsed, o.key).unwrap_or_else(|| o.default.to_string()),
                    title: String::new(),
                    help: String::new(),
                    choices: o.values.iter().map(|v| v.to_string()).collect(),
                    range: o.range.map(|(a, b)| (a as f64, b as f64)),
                },
            }
        })
        .collect())
}

/// launcher-options.ini as the start needs it: a missing file, key or invalid value gives
/// the default.
#[derive(Debug, Clone, PartialEq)]
pub struct LauncherOptions {
    pub hdr: bool,
    /// "default" or nits
    pub hdr_max_nits: String,
    /// "default" or nits
    pub hdr_paper_white: String,
    /// "off" or ms
    pub pipeline_wait: String,
    pub intro: bool,
}

pub fn load_launcher_options(install: &Path) -> LauncherOptions {
    let text = read_or_empty(&store_path(install, Store::Launcher)).unwrap_or_default();
    let parsed = ini::parse(&text);
    let get = |key: &str| {
        plain_value(&parsed, key)
            .filter(|v| validate_start(i18n::FALLBACK, key, v).is_ok())
            .or_else(|| start_option(key).map(|o| o.default.to_string()))
            .unwrap_or_default()
    };
    LauncherOptions {
        hdr: get("hdr") == "on",
        hdr_max_nits: get("hdr_max_nits"),
        hdr_paper_white: get("hdr_paper_white"),
        pipeline_wait: get("pipeline_wait"),
        intro: get("intro") == "on",
    }
}

// ---- migration of the v1 options.ini ----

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
    let value_of = |key: &str| {
        parsed
            .iter()
            .rev()
            .find(|s| s.section.is_empty() && s.key.eq_ignore_ascii_case(key))
            .map(|s| s.value.trim().to_lowercase())
            .filter(|v| options::validate_option(lang, key, v).is_ok())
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
    let mut to: Vec<(Store, Vec<Entry>)> =
        vec![(Store::Settings, Vec::new()), (Store::Menu, Vec::new()), (Store::Launcher, Vec::new())];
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
            let current = ini::parse(&old);
            // the launcher's own file holds only the user's choices: the stock frame_rate wins
            // in larp's own file only
            let larps_own = !crate::firststart::is_minimal(&old);
            list.iter()
                .filter(|(sec, key, v)| {
                    current
                        .iter()
                        .rev()
                        .find(|s| &s.section == sec && &s.key == key)
                        .is_none_or(|s| {
                            // the stock frame_rate wins as launch.ps1 made it (once, `first`)
                            ((larps_own && key == "frame_rate") || s.value.trim().eq_ignore_ascii_case("default"))
                                && crate::settings::validate_game_value(lang, s, v).is_ok()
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

/// Marker in launcher-options.ini: the launcher started larp from this folder.
const STARTED_MARKER: &str = "larp_started";

/// Whether larp has run from `install`, the one place that asks: the launcher recorded a start
/// (`record_larp_start`, a marker in launcher-options.ini, per folder), or the title's data
/// folder holds an entry besides the settings.ini and menu_style.ini the launcher writes itself
/// (saves, storage, logs). A settings.ini alone, the launcher's own or not, is no proof.
pub fn larp_has_run(install: &Path) -> bool {
    let launcher = read_or_empty(&store_path(install, Store::Launcher)).unwrap_or_default();
    if plain_value(&ini::parse(&launcher), STARTED_MARKER).is_some() {
        return true;
    }
    // the launcher's own files, and the temp file of its atomic write
    let own = [Store::Settings.file_name(), Store::Menu.file_name(), "settings.ini.tmp", "menu_style.ini.tmp"];
    std::fs::read_dir(title_dir(install)).is_ok_and(|mut d| {
        d.any(|e| e.is_ok_and(|e| !own.iter().any(|o| e.file_name().to_string_lossy().eq_ignore_ascii_case(o))))
    })
}

/// Notes in launcher-options.ini that the launcher started larp (once; later calls change nothing).
pub fn record_larp_start(install: &Path) -> Result<(), String> {
    let lang = i18n::FALLBACK;
    let path = store_path(install, Store::Launcher);
    let old = read_or_empty(&path).map_err(|e| file_err(lang, "err.read_file", Store::Launcher.file_name(), e))?;
    if plain_value(&ini::parse(&old), STARTED_MARKER).is_some() {
        return Ok(());
    }
    let new = ini::set_values(&old, &[(String::new(), STARTED_MARKER.to_string(), "true".to_string())]);
    crate::durable::write_atomic(&path, new.as_bytes())
        .map_err(|e| file_err(lang, "err.write_file", Store::Launcher.file_name(), e))
}

/// Marker in launcher-options.ini: the stock frame rate was looked at (`copy_stock_frame_rate`).
const FRAME_RATE_MARKER: &str = "frame_rate_copied";

/// The markers in launcher-options.ini that belong to its larp folder, not to the user's
/// choices: a backup leaves them out and an import keeps the target's (`backup`).
pub const FOLDER_MARKERS: [&str; 2] = [STARTED_MARKER, FRAME_RATE_MARKER];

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
    let launcher_old = read_or_empty(&launcher_path)
        .map_err(|e| file_err(lang, "err.read_file", Store::Launcher.file_name(), e))?;
    if plain_value(&ini::parse(&launcher_old), FRAME_RATE_MARKER).is_some() {
        return Ok(false);
    }
    let settings_old = read_or_empty(&settings_path)
        .map_err(|e| file_err(lang, "err.read_file", Store::Settings.file_name(), e))?;
    let current = ini::parse(&settings_old)
        .into_iter()
        .rev()
        .find(|s| s.section == PICTURE && s.key == "frame_rate");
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
            let ok = current
                .as_ref()
                .is_none_or(|s| crate::settings::validate_game_value(lang, s, &value).is_ok());
            if ok {
                let new = ini::set_values(
                    &settings_old,
                    &[(PICTURE.to_string(), "frame_rate".to_string(), value)],
                );
                if new != settings_old {
                    crate::durable::write_atomic(&settings_path, new.as_bytes())
                        .map_err(|e| file_err(lang, "err.write_file", Store::Settings.file_name(), e))?;
                    copied = true;
                }
            }
        }
    }
    // the marker last: a failed settings write retries the whole check
    let marked = ini::set_values(
        &launcher_old,
        &[(String::new(), FRAME_RATE_MARKER.to_string(), "true".to_string())],
    );
    crate::durable::write_atomic(&launcher_path, marked.as_bytes())
        .map_err(|e| file_err(lang, "err.write_file", Store::Launcher.file_name(), e))?;
    Ok(copied)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    fn temp_install(name: &str) -> PathBuf {
        let d = std::env::temp_dir()
            .join(format!("larp-launcher-stores-{}-{}", name, std::process::id()));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(title_dir(&d)).unwrap();
        d
    }

    #[cfg(windows)]
    #[test]
    fn store_paths() {
        let i = Path::new(r"C:\larp");
        assert_eq!(store_path(i, Store::Settings), Path::new(r"C:\larp\data\7952987A\settings.ini"));
        assert_eq!(store_path(i, Store::Menu), Path::new(r"C:\larp\data\7952987A\menu_style.ini"));
        assert_eq!(store_path(i, Store::Controls), Path::new(r"C:\larp\controls.ini"));
        assert_eq!(store_path(i, Store::Launcher), Path::new(r"C:\larp\launcher-options.ini"));
        assert_eq!(serde_json::to_string(&Store::Launcher).unwrap(), "\"launcher\"");
        assert_eq!(serde_json::from_str::<Store>("\"menu\"").unwrap(), Store::Menu);
    }

    #[test]
    fn start_values_match_extra_rs() {
        let o = start_option("controls").unwrap();
        assert_eq!(o.values, ["auto", "mnk", "pad"]);
        assert_eq!((o.store, o.default), (Store::Menu, "auto"));
        let o = start_option("console").unwrap();
        assert_eq!(o.values, ["series-x", "series-s"]);
        assert_eq!((o.store, o.default), (Store::Menu, "series-x"));
        assert_eq!(start_option("prompts").unwrap().values, ["auto", "xbox", "playstation", "keys"]);
        assert_eq!(start_option("ds_triggers").unwrap().values, ["auto", "1", "0"]);
        assert_eq!(start_option("display_mode").unwrap().values, ["windowed", "borderless"]);
        assert_eq!(start_option("stream_budget").unwrap().range, Some((1, 1_048_576)));
        let keys: Vec<_> = START_OPTIONS.iter().map(|o| (o.key, o.store)).collect();
        assert_eq!(
            keys,
            [
                ("console", Store::Menu),
                ("controls", Store::Menu),
                ("prompts", Store::Menu),
                ("ds_triggers", Store::Menu),
                ("display_mode", Store::Menu),
                ("stream_budget", Store::Menu),
                ("hdr", Store::Launcher),
                ("hdr_max_nits", Store::Launcher),
                ("hdr_paper_white", Store::Launcher),
                ("pipeline_wait", Store::Launcher),
                ("intro", Store::Launcher),
            ]
        );
        for o in START_OPTIONS {
            assert!(validate_start("en", o.key, o.default).is_ok(), "{}", o.key);
        }
    }

    #[test]
    fn validate_start_rejects_unknown_value() {
        assert!(validate_start("de", "controls", "mouse").is_err());
        assert!(validate_start("de", "controls", "mnk").is_ok());
        assert!(validate_start("de", "console", "series-s").is_ok());
        assert!(validate_start("de", "console", "s").is_err());
        assert!(validate_start("de", "display_mode", "default").is_err());
        assert!(validate_start("de", "stream_budget", "2500").is_ok());
        assert!(validate_start("de", "stream_budget", "0").is_err());
        assert!(validate_start("de", "stream_budget", "1048577").is_err());
        assert!(validate_start("de", "intro", "yes").is_err());
        assert!(validate_start("de", "controls", "auto\nprompts = keys").is_err());
        assert_eq!(validate_start("en", "upscaler", "dlss").unwrap_err(), "Unknown option: upscaler");
        assert_eq!(
            validate_start("en", "controls", "mouse").unwrap_err(),
            "controls: “mouse” is invalid (allowed: auto, mnk, pad)"
        );
    }

    /// The Launcher store keeps the v1 options.ini rules for HDR and pipeline wait.
    #[test]
    fn launcher_rules_match_v1() {
        let samples = ["", "default", "off", "on", "0", "1", "08", "79", "80", "99", "100", "199", "200",
            "500", "501", "10000", "10001", "abc", "on\n"];
        for key in ["hdr", "hdr_max_nits", "hdr_paper_white", "pipeline_wait"] {
            for v in samples {
                assert_eq!(
                    validate_start("de", key, v),
                    options::validate_option("de", key, v),
                    "{key} = {v:?}"
                );
            }
        }
    }

    #[test]
    fn load_start_reads_files_then_defaults() {
        let d = temp_install("load");
        fs::write(store_path(&d, Store::Menu), "console = series-s\nstyle = classic\nstream_budget = \n").unwrap();
        fs::write(store_path(&d, Store::Launcher), "hdr = on\r\npipeline_wait = 8\r\n").unwrap();
        let s = load_start("de", &d).unwrap();
        let get = |k: &str| s.iter().find(|x| x.setting.key == k).unwrap();
        assert_eq!(s.len(), START_OPTIONS.len());
        assert_eq!(get("console").setting.value, "series-s");
        assert_eq!(get("console").store, Store::Menu);
        assert_eq!(get("controls").setting.value, "auto");
        // an empty value is unset, as larp reads it
        assert_eq!(get("stream_budget").setting.value, "default");
        assert_eq!(get("stream_budget").setting.range, Some((1.0, 1_048_576.0)));
        assert_eq!(get("hdr").setting.value, "on");
        assert_eq!(get("hdr").store, Store::Launcher);
        assert_eq!(get("pipeline_wait").setting.value, "8");
        assert_eq!(get("intro").setting.value, "off");
        assert_eq!(get("prompts").setting.choices, ["auto", "xbox", "playstation", "keys"]);
        let json = serde_json::to_value(get("hdr")).unwrap();
        assert_eq!(json["store"], "launcher");
        assert_eq!(json["key"], "hdr");
        assert_eq!(json["value"], "on");
        let _ = fs::remove_dir_all(&d);
    }

    #[test]
    fn launcher_options_defaults_and_file() {
        let d = temp_install("lopts");
        assert_eq!(
            load_launcher_options(&d),
            LauncherOptions {
                hdr: false,
                hdr_max_nits: "default".into(),
                hdr_paper_white: "default".into(),
                pipeline_wait: "off".into(),
                intro: false,
            }
        );
        fs::write(
            store_path(&d, Store::Launcher),
            "hdr = on\nhdr_max_nits = 1000\nhdr_paper_white = 5\npipeline_wait = 1\nintro = on\n",
        )
        .unwrap();
        let o = load_launcher_options(&d);
        assert!(o.hdr && o.intro);
        assert_eq!(o.hdr_max_nits, "1000");
        // invalid: the default
        assert_eq!(o.hdr_paper_white, "default");
        assert_eq!(o.pipeline_wait, "1");
        let _ = fs::remove_dir_all(&d);
    }

    // ---- migration ----

    /// The user's real options.ini (CNF-Larp-v1.2.3), CRLF.
    fn real_options() -> String {
        "\
; What series-x.cmd and series-s.cmd start the game with: read at each launch.

; Frames a second the game aims for: 30, 40, 60. The game's own is 30. It wins over the
; frame-rate cap of the menu in the game (F10).
frame_rate = 60

; The upscaler (DLSS or FSR), its mode and sharpening, frame generation and Reflex are set in the game, in the menu F10 shows: a
; change there takes effect while the game runs and is kept in data\\.

; The game's budget for streamed textures and geometry in MB: default, or a number lower than
; the game's own (6236 as a Series X, 3977 as a Series S), as 2000. For a card whose memory
; fills (the VRAM row of the panel, F9). The game drops texture detail to fit; too low and
; textures load and drop in turn. A number at or above the game's own changes nothing.
stream_budget = default

; Shader hitches: the longest a frame waits in ms for a shader that is still being made, off (it
; waits however long, the picture freezes for a moment) or a number, as 8. With a number the picture
; keeps going and what needs the shader shows a moment later (LARP_PIPELINE_WAIT_MS).
pipeline_wait = 1

; The output size the game renders at: default, or one of 5120x1440, 3440x1440 (ultrawide,
; experimental: radar placement and size in F10 > HUD placement / HUD scale), 3840x2160, 2560x1440,
; 1920x1080, 1664x936, 1280x720. default leaves the size the game's own settings hold.
resolution = 5120x1440

; Window: borderless (fullscreen without a frame, on the monitor the window is on), windowed, or
; default (what the F10 menu holds). A value here fixes it; Alt+Enter still switches in the game.
display_mode = borderless

; Radar (minimap) on ultrawide output: centered (inside the middle 16:9 part of the picture),
; screen edges (the far bottom-left corner), or default (what the F10 menu holds).
hud_placement = centered

; HDR10 output: off or on. Needs HDR switched on in Windows (Settings > Display > Use HDR);
; without it the game falls back to SDR (logs\\play.log says so).
hdr = on

; With hdr = on: the display's peak brightness in nits reported to the game, default (what the
; display reports) or 200 to 10000; and the brightness of the HUD and menus in nits, default (150)
; or 80 to 500.
hdr_max_nits = default
hdr_paper_white = default
"
        .replace('\n', "\r\n")
    }

    /// The user's real options.ini reduced to its stock keys: everything up to stream_budget.
    fn real_options_reduced() -> String {
        let full = real_options();
        let end = full.find("stream_budget = default\r\n").unwrap() + "stream_budget = default\r\n".len();
        full[..end].to_string()
    }

    /// An excerpt of the user's real settings.ini (LF): the head, frame_rate, and resolution
    /// as an untested key; no hud_placement. frame_rate is 30 here (60 in the real file), so
    /// that its copy from options.ini shows.
    const REAL_SETTINGS: &str = "\
; The compatibility layer's settings for this title: the title's graphics settings, which the
; console build has no menu for, and the layer's own options.

; Keep warmed graphics pipelines resident in system RAM. Enable only on PCs with 64 GB
; or more of installed system RAM and sufficient commit headroom.
; Values: default (off), off, on. Takes effect at the next start. LARP_KEEP_GRAPHICS_PIPELINES wins.
keep_graphics_pipelines = on

; Settings whose effect was read in the title's code.
[picture]

; Frame-rate cap. Frames a second the title aims for: the frame interval it asks for and the least step of its game clock.
; Values: default, 30, 40, 60. Takes effect at once. LARP_FRAME_RATE wins over it.
frame_rate = 30

; Gamma. The picture's gamma, 2.4 at the title's default of 15 (gamma x 0.0533 + 1.6).
; Values: default, 0 to 30. Takes effect at once.
gamma = default

; Untested: settings the title reads whose effect on this host is not known. Quality levels:
; low, medium, high, ultra.
resolution = default
language = de
first_person = off
nvapi_cvv = on
[untested]

; Desired frame rate. A frame rate the title keeps beside the cap; no reader of it was found.
; Values: default, 30, 40, 60. Takes effect at once.
desired_fps = default
";

    /// The user's real menu_style.ini (LF).
    const REAL_MENU: &str = "console = series-x\nstyle = classic\n";

    fn opts_path(d: &Path) -> PathBuf {
        d.join("options.ini")
    }

    #[test]
    fn migrate_real_options() {
        let d = temp_install("migrate");
        fs::write(opts_path(&d), real_options()).unwrap();
        fs::write(store_path(&d, Store::Settings), REAL_SETTINGS).unwrap();
        fs::write(store_path(&d, Store::Menu), REAL_MENU).unwrap();

        let moved = migrate_options(&d).unwrap().unwrap();
        assert_eq!(
            moved,
            ["pipeline_wait", "resolution", "display_mode", "hud_placement", "hdr", "hdr_max_nits", "hdr_paper_white"]
        );
        // the backup is the original, byte for byte
        assert_eq!(fs::read_to_string(d.join("options.ini.bak")).unwrap(), real_options());
        // options.ini keeps only frame_rate and stream_budget, with their comments, CRLF
        let reduced = fs::read_to_string(opts_path(&d)).unwrap();
        assert_eq!(reduced, real_options_reduced());
        let keys: Vec<_> = ini::parse(&reduced).into_iter().map(|s| s.key).collect();
        assert_eq!(keys, ["frame_rate", "stream_budget"]);

        // settings.ini: resolution set, hud_placement added to [picture], frame_rate copied
        let settings = fs::read_to_string(store_path(&d, Store::Settings)).unwrap();
        let expected = REAL_SETTINGS
            .replace("frame_rate = 30", "frame_rate = 60")
            .replace("resolution = default\n", "resolution = 5120x1440\n")
            .replace("nvapi_cvv = on\n", "nvapi_cvv = on\nhud_placement = centered\n");
        assert_eq!(settings, expected);
        let parsed = ini::parse(&settings);
        let pic = |k: &str| parsed.iter().find(|s| s.section == "picture" && s.key == k).unwrap().value.clone();
        assert_eq!((pic("resolution"), pic("hud_placement"), pic("frame_rate")), ("5120x1440".into(), "centered".into(), "60".into()));

        // menu_style.ini: display_mode added, its other lines kept; stream_budget default: not written
        assert_eq!(
            fs::read_to_string(store_path(&d, Store::Menu)).unwrap(),
            "console = series-x\nstyle = classic\ndisplay_mode = borderless\n"
        );
        // launcher-options.ini: HDR and pipeline wait
        assert_eq!(
            load_launcher_options(&d),
            LauncherOptions {
                hdr: true,
                hdr_max_nits: "default".into(),
                hdr_paper_white: "default".into(),
                pipeline_wait: "1".into(),
                intro: false,
            }
        );

        // a second run changes nothing
        let snapshot = |d: &Path| {
            ["options.ini", "options.ini.bak", "launcher-options.ini"]
                .iter()
                .map(|f| fs::read_to_string(d.join(f)).unwrap())
                .chain([Store::Settings, Store::Menu].iter().map(|s| fs::read_to_string(store_path(d, *s)).unwrap()))
                .collect::<Vec<_>>()
        };
        let before = snapshot(&d);
        assert_eq!(migrate_options(&d).unwrap(), None);
        assert_eq!(snapshot(&d), before);
        let _ = fs::remove_dir_all(&d);
    }

    #[test]
    fn migrate_without_settings_ini_keeps_those_keys_pending() {
        let d = temp_install("pending");
        fs::write(opts_path(&d), real_options()).unwrap();
        let moved = migrate_options(&d).unwrap().unwrap();
        assert_eq!(moved, ["pipeline_wait", "display_mode", "hdr", "hdr_max_nits", "hdr_paper_white"]);
        assert!(!store_path(&d, Store::Settings).exists(), "settings.ini is never created");
        let left: Vec<_> = ini::parse(&fs::read_to_string(opts_path(&d)).unwrap()).into_iter().map(|s| s.key).collect();
        assert_eq!(left, ["frame_rate", "stream_budget", "resolution", "hud_placement"]);
        // menu_style.ini created with just its key
        assert_eq!(fs::read_to_string(store_path(&d, Store::Menu)).unwrap(), "display_mode = borderless\n");
        assert_eq!(migrate_options(&d).unwrap(), None);

        // after larp's first start: the rest moves, the backup stays the original
        fs::write(store_path(&d, Store::Settings), REAL_SETTINGS).unwrap();
        let moved = migrate_options(&d).unwrap().unwrap();
        assert_eq!(moved, ["resolution", "hud_placement"]);
        assert_eq!(fs::read_to_string(opts_path(&d)).unwrap(), real_options_reduced());
        assert_eq!(fs::read_to_string(d.join("options.ini.bak")).unwrap(), real_options());
        let parsed = ini::parse(&fs::read_to_string(store_path(&d, Store::Settings)).unwrap());
        let pic = |k: &str| parsed.iter().find(|s| s.section == "picture" && s.key == k).unwrap().value.clone();
        assert_eq!((pic("resolution"), pic("hud_placement"), pic("frame_rate")), ("5120x1440".into(), "centered".into(), "60".into()));
        assert_eq!(migrate_options(&d).unwrap(), None);
        let _ = fs::remove_dir_all(&d);
    }

    #[test]
    fn migrate_stock_or_missing_options_does_nothing() {
        let d = temp_install("stock");
        assert_eq!(migrate_options(&d).unwrap(), None);
        let stock = "frame_rate = 40\r\nstream_budget = 3000\r\n";
        fs::write(opts_path(&d), stock).unwrap();
        fs::write(store_path(&d, Store::Settings), REAL_SETTINGS).unwrap();
        assert_eq!(migrate_options(&d).unwrap(), None);
        assert_eq!(fs::read_to_string(opts_path(&d)).unwrap(), stock);
        assert!(!d.join("options.ini.bak").exists());
        assert!(!store_path(&d, Store::Menu).exists());
        assert_eq!(fs::read_to_string(store_path(&d, Store::Settings)).unwrap(), REAL_SETTINGS);
        let _ = fs::remove_dir_all(&d);
    }

    #[test]
    fn migrate_copies_stream_budget_and_drops_defaults_and_invalid() {
        let d = temp_install("budget");
        fs::write(
            opts_path(&d),
            "frame_rate = 40\nstream_budget = 3000\nresolution = default\nhud_placement = Screen Edges\ndisplay_mode = default\nhdr = maybe\nunknown_key = 1\n",
        )
        .unwrap();
        // v1 accepted budgets up to 9999999; larp takes at most 1048576
        let big = temp_install("bigbudget");
        fs::write(opts_path(&big), "stream_budget = 2000000\nhdr = on\n").unwrap();
        assert_eq!(migrate_options(&big).unwrap().unwrap(), ["hdr"]);
        assert!(!store_path(&big, Store::Menu).exists());
        let _ = fs::remove_dir_all(&big);
        fs::write(store_path(&d, Store::Settings), REAL_SETTINGS).unwrap();
        fs::write(store_path(&d, Store::Menu), REAL_MENU).unwrap();
        let moved = migrate_options(&d).unwrap().unwrap();
        assert_eq!(moved, ["resolution", "hud_placement", "display_mode", "hdr"]);
        // launch.ps1 reads values lower-cased; defaults leave the target alone
        let parsed = ini::parse(&fs::read_to_string(store_path(&d, Store::Settings)).unwrap());
        let pic = |k: &str| parsed.iter().find(|s| s.section == "picture" && s.key == k).map(|s| s.value.clone());
        assert_eq!(pic("resolution").as_deref(), Some("default"));
        assert_eq!(pic("hud_placement").as_deref(), Some("screen edges"));
        assert_eq!(pic("frame_rate").as_deref(), Some("40"));
        assert_eq!(
            fs::read_to_string(store_path(&d, Store::Menu)).unwrap(),
            "console = series-x\nstyle = classic\nstream_budget = 3000\n"
        );
        // an invalid value is not carried over; an unknown key stays in options.ini
        assert!(!store_path(&d, Store::Launcher).exists());
        assert_eq!(
            fs::read_to_string(opts_path(&d)).unwrap(),
            "frame_rate = 40\nstream_budget = 3000\nunknown_key = 1\n"
        );
        let _ = fs::remove_dir_all(&d);
    }

    #[cfg(windows)]
    #[test]
    fn migrate_retries_fully_after_a_failed_store_write() {
        let d = temp_install("retry");
        let opts = "frame_rate = 40\r\nstream_budget = 3000\r\nhdr = on\r\ndisplay_mode = borderless\r\n";
        fs::write(opts_path(&d), opts).unwrap();
        fs::write(store_path(&d, Store::Settings), REAL_SETTINGS).unwrap();
        // a read-only menu_style.ini: it is read, but its write fails (after settings.ini's)
        let menu = store_path(&d, Store::Menu);
        fs::write(&menu, "style = classic\n").unwrap();
        let set_ro = |ro: bool| {
            let mut p = fs::metadata(&menu).unwrap().permissions();
            p.set_readonly(ro);
            fs::set_permissions(&menu, p).unwrap();
        };
        set_ro(true);
        let r = migrate_options(&d);
        set_ro(false);
        assert!(r.is_err());
        assert_eq!(fs::read_to_string(opts_path(&d)).unwrap(), opts, "options.ini untouched");
        assert!(!d.join("options.ini.bak").exists(), "no backup before every store is written");

        assert_eq!(migrate_options(&d).unwrap().unwrap(), ["hdr", "display_mode"]);
        // the first-run copies still happen on the retry
        assert_eq!(
            fs::read_to_string(&menu).unwrap(),
            "style = classic\ndisplay_mode = borderless\nstream_budget = 3000\n"
        );
        let parsed = ini::parse(&fs::read_to_string(store_path(&d, Store::Settings)).unwrap());
        assert_eq!(parsed.iter().find(|s| s.key == "frame_rate").unwrap().value, "40");
        assert_eq!(fs::read_to_string(d.join("options.ini.bak")).unwrap(), opts);
        assert_eq!(fs::read_to_string(opts_path(&d)).unwrap(), "frame_rate = 40\r\nstream_budget = 3000\r\n");
        assert_eq!(migrate_options(&d).unwrap(), None);
        let _ = fs::remove_dir_all(&d);
    }

    fn picture_value(d: &Path, key: &str) -> String {
        let parsed = ini::parse(&fs::read_to_string(store_path(d, Store::Settings)).unwrap());
        parsed.iter().find(|s| s.section == "picture" && s.key == key).unwrap().value.clone()
    }

    fn settings_with_frame_rate(v: &str) -> String {
        REAL_SETTINGS.replace("frame_rate = 30", &format!("frame_rate = {v}"))
    }

    #[test]
    fn frame_rate_copied_once_from_stock_options() {
        let d = temp_install("fps-copy");
        fs::write(opts_path(&d), "frame_rate = 40\r\nstream_budget = default\r\n").unwrap();
        fs::write(store_path(&d, Store::Settings), settings_with_frame_rate("default")).unwrap();
        assert!(copy_stock_frame_rate(&d).unwrap());
        assert_eq!(picture_value(&d, "frame_rate"), "40");
        let marker = fs::read_to_string(store_path(&d, Store::Launcher)).unwrap();
        assert!(marker.contains("frame_rate_copied = true"), "{marker}");
        // the user sets default again (F10): never copied a second time
        fs::write(store_path(&d, Store::Settings), settings_with_frame_rate("default")).unwrap();
        assert!(!copy_stock_frame_rate(&d).unwrap());
        assert_eq!(picture_value(&d, "frame_rate"), "default");
        // the launcher options stay readable, with their defaults
        assert!(!load_launcher_options(&d).hdr);
        let _ = fs::remove_dir_all(&d);
    }

    #[test]
    fn frame_rate_options_without_key_means_60() {
        let d = temp_install("fps-60");
        fs::write(opts_path(&d), "stream_budget = 3000\r\n").unwrap();
        fs::write(store_path(&d, Store::Settings), settings_with_frame_rate("default")).unwrap();
        assert!(copy_stock_frame_rate(&d).unwrap());
        assert_eq!(picture_value(&d, "frame_rate"), "60");
        let _ = fs::remove_dir_all(&d);
    }

    #[test]
    fn frame_rate_missing_key_in_settings_is_added() {
        let d = temp_install("fps-missing");
        fs::write(opts_path(&d), "frame_rate = 30\r\n").unwrap();
        fs::write(store_path(&d, Store::Settings), "[picture]\ngamma = default\n").unwrap();
        assert!(copy_stock_frame_rate(&d).unwrap());
        assert_eq!(picture_value(&d, "frame_rate"), "30");
        let _ = fs::remove_dir_all(&d);
    }

    #[test]
    fn frame_rate_kept_when_user_set_one_and_marker_set() {
        let d = temp_install("fps-user");
        fs::write(opts_path(&d), "frame_rate = 40\r\n").unwrap();
        fs::write(store_path(&d, Store::Settings), settings_with_frame_rate("30")).unwrap();
        assert!(!copy_stock_frame_rate(&d).unwrap());
        assert_eq!(picture_value(&d, "frame_rate"), "30");
        // marked: a later default stays default
        fs::write(store_path(&d, Store::Settings), settings_with_frame_rate("default")).unwrap();
        assert!(!copy_stock_frame_rate(&d).unwrap());
        assert_eq!(picture_value(&d, "frame_rate"), "default");
        let _ = fs::remove_dir_all(&d);
    }

    /// A settings.ini alone, the launcher's own or not, is no proof that larp ran; a record of a
    /// start or any other entry in the title's data folder is.
    #[test]
    fn larp_has_run_needs_more_than_a_settings_ini() {
        let d = temp_install("has-run");
        assert!(!larp_has_run(&d));
        fs::write(store_path(&d, Store::Settings), "[picture]\nreflex = on\n").unwrap();
        fs::write(store_path(&d, Store::Menu), "console = series-s\n").unwrap();
        fs::write(store_path(&d, Store::Launcher), "hdr = on\n").unwrap();
        assert!(!larp_has_run(&d));
        // the launcher's record of a start, kept once and next to the other lines
        record_larp_start(&d).unwrap();
        record_larp_start(&d).unwrap();
        assert!(larp_has_run(&d));
        assert_eq!(fs::read_to_string(store_path(&d, Store::Launcher)).unwrap(), "hdr = on\nlarp_started = true\n");
        // or something larp left in its data folder
        let e = temp_install("has-run-data");
        fs::write(title_dir(&e).join("crashes.log"), "x").unwrap();
        assert!(larp_has_run(&e));
        let _ = fs::remove_dir_all(&d);
        let _ = fs::remove_dir_all(&e);
    }

    /// A frame_rate the user set in the launcher-made file survives the migration after larp ran.
    #[test]
    fn migrate_keeps_a_frame_rate_chosen_in_the_launchers_file() {
        let d = temp_install("migrate-fps-keep");
        fs::write(opts_path(&d), "frame_rate = 40\nresolution = 5120x1440\n").unwrap();
        fs::write(store_path(&d, Store::Settings), "[picture]\nframe_rate = 30\n").unwrap();
        fs::write(title_dir(&d).join("crashes.log"), "x").unwrap();
        migrate_options(&d).unwrap();
        assert_eq!(picture_value(&d, "frame_rate"), "30");
        assert_eq!(picture_value(&d, "resolution"), "5120x1440");
        // and a leftover temp file of the launcher's write is no sign of larp
        let e = temp_install("has-run-tmp");
        fs::write(title_dir(&e).join("settings.ini.tmp"), "x").unwrap();
        assert!(!larp_has_run(&e));
        let _ = fs::remove_dir_all(&d);
        let _ = fs::remove_dir_all(&e);
    }

    /// A value the user chose in settings.ini is never replaced by options.ini's; keys at
    /// `default` still take it.
    #[test]
    fn migrate_never_overwrites_a_chosen_value() {
        let d = temp_install("migrate-keep");
        fs::write(opts_path(&d), "resolution = 5120x1440\r\nhud_placement = centered\r\n").unwrap();
        fs::write(store_path(&d, Store::Settings), "[picture]\nresolution = 1920x1080\nhud_placement = default\n").unwrap();
        migrate_options(&d).unwrap();
        assert_eq!(picture_value(&d, "resolution"), "1920x1080");
        assert_eq!(picture_value(&d, "hud_placement"), "centered");
        let _ = fs::remove_dir_all(&d);
    }

    #[test]
    fn frame_rate_waits_for_settings_ini_and_options_ini() {
        let d = temp_install("fps-wait");
        // no settings.ini yet: nothing written, no marker
        fs::write(opts_path(&d), "frame_rate = 40\r\n").unwrap();
        assert!(!copy_stock_frame_rate(&d).unwrap());
        assert!(!store_path(&d, Store::Launcher).exists());
        assert!(!store_path(&d, Store::Settings).exists());
        // settings.ini appears: now it is copied
        fs::write(store_path(&d, Store::Settings), settings_with_frame_rate("default")).unwrap();
        assert!(copy_stock_frame_rate(&d).unwrap());
        assert_eq!(picture_value(&d, "frame_rate"), "40");
        // no options.ini at all: nothing to copy, the larp default stays
        let e = temp_install("fps-noopts");
        fs::write(store_path(&e, Store::Settings), settings_with_frame_rate("default")).unwrap();
        assert!(!copy_stock_frame_rate(&e).unwrap());
        assert_eq!(picture_value(&e, "frame_rate"), "default");
        let _ = fs::remove_dir_all(&d);
        let _ = fs::remove_dir_all(&e);
    }

    #[test]
    fn frame_rate_after_migration_of_real_options_is_a_no_op() {
        let d = temp_install("fps-after-migrate");
        fs::write(opts_path(&d), real_options()).unwrap();
        fs::write(store_path(&d, Store::Settings), REAL_SETTINGS).unwrap();
        migrate_options(&d).unwrap();
        assert!(!copy_stock_frame_rate(&d).unwrap());
        assert_eq!(picture_value(&d, "frame_rate"), "60");
        let _ = fs::remove_dir_all(&d);
    }

    /// Against a temp copy of the real install (read only); run with `cargo test -- --ignored`.
    #[test]
    #[ignore]
    fn real_install_copy_migrates() {
        let real = crate::paths::default_larp_dir();
        let d = temp_install("real");
        fs::copy(real.join("options.ini"), opts_path(&d)).unwrap();
        for s in [Store::Settings, Store::Menu] {
            fs::copy(store_path(&real, s), store_path(&d, s)).unwrap();
        }
        let moved = migrate_options(&d).unwrap();
        println!("moved: {moved:?}");
        println!("--- options.ini\n{}", fs::read_to_string(opts_path(&d)).unwrap());
        println!("--- menu_style.ini\n{}", fs::read_to_string(store_path(&d, Store::Menu)).unwrap());
        println!("--- launcher-options.ini\n{}", fs::read_to_string(store_path(&d, Store::Launcher)).unwrap_or_default());
        assert_eq!(migrate_options(&d).unwrap(), None);
        let _ = fs::remove_dir_all(&d);
    }
}
