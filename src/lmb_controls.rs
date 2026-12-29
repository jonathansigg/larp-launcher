//! The PC key mapping of larp-more-better for the Controls page: `[controls]` and
//! `[controls.bindings]` in its `lmb.toml`. Started by its own launcher it reads the mapping from
//! there only, not from a `controls.ini` or `bindings.ini`.
//!
//! Copied from v0.9.1:
//! - `crates/larp-hle/src/modules/gameinput/mouse.rs`: `CONTROLS` (larp's 40 actions and three
//!   more), the presets, and how the file becomes the mapping (`parse_lmb_controls_doc`,
//!   `merge_bindings_and_controls`, `infer_profile`).
//! - `launcher/crates/larp-settings/src/lmb_config.rs`: `apply_controls_preset` and
//!   `set_control_binding`, whose writes are the ones made here.
//!
//! A controller's buttons cannot be mapped there; its options are in `lmb_settings`.

use crate::controls::{self, Action, Binding, Layer};
use crate::i18n::trf;
use crate::lmb_settings::{self, item, scalar};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::Path;
use std::sync::LazyLock;
use toml_edit::{DocumentMut, Item, Table, Value};

const SECTION: &str = "controls";
const BINDINGS: &str = "bindings";
/// `bindings_rev`: below it the bindings beside a named preset are leftovers that do not count.
const REV: i64 = 2;
const CUSTOM: &str = "custom";

/// Theirs beside larp's.
const MORE: &[Action] = &[
    Action {
        key: "partial_trigger",
        aliases: &["half_trigger", "halftrigger"],
        group: "triggers",
        default: "N",
        first_key_only: false,
        layer: Layer::Foot,
    },
    Action {
        key: "vehicle_throttle",
        aliases: &["input_veh_accelerate", "input_veh_car_accelerate"],
        group: "extras",
        default: "W",
        first_key_only: false,
        layer: Layer::Vehicle,
    },
    Action {
        key: "vehicle_brake",
        aliases: &["input_veh_brake", "input_veh_car_brake"],
        group: "extras",
        default: "S",
        first_key_only: false,
        layer: Layer::Vehicle,
    },
];

/// Their actions, in the order of the page.
pub static ACTIONS: LazyLock<Vec<Action>> = LazyLock::new(|| {
    let own = |a: &Action| match a.key {
        "crouch" => Action { aliases: &["ls", "walkrunsprint", "walk_run_sprint"], ..*a },
        "handbrake" => Action { aliases: &["input_veh_handbrake"], ..*a },
        "horn" => Action { aliases: &["input_veh_horn"], ..*a },
        "headlights" => Action { aliases: &["input_veh_headlight_next"], ..*a },
        _ => *a,
    };
    controls::ACTIONS.iter().map(own).chain(MORE.iter().copied()).collect()
});

type Preset = &'static [(&'static str, &'static str)];

/// `CLASSIC_PRESET` where it differs from larp's.
const CLASSIC_OWN: Preset = &[("jump", "MOUSE3, B"), ("cover", "Q"), ("right_stick_drag", "MOUSE5")];

/// `VODKA_PRESET` where it differs from their Classic one.
const VODKA_OWN: Preset =
    &[("jump", "E"), ("reload", "CTRL, BACKSPACE"), ("enter_vehicle", "F"), ("partial_trigger", "ALT"), ("right_stick_mouse", "none")];

fn over(base: &[(&'static str, &'static str)], own: Preset) -> Vec<(&'static str, &'static str)> {
    let value = |k: &str| own.iter().find(|(o, _)| *o == k);
    let mut out: Vec<_> = base.iter().map(|b| *value(b.0).unwrap_or(b)).collect();
    out.extend(own.iter().filter(|(k, _)| !base.iter().any(|(b, _)| b == k)));
    out
}

/// The actions a preset sets, with their keys.
pub type Bindings = Vec<(&'static str, &'static str)>;

/// The named presets with every key they set; what one leaves out has the action's default.
pub static PRESETS: LazyLock<Vec<(&'static str, Bindings)>> = LazyLock::new(|| {
    let classic = over(controls::CLASSIC, CLASSIC_OWN);
    let vodka = over(&classic, VODKA_OWN);
    vec![("modern", Vec::new()), ("classic", classic), ("vodka", vodka)]
});

fn preset(name: &str) -> &'static [(&'static str, &'static str)] {
    PRESETS.iter().find(|p| p.0 == name).map_or(&[], |p| &p.1)
}

/// The mapping as they read it, in the shape the page's editor has for larp's.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct View {
    /// `modern`, `classic`, `vodka` or `custom`.
    pub profile: &'static str,
    pub sensitivity: String,
    pub invert_y: bool,
    pub wheel_invert: bool,
    pub vehicle_auto_center: String,
    pub keyboard_driving: bool,
    pub enabled: bool,
    pub bindings: Vec<Binding>,
}

/// One edit, named as `controls::ControlOp`.
#[derive(Debug, Clone, Deserialize)]
#[serde(tag = "op", rename_all = "snake_case")]
pub enum Op {
    SetBinding { action: String, keys: Vec<String> },
    Unbind { action: String },
    SetProfile { profile: String },
    SetOption { key: String, value: String },
}

fn text(doc: &DocumentMut, key: &str) -> Option<String> {
    item(doc, SECTION, key).and_then(scalar)
}

/// The preset the file names, as the page calls it; None: none that they know.
fn named(doc: &DocumentMut) -> Option<&'static str> {
    match text(doc, "preset")?.trim().to_ascii_lowercase().as_str() {
        "modern" | "default" => Some("modern"),
        "classic" => Some("classic"),
        "vodka" => Some("vodka"),
        CUSTOM => Some(CUSTOM),
        _ => None,
    }
}

/// Whether the file's bindings are leftovers beside a named preset.
fn stale(doc: &DocumentMut) -> bool {
    named(doc).is_some_and(|p| p != CUSTOM) && text(doc, "bindings_rev").and_then(|r| r.parse().ok()).unwrap_or(0) < REV
}

/// The bindings that count: action or hidden key → text; the canonical key wins over an alias.
fn written(doc: &DocumentMut) -> HashMap<&'static str, String> {
    let mut out = HashMap::new();
    let Some(table) = item(doc, SECTION, BINDINGS).and_then(Item::as_table_like).filter(|_| !stale(doc)) else { return out };
    for canonical in [false, true] {
        for (k, v) in table.iter() {
            let k = k.to_ascii_lowercase();
            let action = ACTIONS.iter().find(|a| if canonical { a.key == k } else { a.aliases.contains(&k.as_str()) }).map(|a| a.key);
            let hidden = controls::EXTRAS.iter().find(|e| canonical && e.0 == k).map(|e| e.0);
            if let (Some(key), Some(v)) = (action.or(hidden), v.as_str()) {
                out.insert(key, v.to_string());
            }
        }
    }
    out
}

/// The keys of a binding text; None: none of its names is known, so it does not count.
fn keys_of(text: &str, first_only: bool) -> Option<Vec<String>> {
    if ["none", "unbound"].iter().any(|w| text.trim().eq_ignore_ascii_case(w)) {
        return Some(Vec::new());
    }
    let mut keys: Vec<String> = text.split(',').filter_map(controls::canonical_key).collect();
    if first_only {
        keys.truncate(1);
    }
    (!keys.is_empty()).then_some(keys)
}

/// Every action's keys with `entries` over the preset `base`.
fn mapping(entries: &HashMap<&'static str, String>, base: &str) -> Vec<Binding> {
    let base = preset(base);
    let of = |a: &Action| {
        let own = entries.get(a.key).map(String::as_str).or_else(|| base.iter().find(|(k, _)| *k == a.key).map(|(_, v)| *v));
        own.and_then(|v| keys_of(v, a.first_key_only))
    };
    let or_default = |a: &Action| of(a).unwrap_or_else(|| keys_of(a.default, a.first_key_only).unwrap_or_default());
    let keys = |a: &Action| match a.key {
        // without keys of their own the pedals are the walking keys
        "vehicle_throttle" | "vehicle_brake" => of(a).unwrap_or_else(|| {
            let walk = if a.key == "vehicle_throttle" { "move_up" } else { "move_down" };
            controls::action(walk).map(or_default).unwrap_or_default()
        }),
        _ => or_default(a),
    };
    ACTIONS.iter().map(|a| Binding { action: a.key, keys: keys(a) }).collect()
}

/// `bindings` with left and right Shift, Ctrl and Alt alike, to compare them.
fn folded(bindings: &[Binding]) -> Vec<Vec<String>> {
    bindings.iter().map(|b| b.keys.iter().filter_map(|k| controls::normalize_key(k)).collect()).collect()
}

fn view(doc: &DocumentMut) -> View {
    let named = named(doc);
    let entries = written(doc);
    let bindings = mapping(&entries, named.unwrap_or(CUSTOM));
    let is = |p: &str| folded(&mapping(&HashMap::new(), p)) == folded(&bindings);
    let profile = match named {
        Some(CUSTOM) => CUSTOM,
        Some(p) if is(p) => p,
        Some(_) => CUSTOM,
        None => PRESETS.iter().map(|p| p.0).find(|p| is(p)).unwrap_or(CUSTOM),
    };
    let on = |key: &str, default: bool| item(doc, SECTION, key).and_then(Item::as_bool).unwrap_or(default);
    let center = text(doc, "vehicle_auto_center").map(|v| v.trim().to_ascii_lowercase()).unwrap_or_default();
    View {
        profile,
        sensitivity: text(doc, "sensitivity").filter(|v| v.parse::<f64>().is_ok_and(|n| n.is_finite() && n >= 0.01)).unwrap_or("1".into()),
        invert_y: on("invert_y", false),
        wheel_invert: on("wheel_invert", false),
        vehicle_auto_center: match center.as_str() {
            "auto" => "auto",
            "0" | "off" | "false" | "no" => "0",
            _ => "1",
        }
        .into(),
        keyboard_driving: on("keyboard_driving", false),
        enabled: on("kbm_enabled", true),
        bindings,
    }
}

/// The mapping in `dir`. Err (in `lang`): the file cannot be used yet.
pub fn load(lang: &str, dir: &Path) -> Result<View, String> {
    lmb_settings::read(lang, dir).map(|(_, doc)| view(&doc))
}

fn invalid(lang: &str, key: &str, value: &str) -> String {
    trf(lang, "err.lmb_setting", &[("key", key), ("v", value)])
}

/// Sets `[controls] key`; a comment behind an old value stays.
fn put(lang: &str, doc: &mut DocumentMut, key: &str, value: impl Into<Value>) -> Result<(), String> {
    let mut value = value.into();
    let shown = value.to_string();
    let table = doc.entry(SECTION).or_insert(Item::Table(Table::new())).as_table_like_mut();
    let table = table.ok_or_else(|| invalid(lang, SECTION, &shown))?;
    if let Some(old) = table.get(key).and_then(Item::as_value) {
        *value.decor_mut() = old.decor().clone();
    }
    table.insert(key, Item::Value(value));
    Ok(())
}

/// Replaces `[controls.bindings]`: what the file has keeps its place and comment unless `drop`
/// says so, and `set` is written.
fn put_bindings(lang: &str, doc: &mut DocumentMut, drop: impl Fn(&str) -> bool, set: &[(&str, String)]) -> Result<(), String> {
    let wrong = || invalid(lang, "controls.bindings", "?");
    let section = doc.entry(SECTION).or_insert(Item::Table(Table::new())).as_table_like_mut().ok_or_else(wrong)?;
    let table = section.entry(BINDINGS).or_insert(Item::Table(Table::new())).as_table_like_mut().ok_or_else(wrong)?;
    let names: Vec<String> = table.iter().map(|(k, _)| k.to_string()).collect();
    for n in names {
        // their keys are read in any case; ours is the one that stays
        if drop(&n.to_ascii_lowercase()) || set.iter().any(|(k, _)| *k != n && n.eq_ignore_ascii_case(k)) {
            table.remove(&n);
        }
    }
    for (k, v) in set {
        let mut value = Value::from(v.as_str());
        if let Some(old) = table.get(k).and_then(Item::as_value) {
            *value.decor_mut() = old.decor().clone();
        }
        table.insert(k, Item::Value(value));
    }
    Ok(())
}

/// The preset `name` as the whole mapping.
fn put_preset(lang: &str, doc: &mut DocumentMut, name: &str) -> Result<(), String> {
    let table: Vec<(&str, String)> = preset(name).iter().map(|(k, v)| (*k, v.to_string())).collect();
    put_bindings(lang, doc, |_| true, &table)?;
    put(lang, doc, "preset", if name == "modern" { "default" } else { name })?;
    put(lang, doc, "bindings_rev", REV)
}

/// The mapping as it is, written out so that it no longer needs its preset.
fn put_custom(lang: &str, doc: &mut DocumentMut) -> Result<(), String> {
    let entries = written(doc);
    let missing: Vec<(&str, String)> =
        preset(named(doc).unwrap_or(CUSTOM)).iter().filter(|(k, _)| !entries.contains_key(k)).map(|(k, v)| (*k, v.to_string())).collect();
    let leftovers = stale(doc);
    put_bindings(lang, doc, |_| leftovers, &missing)?;
    put(lang, doc, "preset", CUSTOM)?;
    put(lang, doc, "bindings_rev", REV)
}

fn apply(lang: &str, doc: &mut DocumentMut, op: &Op) -> Result<(), String> {
    match op {
        Op::Unbind { action } => bind(lang, doc, action, &[]),
        Op::SetBinding { action, keys } => bind(lang, doc, action, keys),
        Op::SetProfile { profile } if profile == CUSTOM => put_custom(lang, doc),
        Op::SetProfile { profile } if PRESETS.iter().any(|p| p.0 == profile) => put_preset(lang, doc, profile),
        Op::SetProfile { profile } => Err(invalid(lang, "controls.preset", profile)),
        Op::SetOption { key, value } => {
            let wrong = || invalid(lang, key, value);
            match key.as_str() {
                "sensitivity" => {
                    let (min, max) = controls::SENSITIVITY_RANGE;
                    let n = controls::decimal(value).filter(|n| (min..=max).contains(n)).ok_or_else(wrong)?;
                    put(lang, doc, key, n)
                }
                "vehicle_auto_center" if controls::AUTO_CENTER_VALUES.contains(&value.as_str()) => put(lang, doc, key, value.as_str()),
                "invert_y" | "wheel_invert" | "keyboard_driving" | "enabled" if ["0", "1"].contains(&value.as_str()) => {
                    put(lang, doc, if key == "enabled" { "kbm_enabled" } else { key }, value == "1")
                }
                _ => Err(wrong()),
            }
        }
    }
}

fn bind(lang: &str, doc: &mut DocumentMut, action: &str, keys: &[String]) -> Result<(), String> {
    let a = ACTIONS.iter().find(|a| a.key == action).ok_or_else(|| trf(lang, "err.unknown_action", &[("action", action)]))?;
    let mut names: Vec<String> = Vec::new();
    for k in keys {
        let n = controls::normalize_key(k).ok_or_else(|| trf(lang, "err.invalid_key", &[("key", k)]))?;
        if !names.contains(&n) {
            names.push(n);
        }
    }
    if a.first_key_only && names.len() > 1 {
        return Err(trf(lang, "err.single_key", &[("action", a.key)]));
    }
    put_custom(lang, doc)?;
    let value = if names.is_empty() { "none".to_string() } else { names.join(", ") };
    put_bindings(lang, doc, |k| a.aliases.contains(&k), &[(a.key, value)])
}

/// Writes `ops`, all or none, and returns the new view. The caller has checked that the game does
/// not run and no job does; larp-more-better's own programs are checked here.
pub fn save(lang: &str, dir: &Path, ops: &[Op]) -> Result<View, String> {
    crate::lmb::check_idle(lang, dir)?;
    write(lang, dir, ops)
}

fn write(lang: &str, dir: &Path, ops: &[Op]) -> Result<View, String> {
    lmb_settings::edit(lang, dir, |doc| {
        ops.iter().try_for_each(|op| apply(lang, doc, op))?;
        Ok(!ops.is_empty())
    })?;
    load(lang, dir)
}

#[cfg(test)]
#[path = "lmb_controls_tests.rs"]
mod tests;
