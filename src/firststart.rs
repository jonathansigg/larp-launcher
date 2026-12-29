//! Game settings before larp's first start. larp writes settings.ini (its `default_text`) only
//! when the file is missing and uses an existing file as it is: a key it lacks stays at its
//! default. So the launcher can show larp's key table (the v1.2.3 default file, embedded) at
//! once, and a save before the first start creates a file that holds just the changed keys
//! (`prepare`). larp keeps that file, so everything else stays at the defaults.
//!
//! A file the launcher made this way has no comment lines (`is_minimal`), which is how it is
//! told from larp's own file: it is shown over the key table, and a reset to `default` removes
//! the key again (the file itself when nothing is left).

use crate::gamekeys::Change;
use crate::i18n::trf;
use crate::ini::{self, Setting};

/// larp v1.2.3's settings.ini as it writes it when there is none (also the parser's fixture).
const DEFAULT_TEXT: &str = include_str!("../tests/fixtures/settings-v1.2.3-default.ini");

/// Keys whose value is not one of a closed list (so the launcher cannot offer or check it
/// before larp ran): `pipeline_cache_dir` lists "a folder's path" as its only non-default value.
const FIRST_START_ONLY: &[(&str, &str)] = &[("layer", "pipeline_cache_dir")];

/// larp's settings.ini keys with their default values, sections and value lists.
pub fn known_game() -> Vec<Setting> {
    crate::gamekeys::parse_game(DEFAULT_TEXT)
}

/// Whether `s` is editable only once larp has written settings.ini: the listed keys, and any
/// key without a list of values or a range.
pub fn needs_first_start(s: &Setting) -> bool {
    FIRST_START_ONLY.iter().any(|(sec, k)| *sec == s.section && *k == s.key) || (s.choices.is_empty() && s.range.is_none())
}

/// `"section|key"` of the keys of `game` that need larp's first start (as the UI's field ids).
pub fn first_start_keys(game: &[Setting]) -> Vec<String> {
    game.iter().filter(|s| needs_first_start(s)).map(|s| format!("{}|{}", s.section, s.key)).collect()
}

/// Whether `text` is a file of the launcher's kind: only section headers and `key = value`
/// lines in sections (no key outside one), no comments. An empty file counts. Any other file, an
/// older or hand-written one too, is edited line by line as before.
pub fn is_minimal(text: &str) -> bool {
    let lines = || text.trim_start_matches('\u{feff}').lines().map(str::trim).filter(|l| !l.is_empty());
    let section = |l: &str| l.starts_with('[') && l.ends_with(']');
    lines().next().is_none_or(section) && lines().all(|l| section(l) || (!l.starts_with([';', '#']) && l.contains('=')))
}

/// The key table with the values of the launcher's minimal file `text` laid over it (keys the
/// table does not know are appended).
pub fn overlay(text: &str) -> Vec<Setting> {
    let mut game = known_game();
    for s in ini::parse(text) {
        match game.iter_mut().rev().find(|g| g.section == s.section && g.key == s.key) {
            Some(g) => {
                if !g.choices.is_empty() && !g.choices.contains(&s.value) {
                    g.choices.push(s.value.clone());
                }
                g.value = s.value;
            }
            None => game.push(s),
        }
    }
    game
}

/// What a save before the first start does to settings.ini.
#[derive(Debug, PartialEq)]
pub enum Outcome {
    /// Nothing to write.
    Keep,
    Write(String),
    /// The last key went: the file goes with it.
    Remove,
}

#[cfg(test)]
fn prepare(lang: &str, text: &str, exists: bool, ran: bool, changes: &[&Change]) -> Result<Outcome, String> {
    prepare_sized(lang, text, exists, ran, changes, &crate::gamekeys::BASE_SIZES.map(String::from))
}

/// The settings.ini text after `changes` (`exists`: the file is there, holding the minimal
/// `text`; `ran`: larp has run, so a key that needed the first start is free text now). Every
/// change must be a key of the table (not a first-start-only one unless `ran`) with a valid value; `default` removes the key (larp reads a missing key as default).
/// `sizes`: the output sizes of the installed larp (`gamekeys::installed_sizes`).
pub fn prepare_sized(lang: &str, text: &str, exists: bool, ran: bool, changes: &[&Change], sizes: &[String]) -> Result<Outcome, String> {
    let mut table = known_game();
    crate::gamekeys::apply_sizes(&mut table, sizes);
    for c in changes {
        let s = table
            .iter()
            .find(|s| s.section == c.section && s.key == c.key)
            .ok_or_else(|| trf(lang, "err.unknown_game_setting", &[("key", &c.key)]))?;
        if needs_first_start(s) {
            if !ran {
                return Err(trf(lang, "err.first_start_only", &[("key", &c.key)]));
            }
            // no closed list: any single-line text
            let free = Setting { choices: Vec::new(), range: None, ..s.clone() };
            crate::gamekeys::validate_game_value(lang, &free, &c.value)?;
            continue;
        }
        crate::gamekeys::validate_game_value(lang, s, &c.value)?;
    }
    // (section, key, value), the last line of a key winning
    let mut entries: Vec<(String, String, String)> = Vec::new();
    for s in ini::parse(text) {
        entries.retain(|(sec, k, _)| !(*sec == s.section && *k == s.key));
        entries.push((s.section, s.key, s.value));
    }
    for c in changes {
        entries.retain(|(sec, k, _)| !(*sec == c.section && *k == c.key));
        if c.value != "default" {
            entries.push((c.section.clone(), c.key.clone(), c.value.clone()));
        }
    }
    if entries.is_empty() {
        return Ok(if exists { Outcome::Remove } else { Outcome::Keep });
    }
    // larp's order: the table's, unknown keys last; the top section first
    let rank = |sec: &str, k: &str| table.iter().position(|s| s.section == sec && s.key == k).unwrap_or(usize::MAX);
    entries.sort_by_key(|(sec, k, _)| (!sec.is_empty(), rank(sec, k)));
    let mut sections: Vec<&str> = Vec::new();
    for (sec, _, _) in &entries {
        if !sections.contains(&sec.as_str()) {
            sections.push(sec);
        }
    }
    let mut out = String::new();
    for sec in sections {
        if !out.is_empty() {
            out.push('\n');
        }
        if !sec.is_empty() {
            out.push_str(&format!("[{sec}]\n"));
        }
        for (_, k, v) in entries.iter().filter(|(s, _, _)| s == sec) {
            out.push_str(&format!("{k} = {v}\n"));
        }
    }
    Ok(if exists && out == text { Outcome::Keep } else { Outcome::Write(out) })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::stores::Store;

    fn c(section: &str, key: &str, value: &str) -> Change {
        Change { store: Store::Settings, section: section.into(), key: key.into(), value: value.into() }
    }

    #[test]
    fn table_is_larps_default_file() {
        let t = known_game();
        assert_eq!(t.len(), 105);
        let reflex = t.iter().find(|s| s.key == "reflex").unwrap();
        assert_eq!((reflex.section.as_str(), reflex.value.as_str()), ("picture", "default"));
        assert_eq!(reflex.choices, ["default", "off", "on", "boost"]);
        let res = t.iter().find(|s| s.key == "resolution").unwrap();
        // larp's own order, the same sizes
        let (mut own, mut ours) = (res.choices.clone(), crate::gamekeys::BASE_SIZES.map(String::from).to_vec());
        own.sort();
        ours.sort();
        assert_eq!(own, ours);
        // only the folder path needs the first start
        assert_eq!(first_start_keys(&t), ["layer|pipeline_cache_dir"]);
    }

    #[test]
    fn minimal_files_are_told_from_larps() {
        assert!(is_minimal(""));
        assert!(is_minimal("[picture]\nreflex = on\n"));
        assert!(is_minimal("\u{feff}[picture]\r\nreflex = on\r\n"));
        // a key outside a section is not ours
        assert!(!is_minimal("reflex = on\n"));
        assert!(!is_minimal(DEFAULT_TEXT));
        assert!(!is_minimal("; mine\nreflex = on\n"));
        assert!(!is_minimal("reflex on\n"));
    }

    #[test]
    fn prepare_makes_only_the_changed_keys_in_their_sections() {
        let a = c("picture", "reflex", "on");
        let b = c("layer", "keep_graphics_pipelines", "on");
        let top = c("picture", "frame_rate", "60");
        let out = prepare("en", "", false, false, &[&b, &a, &top]).unwrap();
        // table order, [picture] before [layer]
        assert_eq!(out, Outcome::Write("[picture]\nframe_rate = 60\nreflex = on\n\n[layer]\nkeep_graphics_pipelines = on\n".into()));
    }

    #[test]
    fn prepare_default_removes_and_empties() {
        let on = prepare("en", "", false, false, &[&c("picture", "reflex", "on"), &c("picture", "gamma", "5")]).unwrap();
        let Outcome::Write(text) = on else { panic!() };
        assert_eq!(text, "[picture]\nreflex = on\ngamma = 5\n");
        let out = prepare("en", &text, true, false, &[&c("picture", "gamma", "default")]).unwrap();
        assert_eq!(out, Outcome::Write("[picture]\nreflex = on\n".into()));
        assert_eq!(prepare("en", "[picture]\nreflex = on\n", true, false, &[&c("picture", "reflex", "default")]).unwrap(), Outcome::Remove);
        // no file and only defaults: no file
        assert_eq!(prepare("en", "", false, false, &[&c("picture", "reflex", "default")]).unwrap(), Outcome::Keep);
        // same value again
        assert_eq!(prepare("en", "[picture]\nreflex = on\n", true, false, &[&c("picture", "reflex", "on")]).unwrap(), Outcome::Keep);
    }

    #[test]
    fn prepare_refuses_first_start_keys_unknown_keys_and_bad_values() {
        let e = prepare("en", "", false, false, &[&c("layer", "pipeline_cache_dir", "D:\\x")]).unwrap_err();
        assert!(e.contains("pipeline_cache_dir") && e.contains("first"), "{e}");
        assert!(prepare("en", "", false, false, &[&c("picture", "nope", "1")]).is_err());
        assert!(prepare("en", "", false, false, &[&c("layer", "reflex", "on")]).is_err());
        assert!(prepare("en", "", false, false, &[&c("picture", "reflex", "turbo")]).is_err());
        assert!(prepare("en", "", false, false, &[&c("picture", "gamma", "99")]).is_err());
    }

    #[test]
    fn overlay_shows_table_with_file_values() {
        let g = overlay("[picture]\nreflex = on\nresolution = 1024x768\nmystery = 1\n");
        let v = |k: &str| g.iter().find(|s| s.key == k).unwrap().value.clone();
        assert_eq!((v("reflex").as_str(), v("gamma").as_str()), ("on", "default"));
        assert_eq!(v("mystery"), "1");
        // a value outside the list shows and stays a choice
        let res = g.iter().find(|s| s.key == "resolution").unwrap();
        assert_eq!(res.choices.last().map(String::as_str), Some("1024x768"));
    }
}
