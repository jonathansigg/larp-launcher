use super::*;
use crate::i18n::trf;

fn tmp(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("larp-launcher-vise-scripts-{}-{}", name, std::process::id()));
    let _ = fs::remove_dir_all(&d);
    fs::create_dir_all(&d).unwrap();
    d
}

/// The header of VISE's demo trainer, in the shape its file has.
const TRAINER: &str = "--!strict\n-- VISE example trainer: a showcase of what scripts can do\n--\n-- Hotkeys:\n--   F4      log player position\n--   F5      godmode\n--   F9      nudge +3m up\n--   F10     teleport to waypoint\n--   PageUp  speed boost\n-- Not for online play.\n\nlocal VK_F4 = 0x73\nlocal VK_F5 = 0x74\nlocal VK_NUDGE = 0x78\nlocal VK_F10 = 0x79\nlocal VK_BOOST = 0x21\n\nvise.on_key(function(k)\n  if k == VK_F10 then teleport() end\nend)\n";

#[test]
fn the_header_gives_the_first_line_and_the_hotkey_lines() {
    let (summary, hotkeys) = parse_header(TRAINER);
    assert_eq!(summary, "VISE example trainer: a showcase of what scripts can do");
    assert_eq!(
        hotkeys,
        ["F4      log player position", "F5      godmode", "F9      nudge +3m up", "F10     teleport to waypoint", "PageUp  speed boost"]
    );
    // a block comment, rules and a script without a comment
    let (s, h) = parse_header("--[[\n  Reminder\n  ========\n  Shows a note every hour. Toggle: F7\n]]\nprint(1)");
    assert_eq!((s.as_str(), h), ("Reminder", vec!["Shows a note every hour. Toggle: F7".to_string()]));
    assert_eq!(parse_header("--[[ One line ]]\n-- not part of it F3"), ("One line".to_string(), vec![]));
    assert_eq!(parse_header("print('hi') -- F5\n"), (String::new(), vec![]));
    assert_eq!(parse_header("\u{feff}-------\n-- Title\n-------\n-- go to the end of the road\n"), ("Title".to_string(), vec![]));
    assert_eq!(parse_header(""), (String::new(), vec![]));
}

#[test]
fn the_keys_come_from_vk_constants_and_names() {
    assert_eq!(script_keys(TRAINER), ["F4", "F5", "F9", "F10", "PageUp"]);
    // decimal values, bare names, comparisons, other identifiers that only contain VK_
    let src = "local VK_X = 122\nif key == VK_F12 then end\nlocal MY_VK_F3 = 1\nlocal VK_F2 == nil\nlocal t = { VK_F10 = 0x79 }";
    assert_eq!(script_keys(src), ["F2", "F10", "F11", "F12"]);
    assert!(script_keys("print('no keys') -- F10").is_empty());
}

#[test]
fn f10_and_mapped_keys_conflict() {
    let keys: Vec<String> = ["F5", "F10", "PageUp"].iter().map(|s| s.to_string()).collect();
    assert_eq!(conflicts(&keys, &[]), [KeyConflict { key: "F10".into(), action: None }]);
    let bound = vec![("PageUp".to_string(), "gas".to_string()), ("W".to_string(), "forward".to_string())];
    assert_eq!(
        conflicts(&keys, &bound),
        [KeyConflict { key: "F10".into(), action: None }, KeyConflict { key: "PageUp".into(), action: Some("gas".into()) }]
    );
    assert!(conflicts(&["F5".to_string()], &bound).is_empty());
}

/// A larp folder with `bin\scripts\` holding `on` and `.disabled\` holding `off`.
fn with_scripts(root: &Path, on: &[(&str, &str)], off: &[(&str, &str)]) -> PathBuf {
    let install = root.join("Larp");
    let dir = install.join("bin").join("scripts");
    fs::create_dir_all(dir.join("lib")).unwrap();
    fs::create_dir_all(dir.join("examples")).unwrap();
    fs::write(dir.join("lib").join("util.luau"), "-- util").unwrap();
    fs::write(dir.join("examples").join("hello.luau"), "-- hello").unwrap();
    for (n, t) in on {
        fs::write(dir.join(n), t).unwrap();
    }
    if !off.is_empty() {
        fs::create_dir_all(dir.join(".disabled")).unwrap();
    }
    for (n, t) in off {
        fs::write(dir.join(".disabled").join(n), t).unwrap();
    }
    install
}

#[test]
fn listing_takes_both_folders_and_only_top_level_scripts() {
    let root = tmp("list");
    let install = with_scripts(
        &root,
        &[("reminder.luau", "-- Reminder\nlocal VK_F7 = 0x76"), ("notes.txt", "x"), (".hidden.luau", "x")],
        &[("vise_trainer.luau", TRAINER)],
    );
    let got = list_scripts(&install, &[]);
    let names: Vec<_> = got.iter().map(|s| (s.name.as_str(), s.enabled)).collect();
    assert_eq!(names, [("reminder.luau", true), ("vise_trainer.luau", false)]);
    assert_eq!(got[0].summary, "Reminder");
    assert_eq!(got[0].keys, ["F7"]);
    assert!(got[0].conflicts.is_empty());
    assert_eq!(got[1].conflicts, [KeyConflict { key: "F10".into(), action: None }]);
    assert_eq!(got[1].hotkeys.len(), 5);
    // no scripts folder: nothing
    assert!(list_scripts(&root.join("none"), &[]).is_empty());
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn the_switch_moves_between_the_folders_and_never_overwrites() {
    let root = tmp("switch");
    let install = with_scripts(&root, &[("vise_trainer.luau", TRAINER)], &[]);
    let dir = install.join("bin").join("scripts");
    // off: into .disabled\ (created)
    set_script_enabled("en", &install, "vise_trainer.luau", false).unwrap();
    assert!(!dir.join("vise_trainer.luau").exists() && dir.join(".disabled").join("vise_trainer.luau").is_file());
    // already off: Ok
    set_script_enabled("en", &install, "vise_trainer.luau", false).unwrap();
    // on: back, the emptied .disabled\ goes
    set_script_enabled("en", &install, "vise_trainer.luau", true).unwrap();
    assert!(dir.join("vise_trainer.luau").is_file() && !dir.join(".disabled").exists());
    // the other place taken: refused, nothing moved
    fs::create_dir_all(dir.join(".disabled")).unwrap();
    fs::write(dir.join(".disabled").join("vise_trainer.luau"), b"other").unwrap();
    assert_eq!(
        set_script_enabled("en", &install, "vise_trainer.luau", false).unwrap_err(),
        trf("en", "err.vise_script_exists", &[("file", "bin\\scripts\\.disabled\\vise_trainer.luau")])
    );
    assert_eq!(
        set_script_enabled("en", &install, "vise_trainer.luau", true).unwrap_err(),
        trf("en", "err.vise_script_exists", &[("file", "bin\\scripts\\vise_trainer.luau")])
    );
    assert_eq!(fs::read(dir.join("vise_trainer.luau")).unwrap(), TRAINER.as_bytes());
    assert_eq!(fs::read(dir.join(".disabled").join("vise_trainer.luau")).unwrap(), b"other");
    // missing, and names that are no top-level script
    assert_eq!(
        set_script_enabled("en", &install, "gone.luau", true).unwrap_err(),
        trf("en", "err.vise_script_missing", &[("file", "bin\\scripts\\.disabled\\gone.luau")])
    );
    for bad in ["../x.luau", "lib\\util.luau", "lib/util.luau", ".disabled", "x.lua", ".luau", ""] {
        assert_eq!(
            set_script_enabled("en", &install, bad, false).unwrap_err(),
            trf("en", "err.vise_script_name", &[("name", bad)]),
            "{bad}"
        );
    }
    let _ = fs::remove_dir_all(&root);
}
