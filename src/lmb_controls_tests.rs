//! Tests of the key mapping in `lmb.toml`, in temp folders only. They use `write`: `save` also
//! looks at the programs of this PC.

use super::*;
use std::fs;
use std::path::PathBuf;

fn dir(name: &str, text: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("larp-launcher-lmbctl-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&d);
    fs::create_dir_all(&d).unwrap();
    fs::write(d.join(lmb_settings::FILE), text).unwrap();
    d
}

fn text_of(d: &Path) -> String {
    fs::read_to_string(d.join(lmb_settings::FILE)).unwrap()
}

fn keys(v: &View, action: &str) -> String {
    v.bindings.iter().find(|b| b.action == action).unwrap().keys.join(", ")
}

fn set(action: &str, keys: &[&str]) -> Op {
    Op::SetBinding { action: action.into(), keys: keys.iter().map(|k| k.to_string()).collect() }
}

fn profile(p: &str) -> Op {
    Op::SetProfile { profile: p.into() }
}

#[test]
fn the_tables_fit_together() {
    assert_eq!(ACTIONS.len(), 43);
    for (name, table) in PRESETS.iter() {
        for (k, v) in table {
            assert!(ACTIONS.iter().any(|a| a.key == *k) || controls::EXTRAS.iter().any(|e| e.0 == *k), "{name} {k}");
            assert!(keys_of(v, false).is_some(), "{name} {k} = {v}");
        }
    }
    let of = |p: &str, k: &str| preset(p).iter().find(|(n, _)| *n == k).map(|(_, v)| *v);
    assert_eq!((of("classic", "jump"), of("vodka", "jump")), (Some("MOUSE3, B"), Some("E")));
    assert_eq!((of("classic", "partial_trigger"), of("vodka", "partial_trigger")), (None, Some("ALT")));
    let ui = include_str!("../ui/i18n.js");
    for a in ACTIONS.iter() {
        assert_eq!(ui.matches(&format!("\"ctl.action.{}\":", a.key)).count(), 6, "{}", a.key);
    }
}

#[test]
fn reads_the_file_as_the_engine_does() {
    // its own tests: lmb_toml_controls_bindings_survive_builtin_presets_and_vodka_aliases
    let d = dir("read", "[controls]\npreset = \"default\"\n\n[controls.bindings]\njump = \"G\"\n");
    let v = load("en", &d).unwrap();
    assert_eq!((v.profile, keys(&v, "jump").as_str()), ("modern", "Space"), "leftovers do not count");

    let d = dir("read", "[controls]\npreset = \"custom\"\n\n[controls.bindings]\njump = \"E\"\nX = \"G\"\nY = \"T\"\n");
    let v = load("en", &d).unwrap();
    assert_eq!((v.profile, keys(&v, "jump").as_str(), keys(&v, "enter_vehicle").as_str()), ("custom", "E", "T"));

    let d = dir("read", "[controls]\npreset = \"default\"\nbindings_rev = 2\n\n[controls.bindings]\njump = \"E\"\n");
    assert_eq!(load("en", &d).unwrap().profile, "custom");

    let d = dir("read", "[controls]\npreset = \"vodka\"\nbindings_rev = 2\nkbm_enabled = false\nsensitivity = 1.5\nvehicle_auto_center = \"auto\"\n\n[controls.bindings]\nY = \"F\"\nX = \"E\"\nHalfTrigger = \"LeftAlt\"\nWalkRunSprint = \"LeftShift\"\n");
    let v = load("en", &d).unwrap();
    assert_eq!((v.profile, v.enabled, v.sensitivity.as_str(), v.vehicle_auto_center.as_str()), ("vodka", false, "1.5", "auto"));
    assert_eq!((keys(&v, "sprint").as_str(), keys(&v, "partial_trigger").as_str()), ("Space", "LAlt"));

    // nothing in the file: the defaults, the pedals follow the walking keys
    let d = dir("read", "[controls.bindings]\nmove_up = \"I\"\n");
    let v = load("en", &d).unwrap();
    assert_eq!((keys(&v, "vehicle_throttle").as_str(), keys(&v, "vehicle_brake").as_str()), ("I", "S"));
    let _ = fs::remove_dir_all(&d);
}

#[test]
fn a_changed_key_keeps_the_rest() {
    let d = dir(
        "bind",
        "# mine\n[controls]\npreset = \"classic\" # old\nmystery = 3\n\n[controls.bindings]\nreload = \"T\"\n\n[graphics]\ntaa = \"1\"\n",
    );
    let before = load("en", &d).unwrap();
    assert_eq!(keys(&before, "reload"), "Ctrl");
    let after = write("en", &d, &[set("jump", &["LShift", "g"])]).unwrap();
    assert_eq!((after.profile, keys(&after, "jump").as_str()), ("custom", "Shift, G"));
    for b in before.bindings.iter().filter(|b| b.action != "jump") {
        assert_eq!(keys(&after, b.action), b.keys.join(", "), "{}", b.action);
    }
    let text = text_of(&d);
    for kept in ["# mine", "mystery = 3", "[graphics]\ntaa = \"1\"", "preset = \"custom\" # old", "bindings_rev = 2", "confirm = \"ENTER\""]
    {
        assert!(text.contains(kept), "{kept}: {text}");
    }
    assert!(d.join("launcher-backups/lmb.toml/first.toml").is_file(), "copied before the write");

    // an alias would win over the canonical key in their older versions
    let d = dir("bind", "[controls]\npreset = \"custom\"\nbindings_rev = 2\n\n[controls.bindings]\nX = \"G\"\nINPUT_DIVE = \"C\"\n");
    write("en", &d, &[set("jump", &["H"]), Op::Unbind { action: "walk".into() }]).unwrap();
    let text = text_of(&d);
    assert!(
        !text.contains("X = ") && text.contains("jump = \"H\"") && text.contains("walk = \"none\"") && text.contains("INPUT_DIVE"),
        "{text}"
    );
    let _ = fs::remove_dir_all(&d);
}

#[test]
fn presets_replace_the_bindings_and_custom_keeps_them() {
    let d = dir("preset", "[controls]\npreset = \"custom\"\nsensitivity = 2.0\n\n[controls.bindings]\njump = \"G\"\n");
    for name in ["vodka", "classic", "modern"] {
        let v = write("en", &d, &[profile(name)]).unwrap();
        assert_eq!((v.profile, v.sensitivity.as_str()), (name, "2"));
        let custom = write("en", &d, &[profile("custom")]).unwrap();
        assert_eq!((custom.profile, &custom.bindings), ("custom", &v.bindings), "{name}");
    }
    let _ = fs::remove_dir_all(&d);
}

#[test]
fn options_are_checked_and_an_error_writes_nothing() {
    let d = dir("options", "[controls]\ninvert_y = false\n");
    let option = |k: &str, v: &str| Op::SetOption { key: k.into(), value: v.into() };
    let good = [
        option("sensitivity", "0.35"),
        option("invert_y", "1"),
        option("enabled", "0"),
        option("keyboard_driving", "1"),
        option("vehicle_auto_center", "0"),
    ];
    let v = write("en", &d, &good).unwrap();
    assert!(v.invert_y && !v.enabled && v.keyboard_driving && v.sensitivity == "0.35" && v.vehicle_auto_center == "0");
    let text = text_of(&d);
    assert!(
        text.contains("kbm_enabled = false") && text.contains("sensitivity = 0.35") && text.contains("vehicle_auto_center = \"0\""),
        "{text}"
    );
    for bad in [
        option("sensitivity", "11"),
        option("invert_y", "2"),
        option("bindings_rev", "0"),
        set("nope", &["A"]),
        set("jump", &["WheelUp"]),
        set("move_up", &["A", "B"]),
        profile("other"),
    ] {
        assert!(write("en", &d, &[option("wheel_invert", "1"), bad.clone()]).is_err(), "{bad:?}");
        assert_eq!(text_of(&d), text, "{bad:?}");
    }
    let _ = fs::remove_dir_all(&d);
}
