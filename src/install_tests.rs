// Tests of install.rs, kept in their own file because the module is long. Included from
// install.rs as `mod tests`.
use super::*;
use std::collections::BTreeMap;
use std::io::Write;
use zip::write::SimpleFileOptions;

fn tmp(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("larp-launcher-install-{}-{}", name, std::process::id()));
    clear_ro(&d);
    let _ = fs::remove_dir_all(&d);
    fs::create_dir_all(&d).unwrap();
    d
}

/// Removes read-only flags below `d` so a test dir can be deleted.
fn clear_ro(d: &Path) {
    let Ok(rd) = fs::read_dir(d) else { return };
    for e in rd.flatten() {
        let p = e.path();
        if p.is_dir() {
            clear_ro(&p);
        } else if let Ok(m) = fs::metadata(&p) {
            let mut perm = m.permissions();
            #[allow(clippy::permissions_set_readonly_false)]
            perm.set_readonly(false);
            let _ = fs::set_permissions(&p, perm);
        }
    }
}

fn put(dir: &Path, rel: &str, bytes: &[u8]) {
    let p = dir.join(rel);
    fs::create_dir_all(p.parent().unwrap()).unwrap();
    fs::write(p, bytes).unwrap();
}

fn make_zip(path: &Path, entries: &[(&str, &[u8])]) {
    let mut w = zip::ZipWriter::new(fs::File::create(path).unwrap());
    let opt = SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
    for (name, data) in entries {
        if name.ends_with('/') {
            w.add_directory(*name, opt).unwrap();
        } else {
            w.start_file(*name, opt).unwrap();
            w.write_all(data).unwrap();
        }
    }
    w.finish().unwrap();
}

fn open(path: &Path) -> ZipArchive<std::io::BufReader<fs::File>> {
    ZipArchive::new(std::io::BufReader::new(fs::File::open(path).unwrap())).unwrap()
}

/// Every file below `dir` (relative, `/`) with its bytes.
fn tree(dir: &Path) -> BTreeMap<String, Vec<u8>> {
    fn walk(base: &Path, d: &Path, out: &mut BTreeMap<String, Vec<u8>>) {
        for e in fs::read_dir(d).unwrap().flatten() {
            let p = e.path();
            if p.is_dir() {
                walk(base, &p, out);
            } else {
                let rel = p.strip_prefix(base).unwrap().to_string_lossy().replace('\\', "/");
                out.insert(rel, fs::read(&p).unwrap());
            }
        }
    }
    let mut out = BTreeMap::new();
    walk(dir, dir, &mut out);
    out
}

/// Every folder below `dir` (relative, `/`).
fn dirs(dir: &Path) -> Vec<String> {
    fn walk(base: &Path, d: &Path, out: &mut Vec<String>) {
        for e in fs::read_dir(d).unwrap().flatten() {
            let p = e.path();
            if p.is_dir() {
                out.push(p.strip_prefix(base).unwrap().to_string_lossy().replace('\\', "/"));
                walk(base, &p, out);
            }
        }
    }
    let mut out = Vec::new();
    walk(dir, dir, &mut out);
    out.sort();
    out
}

/// A larp folder as a user has it.
fn fake_install(d: &Path) {
    put(d, "options.ini", b"user options");
    put(d, "controls.ini", b"user controls");
    put(d, "larp Launcher.exe", b"launcher v1");
    put(d, "data/7952987A/settings.ini", b"user settings");
    put(d, "bin/larp.exe", b"old larp");
    put(d, "bin/shader-replace/a.spv", b"old shader");
    put(d, "README.txt", b"old readme");
    put(d, "BUILD.txt", b"LARP v1.2.3 (FULL - Windows NVIDIA (main))\r\n");
    put(d, "BUILD-LOCAL.txt", b"Gebaut aus git: 122f313 Merge branch 'fix'\r\n");
}

fn no_ui(_: &str) {}

/// The test hooks are thread-local, so each test sets its own and resets on drop.
struct Hooks;
impl Hooks {
    fn new() -> Hooks {
        Hooks::reset();
        Hooks
    }
    fn reset() {
        hooks::RUNNING.with(|c| c.set(false));
        hooks::FREE.with(|c| c.set(None));
        hooks::FAIL_AT_MOVE.with(|c| c.set(None));
        hooks::RUNNING_SEQ.with(|q| q.borrow_mut().clear());
        hooks::FAIL_BACKUP.with(|c| c.set(false));
        hooks::CRASH_AT_MOVE.with(|c| c.set(None));
        hooks::BEFORE_MOVE.with(|h| *h.borrow_mut() = None);
        hooks::FAIL_TRASH_RENAME.with(|c| c.set(false));
        hooks::FAIL_TRASH_DELETE.with(|c| c.set(false));
        hooks::FAIL_ABANDON_AT.with(|c| c.set(None));
        hooks::FAIL_BRING_BACK.with(|c| c.set(0));
        hooks::FRESH_STEP.with(|h| *h.borrow_mut() = None);
        hooks::CRASH_FRESH.with(|c| c.set(false));
    }
}
impl Drop for Hooks {
    fn drop(&mut self) {
        Hooks::reset();
    }
}

#[test]
fn zip_root_detects_top_folder() {
    let d = tmp("root");
    let z = d.join("a.zip");
    make_zip(&z, &[("Larp/", b""), ("Larp/bin/larp.exe", b"x"), ("Larp/README.txt", b"r")]);
    assert_eq!(zip_root("en", &mut open(&z)).unwrap(), "Larp/");
    // UPDATE zip without larp.exe: the folder holding bin/
    make_zip(&z, &[("CNF-Larp-v1.2.4/bin/shader-replace/a.spv", b"x"), ("CNF-Larp-v1.2.4/BUILD.txt", b"b")]);
    assert_eq!(zip_root("en", &mut open(&z)).unwrap(), "CNF-Larp-v1.2.4/");
    // no top folder at all
    make_zip(&z, &[("bin/larp.exe", b"x"), ("README.txt", b"r")]);
    assert_eq!(zip_root("en", &mut open(&z)).unwrap(), "");
    // larp.exe decides over a second folder with bin/
    make_zip(&z, &[("A/bin/larp.exe", b"x"), ("A/x/bin/y", b"y")]);
    assert_eq!(zip_root("en", &mut open(&z)).unwrap(), "A/");
    // two roots
    make_zip(&z, &[("A/bin/larp.exe", b"x"), ("B/bin/larp.exe", b"y")]);
    assert!(zip_root("en", &mut open(&z)).is_err());
    make_zip(&z, &[("A/bin/a", b"x"), ("B/bin/b", b"y")]);
    assert!(zip_root("en", &mut open(&z)).is_err());
    // a loose note beside the folder (larp's UPDATE zips)
    make_zip(&z, &[("INSTALL-UPDATE.txt", b"n"), ("Larp/bin/larp.exe", b"x"), ("Larp/BUILD.txt", b"b")]);
    assert_eq!(zip_root("en", &mut open(&z)).unwrap(), "Larp/");
    assert!(strip_root("INSTALL-UPDATE.txt", "Larp/").is_none());
    // a file in another folder
    make_zip(&z, &[("A/bin/larp.exe", b"x"), ("B/readme.txt", b"y")]);
    assert!(zip_root("en", &mut open(&z)).is_err());
    // no bin/ anywhere
    make_zip(&z, &[("A/readme.txt", b"y")]);
    assert_eq!(zip_root("en", &mut open(&z)), Err(tr("en", "err.zip_layout").to_string()));
    let _ = fs::remove_dir_all(&d);
}

#[test]
fn unsafe_entries_rejected() {
    let _h = Hooks::new();
    let d = tmp("slip");
    let inst = d.join("larp");
    fake_install(&inst);
    let before = tree(&inst);
    let z = d.join("a.zip");
    for bad in [
        "../evil.txt",
        "Larp/../../evil.txt",
        "Larp/bin/../../evil.txt",
        "/abs.txt",
        "C:/evil.txt",
        "Larp/bin/a:b",
        "Larp/options.ini.",
        "Larp/OPTION~1.INI",
        "Larp/bin/nul.txt",
        "Larp/bin\\x.txt",
        "Larp//x.txt",
        "Larp/bin/COM¹.txt",
        "Larp/bin/lpt³",
        "Larp/bin/NUL .txt",
        "Larp/bin/com0",
    ] {
        make_zip(&z, &[("Larp/bin/larp.exe", b"new"), (bad, b"evil")]);
        let e = install_zip("en", &inst, &z, true, &no_ui).unwrap_err();
        assert!(e.contains("Unsafe") || e.contains("unsafe"), "{bad}: {e}");
        assert_eq!(tree(&inst), before, "{bad}");
    }
    assert!(!d.join("evil.txt").exists());
    // a symlink entry
    {
        let mut w = zip::ZipWriter::new(fs::File::create(&z).unwrap());
        let opt = SimpleFileOptions::default();
        w.start_file("Larp/bin/larp.exe", opt).unwrap();
        w.write_all(b"new").unwrap();
        w.add_symlink("Larp/bin/link", "C:/Windows", opt).unwrap();
        w.finish().unwrap();
    }
    assert!(install_zip("en", &inst, &z, true, &no_ui).is_err());
    assert_eq!(tree(&inst), before);
    assert!(!inst.join(STAGING).exists());
    let _ = fs::remove_dir_all(&d);
}

/// The versioned saves are in folders named `<name>~<16 hex digits>`; they are no short names.
#[test]
fn save_folders_are_safe_paths_and_short_names_are_not() {
    assert!(safe_rel("data/0A1B2C3D/saves/0009000000000001/cfg/slot~0123456789abcdef/v1/0"));
    assert!(safe_rel("data/a~0123456789abcdef"));
    for bad in ["OPTION~1.INI", "a~1", "x/LMB~2.TOM", "ABCDEF~1"] {
        assert!(!safe_rel(bad), "{bad}");
    }
}

#[test]
fn protected_paths_rules() {
    let p = |s: &str, full: bool, exists: bool| is_protected(Path::new(s), full, exists, "My-Launcher.exe");
    for s in [
        "options.ini",
        "OPTIONS.INI",
        "controls.ini",
        "launcher-options.ini",
        "game-dir.txt",
        "launcher.json",
        "BUILD-LOCAL.txt",
        "bin/update-from-git.ps1",
        "bin\\Update-From-Git.ps1",
        "Update-larp.cmd",
        "larp Launcher.exe",
        "larp Launcher (1).exe",
        "LARP LAUNCHER-v2.exe",
        "my-launcher.exe",
        "launcher-v1-backup/x.exe",
        "bin/previous/manifest.json",
        "bin/previous",
        "bin/previous.new/manifest.json",
        "bin/Previous.Old/files/x",
        "bin/previous.abandoned-1765000000/previous/manifest.json",
        "bin/previous.trash-1765000000/files/bin/larp.exe",
        "bin/release-1.2.3/larp.exe",
        "bin\\Release-x\\a\\b",
        ".larp-launcher-staging/x",
        "../x",
        "",
    ] {
        assert!(p(s, true, false), "{s} full/missing");
        assert!(p(s, false, true), "{s} update/exists");
    }
    for s in ["data/x.ini", "cache/a/b", "mods/m.pak", "mfg/winmm.dll", "logs/l.txt", "Data\\X.ini"] {
        assert!(p(s, true, true), "{s}");
        assert!(p(s, false, false), "{s}");
        assert!(p(s, false, true), "{s}");
        assert!(!p(s, true, false), "{s}: FULL may add a missing file");
    }
    for s in ["bin/larp.exe", "README.txt", "BUILD.txt", "bin/shader-replace/a.spv", "sub/options.ini", "larp Launcher.txt"] {
        assert!(!p(s, false, true), "{s}");
    }
}

#[test]
fn protected_paths_never_overwritten() {
    let _h = Hooks::new();
    for full in [false, true] {
        let d = tmp(&format!("prot-{full}"));
        let inst = d.join("larp");
        fake_install(&inst);
        let z = d.join("a.zip");
        make_zip(
            &z,
            &[
                ("Larp/options.ini", b"zip"),
                ("Larp/controls.ini", b"zip"),
                ("Larp/larp Launcher.exe", b"zip"),
                ("Larp/BUILD-LOCAL.txt", b"zip"),
                ("Larp/data/7952987A/settings.ini", b"zip"),
                ("Larp/bin/larp.exe", b"new larp"),
                ("Larp/README.txt", b"new readme"),
            ],
        );
        let m = install_zip("en", &inst, &z, full, &no_ui).unwrap();
        let t = tree(&inst);
        assert_eq!(t["options.ini"], b"user options");
        assert_eq!(t["controls.ini"], b"user controls");
        assert_eq!(t["larp Launcher.exe"], b"launcher v1");
        assert_eq!(t["data/7952987A/settings.ini"], b"user settings");
        assert_eq!(t["BUILD-LOCAL.txt"], b"Gebaut aus git: 122f313 Merge branch 'fix'\r\n");
        assert_eq!(t["bin/larp.exe"], b"new larp");
        assert_eq!(t["README.txt"], b"new readme");
        assert_eq!(m.replaced, vec!["bin/larp.exe".to_string(), "README.txt".to_string()]);
        assert!(m.added.is_empty());
        assert_eq!(m.build_files, vec!["BUILD.txt".to_string(), "BUILD-LOCAL.txt".to_string()]);
        assert!(!inst.join(STAGING).exists());
        assert!(has_previous(&inst));
        let _ = fs::remove_dir_all(&d);
    }
}

#[test]
fn full_writes_missing_data_files_only() {
    let _h = Hooks::new();
    let d = tmp("datafull");
    let inst = d.join("larp");
    fake_install(&inst);
    let z = d.join("a.zip");
    make_zip(&z, &[("Larp/bin/larp.exe", b"new"), ("Larp/data/x.ini", b"default x")]);
    // UPDATE never writes into data\
    install_zip("en", &inst, &z, false, &no_ui).unwrap();
    assert!(!inst.join("data/x.ini").exists());
    // FULL adds it when missing ...
    let m = install_zip("en", &inst, &z, true, &no_ui).unwrap();
    assert_eq!(fs::read(inst.join("data/x.ini")).unwrap(), b"default x");
    assert_eq!(m.added, vec!["data/x.ini".to_string()]);
    // ... and keeps the user's file when it exists
    fs::write(inst.join("data/x.ini"), b"user x").unwrap();
    install_zip("en", &inst, &z, true, &no_ui).unwrap();
    assert_eq!(fs::read(inst.join("data/x.ini")).unwrap(), b"user x");
    let _ = fs::remove_dir_all(&d);
}

#[test]
fn failed_extract_restores_everything() {
    let _h = Hooks::new();
    for (fail_at, with_previous) in [(0, false), (1, false), (3, false), (0, true), (3, true)] {
        let d = tmp(&format!("fail-{fail_at}-{with_previous}"));
        let inst = d.join("larp");
        fake_install(&inst);
        hooks::FAIL_AT_MOVE.with(|c| c.set(None));
        if with_previous {
            // an older backup from an earlier install must come through unchanged
            let z0 = d.join("first.zip");
            make_zip(&z0, &[("Larp/bin/larp.exe", b"first larp"), ("Larp/first.txt", b"f")]);
            install_zip("en", &inst, &z0, true, &no_ui).unwrap();
            assert!(has_previous(&inst));
        }
        let before = tree(&inst);
        let before_dirs = dirs(&inst);
        let z = d.join("a.zip");
        make_zip(
            &z,
            &[
                ("Larp/bin/larp.exe", b"new larp"),
                ("Larp/README.txt", b"new readme"),
                ("Larp/new/deep/added.txt", b"added"),
                ("Larp/bin/new.dll", b"dll"),
                ("Larp/BUILD.txt", b"LARP v1.2.4\r\n"),
            ],
        );
        hooks::FAIL_AT_MOVE.with(|c| c.set(Some(fail_at)));
        let lines = std::cell::RefCell::new(Vec::new());
        let e = install_zip("en", &inst, &z, true, &|l: &str| lines.borrow_mut().push(l.to_string())).unwrap_err();
        assert!(e.contains("injected"), "{e}");
        assert_eq!(tree(&inst), before, "fail at {fail_at}");
        assert_eq!(dirs(&inst), before_dirs, "fail at {fail_at}");
        assert!(!inst.join(STAGING).exists());
        assert_eq!(has_previous(&inst), with_previous);
        assert!(!inst.join("bin/previous.new").exists() && !inst.join("bin/previous.old").exists());
        assert!(lines.borrow().iter().any(|l| l == tr("en", "msg.install_restoring")));
        let _ = fs::remove_dir_all(&d);
    }
}

#[test]
fn read_only_target_restores_everything() {
    let _h = Hooks::new();
    let d = tmp("readonly");
    let inst = d.join("larp");
    fake_install(&inst);
    let ro = inst.join("README.txt");
    let mut perm = fs::metadata(&ro).unwrap().permissions();
    perm.set_readonly(true);
    fs::set_permissions(&ro, perm).unwrap();
    let before = tree(&inst);
    let z = d.join("a.zip");
    make_zip(&z, &[("Larp/bin/larp.exe", b"new larp"), ("Larp/new.txt", b"n"), ("Larp/README.txt", b"new readme")]);
    let r = install_zip("en", &inst, &z, true, &no_ui);
    if cfg!(windows) {
        assert!(r.is_err());
        assert_eq!(tree(&inst), before);
        assert!(!inst.join(STAGING).exists());
    }
    clear_ro(&d);
    let _ = fs::remove_dir_all(&d);
}

#[test]
fn restore_after_success() {
    let _h = Hooks::new();
    let d = tmp("restore");
    let inst = d.join("larp");
    fake_install(&inst);
    let before = tree(&inst);
    let before_dirs = dirs(&inst);
    let z = d.join("a.zip");
    make_zip(
        &z,
        &[
            ("CNF-Larp-v1.2.4/bin/larp.exe", b"new larp"),
            ("CNF-Larp-v1.2.4/bin/shader-replace/a.spv", b"new shader"),
            ("CNF-Larp-v1.2.4/bin/shader-replace/sub/b.spv", b"added shader"),
            ("CNF-Larp-v1.2.4/BUILD.txt", b"LARP v1.2.4\r\n"),
        ],
    );
    install_zip("en", &inst, &z, false, &no_ui).unwrap();
    let rel = Release {
        tag: "v1.2.4".into(),
        name: "v1.2.4".into(),
        prerelease: false,
        published: String::new(),
        notes: String::new(),
        full: None,
        update: None,
        line: crate::source::Line::Nvidia,
        cache_impact: None,
    };
    finish_release_install(&inst, &rel).unwrap();
    assert!(!inst.join("BUILD-LOCAL.txt").exists());
    assert_eq!(fs::read(inst.join("BUILD.txt")).unwrap(), b"LARP v1.2.4\r\n");
    assert_eq!(fs::read(inst.join("bin/shader-replace/sub/b.spv")).unwrap(), b"added shader");
    restore("en", &inst).unwrap();
    assert_eq!(tree(&inst), before);
    assert_eq!(dirs(&inst), before_dirs);
    assert!(!has_previous(&inst));
    assert_eq!(restore("en", &inst), Err(tr("en", "err.nothing_to_restore").to_string()));
    let _ = fs::remove_dir_all(&d);
}

#[test]
fn restore_deletes_build_local_not_in_backup() {
    let _h = Hooks::new();
    let d = tmp("buildlocal");
    let inst = d.join("larp");
    put(&inst, "bin/larp.exe", b"release larp");
    put(&inst, "BUILD.txt", b"LARP v1.2.4\r\n");
    // Task 4's build copy: larp.exe replaced, a shader added, BUILD-LOCAL.txt written
    let m = backup_files("en", &inst, &["bin\\larp.exe", "BUILD-LOCAL.txt"], &["bin/shader-replace/new.spv"]).unwrap();
    assert_eq!(m.replaced, vec!["bin/larp.exe".to_string()]);
    assert_eq!(m.added, vec!["bin/shader-replace/new.spv".to_string()]);
    assert_eq!(m.build_files, vec!["BUILD.txt".to_string()]);
    put(&inst, "bin/larp.exe", b"built larp");
    put(&inst, "bin/shader-replace/new.spv", b"s");
    put(&inst, "BUILD-LOCAL.txt", b"Gebaut aus git: abc1234 x\r\n");
    assert!(has_previous(&inst));
    restore("en", &inst).unwrap();
    let t = tree(&inst);
    assert_eq!(t.len(), 2, "{:?}", t.keys());
    assert_eq!(t["bin/larp.exe"], b"release larp");
    assert!(!inst.join("bin/shader-replace").exists());
    let _ = fs::remove_dir_all(&d);
}

#[test]
fn finish_release_install_removes_stale_build_local() {
    let d = tmp("finish");
    let rel = Release {
        tag: "v1.2.4".into(),
        name: String::new(),
        prerelease: false,
        published: String::new(),
        notes: String::new(),
        full: None,
        update: None,
        line: crate::source::Line::Nvidia,
        cache_impact: None,
    };
    put(&d, "BUILD-LOCAL.txt", b"stale");
    finish_release_install(&d, &rel).unwrap();
    assert!(!d.join("BUILD-LOCAL.txt").exists());
    // nothing to remove is fine
    finish_release_install(&d, &rel).unwrap();
    let _ = fs::remove_dir_all(&d);
}

#[test]
fn bad_checksum_writes_nothing() {
    let d = tmp("checksum");
    let inst = d.join("larp");
    fake_install(&inst);
    let before = tree(&inst);
    let dl = d.join("dl");
    fs::create_dir_all(&dl).unwrap();
    let f = dl.join("larp.zip");
    let data = b"hello zip";
    let good = "e1e3c4c53d4ad5bf4d0fa38d1f89b1e5e1b6d0e3b8f70d1c4c18ebd0d1f6f1a6";
    let real: String = Sha256::digest(data).iter().map(|b| format!("{b:02x}")).collect();
    assert_ne!(good, real);
    // right size, wrong hash
    fs::write(&f, data).unwrap();
    assert_eq!(verify_file("en", &f, data.len() as u64, Some(good)), Err(tr("en", "err.checksum").to_string()));
    assert!(!f.exists());
    // wrong size, no hash
    fs::write(&f, data).unwrap();
    assert!(verify_file("en", &f, data.len() as u64 + 1, None).is_err());
    assert!(!f.exists());
    // right size and hash (upper case accepted)
    fs::write(&f, data).unwrap();
    verify_file("en", &f, data.len() as u64, Some(&real.to_uppercase())).unwrap();
    verify_file("en", &f, data.len() as u64, None).unwrap();
    assert!(f.exists());
    assert_eq!(tree(&inst), before);
    let _ = fs::remove_dir_all(&d);
}

#[test]
fn refuses_while_running() {
    let _h = Hooks::new();
    let d = tmp("running");
    let inst = d.join("larp");
    fake_install(&inst);
    let before = tree(&inst);
    let z = d.join("a.zip");
    make_zip(&z, &[("Larp/bin/larp.exe", b"new"), ("Larp/added.txt", b"a")]);
    hooks::RUNNING.with(|c| c.set(true));
    assert_eq!(install_zip("en", &inst, &z, true, &no_ui), Err(tr("en", "err.running").to_string()));
    assert_eq!(tree(&inst), before);
    assert!(!inst.join(STAGING).exists());
    assert!(!inst.join("bin/previous").exists());
    // restore is refused too
    install_zip_ok_then_running_restore(&d);
    let _ = fs::remove_dir_all(&d);
}

fn install_zip_ok_then_running_restore(d: &Path) {
    let inst = d.join("larp2");
    fake_install(&inst);
    let z = d.join("b.zip");
    make_zip(&z, &[("Larp/bin/larp.exe", b"new")]);
    hooks::RUNNING.with(|c| c.set(false));
    install_zip("en", &inst, &z, true, &no_ui).unwrap();
    hooks::RUNNING.with(|c| c.set(true));
    assert_eq!(restore("en", &inst), Err(tr("en", "err.running").to_string()));
    assert_eq!(fs::read(inst.join("bin/larp.exe")).unwrap(), b"new");
    assert!(has_previous(&inst));
}

#[test]
fn refuses_without_disk_space() {
    let _h = Hooks::new();
    let d = tmp("space");
    let inst = d.join("larp");
    fake_install(&inst);
    let before = tree(&inst);
    let z = d.join("a.zip");
    make_zip(&z, &[("Larp/bin/larp.exe", b"new"), ("Larp/added.txt", b"a")]);
    hooks::FREE.with(|c| c.set(Some(1000)));
    let e = install_zip("en", &inst, &z, true, &no_ui).unwrap_err();
    assert!(e.contains("space"), "{e}");
    assert_eq!(tree(&inst), before);
    assert!(!inst.join(STAGING).exists());
    // the real free space of the temp drive is enough for a tiny zip
    hooks::FREE.with(|c| c.set(None));
    install_zip("en", &inst, &z, true, &no_ui).unwrap();
    let _ = fs::remove_dir_all(&d);
}

#[test]
fn leftover_staging_is_replaced_and_cleaned() {
    let _h = Hooks::new();
    let d = tmp("leftover");
    let inst = d.join("larp");
    fake_install(&inst);
    put(&inst, ".larp-launcher-staging/bin/larp.exe", b"stale staged");
    let z = d.join("a.zip");
    make_zip(&z, &[("Larp/bin/larp.exe", b"new")]);
    install_zip("en", &inst, &z, true, &no_ui).unwrap();
    assert_eq!(fs::read(inst.join("bin/larp.exe")).unwrap(), b"new");
    assert!(!inst.join(STAGING).exists());
    // a broken zip leaves nothing behind either
    fs::write(&z, b"not a zip").unwrap();
    assert!(install_zip("en", &inst, &z, true, &no_ui).is_err());
    assert!(!inst.join(STAGING).exists());
    let _ = fs::remove_dir_all(&d);
}

#[test]
fn folder_in_the_way_changes_nothing() {
    let _h = Hooks::new();
    let d = tmp("dirclash");
    let inst = d.join("larp");
    fake_install(&inst);
    put(&inst, "README.txt.d/x", b"x");
    fs::remove_file(inst.join("README.txt")).unwrap();
    fs::create_dir_all(inst.join("README.txt")).unwrap();
    let before = tree(&inst);
    let z = d.join("a.zip");
    make_zip(&z, &[("Larp/bin/larp.exe", b"new"), ("Larp/README.txt", b"r")]);
    assert!(install_zip("en", &inst, &z, true, &no_ui).is_err());
    assert_eq!(tree(&inst), before);
    let _ = fs::remove_dir_all(&d);
}

#[test]
fn download_hosts() {
    assert_eq!(https_host("https://github.com/larpcity/larp/releases/download/v1/a.zip").as_deref(), Some("github.com"));
    assert_eq!(https_host("https://GitHub.com:443/x").as_deref(), Some("github.com"));
    for bad in [
        "http://github.com/x",
        "https://github.com:8443/x",
        "https://user@github.com/x",
        "https://github.com\\@evil.com/x",
        "https://evil.com#@github.com/x",
        "https:///x",
        "https://git hub.com/x",
        "ftp://github.com/x",
    ] {
        assert!(https_host(bad).is_none() || https_host(bad).as_deref() != Some("github.com"), "{bad}");
    }
    assert_eq!(https_host("https://evil.com#@github.com/x").as_deref(), Some("evil.com"));
    let from = "https://github.com/larpcity/larp/releases/download/v1/a.zip";
    let s3 = "https://release-assets.githubusercontent.com/github-production-release-asset/1?sig=x&y=z";
    let hub = crate::modhost::download_hosts("github.com");
    assert_eq!(next_hop(from, s3, &hub).unwrap(), s3);
    let objects = "https://objects.githubusercontent.com/a?b=c";
    assert_eq!(next_hop(from, objects, &hub).unwrap(), objects);
    assert_eq!(next_hop(from, "/larpcity/larp/x", &hub).unwrap(), "https://github.com/larpcity/larp/x");
    assert_eq!(next_hop(s3, "/y", &hub).unwrap(), "https://release-assets.githubusercontent.com/y");
    for bad in [
        "https://evil.com/a.zip",
        "http://objects.githubusercontent.com/a",
        "https://objects.githubusercontent.com.evil.com/a",
        "https://api.github.com/x",
        "//evil.com/x",
        "relative/x",
        "",
    ] {
        assert!(next_hop(from, bad, &hub).is_err(), "{bad}");
    }
}

#[test]
fn download_refuses_foreign_url_offline() {
    let d = tmp("dlhost");
    let dest = d.join("a.zip");
    let cancel = AtomicBool::new(false);
    for url in ["https://objects.githubusercontent.com/a.zip", "https://evil.com/a.zip", "http://github.com/a.zip"] {
        let asset = Asset { name: "a.zip".into(), url: url.into(), size: 3, sha256: None };
        let e = download("en", &asset, &dest, &|_, _| {}, &cancel).unwrap_err();
        assert!(e.contains("not allowed"), "{url}: {e}");
    }
    assert!(!dest.exists());
    assert!(!part_path(&dest).exists());
    let _ = fs::remove_dir_all(&d);
}

#[test]
fn each_host_downloads_only_from_itself() {
    let d = tmp("dlhosts");
    let dest = d.join("a.dll");
    let cancel = AtomicBool::new(true);
    let go = |host: &str, url: &str| {
        let asset = Asset { name: "a.dll".into(), url: url.into(), size: 0, sha256: None };
        download_from(host, "en", &asset, &dest, &|_, _| {}, &cancel).unwrap_err()
    };
    // allowed: it gets as far as the cancel
    let ok = crate::i18n::tr("en", "err.download_cancelled");
    assert_eq!(go("gitlab.com", "https://gitlab.com/-/project/1/uploads/x/a.dll"), ok);
    assert_eq!(go("codefloe.com", "https://codefloe.com/a/b/releases/download/v1/a.dll"), ok);
    assert_eq!(go("github.com", "https://github.com/a/b/releases/download/v1/a.dll"), ok);
    for (host, url) in [
        ("gitlab.com", "https://github.com/a/b/releases/download/v1/a.dll"),
        ("github.com", "https://gitlab.com/-/project/1/uploads/x/a.dll"),
        ("codefloe.com", "https://gitlab.com/-/project/1/uploads/x/a.dll"),
        ("gitlab.com", "http://gitlab.com/a.dll"),
        ("gitlab.com", "https://gitlab.com:8443/a.dll"),
        ("gitlab.com", "https://gitlab.com.evil.com/a.dll"),
        ("gitlab.com", "https://gitlab.com@evil.com/a.dll"),
        ("gitlab.com", "https://x.gitlab.io/a.dll"),
    ] {
        assert!(go(host, url).contains("not allowed"), "{url}");
    }
    let lab = crate::modhost::download_hosts("gitlab.com");
    let from = "https://gitlab.com/a/b/-/releases/v1/downloads/a.dll";
    assert!(next_hop(from, "/-/project/1/uploads/x/a.dll", &lab).is_ok());
    for bad in [
        "https://evil.com/a.dll",
        "http://gitlab.com/a.dll",
        "https://127.0.0.1/a",
        "https://objects.githubusercontent.com/a",
        "//evil.com/a",
    ] {
        assert!(next_hop(from, bad, &lab).is_err(), "{bad}");
    }
    let _ = fs::remove_dir_all(&d);
}

#[test]
fn a_size_the_list_does_not_name_comes_from_the_server() {
    assert_eq!(expected_size("github.com", 5, Some("9")), Ok(5));
    assert_eq!(expected_size("github.com", 0, Some("9")), Ok(0), "GitHub names sizes: 0 is an empty file");
    assert_eq!(expected_size("codefloe.com", 5, Some("9")), Ok(5));
    assert_eq!(expected_size("gitlab.com", 0, Some("13839360")), Ok(13839360));
    assert_eq!(expected_size("gitlab.com", 0, Some("536870912")), Ok(MAX_ELSEWHERE));
    for bad in [None, Some(""), Some("0"), Some("-1"), Some("x"), Some("536870913")] {
        assert!(expected_size("gitlab.com", 0, bad).is_err(), "{bad:?}");
    }
    assert!(expected_size("codefloe.com", u64::MAX, None).is_err());
}

#[test]
fn download_cancelled_before_start() {
    let d = tmp("dlcancel");
    let dest = d.join("a.zip");
    let cancel = AtomicBool::new(true);
    let asset = Asset { name: "a.zip".into(), url: "https://github.com/o/r/releases/download/v1/a.zip".into(), size: 3, sha256: None };
    assert_eq!(download("en", &asset, &dest, &|_, _| {}, &cancel), Err(tr("en", "err.download_cancelled").to_string()));
    assert!(!dest.exists());
    let _ = fs::remove_dir_all(&d);
}

#[test]
fn manifest_with_unsafe_paths_is_ignored() {
    let _h = Hooks::new();
    let d = tmp("badmanifest");
    let inst = d.join("larp");
    fake_install(&inst);
    put(&d, "outside.txt", b"keep");
    let m =
        Manifest { replaced: vec![], added: vec!["../outside.txt".into()], build_files: vec![], added_dirs: vec![], commit_warning: None };
    put(&inst, "bin/previous/manifest.json", serde_json::to_string(&m).unwrap().as_bytes());
    assert!(!has_previous(&inst));
    assert!(restore("en", &inst).is_err());
    assert_eq!(fs::read(d.join("outside.txt")).unwrap(), b"keep");
    let _ = fs::remove_dir_all(&d);
}

#[test]
fn sizes_read_well() {
    assert_eq!(fmt_size(500 * 1024 * 1024), "500 MB");
    assert_eq!(fmt_size(3 * 1024 * 1024 * 1024 / 2), "1.5 GB");
}

// ---------------------------------------------------------------- fix round 1

#[test]
fn restore_keeps_user_data_added_by_full() {
    let _h = Hooks::new();
    let d = tmp("keepdata");
    let inst = d.join("larp");
    fake_install(&inst);
    let z = d.join("a.zip");
    make_zip(&z, &[("Larp/bin/larp.exe", b"new"), ("Larp/data/x.ini", b"default x"), ("Larp/logs/new/l.txt", b"l")]);
    let m = install_zip("en", &inst, &z, true, &no_ui).unwrap();
    assert!(m.added.contains(&"data/x.ini".to_string()));
    // the user plays and the game writes into the file
    fs::write(inst.join("data/x.ini"), b"user x").unwrap();
    restore("en", &inst).unwrap();
    assert_eq!(fs::read(inst.join("data/x.ini")).unwrap(), b"user x");
    // an unchanged default file is left too (harmless), and so is its folder
    assert!(inst.join("logs/new/l.txt").exists());
    assert_eq!(fs::read(inst.join("bin/larp.exe")).unwrap(), b"old larp");
    let _ = fs::remove_dir_all(&d);
}

#[test]
fn tampered_manifest_cannot_touch_protected_files() {
    let _h = Hooks::new();
    let d = tmp("tamper");
    let inst = d.join("larp");
    fake_install(&inst);
    // a manifest that would put an old options.ini back is not accepted
    let m = Manifest { replaced: vec!["options.ini".into()], ..Manifest::default() };
    put(&inst, "bin/previous/files/options.ini", b"evil");
    put(&inst, "bin/previous/manifest.json", serde_json::to_string(&m).unwrap().as_bytes());
    assert!(!has_previous(&inst));
    assert!(restore("en", &inst).is_err());
    assert_eq!(fs::read(inst.join("options.ini")).unwrap(), b"user options");
    // one that lists it as added does not get it deleted
    let m =
        Manifest { added: vec!["options.ini".into(), "controls.ini".into(), "data/7952987A/settings.ini".into()], ..Manifest::default() };
    put(&inst, "bin/previous/manifest.json", serde_json::to_string(&m).unwrap().as_bytes());
    restore("en", &inst).unwrap();
    assert_eq!(fs::read(inst.join("options.ini")).unwrap(), b"user options");
    assert_eq!(fs::read(inst.join("controls.ini")).unwrap(), b"user controls");
    assert_eq!(fs::read(inst.join("data/7952987A/settings.ini")).unwrap(), b"user settings");
    // backup_files refuses to back up a protected file
    assert!(backup_files("en", &inst, &["options.ini"], &[]).is_err());
    let _ = fs::remove_dir_all(&d);
}

#[test]
fn foreign_file_appearing_before_its_move_survives() {
    let _h = Hooks::new();
    let d = tmp("foreign");
    let inst = d.join("larp");
    fake_install(&inst);
    let z = d.join("a.zip");
    make_zip(&z, &[("Larp/bin/larp.exe", b"new"), ("Larp/added.txt", b"from zip"), ("Larp/later.txt", b"later")]);
    let target = inst.join("added.txt");
    let t2 = target.clone();
    let later = inst.join("later.txt");
    let l2 = later.clone();
    hooks::BEFORE_MOVE.with(|h| {
        *h.borrow_mut() = Some(Box::new(move |i| {
            if i == 1 {
                // someone else writes both files after the plan was made
                fs::write(&t2, b"foreign").unwrap();
                fs::write(&l2, b"foreign later").unwrap();
            }
        }))
    });
    let e = install_zip("en", &inst, &z, true, &no_ui).unwrap_err();
    assert!(e.contains("cannot be replaced"), "{e}");
    assert_eq!(fs::read(&target).unwrap(), b"foreign");
    assert_eq!(fs::read(&later).unwrap(), b"foreign later");
    assert_eq!(fs::read(inst.join("bin/larp.exe")).unwrap(), b"old larp");
    assert!(!has_previous(&inst));
    let _ = fs::remove_dir_all(&d);
}

#[test]
fn previous_survives_a_backup_failure() {
    let _h = Hooks::new();
    let d = tmp("prevsurvive");
    let inst = d.join("larp");
    fake_install(&inst);
    let z = d.join("a.zip");
    make_zip(&z, &[("Larp/bin/larp.exe", b"v2"), ("Larp/README.txt", b"r2")]);
    install_zip("en", &inst, &z, true, &no_ui).unwrap();
    let before = tree(&inst);
    assert!(before.contains_key("bin/previous/files/bin/larp.exe"));
    make_zip(&z, &[("Larp/bin/larp.exe", b"v3"), ("Larp/README.txt", b"r3")]);
    hooks::FAIL_BACKUP.with(|c| c.set(true));
    assert!(install_zip("en", &inst, &z, true, &no_ui).unwrap_err().contains("injected"));
    assert!(backup_files("en", &inst, &["bin/larp.exe"], &[]).is_err());
    assert_eq!(tree(&inst), before);
    assert!(!inst.join("bin/previous.new").exists());
    assert!(!inst.join(STAGING).exists());
    let _ = fs::remove_dir_all(&d);
}

#[test]
fn failed_restore_blocks_installs_until_restored() {
    let _h = Hooks::new();
    let d = tmp("pending");
    let inst = d.join("larp");
    fake_install(&inst);
    let original = fs::read(inst.join("bin/larp.exe")).unwrap();
    let z = d.join("a.zip");
    make_zip(&z, &[("Larp/bin/larp.exe", b"new")]);
    install_zip("en", &inst, &z, true, &no_ui).unwrap();
    assert!(!restore_pending(&inst));
    // something is in the way of putting larp.exe back
    fs::remove_file(inst.join("bin/larp.exe")).unwrap();
    put(&inst, "bin/larp.exe/blocker", b"x");
    assert!(restore("en", &inst).is_err());
    assert!(restore_pending(&inst));
    assert!(has_previous(&inst));
    let refused = tr("en", "err.restore_pending").to_string();
    assert_eq!(install_zip("en", &inst, &z, true, &no_ui), Err(refused.clone()));
    assert_eq!(backup_files("en", &inst, &["README.txt"], &[]), Err(refused));
    assert!(has_previous(&inst), "the backup is still there");
    // the user clears the way and restores: done, marker gone
    fs::remove_dir_all(inst.join("bin/larp.exe")).unwrap();
    restore("en", &inst).unwrap();
    assert!(!restore_pending(&inst));
    assert!(!inst.join("bin/previous").exists());
    assert_eq!(fs::read(inst.join("bin/larp.exe")).unwrap(), original);
    install_zip("en", &inst, &z, true, &no_ui).unwrap();
    let _ = fs::remove_dir_all(&d);
}

#[test]
fn second_running_check_refuses() {
    let _h = Hooks::new();
    let d = tmp("running2");
    let inst = d.join("larp");
    fake_install(&inst);
    let before = tree(&inst);
    let z = d.join("a.zip");
    make_zip(&z, &[("Larp/bin/larp.exe", b"new"), ("Larp/added.txt", b"a")]);
    // not running at the start, started while the zip was extracted
    hooks::RUNNING_SEQ.with(|q| *q.borrow_mut() = vec![false, true]);
    assert_eq!(install_zip("en", &inst, &z, true, &no_ui), Err(tr("en", "err.running").to_string()));
    assert!(hooks::RUNNING_SEQ.with(|q| q.borrow().is_empty()), "both checks ran");
    assert_eq!(tree(&inst), before);
    assert!(!inst.join("bin/previous").exists());
    assert!(!inst.join(STAGING).exists());
    let _ = fs::remove_dir_all(&d);
}

#[cfg(windows)]
#[test]
fn linked_parent_folder_refused() {
    let _h = Hooks::new();
    let d = tmp("junction");
    let inst = d.join("larp");
    fake_install(&inst);
    let outside = d.join("outside");
    fs::create_dir_all(&outside).unwrap();
    let ok = std::process::Command::new("cmd")
        .args(["/C", "mklink", "/J"])
        .arg(inst.join("linked"))
        .arg(&outside)
        .stdout(std::process::Stdio::null())
        .status()
        .map(|s| s.success())
        .unwrap_or(false);
    if !ok {
        eprintln!("mklink /J not available, skipped");
        return;
    }
    let z = d.join("a.zip");
    make_zip(&z, &[("Larp/bin/larp.exe", b"new"), ("Larp/linked/x.txt", b"escaped")]);
    let e = install_zip("en", &inst, &z, true, &no_ui).unwrap_err();
    assert_eq!(e, linked_err("en", "linked"));
    assert!(e.contains("linked") && e.contains("is a link"), "{e}");
    assert!(fs::read_dir(&outside).unwrap().next().is_none(), "nothing written through the junction");
    assert_eq!(fs::read(inst.join("bin/larp.exe")).unwrap(), b"old larp");
    assert!(backup_files("en", &inst, &[], &["linked/y.txt"]).is_err());
    let _ = fs::remove_dir(inst.join("linked")); // removes the junction only
    let _ = fs::remove_dir_all(&d);
}

/// A junction at `link` to `target`; false when mklink is not available.
#[cfg(windows)]
fn junction(link: &Path, target: &Path) -> bool {
    std::process::Command::new("cmd")
        .args(["/C", "mklink", "/J"])
        .arg(link)
        .arg(target)
        .stdout(std::process::Stdio::null())
        .status()
        .map(|s| s.success())
        .unwrap_or(false)
}

#[cfg(windows)]
#[test]
fn full_install_skips_linked_data_folders() {
    let _h = Hooks::new();
    let d = tmp("datajunction");
    let inst = d.join("larp");
    fake_install(&inst);
    // the shader cache moved to another drive with `mklink /J cache D:\...`
    let outside = d.join("outside-cache");
    fs::create_dir_all(&outside).unwrap();
    if !junction(&inst.join("cache"), &outside) {
        eprintln!("mklink /J not available, skipped");
        return;
    }
    let z = d.join("a.zip");
    make_zip(
        &z,
        &[
            ("Larp/bin/larp.exe", b"new"),
            ("Larp/cache/shaders/x.bin", b"default cache"),
            ("Larp/cache/y.bin", b"default cache 2"),
            ("Larp/data/x.ini", b"default x"),
        ],
    );
    let lines = std::cell::RefCell::new(Vec::<String>::new());
    let m = install_zip("en", &inst, &z, true, &|l| lines.borrow_mut().push(l.to_string())).unwrap();
    // installed, except the linked folder's files
    assert_eq!(fs::read(inst.join("bin/larp.exe")).unwrap(), b"new");
    assert_eq!(fs::read(inst.join("data/x.ini")).unwrap(), b"default x");
    assert!(fs::read_dir(&outside).unwrap().next().is_none(), "nothing written through the junction");
    assert!(!m.added.iter().any(|a| a.starts_with("cache/")), "{m:?}");
    // one translated note, naming the folder
    let notes: Vec<_> = lines.borrow().iter().filter(|l| l.contains("is a link")).cloned().collect();
    assert_eq!(notes, vec![crate::i18n::trf("en", "msg.install_skip_linked", &[("folder", "cache")])]);
    assert!(notes[0].contains("cache"));
    // a restore leaves the junction alone too
    restore("en", &inst).unwrap();
    assert_eq!(fs::read(inst.join("bin/larp.exe")).unwrap(), b"old larp");
    assert!(fs::read_dir(&outside).unwrap().next().is_none());
    // any other linked folder still refuses the whole install
    let other = d.join("outside-tools");
    fs::create_dir_all(&other).unwrap();
    assert!(junction(&inst.join("tools"), &other));
    make_zip(&z, &[("Larp/bin/larp.exe", b"new"), ("Larp/tools/t.txt", b"t")]);
    assert_eq!(install_zip("en", &inst, &z, true, &no_ui).unwrap_err(), linked_err("en", "tools"));
    let _ = fs::remove_dir(inst.join("tools"));
    let _ = fs::remove_dir(inst.join("cache")); // removes the junctions only
    let _ = fs::remove_dir_all(&d);
}

// ---------------------------------------------------------------- fix round 2

/// The single `bin\previous.abandoned-*` folder.
fn abandoned(inst: &Path) -> PathBuf {
    let found: Vec<PathBuf> = fs::read_dir(inst.join("bin"))
        .unwrap()
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.file_name().unwrap().to_string_lossy().starts_with("previous.abandoned-"))
        .collect();
    assert_eq!(found.len(), 1, "{found:?}");
    found[0].clone()
}

#[test]
fn crash_mid_move_blocks_installs_until_restored() {
    let _h = Hooks::new();
    for drop_marker in [false, true] {
        let d = tmp(&format!("crash-{drop_marker}"));
        let inst = d.join("larp");
        fake_install(&inst);
        let z0 = d.join("first.zip");
        make_zip(&z0, &[("Larp/bin/larp.exe", b"first larp"), ("Larp/first.txt", b"f")]);
        install_zip("en", &inst, &z0, true, &no_ui).unwrap();
        let before = tree(&inst);
        let z = d.join("a.zip");
        make_zip(&z, &[("Larp/bin/larp.exe", b"new"), ("Larp/README.txt", b"new readme"), ("Larp/added.txt", b"a")]);
        // the process dies after the first move: no restore runs
        hooks::CRASH_AT_MOVE.with(|c| c.set(Some(1)));
        assert_eq!(install_zip("en", &inst, &z, true, &no_ui), Err("simulated crash".to_string()));
        hooks::CRASH_AT_MOVE.with(|c| c.set(None));
        assert_eq!(fs::read(inst.join("bin/larp.exe")).unwrap(), b"new", "half installed");
        if drop_marker {
            // crash between the swap and writing the marker: previous + previous.old still tell
            fs::remove_file(inst.join("bin/previous/RESTORE-PENDING")).unwrap();
        }
        assert!(restore_pending(&inst));
        let refused = tr("en", "err.restore_pending").to_string();
        assert_eq!(install_zip("en", &inst, &z, true, &no_ui), Err(refused.clone()));
        assert_eq!(backup_files("en", &inst, &["README.txt"], &[]), Err(refused));
        // the restore brings back the original tree, the older backup included
        restore("en", &inst).unwrap();
        assert_eq!(tree(&inst), before);
        assert!(!restore_pending(&inst));
        install_zip("en", &inst, &z, true, &no_ui).unwrap();
        assert!(!restore_pending(&inst));
        assert!(!inst.join("bin/previous.old").exists());
        assert!(!inst.join("bin/previous/RESTORE-PENDING").exists());
        let _ = fs::remove_dir_all(&d);
    }
}

#[test]
fn marker_without_manifest_is_not_pending() {
    let _h = Hooks::new();
    let d = tmp("straymarker");
    let inst = d.join("larp");
    fake_install(&inst);
    put(&inst, "bin/previous/RESTORE-PENDING", b"");
    put(&inst, "bin/previous/files/leftover.txt", b"left");
    assert!(!restore_pending(&inst));
    assert!(!has_previous(&inst));
    assert_eq!(restore("en", &inst), Err(tr("en", "err.nothing_to_restore").to_string()));
    let z = d.join("a.zip");
    make_zip(&z, &[("Larp/bin/larp.exe", b"new")]);
    install_zip("en", &inst, &z, true, &no_ui).unwrap();
    assert!(!restore_pending(&inst));
    assert!(has_previous(&inst));
    // the stray folder was set aside, not deleted
    let ab = abandoned(&inst);
    assert_eq!(fs::read(ab.join("previous/files/leftover.txt")).unwrap(), b"left");
    restore("en", &inst).unwrap();
    assert_eq!(fs::read(inst.join("bin/larp.exe")).unwrap(), b"old larp");
    let _ = fs::remove_dir_all(&d);
}

#[test]
fn discard_previous_unblocks_and_keeps_files() {
    let _h = Hooks::new();
    let d = tmp("discard");
    let inst = d.join("larp");
    fake_install(&inst);
    let z = d.join("a.zip");
    make_zip(&z, &[("Larp/bin/larp.exe", b"new")]);
    install_zip("en", &inst, &z, true, &no_ui).unwrap();
    // a restore that keeps failing
    fs::remove_file(inst.join("bin/larp.exe")).unwrap();
    put(&inst, "bin/larp.exe/blocker", b"x");
    assert!(restore("en", &inst).is_err());
    assert!(restore_pending(&inst));
    put(&inst, "bin/previous.new/stale.txt", b"s");
    hooks::RUNNING.with(|c| c.set(true));
    assert_eq!(discard_previous("en", &inst), Err(tr("en", "err.running").to_string()));
    hooks::RUNNING.with(|c| c.set(false));
    discard_previous("en", &inst).unwrap();
    assert!(!restore_pending(&inst));
    assert!(!has_previous(&inst));
    assert!(!inst.join("bin/previous").exists() && !inst.join("bin/previous.new").exists());
    let ab = abandoned(&inst);
    assert_eq!(fs::read(ab.join("previous/files/bin/larp.exe")).unwrap(), b"old larp");
    assert!(ab.join("previous/RESTORE-PENDING").exists());
    assert_eq!(fs::read(ab.join("previous.new/stale.txt")).unwrap(), b"s");
    // installs work again (the user cleared the blocker and put larp back)
    fs::remove_dir_all(inst.join("bin/larp.exe")).unwrap();
    put(&inst, "bin/larp.exe", b"larp");
    install_zip("en", &inst, &z, true, &no_ui).unwrap();
    // nothing to discard is fine
    restore("en", &inst).unwrap();
    discard_previous("en", &inst).unwrap();
    let _ = fs::remove_dir_all(&d);
}

#[test]
fn plain_folders_are_not_links() {
    let d = tmp("notlink");
    fs::create_dir_all(d.join("a/b")).unwrap();
    assert!(!is_link(&d.join("a")));
    assert!(linked_parent(&d, "a/b/c.txt").is_none());
    assert!(!is_link(&d.join("missing")));
    let _ = fs::remove_dir_all(&d);
}

// ---------------------------------------------------------------- fix round 3

/// Folders in `bin\` whose name starts with `prefix`.
fn bin_dirs(inst: &Path, prefix: &str) -> Vec<PathBuf> {
    fs::read_dir(inst.join("bin"))
        .unwrap()
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.file_name().unwrap().to_string_lossy().starts_with(prefix))
        .collect()
}

/// A larp folder with an older backup from a first install, and the zip of a second install.
fn with_older_backup(d: &Path) -> (PathBuf, PathBuf) {
    let inst = d.join("larp");
    fake_install(&inst);
    let z0 = d.join("first.zip");
    make_zip(&z0, &[("Larp/bin/larp.exe", b"first larp"), ("Larp/first.txt", b"f")]);
    install_zip("en", &inst, &z0, true, &no_ui).unwrap();
    let z = d.join("a.zip");
    make_zip(&z, &[("Larp/bin/larp.exe", b"second larp"), ("Larp/second.txt", b"s")]);
    (inst, z)
}

/// The live files: everything outside `bin\previous*`.
fn live(inst: &Path) -> BTreeMap<String, Vec<u8>> {
    tree(inst).into_iter().filter(|(k, _)| !k.starts_with("bin/previous")).collect()
}

#[test]
fn commit_with_undeletable_trash_is_done() {
    let _h = Hooks::new();
    let d = tmp("trashdelete");
    let (inst, z) = with_older_backup(&d);
    let before = live(&inst);
    hooks::FAIL_TRASH_DELETE.with(|c| c.set(true));
    install_zip("en", &inst, &z, true, &no_ui).unwrap();
    assert!(!restore_pending(&inst));
    assert!(!inst.join("bin/previous.old").exists());
    assert_eq!(bin_dirs(&inst, "previous.trash-").len(), 1, "the trash stays");
    // the backup is this install's, never the half-deleted older one
    restore("en", &inst).unwrap();
    assert_eq!(live(&inst), before);
    assert_eq!(fs::read(inst.join("bin/larp.exe")).unwrap(), b"first larp");
    assert!(!has_previous(&inst), "the trash is never promoted");
    assert_eq!(restore("en", &inst), Err(tr("en", "err.nothing_to_restore").to_string()));
    // and it blocks nothing
    install_zip("en", &inst, &z, true, &no_ui).unwrap();
    backup_files("en", &inst, &["bin/larp.exe"], &[]).unwrap();
    assert!(!restore_pending(&inst));
    let _ = fs::remove_dir_all(&d);
}

#[test]
fn commit_rename_failure_stays_pending_and_restores() {
    let _h = Hooks::new();
    let d = tmp("trashrename");
    let (inst, z) = with_older_backup(&d);
    let before = tree(&inst);
    hooks::FAIL_TRASH_RENAME.with(|c| c.set(true));
    // the install counts as done, with the reason as a warning
    let m = install_zip("en", &inst, &z, true, &no_ui).unwrap();
    let e = m.commit_warning.expect("a commit warning");
    assert!(e.contains("install succeeded"), "{e}");
    assert!(!fs::read_to_string(inst.join("bin/previous/manifest.json")).unwrap().contains("commit_warning"), "not stored");
    assert_eq!(fs::read(inst.join("bin/larp.exe")).unwrap(), b"second larp");
    assert!(restore_pending(&inst));
    assert_eq!(backup_files("en", &inst, &["bin/larp.exe"], &[]), Err(tr("en", "err.restore_pending").to_string()));
    hooks::FAIL_TRASH_RENAME.with(|c| c.set(false));
    // the restore gives back the tree before the second install, the older backup included
    restore("en", &inst).unwrap();
    assert_eq!(tree(&inst), before);
    assert!(!restore_pending(&inst));
    // backup_files (Task 4) reports its own commit failure and stays pending too
    assert!(has_previous(&inst));
    hooks::FAIL_TRASH_RENAME.with(|c| c.set(true));
    let e = backup_files("en", &inst, &["bin/larp.exe"], &[]).unwrap_err();
    assert!(e.contains("could not be set aside"), "{e}");
    assert!(restore_pending(&inst));
    let _ = fs::remove_dir_all(&d);
}

#[test]
fn discard_is_all_or_nothing() {
    let _h = Hooks::new();
    let d = tmp("discardatomic");
    let (inst, z) = with_older_backup(&d);
    // an interrupted install (previous + previous.old) plus a stale previous.new
    hooks::CRASH_AT_MOVE.with(|c| c.set(Some(1)));
    assert!(install_zip("en", &inst, &z, true, &no_ui).is_err());
    hooks::CRASH_AT_MOVE.with(|c| c.set(None));
    put(&inst, "bin/previous.new/stale.txt", b"s");
    let before = tree(&inst);
    assert!(restore_pending(&inst));
    for fail_at in [0, 1, 2] {
        hooks::FAIL_ABANDON_AT.with(|c| c.set(Some(fail_at)));
        assert!(discard_previous("en", &inst).is_err());
        assert_eq!(tree(&inst), before, "fail at {fail_at}: everything back in place");
        assert!(bin_dirs(&inst, "previous.abandoned-").is_empty());
        assert!(restore_pending(&inst));
    }
    hooks::FAIL_ABANDON_AT.with(|c| c.set(None));
    discard_previous("en", &inst).unwrap();
    assert!(!restore_pending(&inst));
    let ab = abandoned(&inst);
    for name in ["previous", "previous.old", "previous.new"] {
        assert!(!inst.join("bin").join(name).exists(), "{name}");
        assert!(ab.join(name).is_dir(), "{name} kept");
    }
    let _ = fs::remove_dir_all(&d);
}

#[test]
fn download_space_counts_the_zip_on_the_install_volume() {
    // one volume: the zip and as much again for the staged files, all on that volume
    assert_eq!(download_need(100, true), (200, 0));
    // two volumes: the zip on the download volume, at least its size on the install volume
    assert_eq!(download_need(100, false), (100, 100));
    assert_eq!(download_need(u64::MAX, true).0, u64::MAX);
    let _h = Hooks::new();
    let d = tmp("dlspace");
    hooks::FREE.with(|c| c.set(Some(SPACE_MARGIN + 150)));
    let e = check_download_space("en", &d, &d, 100).unwrap_err();
    assert_eq!(e, check_space("en", &d, 200).unwrap_err());
    hooks::FREE.with(|c| c.set(Some(SPACE_MARGIN + 200)));
    check_download_space("en", &d, &d, 100).unwrap();
    assert!(same_volume(&d, &std::env::temp_dir()));
    let _ = fs::remove_dir_all(&d);
}

/// The mirror's redirect to its file server: refused without a sha256, followed with one (where
/// the network blocks that server, the message says that it cannot be reached). By hand:
/// `cargo test mirror_sends -- --ignored --nocapture`.
#[test]
#[ignore = "network: asks git.gtahub.st"]
fn mirror_sends_downloads_to_its_file_server() {
    let url = "https://git.gtahub.st/github/git.larpcity.xyz--larpcity--larp";
    let (json, _) = crate::modhost::source_releases("en", url, false).unwrap();
    let all = crate::releases::parse_releases(&json);
    let asset = crate::releases::visible(&all, crate::source::Line::Linux, false)[0].update.clone().unwrap();
    assert!(asset.sha256.is_some());
    let d = tmp("mirror");
    let go = |a: &Asset| download_from("git.gtahub.st", "en", a, &d.join("a.zip"), &|_, _| {}, &AtomicBool::new(false));
    let e = go(&Asset { sha256: None, ..asset.clone() }).unwrap_err();
    assert!(e.contains("not allowed: lucia.st"), "{e}");
    let r = go(&asset);
    println!("{} {r:?}", asset.name);
    assert!(r.is_ok() || r.unwrap_err().contains("lucia.st cannot be reached"));
    let _ = fs::remove_dir_all(&d);
}

/// The real download path against larp's server, into a temp folder (never a larp folder). Run by
/// hand: `cargo test live_download -- --ignored --nocapture`.
#[test]
#[ignore = "network: downloads the newest UPDATE zip of larp"]
fn live_download_newest_update() {
    let (json, fallback) = crate::modhost::source_releases("en", crate::source::DEFAULT_REPO, false).unwrap();
    let all = crate::releases::parse_releases(&json);
    let newest = crate::releases::visible(&all, crate::source::Line::Nvidia, false);
    let asset = newest[0].update.clone().expect("an UPDATE zip");
    assert!(asset.sha256.is_some(), "a checksum in the release notes");
    println!(
        "releases: {} (fallback {fallback}); newest update {} ({} bytes, sha256 {:?})",
        all.len(),
        asset.name,
        asset.size,
        asset.sha256
    );
    println!("url {}", asset.url);
    let (host, _) = crate::source::split_https(crate::source::DEFAULT_REPO).unwrap();
    let hosts = crate::modhost::download_hosts(&host);
    // the hops as the download sees them (redirects off): every host allowed
    let agent = ureq::AgentBuilder::new().redirects(0).https_only(true).build();
    let mut url = asset.url.clone();
    let mut redirects = 0;
    let mut final_status = 0;
    for _ in 0..=MAX_HOPS {
        let at = https_host(&url).expect("an https URL");
        assert!(hosts.contains(&at.as_str()), "host {at} is not on the allow-list");
        let resp = agent.get(&url).call().unwrap();
        final_status = resp.status();
        println!("hop: {at} -> HTTP {final_status}");
        if !(300..400).contains(&final_status) {
            break;
        }
        redirects += 1;
        let loc = resp.header("Location").unwrap_or("").to_string();
        println!("  Location host: {:?}", https_host(&loc));
        url = next_hop(&url, &loc, &hosts).unwrap_or_else(|h| panic!("redirect to a host not on the allow-list: {h}"));
    }
    assert!(redirects <= MAX_HOPS, "too many redirects");
    assert_eq!(final_status, 200);
    let d = tmp("live");
    let dest = d.join(&asset.name);
    let hops = std::cell::Cell::new(0u64);
    let started = std::time::Instant::now();
    download_from(&host, "en", &asset, &dest, &|done, _| hops.set(done), &AtomicBool::new(false)).unwrap();
    println!("downloaded {} bytes in {:?}", hops.get(), started.elapsed());
    assert_eq!(fs::metadata(&dest).unwrap().len(), asset.size);
    verify_file("en", &dest, asset.size, asset.sha256.as_deref()).unwrap();
    println!("verified: size{}", if asset.sha256.is_some() { " and sha256" } else { " only (no digest)" });
    let mut archive = ZipArchive::new(std::io::BufReader::new(fs::File::open(&dest).unwrap())).unwrap();
    println!("zip root: {:?}", zip_root("en", &mut archive).unwrap());
    drop(archive);
    // and installed over a stand-in for a larp folder
    let _h = Hooks::new();
    let inst = d.join("larp");
    fake_install(&inst);
    install_zip("en", &inst, &dest, false, &|l| println!("{l}")).unwrap();
    assert!(fs::metadata(inst.join("bin/larp.exe")).unwrap().len() > 1_000_000);
    assert!(!inst.join("INSTALL-UPDATE.txt").exists());
    let _ = fs::remove_dir_all(&d);
}

#[test]
fn lone_previous_old_after_a_restore_is_finished_by_the_next_restore() {
    let _h = Hooks::new();
    let d = tmp("loneold");
    let (inst, z) = with_older_backup(&d);
    let after_first = live(&inst);
    // an install killed after its backup swap: previous (this install's) + previous.old
    hooks::CRASH_AT_MOVE.with(|c| c.set(Some(1)));
    assert!(install_zip("en", &inst, &z, true, &no_ui).is_err());
    hooks::CRASH_AT_MOVE.with(|c| c.set(None));
    assert!(restore_pending(&inst));
    // the restore puts the live files back; the rename of previous.old keeps failing
    hooks::FAIL_BRING_BACK.with(|c| c.set(5));
    let e = restore("en", &inst).unwrap_err();
    assert!(e.contains("injected"), "{e}");
    assert_eq!(live(&inst), after_first, "the live files are back");
    assert!(inst.join("bin/previous.old").is_dir() && !inst.join("bin/previous").exists());
    assert!(!restore_pending(&inst), "a lone previous.old is no pending restore");
    // the next restore finishes the rename; the older backup is restorable again
    restore("en", &inst).unwrap();
    assert!(has_previous(&inst) && !inst.join("bin/previous.old").exists());
    assert_eq!(live(&inst), after_first, "nothing else changed");
    restore("en", &inst).unwrap();
    assert_eq!(fs::read(inst.join("bin/larp.exe")).unwrap(), b"old larp", "the first install undone");
    let _ = fs::remove_dir_all(&d);
}

#[test]
fn retried_bring_back_succeeds() {
    let _h = Hooks::new();
    let d = tmp("bringretry");
    let (inst, z) = with_older_backup(&d);
    hooks::CRASH_AT_MOVE.with(|c| c.set(Some(1)));
    assert!(install_zip("en", &inst, &z, true, &no_ui).is_err());
    hooks::CRASH_AT_MOVE.with(|c| c.set(None));
    hooks::FAIL_BRING_BACK.with(|c| c.set(2));
    restore("en", &inst).unwrap();
    assert!(has_previous(&inst) && !inst.join("bin/previous.old").exists());
    let _ = fs::remove_dir_all(&d);
}

#[test]
fn stale_staging_next_to_a_valid_backup_is_cleared_without_touching_it() {
    let _h = Hooks::new();
    let d = tmp("stalestaging");
    let (inst, _) = with_older_backup(&d);
    // killed during extraction: staging only, no live file touched
    put(&inst, &format!("{STAGING}/bin/larp.exe"), b"half");
    let before = tree(&inst);
    assert!(!restore_pending(&inst));
    hooks::RUNNING.with(|c| c.set(true));
    assert_eq!(clear_stale_staging("en", &inst), Ok(false), "never while larp runs");
    hooks::RUNNING.with(|c| c.set(false));
    assert_eq!(clear_stale_staging("en", &inst), Ok(true));
    assert!(!inst.join(STAGING).exists());
    let mut expected = before.clone();
    expected.retain(|k, _| !k.starts_with(STAGING));
    assert_eq!(tree(&inst), expected, "the backup and the live files are untouched");
    assert!(has_previous(&inst));
    assert_eq!(clear_stale_staging("en", &inst), Ok(false), "nothing left");
    let _ = fs::remove_dir_all(&d);
}

#[test]
fn staging_is_kept_while_a_restore_is_pending() {
    let _h = Hooks::new();
    let d = tmp("pendingstaging");
    let (inst, z) = with_older_backup(&d);
    hooks::CRASH_AT_MOVE.with(|c| c.set(Some(1)));
    assert!(install_zip("en", &inst, &z, true, &no_ui).is_err());
    hooks::CRASH_AT_MOVE.with(|c| c.set(None));
    put(&inst, &format!("{STAGING}/x.txt"), b"x");
    assert!(restore_pending(&inst));
    assert_eq!(clear_stale_staging("en", &inst), Ok(false));
    assert!(inst.join(STAGING).exists());
    let _ = fs::remove_dir_all(&d);
}

// ---------------------------------------------------------------- first install

/// A FULL release zip as the releases have it: everything below `Larp/`.
fn full_zip(path: &Path) {
    make_zip(
        path,
        &[
            ("Larp/", b""),
            ("Larp/bin/larp.exe", b"larp"),
            ("Larp/bin/shader-replace/a.spv", b"shader"),
            ("Larp/bin/dlss/x.dll", b"dlss"),
            ("Larp/README.txt", b"readme"),
            ("Larp/BUILD.txt", b"LARP v1.2.4 (FULL - Windows NVIDIA (main))\r\n"),
            ("Larp/data/defaults.ini", b"defaults"),
            // protected even in a first install
            ("Larp/game-dir.txt", b"C:\\somewhere"),
        ],
    );
}

/// `install_first` without a job lock to let go of.
fn first(lang: &str, inst: &Path, z: &Path, from_full: bool) -> Result<Manifest, String> {
    install_first(lang, inst, z, from_full, &mut || {}, &no_ui)
}

/// The folder beside `inst` that a first install builds in.
fn new_dir(inst: &Path) -> PathBuf {
    new_dir_of(inst).unwrap()
}

/// Sets the `install_first` step hook.
fn on_step(f: impl Fn(&str) -> Result<(), String> + 'static) {
    hooks::FRESH_STEP.with(|h| *h.borrow_mut() = Some(Box::new(f)));
}

fn no_step() {
    hooks::FRESH_STEP.with(|h| *h.borrow_mut() = None);
    hooks::CRASH_FRESH.with(|c| c.set(false));
}

#[test]
fn fresh_install_into_a_missing_folder() {
    let _h = Hooks::new();
    let d = tmp("fresh");
    let inst = d.join("Larp");
    let z = d.join("full.zip");
    full_zip(&z);
    let lines = std::cell::RefCell::new(Vec::new());
    let m = install_first("de", &inst, &z, true, &mut || {}, &|l: &str| lines.borrow_mut().push(l.to_string())).unwrap();
    let files: Vec<String> = tree(&inst).into_keys().collect();
    assert_eq!(files, ["BUILD.txt", "README.txt", "bin/dlss/x.dll", "bin/larp.exe", "bin/shader-replace/a.spv", "data/defaults.ini"]);
    assert_eq!(fs::read(inst.join("bin/larp.exe")).unwrap(), b"larp");
    assert!(crate::paths::is_larp_dir(&inst));
    // nothing to back up: no bin\previous, no manifest, nothing to restore
    assert!(!inst.join("bin/previous").exists());
    assert!(!has_previous(&inst) && !restore_pending(&inst));
    assert_eq!(m, Manifest::default());
    // nothing is left beside it
    assert!(!new_dir(&inst).exists());
    let left: Vec<String> = fs::read_dir(&d).unwrap().flatten().map(|e| e.file_name().to_string_lossy().into_owned()).collect();
    assert_eq!(left.len(), 2, "{left:?}");
    let path = inst.display().to_string();
    assert_eq!(lines.borrow()[0], trf("de", "msg.install_fresh", &[("p", &path)]));
    // the next install is a normal one, with a backup
    let z2 = d.join("update.zip");
    make_zip(&z2, &[("Larp/bin/larp.exe", b"larp 2")]);
    install_zip("de", &inst, &z2, false, &no_ui).unwrap();
    assert!(has_previous(&inst));
    let _ = fs::remove_dir_all(&d);
}

#[test]
fn fresh_install_into_an_empty_folder_with_the_lock_file() {
    let _h = Hooks::new();
    let d = tmp("fresh-empty");
    let inst = d.join("Larp");
    // the launcher created the folder and holds its lock file; the install lets go of it for
    // the swap
    fs::create_dir_all(&inst).unwrap();
    let mut lock = Some(crate::joblock::acquire(&inst).unwrap());
    let z = d.join("full.zip");
    full_zip(&z);
    let mut unlock = || drop(lock.take());
    install_first("en", &inst, &z, true, &mut unlock, &no_ui).unwrap();
    assert!(crate::paths::is_larp_dir(&inst));
    assert!(!inst.join(crate::joblock::LOCK_FILE).exists());
    assert!(!new_dir(&inst).exists());
    // a plain empty folder, and one with a stale staging folder of the launcher
    for (name, extra) in [("Plain", None), ("Staged", Some(STAGING))] {
        let t = d.join(name);
        fs::create_dir_all(&t).unwrap();
        if let Some(x) = extra {
            put(&t, &format!("{x}/bin/a.txt"), b"a");
        }
        first("en", &t, &z, true).unwrap();
        assert!(crate::paths::is_larp_dir(&t) && !t.join(STAGING).exists(), "{name}");
    }
    let _ = fs::remove_dir_all(&d);
}

#[test]
fn failed_fresh_install_leaves_the_folder_as_it_was() {
    let _h = Hooks::new();
    let d = tmp("fresh-fail");
    let z = d.join("full.zip");
    full_zip(&z);
    for step in ["staged", "swap"] {
        on_step(move |s| if s == step { Err("injected".to_string()) } else { Ok(()) });
        // a missing folder stays missing
        let missing = d.join(format!("missing-{step}"));
        let e = first("en", &missing, &z, true).unwrap_err();
        assert!(e.contains("injected"), "{e}");
        assert!(!missing.exists() && !new_dir(&missing).exists(), "{step}");
        // an empty folder stays, empty
        let empty = d.join(format!("empty-{step}"));
        fs::create_dir_all(&empty).unwrap();
        assert!(first("en", &empty, &z, true).is_err());
        assert_eq!(fs::read_dir(&empty).unwrap().count(), 0, "{step}: still empty");
        assert!(!new_dir(&empty).exists());
        // with the job's lock file in it: only that stays
        let locked = d.join(format!("locked-{step}"));
        fs::create_dir_all(&locked).unwrap();
        let lock = crate::joblock::acquire(&locked).unwrap();
        assert!(first("en", &locked, &z, true).is_err());
        let left: Vec<String> = fs::read_dir(&locked).unwrap().flatten().map(|e| e.file_name().to_string_lossy().into_owned()).collect();
        assert_eq!(left, [crate::joblock::LOCK_FILE]);
        drop(lock);
    }
    no_step();
    // not enough space: refused before anything is created
    hooks::FREE.with(|c| c.set(Some(1000)));
    let small = d.join("small");
    let e = first("en", &small, &z, true).unwrap_err();
    assert!(e.starts_with(&tr("en", "err.disk_space")[..10]), "{e}");
    assert!(!small.exists() && !new_dir(&small).exists());
    let _ = fs::remove_dir_all(&d);
}

#[test]
fn foreign_files_in_the_target_survive_a_failed_first_install() {
    let _h = Hooks::new();
    let d = tmp("fresh-foreign");
    let z = d.join("full.zip");
    full_zip(&z);
    // dropped in during the extraction, then the install fails: all kept, nothing of larp there
    let inst = d.join("Larp");
    fs::create_dir_all(&inst).unwrap();
    let t = inst.clone();
    on_step(move |s| {
        if s == "staged" {
            put(&t, "notes.txt", b"mine");
            put(&t, "bin/foreign.txt", b"mine too");
            return Err("injected".to_string());
        }
        Ok(())
    });
    assert!(first("en", &inst, &z, true).is_err());
    assert_eq!(fs::read(inst.join("notes.txt")).unwrap(), b"mine");
    assert_eq!(fs::read(inst.join("bin/foreign.txt")).unwrap(), b"mine too");
    assert_eq!(tree(&inst).len(), 2, "nothing of larp in it");
    assert!(!new_dir(&inst).exists());
    // dropped in right before the swap: refused, kept, nothing of larp there
    let inst2 = d.join("Larp2");
    fs::create_dir_all(&inst2).unwrap();
    let t = inst2.clone();
    on_step(move |s| {
        if s == "swap" {
            put(&t, "bin/foreign.txt", b"mine");
        }
        Ok(())
    });
    let shown = inst2.display().to_string();
    assert_eq!(first("en", &inst2, &z, true), Err(trf("en", "err.target_not_empty", &[("p", &shown)])));
    assert_eq!(tree(&inst2).into_keys().collect::<Vec<_>>(), ["bin/foreign.txt"]);
    assert!(!new_dir(&inst2).exists());
    // a missing target that someone creates (with a file) right before the swap
    let inst3 = d.join("Larp3");
    let t = inst3.clone();
    on_step(move |s| {
        if s == "swap" {
            put(&t, "x.txt", b"x");
        }
        Ok(())
    });
    assert!(first("en", &inst3, &z, true).is_err());
    assert_eq!(tree(&inst3).into_keys().collect::<Vec<_>>(), ["x.txt"]);
    assert!(!new_dir(&inst3).exists());
    no_step();
    let _ = fs::remove_dir_all(&d);
}

#[test]
fn first_install_refuses_a_target_that_is_not_empty_and_update_refuses_a_non_larp_folder() {
    let _h = Hooks::new();
    let d = tmp("fresh-filled");
    let z = d.join("full.zip");
    full_zip(&z);
    // a first install whose folder filled up during the download
    let inst = d.join("Larp");
    put(&inst, "a.txt", b"a");
    let shown = inst.display().to_string();
    assert_eq!(first("en", &inst, &z, true), Err(trf("en", "err.target_not_empty", &[("p", &shown)])));
    assert_eq!(tree(&inst).into_keys().collect::<Vec<_>>(), ["a.txt"]);
    assert!(!new_dir(&inst).exists());
    // the update path never fills a folder that is no larp folder: one with other files ...
    let not_larp = trf("en", "err.not_larp_dir", &[("p", &shown)]);
    assert_eq!(install_zip("en", &inst, &z, true, &no_ui), Err(not_larp.clone()));
    assert_eq!(tree(&inst).into_keys().collect::<Vec<_>>(), ["a.txt"]);
    // ... an empty one ...
    fs::remove_file(inst.join("a.txt")).unwrap();
    assert_eq!(install_zip("en", &inst, &z, true, &no_ui), Err(not_larp));
    assert_eq!(fs::read_dir(&inst).unwrap().count(), 0);
    // ... and a folder with a `bin` folder that holds nothing of larp
    let other = d.join("Tools");
    put(&other, "bin/tool.exe", b"t");
    let before = tree(&other);
    let e = install_zip("en", &other, &z, true, &no_ui);
    assert_eq!(e, Err(trf("en", "err.not_larp_dir", &[("p", &other.display().to_string())])));
    assert_eq!(tree(&other), before);
    // a larp folder that lost larp.exe (quarantined) is repaired by the full package: larp is
    // back, the user's files and other files stay, what was replaced is in the backup
    let broken = d.join("Broken");
    fake_install(&broken);
    fs::remove_file(broken.join("bin/larp.exe")).unwrap();
    put(&broken, "foreign.txt", b"f");
    assert!(crate::paths::is_damaged_larp_dir(&broken));
    install_zip("en", &broken, &z, true, &no_ui).unwrap();
    assert!(crate::paths::is_larp_dir(&broken));
    assert_eq!(fs::read(broken.join("bin/larp.exe")).unwrap(), b"larp");
    assert_eq!(fs::read(broken.join("foreign.txt")).unwrap(), b"f");
    assert_eq!(fs::read(broken.join("options.ini")).unwrap(), b"user options");
    assert_eq!(fs::read(broken.join("data/7952987A/settings.ini")).unwrap(), b"user settings");
    assert_eq!(fs::read(broken.join("bin/previous/files/README.txt")).unwrap(), b"old readme");
    let _ = fs::remove_dir_all(&d);
}

#[test]
fn fresh_install_space_check_counts_the_extracted_size() {
    let _h = Hooks::new();
    let d = tmp("fresh-space");
    let z = d.join("big.zip");
    let big = vec![b'x'; 3 * 1024 * 1024];
    make_zip(&z, &[("Larp/bin/larp.exe", &big), ("Larp/bin/b.bin", &big)]);
    // the zip is small (compressed); the extracted 6 MB plus the margin must fit
    assert!(fs::metadata(&z).unwrap().len() < 1024 * 1024);
    hooks::FREE.with(|c| c.set(Some(SPACE_MARGIN + 6 * 1024 * 1024 - 1)));
    assert!(first("en", &d.join("a"), &z, true).is_err());
    hooks::FREE.with(|c| c.set(Some(SPACE_MARGIN + 6 * 1024 * 1024)));
    first("en", &d.join("b"), &z, true).unwrap();
    assert!(crate::paths::is_larp_dir(&d.join("b")));
    let _ = fs::remove_dir_all(&d);
}

#[test]
fn fresh_install_needs_the_full_zip_with_larp_exe() {
    let _h = Hooks::new();
    let d = tmp("fresh-full");
    let inst = d.join("Larp");
    let z = d.join("full.zip");
    full_zip(&z);
    assert_eq!(first("en", &inst, &z, false), Err(tr("en", "err.fresh_needs_full").to_string()));
    assert!(!inst.exists());
    // an UPDATE zip without larp.exe
    let u = d.join("update.zip");
    make_zip(&u, &[("Larp/bin/shader-replace/a.spv", b"s"), ("Larp/BUILD.txt", b"v")]);
    assert_eq!(first("en", &inst, &u, true), Err(tr("en", "err.zip_layout").to_string()));
    assert!(!inst.exists() && !new_dir(&inst).exists());
    // a missing parent: nothing is created anywhere
    let deep = d.join("no").join("Larp");
    let e = first("en", &deep, &z, true);
    assert_eq!(e, Err(trf("en", "err.dir_not_found", &[("p", &d.join("no").display().to_string())])));
    assert!(!d.join("no").exists());
    let _ = fs::remove_dir_all(&d);
}

#[test]
fn rename_puts_the_new_folder_onto_a_missing_and_an_empty_target() {
    let _h = Hooks::new();
    let d = tmp("fresh-rename");
    let z = d.join("full.zip");
    full_zip(&z);
    let missing = d.join("Missing");
    let empty = d.join("Empty");
    fs::create_dir_all(&empty).unwrap();
    for t in [&missing, &empty] {
        // the target is replaced only at the very end: right before the swap it is untouched
        let (tt, was) = (t.clone(), t.exists());
        on_step(move |s| {
            if s == "swap" {
                assert_eq!(tt.exists(), was);
                assert!(!was || fs::read_dir(&tt).unwrap().count() == 0);
            }
            Ok(())
        });
        first("en", t, &z, true).unwrap();
        assert!(crate::paths::is_larp_dir(t));
        assert_eq!(tree(t).len(), 6, "{}", t.display());
        assert!(!new_dir(t).exists());
    }
    no_step();
    let _ = fs::remove_dir_all(&d);
}

#[test]
fn a_killed_first_install_never_touches_the_target_and_is_cleared_later() {
    let _h = Hooks::new();
    let d = tmp("fresh-killed");
    let z = d.join("full.zip");
    full_zip(&z);
    let inst = d.join("Larp");
    hooks::CRASH_FRESH.with(|c| c.set(true));
    assert!(first("en", &inst, &z, true).is_err());
    no_step();
    // the target was never created; everything is in the marked folder beside it
    assert!(!inst.exists());
    let nd = new_dir(&inst);
    assert!(nd.join(NEW_MARKER).is_file());
    assert!(nd.join("Larp/bin/larp.exe").is_file());
    assert!(crate::paths::is_fresh_dir(&inst));
    // the next start (or the next first install) clears it
    assert_eq!(clear_stale_new("en", &inst), Ok(true));
    assert!(!nd.exists());
    assert_eq!(clear_stale_new("en", &inst), Ok(false));
    // a killed install that the next first install clears itself
    hooks::CRASH_FRESH.with(|c| c.set(true));
    assert!(first("en", &inst, &z, true).is_err());
    no_step();
    first("en", &inst, &z, true).unwrap();
    assert!(crate::paths::is_larp_dir(&inst) && !nd.exists());
    // a folder of that name without the marker is not ours: kept, and the install refuses
    let other = d.join("Other");
    let ond = new_dir(&other);
    put(&ond, "keep.txt", b"k");
    assert_eq!(clear_stale_new("en", &other), Ok(false));
    let shown = ond.display().to_string();
    assert_eq!(first("en", &other, &z, true), Err(trf("en", "err.target_not_empty", &[("p", &shown)])));
    assert_eq!(fs::read(ond.join("keep.txt")).unwrap(), b"k");
    assert!(!other.exists());
    let _ = fs::remove_dir_all(&d);
}

#[cfg(windows)]
#[test]
fn a_linked_new_folder_is_never_followed() {
    let _h = Hooks::new();
    let d = tmp("fresh-link");
    let outside = d.join("outside");
    put(&outside, NEW_MARKER, b"m");
    put(&outside, "keep.txt", b"k");
    let inst = d.join("Larp");
    let nd = new_dir(&inst);
    let ok = std::process::Command::new("cmd")
        .args(["/C", "mklink", "/J", &nd.display().to_string(), &outside.display().to_string()])
        .output()
        .is_ok_and(|o| o.status.success());
    if !ok {
        return; // junctions not available here
    }
    assert_eq!(clear_stale_new("en", &inst), Ok(false));
    assert!(outside.join("keep.txt").is_file());
    let z = d.join("full.zip");
    full_zip(&z);
    assert!(first("en", &inst, &z, true).is_err());
    assert!(outside.join("keep.txt").is_file() && outside.join(NEW_MARKER).is_file());
    let _ = fs::remove_dir(&nd);
    let _ = fs::remove_dir_all(&d);
}

#[test]
fn panicking_fresh_install_cleans_up() {
    let _h = Hooks::new();
    let d = tmp("fresh-panic");
    let z = d.join("full.zip");
    full_zip(&z);
    let inst = d.join("Larp");
    on_step(|s| if s == "staged" { panic!("boom") } else { Ok(()) });
    let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| first("en", &inst, &z, true)));
    no_step();
    assert!(r.is_err());
    assert!(!inst.exists() && !new_dir(&inst).exists());
    let _ = fs::remove_dir_all(&d);
}
