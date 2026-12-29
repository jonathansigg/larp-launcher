//! The settings larp-more-better shares with larp, for the Settings page. Started by its own
//! launcher it reads every setting from `lmb.toml` in its folder, not from the `settings.ini` and
//! `menu_style.ini` beside its saves, so that is the file changed here: only the values of the
//! keys in `OPTIONS`, everything else in it stays as it is.
//!
//! The keys, values and defaults are those of v0.9.1 (`larp-settings-core/src/registry.rs` there).
//! What a later version no longer takes it ignores and logs.

use crate::i18n::{tr, trf};
use crate::{durable, lmb};
use serde::{Deserialize, Serialize};
use std::fs;
use std::io;
use std::path::Path;
use toml_edit::{DocumentMut, Item, Table, Value};

pub const FILE: &str = "lmb.toml";
/// Their unfinished settings change; their launcher completes or undoes it at its next start.
pub(crate) const PENDING: &str = "settings-backup/pending.json";
/// The copies made before a write: the file as it was before our first one, and before the last.
const BACKUP: &str = "launcher-backups/lmb.toml";
const FIRST: &str = "first.toml";
const PREVIOUS: &str = "previous.toml";
/// The word for a key that is not in the file, where that leaves the value to the game.
const DEFAULT: &str = "default";
const RAW: &str = "raw_block";

#[derive(Clone, Copy)]
enum Kind {
    Bool,
    Int(i64, i64),
    /// The values as text; the file has a number.
    Float(&'static [&'static str]),
    /// The words; the file has a string.
    Choice(&'static [&'static str]),
}

struct Opt {
    /// The card on the page.
    group: &'static str,
    section: &'static str,
    key: &'static str,
    /// larp's settings.ini key, which has the texts.
    text: &'static str,
    kind: Kind,
    /// What a missing key means; `DEFAULT`: the game's own value, and choosing it removes the key.
    default: &'static str,
    /// The variables (by spaces) that win over the setting when `[overrides]` has one.
    env: &'static str,
}

const fn display(key: &'static str, text: &'static str, kind: Kind, default: &'static str, env: &'static str) -> Opt {
    Opt { group: "display", section: "display", key, text, kind, default, env }
}

const fn graphics(key: &'static str, text: &'static str, kind: Kind, default: &'static str, env: &'static str) -> Opt {
    Opt { group: "graphics", section: "graphics", key, text, kind, default, env }
}

/// A controller or mouse option, on the Controls page.
const fn controller(key: &'static str, text: &'static str, kind: Kind, default: &'static str, env: &'static str) -> Opt {
    Opt { group: "controller", section: "controls", key, text, kind, default, env }
}

/// On the Mods page.
const fn mods(key: &'static str, text: &'static str, kind: Kind, default: &'static str, env: &'static str) -> Opt {
    Opt { group: "mods", section: "mods", key, text, kind, default, env }
}

/// A field of the game larp-more-better has not tested; larp lists it as untested too.
const fn raw(key: &'static str, kind: Kind) -> Opt {
    Opt { group: "untested", section: RAW, key, text: key, kind, default: DEFAULT, env: "" }
}

const QUALITY: Kind = Kind::Choice(&["low", "medium", "high", "ultra"]);
const BVH: Kind = Kind::Choice(&["low", "medium", "high", "ultra", "ultra+"]);
const INHERITED: Kind = Kind::Choice(&["default", "low", "medium", "high", "ultra"]);

#[rustfmt::skip]
const OPTIONS: &[Opt] = &[
    display("resolution", "resolution", Kind::Choice(&["match_monitor", "5120x2160", "3840x2160", "5120x1440", "3840x1600", "3440x1440", "2560x1600", "2560x1440", "2560x1080", "1920x1200", "1920x1080", "1664x936", "1280x720"]), "match_monitor", "LARP_RESOLUTION LARP_NATIVE_OUTPUT LARP_NATIVE_SIZE"),
    display("window_mode", "display_mode", Kind::Choice(&["borderless", "fullscreen", "windowed"]), "borderless", "LARP_DISPLAY_MODE"),
    display("frame_rate", "frame_rate", Kind::Int(0, 1000), "0", "LARP_FRAME_RATE"),
    display("sync_interval", "sync_interval", Kind::Int(1, 4), DEFAULT, "LARP_SYNC_INTERVAL"),
    display("gamma", "gamma", Kind::Int(0, 30), DEFAULT, ""),
    display("hdr", "hdr", Kind::Bool, "off", "LARP_HDR"),
    display("hdr_peak_nits", "hdr_max_nits", Kind::Int(0, 10000), "0", "LARP_HDR_PEAK_NITS"),
    display("hdr_paper_white", "hdr_paper_white", Kind::Int(80, 500), "203", "LARP_HDR_PAPER_WHITE"),
    Opt { group: "display", section: "controls", key: "first_person", text: "first_person", kind: Kind::Bool, default: "off", env: "LARP_FIRST_PERSON" },
    graphics("upscaler", "upscaler", Kind::Choice(&["off", "dlss", "fsr", "dittosr", "xess"]), "dlss", "LARP_UPSCALER"),
    graphics("upscaler_mode", "upscaler_mode", Kind::Choice(&["native", "ultra-quality", "quality", "balanced", "perf", "ultra-perf"]), "quality", "LARP_UPSCALER_SCALE"),
    graphics("sharpening", "upscaler_sharpening", Kind::Float(&["0", "0.1", "0.2", "0.3", "0.4", "0.5", "0.6", "0.7", "0.8", "0.9", "1"]), "0", "LARP_SHARPENING"),
    graphics("fg_multiplier", "frame_generation", Kind::Choice(&["off", "2x", "3x", "4x", "5x", "6x"]), "off", "LARP_FRAME_GENERATION LARP_XESS_FG"),
    graphics("fg_backend", "frame_generator", Kind::Choice(&["auto", "off", "dlss_streamline", "dlss_ngx", "fsr", "xess", "mvfg"]), "auto", "LARP_FG_BACKEND LARP_FRAME_GENERATOR LARP_XESS_FG"),
    graphics("latency_mode", "reflex", Kind::Choice(&["off", "reflex", "reflex_boost", "frame_warp"]), "reflex", "LARP_REFLEX LARP_FRAME_WARP"),
    graphics("texture_detail", "texture_detail", Kind::Choice(&["full", "1 level down", "2 levels down"]), "full", "LARP_TEXTURE_DETAIL"),
    graphics("scaling_mode", "scaling_mode", Kind::Choice(&["default", "1/1", "1/2", "2/3", "3/4", "4/5", "5/6", "7/8", "9/10", "11/12", "14/15", "29/30"]), DEFAULT, ""),
    graphics("taa", "taa", Kind::Choice(&["default", "0", "1", "2"]), DEFAULT, ""),
    graphics("motion_blur", "motion_blur", Kind::Bool, "on", ""),
    graphics("motion_blur_scale", "motion_blur_scale", Kind::Float(&["0.25", "0.5", "0.75", "1", "1.5", "2"]), "1", ""),
    graphics("motion_blur_limit", "motion_blur_limit", Kind::Float(&["4", "8", "12", "16", "24", "32"]), "16", ""),
    graphics("directional_shadow_quality", "directional_shadow_quality", INHERITED, DEFAULT, ""),
    graphics("local_shadow_quality", "local_shadow_quality", INHERITED, DEFAULT, ""),
    graphics("soft_shadows", "shadow_soft_shadows", INHERITED, DEFAULT, ""),
    graphics("reflection_quality", "reflection_quality", INHERITED, DEFAULT, ""),
    graphics("volumetrics_quality", "volumetrics_quality", INHERITED, DEFAULT, ""),
    graphics("water_quality", "water_quality", INHERITED, DEFAULT, ""),
    graphics("tree_tessellation", "tree_tessellation_enabled", Kind::Bool, "off", ""),
    graphics("lod_scale", "lod_scale", Kind::Choice(&["default", "0.25", "0.5", "0.75", "1", "1.5", "2", "4"]), DEFAULT, ""),
    graphics("stream_budget", "stream_budget", Kind::Int(0, 65536), "0", ""),
    controller("prompts", "prompts", Kind::Choice(&["auto", "xbox", "playstation", "steam", "keys"]), "auto", "LARP_PROMPTS"),
    controller("mixed_input", "mixed_input", Kind::Bool, "on", "LARP_MIXED_INPUT"),
    controller("pad_first_person", "pad_first_person", Kind::Choice(&["off", "square_dpad_down", "stick_clicks", "steam_grip"]), "off", "LARP_PAD_FIRST_PERSON"),
    controller("ds_haptics", "ds_haptics", Kind::Bool, "on", "LARP_DS_HAPTICS"),
    controller("ds_haptics_gain", "ds_haptics_gain", Kind::Int(-12, 12), "0", "LARP_HAPTICS_GAIN_DB"),
    controller("ds_ps5_feel", "ds_ps5_feel", Kind::Choice(&["auto", "on", "off"]), "auto", "LARP_DS_PS5_FEEL"),
    controller("ds_triggers", "ds_triggers", Kind::Bool, "on", "LARP_DS_TRIGGERS"),
    controller("ds_trigger_strength", "ds_trigger_strength", Kind::Int(0, 100), "100", "LARP_DS_TRIGGER_STRENGTH"),
    controller("ds_trigger_rumble", "ds_trigger_rumble", Kind::Bool, "on", "LARP_DS_TRIGGER_RUMBLE"),
    controller("ds_speaker", "ds_speaker", Kind::Bool, "on", "LARP_DS_SPEAKER"),
    controller("ds_speaker_gain", "ds_speaker_gain", Kind::Int(-12, 12), "0", "LARP_DS_SPEAKER_GAIN_DB"),
    controller("ds_police_radio", "ds_police_radio", Kind::Bool, "on", "LARP_DS_POLICE_RADIO"),
    controller("ds_lightbar", "ds_lightbar", Kind::Bool, "on", "LARP_DS_LIGHTBAR"),
    controller("ds_touchpad_map", "ds_touchpad_map", Kind::Bool, "on", "LARP_DS_TOUCHPAD_MAP"),
    mods("clean_launch", "clean_launch", Kind::Bool, "off", "LARP_NO_MODS"),
    raw("desired_fps", Kind::Choice(&["30", "40", "60"])),
    raw("global_illumination_quality", QUALITY),
    raw("graphics_quality_preset", Kind::Choice(&["0", "1", "2", "3"])),
    raw("lighting_quality", QUALITY),
    raw("mirror_quality", QUALITY),
    raw("particle_quality", QUALITY),
    raw("subsurface_scatter_quality", QUALITY),
    raw("tessellation", QUALITY),
    raw("texture_quality", QUALITY),
    raw("async_compute_enabled", Kind::Bool),
    raw("alpha_transmission", QUALITY),
    raw("bvh_quality", BVH),
    raw("damage_models_enabled", Kind::Bool),
    raw("decal_quality", QUALITY),
    raw("decoration_resolution_shift", Kind::Choice(&["0", "1", "2", "3"])),
    raw("deepsurface_quality", QUALITY),
    raw("directional_screen_space_shadow_quality", Kind::Choice(&["0", "1", "2", "3"])),
    raw("fur_display_quality", QUALITY),
    raw("grass_lod", Kind::Choice(&["0.25", "0.5", "0.75", "1", "1.5", "2", "4"])),
    raw("hair_gpu_memory_budget", QUALITY),
    raw("hair_simulation_quality", QUALITY),
    raw("tex_lod_scale_global", Kind::Choice(&["0.25", "0.5", "0.75", "1", "1.5", "2", "4"])),
    raw("tex_lod_scale_mat_high", Kind::Choice(&["0.0625", "0.125", "0.1875", "0.25", "0.375", "0.5", "1"])),
    raw("tex_lod_scale_mat_med", Kind::Choice(&["0.125", "0.25", "0.375", "0.5", "0.75", "1", "2"])),
    raw("tex_lod_scale_mat_low", Kind::Choice(&["0.25", "0.5", "0.75", "1", "1.5", "2", "4"])),
    raw("tex_lod_scale_buildings", Kind::Choice(&["0.25", "0.5", "0.75", "1", "1.5", "2", "4"])),
    raw("tex_lod_scale_objects", Kind::Choice(&["0.25", "0.5", "0.75", "1", "1.5", "2", "4"])),
    raw("tex_lod_scale_hd", Kind::Choice(&["0.25", "0.5", "0.75", "1", "1.5", "2", "4"])),
    raw("tex_lod_scale_orphan_hd", Kind::Choice(&["0.25", "0.5", "0.75", "1", "1.5", "2", "4"])),
    raw("tex_lod_scale_lod", Kind::Choice(&["0.5", "1", "1.5", "2", "3", "4", "8"])),
    raw("tex_lod_scale_slod1", Kind::Choice(&["1", "2", "3", "4", "6", "8", "16"])),
    raw("tex_lod_scale_slod2", Kind::Choice(&["2", "4", "6", "8", "12", "16", "32"])),
    raw("tex_lod_scale_slod3", Kind::Choice(&["4", "8", "12", "16", "24", "32", "64"])),
    raw("tex_lod_scale_slod4", Kind::Choice(&["8", "16", "24", "32", "48", "64", "128"])),
    raw("small_cull_threshold", Kind::Choice(&["0", "0.5", "1", "2", "4"])),
    raw("max_tex_upgrades_per_frame", Kind::Choice(&["1", "2", "5", "10", "20", "40"])),
    raw("texture_streaming_quality", QUALITY),
    raw("lens_flares_screen_res_div_exponent", Kind::Choice(&["0", "1", "2", "3", "4"])),
    raw("ped_max_texture_quality", QUALITY),
    raw("ped_prop_max_texture_quality", QUALITY),
    raw("pom_quality", QUALITY),
    raw("rt_directional_shadows", QUALITY),
    raw("rt_local_shadows", QUALITY),
    raw("rt_lod_light_shadows", Kind::Bool),
    raw("rt_dynamic_shadows", Kind::Bool),
    raw("shadow_alpha_shadow_quality", QUALITY),
    raw("shadow_alpha_tinted_shadows", Kind::Bool),
    raw("shadow_grass_shadows", QUALITY),
    raw("shadow_long_shadows", Kind::Bool),
    raw("shadow_particle_shadows", Kind::Bool),
    raw("sharpen_intensity", Kind::Choice(&["0", "0.25", "0.5", "0.75", "1", "1.25", "1.5", "2"])),
    raw("ssro_sample_count", Kind::Choice(&["1", "2", "4", "8"])),
    raw("transfer_queues_enabled", Kind::Bool),
    raw("tree_quality", QUALITY),
    raw("imposter_quality", QUALITY),
    raw("vehicle_lod_bias", Kind::Choice(&["-1", "-0.5", "0", "0.5", "1"])),
    raw("vehicle_max_texture_quality", QUALITY),
    raw("vehicle_hd_count", Kind::Choice(&["0", "1", "2", "3", "4", "6", "8"])),
    raw("volumetrics_lighting_quality", QUALITY),
    raw("volumetrics_raymarch_resolution_unclamped", Kind::Bool),
    raw("water_lighting_quality", QUALITY),
    raw("water_reflection_res_x", Kind::Choice(&["256", "512", "1024", "2048"])),
    raw("water_reflection_res_y", Kind::Choice(&["128", "256", "512", "1024"])),
    raw("water_reflection_ssr", Kind::Bool),
    raw("water_simulation_quality", QUALITY),
    raw("water_surface_wave_sim_quality", QUALITY),
    raw("water_tessellation_quality", QUALITY),
    raw("weapon_max_texture_quality", QUALITY),
    raw("world_height_shadow_quality", Kind::Choice(&["0", "1", "2", "3"])),
    raw("map_msaa", Kind::Bool),
    raw("vrs_enabled", Kind::Bool),
    raw("timecycle_quality", QUALITY),
    raw("manual_mip_bias", Kind::Choice(&["-2", "-1", "-0.5", "0", "0.5", "1"])),
];

/// An older version's layout: with one of these beside the new keys only larp-more-better itself
/// can tell what counts. Its window rewrites the file when it is opened.
const OLD_GRAPHICS: [&str; 9] = [
    "frame_generator",
    "frame_generation",
    "streamline",
    "xess_fg",
    "reflex",
    "frame_warp",
    "upscaler_sharpening",
    "shadow_soft_shadows",
    "tree_tessellation_enabled",
];
const OLD_DISPLAY: [&str; 2] = ["display_mode", "hdr_game_nits"];

#[derive(Serialize, Debug, Clone, PartialEq)]
pub struct OptionInfo {
    /// `section.key`, what `Change` names.
    pub id: String,
    group: &'static str,
    /// larp's settings.ini key with the label and the explanation.
    text: &'static str,
    /// "bool", "int" or "choice".
    kind: &'static str,
    choices: Vec<&'static str>,
    min: i64,
    max: i64,
    default: &'static str,
    pub value: String,
    /// The variable in `[overrides]` that decides instead; the setting has no effect.
    pub fixed: Option<&'static str>,
}

#[derive(Serialize, Debug)]
pub struct Loaded {
    pub file: String,
    pub options: Vec<OptionInfo>,
    /// Why the file cannot be used; `options` is empty then.
    pub error: Option<String>,
}

#[derive(Deserialize, Debug, Clone)]
pub struct Change {
    pub id: String,
    pub value: String,
}

fn same_number(a: &str, b: &str) -> bool {
    matches!((a.parse::<f64>(), b.parse::<f64>()), (Ok(a), Ok(b)) if (a - b).abs() < 1e-6)
}

impl Opt {
    fn id(&self) -> String {
        format!("{}.{}", self.section, self.key)
    }

    /// `text` as larp-more-better writes it, or None where it does not take it.
    fn accepted(&self, text: &str) -> Option<String> {
        let text = text.trim();
        if text == DEFAULT && self.default == DEFAULT {
            return Some(DEFAULT.into());
        }
        match self.kind {
            Kind::Bool => match text.to_ascii_lowercase().as_str() {
                "true" | "on" | "1" | "yes" => Some("on".into()),
                "false" | "off" | "0" | "no" => Some("off".into()),
                _ => None,
            },
            Kind::Int(min, max) => text.parse::<i64>().ok().filter(|n| (min..=max).contains(n)).map(|n| n.to_string()),
            Kind::Float(list) | Kind::Choice(list) => {
                list.iter().find(|c| c.eq_ignore_ascii_case(text) || same_number(c, text)).map(|c| c.to_string())
            }
        }
    }

    /// The value for the file; None: the key goes. `value` is an `accepted` one.
    fn toml(&self, value: &str) -> Option<Value> {
        if value == DEFAULT {
            // also where the word could be written: the title's own value either way
            return None;
        }
        Some(match self.kind {
            Kind::Bool => Value::from(value == "on"),
            Kind::Int(..) => Value::from(value.parse::<i64>().unwrap_or_default()),
            Kind::Float(_) => Value::from(value.parse::<f64>().unwrap_or_default()),
            Kind::Choice(_) => Value::from(value),
        })
    }
}

/// The value larp-more-better takes another spelling of `text` for (`canonical_value` in its
/// `toml/migration.rs`), as a file edited by hand may have it.
fn spelled<'a>(key: &str, text: &'a str) -> &'a str {
    let lower = text.trim().to_ascii_lowercase();
    match (key, lower.as_str()) {
        ("resolution", "default" | "monitor") => "match_monitor",
        ("frame_rate", "off" | "unlimited") | ("hdr_peak_nits", "auto" | "display") | ("sharpening", "off") => "0",
        ("upscaler_mode", "performance") => "perf",
        ("upscaler_mode", "ultra performance" | "ultra-performance") => "ultra-perf",
        ("upscaler_mode", "ultra quality") => "ultra-quality",
        ("fg_backend", "skodar" | "streamline" | "on" | "sl") => "dlss_streamline",
        ("fg_backend", "ngx" | "native") => "dlss_ngx",
        ("fg_multiplier", "false" | "0") => "off",
        ("fg_multiplier", "on" | "true" | "1" | "2") => "2x",
        ("fg_multiplier", "3") => "3x",
        ("fg_multiplier", "4") => "4x",
        ("fg_multiplier", "5") => "5x",
        ("fg_multiplier", "6") => "6x",
        _ => text,
    }
}

pub(crate) fn scalar(item: &Item) -> Option<String> {
    match item.as_value()? {
        Value::String(s) => Some(s.value().clone()),
        Value::Integer(n) => Some(n.value().to_string()),
        Value::Float(n) => Some(n.value().to_string()),
        Value::Boolean(b) => Some(b.value().to_string()),
        _ => None,
    }
}

pub(crate) fn item<'a>(doc: &'a DocumentMut, section: &str, key: &str) -> Option<&'a Item> {
    doc.get(section)?.as_table_like()?.get(key)
}

fn old_layout(doc: &DocumentMut) -> bool {
    let has = |section: &str, key: &str| item(doc, section, key).is_some();
    let raw_key = |key: &str| OPTIONS.iter().any(|o| o.section == RAW && o.key == key);
    let raw = doc.get(RAW).and_then(Item::as_table_like);
    has("graphics", "game")
        || OLD_GRAPHICS.iter().any(|k| has("graphics", k))
        || OLD_DISPLAY.iter().any(|k| has("display", k))
        || item(doc, "graphics", "upscaler").and_then(scalar).is_some_and(|v| v.replace('_', "-").eq_ignore_ascii_case("dlss-rr"))
        // [graphics] keys in [raw_block] and the other way round
        || raw.is_some_and(|t| t.iter().any(|(k, _)| OPTIONS.iter().any(|o| o.section != RAW && o.key == k)))
        || doc.get("graphics").and_then(Item::as_table_like).is_some_and(|t| t.iter().any(|(k, _)| raw_key(k)))
}

/// The file's text without its byte order mark, and parsed. Err: a text for the user.
pub(crate) fn read(lang: &str, dir: &Path) -> Result<(String, DocumentMut), String> {
    let path = dir.join(FILE);
    let open_once = || tr(lang, "err.lmb_settings_open").to_string();
    // a link could lead the write to a file that is not theirs
    if crate::install::is_link(&path) || dir.join(PENDING).exists() {
        return Err(open_once());
    }
    let text = match fs::read(&path) {
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Err(open_once()),
        Err(e) => return Err(trf(lang, "err.read_file", &[("file", FILE), ("e", &e.to_string())])),
        Ok(bytes) => String::from_utf8(bytes).map_err(|_| open_once())?,
    };
    let doc: DocumentMut = text.trim_start_matches('\u{feff}').parse().map_err(|_| open_once())?;
    if old_layout(&doc) {
        return Err(open_once());
    }
    Ok((text, doc))
}

pub(crate) fn fixed(doc: &DocumentMut, env: &'static str) -> Option<&'static str> {
    let list = doc.get("overrides")?.as_table_like()?;
    env.split(' ').find(|e| !e.is_empty() && list.iter().any(|(k, _)| k.eq_ignore_ascii_case(e)))
}

fn info(doc: &DocumentMut, o: &Opt) -> OptionInfo {
    // a value larp-more-better does not take counts as a missing one, there too
    let value = item(doc, o.section, o.key).and_then(scalar).and_then(|v| o.accepted(spelled(o.key, &v)));
    let mut choices = match o.kind {
        Kind::Float(list) | Kind::Choice(list) => list.to_vec(),
        Kind::Bool => vec!["off", "on"],
        Kind::Int(..) => Vec::new(),
    };
    if o.default == DEFAULT && !choices.is_empty() && !choices.contains(&DEFAULT) {
        choices.insert(0, DEFAULT);
    }
    let (min, max) = if let Kind::Int(min, max) = o.kind { (min, max) } else { (0, 0) };
    OptionInfo {
        id: o.id(),
        group: o.group,
        text: o.text,
        kind: match o.kind {
            Kind::Bool if o.default != DEFAULT => "bool",
            Kind::Int(..) => "int",
            _ => "choice",
        },
        choices,
        min,
        max,
        default: o.default,
        value: value.unwrap_or_else(|| o.default.to_string()),
        fixed: fixed(doc, o.env),
    }
}

/// The options with their values in `dir`. Only reads.
pub fn load(lang: &str, dir: &Path) -> Loaded {
    let file = dir.join(FILE).display().to_string();
    match read(lang, dir) {
        Ok((_, doc)) => Loaded { file, options: OPTIONS.iter().map(|o| info(&doc, o)).collect(), error: None },
        Err(e) => Loaded { file, options: Vec::new(), error: Some(e) },
    }
}

fn set(doc: &mut DocumentMut, o: &Opt, value: Option<Value>) -> Result<(), ()> {
    let Some(mut value) = value else {
        if let Some(t) = doc.get_mut(o.section).and_then(Item::as_table_like_mut) {
            t.remove(o.key);
        }
        return Ok(());
    };
    let table = doc.entry(o.section).or_insert(Item::Table(Table::new())).as_table_like_mut().ok_or(())?;
    match table.get_mut(o.key) {
        Some(Item::Value(old)) => {
            // the comment behind it stays
            *value.decor_mut() = old.decor().clone();
            *old = value;
        }
        Some(_) => return Err(()),
        None => {
            table.insert(o.key, Item::Value(value));
        }
    }
    Ok(())
}

/// Makes `changes` in `doc`; whether anything is different then.
fn change(lang: &str, doc: &mut DocumentMut, changes: &[Change]) -> Result<bool, String> {
    let mut any = false;
    for c in changes {
        let invalid = || trf(lang, "err.lmb_setting", &[("key", &c.id), ("v", &c.value)]);
        let o = OPTIONS.iter().find(|o| o.id() == c.id).ok_or_else(invalid)?;
        let value = o.accepted(&c.value).ok_or_else(invalid)?;
        if info(doc, o).value == value {
            continue;
        }
        set(doc, o, o.toml(&value)).map_err(|()| invalid())?;
        any = true;
    }
    Ok(any)
}

/// `doc` as text, with the line ends and the byte order mark of the file's `text`.
fn rendered(text: &str, doc: &DocumentMut) -> String {
    let mut out = doc.to_string();
    if text.contains("\r\n") {
        out = out.replace("\r\n", "\n").replace('\n', "\r\n");
    }
    if text.starts_with('\u{feff}') {
        out.insert(0, '\u{feff}');
    }
    out
}

/// Copies the file before it is written: once as it was before our first write, and each time as
/// the previous one.
fn keep(dir: &Path) -> io::Result<()> {
    let to = dir.join(BACKUP);
    if [dir.join("launcher-backups"), to.clone()].iter().any(|p| crate::install::is_link(p)) {
        return Err(io::Error::other("link"));
    }
    fs::create_dir_all(&to)?;
    let from = dir.join(FILE);
    if !to.join(FIRST).exists() {
        durable::replace_with_copy(&from, &to.join(FIRST))?;
    }
    durable::replace_with_copy(&from, &to.join(PREVIOUS))
}

/// Writes `changes`, all or none. The caller has checked that the game does not run and no job
/// does; larp-more-better's own programs are checked and kept out here.
pub fn save(lang: &str, dir: &Path, changes: &[Change]) -> Result<(), String> {
    lmb::check_idle(lang, dir)?;
    write(lang, dir, changes)
}

fn write(lang: &str, dir: &Path, changes: &[Change]) -> Result<(), String> {
    edit(lang, dir, |doc| change(lang, doc, changes))
}

/// Changes the file with `f`, which says whether anything is different; the file is copied first.
/// As with `save` the caller has checked that nothing runs.
pub(crate) fn edit(lang: &str, dir: &Path, f: impl FnOnce(&mut DocumentMut) -> Result<bool, String>) -> Result<(), String> {
    let _theirs = lmb::lock(lang, dir, &[lmb::START_LOCK])?;
    let (text, mut doc) = read(lang, dir)?;
    if !f(&mut doc)? {
        return Ok(());
    }
    let fail = |e: io::Error| trf(lang, "err.write_file", &[("file", FILE), ("e", &e.to_string())]);
    keep(dir).map_err(fail)?;
    durable::write_atomic(&dir.join(FILE), rendered(&text, &doc).as_bytes()).map_err(fail)
}

#[cfg(test)]
#[path = "lmb_settings_tests.rs"]
mod tests;
