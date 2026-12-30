//! The settings larp and larp-more-better both have: taking them over from one to the other, and
//! the launcher's recommendations (`recommend`) for larp-more-better. The pairs come from
//! `lmb_settings`, whose options name larp's key; the few whose words differ are in `to_lmb`, after
//! larp-more-better's own import (`toml/migration.rs` and `migrate.rs` there).
//!
//! Only what was changed on the source side is offered: "default" says nothing about the other
//! engine, whose defaults differ. The key mapping is not part of it.

use crate::gamekeys;
use crate::i18n::trf;
use crate::lmb_settings::{self, Change, OptionInfo};
use crate::recommend::{self, Rec};
use crate::settings::{self, AllSettings};
use crate::{backup, durable, share};
use serde::Serialize;
use std::fs;
use std::path::{Path, PathBuf};

/// Read on both sides, but the cap of the other engine works against them; its own import leaves
/// them out too.
const CONFLICTS: [&str; 2] = ["sync_interval", "desired_fps"];

/// larp's `key` and `value` as larp-more-better has them.
fn to_lmb(key: &str, value: &str) -> Option<(String, String)> {
    let (key, value) = match (key, value) {
        _ if CONFLICTS.contains(&key) => return None,
        ("intro", _) => ("movies", value),
        ("pipeline_wait", "off") => (key, "default"),
        ("stream_budget" | "hdr_max_nits", "default") => (key, "0"),
        ("texture_detail", "default") => (key, "full"),
        ("frame_generator", "dlss") => (key, "auto"),
        ("reflex", "on") => (key, "reflex"),
        ("reflex", "boost") => (key, "reflex_boost"),
        _ => (key, value),
    };
    lmb_settings::taken(key, value)
}

/// A setting that would change.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Row {
    /// larp's key, which has the texts.
    pub key: String,
    /// larp-more-better's option; empty where larp's settings change.
    pub id: String,
    /// larp's setting, as `rec` of its own recommendations; None where larp-more-better's change.
    pub larp: Option<gamekeys::Change>,
    pub from: String,
    pub to: String,
}

#[derive(Debug, Default, PartialEq, Serialize)]
pub struct Offer {
    pub rows: Vec<Row>,
    /// larp's keys that are set on the source side and have no counterpart, or not that value.
    pub skipped: Vec<String>,
}

fn lmb_row(options: &[OptionInfo], key: &str, (id, to): (String, String)) -> Result<Option<Row>, ()> {
    let o = options.iter().find(|o| o.id == id && o.fixed.is_none()).ok_or(())?;
    Ok((o.value != to).then(|| Row { key: key.into(), id, larp: None, from: o.value.clone(), to }))
}

/// What larp's settings would change in larp-more-better.
pub fn larp_to_lmb(all: &AllSettings, options: &[OptionInfo]) -> Offer {
    let start = all.start.iter().filter(|s| s.setting.value != s.default).map(|s| &s.setting);
    let game = all.game.iter().filter(|s| s.value != "default");
    let mut out = Offer::default();
    for s in start.chain(game) {
        match to_lmb(&s.key, &s.value).ok_or(()).and_then(|v| lmb_row(options, &s.key, v)) {
            Ok(row) => out.rows.extend(row),
            Err(()) => out.skipped.push(s.key.clone()),
        }
    }
    out
}

/// What larp-more-better's settings would change in larp. Options larp does not have at all are
/// left out silently.
pub fn lmb_to_larp(options: &[OptionInfo], all: &AllSettings) -> Offer {
    let mut out = Offer::default();
    for o in options.iter().filter(|o| o.value != o.default) {
        let key = if o.text == "movies" { "intro" } else { o.text };
        let want = Some((o.id.clone(), o.value.clone()));
        // larp's word for it, or a number that is no word on either side
        let find = |choices: &[String]| {
            let mut all = choices.iter().chain(std::iter::once(&o.value));
            all.find(|c| *c != "default" && to_lmb(key, c) == want).cloned()
        };
        let mut offer = |store, section: &str, now: &str, to: Option<String>| match to {
            Some(to) if to == now => {}
            Some(to) => out.rows.push(Row {
                key: key.into(),
                id: String::new(),
                larp: Some(gamekeys::Change { store, section: section.into(), key: key.into(), value: to.clone() }),
                from: now.into(),
                to,
            }),
            None => out.skipped.push(key.into()),
        };
        if let Some(s) = all.start.iter().find(|s| s.setting.key == key) {
            let words = crate::stores::start_option(key).map_or(Vec::new(), |o| o.values.iter().map(|v| v.to_string()).collect());
            let to = find(&words).filter(|v| crate::stores::validate_start("en", key, v).is_ok());
            offer(s.store, "", &s.setting.value, to);
        } else if let Some(s) = all.game.iter().find(|s| s.key == key) {
            let locked = all.first_start_only.contains(&format!("{}|{}", s.section, s.key));
            let to = find(&s.choices).filter(|v| !locked && gamekeys::validate_game_value("en", s, v).is_ok());
            offer(crate::stores::Store::Settings, &s.section, &s.value, to);
        }
    }
    out
}

/// The recommendations for `hw` as larp-more-better's options. Without frame generation on Linux:
/// whether its own works under Proton is not known.
fn recommended(hw: &crate::hardware::Hardware, linux: bool) -> Vec<(String, (String, String))> {
    let fits = |r: &Rec| !(linux && r.key.starts_with("frame_gener"));
    // a size only larp has: larp-more-better follows the monitor
    let theirs = |r: &Rec| to_lmb(&r.key, &r.value).or_else(|| to_lmb("resolution", "default").filter(|_| r.key == "resolution"));
    recommend::recommend(hw, true).into_iter().filter(fits).filter_map(|r| Some((r.key.clone(), theirs(&r)?))).collect()
}

/// What the recommendations for this PC would change in larp-more-better.
pub fn recommended_rows(hw: &crate::hardware::Hardware, options: &[OptionInfo]) -> Offer {
    let rows = recommended(hw, cfg!(target_os = "linux")).into_iter().filter_map(|(key, v)| lmb_row(options, &key, v).ok().flatten());
    Offer { rows: rows.collect(), skipped: Vec::new() }
}

/// Backs up larp's settings, if it has any, then writes `changes`; returns the backup.
pub fn save_larp(lang: &str, install: &Path, changes: &[gamekeys::Change]) -> Result<Option<PathBuf>, String> {
    let parts = backup::Parts { settings: true, saves: false };
    let kept = if backup::collect(install, parts).0.is_empty() {
        None
    } else {
        let (_, stamp, created) = backup::now_stamps();
        let to = share::free_name(&install.join(backup::BACKUPS_DIR), &format!("pre-share-settings-{stamp}"));
        backup::export(lang, install, parts, None, &created, &to)?;
        Some(to)
    };
    settings::save_with(lang, install, changes, &[])?;
    Ok(kept)
}

/// Whether larp-more-better in `dir` has settings of the user, of any version: it takes them over
/// itself at its first start, unless there is an `lmb.toml`.
fn has_settings(dir: &Path) -> bool {
    let names = |d: &Path| -> Vec<String> {
        fs::read_dir(d).into_iter().flatten().flatten().map(|e| e.file_name().to_string_lossy().into_owned()).collect()
    };
    let old = ["lmb.toml", "settings.ini", "options.ini", "env.ini", "controls.ini", "bindings.ini", "settings-backup"];
    names(dir).iter().any(|n| old.iter().any(|o| n.to_ascii_lowercase().starts_with(o)))
        || names(&dir.join("data")).iter().any(|t| names(&dir.join("data").join(t)).iter().any(|n| n.to_ascii_lowercase().contains(".ini")))
}

/// Writes an `lmb.toml` with the recommendations for `hw` where there are no settings yet; what is
/// not in it stays at larp-more-better's default. Ok(false): there are some, and nothing is changed.
pub fn first_settings(lang: &str, dir: &Path, hw: &crate::hardware::Hardware) -> Result<bool, String> {
    if has_settings(dir) {
        return Ok(false);
    }
    let changes: Vec<Change> =
        recommended(hw, cfg!(target_os = "linux")).into_iter().map(|(_, (id, value))| Change { id, value }).collect();
    let Some(text) = lmb_settings::first_file(lang, &changes)? else { return Ok(false) };
    let file = dir.join(lmb_settings::FILE);
    durable::write_atomic(&file, text.as_bytes())
        .map_err(|e| trf(lang, "err.write_file", &[("file", lmb_settings::FILE), ("e", &e.to_string())]))?;
    Ok(true)
}

#[cfg(test)]
#[path = "share_settings_tests.rs"]
mod tests;
