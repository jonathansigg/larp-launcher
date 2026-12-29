//! Tests of the settings both engines have, in temp folders only.

use super::*;
use crate::hardware::{Hardware, Monitor, Vendor};
use crate::stores::Store;

fn dir(name: &str) -> PathBuf {
    // several tests run at once and use the same names
    static NEXT: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let n = NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let d = std::env::temp_dir().join(format!("larp-launcher-shareset-{name}-{}-{n}", std::process::id()));
    let _ = fs::remove_dir_all(&d);
    fs::create_dir_all(&d).unwrap();
    #[cfg(target_os = "linux")]
    crate::linux::hooks::DATA_ROOT.with(|c| *c.borrow_mut() = Some(d.join("root")));
    d
}

fn nvidia() -> Hardware {
    Hardware {
        vendor: Vendor::Nvidia,
        gpu_gen: Some(50),
        vram_gib: 16.0,
        ram_gib: 64.0,
        monitor: Some(Monitor { width: 2560, height: 1440, refresh_hz: 60, hdr_on: true }),
        ..Default::default()
    }
}

fn options(text: &str) -> Vec<OptionInfo> {
    let d = dir("options");
    fs::write(d.join("lmb.toml"), text).unwrap();
    let l = lmb_settings::load("en", &d);
    assert_eq!(l.error, None);
    let _ = fs::remove_dir_all(&d);
    l.options
}

/// larp before its first start, with `set` changed.
fn larp(set: &[(&str, &str)]) -> AllSettings {
    let d = dir("larp");
    let mut all = settings::load_all("en", &d).unwrap();
    all.first_start_only.clear();
    for (key, value) in set {
        if let Some(s) = all.start.iter_mut().find(|s| s.setting.key == *key) {
            s.setting.value = value.to_string();
        } else {
            all.game.iter_mut().find(|s| s.key == *key).unwrap().value = value.to_string();
        }
    }
    all
}

fn pairs(o: &Offer) -> Vec<(&str, &str)> {
    o.rows.iter().map(|r| (if r.id.is_empty() { r.key.as_str() } else { r.id.as_str() }, r.to.as_str())).collect()
}

/// Every value larp offers either has one in larp-more-better that comes back as the same, or is
/// in this list.
#[test]
fn every_value_of_larp_goes_over_and_back_or_is_known_not_to() {
    let mut without = Vec::new();
    let base = options("");
    for s in &larp(&[]).game {
        for v in s.choices.iter().filter(|c| *c != "default") {
            let Some((id, value)) = to_lmb(&s.key, v) else {
                without.push(format!("{}={v}", s.key));
                continue;
            };
            let mut there = base.clone();
            let o = there.iter_mut().find(|o| o.id == id).unwrap_or_else(|| panic!("{id}"));
            if o.default == value {
                continue; // shown as unchanged there
            }
            o.value = value;
            let back = lmb_to_larp(&there, &larp(&[]));
            assert_eq!((pairs(&back), back.skipped.len()), (vec![(s.key.as_str(), v.as_str())], 0), "{} {v}", s.key);
        }
    }
    let keys: std::collections::BTreeSet<&str> = without.iter().map(|w| w.split('=').next().unwrap()).collect();
    let known = ["desired_fps", "frame_generator", "keep_graphics_pipelines", "pipeline_cache_dir", "sync_interval"];
    assert_eq!(keys.into_iter().collect::<Vec<_>>(), known, "{without:?}");
    assert!(without.contains(&"frame_generator=ditto".into()) && !without.contains(&"frame_generator=fsr".into()));
}

#[test]
fn larps_changes_are_offered_in_the_other_words() {
    let all = larp(&[
        ("upscaler", "fsr"),
        ("upscaler_mode", "performance"),
        ("reflex", "boost"),
        ("upscaler_sharpening", "0.3"),
        ("resolution", "2560x1440"),
        ("frame_generator", "ditto"),
        ("display_mode", "borderless"),
        ("hdr", "on"),
        ("intro", "on"),
        ("stream_budget", "2500"),
        ("ds_triggers", "0"),
    ]);
    let o = larp_to_lmb(&all, &options(""));
    let mut got = pairs(&o);
    got.sort_unstable();
    let want = [
        ("controls.ds_triggers", "off"),
        ("display.hdr", "on"),
        ("display.resolution", "2560x1440"),
        // display_mode borderless is its default already
        ("graphics.latency_mode", "reflex_boost"),
        ("graphics.movies", "all"),
        ("graphics.sharpening", "0.3"),
        ("graphics.stream_budget", "2500"),
        ("graphics.upscaler", "fsr"),
        ("graphics.upscaler_mode", "perf"),
    ];
    assert_eq!(got, want);
    assert_eq!(o.skipped, ["frame_generator"]);
    assert_eq!(larp_to_lmb(&larp(&[]), &options("")), Offer::default(), "nothing changed, nothing offered");
}

#[test]
fn a_setting_fixed_by_a_variable_is_not_offered() {
    let fixed = options("[overrides]\nLARP_UPSCALER = 'dlss'\n");
    let o = larp_to_lmb(&larp(&[("upscaler", "fsr")]), &fixed);
    assert_eq!((o.rows.len(), o.skipped), (0, vec!["upscaler".to_string()]));
}

#[test]
fn larp_takes_what_it_knows() {
    let text = "[display]\nwindow_mode = \"fullscreen\"\nframe_rate = 60\nhdr = true\n\
                [graphics]\nupscaler = \"xess\"\nupscaler_mode = \"ultra-perf\"\nmovies = \"all\"\nvignette = false\n";
    let o = lmb_to_larp(&options(text), &larp(&[]));
    let mut got = pairs(&o);
    got.sort_unstable();
    assert_eq!(got, [("frame_rate", "60"), ("hdr", "on"), ("intro", "on"), ("upscaler_mode", "ultra performance")]);
    assert_eq!(o.skipped, ["display_mode", "upscaler"], "vignette is only theirs");
}

#[test]
fn taking_over_backs_larps_settings_up() {
    let d = dir("save");
    let change = |v: &str| settings::Change { store: Store::Menu, section: String::new(), key: "console".into(), value: v.into() };
    assert_eq!(save_larp("en", &d, &[change("series-s")]).unwrap(), None, "nothing there yet");
    let kept = save_larp("en", &d, &[change("series-x")]).unwrap().unwrap();
    assert!(kept.starts_with(d.join("backups")) && backup::read_backup("en", &kept).unwrap().files.len() == 1);
    let now = settings::load_all("en", &d).unwrap();
    assert_eq!(now.start.iter().find(|s| s.setting.key == "console").unwrap().setting.value, "series-x");
}

#[test]
fn recommendations_in_larp_more_betters_words() {
    let all: Vec<_> = recommended(&nvidia(), false).into_iter().map(|(_, v)| v).collect();
    let has = |id: &str, v: &str| assert!(all.contains(&(id.into(), v.into())), "{id} {v}: {all:?}");
    has("display.resolution", "2560x1440");
    has("display.hdr", "on");
    has("graphics.upscaler", "dlss");
    has("graphics.fg_multiplier", "2x");
    has("graphics.fg_backend", "auto");
    has("graphics.latency_mode", "reflex");
    has("graphics.texture_detail", "full");
    has("meta.console", "series-x");
    assert!(recommended(&nvidia(), true).iter().all(|(_, (id, _))| !id.starts_with("graphics.fg_")));
    let odd = Hardware { vram_gib: 6.0, monitor: Some(Monitor { width: 1366, height: 768, refresh_hz: 60, hdr_on: false }), ..nvidia() };
    let all: Vec<_> = recommended(&odd, false).into_iter().map(|(_, v)| v).collect();
    for v in [("display.resolution", "match_monitor"), ("graphics.upscaler_mode", "perf"), ("graphics.texture_detail", "2 levels down")] {
        assert!(all.contains(&(v.0.into(), v.1.into())), "{v:?}");
    }
    // each size larp is recommended is one there
    for &(width, height) in recommend::RESOLUTIONS {
        let hw = Hardware { monitor: Some(Monitor { width, height, refresh_hz: 60, hdr_on: false }), ..nvidia() };
        assert!(recommended(&hw, false).iter().any(|(k, _)| k == "resolution"), "{width}x{height}");
    }
}

#[test]
fn a_first_install_gets_them_once() {
    let d = dir("first");
    assert!(first_settings("en", &d, &nvidia()).unwrap());
    let l = lmb_settings::load("en", &d);
    assert_eq!(l.error, None, "the Settings page reads it");
    assert_eq!(l.options.iter().find(|o| o.id == "display.resolution").unwrap().value, "2560x1440");
    let text = fs::read(d.join("lmb.toml")).unwrap();
    assert!(!first_settings("en", &d, &Hardware::default()).unwrap());
    assert_eq!(fs::read(d.join("lmb.toml")).unwrap(), text);
}

#[test]
fn settings_of_any_version_are_left_alone() {
    for old in [
        "options.ini",
        "env.ini",
        "settings.ini",
        "settings-backup/x",
        "data/0A1B2C3D/settings.ini",
        "data/0A1B2C3D/menu_style.ini",
        "LMB.toml.bak",
    ] {
        let d = dir("old");
        fs::create_dir_all(d.join(old).parent().unwrap()).unwrap();
        fs::write(d.join(old), "x").unwrap();
        assert!(!first_settings("en", &d, &nvidia()).unwrap(), "{old}");
        assert!(!d.join("lmb.toml").exists());
    }
}
