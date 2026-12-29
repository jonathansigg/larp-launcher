//! larp-more-better's settings, for the Settings page and, by `group`, the controller options of
//! the Controls page and the switch of the Mods page. Started by its own launcher it reads every
//! setting from `lmb.toml` in its folder, not from the `settings.ini` and `menu_style.ini` beside
//! its saves, so that is the file changed here: only the values of the keys in `OPTIONS`,
//! everything else in it stays as it is.
//!
//! The keys, values and defaults are those of v0.9.1: its registry
//! (`larp-settings-core/src/registry.rs`) and what only its in-game menu writes, the rows of
//! `larp-game/src/settings.rs` in `[graphics.game]` and of `larp-hle/src/settings/extra.rs` in
//! `[ui]`. What a later version no longer takes it ignores and logs. Not offered: `[meta]` but the
//! console (its own state), `allow_custom_binary` (switches its check of larp.exe off),
//! `skipped_version`, free `[overrides]`. The key mapping in `[controls]` is in `lmb_controls`.

use crate::i18n::{tr, trf};
use crate::{durable, lmb, screen};
use serde::{Deserialize, Serialize};
use std::fs;
use std::io;
use std::path::Path;
use toml_edit::{DocumentMut, Item, Table, TableLike, Value};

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
/// Where its in-game menu keeps the rows that have no place of their own, all as strings.
const GAME: &str = "graphics.game";

#[derive(Clone, Copy)]
enum Kind {
    Bool,
    Int(i64, i64),
    /// The values as text; the file has a number.
    Float(&'static [&'static str]),
    /// The words; the file has a string.
    Choice(&'static [&'static str]),
    /// The numbers offered; the file has an integer.
    IntChoice(&'static [&'static str]),
    /// A whole number the file has as a string.
    IntText(i64, i64),
    /// A number with this many decimals, from `.0` to `.1` in steps of `.2`, all in units of the
    /// last decimal; the file has it as a string.
    Fine(i64, i64, i64, usize),
    /// "primary", a number from 2 in the order of `screen::numbered`, or a `\\.\DISPLAYn`.
    Monitor,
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

const fn other(group: &'static str, section: &'static str, key: &'static str, kind: Kind, default: &'static str, env: &'static str) -> Opt {
    Opt { group, section, key, text: key, kind, default, env }
}

/// A row only its in-game menu has.
const fn game(group: &'static str, key: &'static str, kind: Kind, env: &'static str) -> Opt {
    Opt { group, section: GAME, key, text: key, kind, default: DEFAULT, env }
}

const HUNDREDTHS_1: Kind = Kind::Fine(0, 100, 1, 2);
const HUNDREDTHS_2: Kind = Kind::Fine(0, 200, 1, 2);
const HUNDREDTHS_4: Kind = Kind::Fine(0, 400, 1, 2);
const PERCENT: Kind = Kind::Int(0, 100);
const OFF_ON: Kind = Kind::Choice(&["off", "on"]);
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
    display("monitor", "monitor", Kind::Monitor, "primary", "LARP_MONITOR"),
    display("vsync", "vsync", Kind::Bool, "off", "LARP_VSYNC"),
    display("frame_pacing", "frame_pacing", Kind::Choice(&["manual", "auto_vrr"]), "manual", "LARP_FRAME_PACING"),
    display("no_tearing", "no_tearing", Kind::Bool, "off", "LARP_NO_TEARING"),
    display("background_fps", "background_fps", Kind::Int(0, 240), "30", "LARP_UNFOCUSED_FPS"),
    display("stretch", "stretch", Kind::Bool, "off", "LARP_STRETCH"),
    display("hdr_auto", "hdr_auto", Kind::Bool, "on", "LARP_HDR_AUTO"),
    display("hdr_brightness", "hdr_brightness", Kind::Float(&["0.25", "0.5", "0.55", "0.6", "0.65", "0.7", "0.75", "0.8", "0.85", "0.9", "0.95", "1", "1.05", "1.1", "1.15", "1.2", "1.25", "1.3", "1.35", "1.4", "1.45", "1.5", "1.55", "1.6", "1.65", "1.7", "1.75", "1.8", "1.85", "1.9", "1.95", "2", "2.5", "3", "4"]), "1", "LARP_HDR_BRIGHTNESS"),
    display("hdr_tonemap", "hdr_tonemap", Kind::Choice(&["vanilla", "off", "renodrt", "renodx", "psychov", "aces", "dice", "reinhard"]), "vanilla", "LARP_HDR_TONEMAP"),
    game("display", "exposure", Kind::Choice(&["-2.0", "-1.5", "-1.0", "-0.75", "-0.5", "-0.25", "0.0", "+0.25", "+0.5", "+0.75", "+1.0", "+1.5", "+2.0"]), "LARP_EXPOSURE"),
    game("display", "hud_placement", Kind::Choice(&["centered", "screen edges"]), "LARP_HUD_PLACEMENT"),
    game("display", "hud_scale", Kind::Choice(&["50%", "75%", "100%", "125%", "150%"]), "LARP_HUD_SCALE"),
    Opt { group: "display", section: "controls", key: "first_person", text: "first_person", kind: Kind::Bool, default: "off", env: "LARP_FIRST_PERSON" },
    other("display", "controls", "first_person_fov", Kind::Int(60, 120), "0", ""),
    graphics("upscaler", "upscaler", Kind::Choice(&["off", "dlss", "fsr", "dittosr", "xess"]), "dlss", "LARP_UPSCALER"),
    graphics("upscaler_mode", "upscaler_mode", Kind::Choice(&["native", "ultra-quality", "quality", "balanced", "perf", "ultra-perf"]), "quality", "LARP_UPSCALER_SCALE"),
    graphics("sharpening", "upscaler_sharpening", Kind::Float(&["0", "0.1", "0.2", "0.3", "0.4", "0.5", "0.6", "0.7", "0.8", "0.9", "1"]), "0", "LARP_SHARPENING"),
    graphics("fg_multiplier", "frame_generation", Kind::Choice(&["off", "2x", "3x", "4x", "5x", "6x"]), "off", "LARP_FRAME_GENERATION LARP_XESS_FG"),
    graphics("fg_backend", "frame_generator", Kind::Choice(&["auto", "off", "dlss_streamline", "dlss_ngx", "fsr", "xess", "mvfg"]), "auto", "LARP_FG_BACKEND LARP_FRAME_GENERATOR LARP_XESS_FG"),
    graphics("latency_mode", "reflex", Kind::Choice(&["off", "reflex", "reflex_boost", "frame_warp"]), "reflex", "LARP_REFLEX LARP_FRAME_WARP"),
    graphics("dlss_preset", "dlss_preset", Kind::Choice(&["default", "j", "k", "l", "m"]), DEFAULT, "LARP_DLSS_PRESET"),
    graphics("ray_reconstruction", "ray_reconstruction", Kind::Bool, "off", "LARP_DLSS_RR LARP_UPSCALER"),
    graphics("rr_mode", "rr_mode", Kind::Choice(&["default", "native", "quality", "balanced", "perf", "ultra-perf"]), DEFAULT, "LARP_DLSS_RR_SCALE"),
    game("graphics", "rr_preset", Kind::Choice(&["auto", "d", "e", "f"]), "LARP_DLSS_RR_PRESET"),
    graphics("rt_ultra", "rt_ultra", Kind::Choice(&["off", "auto", "crisp", "max", "raw", "rr"]), "off", "LARP_RT_ULTRA"),
    graphics("fg_camera", "fg_camera", Kind::Choice(&["real", "projection"]), "real", "LARP_FG_CAMERA"),
    graphics("sharpen_mode", "sharpen_mode", Kind::Choice(&["cas", "nis"]), "cas", "LARP_SHARPEN_MODE"),
    graphics("texture_bias", "texture_bias", Kind::Choice(&["auto", "0", "0.25", "0.5", "0.75", "1", "1.25", "1.5", "2"]), "auto", "LARP_TEXTURE_BIAS"),
    graphics("aniso_16", "aniso_16", Kind::Bool, "on", "LARP_ANISO_16"),
    graphics("view_distance", "view_distance", Kind::Float(&["0.75", "1", "1.25", "1.5"]), "1", "LARP_LOD_SCALE_DEFAULT"),
    graphics("sun_shadow_sharpness", "sun_shadow_sharpness", Kind::Choice(&["100", "150", "200", "300", "400", "500", "700", "1000", "2000"]), "100", "LARP_SUN_SHADOW_SHARPNESS"),
    graphics("hair_tile_shadows", "hair_tile_shadows", Kind::Bool, "on", "LARP_HAIR_TILE_SHADOWS"),
    graphics("depth_of_field", "depth_of_field", Kind::Bool, "on", "LARP_DOF"),
    graphics("vignette", "vignette", Kind::Bool, "on", "LARP_VIGNETTE"),
    graphics("aim_vignette", "aim_vignette", Kind::Bool, "on", "LARP_AIM_VIGNETTE"),
    graphics("heatwave", "heatwave", Kind::Bool, "on", "LARP_SKIP_PIPELINES"),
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
    game("start", "language", Kind::Choice(&["en", "de", "fr", "es", "pt-BR", "pl", "tr", "ru", "zh-CN", "zh-TW"]), "LARP_LANGUAGE"),
    other("start", "meta", "console", Kind::Choice(&["series-x", "series-s"]), "series-x", ""),
    other("start", "graphics", "movies", Kind::Choice(&["off", "all"]), "off", ""),
    other("start", "graphics", "low_memory", Kind::Choice(&["auto", "on", "off"]), "auto", "LARP_LOW_MEMORY"),
    other("start", "graphics", "stream_budget", Kind::Int(0, 65536), "0", ""),
    other("start", "graphics", "card_budget", Kind::Int(0, 65536), "0", ""),
    other("start", "graphics", "vram_limit", Kind::Choice(&["off", "50", "55", "60", "65", "70", "75", "80", "85", "90", "95"]), "off", "LARP_CARD_BUDGET_PERCENT"),
    game("start", "nvapi_cvv", OFF_ON, "LARP_CVV"),
    other("start", "graphics", "ui_half", Kind::Choice(&["default", "off"]), DEFAULT, "LARP_UI_HALF"),
    other("start", "graphics", "prewarm_tier", Kind::Choice(&["full", "smart", "essential", "fast", "off"]), "smart", "LARP_PREWARM_TIER"),
    other("start", "graphics", "compile_speed", Kind::Choice(&["auto", "max", "high", "low"]), "auto", "LARP_PIPELINE_WORKERS"),
    other("start", "graphics", "shader_replace", Kind::Choice(&["auto", "on", "off"]), "auto", "LARP_SHADER_REPLACE"),
    Opt { group: "start", section: "overrides", key: "LARP_PIPELINE_WAIT_MS", text: "pipeline_wait", kind: Kind::IntText(0, 99), default: DEFAULT, env: "" },
    Opt { group: "start", section: "updates", key: "check_on_startup", text: "check_updates", kind: Kind::Bool, default: "on", env: "" },
    Opt { group: "start", section: "updates", key: "channel", text: "update_channel", kind: Kind::Choice(&["auto", "stable", "experimental"]), default: "auto", env: "" },
    other("overlay", "ui", "perf_overlay", Kind::Choice(&["off", "mini", "medium"]), "mini", "LARP_PERF_OVERLAY"),
    other("overlay", "ui", "perf_overlay_style", Kind::Choice(&["modern", "classic"]), "modern", "LARP_PERF_OVERLAY_STYLE"),
    other("overlay", "ui", "panel_corner", Kind::Choice(&["top-left", "top-center", "top-right", "bottom-left", "bottom-right"]), "top-right", "LARP_PANEL_CORNER"),
    other("overlay", "ui", "panel_small_detail", Kind::Choice(&["1", "0"]), "1", "LARP_PANEL_SMALL_DETAIL"),
    other("overlay", "ui", "panel_scale", Kind::IntChoice(&["50", "60", "70", "80", "90", "100", "110", "120", "130", "140", "150"]), DEFAULT, "LARP_PANEL_SCALE"),
    other("overlay", "ui", "panel_opacity", Kind::IntChoice(&["0", "25", "50", "75", "100"]), DEFAULT, "LARP_PANEL_OPACITY"),
    other("overlay", "ui", "panel_color", Kind::Choice(&["graphite", "navy", "plum", "petrol", "forest", "wine", "violet", "brown", "midnight"]), DEFAULT, "LARP_PANEL_COLOR"),
    other("overlay", "ui", "hud_specs", Kind::Bool, "off", "LARP_HUD_SPECS"),
    other("overlay", "ui", "overlay_style", Kind::Choice(&["modern", "classic"]), "modern", "LARP_OVERLAY_STYLE"),
    Opt { group: "overlay", section: "ui", key: "text", text: "menu_text", kind: Kind::Choice(&["small", "medium", "large", "xlarge"]), default: "small", env: "" },
    Opt { group: "overlay", section: "ui", key: "see", text: "menu_see", kind: Kind::Choice(&["0", "10", "20", "30", "40", "50", "60", "70", "80"]), default: "20", env: "" },
    other("overlay", "ui", "reduce_motion", Kind::Bool, "off", ""),
    other("overlay", "ui", "pad_chord", Kind::Bool, "on", "LARP_OVERLAY_PAD_CHORD"),
    other("overlay", "ui", "boot_hint", Kind::Bool, "on", "LARP_OVERLAY_HINT"),
    other("overlay", "ui", "shader_toast", Kind::Bool, "on", "LARP_SHADER_TOAST"),
    other("overlay", "ui", "advisor", Kind::Bool, "on", "LARP_NO_ADVISOR"),
    Opt { group: "overlay", section: "achievements", key: "enabled", text: "achievements", kind: Kind::Bool, default: "on", env: "" },
    game("hdr", "hdr_exposure", Kind::Fine(5, 400, 1, 2), "LARP_HDR_EXPOSURE"),
    game("hdr", "hdr_highlights", HUNDREDTHS_4, "LARP_HDR_HIGHLIGHTS"),
    game("hdr", "hdr_shadows", HUNDREDTHS_4, "LARP_HDR_SHADOWS"),
    game("hdr", "hdr_contrast", HUNDREDTHS_4, "LARP_HDR_CONTRAST"),
    game("hdr", "hdr_saturation", HUNDREDTHS_4, "LARP_HDR_SATURATION"),
    game("hdr", "hdr_highlight_saturation", HUNDREDTHS_4, "LARP_HDR_HIGHLIGHT_SATURATION"),
    game("hdr", "hdr_blowout", HUNDREDTHS_1, "LARP_HDR_BLOWOUT"),
    game("hdr", "hdr_black_floor", Kind::Fine(0, 1000, 5, 3), "LARP_HDR_FLARE"),
    game("hdr", "hdr_vignette", HUNDREDTHS_2, "LARP_HDR_VIGNETTE"),
    game("hdr", "hdr_hue_correction", HUNDREDTHS_1, "LARP_HDR_HUE_CORRECTION"),
    game("hdr", "hdr_grade_strength", HUNDREDTHS_2, "LARP_HDR_GRADE_STRENGTH"),
    game("hdr", "hdr_dither", HUNDREDTHS_4, "LARP_HDR_DITHER"),
    game("hdr", "hdr_white_clip", Kind::Fine(1, 500, 1, 0), "LARP_HDR_WHITE_CLIP"),
    game("hdr", "hdr_gamma_correction", Kind::Choice(&["none", "2.2", "2.4"]), "LARP_HDR_GAMMA_CORRECTION"),
    game("hdr", "hdr_hue_processor", Kind::Choice(&["oklab", "ictcp", "dtucs"]), "LARP_HDR_HUE_PROCESSOR"),
    game("hdr", "hdr_per_channel", OFF_ON, "LARP_HDR_PER_CHANNEL"),
    game("hdr", "hdr_blowout_restoration", HUNDREDTHS_1, "LARP_HDR_BLOWOUT_RESTORATION"),
    game("hdr", "hdr_saturation_correction", HUNDREDTHS_1, "LARP_HDR_SATURATION_CORRECTION"),
    game("hdr", "hdr_grade_hue_correction", HUNDREDTHS_1, "LARP_HDR_GRADE_HUE_CORRECTION"),
    game("hdr", "hdr_renodx_upgrade", OFF_ON, "LARP_HDR_RENODX_UPGRADE"),
    other("experimental", "graphics", "path_tracing", Kind::Choice(&["off", "lite", "full"]), "off", "LARP_PT_LITE"),
    other("experimental", "graphics", "rt_gi_ultra", Kind::Bool, "off", "LARP_RT_GI_ULTRA"),
    other("experimental", "graphics", "standalone_rtao", Kind::Bool, "off", "LARP_STANDALONE_RTAO"),
    other("experimental", "graphics", "rt_distant_full", Kind::Bool, "off", "LARP_RT_DISTANT_FULL"),
    other("experimental", "graphics", "dlss_nr", Kind::Bool, "off", "LARP_DLSS_NR"),
    other("experimental", "graphics", "dlss_nr_intensity", PERCENT, "100", "LARP_DLSS_NR_INTENSITY"),
    other("experimental", "graphics", "dlss_nr_structure", PERCENT, "50", "LARP_DLSS_NR_STRUCTURE"),
    other("experimental", "graphics", "dlss_nr_tone", PERCENT, "50", "LARP_DLSS_NR_TONE"),
    other("experimental", "graphics", "dlss_nr_skin", PERCENT, "50", "LARP_DLSS_NR_SKIN"),
    other("experimental", "graphics", "dlss_nr_build", Kind::Choice(&["auto", "fp8", "fp16"]), "auto", "LARP_DLSS_NR_BUILD"),
    other("experimental", "graphics", "mfg_unlocker", Kind::Choice(&["auto", "off"]), "auto", "LARP_MFG_UNLOCKER"),
    other("experimental", "graphics", "frame_warp_with_fg", Kind::Bool, "off", "LARP_FRAME_WARP_WITH_FG"),
    other("experimental", "graphics", "sm86_fg", OFF_ON, "off", "LARP_SM86_FG"),
    other("experimental", "graphics", "sm86_fg_engine", Kind::Choice(&["xess", "dlss"]), "xess", "LARP_SM86_FG_ENGINE"),
    other("experimental", "graphics", "sm86_fg_hud", Kind::Bool, "off", "LARP_SM86_FG_HUD"),
    other("experimental", "graphics", "weather_fix", Kind::Bool, "on", "LARP_WEATHER_FIX"),
    other("experimental", "graphics", "rain_fix", Kind::Bool, "on", "LARP_RAIN_FIX"),
    other("experimental", "graphics", "water_disturber_order", Kind::Bool, "on", "LARP_WATER_DISTURBER_ORDER"),
    other("experimental", "audio", "legacy_audio_clamp", Kind::Bool, "off", "LARP_AUDIO_RING_8"),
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
    raw("ambient_lighting_quality", QUALITY),
    raw("particle_lighting_quality", QUALITY),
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
    raw("volumetrics_raymarch_quality", QUALITY),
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
/// The game's own fields with a place in `[display]` or `[graphics]`: larp-more-better moves them
/// there from `[raw_block]`.
const MOVED_BLOCK: [&str; 17] = [
    "resolution",
    "frame_rate",
    "sync_interval",
    "gamma",
    "motion_blur",
    "motion_blur_scale",
    "motion_blur_limit",
    "soft_shadows",
    "lod_scale",
    "tree_tessellation",
    "directional_shadow_quality",
    "local_shadow_quality",
    "volumetrics_quality",
    "reflection_quality",
    "water_quality",
    "scaling_mode",
    "taa",
];

#[derive(Serialize, Debug, Clone, PartialEq)]
pub struct OptionInfo {
    /// `section.key`, what `Change` names.
    pub id: String,
    group: &'static str,
    /// larp's settings.ini key with the label and the explanation.
    pub text: &'static str,
    /// "bool", "int", "number" (with `step`) or "choice".
    kind: &'static str,
    choices: Vec<String>,
    min: f64,
    max: f64,
    step: f64,
    pub default: &'static str,
    pub value: String,
    /// The variable in `[overrides]` that decides instead; the setting has no effect.
    pub fixed: Option<&'static str>,
}

#[derive(Serialize, Debug)]
pub struct Loaded {
    pub file: String,
    pub options: Vec<OptionInfo>,
    pub presets: Vec<crate::lmb_presets::Info>,
    /// The connected screens in larp-more-better's order: the first is "primary", then "2" and so
    /// on. Empty where only it can tell them (Linux).
    pub screens: Vec<screen::Screen>,
    /// Why the file cannot be used; `options` is empty then.
    pub error: Option<String>,
}

#[derive(Deserialize, Debug, Clone, PartialEq)]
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
        // also a default outside the range (0 for the game's own field of view)
        if text == self.default {
            return Some(text.into());
        }
        match self.kind {
            Kind::Bool => match text.to_ascii_lowercase().as_str() {
                "true" | "on" | "1" | "yes" => Some("on".into()),
                "false" | "off" | "0" | "no" => Some("off".into()),
                _ => None,
            },
            Kind::Int(min, max) => text.parse::<i64>().ok().filter(|n| (min..=max).contains(n)).map(|n| n.to_string()),
            Kind::IntText(min, max) => text.parse::<i64>().ok().filter(|n| (min..=max).contains(n)).map(|n| n.to_string()),
            Kind::Fine(min, max, step, decimals) => {
                let units = text.parse::<f64>().ok()? * 10f64.powi(decimals as i32);
                let n = units.round();
                let mut n = ((n - units).abs() < 1e-6 && n >= min as f64 && n <= max as f64).then_some(n as i64)?;
                // its list of this one goes on in fives from 100
                if self.key == "hdr_white_clip" && n > 100 {
                    n = (n + 2) / 5 * 5;
                }
                (n % step == 0).then(|| format!("{:.decimals$}", n as f64 / 10f64.powi(decimals as i32)))
            }
            Kind::Monitor => {
                let device = text.to_ascii_uppercase().strip_prefix(r"\\.\DISPLAY").is_some_and(|n| n.parse::<u8>().is_ok());
                let number = text.parse::<u8>().is_ok_and(|n| (2..=16).contains(&n));
                let primary = text.eq_ignore_ascii_case("primary");
                (device || number || primary).then(|| if primary { "primary".into() } else { text.into() })
            }
            Kind::Float(list) | Kind::Choice(list) | Kind::IntChoice(list) => {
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
            Kind::Int(..) | Kind::IntChoice(_) => Value::from(value.parse::<i64>().unwrap_or_default()),
            Kind::Float(_) => Value::from(value.parse::<f64>().unwrap_or_default()),
            Kind::Choice(_) | Kind::IntText(..) | Kind::Fine(..) | Kind::Monitor => Value::from(value),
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
        ("monitor", "1") => "primary",
        ("frame_pacing", "auto") => "auto_vrr",
        ("hdr_tonemap", "game") => "vanilla",
        ("rr_mode", "performance") => "perf",
        ("rr_mode", "ultra performance" | "ultra-performance") => "ultra-perf",
        ("rr_mode" | "dlss_preset", "auto" | "0") => DEFAULT,
        ("fg_camera", "synced" | "gpu" | "auto" | "default") => "real",
        ("vram_limit" | "sun_shadow_sharpness", _) => text.trim().trim_end_matches('%').trim_end(),
        ("movies", "intro") => "off",
        ("movies", "on") => "all",
        ("ui_half", "half" | "on" | "1" | "true") => DEFAULT,
        ("ui_half", "0" | "false") => "off",
        ("mfg_unlocker", "on" | "true" | "1" | "yes") => "auto",
        ("mfg_unlocker" | "sm86_fg", "false" | "0" | "no") => "off",
        ("sm86_fg", "true" | "1" | "yes") => "on",
        ("dlss_nr_build", "standard") => "fp16",
        ("first_person_fov", "default" | "59") => "0",
        ("perf_overlay", "0" | "false") => "off",
        ("perf_overlay", "1" | "true") => "medium",
        ("overlay_style", "quick" | "default" | "new" | "v0.8") => "modern",
        ("overlay_style", "legacy" | "og" | "v0.6.3" | "full") => "classic",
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

/// The table of `section`, which may be one in another (`graphics.game`).
fn section<'a>(doc: &'a DocumentMut, name: &str) -> Option<&'a dyn TableLike> {
    let mut parts = name.split('.');
    let first = doc.get(parts.next()?)?.as_table_like()?;
    parts.try_fold(first, |t, part| t.get(part)?.as_table_like())
}

pub(crate) fn item<'a>(doc: &'a DocumentMut, name: &str, key: &str) -> Option<&'a Item> {
    section(doc, name)?.get(key)
}

fn old_layout(doc: &DocumentMut) -> bool {
    let any = |name: &str, old: &dyn Fn(&str) -> bool| section(doc, name).is_some_and(|t| t.iter().any(|(k, _)| old(k)));
    let old_graphics = |k: &str| OLD_GRAPHICS.contains(&k);
    let old_display = |k: &str| OLD_DISPLAY.contains(&k);
    // its in-game menu keeps rows of its own there; those with another place are an old file's
    any(GAME, &|k| old_graphics(k) || old_display(k) || OPTIONS.iter().any(|o| o.section != GAME && o.key == k))
        || any("graphics", &old_graphics)
        || any("display", &old_display)
        || item(doc, "graphics", "upscaler").and_then(scalar).is_some_and(|v| v.replace('_', "-").eq_ignore_ascii_case("dlss-rr"))
        // [graphics] keys in [raw_block] and the other way round
        || any(RAW, &|k| MOVED_BLOCK.contains(&k))
        || any("graphics", &|k| OPTIONS.iter().any(|o| o.section == RAW && o.key == k))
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

fn info(doc: &DocumentMut, o: &Opt, screens: usize) -> OptionInfo {
    // a value larp-more-better does not take counts as a missing one, there too
    let value = item(doc, o.section, o.key).and_then(scalar).and_then(|v| o.accepted(spelled(o.key, &v)));
    let value = value.unwrap_or_else(|| o.default.to_string());
    let mut choices: Vec<String> = match o.kind {
        Kind::Float(list) | Kind::Choice(list) | Kind::IntChoice(list) => list.iter().map(|c| c.to_string()).collect(),
        Kind::Bool => vec!["off".into(), "on".into()],
        Kind::Monitor => std::iter::once("primary".into()).chain((2..=screens).map(|n| n.to_string())).collect(),
        Kind::Int(..) | Kind::IntText(..) | Kind::Fine(..) => Vec::new(),
    };
    if o.default == DEFAULT && !choices.is_empty() && !choices.iter().any(|c| c == DEFAULT) {
        choices.insert(0, DEFAULT.into());
    }
    // a screen that is not connected now
    if matches!(o.kind, Kind::Monitor) && !choices.contains(&value) {
        choices.push(value.clone());
    }
    let (min, max, step) = match o.kind {
        Kind::Int(min, max) | Kind::IntText(min, max) => (min as f64, max as f64, 1.0),
        Kind::Fine(min, max, step, decimals) => {
            let unit = 10f64.powi(decimals as i32);
            (min as f64 / unit, max as f64 / unit, step as f64 / unit)
        }
        _ => (0.0, 0.0, 0.0),
    };
    OptionInfo {
        id: o.id(),
        group: o.group,
        text: o.text,
        kind: match o.kind {
            Kind::Bool if o.default != DEFAULT => "bool",
            Kind::Int(..) | Kind::IntText(..) => "int",
            Kind::Fine(..) => "number",
            _ => "choice",
        },
        choices,
        min,
        max,
        step,
        default: o.default,
        value,
        fixed: fixed(doc, o.env),
    }
}

/// How many screens to offer where only larp-more-better itself can tell them.
const SCREENS: usize = 4;

/// The options with their values in `dir`. Only reads.
pub fn load(lang: &str, dir: &Path) -> Loaded {
    let file = dir.join(FILE).display().to_string();
    match read(lang, dir) {
        Ok((_, doc)) => {
            let screens = screen::numbered();
            let count = if screens.is_empty() { SCREENS } else { screens.len() };
            let options = OPTIONS.iter().map(|o| info(&doc, o, count)).collect();
            Loaded { file, options, presets: crate::lmb_presets::all(), screens, error: None }
        }
        Err(e) => Loaded { file, options: Vec::new(), presets: Vec::new(), screens: Vec::new(), error: Some(e) },
    }
}

/// Every option's id and default, for the presets.
pub fn defaults() -> impl Iterator<Item = (&'static str, &'static str, &'static str)> {
    OPTIONS.iter().map(|o| (o.section, o.key, o.default))
}

/// The id of the option with larp's key `text`, and `value` as the file has it; None: it does not
/// take that.
pub(crate) fn taken(text: &str, value: &str) -> Option<(String, String)> {
    let o = OPTIONS.iter().find(|o| o.text == text)?;
    Some((o.id(), o.accepted(spelled(o.key, value))?))
}

/// The text of a first `lmb.toml` with `changes`; None: they are all its defaults.
pub(crate) fn first_file(lang: &str, changes: &[Change]) -> Result<Option<String>, String> {
    let mut doc = DocumentMut::new();
    Ok(change(lang, &mut doc, changes)?.then(|| doc.to_string()))
}

/// `[display] hdr` of the install in `dir`, for its start under Proton.
#[cfg_attr(windows, allow(dead_code))]
pub fn hdr_on(dir: &Path) -> bool {
    let doc = fs::read_to_string(dir.join(FILE)).ok().and_then(|t| t.trim_start_matches('\u{feff}').parse::<DocumentMut>().ok());
    doc.is_some_and(|d| OPTIONS.iter().any(|o| o.section == "display" && o.key == "hdr" && info(&d, o, 0).value == "on"))
}

/// The table of `name` for a write, made where it is missing. Err: something else has its name.
fn section_mut<'a>(doc: &'a mut DocumentMut, name: &str) -> Result<&'a mut dyn TableLike, ()> {
    let mut parts = name.split('.').peekable();
    let mut table: &mut dyn TableLike = doc.as_table_mut();
    while let Some(part) = parts.next() {
        let mut new = Table::new();
        // no header of its own for one that only holds the next
        new.set_implicit(parts.peek().is_some());
        table = table.entry(part).or_insert(Item::Table(new)).as_table_like_mut().ok_or(())?;
    }
    Ok(table)
}

fn set(doc: &mut DocumentMut, o: &Opt, value: Option<Value>) -> Result<(), ()> {
    if value.is_none() && section(doc, o.section).is_none() {
        return Ok(());
    }
    let table = section_mut(doc, o.section)?;
    let Some(mut value) = value else {
        table.remove(o.key);
        return Ok(());
    };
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
        if info(doc, o, 0).value == value {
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
