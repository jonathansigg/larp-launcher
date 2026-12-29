//! The PC key mapping in `<install>\controls.ini`, as larp's F10 → Controls tab edits it.
//!
//! Copied from larp main (larp-daily commit ffc3e9c):
//! - `crates/larp-hle/src/modules/gameinput/mouse.rs`: `CONTROLS` (order, keys, aliases,
//!   `default_text`), `parse_vk` / `vk_name` / `normalize_rebind_vk` (accepted key names),
//!   `Profile` and `infer_profile`, `CLASSIC_PRESET`, `PRESET_ADDITIONS`,
//!   `binding_key_names` (the extra keys melee, confirm, cancel, pause, map), `build_bindings`
//!   (which actions take only their first key, how `none` / `unbound` unbind), `MIN_SENS` /
//!   `MAX_SENS`, `AutoCenterMode`, and the `keyboard_driving` default (on for Classic).
//! - `crates/larp-hle/src/settings/extra.rs` `STARTS`: the controls.ini rows
//!   vehicle_auto_center (1, auto, 0), sensitivity, invert_y and wheel_invert (0, 1).
//! - Groups: the comment headings of larp's `controls.example.ini`.
//!
//! How larp reads the file (`parse_ini_text`): sections are ignored, keys are case-insensitive,
//! the last line of a key wins, and `;` or `#` starts a comment anywhere in a line.

use crate::i18n::trf;
use crate::ini;
use crate::stores::{self, Store};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::Path;

const FILE: &str = "controls.ini";
/// larp's stock example beside controls.ini.
const EXAMPLE_FILE: &str = "controls.example.ini";

/// When a binding counts: on foot (and in menus), only at the wheel (it replaces the key's
/// on-foot action there), or only in the pilot's seat. Two bindings conflict only within one
/// layer, so the presets' deliberate overlaps (Space for jump and handbrake, W for walking and
/// pitching) are no conflicts.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Layer {
    Foot,
    Vehicle,
    Flight,
}

/// An action of larp's F10 → Controls tab.
#[derive(Debug, Clone, Copy, Serialize)]
pub struct Action {
    /// Its controls.ini key; the UI's label is `ctl.action.<key>`.
    pub key: &'static str,
    /// Older names larp also reads for it (removed when the action is written).
    pub aliases: &'static [&'static str],
    /// One of `GROUPS`; the UI's heading is `ctl.group.<group>`.
    pub group: &'static str,
    /// larp's `default_text`: the binding of the built-in (Modern) layout.
    pub default: &'static str,
    /// larp uses only the first key of a list for it.
    pub first_key_only: bool,
    pub layer: Layer,
}

/// The groups, in the order of controls.example.ini's headings: "Movement (Left Stick)",
/// "Actions", "Triggers", "D-Pad", "Optional MnK extras" and its "Pilot seat" part.
pub const GROUPS: &[&str] = &["movement", "actions", "triggers", "dpad", "extras", "flight"];

const fn act(
    key: &'static str,
    aliases: &'static [&'static str],
    group: &'static str,
    default: &'static str,
    first_key_only: bool,
    layer: Layer,
) -> Action {
    Action { key, aliases, group, default, first_key_only, layer }
}

use Layer::{Flight, Foot, Vehicle};

/// mouse.rs `CONTROLS`, in its order, with `default_text` verbatim.
pub const ACTIONS: &[Action] = &[
    act("move_up", &["moveup"], "movement", "W", true, Foot),
    act("move_down", &["movedown"], "movement", "S", true, Foot),
    act("move_left", &["moveleft"], "movement", "A", true, Foot),
    act("move_right", &["moveright"], "movement", "D", true, Foot),
    act("sprint", &["a"], "actions", "Shift", false, Foot),
    act("jump", &["x"], "actions", "Space", false, Foot),
    act("reload", &["b"], "actions", "R", false, Foot),
    act("enter_vehicle", &["y"], "actions", "F", false, Foot),
    act("interact", &[], "actions", "E", false, Foot),
    act("weapon_wheel", &["lb"], "actions", "Tab", false, Foot),
    act("cover", &["rb"], "actions", "Q", false, Foot),
    act("crouch", &["ls"], "actions", "Ctrl", false, Foot),
    act("look_behind", &["rs"], "actions", "C", false, Foot),
    act("focus", &[], "actions", "CapsLock", false, Foot),
    act("menu", &["start"], "actions", "Esc", false, Foot),
    act("view", &["back", "select"], "actions", "V", false, Foot),
    act("dpad_up", &["dpadup"], "dpad", "Up", false, Foot),
    act("dpad_down", &["dpaddown"], "dpad", "Down", false, Foot),
    act("dpad_left", &["dpadleft"], "dpad", "Left", false, Foot),
    act("dpad_right", &["dpadright"], "dpad", "Right", false, Foot),
    act("shoot_key", &["rt"], "triggers", "X", true, Foot),
    act("aim_key", &["lt"], "triggers", "Z", true, Foot),
    act("handbrake", &[], "extras", "Space", true, Vehicle),
    act("right_stick_mouse", &["rightstickmouse"], "extras", "Alt", true, Foot),
    act("walk", &[], "extras", "none", false, Foot),
    act("horn", &[], "extras", "none", false, Vehicle),
    act("radio_wheel", &[], "extras", "none", false, Vehicle),
    act("headlights", &[], "extras", "none", false, Vehicle),
    act("left_stick_drag", &[], "extras", "none", false, Foot),
    act("right_stick_drag", &[], "extras", "none", false, Foot),
    act("flight_throttle_up", &[], "flight", "none", false, Flight),
    act("flight_throttle_down", &[], "flight", "none", false, Flight),
    act("flight_yaw_left", &[], "flight", "none", false, Flight),
    act("flight_yaw_right", &[], "flight", "none", false, Flight),
    act("flight_pitch_down", &[], "flight", "none", false, Flight),
    act("flight_pitch_up", &[], "flight", "none", false, Flight),
    act("flight_roll_left", &[], "flight", "none", false, Flight),
    act("flight_roll_right", &[], "flight", "none", false, Flight),
    act("flight_fire", &[], "flight", "none", false, Flight),
    act("flight_gear", &[], "flight", "none", false, Flight),
];

/// Binding keys larp reads that the F10 tab does not show (`binding_key_names`), with their
/// `build_bindings` defaults. Profiles remove and set them like the actions.
pub const EXTRAS: &[(&str, &str)] = &[("melee", "none"), ("confirm", "Enter"), ("cancel", "Backspace"), ("pause", "P"), ("map", "M")];

/// mouse.rs `CLASSIC_PRESET`, verbatim.
pub const CLASSIC: &[(&str, &str)] = &[
    ("move_up", "W"),
    ("move_down", "S"),
    ("move_left", "A"),
    ("move_right", "D"),
    ("walk", "G"),
    ("sprint", "SPACE"),
    ("jump", "B"),
    ("crouch", "SHIFT"),
    ("reload", "CTRL"),
    ("enter_vehicle", "F, E"),
    ("interact", "none"),
    ("weapon_wheel", "TAB"),
    ("cover", "Q, MOUSE3"),
    ("look_behind", "C"),
    ("focus", "CAPSLOCK"),
    ("confirm", "ENTER"),
    ("cancel", "BACKSPACE"),
    ("view", "V, M"),
    ("menu", "ESC"),
    ("pause", "P"),
    ("map", "none"),
    ("dpad_up", "UP, T"),
    ("dpad_down", "DOWN"),
    ("dpad_left", "LEFT"),
    ("dpad_right", "RIGHT"),
    ("aim_key", "Z"),
    ("shoot_key", "X"),
    ("handbrake", "SPACE"),
    ("right_stick_mouse", "ALT"),
    ("horn", "G"),
    ("radio_wheel", "Q"),
    ("headlights", "H"),
    ("left_stick_drag", "MOUSE4"),
    ("right_stick_drag", "R, MOUSE5"),
    ("flight_throttle_up", "NUMADD"),
    ("flight_throttle_down", "NUMSUBTRACT"),
    ("flight_yaw_left", "Q, NUM7"),
    ("flight_yaw_right", "E, NUM9"),
    ("flight_pitch_down", "W, NUM8"),
    ("flight_pitch_up", "S, NUM5"),
    ("flight_roll_left", "A, NUM4"),
    ("flight_roll_right", "D, NUM6"),
    ("flight_fire", "SPACE, NUM0"),
    ("flight_gear", "G"),
];

/// mouse.rs `PRESET_ADDITIONS`: Classic keys a `profile = classic` file may lack and still
/// be Classic (larp fills them in).
const PRESET_ADDITIONS: &[&str] = &[
    "left_stick_drag",
    "right_stick_drag",
    "flight_throttle_up",
    "flight_throttle_down",
    "flight_yaw_left",
    "flight_yaw_right",
    "flight_pitch_down",
    "flight_pitch_up",
    "flight_roll_left",
    "flight_roll_right",
    "flight_fire",
    "flight_gear",
];

/// The names mouse.rs `vk_name` writes, in its order (A–Z and 0–9 are its single letters and
/// digits). larp accepts more spellings (`parse_vk`); `canonical_key` maps them to these.
pub const KEY_NAMES: &[&str] = &[
    "A",
    "B",
    "C",
    "D",
    "E",
    "F",
    "G",
    "H",
    "I",
    "J",
    "K",
    "L",
    "M",
    "N",
    "O",
    "P",
    "Q",
    "R",
    "S",
    "T",
    "U",
    "V",
    "W",
    "X",
    "Y",
    "Z",
    "0",
    "1",
    "2",
    "3",
    "4",
    "5",
    "6",
    "7",
    "8",
    "9",
    "Mouse1",
    "Mouse2",
    "Mouse3",
    "Mouse4",
    "Mouse5",
    "Space",
    "Shift",
    "LShift",
    "RShift",
    "Ctrl",
    "LCtrl",
    "RCtrl",
    "Alt",
    "LAlt",
    "RAlt",
    "Tab",
    "Enter",
    "Esc",
    "Backspace",
    "Up",
    "Down",
    "Left",
    "Right",
    "CapsLock",
    "Insert",
    "Delete",
    "Home",
    "End",
    "PageUp",
    "PageDown",
    "F1",
    "F2",
    "F3",
    "F4",
    "F5",
    "F6",
    "F7",
    "F8",
    "F9",
    "F10",
    "F11",
    "F12",
    "Num0",
    "Num1",
    "Num2",
    "Num3",
    "Num4",
    "Num5",
    "Num6",
    "Num7",
    "Num8",
    "Num9",
    "NumMultiply",
    "NumAdd",
    "NumSubtract",
    "NumDecimal",
    "NumDivide",
    "Minus",
    "Equals",
    "Comma",
    "Period",
    "Slash",
    "Semicolon",
    "LBracket",
    "RBracket",
    "Backslash",
    "Grave",
    "Quote",
];

/// larp's `MIN_SENS` and `MAX_SENS`.
pub const SENSITIVITY_RANGE: (f64, f64) = (0.05, 10.0);

/// vehicle_auto_center as kept (extra.rs `STARTS`, `AutoCenterMode::ini_value`): on, auto, off.
pub const AUTO_CENTER_VALUES: &[&str] = &["1", "auto", "0"];

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Profile {
    Modern,
    Classic,
    Custom,
}

impl Profile {
    pub fn as_str(self) -> &'static str {
        match self {
            Profile::Modern => "modern",
            Profile::Classic => "classic",
            Profile::Custom => "custom",
        }
    }

    /// As larp's `Profile::parse` (with its old names `default` and `gta5`).
    pub fn parse(text: &str) -> Option<Profile> {
        match text.trim().to_ascii_lowercase().as_str() {
            "modern" | "default" => Some(Profile::Modern),
            "classic" | "gta5" => Some(Profile::Classic),
            "custom" => Some(Profile::Custom),
            _ => None,
        }
    }
}

/// An action's keys as larp uses them now (empty: unbound).
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Binding {
    pub action: &'static str,
    pub keys: Vec<String>,
}

/// controls.ini as larp reads it.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ControlsView {
    pub profile: Profile,
    pub sensitivity: String,
    pub invert_y: bool,
    pub wheel_invert: bool,
    /// One of `AUTO_CENTER_VALUES`.
    pub vehicle_auto_center: String,
    pub keyboard_driving: bool,
    /// controls.ini's `enabled` as larp reads it (mouse.rs `Settings::load`): off for `0`,
    /// `false` or `off` (any case), else on, also when the key is missing. larp heeds it only
    /// with `controls = auto`; there it then plays with the controller alone.
    pub enabled: bool,
    /// Every action of `ACTIONS`, in its order.
    pub bindings: Vec<Binding>,
}

/// One edit of the controls editor.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(tag = "op", rename_all = "snake_case")]
pub enum ControlOp {
    /// Replaces the action's whole binding list; an empty list unbinds it.
    SetBinding {
        action: String,
        keys: Vec<String>,
    },
    Unbind {
        action: String,
    },
    SetProfile {
        profile: Profile,
    },
    /// sensitivity, invert_y, wheel_invert, vehicle_auto_center or keyboard_driving.
    SetOption {
        key: String,
        value: String,
    },
}

pub fn action(key: &str) -> Option<&'static Action> {
    ACTIONS.iter().find(|a| a.key == key)
}

/// mouse.rs `parse_vk`, verbatim: a key name (any case, spaces around ignored) to its virtual
/// key code.
fn parse_vk(name: &str) -> Option<u8> {
    let s = name.trim().to_ascii_uppercase();
    if s.len() == 1 {
        let b = s.as_bytes()[0];
        if b.is_ascii_alphanumeric() {
            return Some(b);
        }
    }
    if let Some(hex) = s.strip_prefix("0X") {
        if let Ok(v) = u8::from_str_radix(hex, 16) {
            return Some(v);
        }
    }
    match s.as_str() {
        "MOUSE1" | "LMB" | "LEFTMOUSE" => Some(0x01),
        "MOUSE2" | "RMB" | "RIGHTMOUSE" => Some(0x02),
        "MOUSE3" | "MMB" => Some(0x04),
        "MOUSE4" | "XBUTTON1" => Some(0x05),
        "MOUSE5" | "XBUTTON2" => Some(0x06),
        "SPACE" | "SPACEBAR" => Some(0x20),
        "SHIFT" => Some(0x10),
        "LSHIFT" | "LEFT_SHIFT" | "LEFTSHIFT" => Some(0xA0),
        "RSHIFT" | "RIGHT_SHIFT" | "RIGHTSHIFT" => Some(0xA1),
        "CTRL" | "CONTROL" => Some(0x11),
        "LCTRL" | "LCONTROL" | "LEFT_CTRL" | "LEFTCTRL" => Some(0xA2),
        "RCTRL" | "RCONTROL" | "RIGHT_CTRL" | "RIGHTCTRL" => Some(0xA3),
        "ALT" | "MENU" => Some(0x12),
        "LALT" | "LMENU" | "LEFT_ALT" | "LEFTALT" => Some(0xA4),
        "RALT" | "RMENU" | "RIGHT_ALT" | "RIGHTALT" => Some(0xA5),
        "TAB" => Some(0x09),
        "ENTER" | "RETURN" => Some(0x0D),
        "ESC" | "ESCAPE" => Some(0x1B),
        "BACKSPACE" | "BACK" => Some(0x08),
        "UP" | "ARROW_UP" => Some(0x26),
        "DOWN" | "ARROW_DOWN" => Some(0x28),
        "LEFT" | "ARROW_LEFT" => Some(0x25),
        "RIGHT" | "ARROW_RIGHT" => Some(0x27),
        "CAPSLOCK" | "CAPS" => Some(0x14),
        "INSERT" | "INS" => Some(0x2D),
        "DELETE" | "DEL" => Some(0x2E),
        "HOME" => Some(0x24),
        "END" => Some(0x23),
        "PAGEUP" | "PGUP" => Some(0x21),
        "PAGEDOWN" | "PGDN" => Some(0x22),
        "F1" => Some(0x70),
        "F2" => Some(0x71),
        "F3" => Some(0x72),
        "F4" => Some(0x73),
        "F5" => Some(0x74),
        "F6" => Some(0x75),
        "F7" => Some(0x76),
        "F8" => Some(0x77),
        "F9" => Some(0x78),
        "F10" => Some(0x79),
        "F11" => Some(0x7A),
        "F12" => Some(0x7B),
        "NUM0" | "NUMPAD0" => Some(0x60),
        "NUM1" | "NUMPAD1" => Some(0x61),
        "NUM2" | "NUMPAD2" => Some(0x62),
        "NUM3" | "NUMPAD3" => Some(0x63),
        "NUM4" | "NUMPAD4" => Some(0x64),
        "NUM5" | "NUMPAD5" => Some(0x65),
        "NUM6" | "NUMPAD6" => Some(0x66),
        "NUM7" | "NUMPAD7" => Some(0x67),
        "NUM8" | "NUMPAD8" => Some(0x68),
        "NUM9" | "NUMPAD9" => Some(0x69),
        "NUMMULTIPLY" | "NUMPADMULTIPLY" | "NUM*" => Some(0x6A),
        "NUMADD" | "NUMPADADD" | "NUMPLUS" | "NUM+" => Some(0x6B),
        "NUMSUBTRACT" | "NUMPADSUBTRACT" | "NUMMINUS" | "NUM-" => Some(0x6D),
        "NUMDECIMAL" | "NUMPADDECIMAL" | "NUM." => Some(0x6E),
        "NUMDIVIDE" | "NUMPADDIVIDE" | "NUM/" => Some(0x6F),
        "MINUS" | "-" => Some(0xBD),
        "EQUALS" | "PLUS" | "=" => Some(0xBB),
        "COMMA" | "," => Some(0xBC),
        "PERIOD" | "DOT" | "." => Some(0xBE),
        "SLASH" | "/" => Some(0xBF),
        "SEMICOLON" | ";" => Some(0xBA),
        "LBRACKET" | "[" => Some(0xDB),
        "RBRACKET" | "]" => Some(0xDD),
        "BACKSLASH" | "\\" => Some(0xDC),
        "GRAVE" | "TILDE" | "`" => Some(0xC0),
        "QUOTE" | "'" => Some(0xDE),
        _ => None,
    }
}

/// mouse.rs `vk_name`, verbatim.
fn vk_name(vk: u8) -> String {
    if vk.is_ascii_uppercase() || vk.is_ascii_digit() {
        return (vk as char).to_string();
    }
    let name = match vk {
        0x01 => "Mouse1",
        0x02 => "Mouse2",
        0x04 => "Mouse3",
        0x05 => "Mouse4",
        0x06 => "Mouse5",
        0x20 => "Space",
        0x10 => "Shift",
        0xA0 => "LShift",
        0xA1 => "RShift",
        0x11 => "Ctrl",
        0xA2 => "LCtrl",
        0xA3 => "RCtrl",
        0x12 => "Alt",
        0xA4 => "LAlt",
        0xA5 => "RAlt",
        0x09 => "Tab",
        0x0D => "Enter",
        0x1B => "Esc",
        0x08 => "Backspace",
        0x26 => "Up",
        0x28 => "Down",
        0x25 => "Left",
        0x27 => "Right",
        0x14 => "CapsLock",
        0x2D => "Insert",
        0x2E => "Delete",
        0x24 => "Home",
        0x23 => "End",
        0x21 => "PageUp",
        0x22 => "PageDown",
        0x70..=0x7B => return format!("F{}", vk - 0x70 + 1),
        0x60..=0x69 => return format!("Num{}", vk - 0x60),
        0x6A => "NumMultiply",
        0x6B => "NumAdd",
        0x6D => "NumSubtract",
        0x6E => "NumDecimal",
        0x6F => "NumDivide",
        0xBD => "Minus",
        0xBB => "Equals",
        0xBC => "Comma",
        0xBE => "Period",
        0xBF => "Slash",
        0xBA => "Semicolon",
        0xDB => "LBracket",
        0xDD => "RBracket",
        0xDC => "Backslash",
        0xC0 => "Grave",
        0xDE => "Quote",
        other => return format!("0x{other:02X}"),
    };
    name.to_string()
}

/// mouse.rs `normalize_rebind_vk`: the left and right Shift, Ctrl and Alt become the plain key.
fn fold_sides(vk: u8) -> u8 {
    match vk {
        0xA0 | 0xA1 => 0x10,
        0xA2 | 0xA3 => 0x11,
        0xA4 | 0xA5 => 0x12,
        other => other,
    }
}

/// The name larp writes for a key name it accepts (`LSHIFT` → `LShift`, `spacebar` → `Space`).
pub fn canonical_key(name: &str) -> Option<String> {
    parse_vk(name).map(vk_name)
}

/// `canonical_key`, with LShift / RShift as Shift and the same for Ctrl and Alt, as F10's
/// capture binds them.
pub fn normalize_key(name: &str) -> Option<String> {
    parse_vk(name).map(fold_sides).map(vk_name)
}

/// The file's keys (lower case) and values as larp's `parse_ini_text` reads them.
fn entries(text: &str) -> HashMap<String, String> {
    let mut out = HashMap::new();
    for line in text.trim_start_matches('\u{feff}').lines() {
        let t = line.split([';', '#']).next().unwrap_or("").trim();
        if t.is_empty() || t.starts_with('[') {
            continue;
        }
        if let Some((k, v)) = t.split_once('=') {
            let key = k.trim().to_ascii_lowercase();
            let val = v.trim();
            if !key.is_empty() && !val.is_empty() {
                out.insert(key, val.to_string());
            }
        }
    }
    out
}

/// A binding value's keys: `none` / `unbound` is empty; None when no name in it is known
/// (larp then falls back to the default).
fn keys_of(value: &str) -> Option<Vec<String>> {
    let t = value.trim();
    if t.eq_ignore_ascii_case("none") || t.eq_ignore_ascii_case("unbound") {
        return Some(Vec::new());
    }
    let names: Vec<String> = t.split(',').filter_map(canonical_key).collect();
    (!names.is_empty()).then_some(names)
}

/// Every binding key with its built-in default: the actions, then the extras.
fn binding_defaults() -> impl Iterator<Item = (&'static str, &'static [&'static str], &'static str)> {
    ACTIONS.iter().map(|a| (a.key, a.aliases, a.default)).chain(EXTRAS.iter().map(|(k, d)| (*k, &[] as &[&str], *d)))
}

/// Every controls.ini key that binds a key (larp's `binding_key_names`).
fn is_binding_key(key: &str) -> bool {
    binding_defaults().any(|(k, aliases, _)| k.eq_ignore_ascii_case(key) || aliases.iter().any(|a| a.eq_ignore_ascii_case(key)))
}

/// The keys of binding `key` in `e` (its own name first, then its aliases, as F10 shows it),
/// else its default.
fn resolve(e: &HashMap<String, String>, key: &str, aliases: &[&str], default: &str) -> Vec<String> {
    std::iter::once(key)
        .chain(aliases.iter().copied())
        .find_map(|k| e.get(k).and_then(|v| keys_of(v)))
        .unwrap_or_else(|| keys_of(default).unwrap_or_default())
}

/// What every binding key does under `e`, for comparing layouts (larp's `build_bindings` ==).
fn layout(e: &HashMap<String, String>) -> Vec<Vec<String>> {
    binding_defaults().map(|(k, aliases, d)| resolve(e, k, aliases, d)).collect()
}

fn classic_entries() -> HashMap<String, String> {
    CLASSIC.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect()
}

/// `e` with the Classic keys of `PRESET_ADDITIONS` it lacks.
fn with_additions(e: &HashMap<String, String>) -> HashMap<String, String> {
    let mut filled = e.clone();
    for (k, v) in CLASSIC {
        if PRESET_ADDITIONS.contains(k) && !filled.contains_key(*k) {
            filled.insert(k.to_string(), v.to_string());
        }
    }
    filled
}

fn matches_classic(e: &HashMap<String, String>) -> bool {
    layout(&classic_entries()) == layout(&with_additions(e))
}

fn matches_modern(e: &HashMap<String, String>) -> bool {
    layout(&HashMap::new()) == layout(e)
}

/// larp's `infer_profile` (without its recognition of Classic layouts of older larp builds).
fn infer_profile(e: &HashMap<String, String>) -> Profile {
    let no_bindings = || !e.keys().any(|k| is_binding_key(k));
    let classic = || no_bindings() || matches_classic(e);
    match e.get("profile").and_then(|v| Profile::parse(v)) {
        Some(Profile::Classic) | None if classic() => Profile::Classic,
        Some(Profile::Modern) | None if matches_modern(e) => Profile::Modern,
        _ => Profile::Custom,
    }
}

fn on_off(v: &str) -> bool {
    v == "1" || v.eq_ignore_ascii_case("true") || v.eq_ignore_ascii_case("on")
}

/// larp's `AutoCenterMode::parse`, as its `ini_value`.
fn auto_center(v: &str) -> Option<&'static str> {
    match v.trim().to_ascii_lowercase().as_str() {
        "auto" | "delay" | "pc" => Some("auto"),
        "0" | "off" | "false" | "no" => Some("0"),
        "1" | "on" | "true" | "yes" => Some("1"),
        _ => None,
    }
}

/// controls.ini's text as larp reads it ("" for a missing file). A Classic file shows the
/// Classic preset (larp applies it at its start when the file lacks it).
pub fn load(text: &str) -> ControlsView {
    let e = entries(text);
    let profile = infer_profile(&e);
    let source = if profile == Profile::Classic { classic_entries() } else { e.clone() };
    let bindings = ACTIONS.iter().map(|a| Binding { action: a.key, keys: resolve(&source, a.key, a.aliases, a.default) }).collect();
    let sensitivity = e
        .get("sensitivity")
        .or_else(|| e.get("mouse_sensitivity"))
        .filter(|s| s.parse::<f32>().is_ok_and(|v| v.is_finite() && v >= 0.01))
        .cloned()
        .unwrap_or_else(|| "1".into());
    ControlsView {
        profile,
        sensitivity,
        invert_y: e.get("invert_y").is_some_and(|v| on_off(v)),
        wheel_invert: e.get("wheel_invert").is_some_and(|v| on_off(v)),
        vehicle_auto_center: e.get("vehicle_auto_center").and_then(|v| auto_center(v)).unwrap_or("1").into(),
        keyboard_driving: e.get("keyboard_driving").map_or(profile == Profile::Classic, |v| on_off(v)),
        enabled: e.get("enabled").is_none_or(|v| !(v == "0" || v.eq_ignore_ascii_case("false") || v.eq_ignore_ascii_case("off"))),
        bindings,
    }
}

fn set(text: &str, pairs: &[(&str, &str)]) -> String {
    let changes: Vec<_> = pairs.iter().map(|(k, v)| (String::new(), k.to_string(), v.to_string())).collect();
    ini::set_values(text, &changes)
}

/// Makes `profile` the file's profile, as F10 does: Modern removes every binding line
/// (comments stay); Classic leaves exactly the `CLASSIC` lines (rewritten where they are,
/// the missing ones added). Other lines stay, so applying a profile twice changes nothing.
pub fn apply_profile(text: &str, profile: Profile) -> String {
    let mut out = text.to_string();
    match profile {
        Profile::Modern => out = ini::remove_key_lines(&out, |_, k| is_binding_key(k)),
        Profile::Classic => {
            let kept = |s: &str, k: &str| s.is_empty() && CLASSIC.iter().any(|(c, _)| *c == k);
            out = ini::remove_key_lines(&out, |s, k| is_binding_key(k) && !kept(s, k));
            out = set(&out, CLASSIC);
        }
        Profile::Custom => {}
    }
    set(&out, &[("profile", profile.as_str())])
}

/// Replaces the binding list of `action` with `keys` (normalized; an empty list writes `none`)
/// and makes the profile custom. Lines of its older names, or of its name in other case, go.
/// Err (in `lang`) for an unknown action or key name, or more than one key for an action
/// larp reads only the first key of (`first_key_only`).
pub fn set_binding(lang: &str, text: &str, action: &str, keys: &[String]) -> Result<String, String> {
    let a = self::action(action).ok_or_else(|| trf(lang, "err.unknown_action", &[("action", action)]))?;
    let mut names: Vec<String> = Vec::new();
    for k in keys {
        let n = normalize_key(k).ok_or_else(|| trf(lang, "err.invalid_key", &[("key", k)]))?;
        if !names.contains(&n) {
            names.push(n);
        }
    }
    if a.first_key_only && names.len() > 1 {
        // larp would use only the first one
        return Err(trf(lang, "err.single_key", &[("action", a.key)]));
    }
    let value = if names.is_empty() { "none".to_string() } else { names.join(", ") };
    let out = ini::remove_key_lines(text, |_, k| {
        (k.eq_ignore_ascii_case(a.key) && k != a.key) || a.aliases.iter().any(|al| al.eq_ignore_ascii_case(k))
    });
    Ok(set(&out, &[(a.key, &value), ("profile", Profile::Custom.as_str())]))
}

/// A decimal number as larp's rows write it: digits, optionally a point and digits.
pub fn decimal(v: &str) -> Option<f64> {
    let (int, frac) = v.split_once('.').unwrap_or((v, "0"));
    let digits = |s: &str| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit());
    (digits(int) && digits(frac)).then(|| v.parse().ok()).flatten()
}

/// Sets one of the options (sensitivity 0.05–10; invert_y, wheel_invert, keyboard_driving,
/// enabled 0 or 1; vehicle_auto_center 1, auto or 0). The profile stays. Err (in `lang`)
/// otherwise. `enabled` is written as larp's F10 toggle writes it (`set_live_enabled`: 1 or 0);
/// lines of the key in other case or under a section go, so the written line is the one larp
/// reads.
pub fn set_option(lang: &str, text: &str, key: &str, value: &str) -> Result<String, String> {
    let allowed: &[&str] = match key {
        "sensitivity" => {
            let (min, max) = SENSITIVITY_RANGE;
            if !decimal(value).is_some_and(|v| (min..=max).contains(&v)) {
                return Err(trf(
                    lang,
                    "err.invalid_decimal_range",
                    &[("key", key), ("value", value), ("min", &min.to_string()), ("max", &max.to_string())],
                ));
            }
            let out = ini::remove_key_lines(text, |_, k| k.eq_ignore_ascii_case("mouse_sensitivity"));
            return Ok(set(&out, &[(key, value)]));
        }
        "invert_y" | "wheel_invert" | "keyboard_driving" | "enabled" => &["0", "1"],
        "vehicle_auto_center" => AUTO_CENTER_VALUES,
        _ => return Err(trf(lang, "err.unknown_option", &[("key", key)])),
    };
    if !allowed.contains(&value) {
        return Err(trf(lang, "err.invalid_allowed", &[("key", key), ("value", value), ("allowed", &allowed.join(", "))]));
    }
    let out = if key == "enabled" {
        // larp ignores sections: a line under one would come later and win
        ini::remove_key_lines(text, |sec, k| k.eq_ignore_ascii_case(key) && (k != key || !sec.is_empty()))
    } else {
        text.to_string()
    };
    Ok(set(&out, &[(key, value)]))
}

/// The other actions of `action`'s layer that `key` is bound to (sides folded: LShift meets
/// Shift). The editor's `ctlConflicts` (ui/controls.js) does the same on the shown view; this
/// is its reference for the tests (both presets free of conflicts).
#[cfg(test)]
pub fn conflicts(view: &ControlsView, action: &str, key: &str) -> Vec<&'static str> {
    let (Some(a), Some(k)) = (self::action(action), normalize_key(key)) else {
        return Vec::new();
    };
    view.bindings
        .iter()
        .filter(|b| b.action != a.key && self::action(b.action).is_some_and(|o| o.layer == a.layer))
        .filter(|b| b.keys.iter().any(|x| normalize_key(x).as_deref() == Some(k.as_str())))
        .map(|b| b.action)
        .collect()
}

/// The text as larp holds it after reading it (`load_profile` and the keyboard_driving
/// default): a Classic file without the preset gets it, an older Classic file the newer keys,
/// and a missing keyboard_driving its value. An edit starts from this, so that what larp used
/// stays (it is written only together with a change).
pub fn prepare(text: &str) -> String {
    let e = entries(text);
    let profile = infer_profile(&e);
    let mut out = text.to_string();
    if profile == Profile::Classic {
        if matches_classic(&e) {
            let missing: Vec<(&str, &str)> =
                CLASSIC.iter().filter(|(k, _)| PRESET_ADDITIONS.contains(k) && !e.contains_key(*k)).copied().collect();
            out = set(&out, &missing);
        } else {
            out = apply_profile(&out, Profile::Classic);
        }
    }
    if !e.contains_key("keyboard_driving") {
        let on = if profile == Profile::Classic { "1" } else { "0" };
        out = set(&out, &[("keyboard_driving", on)]);
    }
    out
}

/// The text a new controls.ini starts from: the install's controls.example.ini verbatim (each
/// larp release ships one that matches its own no-file default: v1.2.3 Modern, main
/// Classic), else an empty file (larp main's default).
pub fn new_file_base(example: Option<&str>) -> String {
    example.unwrap_or("").trim_start_matches('\u{feff}').to_string()
}

/// controls.ini's text, or for a missing file the text a first save starts from
/// (`new_file_base`), so the view shows what larp plays.
fn current_text(lang: &str, install: &Path) -> Result<String, String> {
    let path = stores::store_path(install, Store::Controls);
    let read = |p: &Path, file: &str| stores::read_or_empty(p).map_err(|e| stores::file_err(lang, "err.read_file", file, e));
    if path.is_file() {
        return read(&path, FILE);
    }
    let example = install.join(EXAMPLE_FILE);
    let example = if example.is_file() { Some(read(&example, EXAMPLE_FILE)?) } else { None };
    Ok(new_file_base(example.as_deref()))
}

/// Applies `ops` in order. Err (in `lang`) at the first invalid one; nothing is half-applied,
/// as the caller writes only an Ok text.
pub fn apply_ops(lang: &str, text: &str, ops: &[ControlOp]) -> Result<String, String> {
    let mut out = text.to_string();
    for op in ops {
        out = match op {
            ControlOp::SetBinding { action, keys } => set_binding(lang, &out, action, keys)?,
            ControlOp::Unbind { action } => set_binding(lang, &out, action, &[])?,
            ControlOp::SetProfile { profile } => apply_profile(&out, *profile),
            ControlOp::SetOption { key, value } => set_option(lang, &out, key, value)?,
        };
    }
    Ok(out)
}

/// The view of `<install>\controls.ini` and whether the file exists. A missing file is never
/// created here; its view is what the install's controls.example.ini implies (else larp
/// main's no-file default). Err (in `lang`) when a file cannot be read.
pub fn load_file(lang: &str, install: &Path) -> Result<(ControlsView, bool), String> {
    let text = current_text(lang, install)?;
    Ok((load(&text), stores::store_path(install, Store::Controls).is_file()))
}

/// Applies `ops` to `<install>\controls.ini` and writes it when its text changes; a missing
/// file is created then (from `new_file_base`). The caller checks that larp does not run.
/// Returns the new view. Err (in `lang`) for an invalid op (nothing written) or an I/O error.
pub fn save(lang: &str, install: &Path, ops: &[ControlOp]) -> Result<ControlsView, String> {
    let path = stores::store_path(install, Store::Controls);
    let text = current_text(lang, install)?;
    let base = prepare(&text);
    let new = apply_ops(lang, &base, ops)?;
    if new != base {
        crate::durable::write_atomic(&path, new.as_bytes()).map_err(|e| stores::file_err(lang, "err.write_file", FILE, e))?;
    }
    Ok(load(&new))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn keys(v: &[&str]) -> Vec<String> {
        v.iter().map(|s| s.to_string()).collect()
    }

    fn bound<'a>(view: &'a ControlsView, action: &str) -> &'a [String] {
        &view.bindings.iter().find(|b| b.action == action).unwrap().keys
    }

    /// The start of larp v1.2.3's controls.example.ini (the bundled install's; Modern bindings,
    /// keyboard_driving = 0, v1.2.3's no-file default), CRLF as shipped. Main's example
    /// (ffc3e9c) is Classic instead.
    const EXAMPLE: &str = "; Optional custom Mouse & Keyboard configuration\r\n\
        ; profile = modern\r\n\
        \r\n\
        sensitivity = 1.0\r\n\
        invert_y = 0\r\n\
        wheel_invert = 0\r\n\
        vehicle_auto_center = 1\r\n\
        keyboard_driving = 0\r\n\
        \r\n\
        ; Movement (Left Stick)\r\n\
        move_up = W\r\n\
        move_down = S\r\n\
        move_left = A\r\n\
        move_right = D\r\n\
        \r\n\
        ; Actions\r\n\
        sprint = SHIFT\r\n\
        confirm = ENTER\r\n\
        jump = SPACE\r\n\
        ; melee = Mouse4\r\n\
        map = M\r\n";

    #[test]
    fn actions_count_40_and_defaults_match() {
        // mouse.rs CONTROLS at ffc3e9c has 40 entries
        assert_eq!(ACTIONS.len(), 40);
        let default = |k: &str| action(k).unwrap().default;
        assert_eq!(default("move_up"), "W");
        assert_eq!(default("jump"), "Space");
        assert_eq!(default("sprint"), "Shift");
        assert_eq!(default("crouch"), "Ctrl");
        assert_eq!(default("focus"), "CapsLock");
        assert_eq!(default("menu"), "Esc");
        assert_eq!(default("right_stick_mouse"), "Alt");
        assert_eq!(default("flight_gear"), "none");
        assert_eq!(ACTIONS[0].key, "move_up");
        assert_eq!(ACTIONS[39].key, "flight_gear");
        let mut seen = std::collections::HashSet::new();
        for a in ACTIONS {
            assert!(seen.insert(a.key), "duplicate {}", a.key);
            assert!(GROUPS.contains(&a.group), "{}", a.key);
            // every default is a name larp writes (or none)
            assert!(a.default == "none" || KEY_NAMES.contains(&a.default), "{}", a.key);
        }
        let first_only: Vec<_> = ACTIONS.iter().filter(|a| a.first_key_only).map(|a| a.key).collect();
        assert_eq!(
            first_only,
            ["move_up", "move_down", "move_left", "move_right", "shoot_key", "aim_key", "handbrake", "right_stick_mouse"]
        );
        // every classic key is an action or an extra, and every value parses
        for (k, v) in CLASSIC {
            assert!(action(k).is_some() || EXTRAS.iter().any(|(e, _)| e == k), "{k}");
            for part in v.split(',') {
                let p = part.trim();
                assert!(p == "none" || canonical_key(p).is_some(), "{k} = {v}");
            }
        }
    }

    #[test]
    fn key_names_round_trip() {
        for name in KEY_NAMES {
            assert_eq!(canonical_key(name).as_deref(), Some(*name));
            assert_eq!(canonical_key(&name.to_ascii_lowercase()).as_deref(), Some(*name));
        }
        assert_eq!(canonical_key("SPACEBAR").as_deref(), Some("Space"));
        assert_eq!(canonical_key(" xbutton1 ").as_deref(), Some("Mouse4"));
        assert_eq!(canonical_key("NUM+").as_deref(), Some("NumAdd"));
        assert_eq!(canonical_key("0x41").as_deref(), Some("A"));
        assert_eq!(canonical_key("LSHIFT").as_deref(), Some("LShift"));
    }

    #[test]
    fn normalize_lshift() {
        assert_eq!(normalize_key("LShift").as_deref(), Some("Shift"));
        assert_eq!(normalize_key("rshift").as_deref(), Some("Shift"));
        assert_eq!(normalize_key("RIGHT_CTRL").as_deref(), Some("Ctrl"));
        assert_eq!(normalize_key("LAlt").as_deref(), Some("Alt"));
        assert_eq!(normalize_key("ralt").as_deref(), Some("Alt"));
        assert_eq!(normalize_key("space").as_deref(), Some("Space"));
        assert_eq!(normalize_key("mouse5").as_deref(), Some("Mouse5"));
        assert_eq!(normalize_key("w").as_deref(), Some("W"));
        assert_eq!(normalize_key("Hyper"), None);
        assert_eq!(normalize_key(""), None);
    }

    #[test]
    fn set_binding_marks_custom() {
        let out = set_binding("en", EXAMPLE, "jump", &keys(&["lshift", "Mouse4"])).unwrap();
        assert!(out.contains("jump = Shift, Mouse4\r\n"), "{out}");
        assert!(out.contains("profile = custom\r\n"), "{out}");
        // the rest stays, comments and line endings included
        assert_eq!(out.matches("jump =").count(), 1);
        assert!(out.contains("; Movement (Left Stick)\r\nmove_up = W\r\n"));
        assert!(!out.contains("\n\n") && !out.replace("\r\n", "").contains('\n'));
        let v = load(&out);
        assert_eq!(v.profile, Profile::Custom);
        assert_eq!(bound(&v, "jump"), ["Shift", "Mouse4"]);
        // an alias line goes: larp would read either
        let out = set_binding("en", "a = Enter\nsprint = Shift\n", "sprint", &keys(&["E"])).unwrap();
        assert!(!out.contains("a = Enter"), "{out}");
        assert!(out.contains("sprint = E\n"), "{out}");
        // a key in other case is replaced, not duplicated
        let out = set_binding("en", "Move_Up = W\n", "move_up", &keys(&["Up"])).unwrap();
        assert_eq!(load(&out).bindings[0].keys, ["Up"]);
        assert!(!out.contains("Move_Up"), "{out}");
    }

    #[test]
    fn unbind_writes_none() {
        let out = set_binding("en", EXAMPLE, "sprint", &[]).unwrap();
        assert!(out.contains("sprint = none\r\n"), "{out}");
        assert!(out.contains("profile = custom"));
        let v = load(&out);
        assert!(bound(&v, "sprint").is_empty());
        let out = apply_ops("en", EXAMPLE, &[ControlOp::Unbind { action: "jump".into() }]).unwrap();
        assert!(out.contains("jump = none\r\n"), "{out}");
        // "unbound" reads as none too
        assert!(bound(&load("walk = unbound\nprofile = custom\n"), "walk").is_empty());
    }

    #[test]
    fn modern_removes_bindings_keeps_comments() {
        let out = apply_profile(EXAMPLE, Profile::Modern);
        for k in ["move_up", "move_down", "sprint", "confirm", "jump", "map"] {
            assert!(!out.contains(&format!("{k} =")), "{k}: {out}");
        }
        assert!(out.contains("; Movement (Left Stick)\r\n"));
        assert!(out.contains("; Actions\r\n; melee = Mouse4\r\n"));
        assert!(out.contains("sensitivity = 1.0\r\n") && out.contains("keyboard_driving = 0\r\n"));
        // set_values adds the key after the last key line left
        assert!(out.contains("keyboard_driving = 0\r\nprofile = modern\r\n"), "{out}");
        let v = load(&out);
        assert_eq!(v.profile, Profile::Modern);
        for a in ACTIONS {
            let want: Vec<String> = if a.default == "none" { vec![] } else { vec![a.default.to_string()] };
            assert_eq!(bound(&v, a.key), want, "{}", a.key);
        }
    }

    #[test]
    fn classic_writes_preset() {
        let out = apply_profile(EXAMPLE, Profile::Classic);
        for (k, v) in CLASSIC {
            assert_eq!(out.matches(&format!("\n{k} = ")).count(), 1, "{k}");
            assert!(out.contains(&format!("{k} = {v}\r\n")), "{k}");
        }
        assert!(out.contains("profile = classic\r\n"));
        assert!(out.contains("; Movement (Left Stick)\r\n"));
        let v = load(&out);
        assert_eq!(v.profile, Profile::Classic);
        assert_eq!(bound(&v, "sprint"), ["Space"]);
        assert_eq!(bound(&v, "enter_vehicle"), ["F", "E"]);
        assert!(bound(&v, "interact").is_empty());
        // a second time changes nothing (no rewrite of an unchanged file)
        assert_eq!(apply_profile(&out, Profile::Classic), out);
        assert_eq!(apply_profile(&apply_profile(EXAMPLE, Profile::Modern), Profile::Modern), apply_profile(EXAMPLE, Profile::Modern));
        // classic, then one change: custom with the other classic keys kept
        let out = set_binding("en", &out, "jump", &keys(&["Mouse3"])).unwrap();
        let v = load(&out);
        assert_eq!(v.profile, Profile::Custom);
        assert_eq!(bound(&v, "sprint"), ["Space"]);
    }

    #[test]
    fn profile_inference_as_larp() {
        // no file or no bindings: Classic (larp's default), with keyboard driving on
        let v = load("");
        assert_eq!(v.profile, Profile::Classic);
        assert!(v.keyboard_driving);
        assert_eq!(bound(&v, "sprint"), ["Space"]);
        assert_eq!(v.sensitivity, "1");
        assert_eq!(v.vehicle_auto_center, "1");
        // the stock example (built-in bindings, no profile line): Modern
        let v = load(EXAMPLE);
        assert_eq!(v.profile, Profile::Modern);
        assert!(!v.keyboard_driving);
        // some other binding without a profile line: Custom
        assert_eq!(load("jump = G\n").profile, Profile::Custom);
        // profile = classic with older files lacking the additions is still Classic
        let old: String =
            CLASSIC.iter().filter(|(k, _)| !PRESET_ADDITIONS.contains(k)).map(|(k, v)| format!("{k} = {v}\n")).collect::<String>()
                + "profile = classic\n";
        let v = load(&old);
        assert_eq!(v.profile, Profile::Classic);
        assert_eq!(bound(&v, "left_stick_drag"), ["Mouse4"]);
        // classic named but edited: Custom
        assert_eq!(load(&format!("{old}jump = G\n")).profile, Profile::Custom);
        // options
        let v = load("sensitivity = 2.5 ; fast\ninvert_y = on\nwheel_invert = 1\nvehicle_auto_center = delay\nkeyboard_driving = 0\n");
        assert_eq!(v.sensitivity, "2.5");
        assert!(v.invert_y && v.wheel_invert && !v.keyboard_driving);
        assert_eq!(v.vehicle_auto_center, "auto");
        assert_eq!(load("vehicle_auto_center = off\n").vehicle_auto_center, "0");
        assert_eq!(load("mouse_sensitivity = 0.5\n").sensitivity, "0.5");
    }

    #[test]
    fn conflict_detected() {
        let v = load(EXAMPLE);
        assert_eq!(conflicts(&v, "interact", "space"), ["jump"]);
        assert_eq!(conflicts(&v, "interact", "LShift"), ["sprint"]);
        // the action's own key is no conflict, nor a key used only on another layer
        assert!(conflicts(&v, "jump", "Space").is_empty());
        assert!(conflicts(&v, "flight_fire", "Space").is_empty());
        assert_eq!(conflicts(&v, "horn", "Space"), ["handbrake"]);
        assert!(conflicts(&v, "interact", "K").is_empty());
        // neither preset conflicts with itself
        for text in [String::new(), apply_profile("", Profile::Modern)] {
            let v = load(&text);
            for b in &v.bindings {
                for k in &b.keys {
                    assert!(conflicts(&v, b.action, k).is_empty(), "{} {k}", b.action);
                }
            }
        }
    }

    #[test]
    fn single_key_actions_take_one_key() {
        for a in ACTIONS.iter().filter(|a| a.first_key_only) {
            let e = set_binding("de", EXAMPLE, a.key, &keys(&["K", "L"])).unwrap_err();
            assert!(e.contains(a.key), "{e}");
            assert_ne!(e, crate::i18n::trf("en", "err.single_key", &[("action", a.key)]), "translated");
            assert!(set_binding("en", EXAMPLE, a.key, &keys(&["K"])).is_ok());
            assert!(set_binding("en", EXAMPLE, a.key, &[]).is_ok(), "unbinding is fine");
        }
        // the same key twice (after folding) is one key
        assert!(set_binding("en", EXAMPLE, "handbrake", &keys(&["LShift", "RShift"])).is_ok());
        // other actions take lists
        assert!(set_binding("en", EXAMPLE, "jump", &keys(&["K", "L"])).is_ok());
        // neither preset puts two keys on such an action
        for (k, v) in CLASSIC {
            if action(k).is_some_and(|a| a.first_key_only) {
                assert!(!v.contains(','), "{k}");
            }
        }
    }

    #[test]
    fn invalid_key_rejected() {
        let e = set_binding("en", EXAMPLE, "jump", &keys(&["Space", "Hyper"])).unwrap_err();
        assert!(e.contains("Hyper"), "{e}");
        let e = set_binding("de", EXAMPLE, "fly", &keys(&["Space"])).unwrap_err();
        assert!(e.contains("fly"), "{e}");
        assert!(set_binding("en", EXAMPLE, "jump", &keys(&["Space\r\nmap = none"])).is_err());
        // nothing half-applied: a bad op anywhere fails the whole list
        let ops = [
            ControlOp::SetBinding { action: "jump".into(), keys: keys(&["G"]) },
            ControlOp::SetOption { key: "sensitivity".into(), value: "11".into() },
        ];
        assert!(apply_ops("en", EXAMPLE, &ops).is_err());
    }

    #[test]
    fn options_validated() {
        let ok = |k: &str, v: &str| set_option("en", "", k, v).map(|t| load(&t));
        assert_eq!(ok("sensitivity", "0.05").unwrap().sensitivity, "0.05");
        assert_eq!(ok("sensitivity", "10").unwrap().sensitivity, "10");
        for bad in ["0.04", "10.5", "abc", "", "-1", "1e1", "nan"] {
            assert!(ok("sensitivity", bad).is_err(), "{bad}");
        }
        for v in AUTO_CENTER_VALUES {
            assert_eq!(ok("vehicle_auto_center", v).unwrap().vehicle_auto_center, *v);
        }
        assert!(ok("vehicle_auto_center", "on").is_err());
        assert!(ok("invert_y", "1").unwrap().invert_y);
        assert!(ok("wheel_invert", "2").is_err());
        assert!(!ok("keyboard_driving", "0").unwrap().keyboard_driving);
        assert!(ok("profile", "classic").is_err(), "profiles go through SetProfile");
        assert!(ok("jump", "Space").is_err());
        // mouse_sensitivity (an older name) is replaced
        let out = set_option("en", "mouse_sensitivity = 3\n", "sensitivity", "2").unwrap();
        assert_eq!(out, "sensitivity = 2\n");
        // an option does not make the profile custom
        let out = set_option("en", EXAMPLE, "invert_y", "1").unwrap();
        assert!(!out.contains("\nprofile = "), "{out}");
        assert_eq!(load(&out).profile, Profile::Modern);
    }

    #[test]
    fn prepare_materializes_what_larp_loads() {
        // a file without bindings is Classic to larp: changing one binding keeps the others
        let base = prepare("sensitivity = 2\n");
        assert!(base.contains("sprint = SPACE\n") && base.contains("profile = classic\n"));
        assert!(base.contains("keyboard_driving = 1\n"));
        let out = apply_ops("en", &base, &[ControlOp::SetBinding { action: "jump".into(), keys: keys(&["G"]) }]).unwrap();
        let v = load(&out);
        assert_eq!(v.profile, Profile::Custom);
        assert_eq!(bound(&v, "sprint"), ["Space"]);
        assert!(v.keyboard_driving);
        // a Modern file only gets keyboard_driving pinned when it lacks it
        assert_eq!(prepare(EXAMPLE), EXAMPLE);
        let modern = apply_profile("", Profile::Modern);
        assert_eq!(prepare(&modern), format!("{modern}keyboard_driving = 0\n"));
        // an old Classic file gets the newer keys, and nothing else changes
        let old: String =
            CLASSIC.iter().filter(|(k, _)| !PRESET_ADDITIONS.contains(k)).map(|(k, v)| format!("{k} = {v}\n")).collect::<String>()
                + "keyboard_driving = 1\nprofile = classic\n";
        let filled = prepare(&old);
        assert!(filled.starts_with(&old), "{filled}");
        assert!(filled.contains("left_stick_drag = MOUSE4\n") && filled.contains("flight_gear = G\n"));
        assert_eq!(load(&filled), load(&old));
    }

    #[test]
    fn new_file_is_the_example_verbatim() {
        // each release's example matches its own no-file default, so it is copied as it is
        assert_eq!(new_file_base(Some(EXAMPLE)), EXAMPLE);
        assert_eq!(new_file_base(Some(&format!("\u{feff}{EXAMPLE}"))), EXAMPLE);
        assert_eq!(load(&new_file_base(Some(EXAMPLE))).profile, Profile::Modern);
        // no example: an empty file (larp main's no-file default, Classic)
        assert_eq!(new_file_base(None), "");
        assert_eq!(load(&new_file_base(None)).profile, Profile::Classic);
    }

    fn temp_install(name: &str) -> std::path::PathBuf {
        let d = std::env::temp_dir().join(format!("larp-launcher-controls-{}-{}", name, std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn load_never_creates_and_save_creates_from_example() {
        let d = temp_install("create");
        let ini = d.join("controls.ini");
        // no file, no example: main's no-file default (Classic)
        let (v, exists) = load_file("en", &d).unwrap();
        assert!(!exists && !ini.exists());
        assert_eq!(v.profile, Profile::Classic);
        // a change that changes nothing writes nothing
        save("en", &d, &[ControlOp::SetProfile { profile: Profile::Classic }]).unwrap();
        assert!(!ini.exists());
        // with the install's example (v1.2.3's: Modern), the view shows what it implies
        std::fs::write(d.join("controls.example.ini"), EXAMPLE).unwrap();
        let (v, exists) = load_file("en", &d).unwrap();
        assert!(!exists && !ini.exists());
        assert_eq!(v, load(EXAMPLE));
        assert_eq!(v.profile, Profile::Modern);
        assert!(!v.keyboard_driving);
        // the first save copies the example verbatim, then applies the change
        let v = save("en", &d, &[ControlOp::SetOption { key: "invert_y".into(), value: "1".into() }]).unwrap();
        let text = std::fs::read_to_string(&ini).unwrap();
        assert_eq!(text, EXAMPLE.replace("invert_y = 0", "invert_y = 1"));
        assert!(v.invert_y && !v.keyboard_driving);
        assert_eq!(v.profile, Profile::Modern);
        assert_eq!(load_file("en", &d).unwrap(), (v, true));
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn save_without_example_and_unchanged_not_rewritten() {
        let d = temp_install("plain");
        let ini = d.join("controls.ini");
        let v = save("en", &d, &[ControlOp::SetProfile { profile: Profile::Modern }]).unwrap();
        assert_eq!(v.profile, Profile::Modern);
        // keyboard driving stays on, as larp played without the file
        assert_eq!(std::fs::read_to_string(&ini).unwrap(), "profile = modern\nkeyboard_driving = 1\n");
        // the same again: the file is not touched (a read-only file would fail a write)
        let mut perm = std::fs::metadata(&ini).unwrap().permissions();
        perm.set_readonly(true);
        std::fs::set_permissions(&ini, perm.clone()).unwrap();
        save("en", &d, &[ControlOp::SetProfile { profile: Profile::Modern }]).unwrap();
        // an invalid op writes nothing either
        assert!(save("en", &d, &[ControlOp::Unbind { action: "nope".into() }]).is_err());
        #[allow(clippy::permissions_set_readonly_false)]
        perm.set_readonly(false);
        std::fs::set_permissions(&ini, perm).unwrap();
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn ops_in_order() {
        let ops = [
            ControlOp::SetProfile { profile: Profile::Modern },
            ControlOp::SetBinding { action: "jump".into(), keys: keys(&["G"]) },
            ControlOp::SetOption { key: "invert_y".into(), value: "1".into() },
        ];
        let v = load(&apply_ops("en", EXAMPLE, &ops).unwrap());
        assert_eq!(v.profile, Profile::Custom);
        assert_eq!(bound(&v, "jump"), ["G"]);
        assert_eq!(bound(&v, "sprint"), ["Shift"]);
        assert!(v.invert_y);
        let op: ControlOp = serde_json::from_str(r#"{"op":"set_binding","action":"jump","keys":["G"]}"#).unwrap();
        assert_eq!(op, ops[1]);
        let op: ControlOp = serde_json::from_str(r#"{"op":"set_profile","profile":"classic"}"#).unwrap();
        assert_eq!(op, ControlOp::SetProfile { profile: Profile::Classic });
        let op: ControlOp = serde_json::from_str(r#"{"op":"unbind","action":"walk"}"#).unwrap();
        assert_eq!(op, ControlOp::Unbind { action: "walk".into() });
        assert!(serde_json::from_str::<ControlOp>(r#"{"op":"set_profile","profile":"x"}"#).is_err());
    }

    // ---- ui/controls.js ----

    fn controls_js() -> String {
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("ui").join("controls.js");
        std::fs::read_to_string(path).expect("ui/controls.js")
    }

    /// The text between `start` and the next `end` in `src`, once (the table must be unique).
    fn js_block<'a>(src: &'a str, start: &str, end: &str) -> &'a str {
        let at = src.find(start).unwrap_or_else(|| panic!("{start} missing in ui/controls.js"));
        assert_eq!(src.matches(start).count(), 1, "{start} twice in ui/controls.js");
        let body = &src[at + start.len()..];
        &body[..body.find(end).unwrap_or_else(|| panic!("{start} not closed by {end}"))]
    }

    /// The double-quoted string literals of a JS snippet (no escapes are used in the tables,
    /// except `\` for the backslash).
    fn js_strings(block: &str) -> Vec<String> {
        let mut out = Vec::new();
        let mut rest = block;
        while let Some(open) = rest.find('"') {
            let tail = &rest[open + 1..];
            let close = tail.find('"').expect("unclosed string");
            out.push(tail[..close].replace("\\\\", "\\"));
            rest = &tail[close + 1..];
        }
        out
    }

    /// ui/controls.js's `KEY_NAMES` is controls::KEY_NAMES: same names, same order.
    #[test]
    fn ui_key_names_match() {
        let src = controls_js();
        let names = js_strings(js_block(&src, "const KEY_NAMES = [", "];"));
        assert_eq!(names, KEY_NAMES.iter().map(|s| s.to_string()).collect::<Vec<_>>());
    }

    /// Every name of KEY_NAMES can be captured: a browser key code or mouse button gives it
    /// (`CODE_NAMES`, `MOUSE_NAMES`, `EXTRA_NAMES` for keys the overlay binds by a button), or
    /// it is what larp makes of one (LShift → Shift). Every name the tables give is a KEY_NAMES
    /// entry.
    #[test]
    fn ui_capture_reaches_every_key_name() {
        let src = controls_js();
        let codes = js_block(&src, "const CODE_NAMES = {", "};");
        // `Code: "Name",` pairs: the values are every second literal after a colon
        let mut given: Vec<String> = Vec::new();
        for line in codes.lines() {
            for pair in line.split(',') {
                if let Some((_, v)) = pair.split_once(':') {
                    given.extend(js_strings(v));
                }
            }
        }
        assert!(given.len() > 90, "only {} codes parsed", given.len());
        given.extend(js_strings(js_block(&src, "const MOUSE_NAMES = [", "];")));
        given.extend(js_strings(js_block(&src, "const EXTRA_NAMES = [", "];")));
        for g in &given {
            assert!(KEY_NAMES.contains(&g.as_str()), "{g} is no larp key name");
        }
        let reached: std::collections::HashSet<String> = given.iter().flat_map(|g| [g.clone(), normalize_key(g).unwrap()]).collect();
        let missing: Vec<_> = KEY_NAMES.iter().filter(|n| !reached.contains(**n)).collect();
        assert!(missing.is_empty(), "not capturable: {missing:?}");
    }

    /// controls.ini `enabled` as larp's mouse.rs reads it, and set through set_option as its
    /// F10 toggle writes it (1 or 0).
    #[test]
    fn enabled_read_and_set_as_larp_does() {
        assert!(load("").enabled);
        for off in ["0", "false", "OFF", "Off ; F10"] {
            assert!(!load(&format!("enabled = {off}\n")).enabled, "{off}");
        }
        for on in ["1", "true", "on", "yes"] {
            assert!(load(&format!("enabled = {on}\n")).enabled, "{on}");
        }
        assert!(!load("Enabled = 0\n").enabled, "keys are case-insensitive");
        // the user's file: turned on in place, the rest kept
        let user = "# Mouse & Keyboard controls for larp (editable live via F10 -> Controls)\nvehicle_auto_center = 1\nenabled = 0";
        let out = set_option("en", user, "enabled", "1").unwrap();
        assert_eq!(out, user.replace("enabled = 0", "enabled = 1"));
        assert!(load(&out).enabled);
        assert!(!load(&set_option("en", &out, "enabled", "0").unwrap()).enabled);
        // other-case lines and lines under a section go, so larp reads the written one
        let out = set_option("en", "Enabled = 0\n[x]\nENABLED = off\n", "enabled", "1").unwrap();
        assert_eq!(out, "enabled = 1\n[x]\n");
        assert!(load(&out).enabled);
        for bad in ["true", "on", "2", ""] {
            assert!(set_option("en", user, "enabled", bad).is_err(), "{bad}");
        }
        // through save: the view follows, the profile stays
        let d = std::env::temp_dir().join(format!("larp-launcher-ctl-enabled-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        let path = stores::store_path(&d, Store::Controls);
        std::fs::write(&path, user).unwrap();
        let (v, _) = load_file("en", &d).unwrap();
        assert!(!v.enabled);
        let v = save("en", &d, &[ControlOp::SetOption { key: "enabled".into(), value: "1".into() }]).unwrap();
        assert!(v.enabled);
        assert_eq!(v.profile, load(user).profile);
        let text = std::fs::read_to_string(&path).unwrap();
        assert!(text.lines().any(|l| l == "enabled = 1"), "{text}");
        assert!(!text.lines().any(|l| l == "enabled = 0"), "{text}");
        let _ = std::fs::remove_dir_all(&d);
    }
}
