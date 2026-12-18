use super::*;
use std::fs;
use std::io::Write;
use zip::write::SimpleFileOptions;

fn tmp(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("larp-launcher-backup-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&d);
    fs::create_dir_all(&d).unwrap();
    d
}

fn write(p: &Path, text: &str) {
    fs::create_dir_all(p.parent().unwrap()).unwrap();
    fs::write(p, text).unwrap();
}

const T: &str = "7952987A";

/// A larp folder with settings, saves, storage and what a backup never takes.
fn larp(root: &Path) -> PathBuf {
    let d = root.join("Larp");
    write(&d.join("bin").join("larp.exe"), "exe");
    write(&d.join("controls.ini"), "[keys]\njump = Space\n");
    write(&d.join("launcher-options.ini"), "hdr = off\n");
    let title = d.join("data").join(T);
    write(&title.join("settings.ini"), "[picture]\nframe_rate = 60\nunknown_new_key = 1\n");
    write(&title.join("menu_style.ini"), "console = series-x\n");
    write(&title.join("saves").join("0009000000000001").join("slot.dat"), "save one");
    write(&title.join("saves").join("0009000000000001").join("sub").join("meta.bin"), "meta");
    write(&title.join("storage").join("GA411_1").join("blob"), "storage");
    // never included
    write(&title.join("crashes.log"), "log");
    write(&title.join("temp").join("x.dmp"), "dump");
    write(&title.join("saves.neu-2026").join("old.dat"), "old");
    write(&d.join("cache").join("c.bin"), "cache");
    write(&d.join("mods").join("m.dll"), "mod");
    write(&d.join("logs").join("play.log"), "log");
    write(&d.join("data").join("notatitle").join("saves").join("x"), "x");
    d
}

fn zip_names(p: &Path) -> Vec<String> {
    let mut a = zip::ZipArchive::new(fs::File::open(p).unwrap()).unwrap();
    let mut v: Vec<String> = (0..a.len()).map(|i| a.by_index(i).unwrap().name().to_string()).collect();
    v.sort();
    v
}

fn both() -> Parts {
    Parts { settings: true, saves: true }
}

/// Writes a zip with `entries` (name, bytes) and the manifest `m` (when Some) as given.
fn raw_zip(p: &Path, m: Option<&str>, entries: &[(&str, &[u8])]) {
    let mut w = zip::ZipWriter::new(fs::File::create(p).unwrap());
    let opt = SimpleFileOptions::default();
    for (n, b) in entries {
        w.start_file(*n, opt).unwrap();
        w.write_all(b).unwrap();
    }
    if let Some(m) = m {
        w.start_file(MANIFEST_FILE, opt).unwrap();
        w.write_all(m.as_bytes()).unwrap();
    }
    w.finish().unwrap();
}

fn manifest_for(entries: &[(&str, &[u8])], parts: Parts) -> String {
    let m = Manifest {
        format: FORMAT,
        launcher: "0.3.2".into(),
        created: "2026-12-09T10:00:00".into(),
        parts,
        files: entries.iter().map(|(n, b)| FileEntry { path: n.to_string(), size: b.len() as u64, sha256: sha256_hex(b) }).collect(),
    };
    serde_json::to_string(&m).unwrap()
}

#[test]
fn manifest_roundtrip_and_parts() {
    let m = Manifest {
        format: 1,
        launcher: "0.3.2".into(),
        created: "2026-12-09T10:00:00".into(),
        parts: Parts { settings: true, saves: false },
        files: vec![FileEntry { path: "settings/controls.ini".into(), size: 3, sha256: "ab".repeat(32) }],
    };
    let json = serde_json::to_string(&m).unwrap();
    assert_eq!(serde_json::from_str::<Manifest>(&json).unwrap(), m);
    // a missing parts field means none
    let p: Parts = serde_json::from_str("{}").unwrap();
    assert!(!p.any());
}

#[test]
fn path_shapes() {
    assert!(classify("settings/controls.ini").is_some());
    assert!(classify("settings/Options.ini").is_some());
    assert!(classify("settings/launcher-prefs.json").is_some());
    assert!(classify("settings/data/7952987A/settings.ini").is_some());
    assert!(classify("saves/data/7952987A/saves/0009/slot.dat").is_some());
    assert!(classify("saves/data/7952987A/storage/GA/x").is_some());
    for bad in [
        "settings/bin/larp.exe",
        "settings/data/7952987A/crashes.log",
        "settings/data/notatitle/settings.ini",
        "saves/data/7952987A/temp/x.dmp",
        "saves/data/7952987A/saves",
        "saves/bin/larp.exe",
        "saves/../x",
        "saves/data/7952987A/saves/../../../bin/larp.exe",
        "settings/C:/x.ini",
        "other/controls.ini",
        "controls.ini",
        "saves/data/7952987A/saves/a\\b",
    ] {
        assert!(classify(bad).is_none(), "{bad}");
    }
}

#[test]
fn export_holds_relative_paths_and_hashes() {
    let root = tmp("export");
    let d = larp(&root);
    let dest = root.join("out").join("larp-backup-2026-12-09.zip");
    let prefs = LauncherPrefs { lang: Some("de".into()), series: Some("x".into()), source: None };
    let out = export("en", &d, both(), Some(&prefs), "2026-12-09T10:00:00", &dest).unwrap();
    assert!(out.skipped.is_empty());
    assert!(!with_suffix(&dest, ".part").exists());
    let names = zip_names(&dest);
    assert_eq!(
        names,
        [
            "manifest.json",
            "saves/data/7952987A/saves/0009000000000001/slot.dat",
            "saves/data/7952987A/saves/0009000000000001/sub/meta.bin",
            "saves/data/7952987A/storage/GA411_1/blob",
            "settings/controls.ini",
            "settings/data/7952987A/menu_style.ini",
            "settings/data/7952987A/settings.ini",
            "settings/launcher-options.ini",
            "settings/launcher-prefs.json",
        ]
    );
    // no absolute path or user name anywhere, in the names or the manifest
    let root_s = root.display().to_string();
    let mut a = zip::ZipArchive::new(fs::File::open(&dest).unwrap()).unwrap();
    let mut mtext = String::new();
    a.by_name(MANIFEST_FILE).unwrap().read_to_string(&mut mtext).unwrap();
    assert!(!mtext.contains(&root_s) && !mtext.contains(":\\") && !mtext.contains("Users"));
    let m: Manifest = serde_json::from_str(&mtext).unwrap();
    assert_eq!((m.format, m.parts, m.launcher.as_str()), (FORMAT, both(), env!("CARGO_PKG_VERSION")));
    assert_eq!(m.files.len(), 8);
    let slot = m.files.iter().find(|f| f.path.ends_with("slot.dat")).unwrap();
    assert_eq!((slot.size, slot.sha256.clone()), (8, sha256_hex(b"save one")));
    // and it reads back
    assert_eq!(read_backup("en", &dest).unwrap(), m);
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn export_parts_selection() {
    let root = tmp("parts");
    let d = larp(&root);
    let s = root.join("s.zip");
    export("en", &d, Parts { settings: true, saves: false }, None, "x", &s).unwrap();
    assert!(zip_names(&s).iter().all(|n| n == MANIFEST_FILE || n.starts_with("settings/")));
    assert!(!zip_names(&s).iter().any(|n| n.ends_with(PREFS_FILE)), "no prefs given");
    let v = root.join("v.zip");
    let prefs = LauncherPrefs::default();
    export("en", &d, Parts { settings: false, saves: true }, Some(&prefs), "x", &v).unwrap();
    let names = zip_names(&v);
    assert!(names.iter().all(|n| n == MANIFEST_FILE || n.starts_with("saves/")), "{names:?}");
    assert_eq!(export("en", &d, Parts::default(), None, "x", &root.join("n.zip")).unwrap_err(), tr("en", "err.backup_no_parts"));
    // nothing there to save
    let empty = root.join("empty");
    fs::create_dir_all(&empty).unwrap();
    assert_eq!(export("en", &empty, both(), None, "x", &root.join("e.zip")).unwrap_err(), tr("en", "err.backup_empty"));
    assert!(!root.join("e.zip").exists());
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn validation_refuses_bad_backups() {
    let root = tmp("validate");
    let ok_entries: [(&str, &[u8]); 1] = [("settings/controls.ini", b"x")];
    let settings = Parts { settings: true, saves: false };
    let check = |name: &str, m: Option<String>, entries: &[(&str, &[u8])], key: &str| {
        let p = root.join(name);
        raw_zip(&p, m.as_deref(), entries);
        let e = read_backup("en", &p).unwrap_err();
        let want = tr("en", key);
        let stem = want.split('{').next().unwrap();
        assert!(e.starts_with(stem), "{name}: {e}");
    };
    check("nomanifest.zip", None, &ok_entries, "err.backup_no_manifest");
    check("badjson.zip", Some("{not json".into()), &ok_entries, "err.backup_bad_manifest");
    let future = manifest_for(&ok_entries, settings).replace("\"format\":1", "\"format\":99");
    check("future.zip", Some(future), &ok_entries, "err.backup_format");
    // hash mismatch: the manifest says other bytes
    let m = manifest_for(&[("settings/controls.ini", b"y")], settings);
    check("hash.zip", Some(m), &ok_entries, "err.backup_hash");
    // traversal
    let evil: [(&str, &[u8]); 1] = [("saves/../../bin/larp.exe", b"x")];
    check("traversal.zip", Some(manifest_for(&evil, both())), &evil, "err.backup_unsafe");
    // a safe path of the wrong shape
    let bin: [(&str, &[u8]); 1] = [("saves/bin/larp.exe", b"x")];
    check("shape.zip", Some(manifest_for(&bin, both())), &bin, "err.backup_entry");
    // a file the manifest does not list, and one it lists that is missing
    check("extra.zip", Some(manifest_for(&[], settings)), &ok_entries, "err.backup_entry");
    check("missing.zip", Some(manifest_for(&ok_entries, settings)), &[], "err.backup_missing");
    // a part the manifest does not name
    let save: [(&str, &[u8]); 1] = [("saves/data/7952987A/saves/a/b", b"x")];
    check("part.zip", Some(manifest_for(&save, settings)), &save, "err.backup_entry");
    // oversize: the manifest claims more than the cap
    let big = manifest_for(&ok_entries, settings).replace("\"size\":1", &format!("\"size\":{}", MAX_FILE + 1));
    check("big.zip", Some(big), &ok_entries, "err.backup_too_big");
    // not a zip at all
    let junk = root.join("junk.zip");
    fs::write(&junk, "not a zip").unwrap();
    assert!(read_backup("en", &junk).unwrap_err().starts_with(tr("en", "err.backup_invalid").split('{').next().unwrap()));
    // a symlink entry
    let link = root.join("link.zip");
    {
        let mut w = zip::ZipWriter::new(fs::File::create(&link).unwrap());
        w.add_symlink("settings/controls.ini", "../../bin/larp.exe", SimpleFileOptions::default()).unwrap();
        w.start_file(MANIFEST_FILE, SimpleFileOptions::default()).unwrap();
        w.write_all(manifest_for(&ok_entries, settings).as_bytes()).unwrap();
        w.finish().unwrap();
    }
    assert!(read_backup("en", &link).unwrap_err().starts_with(tr("en", "err.backup_unsafe").split('{').next().unwrap()));
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn preview_lists_parts_and_saves() {
    let root = tmp("preview");
    let d = larp(&root);
    let b = root.join("b.zip");
    export("en", &d, both(), Some(&LauncherPrefs::default()), "2026-12-09T10:00:00", &b).unwrap();
    // change one save, remove the storage one, keep the other
    write(&d.join("data").join(T).join("saves").join("0009000000000001").join("slot.dat"), "changed");
    fs::remove_dir_all(d.join("data").join(T).join("storage").join("GA411_1")).unwrap();
    let p = preview("en", &b, &d, None).unwrap();
    assert_eq!(p.created, "2026-12-09T10:00:00");
    assert!(p.has_prefs && p.parts == both());
    assert_eq!(p.settings_files.len(), 4);
    assert_eq!(p.saves_files, 3);
    assert_eq!(
        p.saves,
        vec![
            SaveUnit { name: "saves/0009000000000001".into(), status: UnitStatus::Replaced, files: 2 },
            SaveUnit { name: "storage/GA411_1".into(), status: UnitStatus::Added, files: 1 },
        ]
    );
    // an unchanged folder is the same
    let b2 = root.join("b2.zip");
    export("en", &d, Parts { settings: false, saves: true }, None, "x", &b2).unwrap();
    let p2 = preview("en", &b2, &d, None).unwrap();
    assert!(p2.saves.iter().all(|u| u.status == UnitStatus::Same));
    assert!(!p2.has_prefs && p2.settings_files.is_empty());
    let _ = fs::remove_dir_all(&root);
}

#[cfg(target_os = "linux")]
#[test]
fn import_of_a_windows_backup_goes_to_larps_linux_data_folder() {
    let root = tmp("import-linux");
    // made where everything is in the larp folder, as on Windows
    let win = larp(&root);
    let b = root.join("b.zip");
    export("en", &win, both(), None, "x", &b).unwrap();
    // a Linux larp folder with a save of its own
    let d = root.join("Linux");
    let data_root = root.join("share");
    crate::linux::hooks::DATA_ROOT.with(|c| *c.borrow_mut() = Some(data_root.clone()));
    write(&d.join("bin").join("larp.exe"), "");
    write(&d.join("linux").join("run.sh"), "");
    let saves = data_root.join("data").join(T).join("saves");
    write(&saves.join("0009000000000001").join("slot.dat"), "linux");
    let out = import("en", &b, &d, both(), None, &d.join(BACKUPS_DIR), "s", "x").unwrap();
    assert_eq!(fs::read_to_string(saves.join("0009000000000001").join("slot.dat")).unwrap(), "save one");
    assert!(data_root.join("data").join(T).join("settings.ini").is_file());
    assert!(d.join("controls.ini").is_file());
    assert!(!d.join("data").exists(), "run.sh refuses a data folder in the larp folder");
    // the save before is in the pre-import backup, and comes back from it
    import("en", &out.pre_backup, &d, both(), None, &d.join(BACKUPS_DIR), "s2", "x").unwrap();
    assert_eq!(fs::read_to_string(saves.join("0009000000000001").join("slot.dat")).unwrap(), "linux");
    crate::linux::hooks::DATA_ROOT.with(|c| *c.borrow_mut() = None);
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn import_restores_with_pre_backup() {
    let root = tmp("import");
    let d = larp(&root);
    let b = root.join("b.zip");
    let prefs = LauncherPrefs { lang: Some("fr".into()), ..Default::default() };
    export("en", &d, both(), Some(&prefs), "x", &b).unwrap();
    let title = d.join("data").join(T);
    // after the backup: changed settings, a changed save with an extra file, a new save
    write(&d.join("controls.ini"), "changed");
    write(&title.join("saves").join("0009000000000001").join("slot.dat"), "changed");
    write(&title.join("saves").join("0009000000000001").join("extra.dat"), "extra");
    write(&title.join("saves").join("0009000000000002").join("new.dat"), "new");
    let backups = d.join(BACKUPS_DIR);
    let out = import("en", &b, &d, both(), None, &backups, "2026-12-09_101010", "x").unwrap();
    assert_eq!(out.files, 7);
    assert_eq!(out.prefs, Some(prefs));
    assert_eq!(out.pre_backup, backups.join("pre-import-2026-12-09_101010.zip"));
    assert_eq!(fs::read_to_string(d.join("controls.ini")).unwrap(), "[keys]\njump = Space\n");
    // unknown settings keys come back as they were
    assert!(fs::read_to_string(title.join("settings.ini")).unwrap().contains("unknown_new_key = 1"));
    // the save in the backup replaced the one here as a whole; the other save stays
    assert_eq!(fs::read_to_string(title.join("saves").join("0009000000000001").join("slot.dat")).unwrap(), "save one");
    assert!(!title.join("saves").join("0009000000000001").join("extra.dat").exists());
    assert!(title.join("saves").join("0009000000000002").join("new.dat").exists());
    assert!(!d.join(STAGING_DIR).exists());
    // the pre-import backup holds the state before, and can itself be imported
    let pre = read_backup("en", &out.pre_backup).unwrap();
    assert!(pre.files.iter().any(|f| f.path.ends_with("extra.dat")));
    import("en", &out.pre_backup, &d, both(), None, &backups, "2026-12-09_101011", "x").unwrap();
    assert_eq!(fs::read_to_string(d.join("controls.ini")).unwrap(), "changed");
    assert!(title.join("saves").join("0009000000000001").join("extra.dat").exists());
    // the same stamp again gets its own name
    import("en", &b, &d, both(), None, &backups, "2026-12-09_101010", "x").unwrap();
    assert!(backups.join("pre-import-2026-12-09_101010-2.zip").exists());
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn import_only_chosen_parts() {
    let root = tmp("import-parts");
    let d = larp(&root);
    let b = root.join("b.zip");
    export("en", &d, both(), None, "x", &b).unwrap();
    let slot = d.join("data").join(T).join("saves").join("0009000000000001").join("slot.dat");
    write(&d.join("controls.ini"), "changed");
    write(&slot, "changed");
    let out = import("en", &b, &d, Parts { settings: false, saves: true }, None, &root.join("bk"), "s1", "x").unwrap();
    assert_eq!(out.prefs, None);
    assert_eq!(fs::read_to_string(&slot).unwrap(), "save one");
    assert_eq!(fs::read_to_string(d.join("controls.ini")).unwrap(), "changed");
    // the pre-import backup holds only the chosen part
    assert!(zip_names(&out.pre_backup).iter().all(|n| n == MANIFEST_FILE || n.starts_with("saves/")));
    // a part the backup does not hold
    let s = root.join("s.zip");
    export("en", &d, Parts { settings: true, saves: false }, None, "x", &s).unwrap();
    assert_eq!(
        import("en", &s, &d, Parts { settings: false, saves: true }, None, &root.join("bk"), "s2", "x").unwrap_err(),
        tr("en", "err.backup_no_parts")
    );
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn import_into_fresh_folder() {
    let root = tmp("import-fresh");
    let d = larp(&root);
    let b = root.join("b.zip");
    export("en", &d, both(), None, "x", &b).unwrap();
    let other = root.join("Other");
    write(&other.join("bin").join("larp.exe"), "exe");
    let out = import("en", &b, &other, both(), None, &other.join(BACKUPS_DIR), "s", "x").unwrap();
    assert_eq!(out.files, 7);
    assert!(other.join("data").join(T).join("storage").join("GA411_1").join("blob").exists());
    // the pre-import backup of nothing is a valid empty backup
    assert!(read_backup("en", &out.pre_backup).unwrap().files.is_empty());
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn import_failure_rolls_back() {
    let root = tmp("rollback");
    let d = larp(&root);
    let b = root.join("b.zip");
    export("en", &d, both(), None, "x", &b).unwrap();
    let title = d.join("data").join(T);
    write(&d.join("controls.ini"), "changed");
    write(&title.join("saves").join("0009000000000001").join("slot.dat"), "changed");
    write(&title.join("saves").join("0009000000000001").join("extra.dat"), "extra");
    let snapshot = |d: &Path| {
        let (files, _) = collect(d, both());
        files.into_iter().map(|(n, p)| (n, fs::read(p).unwrap())).collect::<Vec<_>>()
    };
    let before = snapshot(&d);
    // the last step fails: everything moved so far goes back
    let steps = 4 + 2; // 4 settings files, 2 save units
    hooks::FAIL_COMMIT_AT.with(|c| c.set(Some(steps - 1)));
    let e = import("en", &b, &d, both(), None, &root.join("bk"), "s1", "x").unwrap_err();
    hooks::FAIL_COMMIT_AT.with(|c| c.set(None));
    assert!(e.contains("injected failure") && e.contains("pre-import-s1.zip"), "{e}");
    assert_eq!(snapshot(&d), before);
    assert!(!d.join(STAGING_DIR).exists());
    // the moves back fail too: the pre-import backup brings the files back
    hooks::FAIL_COMMIT_AT.with(|c| c.set(Some(steps - 1)));
    hooks::FAIL_MOVE_BACK.with(|c| c.set(true));
    let e = import("en", &b, &d, both(), None, &root.join("bk"), "s2", "x").unwrap_err();
    hooks::FAIL_COMMIT_AT.with(|c| c.set(None));
    hooks::FAIL_MOVE_BACK.with(|c| c.set(false));
    assert!(e.contains("pre-import-s2.zip"), "{e}");
    assert_eq!(snapshot(&d), before);
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn import_refuses_a_bad_backup_before_writing() {
    let root = tmp("import-bad");
    let d = larp(&root);
    let entries: [(&str, &[u8]); 1] = [("settings/controls.ini", b"evil")];
    let m = manifest_for(&[("settings/controls.ini", b"other")], Parts { settings: true, saves: false });
    let b = root.join("bad.zip");
    raw_zip(&b, Some(&m), &entries);
    assert!(import("en", &b, &d, both(), None, &root.join("bk"), "s", "x").is_err());
    assert_eq!(fs::read_to_string(d.join("controls.ini")).unwrap(), "[keys]\njump = Space\n");
    assert!(!root.join("bk").exists(), "no pre-import backup for a refused file");
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn prefs_apply_and_strip_build_dir() {
    use crate::source::Mode;
    let install = Path::new(r"C:\nowhere-larp-backup-test");
    let mut st = LauncherState::default();
    let mut src = Source { build_dir: Some(r"C:\Users\Someone\build".into()), ..Default::default() };
    crate::paths::set_source(&mut st, install, src.clone());
    st.lang = Some("de".into());
    let p = prefs_of(&st, install);
    assert_eq!(p.source.as_ref().unwrap().build_dir, None, "no path of this PC");
    assert_eq!(p.lang.as_deref(), Some("de"));
    // applying keeps this PC's build folder, takes language and series
    let mut other = LauncherState::default();
    crate::paths::set_source(&mut other, install, Source { build_dir: Some(r"D:\mine".into()), ..Default::default() });
    let p2 = LauncherPrefs { lang: Some("fr".into()), series: Some("s".into()), source: p.source.clone() };
    assert_eq!(apply_prefs("en", &mut other, install, &p2), None);
    assert_eq!((other.lang.as_deref(), other.series.as_str()), (Some("fr"), "s"));
    assert_eq!(crate::paths::source_for(&other, install).unwrap().build_dir.as_deref(), Some(r"D:\mine"));
    // unknown values are ignored; a bad repo is left out with a warning
    src.repo = "http://evil.example/x".into();
    src.mode = Mode::Branch;
    let p3 = LauncherPrefs { lang: Some("xx".into()), series: Some("q".into()), source: Some(src) };
    assert!(apply_prefs("en", &mut other, install, &p3).is_some());
    assert_eq!((other.lang.as_deref(), other.series.as_str()), (Some("fr"), "s"));
    assert_ne!(crate::paths::source_for(&other, install).unwrap().repo, "http://evil.example/x");
}

#[test]
fn auto_names() {
    assert_eq!(auto_name("2026-12-09_101010"), "larp-backup-2026-12-09_101010.zip");
    assert!(is_auto_name("larp-backup-2026-12-09_101010.zip"));
    for bad in [
        "larp-backup-2026-12-09.zip",
        "larp-backup-2026-12-09_101010.zip.txt",
        "larp-backup-2026-12-09_10101.zip",
        "larp-backup-2026-12-09-101010.zip",
        "Larp-backup-2026-12-09_101010.zip",
        "larp-backup-2026-12-09_1010aa.zip",
        "my-larp-backup-2026-12-09_101010.zip",
        "pre-import-2026-12-09_101010.zip",
    ] {
        assert!(!is_auto_name(bad), "{bad}");
    }
}

#[test]
fn auto_backup_keeps_ten_and_never_touches_foreign_files() {
    let root = tmp("auto");
    let d = larp(&root);
    let cloud = root.join("OneDrive").join("larp");
    fs::create_dir_all(&cloud).unwrap();
    // foreign files: a matching name without our manifest, other names, a folder
    fs::write(cloud.join("larp-backup-2000-01-01_000000.zip"), "not ours").unwrap();
    fs::write(cloud.join("notes.txt"), "mine").unwrap();
    fs::write(cloud.join("larp-backup-2000-01-01.zip"), "manual").unwrap();
    fs::create_dir_all(cloud.join("larp-backup-2000-01-02_000000.zip")).unwrap();
    for i in 0..12 {
        let stamp = format!("2026-12-{:02}_120000", i + 1);
        let out = auto_backup("en", &d, &cloud, both(), None, &stamp, "x").unwrap();
        assert_eq!(out.path, cloud.join(auto_name(&stamp)));
        assert_eq!(out.deleted.len(), usize::from(i >= 10));
    }
    let mut ours: Vec<String> = fs::read_dir(&cloud)
        .unwrap()
        .flatten()
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .filter(|n| n.starts_with("larp-backup-2026"))
        .collect();
    ours.sort();
    assert_eq!(ours.len(), AUTO_KEEP);
    assert_eq!(ours[0], "larp-backup-2026-12-03_120000.zip", "the oldest went");
    assert_eq!(fs::read_to_string(cloud.join("larp-backup-2000-01-01_000000.zip")).unwrap(), "not ours");
    assert!(cloud.join("notes.txt").exists() && cloud.join("larp-backup-2000-01-01.zip").exists());
    assert!(cloud.join("larp-backup-2000-01-02_000000.zip").is_dir());
    // the same second again is refused, nothing overwritten
    let e = auto_backup("en", &d, &cloud, both(), None, "2026-12-12_120000", "x").unwrap_err();
    assert!(e.starts_with(tr("en", "err.backup_exists").split('{').next().unwrap()));
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn auto_backup_missing_folder() {
    let root = tmp("auto-missing");
    let d = larp(&root);
    let gone = root.join("GoogleDrive-not-mounted");
    let e = auto_backup("en", &d, &gone, both(), None, "2026-12-09_101010", "x").unwrap_err();
    assert_eq!(e, trf("en", "err.backup_auto_missing", &[("p", &gone.display().to_string())]));
    assert!(!gone.exists(), "never created");
    assert!(prune(&gone, AUTO_KEEP).is_empty());
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn stamps_have_their_shapes() {
    let (day, file, iso) = now_stamps();
    assert_eq!(day.len(), 10);
    assert!(is_auto_name(&auto_name(&file)), "{file}");
    assert_eq!(&iso[..10], day);
    assert_eq!(iso.as_bytes()[10], b'T');
}

/// The install source in a backup is not taken by a default import, only on request; the
/// language and series come with the settings either way.
#[test]
fn import_leaves_the_source_unless_asked() {
    let root = tmp("import-source");
    let d = larp(&root);
    let theirs = Source { repo: "https://github.com/someone/larp-fork".into(), ..Default::default() };
    let prefs = LauncherPrefs { lang: Some("fr".into()), series: Some("s".into()), source: Some(theirs.clone()) };
    let b = root.join("b.zip");
    export("en", &d, both(), Some(&prefs), "x", &b).unwrap();
    let mine = Source { repo: "https://github.com/larpcity/larp".into(), ..Default::default() };
    let mut st = LauncherState::default();
    crate::paths::set_source(&mut st, &d, mine.clone());
    // default: no source in the returned preferences, so applying them leaves it
    let out = import("en", &b, &d, both(), None, &root.join("bk"), "s1", "x").unwrap();
    let p = out.prefs.unwrap();
    assert_eq!(p.source, None);
    assert_eq!(apply_prefs("en", &mut st, &d, &p), None);
    assert_eq!(crate::paths::source_for(&st, &d), Some(mine));
    assert_eq!((st.lang.as_deref(), st.series.as_str()), (Some("fr"), "s"));
    // ticked: the source comes along
    let out = import_with("en", &b, &d, both(), true, None, &root.join("bk"), "s2", "x").unwrap();
    apply_prefs("en", &mut st, &d, &out.prefs.unwrap());
    assert_eq!(crate::paths::source_for(&st, &d).unwrap().repo, theirs.repo);
    let _ = fs::remove_dir_all(&root);
}

/// launcher-options.ini's folder markers never travel: an export leaves them out, an import
/// keeps the target's own (also when an old backup still carries some).
#[test]
fn launcher_markers_stay_with_their_folder() {
    let root = tmp("markers");
    let d = larp(&root);
    write(
        &d.join("launcher-options.ini"),
        "hdr = on
larp_started = true
frame_rate_copied = true
intro = off
",
    );
    let b = root.join("b.zip");
    export("en", &d, Parts { settings: true, saves: false }, None, "x", &b).unwrap();
    let mut a = zip::ZipArchive::new(fs::File::open(&b).unwrap()).unwrap();
    let mut text = String::new();
    a.by_name("settings/launcher-options.ini").unwrap().read_to_string(&mut text).unwrap();
    assert_eq!(
        text,
        "hdr = on
intro = off
"
    );
    // a target that has not started larp yet: no marker comes in
    let fresh = root.join("Fresh");
    write(&fresh.join("bin").join("larp.exe"), "exe");
    write(
        &fresh.join("launcher-options.ini"),
        "hdr = off
",
    );
    import("en", &b, &fresh, both(), None, &root.join("bk"), "s1", "x").unwrap();
    assert_eq!(
        fs::read_to_string(fresh.join("launcher-options.ini")).unwrap(),
        "hdr = on
intro = off
"
    );
    // a target with its own marker keeps it, and an old backup's markers are dropped
    let old = root.join("old.zip");
    let opts: &[u8] = b"hdr = on
larp_started = true
frame_rate_copied = true
";
    let entries: [(&str, &[u8]); 1] = [("settings/launcher-options.ini", opts)];
    raw_zip(&old, Some(&manifest_for(&entries, Parts { settings: true, saves: false })), &entries);
    write(
        &fresh.join("launcher-options.ini"),
        "hdr = off
frame_rate_copied = true
",
    );
    import("en", &old, &fresh, both(), None, &root.join("bk"), "s2", "x").unwrap();
    let now = fs::read_to_string(fresh.join("launcher-options.ini")).unwrap();
    assert!(now.contains("hdr = on") && now.contains("frame_rate_copied = true"), "{now}");
    assert!(!now.contains("larp_started"), "{now}");
    let _ = fs::remove_dir_all(&root);
}

/// The automatic backup runs only with the job slot: busy, it waits once and tries again;
/// still busy, it is skipped without reading anything.
#[test]
fn auto_backup_waits_for_the_slot() {
    use std::cell::Cell;
    // free at once
    let ran = Cell::new(false);
    let r = with_slot(
        "en",
        || Slot::Held(()),
        || panic!("no wait"),
        || {
            ran.set(true);
            Ok(1)
        },
    );
    assert_eq!(r, Ok(1));
    assert!(ran.get());
    // busy, then free after the wait
    let tries = Cell::new(0);
    let waited = Cell::new(false);
    let r = with_slot(
        "en",
        || {
            tries.set(tries.get() + 1);
            if tries.get() == 1 {
                Slot::Busy
            } else {
                Slot::Held(())
            }
        },
        || waited.set(true),
        || Ok("done"),
    );
    assert_eq!((r, tries.get(), waited.get()), (Ok("done"), 2, true));
    // busy twice: skipped, never run
    let ran = Cell::new(false);
    let r: Result<(), String> = with_slot(
        "en",
        || Slot::<()>::Busy,
        || {},
        || {
            ran.set(true);
            Ok(())
        },
    );
    assert_eq!(r, Err(tr("en", "err.backup_auto_busy").to_string()));
    assert!(!ran.get());
    // the slot is let go after the backup
    struct G<'a>(&'a Cell<bool>);
    impl Drop for G<'_> {
        fn drop(&mut self) {
            self.0.set(true);
        }
    }
    let freed = Cell::new(false);
    let _ = with_slot(
        "en",
        || Slot::Held(G(&freed)),
        || {},
        || {
            assert!(!freed.get());
            Ok(())
        },
    );
    assert!(freed.get());
}

/// The last backup: only the three kinds, stamped now; a launcher.json without it, or with a
/// broken entry, has none, and nothing is written while there is none.
#[test]
fn last_backup_kinds_and_state() {
    let before = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_secs();
    for kind in LastBackup::KINDS {
        let l = LastBackup::now(kind).unwrap();
        assert_eq!(l.kind, kind);
        assert!(l.at >= before && l.at <= before + 60);
    }
    assert_eq!(LastBackup::now("pre-import"), None);
    assert_eq!(LastBackup::now(""), None);
    let st = crate::paths::LauncherState::parse(r#"{"larp_dir":null,"series":"x"}"#);
    assert_eq!(st.last_backup, None);
    let st = crate::paths::LauncherState::parse(r#"{"larp_dir":null,"series":"x","last_backup":"oops"}"#);
    assert_eq!(st.last_backup, None);
    assert_eq!(st.series, "x");
    let st = crate::paths::LauncherState::parse(r#"{"larp_dir":null,"series":"x","last_backup":{"at":5,"kind":"drive"}}"#);
    assert_eq!(st.last_backup, Some(LastBackup { at: 5, kind: "drive".into() }));
    let json = serde_json::to_string(&crate::paths::LauncherState::default()).unwrap();
    assert!(!json.contains("last_backup"), "{json}");
}
