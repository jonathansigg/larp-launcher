//! What a value of a setting may be: the keys and output sizes of settings.ini that the launcher knows
//! by itself, the checks of a value, and the settings as a list that a proposal is checked against.
//! Below everything that loads, saves or proposes settings.

use crate::i18n::{tr, trf};
use crate::ini::{self, Setting};
use crate::records::Adapted;
use crate::stores::Store;
use serde::{Deserialize, Serialize};
use std::path::Path;

/// The settings.ini section of the picture settings.
pub(crate) const PICTURE: &str = "picture";

/// The settings.ini section of the layer's own keys.
pub(crate) const LAYER: &str = "layer";

/// larp reads this key in any section, the last line winning (`layer_value_in`): larp writes
/// it under [layer], older files have it in the top section.
pub(crate) const PIPELINES: &str = "keep_graphics_pipelines";

/// settings.ini keys a recommendation may add when the file lacks them: the section they go
/// to and their values. Both exist since larp v1.2.3 (eb85fe3: `crates/larp-game/src/settings.rs`
/// "hud_placement"; `crates/larp-hle/src/settings/file.rs` `default_text`, [layer]); a file
/// written by an older larp can lack them.
pub(crate) const APPENDABLE: &[(&str, &str, &[&str])] =
    &[(PICTURE, "hud_placement", &["default", "centered", "screen edges"]), (LAYER, PIPELINES, &["default", "off", "on"])];

pub(crate) fn appendable(key: &str) -> Option<(&'static str, &'static str, &'static [&'static str])> {
    APPENDABLE.iter().find(|(_, k, _)| *k == key).copied()
}

/// The values of an APPENDABLE key in `section` (keep_graphics_pipelines: the top section or
/// [layer], as larp reads it in any), for a line of it that lists none.
pub fn known_values(section: &str, key: &str) -> Option<&'static [&'static str]> {
    let (sec, _, values) = appendable(key)?;
    let in_place = section == sec || (key == PIPELINES && section.is_empty());
    in_place.then_some(values)
}

/// The output sizes larp lists for `resolution` that a monitor can have natively (larp main,
/// `crates/larp-game/src/settings.rs` `SETTINGS` "resolution"; left out: its 1664x936 and
/// 1280x720). Older larp versions take only some of them (`installed_sizes`).
pub const RESOLUTIONS: &[(u32, u32)] = &[
    (5120, 1440),
    (3440, 1440),
    (3840, 1200),
    (3840, 2160),
    (2880, 1800),
    (2560, 1600),
    (1920, 1200),
    (2560, 1440),
    (1920, 1080),
    (1280, 800),
];

/// One edited value: `section` is used by the Settings store only (the others have none).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Change {
    pub store: Store,
    #[serde(default)]
    pub section: String,
    pub key: String,
    pub value: String,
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

pub(crate) fn base_sizes() -> Vec<String> {
    BASE_SIZES.iter().map(|v| v.to_string()).collect()
}

/// The output sizes the larp of `install` takes: `BASE_SIZES`, and every newer one of
/// `RESOLUTIONS` whose word is in its bin\larp.exe (the choices of larp's setting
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
    let newer: Vec<String> = RESOLUTIONS.iter().map(|(w, h)| format!("{w}x{h}")).filter(|s| !BASE_SIZES.contains(&s.as_str())).collect();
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
/// `options.rs`): `default`, the native sizes of `RESOLUTIONS`, then 1664x936 and
/// 1280x720.
#[cfg(test)]
pub fn resolution_choices() -> Vec<String> {
    let sizes = RESOLUTIONS.iter().map(|(w, h)| format!("{w}x{h}"));
    ["default".to_string()].into_iter().chain(sizes).chain(["1664x936".to_string(), "1280x720".to_string()]).collect()
}

/// Fills in the values of keys larp knows that an older settings.ini, or a line the launcher
/// appended, lists without a `Values:` line, which would else be free text that larp ignores
/// when mistyped: [picture] `resolution` (v1.2.3 has it under "Untested", with larp's sizes),
/// and the keys `APPENDABLE` may add (hud_placement as the options.ini migration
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
            known_values(&s.section, &s.key).map(|v| v.iter().map(|c| c.to_string()).collect())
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

/// Parts of a key's name that mark a path, a file, a link or a secret: never changed by an AI
/// nor adapted from logs.
const LOCKED_PARTS: &[&str] = &["path", "dir", "folder", "url", "file", "exe", "dll", "token", "password", "secret", "repo"];

/// Whether `key` may be proposed by an AI or adapted from logs (the schema decides the rest).
pub fn adaptable_key(key: &str) -> bool {
    let k = key.to_ascii_lowercase();
    !k.is_empty() && !LOCKED_PARTS.iter().any(|p| k.contains(p))
}

/// One setting of the reference.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct SettingRef {
    pub store: Store,
    pub section: String,
    pub key: String,
    /// The settings page's field id (`app.js` startId / gameId).
    pub id: String,
    pub label: String,
    pub choices: Vec<String>,
    pub range: Option<(f64, f64)>,
    pub value: String,
    /// Listed values or a range, a key that may be changed, not waiting for larp's first start.
    pub changeable: bool,
    /// The hardware recommendation (`recommend`).
    pub hardware: Option<String>,
    pub adapted: Option<Adapted>,
}

/// A change that passed the checks.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Proposed {
    pub store: Store,
    pub section: String,
    pub key: String,
    pub id: String,
    pub label: String,
    pub value: String,
    pub current: String,
    pub why: String,
}

/// The setting `key` (of `store`/`section` when given) and `value` as it is written (a listed
/// value in the schema's spelling, else a whole number in range). Err: why not, in `lang`.
pub fn check_value<'a>(
    lang: &str,
    refs: &'a [SettingRef],
    store: Option<Store>,
    section: Option<&str>,
    key: &str,
    value: &str,
) -> Result<(&'a SettingRef, String), String> {
    let r = refs
        .iter()
        .rev()
        .find(|r| r.key == key && store.is_none_or(|s| s == r.store) && section.is_none_or(|s| s.is_empty() || s == r.section))
        .ok_or_else(|| tr(lang, "aifix.drop_unknown").to_string())?;
    if !r.changeable {
        return Err(tr(lang, "aifix.drop_locked").to_string());
    }
    let v = value.trim();
    if let Some(c) = r.choices.iter().find(|c| c.eq_ignore_ascii_case(v)) {
        return Ok((r, c.clone()));
    }
    match r.store {
        Store::Settings => {
            let s = Setting {
                section: r.section.clone(),
                key: r.key.clone(),
                value: r.value.clone(),
                title: String::new(),
                help: String::new(),
                choices: r.choices.clone(),
                range: r.range,
            };
            validate_game_value(lang, &s, v)?;
        }
        _ => crate::stores::validate_start(lang, &r.key, v)?,
    }
    Ok((r, v.to_string()))
}
