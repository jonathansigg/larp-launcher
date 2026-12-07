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
//! - With a monitor found: its resolution if larp lists it, else `default`; HUD `centered` when
//!   wider than 16:9; hdr `on` or `off` as Windows HDR is on that monitor.
//! - display_mode `borderless`, frame_rate `60`; keep_graphics_pipelines `on` with 64 GB RAM.
//! - Without settings.ini (before larp's first start) every Settings value is left out.
//!
//! Every value is one of the key's values in larp v1.2.3's settings.ini and in larp main
//! (checked against a copy of the real file in `tests/fixtures`). The preview also leaves out
//! a Settings key the installed file does not have or whose values do not take the
//! recommendation, so applying never fails on an older larp.

use crate::hardware::{Hardware, Vendor, VramTier};
use crate::i18n::trf;
use crate::settings::{self, AllSettings, Change};
use crate::stores::Store;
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
/// of its label.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Preview {
    pub rec: Rec,
    pub current: String,
    pub label_key: &'static str,
}

/// The settings.ini section of the picture settings.
const PICTURE: &str = "picture";

/// The output sizes larp lists for `resolution` that a monitor can have natively (larp main,
/// larp-daily commit ffc3e9c, `crates/larp-game/src/settings.rs` `SETTINGS` "resolution";
/// left out: its 1664x936 and 1280x720).
const RESOLUTIONS: &[(u32, u32)] = &[(5120, 1440), (3440, 1440), (3840, 2160), (2560, 1440), (1920, 1080)];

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
        // wider than 16:9
        if u64::from(m.width) * 9 > u64::from(m.height) * 16 {
            add(Store::Settings, PICTURE, "hud_placement", "centered");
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
    // 64 GB as Windows reports it (a little under 64 GiB)
    if hw.ram_gib >= 63.5 {
        add(Store::Settings, "", "keep_graphics_pipelines", "on");
    }
    out
}

/// The recommendations that would change a value of `all`, each with the value it replaces.
/// A Settings recommendation for a key settings.ini does not have, or whose values do not take
/// it, is left out (so `apply` never fails on an older larp).
pub fn preview(all: &AllSettings, recs: Vec<Rec>) -> Vec<Preview> {
    recs.into_iter()
        .filter_map(|rec| {
            let label_key = label_key(&rec.key)?;
            let current = if rec.store == Store::Settings {
                let s = all.game.iter().rev().find(|s| s.section == rec.section && s.key == rec.key)?;
                settings::validate_game_value(crate::i18n::FALLBACK, s, &rec.value).ok()?;
                s.value.clone()
            } else {
                all.start.iter().find(|s| s.store == rec.store && s.setting.key == rec.key)?.setting.value.clone()
            };
            (current != rec.value).then_some(Preview { rec, current, label_key })
        })
        .collect()
}

/// Writes the confirmed recommendations through `settings::save`: every value is validated
/// first, and nothing is written when one is invalid or not a recommendation's key. The caller
/// checks that larp does not run.
pub fn apply(lang: &str, install: &Path, recs: &[Rec]) -> Result<(), String> {
    if let Some(r) = recs.iter().find(|r| label_key(&r.key).is_none()) {
        return Err(trf(lang, "err.unknown_option", &[("key", &r.key)]));
    }
    let changes: Vec<Change> = recs
        .iter()
        .map(|r| Change { store: r.store, section: r.section.clone(), key: r.key.clone(), value: r.value.clone() })
        .collect();
    settings::save(lang, install, &changes)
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

    /// A copy of larp v1.2.3's settings.ini as larp wrote it on the user's PC.
    const REAL_SETTINGS: &str = include_str!("../tests/fixtures/settings-v1.2.3.ini");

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
                pic("hud_placement", "centered"),
                pic("frame_rate", "60"),
                pic("upscaler", "dlss"),
                pic("upscaler_mode", "quality"),
                pic("frame_generation", "2x"),
                pic("frame_generator", "dlss"),
                pic("reflex", "on"),
                pic("texture_detail", "default"),
                r(Store::Settings, "", "keep_graphics_pipelines", "on"),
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
        assert_eq!(find(&recs, "hud_placement"), Some("centered"));
    }

    #[test]
    fn intel_unknown_no_fg() {
        for (name, vendor) in [("Intel Arc A770", Vendor::Intel), ("Some GPU", Vendor::Other), ("NVIDIA GeForce GTX 1080", Vendor::Nvidia)] {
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
        assert_eq!(
            recs.iter().map(|x| x.key.as_str()).collect::<Vec<_>>(),
            ["console", "stream_budget", "display_mode", "hdr"]
        );
    }

    #[test]
    fn ram_64_keeps_pipelines() {
        let mut h = rtx5080();
        h.ram_gib = 63.5;
        assert_eq!(
            recommend(&h, true).last(),
            Some(&r(Store::Settings, "", "keep_graphics_pipelines", "on"))
        );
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

    /// Keys larp main has that v1.2.3's settings.ini does not: the preview leaves them out.
    const ABSENT_IN_V1_2_3: &[&str] = &["hud_placement"];

    /// The hard rule: a Settings value is one of the real file's `Values:` for that key.
    #[test]
    fn every_settings_rec_is_valid_against_real_values() {
        let real = ini::parse(REAL_SETTINGS);
        assert!(real.iter().any(|s| s.key == "upscaler" && s.choices.contains(&"dlss".to_string())));
        let mut checked = 0;
        for h in profiles() {
            for rec in recommend(&h, true).iter().filter(|x| x.store == Store::Settings) {
                match real.iter().find(|s| s.section == rec.section && s.key == rec.key) {
                    Some(s) => {
                        settings::validate_game_value("en", s, &rec.value)
                            .unwrap_or_else(|e| panic!("{} {rec:?}: {e}", h.gpu_name));
                        if !s.choices.is_empty() {
                            assert!(s.choices.contains(&rec.value), "{rec:?} not in {:?}", s.choices);
                        }
                        checked += 1;
                    }
                    None => assert!(ABSENT_IN_V1_2_3.contains(&rec.key.as_str()), "{rec:?} not in the file"),
                }
            }
        }
        assert!(checked > 50, "only {checked} checked");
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
        let got: Vec<(&str, &str, &str, &str)> = p
            .iter()
            .map(|x| (x.rec.key.as_str(), x.current.as_str(), x.rec.value.as_str(), x.label_key))
            .collect();
        // v1.2.3 file: frame_rate 60, frame_generation 2x, frame_generator dlss,
        // texture_detail default and keep_graphics_pipelines on already; no hud_placement key
        assert_eq!(
            got,
            [
                ("display_mode", "windowed", "borderless", "opt.display_mode"),
                ("resolution", "default", "5120x1440", "opt.resolution"),
                ("upscaler", "default", "dlss", "quick.upscaler"),
                ("upscaler_mode", "balanced", "quality", "quick.upscaler_mode"),
                ("reflex", "boost", "on", "quick.reflex"),
            ]
        );
        let json = serde_json::to_value(&p[0]).unwrap();
        assert_eq!(json["rec"]["store"], "menu");
        assert_eq!(json["rec"]["key"], "display_mode");
        assert_eq!(json["current"], "windowed");
        assert_eq!(json["label_key"], "opt.display_mode");
        let _ = fs::remove_dir_all(&d);
    }

    #[test]
    fn preview_without_settings_file() {
        let d = temp_install("preview-fresh");
        let all = settings::load_all("en", &d).unwrap();
        assert!(!all.game_available);
        let p = preview(&all, recommend(&rtx5080(), all.game_available));
        let keys: Vec<_> = p.iter().map(|x| x.rec.key.as_str()).collect();
        // console series-x and stream_budget default are the defaults already
        assert_eq!(keys, ["display_mode", "hdr"]);
        let _ = fs::remove_dir_all(&d);
    }

    #[test]
    fn apply_writes_through_validation() {
        let d = temp_install("apply");
        fs::write(store_path(&d, Store::Settings), REAL_SETTINGS).unwrap();
        let all = settings::load_all("en", &d).unwrap();
        let recs: Vec<Rec> = preview(&all, recommend(&rtx5080(), true)).into_iter().map(|x| x.rec).collect();
        apply("en", &d, &recs).unwrap();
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
        assert!(apply("en", &d, &bad).is_err());
        assert_eq!(fs::read_to_string(store_path(&d, Store::Settings)).unwrap(), before);
        // only keys a recommendation can hold
        let other = [r(Store::Menu, "", "controls", "pad")];
        assert!(apply("en", &d, &other).is_err());
        let _ = fs::remove_dir_all(&d);
    }
}
