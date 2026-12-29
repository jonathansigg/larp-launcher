//! Tests of the changes to `lmb.toml`, in temp folders only. They use `write`: `save` also looks at
//! the programs of this PC, and other tests start some with larp-more-better's names.

use super::*;
use std::path::PathBuf;

const TOML: &str = "# mine\n[meta]\nprofile = \"custom\"\n\n[display]\nhdr = false # no HDR screen\nframe_rate = 60\nmystery = [1, 2]\n\n[graphics]\nupscaler = \"dlss\"\nsharpening = 0.3\n\n[raw_block]\ngrass_lod = \"1.5\"\nmap_msaa = true\n\n[overrides]\nLARP_REFLEX = \"0\"\n";

fn dir(name: &str, text: Option<&str>) -> PathBuf {
    let d = std::env::temp_dir().join(format!("larp-launcher-lmbset-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&d);
    fs::create_dir_all(&d).unwrap();
    if let Some(t) = text {
        fs::write(d.join(FILE), t).unwrap();
    }
    d
}

fn text(d: &Path) -> String {
    fs::read_to_string(d.join(FILE)).unwrap()
}

fn change(id: &str, value: &str) -> Change {
    Change { id: id.into(), value: value.into() }
}

fn value(d: &Path, id: &str) -> String {
    let all = load("en", d);
    all.options.iter().find(|o| o.id == id).unwrap_or_else(|| panic!("{id}: {:?}", all.error)).value.clone()
}

#[test]
fn the_table_is_consistent() {
    let mut ids: Vec<String> = OPTIONS.iter().map(Opt::id).collect();
    ids.sort();
    let all = ids.len();
    ids.dedup();
    assert_eq!(ids.len(), all, "each option once");
    for o in OPTIONS {
        assert_eq!(o.accepted(o.default).as_deref(), Some(o.default), "{}", o.id());
        if let Kind::Float(list) | Kind::Choice(list) | Kind::IntChoice(list) = o.kind {
            for c in list {
                assert_eq!(o.accepted(c).as_deref(), Some(*c), "{}", o.id());
            }
        }
    }
}

/// The value after `name` in ui/lmb-texts.js.
fn texts(name: &str) -> serde_json::Value {
    let src = include_str!("../ui/lmb-texts.js");
    let at = src.find(name).unwrap() + name.len();
    serde_json::Deserializer::from_str(&src[at..]).into_iter().next().unwrap().unwrap()
}

const LANGS: [&str; 6] = ["de", "de-CH", "en", "es", "fr", "pt-BR"];

#[test]
fn every_option_has_a_label() {
    // the start options have the launcher's own texts, the others larp's (app.js larpText)
    let (own, larp) = (include_str!("../ui/i18n.js"), include_str!("../ui/larp-settings-i18n.js"));
    let extra = include_str!("../ui/setting-texts-extra.js");
    let names = larp.split_once("LARP_RENAMED_KEYS = {").unwrap().1.split_once("};").unwrap().0;
    let lmb = texts("window.LMB_TEXT = ");
    for o in OPTIONS {
        if let Some(t) = lmb.get(o.text) {
            for lang in LANGS {
                for part in 0..2 {
                    assert!(t[lang][part].as_str().is_some_and(|t| !t.trim().is_empty()), "{lang}: {}", o.text);
                }
            }
            continue;
        }
        let renamed = names.lines().find_map(|l| l.trim().strip_prefix(&format!("\"{}\": \"", o.text))?.split('"').next());
        let key = format!("\"{}\": {{", renamed.unwrap_or(o.text));
        let found = own.contains(&format!("\"opt.{}\":", o.text)) || larp.contains(&key) || extra.contains(&key);
        assert!(found, "{}", o.text);
    }
    for key in lmb.as_object().unwrap().keys() {
        assert!(OPTIONS.iter().any(|o| o.text == key), "{key} is no option's text");
    }
    for (word, t) in texts("window.LMB_WORD = ").as_object().unwrap() {
        assert!(t.is_string() || LANGS.iter().all(|l| t[l].is_string()), "{word}");
    }
}

/// tools/shots shows the page without the app; run with LARP_UPDATE_FIXTURES=1 after a change here.
#[test]
fn the_demo_page_has_the_options() {
    let doc = DocumentMut::new();
    let options: Vec<OptionInfo> = OPTIONS.iter().map(|o| info(&doc, o, 2)).collect();
    let now = serde_json::json!({ "options": options, "presets": crate::lmb_presets::all(&defaults()) });
    let now = serde_json::to_string(&now).unwrap().replace("{\"choices\"", "\n{\"choices\"").replace("{\"name\"", "\n{\"name\"") + "\n";
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("tools/shots/lmb-settings.json");
    if std::env::var_os("LARP_UPDATE_FIXTURES").is_some() {
        fs::write(&path, &now).unwrap();
    }
    assert!(fs::read_to_string(&path).unwrap_or_default().replace("\r\n", "\n") == now, "run this test with LARP_UPDATE_FIXTURES=1");
}

#[test]
fn a_preset_has_only_values_the_options_take() {
    for p in crate::lmb_presets::all(&defaults()) {
        assert!(p.values.len() > 100, "{}", p.name);
        for (id, value) in &p.values {
            let o = OPTIONS.iter().find(|o| o.id() == *id).unwrap();
            assert_eq!(o.accepted(value).as_ref(), Some(value), "{}: {id}", p.name);
        }
    }
    let value = |name: &str, id: &str| {
        let all = crate::lmb_presets::all(&defaults());
        let p = all.iter().find(|p| p.name == name).unwrap();
        p.values.iter().find(|(k, _)| k == id).map(|(_, v)| v.clone())
    };
    assert_eq!(value("High-End PC", "raw_block.bvh_quality").as_deref(), Some("ultra+"));
    assert_eq!(value("High-End PC", "raw_block.vehicle_lod_bias").as_deref(), Some("default"));
    assert_eq!(value("High-End PC", "graphics.soft_shadows").as_deref(), Some("ultra"));
    assert_eq!(value("Low-Spec 8GB", "graphics.stream_budget").as_deref(), Some("3600"));
    assert_eq!(value("Series S", "meta.console").as_deref(), Some("series-s"));
    assert_eq!(value("PS5 Pro", "graphics.motion_blur"), None);
}

#[test]
fn writes_each_kind_as_larp_more_better_does() {
    let d = dir(
        "kinds",
        Some("[display]\nmonitor = \"9\"\n[graphics]\nupscaler = \"dlss\" # keep\n[graphics.game]\nexposure = \"+0.5\"\nmystery = \"x\"\n"),
    );
    assert_eq!(value(&d, "graphics.game.exposure"), "+0.5");
    let all = load("en", &d);
    assert_eq!(all.options.iter().find(|o| o.id == "display.monitor").unwrap().choices.last().unwrap(), "9", "not connected");
    write(
        "en",
        &d,
        &[
            change("display.monitor", "2"),
            change("graphics.game.exposure", "default"),
            change("graphics.game.hdr_contrast", "1.1"),
            change("graphics.game.hdr_black_floor", "0.05"),
            change("graphics.game.hdr_white_clip", "203"),
            change("graphics.vram_limit", "85"),
            change("graphics.view_distance", "1.25"),
            change("graphics.sm86_fg", "on"),
            change("ui.panel_opacity", "25"),
            change("ui.see", "40"),
            change("controls.first_person_fov", "90"),
            change("overrides.LARP_PIPELINE_WAIT_MS", "0"),
            change("audio.legacy_audio_clamp", "on"),
        ],
    )
    .unwrap();
    let new: DocumentMut = text(&d).parse().unwrap();
    let raw = |section: &str, key: &str| item(&new, section, key).map(|i| i.to_string().trim().to_string());
    for (section, key, want) in [
        ("display", "monitor", "\"2\""),
        ("graphics.game", "hdr_contrast", "\"1.10\""),
        ("graphics.game", "hdr_black_floor", "\"0.050\""),
        ("graphics.game", "hdr_white_clip", "\"205\""),
        ("graphics.game", "mystery", "\"x\""),
        ("graphics", "upscaler", "\"dlss\" # keep"),
        ("graphics", "vram_limit", "\"85\""),
        ("graphics", "view_distance", "1.25"),
        ("graphics", "sm86_fg", "\"on\""),
        ("ui", "panel_opacity", "25"),
        ("ui", "see", "\"40\""),
        ("controls", "first_person_fov", "90"),
        ("overrides", "LARP_PIPELINE_WAIT_MS", "\"0\""),
        ("audio", "legacy_audio_clamp", "true"),
    ] {
        assert_eq!(raw(section, key).as_deref(), Some(want), "{section}.{key}\n{new}");
    }
    assert!(raw("graphics.game", "exposure").is_none());
    // back to the game's own field of view, which is outside the range
    write("en", &d, &[change("controls.first_person_fov", "0")]).unwrap();
    assert_eq!(value(&d, "controls.first_person_fov"), "0");
    for (id, v) in [
        ("controls.first_person_fov", "59"),
        ("display.monitor", "0"),
        ("display.monitor", "monitor"),
        ("graphics.game.hdr_contrast", "1.005"),
        ("graphics.game.hdr_exposure", "0.04"),
        ("graphics.game.hdr_contrast", "NaN"),
        ("ui.panel_opacity", "30"),
        ("overrides.LARP_PIPELINE_WAIT_MS", "100"),
    ] {
        assert!(write("en", &d, &[change(id, v)]).is_err(), "{id} = {v}");
    }
    let _ = fs::remove_dir_all(&d);
}

#[test]
fn a_missing_table_is_made_for_a_row_of_the_in_game_menu() {
    let d = dir("nested", Some("[display]\nhdr = true\n"));
    assert!(hdr_on(&d));
    write("en", &d, &[change("graphics.game.language", "de")]).unwrap();
    assert_eq!(text(&d), "[display]\nhdr = true\n\n[graphics.game]\nlanguage = \"de\"\n");
    let _ = fs::remove_dir_all(&d);
}

#[test]
fn reads_values_and_defaults() {
    let d = dir("read", Some(TOML));
    for (id, want) in [
        ("display.frame_rate", "60"),
        ("display.hdr", "off"),
        ("display.gamma", "default"),
        ("graphics.sharpening", "0.3"),
        ("graphics.upscaler_mode", "quality"),
        ("graphics.taa", "default"),
        ("raw_block.grass_lod", "1.5"),
        ("raw_block.map_msaa", "on"),
        ("raw_block.tree_quality", "default"),
    ] {
        assert_eq!(value(&d, id), want, "{id}");
    }
    let all = load("en", &d);
    let of = |id: &str| all.options.iter().find(|o| o.id == id).unwrap().fixed;
    assert_eq!(of("graphics.latency_mode"), Some("LARP_REFLEX"));
    assert_eq!(of("graphics.upscaler"), None);
    assert_eq!(text(&d), TOML, "reading writes nothing");
    assert!(!d.join("launcher-backups").exists());
    let _ = fs::remove_dir_all(&d);
}

#[test]
fn reads_the_spellings_larp_more_better_takes() {
    let d = dir(
        "spelled",
        Some("[display]\nresolution = \"monitor\"\nframe_rate = \"unlimited\"\n[graphics]\nupscaler_mode = \"Performance\"\nfg_multiplier = 3\nfg_backend = \"ngx\"\n[overrides]\nLARP_SYNC_INTERVAL = \"2\"\n"),
    );
    for (id, want) in [
        ("display.resolution", "match_monitor"),
        ("display.frame_rate", "0"),
        ("graphics.upscaler_mode", "perf"),
        ("graphics.fg_multiplier", "3x"),
        ("graphics.fg_backend", "dlss_ngx"),
    ] {
        assert_eq!(value(&d, id), want, "{id}");
    }
    assert_eq!(load("en", &d).options.iter().find(|o| o.id == "display.sync_interval").unwrap().fixed, Some("LARP_SYNC_INTERVAL"));
    // the default is a change then, and is written
    write("en", &d, &[change("graphics.upscaler_mode", "quality")]).unwrap();
    assert!(text(&d).contains("upscaler_mode = \"quality\""));
    let _ = fs::remove_dir_all(&d);
}

#[test]
fn writes_only_the_changed_values() {
    let d = dir("write", Some(TOML));
    let changes = [
        change("display.hdr", "on"),
        change("display.gamma", "12"),
        change("graphics.sharpening", "0.5"),
        change("graphics.upscaler_mode", "perf"),
        change("raw_block.grass_lod", "default"),
        change("raw_block.vrs_enabled", "off"),
        change("controls.first_person", "on"),
    ];
    write("en", &d, &changes).unwrap();
    let new = text(&d);
    for line in [
        "# mine",
        "hdr = true # no HDR screen",
        "mystery = [1, 2]",
        "gamma = 12",
        "sharpening = 0.5",
        "upscaler_mode = \"perf\"",
        "vrs_enabled = false",
        "first_person = true",
        "LARP_REFLEX = \"0\"",
        "map_msaa = true",
    ] {
        assert!(new.lines().any(|l| l == line), "{line} in\n{new}");
    }
    assert!(!new.contains("grass_lod"));
    for c in &changes {
        assert_eq!(value(&d, &c.id), c.value, "{}", c.id);
    }

    // the copy of the original stays, the other one is of the last save
    write("en", &d, &[change("display.frame_rate", "0")]).unwrap();
    let kept = |n: &str| fs::read_to_string(d.join(BACKUP).join(n)).unwrap();
    assert_eq!(kept(FIRST), TOML);
    assert_eq!(kept(PREVIOUS), new);
    let _ = fs::remove_dir_all(&d);
}

#[test]
fn an_unchanged_value_writes_nothing() {
    let d = dir("same", Some(TOML));
    write("en", &d, &[change("display.frame_rate", "60"), change("graphics.taa", "default")]).unwrap();
    assert_eq!(text(&d), TOML);
    assert!(!d.join("launcher-backups").exists());
    let _ = fs::remove_dir_all(&d);
}

#[test]
fn windows_line_ends_and_the_byte_order_mark_stay() {
    let d = dir("crlf", Some(&format!("\u{feff}{}", TOML.replace('\n', "\r\n"))));
    write("en", &d, &[change("display.hdr", "on"), change("controls.first_person", "on")]).unwrap();
    let new = text(&d);
    assert!(new.starts_with("\u{feff}# mine\r\n"));
    assert_eq!(new.matches('\n').count(), new.matches("\r\n").count());
    let _ = fs::remove_dir_all(&d);
}

#[test]
fn refuses_what_larp_more_better_does_not_take() {
    let d = dir("invalid", Some(TOML));
    for (id, v) in [
        ("display.frame_rate", "1001"),
        ("display.frame_rate", "default"),
        ("display.hdr_paper_white", "10"),
        ("display.resolution", "800x600"),
        ("graphics.upscaler", "dlss-rr"),
        ("graphics.upscaler", "\"\nx = 1"),
        ("raw_block.tree_quality", "best"),
        ("meta.profile", "custom"),
        ("overrides.LARP_REFLEX", "1"),
    ] {
        // with a valid change beside it: all or none
        assert!(write("en", &d, &[change("display.hdr", "on"), change(id, v)]).is_err(), "{id} = {v}");
        assert_eq!(text(&d), TOML);
    }
    let _ = fs::remove_dir_all(&d);
}

#[test]
fn a_file_only_larp_more_better_can_read_is_left_to_it() {
    for (name, t) in [
        ("missing", None),
        ("broken", Some("[display\nhdr = 1")),
        ("game", Some("[graphics.game]\ntaa = \"1\"\n")),
        ("reflex", Some("[graphics]\nreflex = \"on\"\n")),
        ("nits", Some("[display]\nhdr_game_nits = 250\n")),
        ("rr", Some("[graphics]\nupscaler = \"dlss_rr\"\n")),
        ("moved", Some("[raw_block]\nmotion_blur = false\n")),
    ] {
        let d = dir(name, t);
        assert!(load("en", &d).error.is_some(), "{name}");
        assert!(write("en", &d, &[change("display.hdr", "on")]).is_err(), "{name}");
        assert_eq!(fs::read_to_string(d.join(FILE)).ok().as_deref(), t, "{name}");
        let _ = fs::remove_dir_all(&d);
    }
    let d = dir("pending", Some(TOML));
    fs::create_dir_all(d.join("settings-backup")).unwrap();
    fs::write(d.join(PENDING), "{}").unwrap();
    assert!(write("en", &d, &[change("display.hdr", "on")]).is_err());
    assert_eq!(text(&d), TOML);
    let _ = fs::remove_dir_all(&d);
}

#[test]
fn waits_for_their_launcher() {
    let d = dir("locked", Some(TOML));
    let theirs = lmb::lock("en", &d, &[lmb::START_LOCK]).unwrap();
    assert!(write("en", &d, &[change("display.hdr", "on")]).is_err());
    assert_eq!(text(&d), TOML);
    drop(theirs);
    write("en", &d, &[change("display.hdr", "on")]).unwrap();
    let _ = fs::remove_dir_all(&d);
}

#[test]
fn larps_files_are_never_touched() {
    // also the files with larp's names that larp-more-better has beside its saves
    let d = dir("apart", Some(TOML));
    let larp = d.join("larp-folder");
    let files = [larp.join("data/title/settings.ini"), d.join("data/title/settings.ini"), d.join("data/title/menu_style.ini")];
    for f in &files {
        fs::create_dir_all(f.parent().unwrap()).unwrap();
        fs::write(f, "taa = 1\n").unwrap();
    }
    write("en", &d, &[change("graphics.taa", "2")]).unwrap();
    for f in &files {
        assert_eq!(fs::read_to_string(f).unwrap(), "taa = 1\n");
    }
    let _ = fs::remove_dir_all(&d);
}
