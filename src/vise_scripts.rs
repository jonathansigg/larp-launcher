//! VISE's scripts on its Mods card: the top-level `.luau` files in `<larp>\bin\scripts\` (on)
//! and `bin\scripts\.disabled\` (off; VISE ignores that folder, as its launcher guide and
//! `tools/vise-manage.py` switch scripts), never `lib\` or `examples\`.
//!
//! Each script shows the first line of its leading `--` comment, the hotkey lines of that
//! comment, and the keys it binds (`local VK_<NAME> = 0x..`, `VK_F1`..`VK_F12`). A key that
//! larp uses itself is flagged: F10 (larp's menu) and every key of the PC mapping
//! (controls.ini). The switch moves the file between the two folders and never overwrites.

use crate::i18n::trf;
use crate::mods::write_err;
use serde::Serialize;
use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};

/// The folder of the larp folder VISE goes into (next to larp.exe).
pub const BIN: &str = "bin";

/// The folder in `scripts\` VISE ignores: a script there is switched off.
pub const SCRIPTS_OFF: &str = ".disabled";

/// larp's own menu key.
pub const LARP_MENU_KEY: &str = "F10";
/// The most of a script read for its description and keys.
const MAX_READ: u64 = 256 * 1024;
/// The most hotkey lines shown.
const MAX_HOTKEY_LINES: usize = 24;

/// A key a script binds that larp uses too.
#[derive(Serialize, Debug, Clone, PartialEq, Eq)]
pub struct KeyConflict {
    /// The key as larp's F10 → Controls tab names it (`F10`, `PageUp`).
    pub key: String,
    /// The controls.ini action bound to it; None for larp's menu key.
    pub action: Option<String>,
}

/// One script of `bin\scripts\` or `bin\scripts\.disabled\`.
#[derive(Serialize, Debug, Clone, PartialEq, Eq)]
pub struct ScriptInfo {
    /// Its file name (`vise_trainer.luau`).
    pub name: String,
    /// In `scripts\` (on), not in `.disabled\`.
    pub enabled: bool,
    /// The first line of its leading comment ("" without one).
    pub summary: String,
    /// The lines of that comment that name a key.
    pub hotkeys: Vec<String>,
    /// The keys it binds, sorted.
    pub keys: Vec<String>,
    pub conflicts: Vec<KeyConflict>,
}

/// Whether `name` is a script file name the switch takes: `<name>.luau`, no folder, no leading dot.
pub fn script_name_ok(name: &str) -> bool {
    !name.is_empty()
        && !name.starts_with('.')
        && !name.contains(['/', '\\', ':', '*', '?', '"', '<', '>', '|'])
        && name.to_ascii_lowercase().ends_with(".luau")
        && name.len() > ".luau".len()
}

fn scripts_dir(install: &Path) -> PathBuf {
    install.join(BIN).join("scripts")
}

fn plain_dir(p: &Path) -> bool {
    fs::symlink_metadata(p).is_ok_and(|m| m.file_type().is_dir())
}

fn plain_file(p: &Path) -> bool {
    fs::symlink_metadata(p).is_ok_and(|m| m.file_type().is_file())
}

/// The key names a comment line may hold: `F1`..`F12`, PageUp/PageDown, Insert, Delete and
/// the numpad (as words, any case; not words such as "end" or "home" that prose uses).
fn key_word(w: &str) -> bool {
    let lower = w.to_ascii_lowercase();
    if let Some(n) = lower.strip_prefix('f') {
        return n.parse::<u8>().is_ok_and(|n| (1..=12).contains(&n)) && !n.starts_with('0');
    }
    ["pageup", "pagedown", "pgup", "pgdn", "insert", "delete"].contains(&lower.as_str())
        || lower
            .strip_prefix("numpad")
            .or_else(|| lower.strip_prefix("num"))
            .is_some_and(|n| n.len() == 1 && n.as_bytes()[0].is_ascii_digit())
}

fn names_a_key(line: &str) -> bool {
    line.split(|c: char| !c.is_ascii_alphanumeric()).any(key_word)
}

/// The leading comment of a script: its first line and the lines that name a key. Takes the
/// `--` lines at the top (blank lines between them, `--!strict` directives and `----` rules
/// skipped) or a leading `--[[ ... ]]` block.
pub fn parse_header(src: &str) -> (String, Vec<String>) {
    let src = src.trim_start_matches('\u{feff}');
    let mut lines: Vec<String> = Vec::new();
    let mut block = false;
    for raw in src.lines() {
        let t = raw.trim();
        if block {
            let (text, end) = match t.find("]]") {
                Some(i) => (&t[..i], true),
                None => (t, false),
            };
            lines.push(text.to_string());
            if end {
                break;
            }
            continue;
        }
        if t.is_empty() || t.starts_with("--!") {
            continue;
        }
        if let Some(rest) = t.strip_prefix("--[[").or_else(|| t.strip_prefix("--[=[")) {
            if lines.is_empty() {
                match rest.find("]]") {
                    Some(i) => {
                        lines.push(rest[..i].to_string());
                        break;
                    }
                    None => {
                        lines.push(rest.to_string());
                        block = true;
                        continue;
                    }
                }
            }
            break;
        }
        match t.strip_prefix("--") {
            Some(rest) => lines.push(rest.to_string()),
            None => break,
        }
    }
    let clean: Vec<String> =
        lines.iter().map(|l| l.trim().trim_start_matches(['-', '=', '*', '#']).trim().to_string()).filter(|l| !l.is_empty()).collect();
    let Some((first, rest)) = clean.split_first() else { return (String::new(), Vec::new()) };
    let hotkeys = rest.iter().filter(|l| names_a_key(l)).take(MAX_HOTKEY_LINES).cloned().collect();
    (first.clone(), hotkeys)
}

/// The keys a script binds: the value of every `VK_<NAME> = 0x..` (or decimal) and every
/// `VK_F1`..`VK_F12` it names, as larp names them, sorted and once each.
pub fn script_keys(src: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let bytes = src.as_bytes();
    for (pos, _) in src.match_indices("VK_") {
        // a whole word: not inside another name
        if pos > 0 && (bytes[pos - 1].is_ascii_alphanumeric() || bytes[pos - 1] == b'_') {
            continue;
        }
        let rest = &src[pos + 3..];
        let ident_len = rest.bytes().take_while(|b| b.is_ascii_alphanumeric() || *b == b'_').count();
        let ident = &rest[..ident_len];
        let after = rest[ident_len..].trim_start();
        let value = after.strip_prefix('=').filter(|v| !v.starts_with('=')).map(|v| {
            let v = v.trim_start();
            let len = v.bytes().take_while(|b| b.is_ascii_alphanumeric()).count();
            &v[..len]
        });
        let key = match value {
            Some(v) if !v.is_empty() => vk_value(v),
            _ if key_word(ident) && ident.len() <= 3 && ident.starts_with(['F', 'f']) => crate::controls::normalize_key(ident),
            _ => None,
        };
        if let Some(k) = key {
            if !out.contains(&k) {
                out.push(k);
            }
        }
    }
    out.sort_by_key(|k| key_order(k));
    out
}

/// `0x79` or `121` as larp names the key (`F10`).
fn vk_value(v: &str) -> Option<String> {
    let code = match v.strip_prefix("0x").or_else(|| v.strip_prefix("0X")) {
        Some(hex) => u8::from_str_radix(hex, 16).ok()?,
        None => v.parse::<u8>().ok()?,
    };
    crate::controls::normalize_key(&format!("0x{code:02X}"))
}

/// F-keys by number, then the rest by name.
fn key_order(k: &str) -> (u8, u8, String) {
    match k.strip_prefix('F').and_then(|n| n.parse::<u8>().ok()) {
        Some(n) => (0, n, String::new()),
        None => (1, 0, k.to_string()),
    }
}

/// The keys of `keys` larp uses too: F10 (its menu) and every key in `bound` (controls.ini:
/// (key, action), keys as larp names them).
pub fn conflicts(keys: &[String], bound: &[(String, String)]) -> Vec<KeyConflict> {
    let mut out = Vec::new();
    for k in keys {
        if k.eq_ignore_ascii_case(LARP_MENU_KEY) {
            out.push(KeyConflict { key: k.clone(), action: None });
        }
        for (b, action) in bound {
            if b.eq_ignore_ascii_case(k) && !out.iter().any(|c: &KeyConflict| c.key == *k && c.action.as_deref() == Some(action.as_str())) {
                out.push(KeyConflict { key: k.clone(), action: Some(action.clone()) });
            }
        }
    }
    out
}

/// The text of a script (at most `MAX_READ`, lossy), "" when unreadable.
fn read_script(p: &Path) -> String {
    let mut bytes = Vec::new();
    if let Ok(f) = fs::File::open(p) {
        let _ = f.take(MAX_READ).read_to_end(&mut bytes);
    }
    String::from_utf8_lossy(&bytes).into_owned()
}

/// The scripts of `<install>\bin\scripts\` (on) and its `.disabled\` (off), by name (on before
/// off for one name), with their description, keys and conflicts with `bound` (see
/// `conflicts`). Folders, links and other files are left out; missing folders give nothing.
pub fn list_scripts(install: &Path, bound: &[(String, String)]) -> Vec<ScriptInfo> {
    let dir = scripts_dir(install);
    let mut out = Vec::new();
    if !plain_dir(&dir) {
        return out;
    }
    let off = dir.join(SCRIPTS_OFF);
    for (folder, enabled) in [(dir.clone(), true), (off.clone(), false)] {
        if !enabled && !plain_dir(&folder) {
            continue;
        }
        let Ok(rd) = fs::read_dir(&folder) else { continue };
        for entry in rd.flatten() {
            let name = entry.file_name().to_string_lossy().into_owned();
            let p = entry.path();
            if !script_name_ok(&name) || !plain_file(&p) {
                continue;
            }
            let src = read_script(&p);
            let (summary, hotkeys) = parse_header(&src);
            let keys = script_keys(&src);
            let conflicts = conflicts(&keys, bound);
            out.push(ScriptInfo { name, enabled, summary, hotkeys, keys, conflicts });
        }
    }
    out.sort_by(|a, b| a.name.to_ascii_lowercase().cmp(&b.name.to_ascii_lowercase()).then(b.enabled.cmp(&a.enabled)));
    out
}

/// The switch of script `name`: on moves `scripts\.disabled\<name>` to `scripts\<name>`, off
/// the other way (creating `.disabled\`; an emptied `.disabled\` goes). Already in the asked
/// state is Ok. Never overwrites: Err `err.vise_script_exists` when the other place is taken,
/// `err.vise_script_missing` when the script is in neither place, `err.vise_script_name` for a
/// name that is not a top-level `.luau` file.
pub fn set_script_enabled(lang: &str, install: &Path, name: &str, on: bool) -> Result<(), String> {
    if !script_name_ok(name) {
        return Err(trf(lang, "err.vise_script_name", &[("name", name)]));
    }
    let dir = scripts_dir(install);
    let off_dir = dir.join(SCRIPTS_OFF);
    let shown = |off: bool| if off { format!("{BIN}\\scripts\\{SCRIPTS_OFF}\\{name}") } else { format!("{BIN}\\scripts\\{name}") };
    let missing = || Err(trf(lang, "err.vise_script_missing", &[("file", &shown(on))]));
    if !plain_dir(&dir) || (fs::symlink_metadata(&off_dir).is_ok() && !plain_dir(&off_dir)) {
        return missing();
    }
    let (on_p, off_p) = (dir.join(name), off_dir.join(name));
    let (from, to) = if on { (&off_p, &on_p) } else { (&on_p, &off_p) };
    if plain_file(to) && fs::symlink_metadata(from).is_err() {
        return Ok(());
    }
    if !plain_file(from) {
        return missing();
    }
    if fs::symlink_metadata(to).is_ok() {
        return Err(trf(lang, "err.vise_script_exists", &[("file", &shown(!on))]));
    }
    if !on && fs::symlink_metadata(&off_dir).is_err() {
        fs::create_dir(&off_dir).map_err(|e| write_err(lang, &off_dir, &e))?;
    }
    fs::rename(from, to).map_err(|e| write_err(lang, to, &e))?;
    if on {
        let _ = fs::remove_dir(&off_dir); // only when empty
    }
    Ok(())
}

#[cfg(test)]
#[path = "vise_scripts_tests.rs"]
mod tests;
