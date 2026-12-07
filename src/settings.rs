//! Loading and saving both ini files: validation of every change, then a line-preserving
//! write of only the files that change.

use crate::i18n::trf;
use crate::ini::{self, Setting};
use crate::options;
use serde::{Deserialize, Serialize};
use std::io;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Change {
    #[serde(default)]
    pub section: String,
    pub key: String,
    pub value: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct AllSettings {
    pub options: Vec<Setting>,
    pub game: Vec<Setting>,
}

pub fn options_path(larp_dir: &Path) -> PathBuf {
    larp_dir.join("options.ini")
}

pub fn game_path(larp_dir: &Path) -> PathBuf {
    larp_dir.join("data").join("7952987A").join("settings.ini")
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

fn read_or_empty(path: &Path) -> io::Result<String> {
    match std::fs::read_to_string(path) {
        Ok(t) => Ok(t),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(String::new()),
        Err(e) => Err(e),
    }
}

fn to_tuples(changes: &[Change], section_of: impl Fn(&Change) -> String) -> Vec<(String, String, String)> {
    changes
        .iter()
        .map(|c| (section_of(c), c.key.clone(), c.value.clone()))
        .collect()
}

/// The new options.ini text, or None when nothing changes. Every change is validated first.
pub fn prepare_options(lang: &str, text: &str, changes: &[Change]) -> Result<Option<String>, String> {
    for c in changes {
        options::validate_option(lang, &c.key, &c.value)?;
    }
    if changes.is_empty() {
        return Ok(None);
    }
    let new = ini::set_values(text, &to_tuples(changes, |_| String::new()));
    Ok((new != text).then_some(new))
}

/// The new settings.ini text, or None when nothing changes. Only keys the file has are taken.
pub fn prepare_game(lang: &str, text: &str, changes: &[Change]) -> Result<Option<String>, String> {
    let current = ini::parse(text);
    for c in changes {
        let s = current
            .iter()
            .find(|s| s.section == c.section && s.key == c.key)
            .ok_or_else(|| trf(lang, "err.unknown_game_setting", &[("key", &c.key)]))?;
        validate_game_value(lang, s, &c.value)?;
    }
    if changes.is_empty() {
        return Ok(None);
    }
    let new = ini::set_values(text, &to_tuples(changes, |c| c.section.clone()));
    Ok((new != text).then_some(new))
}

/// Reads both files of `larp_dir`. A missing options.ini gives launch.ps1's defaults, a
/// missing settings.ini no game settings.
pub fn load(lang: &str, larp_dir: &Path) -> Result<AllSettings, String> {
    let opt = read_or_empty(&options_path(larp_dir))
        .map_err(|e| file_err(lang, "err.read_file", "options.ini", e))?;
    let game = read_or_empty(&game_path(larp_dir))
        .map_err(|e| file_err(lang, "err.read_file", "settings.ini", e))?;
    Ok(AllSettings {
        options: options::load_options(&opt),
        game: ini::parse(&game),
    })
}

/// `key`'s message (read or write error) for `file`.
fn file_err(lang: &str, key: &str, file: &str, e: io::Error) -> String {
    trf(lang, key, &[("file", file), ("e", &e.to_string())])
}

/// Validates every change of both files, then writes the files that change. Messages are
/// in `lang`.
pub fn save(
    lang: &str,
    larp_dir: &Path,
    options_changes: &[Change],
    game_changes: &[Change],
) -> Result<(), String> {
    let opt_path = options_path(larp_dir);
    let game_path = game_path(larp_dir);
    let opt_text = read_or_empty(&opt_path)
        .map_err(|e| file_err(lang, "err.read_file", "options.ini", e))?;
    let new_opt = prepare_options(lang, &opt_text, options_changes)?;
    let new_game = if game_changes.is_empty() {
        None
    } else {
        let text = std::fs::read_to_string(&game_path)
            .map_err(|e| file_err(lang, "err.read_file", "settings.ini", e))?;
        prepare_game(lang, &text, game_changes)?
    };
    if let Some(t) = new_opt {
        std::fs::write(&opt_path, t)
            .map_err(|e| file_err(lang, "err.write_file", "options.ini", e))?;
    }
    if let Some(t) = new_game {
        std::fs::write(&game_path, t)
            .map_err(|e| file_err(lang, "err.write_file", "settings.ini", e))?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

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

    fn change(section: &str, key: &str, value: &str) -> Change {
        Change { section: section.into(), key: key.into(), value: value.into() }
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
        let out = prepare_game("de", GAME, &[change("picture", "reflex", "off")]).unwrap().unwrap();
        assert_eq!(out, GAME.replace("reflex = boost", "reflex = off"));
    }

    #[test]
    fn prepare_game_rejects_unknown_key_and_bad_value() {
        assert!(prepare_game("de", GAME, &[change("picture", "nope", "1")]).is_err());
        assert!(prepare_game("de", GAME, &[change("", "reflex", "off")]).is_err());
        assert!(prepare_game("de", GAME, &[change("picture", "gamma", "99")]).is_err());
    }

    #[test]
    fn prepare_unchanged_is_none() {
        assert_eq!(prepare_game("de", GAME, &[change("picture", "reflex", "boost")]).unwrap(), None);
        assert_eq!(prepare_game("de", GAME, &[]).unwrap(), None);
        assert_eq!(prepare_options("de", "hdr = on\n", &[change("", "hdr", "on")]).unwrap(), None);
    }

    #[test]
    fn prepare_options_validates_and_appends() {
        assert!(prepare_options("de", "hdr = on\n", &[change("", "frame_rate", "45")]).is_err());
        let out = prepare_options("de", "hdr = on\r\n", &[change("", "pipeline_wait", "8")]).unwrap().unwrap();
        assert_eq!(out, "hdr = on\r\npipeline_wait = 8\r\n");
    }

    fn temp_larp(name: &str) -> PathBuf {
        let d = std::env::temp_dir()
            .join(format!("larp-launcher-settings-{}-{}", name, std::process::id()));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(d.join("data").join("7952987A")).unwrap();
        d
    }

    #[test]
    fn save_writes_temp_copies_and_keeps_rest() {
        let d = temp_larp("save");
        let opts = "; head\r\nframe_rate = 60\r\nhud_placement = centered\r\nhdr = on\r\n";
        fs::write(options_path(&d), opts).unwrap();
        fs::write(game_path(&d), GAME.replace("\r\n", "\n")).unwrap();
        save(
            "de",
            &d,
            &[change("", "hud_placement", "screen edges")],
            &[change("picture", "gamma", "20")],
        )
        .unwrap();
        assert_eq!(
            fs::read_to_string(options_path(&d)).unwrap(),
            opts.replace("centered", "screen edges")
        );
        assert_eq!(
            fs::read_to_string(game_path(&d)).unwrap(),
            GAME.replace("\r\n", "\n").replace("gamma = default", "gamma = 20")
        );
        let _ = fs::remove_dir_all(&d);
    }

    #[test]
    fn save_rejects_all_when_one_is_bad() {
        let d = temp_larp("reject");
        let opts = "hud_placement = centered\r\n";
        fs::write(options_path(&d), opts).unwrap();
        fs::write(game_path(&d), GAME).unwrap();
        let r = save(
            "de",
            &d,
            &[change("", "hud_placement", "screen edges")],
            &[change("picture", "reflex", "turbo")],
        );
        assert!(r.is_err());
        assert_eq!(fs::read_to_string(options_path(&d)).unwrap(), opts);
        assert_eq!(fs::read_to_string(game_path(&d)).unwrap(), GAME);
        let _ = fs::remove_dir_all(&d);
    }

    #[test]
    fn save_without_changes_does_not_rewrite() {
        let d = temp_larp("nochange");
        fs::write(options_path(&d), "hdr = on\r\n").unwrap();
        fs::write(game_path(&d), GAME).unwrap();
        let before = fs::metadata(options_path(&d)).unwrap().modified().unwrap();
        std::thread::sleep(std::time::Duration::from_millis(20));
        save("de", &d, &[change("", "hdr", "on")], &[change("picture", "reflex", "boost")]).unwrap();
        assert_eq!(fs::metadata(options_path(&d)).unwrap().modified().unwrap(), before);
        let _ = fs::remove_dir_all(&d);
    }

    /// Against temp copies of the real install (read only); run with `cargo test -- --ignored`.
    #[test]
    #[ignore]
    fn real_files_copy_radar_change() {
        let real = crate::paths::default_larp_dir();
        let d = temp_larp("real");
        fs::copy(options_path(&real), options_path(&d)).unwrap();
        fs::copy(game_path(&real), game_path(&d)).unwrap();
        let all = load("de", &d).unwrap();
        // every value the files hold now passes validation
        for s in &all.options {
            options::validate_option("de", &s.key, &s.value).unwrap();
        }
        for s in &all.game {
            validate_game_value("de", s, &s.value).unwrap();
        }
        let hud = &all.options.iter().find(|s| s.key == "hud_placement").unwrap().value;
        let new = if hud == "centered" { "screen edges" } else { "centered" };
        let before = fs::read_to_string(options_path(&d)).unwrap();
        save("de", &d, &[change("", "hud_placement", new)], &[]).unwrap();
        let after = fs::read_to_string(options_path(&d)).unwrap();
        let diff: Vec<_> = before.lines().zip(after.lines()).filter(|(a, b)| a != b).collect();
        assert_eq!(diff.len(), 1, "{diff:?}");
        assert_eq!(before.lines().count(), after.lines().count());
        assert_eq!(before.contains("\r\n"), after.contains("\r\n"));
        println!("{} -> {}", diff[0].0, diff[0].1);
        let _ = fs::remove_dir_all(&d);
    }

    #[test]
    fn load_missing_files_gives_defaults() {
        let d = temp_larp("load");
        let all = load("de", &d).unwrap();
        assert!(all.game.is_empty());
        assert_eq!(all.options.iter().find(|s| s.key == "frame_rate").unwrap().value, "60");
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
            prepare_game("pt-BR", GAME, &[change("picture", "nope", "1")]).unwrap_err(),
            "Configuração do jogo desconhecida: nope"
        );
    }
}
