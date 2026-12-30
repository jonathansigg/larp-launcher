//! The graphics presets of larp-more-better's own window, for the Settings page: choosing one there
//! fills the page's fields, and Save writes them like any other change. The values are those of
//! v0.9.1 (`larp-settings-core/src/presets.rs`). Like there, a preset puts every quality setting
//! and the whole `[raw_block]` at a value or back to its default and leaves personal ones alone.

use serde::Serialize;

#[derive(Serialize, Debug)]
pub struct Info {
    pub name: &'static str,
    /// Option id and value of everything the preset decides.
    pub values: Vec<(String, String)>,
}

/// Personal settings in `[graphics]`: no preset touches them.
const PERSONAL: [&str; 13] = [
    "motion_blur",
    "motion_blur_scale",
    "depth_of_field",
    "vignette",
    "aim_vignette",
    "card_budget",
    "movies",
    "prewarm_tier",
    "compile_speed",
    "shader_replace",
    "sm86_fg",
    "sm86_fg_engine",
    "sm86_fg_hud",
];

const HIGH_END: &[(&str, &str)] = &[
    ("lighting_quality", "ultra"),
    ("particle_quality", "ultra"),
    ("subsurface_scatter_quality", "ultra"),
    ("tessellation", "ultra"),
    ("texture_quality", "ultra"),
    ("volumetrics_quality", "ultra"),
    ("water_quality", "high"),
    ("async_compute_enabled", "off"),
    ("damage_models_enabled", "on"),
    ("decal_quality", "ultra"),
    ("decoration_resolution_shift", "0"),
    ("deepsurface_quality", "high"),
    ("fur_display_quality", "ultra"),
    ("hair_gpu_memory_budget", "ultra"),
    ("hair_simulation_quality", "ultra"),
    ("tex_lod_scale_global", "4"),
    ("tex_lod_scale_mat_high", "1"),
    ("tex_lod_scale_mat_med", "2"),
    ("tex_lod_scale_mat_low", "2"),
    ("tex_lod_scale_buildings", "2"),
    ("tex_lod_scale_objects", "2"),
    ("tex_lod_scale_hd", "4"),
    ("tex_lod_scale_orphan_hd", "4"),
    ("tex_lod_scale_lod", "8"),
    ("tex_lod_scale_slod1", "16"),
    ("tex_lod_scale_slod2", "32"),
    ("tex_lod_scale_slod3", "64"),
    ("tex_lod_scale_slod4", "128"),
    ("small_cull_threshold", "4"),
    ("max_tex_upgrades_per_frame", "40"),
    ("texture_streaming_quality", "ultra"),
    ("ped_max_texture_quality", "ultra"),
    ("ped_prop_max_texture_quality", "ultra"),
    ("pom_quality", "ultra"),
    ("shadow_alpha_shadow_quality", "high"),
    ("shadow_alpha_tinted_shadows", "on"),
    ("shadow_grass_shadows", "ultra"),
    ("shadow_long_shadows", "on"),
    ("shadow_particle_shadows", "on"),
    ("ssro_sample_count", "8"),
    ("vehicle_max_texture_quality", "ultra"),
    ("vehicle_hd_count", "8"),
    ("volumetrics_lighting_quality", "ultra"),
    ("volumetrics_raymarch_resolution_unclamped", "on"),
    ("water_lighting_quality", "ultra"),
    ("water_simulation_quality", "ultra"),
    ("water_surface_wave_sim_quality", "ultra"),
    ("water_tessellation_quality", "ultra"),
    ("weapon_max_texture_quality", "ultra"),
    ("map_msaa", "on"),
    ("vrs_enabled", "off"),
    ("timecycle_quality", "ultra"),
    ("manual_mip_bias", "0"),
    ("bvh_quality", "ultra+"),
    ("rt_directional_shadows", "low"),
    ("rt_lod_light_shadows", "on"),
    ("rt_dynamic_shadows", "on"),
    ("global_illumination_quality", "high"),
    ("reflection_quality", "ultra"),
    ("mirror_quality", "ultra"),
    ("directional_shadow_quality", "ultra"),
    ("local_shadow_quality", "ultra"),
    ("soft_shadows", "ultra"),
    ("directional_screen_space_shadow_quality", "3"),
];

const PS5_PRO: &[(&str, &str)] = &[
    ("lighting_quality", "high"),
    ("particle_quality", "high"),
    ("subsurface_scatter_quality", "high"),
    ("tessellation", "high"),
    ("texture_quality", "high"),
    ("volumetrics_quality", "high"),
    ("water_quality", "high"),
    ("async_compute_enabled", "off"),
    ("damage_models_enabled", "on"),
    ("decal_quality", "high"),
    ("decoration_resolution_shift", "0"),
    ("deepsurface_quality", "high"),
    ("fur_display_quality", "high"),
    ("hair_gpu_memory_budget", "high"),
    ("hair_simulation_quality", "high"),
    ("max_tex_upgrades_per_frame", "20"),
    ("texture_streaming_quality", "high"),
    ("ped_max_texture_quality", "ultra"),
    ("ped_prop_max_texture_quality", "ultra"),
    ("pom_quality", "high"),
    ("shadow_alpha_shadow_quality", "high"),
    ("shadow_alpha_tinted_shadows", "on"),
    ("shadow_grass_shadows", "high"),
    ("shadow_long_shadows", "on"),
    ("shadow_particle_shadows", "on"),
    ("vehicle_max_texture_quality", "ultra"),
    ("vehicle_hd_count", "2"),
    ("volumetrics_lighting_quality", "medium"),
    ("volumetrics_raymarch_resolution_unclamped", "on"),
    ("water_lighting_quality", "high"),
    ("water_simulation_quality", "high"),
    ("water_surface_wave_sim_quality", "high"),
    ("weapon_max_texture_quality", "high"),
    ("map_msaa", "on"),
    ("vrs_enabled", "off"),
    ("timecycle_quality", "medium"),
    ("bvh_quality", "ultra"),
    ("rt_directional_shadows", "low"),
    ("rt_lod_light_shadows", "on"),
    ("rt_dynamic_shadows", "on"),
    ("global_illumination_quality", "high"),
    ("reflection_quality", "high"),
    ("mirror_quality", "high"),
    ("directional_shadow_quality", "high"),
    ("local_shadow_quality", "medium"),
    ("soft_shadows", "high"),
    ("directional_screen_space_shadow_quality", "2"),
];

const CRISP: &[(&str, &str)] =
    &[("upscaler_mode", "balanced"), ("ray_reconstruction", "on"), ("rt_ultra", "crisp"), ("latency_mode", "reflex_boost")];
const SERIES_X: &[(&str, &str)] = &[("latency_mode", "reflex_boost")];
const SERIES_S: &[(&str, &str)] = &[("console", "series-s"), ("upscaler_mode", "balanced")];
const LOW_SPEC: &[(&str, &str)] = &[("console", "series-s"), ("low_memory", "on"), ("vram_limit", "85"), ("stream_budget", "3600")];

/// Section, key and default of an option.
pub type Default = (&'static str, &'static str, &'static str);

fn preset(defaults: &[Default], name: &'static str, parts: &[&[(&str, &str)]]) -> Info {
    let own = |key: &str| parts.iter().flat_map(|p| p.iter()).find(|(k, _)| *k == key).map(|(_, v)| *v);
    let values = defaults
        .iter()
        .filter(|(section, key, _)| match *section {
            "graphics" => !PERSONAL.contains(key),
            "meta" => *key == "console",
            section => section == "raw_block",
        })
        .map(|&(section, key, default)| {
            // every one of them has frame generation on
            let value = own(key).unwrap_or(if key == "fg_multiplier" { "2x" } else { default });
            (format!("{section}.{key}"), value.to_string())
        })
        .collect();
    Info { name, values }
}

/// The presets; `defaults`: every option's (`lmb_settings::defaults`).
pub fn all(defaults: &[Default]) -> Vec<Info> {
    vec![
        preset(defaults, "PS5 Pro", &[CRISP, PS5_PRO]),
        preset(defaults, "Series X", &[SERIES_X]),
        preset(defaults, "Series S", &[SERIES_S]),
        preset(defaults, "Low-Spec 8GB", &[LOW_SPEC]),
        preset(defaults, "High-End PC", &[CRISP, HIGH_END]),
    ]
}
