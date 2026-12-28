//! Loading and saving every store the launcher edits: validation of every change first,
//! then a line-preserving write of only the files that change.

use crate::firststart::{self, Outcome};
use crate::i18n::trf;
use crate::ini::{self, Setting};
use crate::stores::{self, file_err, read_or_empty, StartSetting, Store};
use serde::{Deserialize, Serialize};
use std::path::Path;

/// One edited value: `section` is used by the Settings store only (the others have none).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Change {
    pub store: Store,
    #[serde(default)]
    pub section: String,
    pub key: String,
    pub value: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct AllSettings {
    /// The start options (Menu and Launcher stores).
    pub start: Vec<StartSetting>,
    /// settings.ini's keys. While larp has not written it (it is missing, or is the launcher's
    /// own file of just the changed keys) larp's key table with those values (`firststart`).
    pub game: Vec<Setting>,
    /// Whether larp's own settings.ini exists (larp writes it at its first start).
    pub game_available: bool,
    /// `game` is the key table before larp's first start, not a file larp wrote.
    pub game_defaults: bool,
    /// `"section|key"` of the keys of `game` that stay disabled until larp's first start.
    pub first_start_only: Vec<String>,
    /// Keys the options.ini migration moved since the launcher started (for a note in the UI).
    pub migrated: Vec<String>,
    /// Why the last options.ini migration failed (English, from `stores::migrate_options`);
    /// None after a run that did not fail. It is retried at every load and start.
    pub migration_error: Option<String>,
    /// The title's own values of its settings (key → larp's value word) from larp's last run
    /// (`titlevalues`); empty while none are known.
    pub title_values: std::collections::BTreeMap<String, String>,
    /// The output sizes the installed larp takes (`installed_sizes`).
    pub sizes: Vec<String>,
}

fn no_newline(lang: &str, key: &str, value: &str) -> Result<(), String> {
    if value.contains(['\r', '\n']) {
        Err(trf(lang, "err.value_newline", &[("key", key)]))
    } else {
        Ok(())
    }
}

/// Ok if `value` is allowed for `s`: one of its choices, a whole number inside its range
/// (larp's own lists for ranged keys are integers only), or any non-empty single-line text
/// for a key without listed values. Messages are in `lang`.
pub fn validate_game_value(lang: &str, s: &Setting, value: &str) -> Result<(), String> {
    no_newline(lang, &s.key, value)?;
    if value.trim().is_empty() {
        return Err(trf(lang, "err.value_empty", &[("key", &s.key)]));
    }
    if s.choices.iter().any(|c| c == value) {
        return Ok(());
    }
    if let Some((min, max)) = s.range {
        // as larp's choices are written: "0", or an optional minus and no leading zero
        let digits = value.strip_prefix('-').unwrap_or(value);
        let integer = value == "0" || (!digits.is_empty() && digits.bytes().all(|b| b.is_ascii_digit()) && !digits.starts_with('0'));
        return match value.parse::<i64>() {
            Ok(n) if integer && n as f64 >= min && n as f64 <= max => Ok(()),
            _ => Err(trf(
                lang,
                "err.invalid_int_range",
                &[
                    ("key", &s.key),
                    ("value", value),
                    ("words", &s.choices.iter().map(|c| format!("{c}, ")).collect::<String>()),
                    ("min", &min.to_string()),
                    ("max", &max.to_string()),
                ],
            )),
        };
    }
    if s.choices.is_empty() {
        return Ok(());
    }
    Err(trf(lang, "err.invalid_allowed", &[("key", &s.key), ("value", value), ("allowed", &s.choices.join(", "))]))
}

/// The output sizes every larp with the `resolution` setting takes (v1.2.3).
pub const BASE_SIZES: [&str; 8] = ["default", "5120x1440", "3440x1440", "3840x2160", "2560x1440", "1920x1080", "1664x936", "1280x720"];

fn base_sizes() -> Vec<String> {
    BASE_SIZES.iter().map(|v| v.to_string()).collect()
}

/// The output sizes the larp of `install` takes: `BASE_SIZES`, and every newer one of
/// `recommend::RESOLUTIONS` whose word is in its bin\larp.exe (the choices of larp's setting
/// are text in the program). settings.ini's `Values:` do not say this: larp writes them when it
/// creates the file and never again. The program also tells for a build from source, and after
/// an update or a downgrade, where a version number is missing or has to be kept in a table.
/// `BASE_SIZES` alone when there is no exe to read.
pub fn installed_sizes(install: &Path) -> Vec<String> {
    type Seen = (std::path::PathBuf, u64, Option<std::time::SystemTime>, Vec<String>);
    // one entry: the exe is some tens of MB, and the settings load often
    static CACHE: std::sync::Mutex<Option<Seen>> = std::sync::Mutex::new(None);
    let exe = install.join("bin").join("larp.exe");
    let Ok(meta) = std::fs::metadata(&exe) else { return base_sizes() };
    let (len, time) = (meta.len(), meta.modified().ok());
    let mut cache = CACHE.lock().unwrap_or_else(|e| e.into_inner());
    if let Some((_, _, _, sizes)) = cache.as_ref().filter(|c| c.0 == exe && c.1 == len && c.2 == time) {
        return sizes.clone();
    }
    let Ok(program) = std::fs::read(&exe) else { return base_sizes() };
    let newer: Vec<String> =
        crate::recommend::RESOLUTIONS.iter().map(|(w, h)| format!("{w}x{h}")).filter(|s| !BASE_SIZES.contains(&s.as_str())).collect();
    let mut found = vec![false; newer.len()];
    // every size has one `x`: compare around those only
    let around: Vec<usize> = newer.iter().map(|s| s.find('x').unwrap_or(0)).collect();
    for (i, _) in program.iter().enumerate().filter(|(_, b)| **b == b'x') {
        for (n, word) in newer.iter().enumerate() {
            found[n] |= i.checked_sub(around[n]).is_some_and(|a| program[a..].starts_with(word.as_bytes()));
        }
    }
    let mut sizes = base_sizes();
    sizes.extend(newer.into_iter().zip(found).filter_map(|(s, f)| f.then_some(s)));
    *cache = Some((exe, len, time, sizes.clone()));
    sizes
}

/// Makes the choices of [picture] `resolution` the sizes the installed larp takes (`sizes`,
/// `installed_sizes`), in the file's order, the missing ones after. The file's own value stays a
/// choice, so it shows and is kept.
pub fn apply_sizes(game: &mut [Setting], sizes: &[String]) {
    for s in game.iter_mut().filter(|s| s.section == "picture" && s.key == "resolution") {
        let mut choices: Vec<String> = s.choices.iter().filter(|c| sizes.contains(c)).cloned().collect();
        for size in sizes {
            if !choices.contains(size) {
                choices.push(size.clone());
            }
        }
        if !s.value.trim().is_empty() && !choices.contains(&s.value) {
            choices.push(s.value.clone());
        }
        s.choices = choices;
    }
}

/// Every output size larp main lists for `resolution` (the v1 options.ini rule in
/// `options.rs`): `default`, the native sizes of `recommend::RESOLUTIONS`, then 1664x936 and
/// 1280x720.
#[cfg(test)]
pub fn resolution_choices() -> Vec<String> {
    let sizes = crate::recommend::RESOLUTIONS.iter().map(|(w, h)| format!("{w}x{h}"));
    ["default".to_string()].into_iter().chain(sizes).chain(["1664x936".to_string(), "1280x720".to_string()]).collect()
}

/// Fills in the values of keys larp knows that an older settings.ini, or a line the launcher
/// appended, lists without a `Values:` line, which would else be free text that larp ignores
/// when mistyped: [picture] `resolution` (v1.2.3 has it under "Untested", with larp's sizes),
/// and the keys `recommend::APPENDABLE` may add (hud_placement as the options.ini migration
/// appends it, keep_graphics_pipelines). A `resolution` gets `BASE_SIZES` here; the loads and
/// saves put the installed larp's sizes there (`apply_sizes`). The file's own value stays one of the choices even
/// when it is not in the list, so it shows and is kept.
fn add_known_choices(game: &mut [Setting]) {
    for s in game.iter_mut() {
        if !s.choices.is_empty() || s.range.is_some() {
            continue;
        }
        let known = if s.section == "picture" && s.key == "resolution" {
            Some(base_sizes())
        } else {
            crate::recommend::known_values(&s.section, &s.key).map(|v| v.iter().map(|c| c.to_string()).collect())
        };
        if let Some(choices) = known {
            s.choices = choices;
            if !s.value.trim().is_empty() && !s.choices.contains(&s.value) {
                s.choices.push(s.value.clone());
            }
        }
    }
}

/// settings.ini's text parsed, with `add_known_choices`.
pub fn parse_game(text: &str) -> Vec<Setting> {
    let mut game = ini::parse(text);
    add_known_choices(&mut game);
    game
}

/// settings.ini's text without a UTF-8 byte order mark (as `stores::read_or_empty` reads the
/// other stores), and whether it had one, so that a save writes it back: a file that does not
/// change stays byte-identical. Err for a missing file as for any read error.
fn read_game(path: &Path) -> std::io::Result<(String, bool)> {
    let text = std::fs::read_to_string(path)?;
    Ok(match text.strip_prefix('\u{feff}') {
        Some(rest) => (rest.to_string(), true),
        None => (text, false),
    })
}

/// The (section, key, value) triples of `changes` for `ini::set_values`.
fn to_tuples(changes: &[&Change]) -> Vec<(String, String, String)> {
    changes.iter().map(|c| (c.section.clone(), c.key.clone(), c.value.clone())).collect()
}

/// The new settings.ini text, or None when nothing changes. Only keys the file has are taken.
#[cfg(test)]
fn prepare_game(lang: &str, text: &str, changes: &[&Change]) -> Result<Option<String>, String> {
    prepare_game_with(lang, text, changes, &[], &base_sizes())
}

/// The new settings.ini text, or None when nothing changes. Only keys the file has are taken,
/// and the keys of `added` (validated by their values) when the file lacks them; set_values
/// appends those to their section. `sizes`: the installed larp's (`installed_sizes`).
fn prepare_game_with(lang: &str, text: &str, changes: &[&Change], added: &[Setting], sizes: &[String]) -> Result<Option<String>, String> {
    let mut current = parse_game(text);
    apply_sizes(&mut current, sizes);
    for c in changes {
        let s = current
            .iter()
            .chain(added)
            .find(|s| s.section == c.section && s.key == c.key)
            .ok_or_else(|| trf(lang, "err.unknown_game_setting", &[("key", &c.key)]))?;
        validate_game_value(lang, s, &c.value)?;
    }
    if changes.is_empty() {
        return Ok(None);
    }
    let new = ini::set_values(text, &to_tuples(changes));
    Ok((new != text).then_some(new))
}

/// The start options and settings.ini of `install`. Missing files give defaults (start
/// options) or, for settings.ini, larp's key table (`firststart`) with `game_available` false.
pub fn load_all(lang: &str, install: &Path) -> Result<AllSettings, String> {
    let start = stores::load_start(lang, install)?;
    let game_text = match read_game(&stores::store_path(install, Store::Settings)) {
        Ok((t, _)) => Some(t),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => None,
        Err(e) => return Err(file_err(lang, "err.read_file", Store::Settings.file_name(), e)),
    };
    // Before larp's first start (no sign that it ran, and no file of larp's own, which has
    // comments): larp's key table, over which the values of the launcher's file lie. A minimal
    // file larp kept is shown as before: its keys, and the table's defaults for the others.
    let ran = stores::larp_has_run(install);
    let minimal = game_text.as_deref().is_some_and(firststart::is_minimal);
    let defaults = !ran && (game_text.is_none() || minimal);
    let mut game = match &game_text {
        Some(t) if minimal => firststart::overlay(t),
        Some(t) => parse_game(t),
        None => firststart::known_game(),
    };
    let sizes = installed_sizes(install);
    apply_sizes(&mut game, &sizes);
    Ok(AllSettings {
        start,
        game_available: !defaults,
        first_start_only: if defaults { firststart::first_start_keys(&game) } else { Vec::new() },
        game_defaults: defaults,
        game,
        migrated: Vec::new(),
        migration_error: None,
        title_values: Default::default(),
        sizes,
    })
}

/// The new text of a Menu or Launcher store file, or None when nothing changes. Each change
/// must be a start option of that store, without a section.
fn prepare_start(lang: &str, store: Store, text: &str, changes: &[&Change]) -> Result<Option<String>, String> {
    for c in changes {
        let ours = stores::start_option(&c.key).is_some_and(|o| o.store == store);
        if !ours || !c.section.is_empty() {
            return Err(trf(lang, "err.unknown_option", &[("key", &c.key)]));
        }
        stores::validate_start(lang, &c.key, &c.value)?;
    }
    if changes.is_empty() {
        return Ok(None);
    }
    let new = ini::set_values(text, &to_tuples(changes));
    Ok((new != text).then_some(new))
}

/// Validates every change, then writes each store file that changes (a missing
/// menu_style.ini or launcher-options.ini is created, and before larp's first start a settings.ini
/// of just the changed keys, see `firststart`). Messages are in
/// `lang`. The app saves through `save_with` (with the keys settings.ini may get appended).
#[cfg(test)]
pub fn save(lang: &str, install: &Path, changes: &[Change]) -> Result<(), String> {
    save_with(lang, install, changes, &[])
}

/// `save`, where settings.ini may also get the keys of `added` (with their section and values)
/// that it lacks.
pub fn save_with(lang: &str, install: &Path, changes: &[Change], added: &[Setting]) -> Result<(), String> {
    if let Some(c) = changes.iter().find(|c| c.store == Store::Controls) {
        // controls.ini has its own editor (controls::save)
        return Err(trf(lang, "err.unknown_option", &[("key", &c.key)]));
    }
    let mut writes = Vec::new();
    for store in [Store::Settings, Store::Menu, Store::Launcher] {
        let mine: Vec<&Change> = changes.iter().filter(|c| c.store == store).collect();
        if mine.is_empty() {
            continue;
        }
        let path = stores::store_path(install, store);
        let file = store.file_name();
        let new = if store == Store::Settings {
            let existing = match read_game(&path) {
                Ok(t) => Some(t),
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => None,
                Err(e) => return Err(file_err(lang, "err.read_file", file, e)),
            };
            match existing {
                // larp's own file: its lines are edited in place; a file with a BOM keeps it
                Some((text, bom)) if !firststart::is_minimal(&text) => {
                    prepare_game_with(lang, &text, &mine, added, &installed_sizes(install))?
                        .map(|t| Some(if bom { format!("\u{feff}{t}") } else { t }))
                }
                // before larp's first start: the launcher's file of just the changed keys
                other => {
                    let text = other.as_ref().map_or("", |(t, _)| t.as_str());
                    let ran = stores::larp_has_run(install);
                    match firststart::prepare_sized(lang, text, other.is_some(), ran, &mine, &installed_sizes(install))? {
                        Outcome::Keep => None,
                        Outcome::Write(t) => Some(Some(t)),
                        Outcome::Remove => Some(None),
                    }
                }
            }
        } else {
            let text = read_or_empty(&path).map_err(|e| file_err(lang, "err.read_file", file, e))?;
            prepare_start(lang, store, &text, &mine)?.map(Some)
        };
        if let Some(t) = new {
            writes.push((path, file, t));
        }
    }
    for (path, file, text) in writes {
        let Some(text) = text else {
            // the launcher's file lost its last key: back to no file, as larp expects it
            std::fs::remove_file(&path).map_err(|e| file_err(lang, "err.write_file", file, e))?;
            continue;
        };
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir).map_err(|e| file_err(lang, "err.write_file", file, e))?;
        }
        // atomic and flushed: a crash or a full disk never leaves the file half written
        crate::durable::write_atomic(&path, text.as_bytes()).map_err(|e| file_err(lang, "err.write_file", file, e))?;
    }
    Ok(())
}

/// Menu store keys the launcher sets without offering a field for them, with their values
/// (larp-hle `settings/extra.rs` `STARTS`): `mfg_unlocker` is F10's "MFG Unlocker" start option
/// (`0`/`1`, `LARP_MFG_UNLOCKER`), turned on by the Mods card's MFG Unlocker install. larp takes
/// any other word, `on` too, as off.
const MENU_FLAGS: &[(&str, &[&str])] = &[("mfg_unlocker", &["0", "1"])];

/// Sets the menu_style.ini key `key` (one of `MENU_FLAGS`) to `value` with the same
/// line-preserving write as `save_with` (and F10): the other lines stay, a missing file is
/// created. Ok(true) when the file changed, Ok(false) when it already held that value.
pub fn set_menu_flag(lang: &str, install: &Path, key: &str, value: &str) -> Result<bool, String> {
    let known = MENU_FLAGS.iter().any(|(k, values)| *k == key && values.contains(&value));
    if !known {
        return Err(trf(lang, "err.unknown_option", &[("key", key)]));
    }
    let path = stores::store_path(install, Store::Menu);
    let file = Store::Menu.file_name();
    let text = read_or_empty(&path).map_err(|e| file_err(lang, "err.read_file", file, e))?;
    let new = ini::set_values(&text, &[(String::new(), key.to_string(), value.to_string())]);
    if new == text {
        return Ok(false);
    }
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).map_err(|e| file_err(lang, "err.write_file", file, e))?;
    }
    crate::durable::write_atomic(&path, new.as_bytes()).map_err(|e| file_err(lang, "err.write_file", file, e))?;
    Ok(true)
}

/// Launchers up to 0.5.1 turned a menu flag on with the word `on`, which larp reads as off
/// (issue #2). Writes `1` instead; a flag that is off, missing or already right stays as it is.
/// Called before larp starts. Ok(true) when the file changed.
pub fn repair_menu_flags(lang: &str, install: &Path) -> Result<bool, String> {
    let text = read_or_empty(&stores::store_path(install, Store::Menu))
        .map_err(|e| file_err(lang, "err.read_file", Store::Menu.file_name(), e))?;
    let parsed = ini::parse(&text);
    let mut changed = false;
    for (key, _) in MENU_FLAGS {
        // larp takes the last line of a key
        let value = parsed.iter().rev().find(|s| s.section.is_empty() && s.key == *key).map(|s| s.value.as_str());
        if value == Some("on") {
            changed |= set_menu_flag(lang, install, key, "1")?;
        }
    }
    Ok(changed)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::path::PathBuf;
    use stores::store_path;

    fn setting(key: &str, choices: &[&str], range: Option<(f64, f64)>) -> Setting {
        Setting {
            section: "picture".into(),
            key: key.into(),
            value: "default".into(),
            title: String::new(),
            help: String::new(),
            choices: choices.iter().map(|c| c.to_string()).collect(),
            range,
        }
    }

    fn change(store: Store, section: &str, key: &str, value: &str) -> Change {
        Change { store, section: section.into(), key: key.into(), value: value.into() }
    }

    fn gchange(section: &str, key: &str, value: &str) -> Change {
        change(Store::Settings, section, key, value)
    }

    fn menu(key: &str, value: &str) -> Change {
        change(Store::Menu, "", key, value)
    }

    fn launcher(key: &str, value: &str) -> Change {
        change(Store::Launcher, "", key, value)
    }

    #[test]
    fn game_choice() {
        let s = setting("reflex", &["default", "off", "on", "boost"], None);
        assert!(validate_game_value("de", &s, "boost").is_ok());
        assert!(validate_game_value("de", &s, "turbo").is_err());
        assert!(validate_game_value("de", &s, "").is_err());
    }

    #[test]
    fn game_range() {
        let s = setting("gamma", &["default"], Some((0.0, 30.0)));
        assert!(validate_game_value("de", &s, "default").is_ok());
        assert!(validate_game_value("de", &s, "0").is_ok());
        assert!(validate_game_value("de", &s, "30").is_ok());
        assert!(validate_game_value("de", &s, "15.5").is_err());
        assert!(validate_game_value("de", &s, "15.0").is_err());
        assert!(validate_game_value("de", &s, "1e1").is_err());
        assert!(validate_game_value("de", &s, "007").is_err());
        assert!(validate_game_value("de", &s, "05").is_err());
        assert!(validate_game_value("de", &s, "-0").is_err());
        assert!(validate_game_value("de", &s, "+5").is_err());
        let neg = setting("offset", &["default"], Some((-5.0, 5.0)));
        assert!(validate_game_value("de", &neg, "-5").is_ok());
        assert!(validate_game_value("de", &neg, "-05").is_err());
        assert!(validate_game_value("de", &s, "31").is_err());
        assert!(validate_game_value("de", &s, "-1").is_err());
        assert!(validate_game_value("de", &s, "abc").is_err());
        assert!(validate_game_value("de", &s, "NaN").is_err());
    }

    #[test]
    fn game_free_text() {
        let s = setting("language", &[], None);
        assert!(validate_game_value("de", &s, "de").is_ok());
        assert!(validate_game_value("de", &s, "").is_err());
        assert!(validate_game_value("de", &s, "  ").is_err());
    }

    #[test]
    fn game_rejects_newline() {
        let free = setting("language", &[], None);
        assert!(validate_game_value("de", &free, "de\nreflex = on").is_err());
        assert!(validate_game_value("de", &free, "de\r").is_err());
        let ranged = setting("gamma", &["default"], Some((0.0, 30.0)));
        assert!(validate_game_value("de", &ranged, "1\n").is_err());
    }

    const GAME: &str = "; c\r\nkeep = on\r\n[picture]\r\n; Reflex. x\r\n; Values: default, off, on, boost. y\r\nreflex = boost\r\n; Gamma. g\r\n; Values: default, 0 to 30. y\r\ngamma = default\r\n";

    #[test]
    fn prepare_game_changes_only_that_line() {
        let out = prepare_game("de", GAME, &[&gchange("picture", "reflex", "off")]).unwrap().unwrap();
        assert_eq!(out, GAME.replace("reflex = boost", "reflex = off"));
    }

    #[test]
    fn prepare_game_rejects_unknown_key_and_bad_value() {
        assert!(prepare_game("de", GAME, &[&gchange("picture", "nope", "1")]).is_err());
        assert!(prepare_game("de", GAME, &[&gchange("", "reflex", "off")]).is_err());
        assert!(prepare_game("de", GAME, &[&gchange("picture", "gamma", "99")]).is_err());
    }

    #[test]
    fn prepare_unchanged_is_none() {
        assert_eq!(prepare_game("de", GAME, &[&gchange("picture", "reflex", "boost")]).unwrap(), None);
        assert_eq!(prepare_game("de", GAME, &[]).unwrap(), None);
    }

    #[test]
    fn change_json_shape() {
        let c: Change = serde_json::from_str(r#"{"store":"menu","key":"controls","value":"pad"}"#).unwrap();
        assert_eq!(c, menu("controls", "pad"));
        let c: Change = serde_json::from_str(r#"{"store":"settings","section":"picture","key":"gamma","value":"3"}"#).unwrap();
        assert_eq!(c, gchange("picture", "gamma", "3"));
    }

    fn temp_larp(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("larp-launcher-settings-{}-{}", name, std::process::id()));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(d.join("data").join("7952987A")).unwrap();
        d
    }

    #[test]
    fn save_writes_each_store_and_keeps_rest() {
        let d = temp_larp("save");
        let lopts = "; mine\r\nhdr = off\r\n";
        fs::write(store_path(&d, Store::Launcher), lopts).unwrap();
        fs::write(store_path(&d, Store::Settings), GAME.replace("\r\n", "\n")).unwrap();
        save(
            "de",
            &d,
            &[launcher("hdr", "on"), launcher("pipeline_wait", "8"), gchange("picture", "gamma", "20"), menu("controls", "pad")],
        )
        .unwrap();
        assert_eq!(fs::read_to_string(store_path(&d, Store::Launcher)).unwrap(), "; mine\r\nhdr = on\r\npipeline_wait = 8\r\n");
        assert_eq!(
            fs::read_to_string(store_path(&d, Store::Settings)).unwrap(),
            GAME.replace("\r\n", "\n").replace("gamma = default", "gamma = 20")
        );
        assert_eq!(fs::read_to_string(store_path(&d, Store::Menu)).unwrap(), "controls = pad\n");
        let _ = fs::remove_dir_all(&d);
    }

    #[test]
    fn menu_style_unknown_key_kept() {
        let d = temp_larp("menukeep");
        fs::write(store_path(&d, Store::Menu), "console = series-x\nstyle = classic\n").unwrap();
        save("de", &d, &[menu("console", "series-s"), menu("prompts", "playstation")]).unwrap();
        assert_eq!(
            fs::read_to_string(store_path(&d, Store::Menu)).unwrap(),
            "console = series-s\nstyle = classic\nprompts = playstation\n"
        );
        let _ = fs::remove_dir_all(&d);
    }

    #[test]
    fn menu_style_missing_created_on_save() {
        let d = temp_larp("menunew");
        // loading never creates it
        load_all("de", &d).unwrap();
        assert!(!store_path(&d, Store::Menu).exists());
        // also without the title's data folder (before larp's first start)
        fs::remove_dir_all(d.join("data")).unwrap();
        save("de", &d, &[menu("display_mode", "borderless")]).unwrap();
        assert_eq!(fs::read_to_string(store_path(&d, Store::Menu)).unwrap(), "display_mode = borderless\n");
        let _ = fs::remove_dir_all(&d);
    }

    #[test]
    fn menu_flag_mfg_unlocker() {
        let d = temp_larp("menuflag");
        let p = store_path(&d, Store::Menu);
        // a missing file (and data folder) is created with just the key
        fs::remove_dir_all(d.join("data")).unwrap();
        assert!(set_menu_flag("de", &d, "mfg_unlocker", "1").unwrap());
        assert_eq!(fs::read_to_string(&p).unwrap(), "mfg_unlocker = 1\n");
        // the other lines stay; set again: nothing changes
        fs::write(&p, "console = series-s\r\nmfg_unlocker = 0\r\nstyle = classic\r\n").unwrap();
        assert!(set_menu_flag("de", &d, "mfg_unlocker", "1").unwrap());
        assert_eq!(fs::read_to_string(&p).unwrap(), "console = series-s\r\nmfg_unlocker = 1\r\nstyle = classic\r\n");
        assert!(!set_menu_flag("de", &d, "mfg_unlocker", "1").unwrap());
        // only known keys and values
        assert!(set_menu_flag("de", &d, "console", "series-x").is_err());
        assert!(set_menu_flag("de", &d, "mfg_unlocker", "on").is_err());
        assert!(set_menu_flag("de", &d, "mfg_unlocker", "1\nconsole = series-x").is_err());
        let _ = fs::remove_dir_all(&d);
    }

    #[test]
    fn a_menu_flag_written_as_on_becomes_1() {
        let d = temp_larp("menuflagfix");
        let p = store_path(&d, Store::Menu);
        fs::create_dir_all(p.parent().unwrap()).unwrap();
        let _ = fs::remove_file(&p);
        assert!(!repair_menu_flags("de", &d).unwrap());
        assert!(!p.exists());
        fs::write(&p, "console = series-s\r\nmfg_unlocker = on\r\nstyle = classic\r\n").unwrap();
        assert!(repair_menu_flags("de", &d).unwrap());
        assert_eq!(fs::read_to_string(&p).unwrap(), "console = series-s\r\nmfg_unlocker = 1\r\nstyle = classic\r\n");
        for text in ["mfg_unlocker = 1\n", "mfg_unlocker = 0\n", "mfg_unlocker = off\n", "console = series-x\n", "; mfg_unlocker = on\n"] {
            fs::write(&p, text).unwrap();
            assert!(!repair_menu_flags("de", &d).unwrap(), "{text}");
            assert_eq!(fs::read_to_string(&p).unwrap(), text);
        }
        let _ = fs::remove_dir_all(&d);
    }

    #[test]
    fn save_rejects_all_when_one_is_bad() {
        let d = temp_larp("reject");
        let lopts = "hdr = off\r\n";
        fs::write(store_path(&d, Store::Launcher), lopts).unwrap();
        fs::write(store_path(&d, Store::Settings), GAME).unwrap();
        for bad in [
            gchange("picture", "reflex", "turbo"),
            menu("controls", "mouse"),
            // a key of another store, a section outside settings.ini, a store not edited yet
            menu("hdr", "on"),
            launcher("controls", "pad"),
            change(Store::Launcher, "x", "hdr", "on"),
            change(Store::Controls, "", "invert_y", "1"),
        ] {
            let r = save("de", &d, &[launcher("hdr", "on"), menu("controls", "pad"), bad.clone()]);
            assert!(r.is_err(), "{bad:?}");
            assert_eq!(fs::read_to_string(store_path(&d, Store::Launcher)).unwrap(), lopts);
            assert_eq!(fs::read_to_string(store_path(&d, Store::Settings)).unwrap(), GAME);
            assert!(!store_path(&d, Store::Menu).exists());
        }
        let _ = fs::remove_dir_all(&d);
    }

    /// Before larp's first start: the page lists larp's keys at their defaults, a save creates
    /// settings.ini with just the changed keys, and the launcher's own parser reads them back.
    #[test]
    fn before_first_start_known_keys_are_listed_and_saved() {
        let d = temp_larp("firststart");
        let path = store_path(&d, Store::Settings);
        let all = load_all("de", &d).unwrap();
        assert!(!all.game_available && all.game_defaults);
        assert_eq!(all.game.len(), 105);
        assert!(all.game.iter().all(|s| s.value == "default"));
        let reflex = all.game.iter().find(|s| s.key == "reflex").unwrap();
        assert_eq!((reflex.section.as_str(), reflex.choices.len()), ("picture", 4));
        assert_eq!(all.first_start_only, ["layer|pipeline_cache_dir"]);
        assert!(!path.exists(), "loading creates nothing");

        save("de", &d, &[gchange("picture", "reflex", "on")]).unwrap();
        assert_eq!(fs::read_to_string(&path).unwrap(), "[picture]\nreflex = on\n");
        // the launcher's parser (larp's own key = value reading) gets the value
        let parsed = parse_game(&fs::read_to_string(&path).unwrap());
        assert_eq!(parsed.len(), 1);
        assert_eq!((parsed[0].section.as_str(), parsed[0].key.as_str(), parsed[0].value.as_str()), ("picture", "reflex", "on"));

        // the page still lists every key, now with that value, and still waits for the first start
        let all = load_all("de", &d).unwrap();
        assert!(!all.game_available && all.game_defaults);
        assert_eq!(all.game.len(), 105);
        assert_eq!(all.game.iter().filter(|s| s.value != "default").count(), 1);
        assert_eq!(all.game.iter().find(|s| s.key == "reflex").unwrap().value, "on");

        // more keys, in larp's section order
        save("de", &d, &[gchange("layer", "keep_graphics_pipelines", "on"), gchange("picture", "frame_rate", "60")]).unwrap();
        assert_eq!(
            fs::read_to_string(&path).unwrap(),
            "[picture]\nframe_rate = 60\nreflex = on\n\n[layer]\nkeep_graphics_pipelines = on\n"
        );
        // reset: the keys leave the file, and the file when none is left
        save("de", &d, &[gchange("picture", "frame_rate", "default"), gchange("layer", "keep_graphics_pipelines", "default")]).unwrap();
        assert_eq!(fs::read_to_string(&path).unwrap(), "[picture]\nreflex = on\n");
        save("de", &d, &[gchange("picture", "reflex", "default")]).unwrap();
        assert!(!path.exists());
        // a save of only defaults creates nothing
        save("de", &d, &[gchange("picture", "reflex", "default")]).unwrap();
        assert!(!path.exists());
        let _ = fs::remove_dir_all(&d);
    }

    /// The first-start mode ends when larp has run, though it kept the launcher's file: the page
    /// is in normal mode again (no banner state, nothing locked, every table key listed).
    #[test]
    fn a_kept_minimal_file_is_normal_once_larp_has_run() {
        let d = temp_larp("ran");
        let path = store_path(&d, Store::Settings);
        save("de", &d, &[gchange("picture", "reflex", "on")]).unwrap();
        let before = load_all("de", &d).unwrap();
        assert!(before.game_defaults && !before.game_available);
        assert_eq!(before.first_start_only, ["layer|pipeline_cache_dir"]);

        // larp ran and left its own entries; the file stays as the launcher made it
        fs::write(d.join("data").join("7952987A").join("crashes.log"), "x").unwrap();
        let after = load_all("de", &d).unwrap();
        assert!(after.game_available && !after.game_defaults);
        assert!(after.first_start_only.is_empty());
        assert_eq!(after.game.len(), 105);
        assert_eq!(after.game.iter().find(|s| s.key == "reflex").unwrap().value, "on");
        assert_eq!(fs::read_to_string(&path).unwrap(), "[picture]\nreflex = on\n");
        // the folder key takes a path now
        save("de", &d, &[gchange("layer", "pipeline_cache_dir", "D:/cache")]).unwrap();
        assert_eq!(fs::read_to_string(&path).unwrap(), "[picture]\nreflex = on\n\n[layer]\npipeline_cache_dir = D:/cache\n");
        let _ = fs::remove_dir_all(&d);
    }

    #[test]
    fn before_first_start_refuses_what_needs_the_first_start() {
        let d = temp_larp("firstonly");
        let path = store_path(&d, Store::Settings);
        let e = save("en", &d, &[gchange("picture", "reflex", "on"), gchange("layer", "pipeline_cache_dir", "D:/x")]).unwrap_err();
        assert!(e.contains("pipeline_cache_dir"), "{e}");
        for bad in [gchange("picture", "nope", "1"), gchange("picture", "reflex", "turbo"), gchange("", "reflex", "on")] {
            assert!(save("en", &d, &[gchange("picture", "gamma", "3"), bad]).is_err());
        }
        assert!(!path.exists(), "nothing is written when one change is refused");
        // even in a file the launcher made
        fs::write(&path, "[picture]\ngamma = 3\n").unwrap();
        assert!(save("en", &d, &[gchange("layer", "pipeline_cache_dir", "x")]).is_err());
        assert_eq!(fs::read_to_string(&path).unwrap(), "[picture]\ngamma = 3\n");
        let _ = fs::remove_dir_all(&d);
    }

    /// larp's own file (with its comments) is never taken for the launcher's: edited in place.
    #[test]
    fn larps_file_is_edited_in_place_not_regenerated() {
        let d = temp_larp("larpsfile");
        let path = store_path(&d, Store::Settings);
        fs::write(&path, GAME).unwrap();
        let all = load_all("de", &d).unwrap();
        assert!(all.game_available && !all.game_defaults && all.first_start_only.is_empty());
        assert_eq!(all.game.len(), 3);
        save("de", &d, &[gchange("picture", "reflex", "default")]).unwrap();
        assert_eq!(fs::read_to_string(&path).unwrap(), GAME.replace("reflex = boost", "reflex = default"));
        let _ = fs::remove_dir_all(&d);
    }

    #[test]
    fn save_without_changes_does_not_rewrite() {
        let d = temp_larp("nochange");
        fs::write(store_path(&d, Store::Launcher), "hdr = on\r\n").unwrap();
        fs::write(store_path(&d, Store::Settings), GAME).unwrap();
        fs::write(store_path(&d, Store::Menu), "controls = pad\n").unwrap();
        let mtime = |s| fs::metadata(store_path(&d, s)).unwrap().modified().unwrap();
        let before = [mtime(Store::Launcher), mtime(Store::Settings), mtime(Store::Menu)];
        std::thread::sleep(std::time::Duration::from_millis(20));
        save("de", &d, &[launcher("hdr", "on"), gchange("picture", "reflex", "boost"), menu("controls", "pad")]).unwrap();
        assert_eq!([mtime(Store::Launcher), mtime(Store::Settings), mtime(Store::Menu)], before);
        save("de", &d, &[]).unwrap();
        assert!(!store_path(&d, Store::Controls).exists());
        let _ = fs::remove_dir_all(&d);
    }

    #[test]
    fn load_without_settings_ini() {
        let d = temp_larp("load");
        let all = load_all("de", &d).unwrap();
        assert!(!all.game_available);
        assert!(all.game_defaults);
        assert!(all.migrated.is_empty());
        assert_eq!(all.migration_error, None);
        let v = |k: &str| all.start.iter().find(|s| s.setting.key == k).unwrap().setting.value.clone();
        assert_eq!(v("console"), "series-x");
        assert_eq!(v("hdr"), "off");
        fs::write(store_path(&d, Store::Settings), GAME).unwrap();
        let all = load_all("de", &d).unwrap();
        assert!(all.game_available);
        assert_eq!(all.game.len(), 3);
        let json = serde_json::to_value(&all).unwrap();
        assert!(json.get("options").is_none());
        assert_eq!(json["game_available"], true);
        assert_eq!(json["start"][0]["store"], "menu");
        let _ = fs::remove_dir_all(&d);
    }

    #[test]
    fn game_messages_follow_language() {
        let s = setting("gamma", &["default"], Some((0.0, 30.0)));
        assert_eq!(validate_game_value("de", &s, "99").unwrap_err(), "gamma: „99“ ist ungültig (default, ganze Zahl von 0 bis 30)");
        assert_eq!(validate_game_value("en", &s, "99").unwrap_err(), "gamma: “99” is invalid (default, whole number from 0 to 30)");
        let r = setting("reflex", &["off", "on"], None);
        assert_eq!(validate_game_value("fr", &r, "x").unwrap_err(), "reflex : « x » n’est pas valide (autorisé : off, on)");
        assert_eq!(
            prepare_game("pt-BR", GAME, &[&gchange("picture", "nope", "1")]).unwrap_err(),
            "Configuração do jogo desconhecida: nope"
        );
    }

    /// The user's settings.ini lists resolution without values: the launcher offers larp's
    /// sizes (the v1 options.ini rule) and refuses anything else on save.
    #[test]
    fn resolution_without_values_gets_larps_sizes() {
        for c in resolution_choices() {
            crate::options::validate_option("en", "resolution", &c).unwrap();
        }
        let real = include_str!("../tests/fixtures/settings-v1.2.3.ini");
        let d = temp_larp("resolution");
        let path = store_path(&d, Store::Settings);
        fs::write(&path, real).unwrap();
        let all = load_all("en", &d).unwrap();
        let res = all.game.iter().find(|s| s.key == "resolution").unwrap();
        assert_eq!((res.section.as_str(), res.value.as_str()), ("picture", "default"));
        assert_eq!(res.choices, BASE_SIZES);
        for bad in ["5120×1440", "1024x768", "5120x1440 "] {
            assert!(save("en", &d, &[gchange("picture", "resolution", bad)]).is_err(), "{bad}");
            assert_eq!(fs::read_to_string(&path).unwrap(), real);
        }
        save("en", &d, &[gchange("picture", "resolution", "5120x1440")]).unwrap();
        assert_eq!(fs::read_to_string(&path).unwrap(), real.replace("resolution = default", "resolution = 5120x1440"));

        // a value outside the list shows and is kept: still a choice, saved back unchanged,
        // and the file is not touched by a save of another key
        let odd = real.replace("resolution = default", "resolution = 1024x768");
        fs::write(&path, &odd).unwrap();
        let all = load_all("en", &d).unwrap();
        let res = all.game.iter().find(|s| s.key == "resolution").unwrap();
        assert_eq!(res.value, "1024x768");
        assert_eq!(res.choices.last().map(String::as_str), Some("1024x768"));
        save("en", &d, &[gchange("picture", "resolution", "1024x768"), gchange("picture", "reflex", "on")]).unwrap();
        assert_eq!(fs::read_to_string(&path).unwrap(), odd.replace("reflex = boost", "reflex = on"));
        // larp's own file lists its values (the same sizes): left as they are
        let default = parse_game(include_str!("../tests/fixtures/settings-v1.2.3-default.ini"));
        let res = default.iter().find(|s| s.key == "resolution").unwrap();
        assert_eq!(res.choices[1], "3840x2160", "the file's own order");
        let mut own = res.choices.clone();
        own.sort();
        let mut ours = base_sizes();
        ours.sort();
        assert_eq!(own, ours);
        let _ = fs::remove_dir_all(&d);
    }

    /// settings.ini with a UTF-8 BOM: its first key is read, a save keeps the BOM, and a save
    /// that changes nothing leaves the file byte-identical.
    #[test]
    fn settings_ini_with_bom() {
        let d = temp_larp("bom");
        let path = store_path(&d, Store::Settings);
        let text = "\u{feff}keep_graphics_pipelines = on\n[picture]\n; Values: default, off, on, boost. y\nreflex = boost\n";
        fs::write(&path, text).unwrap();
        let all = load_all("en", &d).unwrap();
        let k = all.game.iter().find(|s| s.key == "keep_graphics_pipelines").expect("first key behind the BOM");
        assert_eq!((k.section.as_str(), k.value.as_str()), ("", "on"));
        let mtime = || fs::metadata(&path).unwrap().modified().unwrap();
        let before = mtime();
        std::thread::sleep(std::time::Duration::from_millis(20));
        save("en", &d, &[gchange("picture", "reflex", "boost"), gchange("", "keep_graphics_pipelines", "on")]).unwrap();
        assert_eq!(fs::read(&path).unwrap(), text.as_bytes());
        assert_eq!(mtime(), before);
        save("en", &d, &[gchange("", "keep_graphics_pipelines", "off")]).unwrap();
        assert_eq!(fs::read_to_string(&path).unwrap(), text.replace("pipelines = on", "pipelines = off"));
        // without a BOM none is added
        fs::write(&path, &text['\u{feff}'.len_utf8()..]).unwrap();
        save("en", &d, &[gchange("picture", "reflex", "on")]).unwrap();
        assert!(fs::read_to_string(&path).unwrap().starts_with("keep_graphics_pipelines = on\n"));
        let _ = fs::remove_dir_all(&d);
    }

    /// hud_placement as the options.ini migration appends it (no `Values:` line) and a
    /// keep_graphics_pipelines line without one get larp's values; other keys stay free text.
    #[test]
    fn appended_keys_without_values_get_theirs() {
        let text = "keep_graphics_pipelines = on\n[picture]\nresolution = 5120x1440\nlanguage = de\nhud_placement = centered\n";
        let game = parse_game(text);
        let get = |k: &str| game.iter().find(|s| s.key == k).unwrap().choices.clone();
        assert_eq!(get("hud_placement"), ["default", "centered", "screen edges"]);
        assert_eq!(get("keep_graphics_pipelines"), ["default", "off", "on"]);
        assert_eq!(get("resolution"), BASE_SIZES);
        assert!(get("language").is_empty());
        let d = temp_larp("hudvalues");
        let path = store_path(&d, Store::Settings);
        fs::write(&path, text).unwrap();
        assert!(save("en", &d, &[gchange("picture", "hud_placement", "left")]).is_err());
        save("en", &d, &[gchange("picture", "hud_placement", "screen edges")]).unwrap();
        assert_eq!(fs::read_to_string(&path).unwrap(), text.replace("= centered", "= screen edges"));
        let _ = fs::remove_dir_all(&d);
    }
}
