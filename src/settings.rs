//! Loading and saving every store the launcher edits: validation of every change first,
//! then a line-preserving write of only the files that change.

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
    /// settings.ini's keys; empty while it does not exist.
    pub game: Vec<Setting>,
    /// Whether settings.ini exists (larp writes it at its first start).
    pub game_available: bool,
    /// Keys the options.ini migration moved since the launcher started (for a note in the UI).
    pub migrated: Vec<String>,
    /// Why the last options.ini migration failed (English, from `stores::migrate_options`);
    /// None after a run that did not fail. It is retried at every load and start.
    pub migration_error: Option<String>,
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
        let integer = value == "0"
            || (!digits.is_empty()
                && digits.bytes().all(|b| b.is_ascii_digit())
                && !digits.starts_with('0'));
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
    Err(trf(
        lang,
        "err.invalid_allowed",
        &[("key", &s.key), ("value", value), ("allowed", &s.choices.join(", "))],
    ))
}

/// The (section, key, value) triples of `changes` for `ini::set_values`.
fn to_tuples(changes: &[&Change]) -> Vec<(String, String, String)> {
    changes
        .iter()
        .map(|c| (c.section.clone(), c.key.clone(), c.value.clone()))
        .collect()
}

/// The new settings.ini text, or None when nothing changes. Only keys the file has are taken.
#[cfg(test)]
fn prepare_game(lang: &str, text: &str, changes: &[&Change]) -> Result<Option<String>, String> {
    prepare_game_with(lang, text, changes, &[])
}

/// The new settings.ini text, or None when nothing changes. Only keys the file has are taken,
/// and the keys of `added` (validated by their values) when the file lacks them; set_values
/// appends those to their section.
fn prepare_game_with(lang: &str, text: &str, changes: &[&Change], added: &[Setting]) -> Result<Option<String>, String> {
    let current = ini::parse(text);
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
/// options) or no game settings with `game_available` false.
pub fn load_all(lang: &str, install: &Path) -> Result<AllSettings, String> {
    let start = stores::load_start(lang, install)?;
    let game_text = match std::fs::read_to_string(stores::store_path(install, Store::Settings)) {
        Ok(t) => Some(t),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => None,
        Err(e) => return Err(file_err(lang, "err.read_file", Store::Settings.file_name(), e)),
    };
    Ok(AllSettings {
        start,
        game_available: game_text.is_some(),
        game: game_text.map(|t| ini::parse(&t)).unwrap_or_default(),
        migrated: Vec::new(),
        migration_error: None,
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
/// menu_style.ini or launcher-options.ini is created; settings.ini never is). Messages are in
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
            let text = match std::fs::read_to_string(&path) {
                Ok(t) => t,
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                    return Err(trf(lang, "err.game_settings_missing", &[]));
                }
                Err(e) => return Err(file_err(lang, "err.read_file", file, e)),
            };
            prepare_game_with(lang, &text, &mine, added)?
        } else {
            let text = read_or_empty(&path).map_err(|e| file_err(lang, "err.read_file", file, e))?;
            prepare_start(lang, store, &text, &mine)?
        };
        if let Some(t) = new {
            writes.push((path, file, t));
        }
    }
    for (path, file, text) in writes {
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir).map_err(|e| file_err(lang, "err.write_file", file, e))?;
        }
        std::fs::write(&path, text).map_err(|e| file_err(lang, "err.write_file", file, e))?;
    }
    Ok(())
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
        let c: Change =
            serde_json::from_str(r#"{"store":"menu","key":"controls","value":"pad"}"#).unwrap();
        assert_eq!(c, menu("controls", "pad"));
        let c: Change = serde_json::from_str(
            r#"{"store":"settings","section":"picture","key":"gamma","value":"3"}"#,
        )
        .unwrap();
        assert_eq!(c, gchange("picture", "gamma", "3"));
    }

    fn temp_larp(name: &str) -> PathBuf {
        let d = std::env::temp_dir()
            .join(format!("larp-launcher-settings-{}-{}", name, std::process::id()));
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
            &[
                launcher("hdr", "on"),
                launcher("pipeline_wait", "8"),
                gchange("picture", "gamma", "20"),
                menu("controls", "pad"),
            ],
        )
        .unwrap();
        assert_eq!(
            fs::read_to_string(store_path(&d, Store::Launcher)).unwrap(),
            "; mine\r\nhdr = on\r\npipeline_wait = 8\r\n"
        );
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

    #[test]
    fn save_settings_without_settings_ini_fails() {
        let d = temp_larp("nogame");
        let e = save("en", &d, &[gchange("picture", "gamma", "3")]).unwrap_err();
        assert!(e.contains("settings.ini"), "{e}");
        assert!(!store_path(&d, Store::Settings).exists());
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
        save(
            "de",
            &d,
            &[launcher("hdr", "on"), gchange("picture", "reflex", "boost"), menu("controls", "pad")],
        )
        .unwrap();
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
        assert!(all.game.is_empty());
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
        assert_eq!(
            validate_game_value("de", &s, "99").unwrap_err(),
            "gamma: „99“ ist ungültig (default, ganze Zahl von 0 bis 30)"
        );
        assert_eq!(
            validate_game_value("en", &s, "99").unwrap_err(),
            "gamma: “99” is invalid (default, whole number from 0 to 30)"
        );
        let r = setting("reflex", &["off", "on"], None);
        assert_eq!(
            validate_game_value("fr", &r, "x").unwrap_err(),
            "reflex : « x » n’est pas valide (autorisé : off, on)"
        );
        assert_eq!(
            prepare_game("pt-BR", GAME, &[&gchange("picture", "nope", "1")]).unwrap_err(),
            "Configuração do jogo desconhecida: nope"
        );
    }
}
