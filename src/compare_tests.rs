use super::*;
use crate::table::Ported;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Mutex;

/// A folder of the tool as a real PC may have it, made in `d`.
fn make_folder(d: &Path) {
    let put = |name: &str, bytes: &[u8]| {
        let p = d.join(name);
        fs::create_dir_all(p.parent().unwrap()).unwrap();
        fs::write(p, bytes).unwrap();
    };
    let sha = |bytes: &[u8]| crate::mods::sha256_hex(bytes);
    // larp, with a backup of an update
    put("Larp/BUILD.txt", include_bytes!("../tests/fixtures/BUILD.txt"));
    for f in ["bin/larp.exe", "bin/shader-replace/a.bin", "bin/dlss/nvngx_dlss.dll", "bin/fsr/fsr.dll"] {
        put(&format!("Larp/{f}"), f.as_bytes());
    }
    put("Larp/bin/previous/files/bin/larp.exe", b"old larp");
    put("Larp/bin/previous/manifest.json", br#"{"replaced":["bin/larp.exe"],"added":["bin/fsr/fsr.dll"],"build_files":[]}"#);
    // its settings, saves, logs and caches
    put("Larp/data/7952987A/settings.ini", include_bytes!("../tests/fixtures/settings-v1.2.3.ini"));
    put("Larp/data/7952987A/menu_style.ini", b"console = series-s\r\nmfg_unlocker = on\r\n; mine\r\n");
    put("Larp/data/7952987A/saves/0009000000000001/cfg/slot1/data", b"save one");
    put("Larp/data/7952987A/storage/s/index", b"storage");
    put("Larp/data/7952987A/crashes.log", b"unix time 1767319500, process 8\nlarp: unhandled exception 0x80000003 at larp.dll+0x3e42541\n");
    put("Larp/options.ini", b"resolution = 5120x1440\r\nframe_rate = 40\r\n");
    put("Larp/controls.ini", b"; mine\r\njump = SPACE\r\nsprint = LSHIFT, X\r\nsensitivity = 1.5\r\n");
    let mut log = b"nvidia         effective application: profile \"Some Game\" (lookup \"x\"), shader heap 1024 MiB\r\n".to_vec();
    log.extend(include_bytes!("../tests/fixtures/play-perf-inworld.log"));
    put("Larp/logs/play.log", &log);
    put("Larp/logs/last-run.json", br#"{"started_unix":1767319000,"ended_unix":1767319445,"exit_code":1,"frametimes":null}"#);
    let session = crate::debugmode::Session {
        started_unix: 1_767_319_000,
        ended_unix: Some(1_767_319_445),
        env: vec![("LARP_CAPTURE".into(), "x".into())],
    };
    let debug = crate::debugmode::DebugFile { session: Some(session), ..Default::default() };
    crate::debugmode::save(&d.join("Larp"), &debug).unwrap();
    put("Larp/cache/shaders/a.bin", b"shader");
    put("Larp/cache/pipelines/b.bin", b"pipeline");
    // mods of the launcher, VISE, foreign ones
    put("Larp/mods/worldsmith.dll", b"worldsmith");
    put("Larp/mods/own.asi", b"own");
    put("Larp/mods/foreign.dll", b"foreign");
    put("Larp/bin/xinput1_4.dll", b"proxy");
    put("Larp/bin/vise_core.dll", b"core");
    put("Larp/bin/plugins/first.asi", b"first");
    put("Larp/bin/plugins/second.asi", b"second");
    put("Larp/bin/scripts/hello.luau", b"-- says hello\nif key(\"F5\") then end\n");
    // a second larp and a game folder
    put("Larp2/bin/larp.exe", b"larp two");
    put("Larp2/bin/dlss/x.dll", b"x");
    put("title/game_scarlett_master.exe", b"not a game");
    put("fresh/readme.txt", b"a folder with other files");
    // larp-more-better
    let lmb = r#"{"package_format":"moonshot-v1","version":"0.9.1","files":{"larp-launcher.exe":{}}}"#;
    put("larp-more-better/release-manifest.json", lmb.as_bytes());
    put("larp-more-better/larp-launcher.exe", b"their launcher");
    let toml = "# mine\n[display]\nhdr = false # no HDR screen\nframe_rate = 60\nmystery = [1, 2]\n\n[graphics]\nupscaler = \"dlss\"\n\n[controls]\npreset = \"custom\"\n\n[controls.bindings]\njump = \"E\"\n";
    put("larp-more-better/lmb.toml", toml.as_bytes());
    // started once, not saved yet: it takes larp's save
    put("larp-more-better/data/7952987A/storage/s/index", b"their storage");
    put("larp-more-better/mods/a.dll", b"a mod");
    put("larp-more-better/launcher-backups/1767000000/lmb.toml", b"[display]\nhdr = true\n");
    put("picked/new.asi", b"MZ no library");
    // the release lists, just fetched, so that nothing asks the network
    for (name, list) in [
        ("releases-example-larp.json", include_str!("../tests/fixtures/releases-larpcity.json")),
        ("releases-dashdogy-mfg-unlocker.json", include_str!("../tests/fixtures/releases-mfg-unlocker.json")),
    ] {
        let cached = json!({ "fetched_at": CLOCK, "json": list });
        put(&format!("config/larp-launcher/cache/{name}"), cached.to_string().as_bytes());
    }
    let file = |name: &str, bytes: &[u8]| json!({ "name": name, "sha256": sha(bytes) });
    let state = json!({
        "larp_dir": "$ROOT/Larp", "series": "s", "lang": "en",
        "lmb_dir": "$ROOT/larp-more-better",
        "installations": [
            { "id": "inst-1", "name": "Main", "dir": "$ROOT/Larp", "created": "2025-12-01 10:00" },
            { "id": "inst-2", "name": "Test", "dir": "$ROOT/Larp2", "created": "2025-12-02 10:00" },
        ],
        "default_install": "inst-1",
        "sources": { KEY: { "repo": "https://github.com/example/larp", "mode": "release", "release_tag": "v1.2.3" } },
        "mods": { KEY: { "worldsmith": { "tag": "v2026.12.10.3", "files": [file("worldsmith.dll", b"worldsmith")] } } },
        "custom_mods": { KEY: [
            { "repo": "example/own", "asset": "own.asi", "tag": "v1", "files": [file("own.asi", b"own")] },
            { "repo": "example/first", "asset": "first-*.zip", "tag": "v1", "kind": "vise_plugin", "files": [file("first.asi", b"first")] },
            { "repo": "example/second", "asset": "s.zip", "tag": "v2", "kind": "vise_plugin", "files": [file("second.asi", b"second")] },
        ] },
        "bundles": { KEY: { "vise": { "tag": "v0.9", "trainer_checked": true, "files": [
            { "path": "xinput1_4.dll", "sha256": sha(b"proxy") }, { "path": "vise_core.dll", "sha256": sha(b"core") },
        ] } } },
    });
    put(STATE, state.to_string().as_bytes());
}
/// The key of the larp folder in launcher.json (`fill_in` makes it `source::install_key`'s).
const KEY: &str = "$ROOT/Larp";

const CHANGES: &str =
    "Slow.\n```larp-changes\n[{\"key\":\"upscaler_mode\",\"value\":\"balanced\",\"why\":\"GPU\"},{\"key\":\"x\",\"value\":\"y\"}]\n```\n";

struct Case {
    steps: Vec<(String, Value)>,
    failed_run: Option<i32>,
    /// Whether the last command must succeed (it shows that the folder above holds what it needs).
    ok: bool,
}

fn cases() -> Vec<Case> {
    let mut out = Vec::new();
    let mut add = |ok: bool, failed_run: Option<i32>, steps: &[(&str, Value)]| {
        out.push(Case { ok, failed_run, steps: steps.iter().map(|(n, a)| (n.to_string(), a.clone())).collect() });
    };
    let none = || json!({});
    for name in [
        "get_state",
        "get_source",
        "check_source_updates",
        "list_installations",
        "package_check",
        "load_settings",
        "preview_recommendations",
        "recommended_values",
        "load_controls",
        "list_mods",
        "get_load_order",
        "get_vise_load_order",
        "list_mods_extra",
        "crash_report",
        "logs_list",
        "ai_perf_prompt",
        "ai_instructions",
        "debug_state",
        "debug_report",
        "diag_default_path",
        "presentmon_state",
        "presentmon_disable",
        "backup_info",
        "cache_info",
        "cache_sizes",
        "uninstall_inventory",
        "lmb_backup",
        "lmb_load_settings",
        "lmb_load_controls",
        "lmb_mods",
        "lmb_backups",
        "restore_previous",
        "discard_previous",
        "share_state",
    ] {
        add(true, None, &[(name, none())]);
    }
    add(false, None, &[("game_check", none())]);
    for (name, args) in [
        ("set_lang", json!({ "lang": "de" })),
        ("set_engine", json!({ "engine": "lmb" })),
        ("set_larp_dir", json!({ "p": "$ROOT/Larp2" })),
        ("suggest_target", json!({ "p": "$ROOT/fresh" })),
        ("parse_repo", json!({ "input": "https://github.com/example/larp/tree/dev" })),
        ("set_source", json!({ "source": { "repo": "example/larp", "mode": "branch", "branch": " dev " } })),
        ("list_releases", json!({ "refresh": false })),
        ("installation_size", json!({ "id": "inst-2" })),
        ("rename_installation", json!({ "id": "inst-2", "name": " Zürich ❤ " })),
        ("set_default_installation", json!({ "id": "inst-2" })),
        ("use_installation", json!({ "id": "inst-2" })),
        ("suggest_installation", json!({ "name": "Main" })),
        ("create_installation", json!({ "name": "New", "dir": "$ROOT/New", "copyData": true, "copyCache": true })),
        ("remove_installation", json!({ "id": "inst-2", "deleteFolder": true, "keepSaves": true })),
        ("set_game_dir", json!({ "p": "$ROOT/title" })),
        ("screen_set", json!({ "choice": { "id": "TV", "name": "TV", "resolution": "1920x1080" } })),
        ("mod_releases", json!({ "id": "mfg-unlocker", "refresh": false })),
        ("move_load_order", json!({ "file": "worldsmith.dll", "up": true })),
        ("move_vise_load_order", json!({ "file": "second.asi", "up": true })),
        ("set_vise_enabled", json!({ "on": false })),
        ("set_vise_script_enabled", json!({ "name": "hello.luau", "on": false })),
        ("set_custom_plugin_enabled", json!({ "repo": "example/first", "on": false })),
        ("logs_read", json!({ "id": "logs/play.log", "end": null, "live": false, "mask": true })),
        ("logs_mask", json!({ "text": "the folder of compare-user" })),
        ("logs_save", json!({ "path": "$ROOT/out.txt", "id": "logs/play.log", "text": null, "mask": true })),
        ("ai_help_prompt", json!({ "action": "Install", "error": "no space", "log": ["one", "two"] })),
        ("ai_user_instructions_set", json!({ "text": "be brief" })),
        ("ai_agents_set", json!({ "enabled": ["claude"], "default": "claude" })),
        ("set_debug_mode", json!({ "enabled": true, "options": {} })),
        ("debug_bundle", json!({ "path": "$ROOT/debug.zip", "screenshots": [] })),
        ("diag_export", json!({ "path": "$ROOT/diag.zip" })),
        ("set_auto_backup", json!({ "enabled": true, "dir": "$ROOT/auto", "settings": true, "saves": false })),
        ("uninstall_size", json!({ "path": "$ROOT/Larp" })),
        ("lmb_info", json!({ "refresh": false, "local": true })),
        ("lmb_set_dir", json!({ "dir": "" })),
        ("lmb_export", json!({ "path": "$ROOT/lmb.zip" })),
        ("share_set", json!({ "on": true })),
        ("share_sync", json!({ "start": true, "choice": null })),
        ("share_settings_offer", json!({ "recommended": false })),
    ] {
        let lmb = name == "lmb_export";
        let engine = ("set_engine", json!({ "engine": "lmb" }));
        add(true, None, &[engine, (name, args)][usize::from(!lmb)..]);
    }
    let official = json!({ "source": { "repo": crate::source::DEFAULT_REPO, "mode": "release" } });
    add(true, None, &[("set_source", official), ("issue_draft", json!({ "exitCode": 1 }))]);
    add(false, None, &[("issue_draft", json!({ "exitCode": null }))]);
    let set = |store: &str, section: &str, key: &str, value: &str| json!({ "changes": [{ "store": store, "section": section, "key": key, "value": value }] });
    let settings = |v| ("save_settings", v);
    add(true, None, &[settings(set("settings", "picture", "resolution", "3440x1440")), ("load_settings", none())]);
    add(true, None, &[settings(set("menu", "", "display_mode", "borderless"))]);
    add(true, None, &[settings(set("launcher", "", "hdr", "on"))]);
    add(false, None, &[settings(set("settings", "picture", "resolution", "a\nb"))]);
    add(false, None, &[settings(json!({ "wrong": 1 }))]);
    add(true, None, &[("apply_recommendations", json!({ "picks": [{ "key": "resolution", "value": "2560x1440" }] }))]);
    add(true, None, &[("perf_analyze", json!({ "mask": true })), ("preview_recommendations", none())]);
    let answer = ("ai_parse_answer", json!({ "text": CHANGES, "agent": "claude" }));
    add(true, None, &[answer, ("recommended_values", none()), ("adapted_reset", json!({ "key": null }))]);
    let ops = json!({ "ops": [{ "op": "set_binding", "action": "jump", "keys": ["F", "MOUSE3"] }, { "op": "set_option", "key": "sensitivity", "value": "2" }] });
    add(true, None, &[("save_controls", ops.clone())]);
    // a crash: larp in another program's NVIDIA profile, a known exit code, an unknown one
    for code in [-2005270523, 78, 7] {
        add(true, Some(code), &[("crash_report", none())]);
    }
    let zip = |more: Value| {
        let mut v = json!({ "path": "$ROOT/b.zip", "settings": true, "saves": true });
        v.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
        v
    };
    let export = ("backup_export", zip(none()));
    add(true, None, std::slice::from_ref(&export));
    add(true, None, &[export.clone(), ("backup_preview", json!({ "path": "$ROOT/b.zip" }))]);
    let change = settings(set("settings", "picture", "resolution", "1280x720"));
    add(true, None, &[export.clone(), change, ("backup_import", zip(json!({ "source": true })))]);
    add(false, None, &[export, ("cache_preview", json!({ "path": "$ROOT/b.zip" }))]);
    // shared: larp's save goes over to a larp-more-better that has none, then nothing is left to do
    let sync = ("share_sync", json!({ "start": false, "choice": null }));
    add(true, None, std::slice::from_ref(&sync));
    add(true, None, &[sync.clone(), sync, ("share_state", none())]);
    let changes = json!([{ "store": "settings", "section": "picture", "key": "resolution", "value": "3440x1440" }]);
    add(true, None, &[("share_settings_larp", json!({ "changes": changes }))]);
    // larp-more-better, once chosen
    let mods = json!({ "paths": ["$ROOT/picked/new.asi"] });
    let export = ("lmb_export", json!({ "path": "$ROOT/l.zip" }));
    for (ok, steps) in [
        (true, vec![("lmb_save_settings", json!({ "changes": [{ "id": "display.hdr", "value": "true" }] }))]),
        (true, vec![("lmb_save_controls", ops)]),
        (false, vec![("lmb_mod_install", mods)]),
        (true, vec![("lmb_mod_set", json!({ "id": "mods/a.dll", "on": false }))]),
        (true, vec![("lmb_mod_remove", json!({ "id": "mods/a.dll" }))]),
        (true, vec![("lmb_restore", json!({ "id": "1767000000" }))]),
        (true, vec![("share_settings_offer", json!({ "recommended": true }))]),
        (true, vec![("share_settings_offer", json!({ "recommended": false }))]),
        (true, vec![export, ("lmb_import", json!({ "path": "$ROOT/l.zip" }))]),
        (true, vec![("lmb_set_source", json!({ "mode": "branch", "branch": "dev" }))]),
    ] {
        let mut all = vec![("set_engine", json!({ "engine": "lmb" }))];
        all.extend(steps);
        add(ok, None, &all);
    }
    out
}

/// Two commands "ported" for testing the tool: one that answers like Rust would, one that does not.
const STAND_INS: &[(&str, Ported)] = &[
    ("parse_repo", |args| Ok(json!({ "got": args }))),
    ("set_lang", |_| Err(json!("no"))),
    ("logs_mask", |_| panic!("boom")),
    ("save_controls", |_| {
        let dir = crate::paths::larp_dir_override().unwrap();
        fs::write(dir.join("controls.ini"), "jump = F\n").map(|()| Value::Null).map_err(|e| json!(e.to_string()))
    }),
];

fn stand_ins(i: Invoke<Rt>) -> bool {
    table::handle_with(STAND_INS, i)
}

/// A new, empty folder for one test.
fn temp(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("larp-launcher-compare-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&d);
    fs::create_dir_all(&d).unwrap();
    d
}

fn job(side: Side, name: &str, args: Value) -> Job {
    Job { steps: vec![(name.into(), args)], failed_run: None, side }
}

/// Not a test: the process of one run (`run_in`).
#[test]
#[ignore = "started by the comparison tool"]
fn child() {
    super::child(stand_ins);
}

/// The tool by hand: one command on a copy of a folder, its report as JSON.
///
/// `LARP_COMPARE_COMMAND=load_settings cargo test one_command -- --ignored --nocapture`
///
/// Also: `LARP_COMPARE_ARGS` (JSON as the UI sends it, `$ROOT` for the temporary folder),
/// `LARP_COMPARE_FOLDER` (laid out as the module's text says; without it the folder of the tests)
/// and `LARP_COMPARE_SIDE` (`rust` or `ported`; without it both are run and what differs is listed).
#[test]
#[ignore = "the comparison tool, run by hand"]
fn one_command() {
    let var = |n: &str| std::env::var(n).ok().filter(|v| !v.is_empty());
    let Some(name) = var("LARP_COMPARE_COMMAND") else { return };
    let args = var("LARP_COMPARE_ARGS").map_or(json!({}), |a| serde_json::from_str(&a).expect("LARP_COMPARE_ARGS is no JSON"));
    let made = temp("folder");
    let folder = var("LARP_COMPARE_FOLDER").map(PathBuf::from).unwrap_or_else(|| {
        make_folder(&made);
        made.clone()
    });
    // the same path each time, so that the reports of two versions can be compared
    let work = std::env::temp_dir().join("larp-launcher-compare");
    let report = |side| run(&folder, &work, &job(side, &name, args.clone())).unwrap_or_else(|e| panic!("{e}"));
    let print = |r: &Report| println!("{}", serde_json::to_string_pretty(r).unwrap());
    match var("LARP_COMPARE_SIDE").as_deref() {
        Some("rust") => print(&report(Side::Rust)),
        Some("ported") => print(&report(Side::Ported)),
        Some(other) => panic!("LARP_COMPARE_SIDE: rust or ported, not {other}"),
        None => {
            let (rust, ported) = (report(Side::Rust), report(Side::Ported));
            print(&rust);
            let d = differences(&rust, &ported);
            assert!(d.is_empty(), "rust | ported:\n{}", d.join("\n"));
        }
    }
    let _ = fs::remove_dir_all(&made);
}

/// The cases run in a process of their own: each starts another one, and on Linux a process being
/// started holds this one's lock files for a moment, which made tests of those locks fail.
#[test]
fn every_command_answers_the_same_in_both_versions() {
    let mut cmd = Command::new(std::env::current_exe().unwrap());
    let out = cmd.args(["--exact", "compare::tests::all_cases", "--ignored"]).output().unwrap();
    let text = String::from_utf8_lossy(&out.stdout);
    assert!(out.status.success() && text.contains("1 passed"), "{text}{}", String::from_utf8_lossy(&out.stderr));
}

#[test]
#[ignore = "started by every_command_answers_the_same_in_both_versions"]
fn all_cases() {
    let d = temp("all");
    make_folder(&d.join("folder"));
    let cases = cases();
    for name in COMMANDS {
        assert!(cases.iter().any(|c| c.steps.iter().any(|s| s.0 == *name)), "no case for {name}");
    }
    let (next, failed) = (AtomicUsize::new(0), Mutex::new(Vec::new()));
    let one = |i: usize, c: &Case| -> Result<(), String> {
        let job = |side| Job { steps: c.steps.clone(), failed_run: c.failed_run, side };
        let work = d.join(format!("run{i}"));
        let rust = run(&d.join("folder"), &work, &job(Side::Rust))?;
        let last = rust.answers.last();
        if matches!(last, Some(Answer::Ok(_))) != c.ok {
            return Err(format!("the answer {last:?}"));
        }
        // Windows starts programs slowly: there only what is ported runs twice
        if cfg!(windows) && !c.steps.iter().any(|(n, _)| table::PORTED.iter().any(|p| p.0 == n)) {
            return Ok(());
        }
        let ported = run(&d.join("folder"), &work, &job(Side::Ported))?;
        let differs = differences(&rust, &ported);
        differs.is_empty().then_some(()).ok_or_else(|| format!("rust | ported:\n{}", differs.join("\n")))
    };
    std::thread::scope(|s| {
        for _ in 0..4 {
            s.spawn(|| loop {
                let i = next.fetch_add(1, Ordering::SeqCst);
                let Some(c) = cases.get(i) else { break };
                // other tests start stand-ins for larp meanwhile, and nothing is written while larp
                // runs: a case that fails gets some time and another try
                let retry = |_| {
                    std::thread::sleep(std::time::Duration::from_secs(1));
                    one(i, c)
                };
                if let Err(e) = one(i, c).or_else(retry).or_else(retry).or_else(retry) {
                    failed.lock().unwrap().push(format!("{:?}: {e}", c.steps));
                }
            });
        }
    });
    let failed = failed.into_inner().unwrap();
    assert!(failed.is_empty(), "{} of {} cases:\n{}", failed.len(), cases.len(), failed.join("\n\n"));
    fs::remove_dir_all(&d).unwrap();
}

#[test]
fn a_report_names_the_answer_and_what_changed() {
    let d = temp("report");
    make_folder(&d.join("folder"));
    let run = |j: &Job| run(&d.join("folder"), &d.join("run"), j).unwrap();
    let args = json!({ "ops": [{ "op": "set_binding", "action": "jump", "keys": ["F"] }] });
    let r = run(&job(Side::Rust, "save_controls", args.clone()));
    assert!(matches!(&r.answers[..], [Answer::Ok(Value::Object(_))]), "{:?}", r.answers);
    assert_eq!(r.changes.get("Larp/controls.ini"), Some(&"changed"), "{:?}", r.changes);
    assert_eq!(r.files["larp-more-better/mods/a.dll"], crate::mods::sha256_hex(b"a mod"));
    assert!(r.files.contains_key("Larp/mods/"));
    // the clock stands still, the PC is made up
    let info = run(&job(Side::Rust, "backup_info", json!({})));
    let Answer::Ok(v) = &info.answers[0] else { panic!("{:?}", info.answers) };
    assert!(v["export_default"].as_str().unwrap().ends_with("larp-backup-2026-01-02.zip"), "{v}");
    // a port that answers something else and writes another file is found
    let ported = run(&job(Side::StandIns, "save_controls", args));
    let found = differences(&r, &ported);
    assert_eq!(found.len(), 2, "{found:?}");
    assert!(found[0].starts_with("answer 1: ") && found[1].starts_with("Larp/controls.ini: "), "{found:?}");
    assert!(!d.join("run").exists());
    fs::remove_dir_all(&d).unwrap();
}

#[test]
fn a_ported_command_replaces_the_rust_one() {
    let d = temp("ported");
    fs::create_dir_all(d.join("folder")).unwrap();
    let steps = [
        ("parse_repo", json!({ "someInput": 1 })),
        ("set_lang", json!({ "lang": "de" })),
        ("logs_mask", json!({ "text": "" })),
        ("get_state", json!({})),
    ];
    let steps = steps.map(|(n, a)| (n.to_string(), a)).to_vec();
    let r = run(&d.join("folder"), &d.join("run"), &Job { steps, failed_run: None, side: Side::StandIns }).unwrap();
    assert_eq!(r.answers[0], Answer::Ok(json!({ "got": { "someInput": 1 } })));
    assert_eq!(r.answers[1], Answer::Err(json!("no")));
    // a panic is an error with the panic's text for the UI, and the launcher goes on
    let Answer::Err(Value::String(e)) = &r.answers[2] else { panic!("{:?}", r.answers) };
    assert!(e.contains("boom"), "{e}");
    assert!(matches!(&r.answers[3], Answer::Ok(v) if v["lang"].is_null()), "{:?}", r.answers);
    fs::remove_dir_all(&d).unwrap();
}

#[test]
fn nothing_outside_the_temporary_folder_is_touched() {
    let d = temp("outside");
    let (folder, work) = (d.join("folder"), d.join("run"));
    fs::create_dir_all(folder.join("config/larp-launcher")).unwrap();
    let outside = if cfg!(windows) { r"C:\x.zip" } else { "/x.zip" };
    for path in [outside, "../x.zip", "$ROOT/../x.zip"] {
        let args = json!({ "path": path, "settings": true, "saves": true });
        let e = run(&folder, &work, &job(Side::Rust, "backup_export", args)).unwrap_err();
        assert!(e.contains("outside"), "{e}");
    }
    let e = run(&folder, &work, &job(Side::Rust, "open_support_link", json!({}))).unwrap_err();
    assert!(e.contains("not a command"), "{e}");
    // nor what a copied launcher.json names
    fs::write(folder.join(STATE), json!({ "lmb_dir": outside }).to_string()).unwrap();
    let e = run(&folder, &work, &job(Side::Rust, "get_state", json!({}))).unwrap_err();
    assert!(e.contains("outside"), "{e}");
    // a folder that is there already is not used, so it is not deleted either
    fs::create_dir_all(&work).unwrap();
    assert!(run(&folder, &work, &job(Side::Rust, "logs_mask", json!({ "text": "" }))).is_err());
    assert!(work.exists());
    fs::remove_dir_all(&d).unwrap();
}

/// The table has every command the UI calls; called without a window of its own.
#[test]
fn the_table_has_every_command_of_the_ui() {
    // the names in the list of `table::rust`, which is what Tauri takes
    let source = include_str!("table.rs");
    let list = source.split_once("generate_handler![").unwrap().1.split_once("];").unwrap().0;
    let names: Vec<&str> = list.lines().map(|l| l.trim().trim_end_matches(',')).filter(|l| !l.is_empty() && !l.starts_with('#')).collect();
    let names: Vec<&str> = names.iter().map(|n| n.rsplit("::").next().unwrap()).collect();
    let unknown = |n: &&str| !names.contains(n);
    assert_eq!(COMMANDS.iter().copied().filter(|n| unknown(n)).collect::<Vec<_>>(), Vec::<&str>::new());
    assert_eq!(table::PORTED.iter().map(|p| p.0).filter(|n| unknown(n)).collect::<Vec<_>>(), Vec::<&str>::new());
    // a ported command can be compared
    assert!(table::PORTED.iter().all(|p| COMMANDS.contains(&p.0)));
    let mut called = Vec::new();
    for f in fs::read_dir(Path::new(env!("CARGO_MANIFEST_DIR")).join("ui")).unwrap().flatten() {
        if f.path().extension().is_some_and(|e| e == "js") {
            let text = fs::read_to_string(f.path()).unwrap();
            for part in text.split("invoke(\"").skip(1) {
                let name = part.split('"').next().unwrap();
                // the dialogs' commands are the plugin's own
                called.extend((!name.starts_with("plugin:")).then(|| name.to_string()));
            }
        }
    }
    assert!(called.len() > 100, "{}", called.len());
    assert_eq!(called.iter().filter(|n| unknown(&n.as_str())).collect::<Vec<_>>(), Vec::<&String>::new());
}
