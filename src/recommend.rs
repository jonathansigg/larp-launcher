//! "Empfohlene Einstellungen": settings proposed from the hardware, previewed against the
//! current values and applied only on the user's confirmation.
//!
//! The rules (spec "Empfohlene Einstellungen button" and "Decisions from the builder check"):
//!
//! | VRAM tier | console | stream_budget | upscaler_mode | frame_generation | texture_detail |
//! |---|---|---|---|---|---|
//! | X (≥ 15 GiB) | series-x | default | quality | 2x | default |
//! | Twelve | series-s | default | quality | 2x | default |
//! | Eight | series-s | 2500 | balanced | 2x | default |
//! | Low | series-s | 1500 | performance | 2x | 2 levels down |
//!
//! - NVIDIA RTX: upscaler `dlss`, reflex `on`, frame generator `dlss` from the 40 series on,
//!   else `fsr`. AMD: upscaler and frame generator `fsr`. Any other GPU (Intel, a GTX, unknown):
//!   no upscaler, frame generator or frame_generation, as frame generation needs DLSS or FSR.
//! - With a monitor found: its resolution if the installed larp takes it, else on a screen that
//!   is not 16:9 the current one or the smallest one of nearly its shape, else `default`
//!   (`resolution_for`); HUD `screen edges`
//!   (the radar at the edges; larp applies it at its ultrawide output sizes) when wider than
//!   16:9; hdr `on` or `off` as Windows HDR is on that monitor.
//! - display_mode `borderless`, frame_rate `60`; keep_graphics_pipelines `on` with 64 GB RAM,
//!   in the section the file has it in (top or [layer]), else added under [layer].
//! - Without settings.ini (before larp's first start) every Settings value is left out.
//!
//! Every value is one of the key's values in larp main; all but the output sizes added since
//! are also in larp v1.2.3's settings.ini (checked against the user's file and larp v1.2.3's
//! default file in `tests/fixtures`; a size the installed file does not list is left out). The
//! preview leaves out a Settings key the installed file does not have (except hud_placement
//! and keep_graphics_pipelines, which are added) or whose values do not take the
//! recommendation, so applying never fails on an older larp. It also leaves out a recommendation
//! that would weaken a stronger choice of the user (reflex boost, frame_generation 3x and up,
//! hdr on; see `satisfied` and `weakens_switch`). The adapted recommendations (`adapted`: from
//! play.log or an AI answer) that still hold replace the hardware value of their row, which the
//! user can switch back to, and add rows of their own (`preview_adapted`). The user ticks the
//! rows to apply, and `apply_selected` takes them, with the values shown, from a fresh preview.

use crate::hardware::{Hardware, Vendor, VramTier};
use crate::i18n::trf;
use crate::ini;
use crate::settings::{self, AllSettings, Change};
use crate::stores::{self, Store};
use serde::{Deserialize, Serialize};
use std::path::Path;

/// One proposed value. `section` is used by the Settings store only.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Rec {
    pub store: Store,
    #[serde(default)]
    pub section: String,
    pub key: String,
    pub value: String,
}

/// A recommendation that would change something, with the value it replaces and the UI key
/// of its label. A row of the dialog: an adapted recommendation (`adapted`) proposes its value
/// over the hardware one, which stays the row's `standard` to switch back to.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Preview {
    pub rec: Rec,
    pub current: String,
    /// The UI key of the label (None for a key only an adapted recommendation sets: `label`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub label_key: Option<&'static str>,
    /// The setting's own label (settings.ini title or the English start option name), for a
    /// row without `label_key`.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub label: String,
    /// For an adapted row: the hardware recommendation it replaces, when that one would change
    /// the value too (the dialog's "standard recommendation"; None: there is none to offer).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub standard: Option<String>,
    /// The adapted recommendation `rec` carries (from play.log or an AI answer).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub adapted: Option<crate::adapted::Adapted>,
}

/// A ticked row of the dialog: its key and the value it shows (the adapted or the standard one).
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct Pick {
    pub key: String,
    pub value: String,
}

/// The adapted layer of the dialog: the stored adapted recommendations, the settings reference
/// to check them against (`aifix::refs`) and the PC state now (`adapted::basis_now`).
#[derive(Clone, Copy)]
pub struct Layer<'a> {
    pub adapted: &'a crate::adapted::AdaptedMap,
    pub refs: &'a [crate::aifix::SettingRef],
    pub now: &'a crate::adapted::Basis,
}

/// The settings.ini section of the picture settings.
const PICTURE: &str = "picture";
/// The settings.ini section of the layer's own keys.
const LAYER: &str = "layer";
/// larp reads this key in any section, the last line winning (`layer_value_in`): larp writes
/// it under [layer], older files have it in the top section.
const PIPELINES: &str = "keep_graphics_pipelines";

/// settings.ini keys a recommendation may add when the file lacks them: the section they go
/// to and their values. Both exist since larp v1.2.3 (eb85fe3: `crates/larp-game/src/settings.rs`
/// "hud_placement"; `crates/larp-hle/src/settings/file.rs` `default_text`, [layer]); a file
/// written by an older larp can lack them.
const APPENDABLE: &[(&str, &str, &[&str])] =
    &[(PICTURE, "hud_placement", &["default", "centered", "screen edges"]), (LAYER, PIPELINES, &["default", "off", "on"])];

fn appendable(key: &str) -> Option<(&'static str, &'static str, &'static [&'static str])> {
    APPENDABLE.iter().find(|(_, k, _)| *k == key).copied()
}

/// The values of an APPENDABLE key in `section` (keep_graphics_pipelines: the top section or
/// [layer], as larp reads it in any), for a line of it that lists none.
pub fn known_values(section: &str, key: &str) -> Option<&'static [&'static str]> {
    let (sec, _, values) = appendable(key)?;
    let in_place = section == sec || (key == PIPELINES && section.is_empty());
    in_place.then_some(values)
}

/// The line of `game` that `rec` changes: the same section and key, the last one winning. For
/// keep_graphics_pipelines (a recommendation for the top section or [layer]) the last line of
/// the key in either.
fn locate<'a>(game: &'a [ini::Setting], rec: &Rec) -> Option<&'a ini::Setting> {
    let pipelines = rec.key == PIPELINES && (rec.section.is_empty() || rec.section == LAYER);
    game.iter()
        .rev()
        .find(|s| s.key == rec.key && (s.section == rec.section || (pipelines && (s.section.is_empty() || s.section == LAYER))))
}

/// The setting a Settings recommendation writes: the file's own line, or for an APPENDABLE key
/// the file lacks a new line in its section (its value `default`, as larp reads a missing key).
/// None for any other missing key.
fn resolve(game: &[ini::Setting], rec: &Rec) -> Option<ini::Setting> {
    if let Some(s) = locate(game, rec) {
        return Some(s.clone());
    }
    let (section, _, values) = appendable(&rec.key)?;
    let section_ok = rec.section == section || (rec.key == PIPELINES && rec.section.is_empty());
    section_ok.then(|| ini::Setting {
        section: section.to_string(),
        key: rec.key.clone(),
        value: "default".to_string(),
        title: String::new(),
        help: String::new(),
        choices: values.iter().map(|v| v.to_string()).collect(),
        range: None,
    })
}

/// The APPENDABLE keys `game` (settings.ini, parsed) lacks, as the settings they would be
/// (value `default`, in their section): the UI offers them as fields, and a save appends them
/// through `settings::save_with`.
pub fn missing_appendable(game: &[ini::Setting]) -> Vec<ini::Setting> {
    APPENDABLE
        .iter()
        .filter_map(|&(section, key, _)| {
            let rec = Rec { store: Store::Settings, section: section.into(), key: key.into(), value: String::new() };
            if locate(game, &rec).is_some() {
                None
            } else {
                resolve(game, &rec)
            }
        })
        .collect()
}

/// The output sizes larp lists for `resolution` that a monitor can have natively (larp main,
/// `crates/larp-game/src/settings.rs` `SETTINGS` "resolution"; left out: its 1664x936 and
/// 1280x720). Older larp versions take only some of them (`settings::installed_sizes`).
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

/// Every key a recommendation can set, with the UI key of its label (ui/i18n.js).
pub const LABELS: &[(&str, &str)] = &[
    ("console", "opt.console"),
    ("stream_budget", "opt.stream_budget"),
    ("display_mode", "opt.display_mode"),
    ("hdr", "opt.hdr"),
    ("resolution", "opt.resolution"),
    ("hud_placement", "opt.hud_placement"),
    ("frame_rate", "opt.frame_rate"),
    ("upscaler", "quick.upscaler"),
    ("upscaler_mode", "quick.upscaler_mode"),
    ("frame_generation", "quick.frame_generation"),
    ("frame_generator", "rec.frame_generator"),
    ("reflex", "quick.reflex"),
    ("texture_detail", "rec.texture_detail"),
    ("keep_graphics_pipelines", "rec.keep_graphics_pipelines"),
];

fn label_key(key: &str) -> Option<&'static str> {
    LABELS.iter().find(|(k, _)| *k == key).map(|&(_, l)| l)
}

/// The settings `hw` should get, in a fixed order: Menu and Launcher first, then settings.ini
/// (none of those when `game_available` is false). Pure; see the module comment for the rules.
pub fn recommend(hw: &Hardware, game_available: bool) -> Vec<Rec> {
    let mut out = Vec::new();
    let mut add = |store: Store, section: &str, key: &str, value: &str| {
        out.push(Rec { store, section: section.into(), key: key.into(), value: value.into() });
    };
    let tier = crate::hardware::vram_tier(hw.vram_gib);
    let (console, budget, mode, textures) = match tier {
        VramTier::X => ("series-x", "default", "quality", "default"),
        VramTier::Twelve => ("series-s", "default", "quality", "default"),
        VramTier::Eight => ("series-s", "2500", "balanced", "default"),
        VramTier::Low => ("series-s", "1500", "performance", "2 levels down"),
    };
    add(Store::Menu, "", "console", console);
    add(Store::Menu, "", "stream_budget", budget);
    add(Store::Menu, "", "display_mode", "borderless");
    if let Some(m) = &hw.monitor {
        add(Store::Launcher, "", "hdr", if m.hdr_on { "on" } else { "off" });
    }
    if !game_available {
        return out;
    }
    if let Some(m) = &hw.monitor {
        let native = RESOLUTIONS.contains(&(m.width, m.height)).then(|| format!("{}x{}", m.width, m.height));
        add(Store::Settings, PICTURE, "resolution", native.as_deref().unwrap_or("default"));
        // wider than 16:9, by more than larp's 1 % (1366x768 is 16:9)
        if u64::from(m.width) * 9 * 100 > u64::from(m.height) * 16 * 101 {
            add(Store::Settings, PICTURE, "hud_placement", "screen edges");
        }
    }
    add(Store::Settings, PICTURE, "frame_rate", "60");
    // (upscaler, frame generator, reflex) by vendor
    let vendor = match (hw.vendor, hw.gpu_gen) {
        (Vendor::Nvidia, Some(gen)) => Some(("dlss", if gen >= 40 { "dlss" } else { "fsr" }, Some("on"))),
        (Vendor::Amd, _) => Some(("fsr", "fsr", None)),
        _ => None,
    };
    if let Some((upscaler, _, _)) = vendor {
        add(Store::Settings, PICTURE, "upscaler", upscaler);
    }
    add(Store::Settings, PICTURE, "upscaler_mode", mode);
    if let Some((_, generator, reflex)) = vendor {
        add(Store::Settings, PICTURE, "frame_generation", "2x");
        add(Store::Settings, PICTURE, "frame_generator", generator);
        if let Some(reflex) = reflex {
            add(Store::Settings, PICTURE, "reflex", reflex);
        }
    }
    add(Store::Settings, PICTURE, "texture_detail", textures);
    // 64 GB installed (a little under 64 GiB when only the usable memory could be read)
    if hw.ram_gib >= 63.5 {
        add(Store::Settings, LAYER, PIPELINES, "on");
    }
    out
}

/// Whether a picture of `size` fills a screen of `screen`: larp stretches one whose shape differs
/// by under 1 % from the window's over the whole window (`planes.rs` `aspect_viewport`).
fn fills((w, h): (u32, u32), screen: (u32, u32)) -> bool {
    let (w, h, sw, sh) = (u64::from(w), u64::from(h), u64::from(screen.0), u64::from(screen.1));
    (sw * h).abs_diff(w * sh) * 100 < w * sh
}

/// The `resolution` for a monitor of `monitor`, of the sizes the installed larp takes (`sizes`):
/// its own, else (not 16:9, where `default` leaves bars) the `current` one if it fills the
/// screen, else the largest that does without being larger than it, else the smallest that does
/// (as `screenFit` in ui/rendersize.js names it), else `default`.
fn resolution_for(monitor: (u32, u32), current: &str, sizes: &[String]) -> String {
    let size = |v: &str| -> Option<(u32, u32)> {
        let (w, h) = v.split_once('x')?;
        Some((w.parse().ok()?, h.parse().ok()?))
    };
    let native = format!("{}x{}", monitor.0, monitor.1);
    if sizes.contains(&native) {
        return native;
    }
    if !fills((16, 9), monitor) {
        if sizes.iter().any(|s| s == current) && size(current).is_some_and(|s| fills(s, monitor)) {
            return current.to_string();
        }
        let alike = sizes.iter().filter_map(|s| size(s)).filter(|s| fills(*s, monitor));
        let near = alike.max_by_key(|&(w, h)| {
            let area = i64::from(w) * i64::from(h);
            let inside = w <= monitor.0 && h <= monitor.1;
            (inside, if inside { area } else { -area })
        });
        if let Some((w, h)) = near {
            return format!("{w}x{h}");
        }
    }
    "default".to_string()
}

/// `recommend` for the files of `all`: the resolution by what the installed larp takes and the
/// value set now (`resolution_for`).
pub fn recommend_for(hw: &Hardware, all: &AllSettings) -> Vec<Rec> {
    let mut recs = recommend(hw, !all.game.is_empty());
    let current = all.game.iter().rev().find(|s| s.section == PICTURE && s.key == "resolution").map_or("", |s| s.value.as_str());
    if let (Some(m), Some(r)) = (&hw.monitor, recs.iter_mut().find(|r| r.key == "resolution")) {
        r.value = resolution_for((m.width, m.height), current, &all.sizes);
    }
    recs
}

/// The multiplier of a frame_generation value (`2x` → 2); None for `default`, `off` or
/// anything else.
fn multiplier(v: &str) -> Option<u32> {
    v.strip_suffix('x').and_then(|n| n.parse().ok())
}

/// Whether the user's `current` value already gives what `rec` asks for, or more, so the
/// recommendation would only weaken it. Only where larp's values have an unambiguous order:
/// - reflex `boost` is `on` plus the card held at its highest clock;
/// - frame_generation `3x` and up generate more pictures than `2x`, when the frame generator is
///   the recommended one already (`generator_kept`), as FSR makes one picture whatever the
///   multiplier;
/// - upscaler_mode `native` and `ultra quality` render larger than `quality` (larp main's
///   values), where `quality` is the recommendation (the tiers with VRAM to spare). The
///   smaller modes of the lower tiers are recommended to save VRAM, so a larger one there is no
///   stronger choice and its row stays.
///
/// Every other key's values (console, stream_budget, texture_detail, upscaler, frame_generator,
/// resolution, ...) have no such order, and their rows stay.
fn satisfied(rec: &Rec, current: &str, generator_kept: bool) -> bool {
    match (rec.key.as_str(), rec.value.as_str()) {
        ("reflex", "on") => current == "boost",
        ("frame_generation", "2x") => generator_kept && multiplier(current).is_some_and(|n| n >= 2),
        ("upscaler_mode", "quality") => matches!(current, "native" | "ultra quality"),
        _ => false,
    }
}

/// A recommendation that would turn a launcher on/off setting off while it is on (hdr: Windows
/// HDR off right now): never proposed, as the user turned it on (as keep_graphics_pipelines is
/// only ever recommended `on`). Turning one on is proposed.
fn weakens_switch(rec: &Rec, current: &str) -> bool {
    rec.store == Store::Launcher && current == "on" && rec.value == "off"
}

/// The recommendations that would change a value of `all`, each with the value it replaces.
/// A Settings recommendation takes the section its key is in (keep_graphics_pipelines: the top
/// section or [layer]). One for a key settings.ini does not have (except APPENDABLE's, shown
/// from `default`), or whose values do not take it, is left out, so `apply` never fails on an
/// older larp. One that would weaken a stronger choice of the user (`satisfied`,
/// `weakens_switch`) is left out too.
pub fn preview(all: &AllSettings, recs: Vec<Rec>) -> Vec<Preview> {
    let game_value = |key: &str| all.game.iter().rev().find(|s| s.section == PICTURE && s.key == key).map(|s| s.value.as_str());
    let generator_kept =
        recs.iter().find(|r| r.key == "frame_generator").is_some_and(|r| game_value("frame_generator") == Some(r.value.as_str()));
    recs.into_iter()
        .filter_map(|rec| {
            let (rec, current, label_key) = located(all, rec)?;
            let keep = current == rec.value || satisfied(&rec, &current, generator_kept) || weakens_switch(&rec, &current);
            (!keep).then_some(Preview { rec, current, label_key: Some(label_key), label: String::new(), standard: None, adapted: None })
        })
        .collect()
}

/// `rec` with the section its key is in, the value it would replace and its label key; None
/// when it could not be applied to `all` (see `preview`).
fn located(all: &AllSettings, mut rec: Rec) -> Option<(Rec, String, &'static str)> {
    let label_key = label_key(&rec.key)?;
    let current = if rec.store == Store::Settings {
        let s = resolve(&all.game, &rec)?;
        if all.game_defaults && crate::firststart::needs_first_start(&s) {
            return None;
        }
        settings::validate_game_value(crate::i18n::FALLBACK, &s, &rec.value).ok()?;
        rec.section = s.section;
        s.value
    } else {
        all.start.iter().find(|s| s.store == rec.store && s.setting.key == rec.key)?.setting.value.clone()
    };
    Some((rec, current, label_key))
}

/// Every recommendation `all` can take, also those its value already matches, with the section
/// its key is in: the UI marks the recommended choice of each field with them.
pub fn recommended(all: &AllSettings, recs: Vec<Rec>) -> Vec<Rec> {
    recs.into_iter().filter_map(|rec| located(all, rec).map(|(rec, _, _)| rec)).collect()
}

/// A recommended value for the marks: the hardware one, or an adapted one (`adapted`) over it.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct RecMark {
    #[serde(flatten)]
    pub rec: Rec,
    /// For an adapted value: the hardware recommendation it replaces (None: there was none).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub hardware: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub adapted: Option<crate::adapted::Adapted>,
}

/// The hardware recommendations `recs` with the adapted ones over them: an adapted value
/// replaces the hardware one of its key (same store and section), or is added for a key the
/// hardware rules leave out. Callers pass only adapted values that still hold
/// (`adapted::current`).
pub fn merge_adapted(recs: Vec<Rec>, adapted: &crate::adapted::AdaptedMap) -> Vec<RecMark> {
    let same = |r: &Rec, k: &str, a: &crate::adapted::Adapted| {
        r.key == k && r.store == a.store && (r.store != Store::Settings || r.section == a.section)
    };
    let mut out: Vec<RecMark> = recs
        .into_iter()
        .map(|rec| match adapted.iter().find(|(k, a)| same(&rec, k, a)) {
            Some((_, a)) => {
                RecMark { hardware: Some(rec.value.clone()), rec: Rec { value: a.value.clone(), ..rec }, adapted: Some(a.clone()) }
            }
            None => RecMark { rec, hardware: None, adapted: None },
        })
        .collect();
    for (k, a) in adapted {
        if !out.iter().any(|m| same(&m.rec, k, a)) {
            out.push(RecMark {
                rec: Rec { store: a.store, section: a.section.clone(), key: k.clone(), value: a.value.clone() },
                hardware: None,
                adapted: Some(a.clone()),
            });
        }
    }
    out
}

/// The adapted recommendations of `layer` that hold now, each with the setting it changes: the
/// basis it was learned on still matches, and the reference still takes its value (key known,
/// changeable, value allowed and unchanged by the check). Stale or invalid ones are left out.
fn valid_adapted<'a>(layer: Layer<'a>) -> Vec<(&'a str, &'a crate::adapted::Adapted, &'a crate::aifix::SettingRef)> {
    layer
        .adapted
        .iter()
        .filter(|(_, a)| a.basis.matches(layer.now))
        .filter_map(|(k, a)| {
            let (r, v) = crate::aifix::check_value(crate::i18n::FALLBACK, layer.refs, Some(a.store), Some(&a.section), k, &a.value).ok()?;
            (v == a.value).then_some((k.as_str(), a, r))
        })
        .collect()
}

/// The dialog's rows: the hardware preview (`preview`) with the adapted recommendations of
/// `layer` over it. An adapted value replaces the hardware one of its row (which stays the
/// row's `standard`), drops the row when the setting has that value already, and adds a row
/// for a setting whose hardware recommendation is kept or that has none. Only adapted values
/// that still hold count (`valid_adapted`).
pub fn preview_adapted(all: &AllSettings, recs: Vec<Rec>, layer: Option<Layer>) -> Vec<Preview> {
    let rows = preview(all, recs);
    let Some(layer) = layer else { return rows };
    let valid = valid_adapted(layer);
    let same = |rec: &Rec, k: &str, r: &crate::aifix::SettingRef| {
        rec.key == k && rec.store == r.store && (r.store != Store::Settings || rec.section == r.section)
    };
    let mut out = Vec::new();
    for p in rows {
        match valid.iter().find(|(k, _, r)| same(&p.rec, k, r)) {
            Some((_, a, _)) if a.value == p.current => {}
            Some((_, a, _)) => out.push(Preview {
                standard: Some(p.rec.value.clone()),
                rec: Rec { value: a.value.clone(), ..p.rec },
                adapted: Some((*a).clone()),
                ..p
            }),
            None => out.push(p),
        }
    }
    for (k, a, r) in valid {
        if a.value == r.value || out.iter().any(|p| same(&p.rec, k, r)) {
            continue;
        }
        out.push(Preview {
            rec: Rec { store: r.store, section: r.section.clone(), key: k.to_string(), value: a.value.clone() },
            current: r.value.clone(),
            label_key: label_key(k),
            label: r.label.clone(),
            standard: None,
            adapted: Some(a.clone()),
        });
    }
    out
}

/// The recommendations of `previews` the user ticked (`picks`: key and the value the dialog
/// shows). Each must be a row of the fresh preview and its value the row's proposal or its
/// `standard`; else Err (in `lang`; the settings or the adapted recommendations changed since
/// the dialog opened, or not a recommendation at all), so nothing outside the fresh preview is
/// ever applied and never another value than the one shown.
pub fn select(lang: &str, previews: &[Preview], picks: &[Pick]) -> Result<Vec<Rec>, String> {
    let mut out: Vec<Rec> = Vec::new();
    for pick in picks {
        let stale = || trf(lang, "err.rec_stale", &[("key", &pick.key)]);
        let p = previews.iter().find(|p| p.rec.key == pick.key).ok_or_else(stale)?;
        if out.iter().any(|r| r.key == pick.key) {
            return Err(stale());
        }
        if pick.value == p.rec.value || p.standard.as_deref() == Some(pick.value.as_str()) {
            out.push(Rec { value: pick.value.clone(), ..p.rec.clone() });
        } else {
            return Err(stale());
        }
    }
    Ok(out)
}

/// Applies the ticked rows (`picks`) for `hw` and the adapted `layer`: a fresh preview of
/// `install`'s files is taken and only its rows among `picks`, with the value shown, are
/// written (`select`, then `settings::save_with`, which validates every value again). The
/// caller checks that larp does not run.
pub fn apply_selected(lang: &str, install: &Path, hw: &Hardware, layer: Option<Layer>, picks: &[Pick]) -> Result<(), String> {
    let all = settings::load_all(lang, install)?;
    let previews = preview_adapted(&all, recommend_for(hw, &all), layer);
    let recs = select(lang, &previews, picks)?;
    if recs.is_empty() {
        return Ok(());
    }
    // the keys of adapted rows (checked by `valid_adapted`) may lie outside the hardware rules
    let adapted: Vec<&str> = previews.iter().filter(|p| p.adapted.is_some()).map(|p| p.rec.key.as_str()).collect();
    apply(lang, install, &recs, &adapted)
}

/// Writes the confirmed recommendations through `settings::save_with`: every value is
/// validated first, and nothing is written when one is invalid or not a recommendation's key
/// (a hardware rule's, or one of `adapted`: the keys of checked adapted rows). Settings keys are
/// looked up as in `preview`; an APPENDABLE key the file lacks is added to its section. The
/// caller checks that larp does not run.
pub fn apply(lang: &str, install: &Path, recs: &[Rec], adapted: &[&str]) -> Result<(), String> {
    if let Some(r) = recs.iter().find(|r| label_key(&r.key).is_none() && !adapted.contains(&r.key.as_str())) {
        return Err(trf(lang, "err.unknown_option", &[("key", &r.key)]));
    }
    let game = if recs.iter().any(|r| r.store == Store::Settings) {
        let path = stores::store_path(install, Store::Settings);
        let text = stores::read_or_empty(&path).map_err(|e| stores::file_err(lang, "err.read_file", Store::Settings.file_name(), e))?;
        ini::parse(&text)
    } else {
        Vec::new()
    };
    let mut added = Vec::new();
    let mut changes = Vec::new();
    for r in recs {
        let mut c = Change { store: r.store, section: r.section.clone(), key: r.key.clone(), value: r.value.clone() };
        if r.store == Store::Settings {
            if let Some(s) = resolve(&game, r) {
                c.section = s.section.clone();
                if locate(&game, r).is_none() {
                    added.push(s);
                }
            }
        }
        changes.push(c);
    }
    settings::save_with(lang, install, &changes, &added)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hardware::{Monitor, Vendor};
    use crate::ini;
    use crate::settings;
    use crate::stores::store_path;
    use std::fs;
    use std::path::PathBuf;

    /// A copy of the settings.ini on the user's PC (an older larp layout: keep_graphics_pipelines
    /// at the top, no hud_placement, resolution without values).
    const REAL_SETTINGS: &str = include_str!("../tests/fixtures/settings-v1.2.3.ini");
    /// larp v1.2.3's settings.ini as it writes it when there is none: the output of `default_text`
    /// (larp eb85fe3 `crates/larp-hle/src/settings/file.rs`, with `crates/larp-game/src/settings.rs`).
    const DEFAULT_SETTINGS: &str = include_str!("../tests/fixtures/settings-v1.2.3-default.ini");

    fn hw(name: &str, vendor: Vendor, vram_gib: f64, ram_gib: f64, monitor: Option<(u32, u32, bool)>) -> Hardware {
        Hardware {
            gpu_name: name.into(),
            vendor,
            vram_gib,
            gpu_gen: if vendor == Vendor::Nvidia { crate::hardware::rtx_gen(name) } else { None },
            ram_gib,
            cores: 16,
            windows: "Windows 11 Pro 10.0.26300".into(),
            x64: true,
            windows_major: 10,
            monitor: monitor.map(|(width, height, hdr_on)| Monitor { width, height, refresh_hz: 144, hdr_on }),
        }
    }

    fn rtx5080() -> Hardware {
        hw("NVIDIA GeForce RTX 5080", Vendor::Nvidia, 15.6, 63.67, Some((5120, 1440, true)))
    }

    fn r(store: Store, section: &str, key: &str, value: &str) -> Rec {
        Rec { store, section: section.into(), key: key.into(), value: value.into() }
    }

    fn pic(key: &str, value: &str) -> Rec {
        r(Store::Settings, "picture", key, value)
    }

    fn find<'a>(recs: &'a [Rec], key: &str) -> Option<&'a str> {
        recs.iter().find(|x| x.key == key).map(|x| x.value.as_str())
    }

    #[test]
    fn rtx5080_16gb_ultrawide() {
        assert_eq!(
            recommend(&rtx5080(), true),
            vec![
                r(Store::Menu, "", "console", "series-x"),
                r(Store::Menu, "", "stream_budget", "default"),
                r(Store::Menu, "", "display_mode", "borderless"),
                r(Store::Launcher, "", "hdr", "on"),
                pic("resolution", "5120x1440"),
                pic("hud_placement", "screen edges"),
                pic("frame_rate", "60"),
                pic("upscaler", "dlss"),
                pic("upscaler_mode", "quality"),
                pic("frame_generation", "2x"),
                pic("frame_generator", "dlss"),
                pic("reflex", "on"),
                pic("texture_detail", "default"),
                r(Store::Settings, "layer", "keep_graphics_pipelines", "on"),
            ]
        );
    }

    #[test]
    fn rtx3070_8gb_1440p() {
        let h = hw("NVIDIA GeForce RTX 3070", Vendor::Nvidia, 7.8, 31.9, Some((2560, 1440, false)));
        assert_eq!(
            recommend(&h, true),
            vec![
                r(Store::Menu, "", "console", "series-s"),
                r(Store::Menu, "", "stream_budget", "2500"),
                r(Store::Menu, "", "display_mode", "borderless"),
                r(Store::Launcher, "", "hdr", "off"),
                pic("resolution", "2560x1440"),
                pic("frame_rate", "60"),
                pic("upscaler", "dlss"),
                pic("upscaler_mode", "balanced"),
                pic("frame_generation", "2x"),
                pic("frame_generator", "fsr"),
                pic("reflex", "on"),
                pic("texture_detail", "default"),
            ]
        );
    }

    #[test]
    fn amd_12gb() {
        let h = hw("AMD Radeon RX 7700 XT", Vendor::Amd, 11.98, 32.0, Some((3440, 1440, false)));
        let recs = recommend(&h, true);
        assert_eq!(find(&recs, "console"), Some("series-s"));
        assert_eq!(find(&recs, "stream_budget"), Some("default"));
        assert_eq!(find(&recs, "upscaler"), Some("fsr"));
        assert_eq!(find(&recs, "frame_generator"), Some("fsr"));
        assert_eq!(find(&recs, "frame_generation"), Some("2x"));
        assert_eq!(find(&recs, "upscaler_mode"), Some("quality"));
        assert_eq!(find(&recs, "reflex"), None);
        assert_eq!(find(&recs, "resolution"), Some("3440x1440"));
        assert_eq!(find(&recs, "hud_placement"), Some("screen edges"));
    }

    #[test]
    fn intel_unknown_no_fg() {
        for (name, vendor) in [("Intel Arc A770", Vendor::Intel), ("Some GPU", Vendor::Other), ("NVIDIA GeForce GTX 1080", Vendor::Nvidia)]
        {
            let h = hw(name, vendor, 5.9, 16.0, Some((1920, 1080, false)));
            let recs = recommend(&h, true);
            for key in ["upscaler", "frame_generator", "frame_generation", "reflex"] {
                assert_eq!(find(&recs, key), None, "{name}: {key}");
            }
            assert_eq!(find(&recs, "upscaler_mode"), Some("performance"), "{name}");
            assert_eq!(find(&recs, "texture_detail"), Some("2 levels down"), "{name}");
            assert_eq!(find(&recs, "stream_budget"), Some("1500"), "{name}");
            assert_eq!(find(&recs, "hud_placement"), None, "16:9 keeps the HUD as it is");
        }
    }

    #[test]
    fn no_settings_file_drops_settings_recs() {
        let recs = recommend(&rtx5080(), false);
        assert!(recs.iter().all(|x| x.store != Store::Settings), "{recs:?}");
        assert_eq!(recs.iter().map(|x| x.key.as_str()).collect::<Vec<_>>(), ["console", "stream_budget", "display_mode", "hdr"]);
    }

    #[test]
    fn ram_64_keeps_pipelines() {
        let mut h = rtx5080();
        h.ram_gib = 63.5;
        assert_eq!(recommend(&h, true).last(), Some(&r(Store::Settings, "layer", "keep_graphics_pipelines", "on")));
        h.ram_gib = 31.9;
        assert_eq!(find(&recommend(&h, true), "keep_graphics_pipelines"), None);
    }

    #[test]
    fn unsupported_resolution_default() {
        let mut h = rtx5080();
        h.monitor = Some(Monitor { width: 1680, height: 1050, refresh_hz: 60, hdr_on: false });
        let recs = recommend(&h, true);
        assert_eq!(find(&recs, "resolution"), Some("default"));
        assert_eq!(find(&recs, "hud_placement"), None);
        assert_eq!(find(&recs, "hdr"), Some("off"));
        for (w, h2) in [(3840, 2160), (1920, 1080)] {
            let mut x = rtx5080();
            x.monitor = Some(Monitor { width: w, height: h2, refresh_hz: 60, hdr_on: false });
            let recs = recommend(&x, true);
            assert_eq!(find(&recs, "resolution"), Some(format!("{w}x{h2}").as_str()));
            assert_eq!(find(&recs, "hud_placement"), None, "16:9");
        }
        // no monitor found: resolution, HUD and HDR stay as they are
        h.monitor = None;
        let recs = recommend(&h, true);
        for key in ["resolution", "hud_placement", "hdr"] {
            assert_eq!(find(&recs, key), None, "{key}");
        }
        assert_eq!(find(&recs, "display_mode"), Some("borderless"));
    }

    /// A larp folder whose bin\larp.exe holds the words of `sizes`, as the program does.
    fn exe_with(d: &Path, sizes: &str) {
        fs::create_dir_all(d.join("bin")).unwrap();
        fs::write(d.join("bin").join("larp.exe"), format!("MZ\0\x01{sizes}3840x21605120x1440")).unwrap();
    }

    fn resolution_row(d: &Path, h: &Hardware) -> Option<String> {
        let all = settings::load_all("en", d).unwrap();
        preview(&all, recommend_for(h, &all)).into_iter().find(|p| p.rec.key == "resolution").map(|p| p.rec.value)
    }

    fn monitor(width: u32, height: u32) -> Hardware {
        let mut h = rtx5080();
        h.monitor = Some(Monitor { width, height, refresh_hz: 60, hdr_on: false });
        h
    }

    /// settings.ini's `Values:` are those of the larp that created it: the installed program
    /// decides what is offered, recommended and saved, after an update and after a downgrade.
    #[test]
    fn stale_values_comments_do_not_decide_the_sizes() {
        let h = monitor(1920, 1200);
        for (name, listed, program, offered) in [
            ("updated", "default, 3440x1440", "3840x12001920x12001280x800", true),
            ("downgraded", "default, 3440x1440, 1920x1200", "3840x1200", false),
        ] {
            let d = temp_install(&format!("stale-{name}"));
            exe_with(&d, program);
            let path = stores::store_path(&d, Store::Settings);
            fs::write(&path, format!("[picture]\n; Values: {listed}. Output size\nresolution = default\n")).unwrap();
            let all = settings::load_all("en", &d).unwrap();
            let res = all.game.iter().find(|s| s.key == "resolution").unwrap();
            assert_eq!(res.choices.iter().any(|c| c == "1920x1200"), offered, "{name}");
            assert_eq!(resolution_row(&d, &h).is_some(), offered, "{name}");
            let change = Change { store: Store::Settings, section: "picture".into(), key: "resolution".into(), value: "1920x1200".into() };
            assert_eq!(settings::save("en", &d, &[change]).is_ok(), offered, "{name}");
            assert_eq!(settings::installed_sizes(&d).iter().any(|s| s == "1920x1200"), offered, "{name}");
            let _ = fs::remove_dir_all(&d);
        }
    }

    /// Before larp's first start there is no settings.ini: the program decides there too.
    #[test]
    fn without_settings_file_the_program_decides_the_sizes() {
        for (name, program, offered) in [("new", "1920x1200", true), ("old", "", false)] {
            let d = temp_install(&format!("nofile-{name}"));
            exe_with(&d, program);
            let h = monitor(1920, 1200);
            assert_eq!(resolution_row(&d, &h).as_deref(), offered.then_some("1920x1200"), "{name}");
            let change = Change { store: Store::Settings, section: "picture".into(), key: "resolution".into(), value: "1920x1200".into() };
            assert_eq!(settings::save("en", &d, &[change]).is_ok(), offered, "{name}");
            let _ = fs::remove_dir_all(&d);
        }
    }

    /// The options.ini migration moves no size the installed larp does not take.
    #[test]
    fn migration_moves_only_sizes_the_program_takes() {
        for (name, program, moved) in [("new", "1920x1200", true), ("old", "", false)] {
            let d = temp_install(&format!("migrate-{name}"));
            exe_with(&d, program);
            let path = stores::store_path(&d, Store::Settings);
            fs::write(&path, "[picture]\n; Values: default, 3440x1440, 1920x1200. x\nresolution = default\n").unwrap();
            fs::write(d.join("options.ini"), "resolution = 1920x1200\n").unwrap();
            stores::migrate_options(&d).unwrap();
            assert_eq!(fs::read_to_string(&path).unwrap().contains("resolution = 1920x1200"), moved, "{name}");
            let _ = fs::remove_dir_all(&d);
        }
    }

    /// No exact size: a value that fills the screen stays, else the smallest that does.
    #[test]
    fn resolution_that_fills_is_kept() {
        let sizes: Vec<String> = settings::resolution_choices();
        for (w, h) in [(2560, 1080), (3840, 1600), (5120, 2160)] {
            assert_eq!(resolution_for((w, h), "3440x1440", &sizes), "3440x1440", "{w}x{h}");
            assert_eq!(resolution_for((w, h), "default", &sizes), "3440x1440", "{w}x{h}");
        }
        // the current one stays also where a smaller one fills
        assert_eq!(resolution_for((3456, 2160), "2560x1600", &sizes), "2560x1600");
        assert_eq!(resolution_for((3456, 2160), "1920x1080", &sizes), "2880x1800");
        assert_eq!(resolution_for((1280, 1024), "3440x1440", &sizes), "default");
        assert_eq!(resolution_for((1366, 768), "default", &sizes), "default");
        // a current value the installed larp does not take is not kept
        assert_eq!(resolution_for((3456, 2160), "2560x1600", &["1280x800".to_string()]), "1280x800");
        let d = temp_install("keeps-filling");
        fs::write(stores::store_path(&d, Store::Settings), "[picture]\nresolution = 3440x1440\n").unwrap();
        assert_eq!(resolution_row(&d, &monitor(2560, 1080)), None);
        let _ = fs::remove_dir_all(&d);
    }

    #[test]
    fn nearly_16_9_keeps_the_hud() {
        assert_eq!(find(&recommend(&monitor(1366, 768), true), "hud_placement"), None);
        assert_eq!(find(&recommend(&monitor(2560, 1080), true), "hud_placement"), Some("screen edges"));
    }

    /// Every hardware profile the tests know, for the checks against real files.
    fn profiles() -> Vec<Hardware> {
        let mut out = vec![rtx5080()];
        for (name, vendor, vram, ram, mon) in [
            ("NVIDIA GeForce RTX 3070", Vendor::Nvidia, 7.8, 31.9, (2560, 1440, false)),
            ("NVIDIA GeForce RTX 2060", Vendor::Nvidia, 5.8, 15.9, (1920, 1080, false)),
            ("NVIDIA GeForce RTX 4090", Vendor::Nvidia, 23.5, 127.8, (3840, 2160, true)),
            ("AMD Radeon RX 7700 XT", Vendor::Amd, 11.98, 32.0, (3440, 1440, false)),
            ("AMD Radeon RX 6600", Vendor::Amd, 7.98, 16.0, (1920, 1200, false)),
            ("Intel Arc A770", Vendor::Intel, 15.9, 64.0, (1920, 1080, true)),
            ("Some GPU", Vendor::Other, 3.9, 8.0, (1366, 768, false)),
        ] {
            out.push(hw(name, vendor, vram, ram, Some(mon)));
        }
        out
    }

    /// The hard rule: a Settings value is one of the real file's `Values:` for that key, in the
    /// section the preview resolves it to (output sizes newer than these files aside). The user's file lacks hud_placement (the preview adds
    /// it from APPENDABLE, checked against the default file's values here too); larp's default
    /// file has every key.
    #[test]
    fn every_settings_rec_is_valid_against_real_values() {
        let default = ini::parse(DEFAULT_SETTINGS);
        for (text, absent) in [(DEFAULT_SETTINGS, &[][..]), (REAL_SETTINGS, &["hud_placement"][..])] {
            let real = ini::parse(text);
            assert!(real.iter().any(|s| s.key == "upscaler" && s.choices.contains(&"dlss".to_string())));
            let mut checked = 0;
            for h in profiles() {
                for rec in recommend(&h, true).iter().filter(|x| x.store == Store::Settings) {
                    let s = match locate(&real, rec) {
                        Some(s) => s,
                        None => {
                            assert!(absent.contains(&rec.key.as_str()), "{rec:?} not in the file");
                            let (section, _, values) = appendable(&rec.key).unwrap();
                            let d = default.iter().find(|s| s.section == section && s.key == rec.key).unwrap();
                            assert_eq!(d.choices, values, "APPENDABLE {} matches larp's file", rec.key);
                            d
                        }
                    };
                    // a size newer than v1.2.3: left out of the preview for these files
                    if rec.key == "resolution" && !settings::BASE_SIZES.contains(&rec.value.as_str()) {
                        continue;
                    }
                    settings::validate_game_value("en", s, &rec.value).unwrap_or_else(|e| panic!("{} {rec:?}: {e}", h.gpu_name));
                    if text == DEFAULT_SETTINGS {
                        assert!(!s.choices.is_empty(), "{rec:?} has values in larp's file");
                    }
                    if !s.choices.is_empty() {
                        assert!(s.choices.contains(&rec.value), "{rec:?} not in {:?}", s.choices);
                    }
                    checked += 1;
                }
            }
            assert!(checked > 50, "only {checked} checked");
        }
    }

    fn temp_install(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("larp-launcher-rec-{}-{}", name, std::process::id()));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(d.join("data").join("7952987A")).unwrap();
        d
    }

    #[test]
    fn preview_leaves_out_equal_and_unknown() {
        let d = temp_install("preview");
        fs::write(store_path(&d, Store::Settings), REAL_SETTINGS).unwrap();
        fs::write(store_path(&d, Store::Menu), "console = series-x\nstyle = classic\n").unwrap();
        fs::write(store_path(&d, Store::Launcher), "hdr = on\n").unwrap();
        let all = settings::load_all("en", &d).unwrap();
        let p = preview(&all, recommend(&rtx5080(), all.game_available));
        let got: Vec<(&str, &str, &str, &str)> =
            p.iter().map(|x| (x.rec.key.as_str(), x.current.as_str(), x.rec.value.as_str(), x.label_key.unwrap_or(""))).collect();
        // the user's file: frame_rate 60, frame_generation 2x, frame_generator dlss,
        // texture_detail default and keep_graphics_pipelines on (top section) already; no
        // hud_placement key, so it is offered from its default
        assert_eq!(
            got,
            [
                ("display_mode", "windowed", "borderless", "opt.display_mode"),
                ("resolution", "default", "5120x1440", "opt.resolution"),
                ("hud_placement", "default", "screen edges", "opt.hud_placement"),
                ("upscaler", "default", "dlss", "quick.upscaler"),
                ("upscaler_mode", "balanced", "quality", "quick.upscaler_mode"),
                // reflex boost is on and more: no row
            ]
        );
        let json = serde_json::to_value(&p[0]).unwrap();
        assert_eq!(json["rec"]["store"], "menu");
        assert_eq!(json["rec"]["key"], "display_mode");
        assert_eq!(json["current"], "windowed");
        assert_eq!(json["label_key"], "opt.display_mode");
        assert_eq!(p[2].rec.section, "picture");
        let _ = fs::remove_dir_all(&d);
    }

    #[test]
    fn preview_on_larps_default_file() {
        let d = temp_install("preview-default");
        fs::write(store_path(&d, Store::Settings), DEFAULT_SETTINGS).unwrap();
        let all = settings::load_all("en", &d).unwrap();
        let p = preview(&all, recommend(&rtx5080(), true));
        let settings_keys: Vec<(&str, &str)> =
            p.iter().filter(|x| x.rec.store == Store::Settings).map(|x| (x.rec.section.as_str(), x.rec.key.as_str())).collect();
        assert_eq!(
            settings_keys,
            [
                ("picture", "resolution"),
                ("picture", "hud_placement"),
                ("picture", "frame_rate"),
                ("picture", "upscaler"),
                ("picture", "upscaler_mode"),
                ("picture", "frame_generation"),
                ("picture", "frame_generator"),
                ("picture", "reflex"),
                // texture_detail is default already
                ("layer", "keep_graphics_pipelines"),
            ]
        );
        let _ = fs::remove_dir_all(&d);
    }

    /// The marks in the UI take every recommendation the file can take, the ones it already
    /// has too (unlike the preview), each with the section its key is in.
    #[test]
    fn recommended_lists_matching_values_too() {
        let d = temp_install("recommended");
        fs::write(store_path(&d, Store::Settings), REAL_SETTINGS).unwrap();
        fs::write(
            store_path(&d, Store::Menu),
            "console = series-x
style = classic
",
        )
        .unwrap();
        fs::write(
            store_path(&d, Store::Launcher),
            "hdr = on
",
        )
        .unwrap();
        let all = settings::load_all("en", &d).unwrap();
        let got: Vec<(Store, String, String, String)> = recommended(&all, recommend(&rtx5080(), all.game_available))
            .into_iter()
            .map(|r| (r.store, r.section, r.key, r.value))
            .collect();
        let has = |store: Store, section: &str, key: &str, value: &str| {
            got.contains(&(store, section.to_string(), key.to_string(), value.to_string()))
        };
        // equal already: left out of the preview, listed here
        assert!(has(Store::Menu, "", "console", "series-x"));
        assert!(has(Store::Settings, "picture", "frame_rate", "60"));
        assert!(has(Store::Settings, "", "keep_graphics_pipelines", "on"));
        assert!(has(Store::Settings, "picture", "reflex", "on"));
        // changes, as in the preview
        assert!(has(Store::Menu, "", "display_mode", "borderless"));
        assert!(has(Store::Settings, "picture", "hud_placement", "screen edges"));
        let preview_keys = preview(&all, recommend(&rtx5080(), true)).len();
        assert!(got.len() > preview_keys);
        let _ = fs::remove_dir_all(&d);
    }

    /// keep_graphics_pipelines is read in any section (larp: the last line wins); the preview
    /// takes the section it is in, the top one or [layer].
    #[test]
    fn pipelines_key_found_in_top_section_or_layer() {
        let top = "; Values: default (off), off, on.\nkeep_graphics_pipelines = off\n[picture]\n";
        let both = "keep_graphics_pipelines = off\n[layer]\n; Values: default (off), off, on.\nkeep_graphics_pipelines = default\n";
        let on_top = "; Values: default (off), off, on.\nkeep_graphics_pipelines = on\n";
        let none = "[picture]\n; Values: default, 30, 40, 60.\nframe_rate = 60\n";
        let rec = |t: &str| {
            let all = AllSettings {
                start: Vec::new(),
                game: ini::parse(t),
                game_available: true,
                game_defaults: false,
                first_start_only: Vec::new(),
                migrated: Vec::new(),
                migration_error: None,
                title_values: Default::default(),
                sizes: Vec::new(),
            };
            preview(&all, vec![r(Store::Settings, "layer", "keep_graphics_pipelines", "on")])
                .into_iter()
                .map(|p| (p.rec.section, p.current))
                .collect::<Vec<_>>()
        };
        assert_eq!(rec(top), [("".to_string(), "off".to_string())]);
        assert_eq!(rec(both), [("layer".to_string(), "default".to_string())]);
        assert_eq!(rec(on_top), []);
        assert_eq!(rec(none), [("layer".to_string(), "default".to_string())]);
    }

    /// Before larp's first start the settings.ini recommendations apply too (to the keys larp's
    /// table lists), and applying them creates a file with just those keys.
    #[test]
    fn preview_without_settings_file() {
        let d = temp_install("preview-fresh");
        let all = settings::load_all("en", &d).unwrap();
        assert!(!all.game_available && all.game_defaults);
        let p = preview(&all, recommend(&rtx5080(), !all.game.is_empty()));
        let keys: Vec<_> = p.iter().map(|x| x.rec.key.as_str()).collect();
        // console series-x and stream_budget default are the defaults already
        assert_eq!(
            keys,
            [
                "display_mode",
                "hdr",
                "resolution",
                "hud_placement",
                "frame_rate",
                "upscaler",
                "upscaler_mode",
                "frame_generation",
                "frame_generator",
                "reflex",
                "keep_graphics_pipelines"
            ]
        );
        assert!(p.iter().filter(|x| x.rec.store == Store::Settings).all(|x| x.current == "default"));
        let settings_picks: Vec<Pick> = p
            .iter()
            .filter(|x| x.rec.store == Store::Settings)
            .map(|x| Pick { key: x.rec.key.clone(), value: x.rec.value.clone() })
            .collect();
        apply_selected("en", &d, &rtx5080(), None, &settings_picks).unwrap();
        let text = fs::read_to_string(stores::store_path(&d, Store::Settings)).unwrap();
        assert_eq!(
            text,
            "[picture]\nresolution = 5120x1440\nframe_rate = 60\nupscaler = dlss\nupscaler_mode = quality\nhud_placement = screen edges\nframe_generation = 2x\nframe_generator = dlss\nreflex = on\n\n[layer]\nkeep_graphics_pipelines = on\n"
        );
        let _ = fs::remove_dir_all(&d);
    }

    #[test]
    fn missing_appendable_lists_absent_keys_only() {
        let keys = |t: &str| missing_appendable(&ini::parse(t)).into_iter().map(|s| (s.section, s.key, s.value)).collect::<Vec<_>>();
        // the user's file lacks hud_placement
        assert_eq!(keys(REAL_SETTINGS), [("picture".to_string(), "hud_placement".to_string(), "default".to_string())]);
        assert!(keys(DEFAULT_SETTINGS).is_empty());
        // keep_graphics_pipelines counts in the top section too
        assert_eq!(
            keys(
                "keep_graphics_pipelines = on
[picture]
hud_placement = centered
"
            ),
            []
        );
        let all = missing_appendable(&[]);
        assert_eq!(all.len(), 2);
        assert_eq!(all[0].choices, ["default", "centered", "screen edges"]);
    }

    /// A save from the UI appends hud_placement when the file lacks it, and nothing else.
    #[test]
    fn ui_save_appends_missing_hud_placement() {
        let d = std::env::temp_dir().join(format!("larp-launcher-uihud-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(d.join("data").join("7952987A")).unwrap();
        let path = stores::store_path(&d, Store::Settings);
        std::fs::write(&path, REAL_SETTINGS).unwrap();
        let added = missing_appendable(&ini::parse(REAL_SETTINGS));
        let c = |key: &str, value: &str| Change { store: Store::Settings, section: "picture".into(), key: key.into(), value: value.into() };
        assert!(settings::save_with("en", &d, &[c("hud_placement", "left")], &added).is_err());
        assert_eq!(std::fs::read_to_string(&path).unwrap(), REAL_SETTINGS);
        settings::save_with("en", &d, &[c("hud_placement", "screen edges")], &added).unwrap();
        let game = ini::parse(&std::fs::read_to_string(&path).unwrap());
        let hud = game.iter().find(|s| s.key == "hud_placement").unwrap();
        assert_eq!((hud.section.as_str(), hud.value.as_str()), ("picture", "screen edges"));
        assert!(missing_appendable(&game).iter().all(|s| s.key != "hud_placement"));
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn apply_writes_through_validation() {
        let d = temp_install("apply");
        fs::write(store_path(&d, Store::Settings), REAL_SETTINGS).unwrap();
        let all = settings::load_all("en", &d).unwrap();
        let recs: Vec<Rec> = preview(&all, recommend(&rtx5080(), true)).into_iter().map(|x| x.rec).collect();
        apply("en", &d, &recs, &[]).unwrap();
        let after = settings::load_all("en", &d).unwrap();
        assert!(preview(&after, recommend(&rtx5080(), true)).is_empty());
        let text = fs::read_to_string(store_path(&d, Store::Settings)).unwrap();
        assert!(text.contains("; Values: default, off, dlss, fsr."), "comments kept");
        assert!(text.lines().any(|l| l.trim_end() == "upscaler = dlss"));
        assert!(text.lines().any(|l| l.trim_end() == "resolution = 5120x1440"));
        assert_eq!(fs::read_to_string(store_path(&d, Store::Menu)).unwrap(), "display_mode = borderless\n");

        // an invalid value is refused before anything is written
        let before = fs::read_to_string(store_path(&d, Store::Settings)).unwrap();
        let bad = [pic("frame_rate", "30"), pic("upscaler", "turbo")];
        assert!(apply("en", &d, &bad, &[]).is_err());
        assert_eq!(fs::read_to_string(store_path(&d, Store::Settings)).unwrap(), before);
        // only keys a recommendation can hold
        let other = [r(Store::Menu, "", "controls", "pad")];
        assert!(apply("en", &d, &other, &[]).is_err());
        let _ = fs::remove_dir_all(&d);
    }

    /// The user's file lacks hud_placement: apply adds it under [picture]. A file without
    /// keep_graphics_pipelines gets it under [layer]; one with it at the top keeps it there.
    #[test]
    fn apply_appends_hud_and_pipelines() {
        let d = temp_install("apply-append");
        let path = store_path(&d, Store::Settings);
        fs::write(&path, REAL_SETTINGS).unwrap();
        apply("en", &d, &[pic("hud_placement", "centered"), r(Store::Settings, "layer", "keep_graphics_pipelines", "off")], &[]).unwrap();
        let text = fs::read_to_string(&path).unwrap();
        let parsed = ini::parse(&text);
        let get = |sec: &str, key: &str| parsed.iter().find(|s| s.section == sec && s.key == key).map(|s| s.value.clone());
        assert_eq!(get("picture", "hud_placement").as_deref(), Some("centered"));
        assert_eq!(get("", "keep_graphics_pipelines").as_deref(), Some("off"), "stays in the top section");
        assert_eq!(get("layer", "keep_graphics_pipelines"), None);
        assert_eq!(text.lines().filter(|l| l.starts_with("[picture]")).count(), 1);

        let without = REAL_SETTINGS.replace("keep_graphics_pipelines = on\n", "");
        fs::write(&path, &without).unwrap();
        apply("en", &d, &[r(Store::Settings, "layer", "keep_graphics_pipelines", "on")], &[]).unwrap();
        let parsed = ini::parse(&fs::read_to_string(&path).unwrap());
        let k = parsed.iter().find(|s| s.key == "keep_graphics_pipelines").unwrap();
        assert_eq!((k.section.as_str(), k.value.as_str()), ("layer", "on"));

        // an appended key takes only its listed values; other missing keys are refused
        let before = fs::read_to_string(&path).unwrap();
        assert!(apply("en", &d, &[pic("hud_placement", "left")], &[]).is_err());
        assert!(apply("en", &d, &[pic("frame_rate", "60"), r(Store::Settings, "picture", "keep_graphics_pipelines", "on")], &[]).is_err());
        assert_eq!(fs::read_to_string(&path).unwrap(), before);
        let _ = fs::remove_dir_all(&d);
    }

    /// An install with the user's settings.ini (`settings`), menu_style.ini and
    /// launcher-options.ini.
    fn install_with(name: &str, settings: &str, launcher: &str) -> PathBuf {
        let d = temp_install(name);
        fs::write(store_path(&d, Store::Settings), settings).unwrap();
        fs::write(store_path(&d, Store::Menu), "console = series-x\nstyle = classic\n").unwrap();
        fs::write(store_path(&d, Store::Launcher), launcher).unwrap();
        d
    }

    fn preview_keys(d: &Path, h: &Hardware) -> Vec<(String, String, String)> {
        let all = settings::load_all("en", d).unwrap();
        preview(&all, recommend(h, all.game_available)).into_iter().map(|p| (p.rec.key, p.current, p.rec.value)).collect()
    }

    fn row<'a>(rows: &'a [(String, String, String)], key: &str) -> Option<(&'a str, &'a str)> {
        rows.iter().find(|r| r.0 == key).map(|r| (r.1.as_str(), r.2.as_str()))
    }

    /// The user's real case: upscaler default, upscaler_mode balanced, reflex boost and
    /// launcher hdr on, while Windows HDR is off. Reflex boost is stronger than on, and HDR is
    /// never turned off: neither row is shown; the others are.
    #[test]
    fn preview_never_weakens_the_users_choices() {
        let d = install_with("weaken", REAL_SETTINGS, "hdr = on\n");
        let mut h = rtx5080();
        h.monitor = Some(Monitor { width: 5120, height: 1440, refresh_hz: 240, hdr_on: false });
        let rows = preview_keys(&d, &h);
        assert_eq!(row(&rows, "reflex"), None, "{rows:?}");
        assert_eq!(row(&rows, "hdr"), None, "{rows:?}");
        assert_eq!(row(&rows, "upscaler"), Some(("default", "dlss")));
        assert_eq!(row(&rows, "upscaler_mode"), Some(("balanced", "quality")));
        // reflex off or default is still raised to on
        for v in ["off", "default"] {
            fs::write(store_path(&d, Store::Settings), REAL_SETTINGS.replace("reflex = boost", &format!("reflex = {v}"))).unwrap();
            assert_eq!(row(&preview_keys(&d, &h), "reflex"), Some((v, "on")));
        }
        // HDR off while Windows HDR is on is still proposed
        fs::write(store_path(&d, Store::Launcher), "hdr = off\n").unwrap();
        assert_eq!(row(&preview_keys(&d, &rtx5080()), "hdr"), Some(("off", "on")));
        let _ = fs::remove_dir_all(&d);
    }

    /// RTX 50 with frame_generation 4x (DLSS multi frame generation): more than the 2x
    /// recommended, kept while the generator is DLSS already.
    #[test]
    fn preview_keeps_higher_frame_generation() {
        let d = install_with("fg", &REAL_SETTINGS.replace("frame_generation = 2x", "frame_generation = 4x"), "hdr = on\n");
        let rows = preview_keys(&d, &rtx5080());
        assert_eq!(row(&rows, "frame_generation"), None, "{rows:?}");
        assert_eq!(row(&rows, "frame_generator"), None, "{rows:?}");
        fs::write(store_path(&d, Store::Settings), REAL_SETTINGS.replace("frame_generation = 2x", "frame_generation = 3x")).unwrap();
        assert_eq!(row(&preview_keys(&d, &rtx5080()), "frame_generation"), None);
        // another generator: FSR makes one picture whatever the multiplier, so both rows stay
        let fsr = REAL_SETTINGS
            .replace("frame_generation = 2x", "frame_generation = 4x")
            .replace("frame_generator = dlss", "frame_generator = fsr");
        fs::write(store_path(&d, Store::Settings), fsr).unwrap();
        let rows = preview_keys(&d, &rtx5080());
        assert_eq!(row(&rows, "frame_generation"), Some(("4x", "2x")));
        assert_eq!(row(&rows, "frame_generator"), Some(("fsr", "dlss")));
        // off is raised to 2x
        fs::write(store_path(&d, Store::Settings), REAL_SETTINGS.replace("frame_generation = 2x", "frame_generation = off")).unwrap();
        assert_eq!(row(&preview_keys(&d, &rtx5080()), "frame_generation"), Some(("off", "2x")));
        let _ = fs::remove_dir_all(&d);
    }

    /// larp main's upscaler_mode native and ultra quality render larger than quality: kept
    /// where quality is recommended; a lower tier's VRAM-saving recommendation still shows.
    #[test]
    fn preview_keeps_larger_upscaler_mode_on_quality_tiers() {
        for v in ["native", "ultra quality"] {
            let text = DEFAULT_SETTINGS.replace("upscaler_mode = default", &format!("upscaler_mode = {v}"));
            assert!(text.contains(&format!("upscaler_mode = {v}")));
            let d = install_with("mode", &text, "hdr = on\n");
            assert_eq!(row(&preview_keys(&d, &rtx5080()), "upscaler_mode"), None, "{v}");
            let low = hw("NVIDIA GeForce RTX 3070", Vendor::Nvidia, 7.8, 31.9, Some((2560, 1440, false)));
            assert_eq!(row(&preview_keys(&d, &low), "upscaler_mode"), Some((v, "balanced")));
            let _ = fs::remove_dir_all(&d);
        }
    }

    /// Apply writes only the ticked rows, taken from a fresh preview; a key that is not in it
    /// (no recommendation, or none any more) refuses the whole apply.
    #[test]
    fn apply_selected_writes_the_ticked_rows_only() {
        let d = install_with("subset", REAL_SETTINGS, "hdr = on\n");
        let path = store_path(&d, Store::Settings);
        // the value each key's row shows now ("?" for a key without a row)
        let keys = |k: &[&str]| {
            let rows = preview_keys(&d, &rtx5080());
            k.iter().map(|x| Pick { key: x.to_string(), value: row(&rows, x).map_or("?", |r| r.1).to_string() }).collect::<Vec<_>>()
        };
        apply_selected("en", &d, &rtx5080(), None, &keys(&["upscaler"])).unwrap();
        let after = fs::read_to_string(&path).unwrap();
        assert_eq!(after, REAL_SETTINGS.replace("upscaler = default", "upscaler = dlss"));
        assert_eq!(fs::read_to_string(store_path(&d, Store::Menu)).unwrap(), "console = series-x\nstyle = classic\n");
        // reflex (boost kept, no row), controls (no recommendation), upscaler (done): refused,
        // nothing written
        for bad in [&["upscaler_mode", "reflex"][..], &["controls"], &["upscaler"]] {
            let e = apply_selected("en", &d, &rtx5080(), None, &keys(bad)).unwrap_err();
            assert!(e.contains("no longer applies"), "{e}");
            assert_eq!(fs::read_to_string(&path).unwrap(), after);
        }
        // nothing ticked: nothing written
        apply_selected("en", &d, &rtx5080(), None, &[]).unwrap();
        assert_eq!(fs::read_to_string(&path).unwrap(), after);
        // the rest
        apply_selected("en", &d, &rtx5080(), None, &keys(&["display_mode", "upscaler_mode", "hud_placement"])).unwrap();
        let rows = preview_keys(&d, &rtx5080());
        assert_eq!(rows.iter().map(|r| r.0.as_str()).collect::<Vec<_>>(), ["resolution"]);
        let _ = fs::remove_dir_all(&d);
    }

    // ------------------------------------------------ the dialog with the adapted recommendations

    use crate::adapted::{Adapted, AdaptedMap, Basis, Source};

    fn now() -> Basis {
        Basis { driver: "566.14".into(), larp: "abc123".into() }
    }

    fn adapted(store: Store, section: &str, value: &str, source: Source, basis: Basis) -> Adapted {
        Adapted {
            store,
            section: section.into(),
            value: value.into(),
            source,
            agent: if source == Source::Ai { "Claude Code".into() } else { String::new() },
            finding: if source == Source::Log { "low_fps_gpu".into() } else { String::new() },
            reason: String::new(),
            date: "2026-12-09".into(),
            basis,
        }
    }

    /// (key, current, value, standard, adapted?) of each row.
    fn rows_of(p: &[Preview]) -> Vec<(String, String, String, Option<String>, bool)> {
        p.iter().map(|x| (x.rec.key.clone(), x.current.clone(), x.rec.value.clone(), x.standard.clone(), x.adapted.is_some())).collect()
    }

    fn row_of<'a>(p: &'a [Preview], key: &str) -> Option<&'a Preview> {
        p.iter().find(|x| x.rec.key == key)
    }

    /// Static + adapted → one list: the adapted value replaces the hardware one (kept as the
    /// standard), an adapted value the setting has already drops its row, an adapted value for a
    /// key without a hardware row adds one; stale, invalid and locked ones are ignored.
    #[test]
    fn preview_adapted_merges_static_and_adapted() {
        let all = crate::aifix::tests::all();
        let recs = vec![pic("upscaler_mode", "balanced"), pic("frame_rate", "60"), r(Store::Menu, "", "console", "series-x")];
        let refs = crate::aifix::refs(&all, &recommended(&all, recs.clone()), &AdaptedMap::new());
        let mut m = AdaptedMap::new();
        m.insert("upscaler_mode".into(), adapted(Store::Settings, "picture", "performance", Source::Log, now()));
        m.insert("frame_rate".into(), adapted(Store::Settings, "picture", "default", Source::Ai, now()));
        m.insert(
            "stream_budget".into(),
            adapted(Store::Menu, "", "2500", Source::Ai, Basis { driver: String::new(), larp: "abc123".into() }),
        );
        // stale: another driver
        m.insert(
            "console".into(),
            adapted(Store::Menu, "", "series-s", Source::Log, Basis { driver: "560.00".into(), larp: "abc123".into() }),
        );
        // invalid: a value the setting does not take; locked: a key waiting for larp's first start
        m.insert("keep_graphics_pipelines".into(), adapted(Store::Settings, "layer", "maybe", Source::Ai, now()));
        m.insert("first_only".into(), adapted(Store::Settings, "picture", "b", Source::Ai, now()));
        // its value is the current one: no row
        m.insert("pipeline_wait".into(), adapted(Store::Launcher, "", "off", Source::Ai, now()));

        // without the layer: the hardware preview
        let plain = preview_adapted(&all, recs.clone(), None);
        assert_eq!(plain, preview(&all, recs.clone()));
        assert_eq!(plain.iter().map(|p| p.rec.key.as_str()).collect::<Vec<_>>(), ["upscaler_mode", "frame_rate"]);

        let layer = Layer { adapted: &m, refs: &refs, now: &now() };
        let p = preview_adapted(&all, recs, Some(layer));
        assert_eq!(
            rows_of(&p),
            [
                ("upscaler_mode".into(), "quality".into(), "performance".into(), Some("balanced".into()), true),
                ("stream_budget".into(), "default".into(), "2500".into(), None, true),
            ]
        );
        let sb = row_of(&p, "stream_budget").unwrap();
        assert_eq!((sb.label_key, sb.label.as_str()), (Some("opt.stream_budget"), "Streaming budget (MB)"));
        assert_eq!(sb.adapted.as_ref().unwrap().source, Source::Ai);
        let json = serde_json::to_value(&p[0]).unwrap();
        assert_eq!(json["standard"], "balanced");
        assert_eq!(json["adapted"]["source"], "log");
        assert_eq!(json["adapted"]["date"], "2026-12-09");
        assert_eq!(json["label_key"], "quick.upscaler_mode");

        // the hardware row of a key whose adapted value went stale stays as it was
        let mut stale = m.clone();
        stale.get_mut("upscaler_mode").unwrap().basis.larp = "def456".into();
        let p = preview_adapted(&all, vec![pic("upscaler_mode", "balanced")], Some(Layer { adapted: &stale, refs: &refs, now: &now() }));
        let u = row_of(&p, "upscaler_mode").unwrap();
        assert_eq!((u.rec.value.as_str(), u.standard.as_deref(), u.adapted.is_some()), ("balanced", None, false));
    }

    /// A key no hardware rule sets gets a row with the settings.ini title as its label; a
    /// hardware recommendation the file already has leaves the adapted row without a standard.
    #[test]
    fn preview_adapted_adds_keys_without_a_hardware_rule() {
        let all = crate::aifix::tests::all();
        let refs = crate::aifix::refs(&all, &[], &AdaptedMap::new());
        let mut m = AdaptedMap::new();
        m.insert("keep_graphics_pipelines".into(), adapted(Store::Settings, "layer", "on", Source::Log, now()));
        m.insert("upscaler_mode".into(), adapted(Store::Settings, "picture", "balanced", Source::Ai, now()));
        // the hardware value is the current one: no hardware row
        let p = preview_adapted(&all, vec![pic("upscaler_mode", "quality")], Some(Layer { adapted: &m, refs: &refs, now: &now() }));
        assert_eq!(
            rows_of(&p),
            [
                ("keep_graphics_pipelines".into(), "off".into(), "on".into(), None, true),
                ("upscaler_mode".into(), "quality".into(), "balanced".into(), None, true),
            ]
        );
        assert_eq!(row_of(&p, "keep_graphics_pipelines").unwrap().rec.section, "layer");
    }

    /// The ticked rows: the value shown (adapted or standard) and nothing else.
    #[test]
    fn select_takes_the_shown_value_only() {
        let all = crate::aifix::tests::all();
        let recs = vec![pic("upscaler_mode", "balanced"), pic("frame_rate", "60")];
        let refs = crate::aifix::refs(&all, &recommended(&all, recs.clone()), &AdaptedMap::new());
        let mut m = AdaptedMap::new();
        m.insert("upscaler_mode".into(), adapted(Store::Settings, "picture", "performance", Source::Log, now()));
        let p = preview_adapted(&all, recs, Some(Layer { adapted: &m, refs: &refs, now: &now() }));
        let pick = |k: &str, v: &str| Pick { key: k.into(), value: v.into() };
        assert_eq!(select("en", &p, &[pick("upscaler_mode", "performance")]).unwrap(), [pic("upscaler_mode", "performance")]);
        assert_eq!(
            select("en", &p, &[pick("upscaler_mode", "balanced"), pick("frame_rate", "60")]).unwrap(),
            [pic("upscaler_mode", "balanced"), pic("frame_rate", "60")]
        );
        assert!(select("en", &p, &[]).unwrap().is_empty());
        // a value the setting takes but the dialog does not show, a key without a row, a key twice
        for bad in [
            vec![pick("upscaler_mode", "default")],
            vec![pick("frame_rate", "120")],
            vec![pick("console", "series-s")],
            vec![pick("upscaler_mode", "performance"), pick("upscaler_mode", "balanced")],
        ] {
            let e = select("en", &p, &bad).unwrap_err();
            assert!(e.contains("no longer applies"), "{e}");
        }
    }

    /// Applying with the adapted layer on a real file: the adapted value or the standard as
    /// picked, a key no hardware rule sets, validated again by the save; a stale adapted value
    /// is neither shown nor written.
    #[test]
    fn apply_selected_with_adapted_values() {
        let d = install_with("adapted", REAL_SETTINGS, "hdr = on\n");
        let path = store_path(&d, Store::Settings);
        // the reference as the launcher builds it (`aifix::schema`), from the files now
        let refs_now = || {
            let mut full = settings::load_all("en", &d).unwrap();
            let missing = missing_appendable(&full.game);
            full.game.extend(missing);
            crate::aifix::refs(&full, &recommended(&full, recommend(&rtx5080(), true)), &AdaptedMap::new())
        };
        let refs = refs_now();
        let mut m = AdaptedMap::new();
        m.insert("upscaler_mode".into(), adapted(Store::Settings, "picture", "performance", Source::Log, now()));
        m.insert("local_shadow_quality".into(), adapted(Store::Settings, "untested", "medium", Source::Ai, now()));
        m.insert(
            "texture_detail".into(),
            adapted(Store::Settings, "picture", "1 level down", Source::Log, Basis { driver: "1.0".into(), larp: String::new() }),
        );
        let layer = Layer { adapted: &m, refs: &refs, now: &now() };
        let all = settings::load_all("en", &d).unwrap();
        let p = preview_adapted(&all, recommend(&rtx5080(), true), Some(layer));
        let shadow = row_of(&p, "local_shadow_quality").unwrap();
        assert_eq!((shadow.label_key, shadow.current.as_str(), shadow.rec.section.as_str()), (None, "default", "untested"));
        assert!(!shadow.label.is_empty());
        assert_eq!(row_of(&p, "texture_detail"), None, "stale: not shown");
        assert_eq!(row_of(&p, "upscaler_mode").unwrap().standard.as_deref(), Some("quality"));

        let pick = |k: &str, v: &str| Pick { key: k.into(), value: v.into() };
        // a stale adapted value refused, nothing written
        let e = apply_selected("en", &d, &rtx5080(), Some(layer), &[pick("upscaler", "dlss"), pick("texture_detail", "1 level down")])
            .unwrap_err();
        assert!(e.contains("no longer applies"), "{e}");
        assert_eq!(fs::read_to_string(&path).unwrap(), REAL_SETTINGS);
        // the standard of one row, the adapted value of another
        apply_selected("en", &d, &rtx5080(), Some(layer), &[pick("upscaler_mode", "quality"), pick("local_shadow_quality", "medium")])
            .unwrap();
        let game = ini::parse(&fs::read_to_string(&path).unwrap());
        let get = |sec: &str, key: &str| game.iter().find(|s| s.section == sec && s.key == key).map(|s| s.value.clone());
        assert_eq!(get("picture", "upscaler_mode").as_deref(), Some("quality"));
        assert_eq!(get("untested", "local_shadow_quality").as_deref(), Some("medium"));
        assert_eq!(get("picture", "texture_detail").as_deref(), Some("default"));
        assert_eq!(get("picture", "upscaler").as_deref(), Some("default"), "not ticked");
        // done: the rows are gone (the adapted upscaler_mode still differs and stays proposed)
        let all = settings::load_all("en", &d).unwrap();
        let refs = refs_now();
        let p = preview_adapted(&all, recommend(&rtx5080(), true), Some(Layer { adapted: &m, refs: &refs, now: &now() }));
        assert_eq!(row_of(&p, "local_shadow_quality"), None);
        let u = row_of(&p, "upscaler_mode").unwrap();
        assert_eq!((u.current.as_str(), u.rec.value.as_str(), u.standard.as_deref()), ("quality", "performance", None));
        let _ = fs::remove_dir_all(&d);
    }
}
