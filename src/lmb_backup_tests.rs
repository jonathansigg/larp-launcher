//! Tests of the restore and the zip of larp-more-better's backups, in temp folders only.

use super::*;
use std::io::Write;

fn dir(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("larp-launcher-lmbbak-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&d);
    fs::create_dir_all(&d).unwrap();
    d
}

fn put(p: &Path, text: &str) {
    fs::create_dir_all(p.parent().unwrap()).unwrap();
    fs::write(p, text).unwrap();
}

fn get(p: &Path) -> String {
    fs::read_to_string(p).unwrap_or_else(|e| format!("{}: {e}", p.display()))
}

/// Every file below `d` with its content.
fn tree(d: &Path) -> Vec<(PathBuf, Vec<u8>)> {
    let mut out = Vec::new();
    for e in fs::read_dir(d).unwrap().flatten() {
        if e.path().is_dir() {
            out.extend(tree(&e.path()));
        } else {
            out.push((e.path(), fs::read(e.path()).unwrap()));
        }
    }
    out.sort();
    out
}

fn install(d: &Path) {
    put(&d.join("data/0A1B2C3D/saves/slot1"), "one");
    put(&d.join("data/0A1B2C3D/cache/big"), "cache");
    put(&d.join("data/storage/x"), "x1");
    put(&d.join("lmb.toml"), "a = 1\n");
    put(&d.join("larp.exe"), "engine");
}

#[test]
fn a_backup_comes_back_whole_and_what_was_there_is_kept() {
    let d = dir("restore");
    install(&d);
    assert!(lmb::backup("en", &d, 100).unwrap().is_some());
    put(&d.join("data/0A1B2C3D/saves/slot1"), "two");
    put(&d.join("data/0A1B2C3D/saves/slot2"), "new");
    put(&d.join("data/0A1B2C3D/cache/big"), "cache2");
    put(&d.join("lmb.toml"), "a = 2\n");
    put(&d.join("options.ini"), "later");
    fs::remove_file(d.join("data/storage/x")).unwrap();

    let safety = restore("en", &d, "100", 200).unwrap().unwrap();
    assert_eq!(get(&d.join("data/0A1B2C3D/saves/slot1")), "one");
    assert!(!d.join("data/0A1B2C3D/saves/slot2").exists(), "two states are not mixed");
    assert_eq!((get(&d.join("lmb.toml")), get(&d.join("data/storage/x"))), ("a = 1\n".into(), "x1".into()));
    assert_eq!((get(&d.join("options.ini")), get(&d.join("data/0A1B2C3D/cache/big"))), ("later".into(), "cache2".into()));
    assert_eq!(get(&safety.join("data/0A1B2C3D/saves/slot2")), "new");
    assert!(!tree(&d).iter().any(|(p, _)| p.to_string_lossy().contains(".launcher-")), "no leftovers");
    let ids: Vec<_> = list(&d).into_iter().map(|e| (e.id, e.created, e.files)).collect();
    assert_eq!(ids, [("200".to_string(), 200, 4), ("100".to_string(), 100, 3)]);

    // and back again
    restore("en", &d, "200", 300).unwrap();
    assert_eq!((get(&d.join("data/0A1B2C3D/saves/slot1")), get(&d.join("data/0A1B2C3D/saves/slot2"))), ("two".into(), "new".into()));

    let before = tree(&d);
    for id in ["", "101", "..", "../launcher-backups/100", "lmb.toml", "mods"] {
        assert!(restore("en", &d, id, 400).is_err(), "{id}");
    }
    put(&d.join(lmb_settings::PENDING), "{}");
    assert!(restore("en", &d, "100", 400).is_err());
    fs::remove_dir_all(d.join("settings-backup")).unwrap();
    assert_eq!(tree(&d), before);
    let _ = fs::remove_dir_all(&d);
}

#[test]
fn a_failure_puts_everything_back() {
    let d = dir("fail");
    install(&d);
    lmb::backup("en", &d, 100).unwrap();
    put(&d.join("data/0A1B2C3D/saves/slot1"), "two");
    let live = |d: &Path| -> Vec<_> { tree(d).into_iter().filter(|e| !format!("{e:?}").contains("launcher-backups")).collect() };
    let before = live(&d);
    // the first item is in place, the second one is refused
    let mut n = 0;
    let done = restore_with("en", &d, "100", 200, &mut |from, to| {
        n += 1;
        if n == 2 {
            Err(io::Error::other("refused"))
        } else {
            fs::rename(from, to)
        }
    });
    assert!(done.is_err() && n == 2, "{done:?} {n}");
    assert_eq!(live(&d), before);
    assert_eq!(get(&d.join("launcher-backups/200/data/0A1B2C3D/saves/slot1")), "two");
    let _ = fs::remove_dir_all(&d);
}

#[test]
fn a_moved_data_folder_is_restored_only_where_it_is_set() {
    let (d, far) = (dir("moved"), dir("moved-far"));
    put(&far.join("saves/s"), "one");
    let toml = |p: &Path| format!("[overrides]\nLARP_DATA_DIR = {:?}\n", p.display().to_string());
    put(&d.join("lmb.toml"), &toml(&far));
    // on Linux the path is one inside Wine
    if lmb::moved_data(&d).is_some_and(|m| m.is_dir()) {
        lmb::backup("en", &d, 100).unwrap();
        put(&far.join("saves/s"), "two");
        restore("en", &d, "100", 200).unwrap();
        assert_eq!(get(&far.join("saves/s")), "one");
    } else {
        put(&d.join("launcher-backups/100/LARP_DATA_DIR/saves/s"), "zero");
    }
    put(&d.join("lmb.toml"), "a = 1\n");
    let before = (tree(&d), tree(&far));
    assert_eq!(restore("en", &d, "100", 300).unwrap_err(), tr("en", "err.lmb_restore_moved"));
    assert_eq!((tree(&d), tree(&far)), before);
    let _ = (fs::remove_dir_all(&d), fs::remove_dir_all(&far));
}

#[test]
fn a_zip_goes_to_another_install_and_only_ours_is_taken() {
    let (a, b, out) = (dir("zip-a"), dir("zip-b"), dir("zip-out"));
    install(&a);
    let zip = out.join(zip_name("2026-12-29_101112"));
    assert!(is_zip_name("larp-more-better-backup-2026-12-29_101112.zip") && !crate::backup::is_auto_name(&zip_name("2026-12-29_101112")));
    assert!(!is_zip_name("larp-backup-2026-12-29_101112.zip"), "larp's own are not ours");
    assert_eq!(export("en", &b, &zip).unwrap(), 0, "nothing there yet");
    assert!(!zip.exists());
    let before = tree(&a);
    assert_eq!(export("en", &a, &zip).unwrap(), 3);
    assert_eq!(tree(&a), before);

    let id = import("en", &b, &zip, 50).unwrap();
    assert_eq!((id.as_str(), import("en", &b, &zip, 50).unwrap().as_str()), ("50", "50-2"));
    assert_eq!(restore("en", &b, &id, 60).unwrap(), None, "nothing to keep");
    assert_eq!((get(&b.join("data/0A1B2C3D/saves/slot1")), get(&b.join("lmb.toml"))), ("one".into(), "a = 1\n".into()));

    let marker = r#"{"format":1}"#;
    let bad: [&[(&str, &str)]; 6] = [
        &[("lmb.toml", "x")],
        &[(MARKER, r#"{"format":2}"#), ("lmb.toml", "x")],
        &[(MARKER, marker)],
        &[(MARKER, marker), ("larp.exe", "x")],
        &[(MARKER, marker), ("data/x/cache/y", "x")],
        &[(MARKER, marker), ("../lmb.toml", "x")],
    ];
    let before = tree(&b);
    for (i, files) in bad.iter().enumerate() {
        let path = out.join(format!("bad{i}.zip"));
        let mut z = zip::ZipWriter::new(fs::File::create(&path).unwrap());
        for (n, t) in *files {
            z.start_file(*n, zip::write::SimpleFileOptions::default()).unwrap();
            z.write_all(t.as_bytes()).unwrap();
        }
        z.finish().unwrap();
        assert!(import("en", &b, &path, 70).is_err(), "{i}");
    }
    put(&out.join("text.zip"), "no zip");
    assert!(import("en", &b, &out.join("text.zip"), 70).is_err());
    assert_eq!(tree(&b), before);
    let _ = [a, b, out].map(fs::remove_dir_all);
}

/// Everything the three pages change for larp-more-better stays in its folder, and what larp's
/// Controls page and backup change stays in larp's.
#[test]
fn the_other_engines_folder_is_never_touched() {
    let root = dir("apart");
    let (larp, two) = (root.join("larp"), root.join("lmb"));
    put(&larp.join("mods/a.dll"), "larp mod");
    put(&larp.join("controls.ini"), "profile = classic\n");
    put(&larp.join("settings.ini"), "[a]\nb = 1\n");
    put(&larp.join("data/saves/s"), "larp save");
    install(&two);
    put(&two.join("mods/a.dll"), "lmb mod");

    let before = tree(&larp);
    crate::lmb_mods::set_on("en", &two, "mods/a.dll", false).unwrap();
    crate::lmb_mods::remove("en", &two, "mods/a.dll.disabled", 1).unwrap();
    lmb_settings::edit("en", &two, |doc| {
        doc["controls"] = toml_edit::table();
        Ok(true)
    })
    .unwrap();
    lmb::backup("en", &two, 100).unwrap();
    export("en", &two, &root.join("x.zip")).unwrap();
    restore("en", &two, &import("en", &two, &root.join("x.zip"), 150).unwrap(), 200).unwrap();
    assert_eq!(tree(&larp), before);

    let before = tree(&two);
    let op = crate::controls::ControlOp::SetProfile { profile: crate::controls::Profile::Modern };
    crate::controls::save("en", &larp, &[op]).unwrap();
    let parts = crate::backup::Parts { settings: true, saves: true };
    crate::backup::export("en", &larp, parts, None, "2026-12-29T10:11:12", &root.join("larp.zip")).unwrap();
    crate::backup::import("en", &root.join("larp.zip"), &larp, parts, None, &larp.join("backups"), "s", "c").unwrap();
    assert_eq!(tree(&two), before);
    // neither takes the other's backup
    assert!(import("en", &two, &root.join("larp.zip"), 300).is_err());
    assert!(crate::backup::read_backup("en", &root.join("x.zip")).is_err());
    let _ = fs::remove_dir_all(&root);
}
