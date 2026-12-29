//! Tests of larp-more-better's install, update and backup, in temp folders only.

use super::*;
use std::io::Write;

/// A temp folder, removed when its test passes.
struct Tmp(PathBuf);

impl std::ops::Deref for Tmp {
    type Target = Path;
    fn deref(&self) -> &Path {
        &self.0
    }
}

impl Drop for Tmp {
    fn drop(&mut self) {
        if !std::thread::panicking() {
            let _ = fs::remove_dir_all(&self.0);
        }
    }
}

fn tmp(name: &str) -> Tmp {
    let d = std::env::temp_dir().join(format!("larp-launcher-lmb-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&d);
    fs::create_dir_all(&d).unwrap();
    Tmp(d)
}

/// The `PLAN` of an install that replaces `from`.
fn plan(from: Option<&str>, old: &[&str], new: &[&str], dirs: &[&str]) -> String {
    let list = |l: &[&str]| l.iter().map(|s| s.to_string()).collect();
    serde_json::to_string(&Plan { from: from.map(str::to_string), old: list(old), new: list(new), dirs: list(dirs) }).unwrap()
}

fn put(p: &Path, text: &str) {
    fs::create_dir_all(p.parent().unwrap()).unwrap();
    fs::write(p, text).unwrap();
}

/// A release zip: `files` in a top folder, all named by its manifest, plus `unlisted`.
fn zip_of(dir: &Path, version: &str, files: &[(&str, &str)], unlisted: &[&str]) -> PathBuf {
    let path = dir.join(format!("{version}.zip"));
    let mut z = zip::ZipWriter::new(fs::File::create(&path).unwrap());
    let options = zip::write::SimpleFileOptions::default();
    let listed: Vec<String> = files.iter().map(|(n, _)| format!("\"{n}\":{{}}")).collect();
    let manifest = format!("{{\"package_format\":\"moonshot-v1\",\"version\":\"{version}\",\"files\":{{{}}}}}", listed.join(","));
    let extra = unlisted.iter().map(|n| (*n, "unlisted"));
    for (name, text) in files.iter().copied().chain(extra).chain([(MANIFEST, manifest.as_str())]) {
        z.start_file(format!("LarpMoreBetter-{version}/{name}"), options).unwrap();
        z.write_all(text.as_bytes()).unwrap();
    }
    z.finish().unwrap();
    path
}

#[test]
fn install_and_update_keep_what_is_the_users() {
    let t = tmp("update");
    let dir = t.join("lmb");
    let first = zip_of(&t, "0.9.0", &[(EXE, "one"), ("bin/a.dll", "a1"), ("bin/fsr/x.dll", "f")], &["extra.txt"]);
    assert_eq!(install_zip("en", &dir, &first).unwrap(), "0.9.0");
    assert_eq!(installed_version(&dir).as_deref(), Some("0.9.0"));
    assert!(!dir.join("extra.txt").exists(), "only the manifest's files are written");
    assert!(!crate::paths::is_damaged_larp_dir(&dir) && crate::paths::check_target("en", &dir).is_err());
    put(&dir.join("lmb.toml"), "mine");
    put(&dir.join("data/ABC/saves/slot"), "save");
    put(&dir.join("larp.exe"), "converted");
    let users = [(EXE, "two"), ("bin/a.dll", "a2"), ("lmb.toml", "theirs"), ("data/ABC/saves/slot", "x"), ("larp.exe", "x")];
    let second = zip_of(&t, "0.9.1", &users, &[]);
    assert_eq!(install_zip("en", &dir, &second).unwrap(), "0.9.1");
    let read = |p: &str| fs::read_to_string(dir.join(p)).unwrap();
    assert_eq!((read(EXE), read("bin/a.dll")), ("two".into(), "a2".into()));
    assert_eq!((read("lmb.toml"), read("data/ABC/saves/slot"), read("larp.exe")), ("mine".into(), "save".into(), "converted".into()));
    assert!(!dir.join(PREVIOUS).exists());
}

#[test]
fn a_failed_write_puts_the_old_files_back() {
    let t = tmp("rollback");
    let dir = t.join("lmb");
    install_zip("en", &dir, &zip_of(&t, "0.9.0", &[(EXE, "one")], &[])).unwrap();
    // a file where the new version needs a folder
    put(&dir.join("bin"), "in the way");
    let second = zip_of(&t, "0.9.1", &[(EXE, "two"), ("bin/a.dll", "a")], &[]);
    assert!(install_zip("en", &dir, &second).is_err());
    assert_eq!(fs::read_to_string(dir.join(EXE)).unwrap(), "one");
    assert_eq!(installed_version(&dir).as_deref(), Some("0.9.0"));
}

/// What `dir` holds, folders with a `/`, but for the `PREVIOUS` folder.
fn tree(dir: &Path) -> Vec<String> {
    fn walk(base: &Path, at: &Path, out: &mut Vec<String>) {
        for e in fs::read_dir(at).unwrap().flatten() {
            let rel = e.path().strip_prefix(base).unwrap().to_string_lossy().replace('\\', "/");
            if e.path().is_dir() && rel != PREVIOUS {
                out.push(format!("{rel}/"));
                walk(base, &e.path(), out);
            } else if rel != PREVIOUS {
                out.push(rel);
            }
        }
    }
    let mut out = Vec::new();
    walk(dir, dir, &mut out);
    out.sort();
    out
}

/// A zip whose last program file is damaged: the install fails after the others are written.
fn broken_zip(t: &Path, version: &str, files: &[(&str, &str)]) -> PathBuf {
    let marker = "DAMAGED-CONTENT-OF-THE-LAST-FILE";
    let good = {
        let path = t.join(format!("{version}.zip"));
        let mut z = zip::ZipWriter::new(fs::File::create(&path).unwrap());
        let stored = zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Stored);
        let all: Vec<(&str, &str)> = files.iter().copied().chain([("zz/last.dll", marker)]).collect();
        let listed: Vec<String> = all.iter().map(|(n, _)| format!("\"{n}\":{{}}")).collect();
        let manifest = format!("{{\"package_format\":\"moonshot-v1\",\"version\":\"{version}\",\"files\":{{{}}}}}", listed.join(","));
        for (name, text) in all.into_iter().chain([(MANIFEST, manifest.as_str())]) {
            z.start_file(name, stored).unwrap();
            z.write_all(text.as_bytes()).unwrap();
        }
        z.finish().unwrap();
        path
    };
    let mut bytes = fs::read(&good).unwrap();
    let at = bytes.windows(marker.len()).position(|w| w == marker.as_bytes()).unwrap();
    bytes[at] = b'X';
    fs::write(&good, bytes).unwrap();
    good
}

#[test]
fn a_failed_first_install_leaves_nothing_and_can_be_retried() {
    let t = tmp("retry");
    let dir = t.join("lmb");
    assert!(install_zip("en", &dir, &broken_zip(&t, "0.9.0", &[(EXE, "one"), ("bin/fsr/x.dll", "f")])).is_err());
    assert_eq!(tree(&dir), Vec::<String>::new());
    assert!(!dir.join(PREVIOUS).exists());
    install_zip("en", &dir, &zip_of(&t, "0.9.1", &[(EXE, "one")], &[])).unwrap();
}

#[test]
fn an_update_removes_dropped_files_and_a_failed_one_brings_them_back() {
    let t = tmp("dropped");
    let dir = t.join("lmb");
    let first = [(EXE, "one"), ("tools/old/variant.dll", "v"), ("bin/a.dll", "a"), ("packs/p", "p"), ("bin/dxgi.dll", "d")];
    install_zip("en", &dir, &zip_of(&t, "0.9.0", &first, &[])).unwrap();
    // what only a first install brings is the user's from then on
    assert!(dir.join("packs/p").is_file() && dir.join("bin/dxgi.dll").is_file());
    // a manifest that names a file outside of the folder
    put(&t.join("outside"), "mine");
    let manifest = fs::read_to_string(dir.join(MANIFEST)).unwrap().replace("\"bin/a.dll\"", "\"../outside\":{},\"bin/a.dll\"");
    fs::write(dir.join(MANIFEST), &manifest).unwrap();
    let before = tree(&dir);
    assert!(install_zip("en", &dir, &broken_zip(&t, "0.9.1", &[(EXE, "two"), ("new/n.dll", "n")])).is_err());
    assert_eq!(tree(&dir), before);
    assert_eq!(fs::read_to_string(dir.join(EXE)).unwrap(), "one");
    // their "previous version" is no longer offered, its files stay
    put(&dir.join(".update-rollback/committed"), "1");
    put(&dir.join(".update-rollback/lmb.toml.bak"), "mine");
    install_zip("en", &dir, &zip_of(&t, "0.9.2", &[(EXE, "two")], &[])).unwrap();
    assert!(!dir.join("tools").exists() && !dir.join("bin/a.dll").exists());
    assert!(dir.join("packs/p").is_file() && dir.join("bin/dxgi.dll").is_file() && t.join("outside").is_file());
    assert!(!dir.join(".update-rollback/committed").exists() && dir.join(".update-rollback/lmb.toml.bak").is_file());
}

#[test]
fn a_killed_install_is_undone_by_the_next_one() {
    let t = tmp("killed");
    let dir = t.join("lmb");
    // a first install: no manifest yet, but larp's `bin\fsr`
    put(&dir.join("bin/fsr/x.dll"), "half");
    put(&dir.join("lmb.toml"), "made since");
    put(&dir.join(PREVIOUS).join(PLAN), &plan(None, &[], &["bin/fsr/x.dll", "lmb.toml", "gone.dll"], &["bin", "bin/fsr"]));
    assert!(is_lmb_dir(&dir) && !crate::paths::is_damaged_larp_dir(&dir) && installed_version(&dir).is_none());
    install_zip("en", &dir, &zip_of(&t, "0.9.0", &[(EXE, "one"), ("a.dll", "a1"), ("lmb.toml", "theirs")], &[])).unwrap();
    assert!(!dir.join("bin").exists() && !dir.join(PREVIOUS).exists());
    assert_eq!(fs::read_to_string(dir.join("lmb.toml")).unwrap(), "made since");
    // an update: the old exe is set aside, the new one is there in part
    fs::create_dir_all(dir.join(PREVIOUS).join(KEPT)).unwrap();
    fs::rename(dir.join(EXE), dir.join(PREVIOUS).join(KEPT).join(EXE)).unwrap();
    put(&dir.join(EXE), "tw");
    put(&dir.join(PREVIOUS).join(PLAN), &plan(Some("0.9.0"), &[EXE, "a.dll"], &["b.dll"], &[]));
    assert!(installed_version(&dir).is_none(), "a mixed version is never started");
    assert!(check_target("en", &dir, &[]).is_ok());
    // the next try fails too: the old version is whole again
    assert!(install_zip("en", &dir, &broken_zip(&t, "0.9.1", &[(EXE, "two")])).is_err());
    assert_eq!(fs::read_to_string(dir.join(EXE)).unwrap(), "one");
    assert_eq!(installed_version(&dir).as_deref(), Some("0.9.0"));
}

#[test]
fn what_cannot_go_back_is_kept() {
    let t = tmp("kept");
    let dir = t.join("lmb");
    install_zip("en", &dir, &zip_of(&t, "0.9.0", &[(EXE, "one")], &[])).unwrap();
    put(&dir.join(PREVIOUS).join(KEPT).join("a.dll"), "old");
    put(&dir.join(PREVIOUS).join(PLAN), &plan(Some("0.9.0"), &["a.dll"], &[], &[]));
    // a folder in the way
    put(&dir.join("a.dll/x"), "");
    assert!(install_zip("en", &dir, &zip_of(&t, "0.9.1", &[(EXE, "two")], &[])).is_err());
    assert_eq!(fs::read_to_string(dir.join(PREVIOUS).join(KEPT).join("a.dll")).unwrap(), "old");
    assert_eq!(fs::read_to_string(dir.join(EXE)).unwrap(), "one");
}

#[test]
fn an_unfinished_install_is_over_once_another_version_is_there() {
    let t = tmp("settled");
    let dir = t.join("lmb");
    // ours to 0.9.1 was killed, then their updater brought 0.9.2; or it brought 0.9.1 too
    for version in ["0.9.2", "0.9.1"] {
        let _ = fs::remove_dir_all(&dir);
        install_zip("en", &dir, &zip_of(&t, version, &[(EXE, "new"), ("a.dll", "a-new"), ("b.dll", "b")], &[])).unwrap();
        put(&dir.join(PREVIOUS).join(KEPT).join("a.dll"), "a-old");
        put(&dir.join(PREVIOUS).join(PLAN), &plan(Some("0.9.0"), &["a.dll", EXE], &["b.dll"], &[]));
        assert_eq!(installed_version(&dir).as_deref(), Some(version), "a whole install");
        // also when the next one fails
        assert!(install_zip("en", &dir, &broken_zip(&t, "0.9.3", &[(EXE, "x"), ("a.dll", "x")])).is_err());
        assert_eq!(installed_version(&dir).as_deref(), Some(version));
        assert_eq!(fs::read_to_string(dir.join("a.dll")).unwrap(), "a-new");
        assert!(dir.join("b.dll").is_file() && !dir.join(PREVIOUS).exists());
    }
}

#[test]
fn a_half_undone_install_never_counts_as_whole() {
    let t = tmp("half");
    let dir = t.join("lmb");
    install_zip("en", &dir, &zip_of(&t, "0.9.1", &[(EXE, "new"), ("a.dll", "a-new")], &[])).unwrap();
    // all was in place, but it has to go back, and a.dll cannot
    for f in ["a.dll", MANIFEST] {
        put(&dir.join(PREVIOUS).join(KEPT).join(f), "{\"package_format\":\"moonshot-v1\",\"version\":\"0.9.0\"}");
    }
    put(&dir.join(PREVIOUS).join(PLAN), &plan(Some("0.9.0"), &["a.dll", MANIFEST], &[], &[]));
    fs::remove_file(dir.join("a.dll")).unwrap();
    put(&dir.join("a.dll/x"), "");
    assert!(restore("en", &dir, false).is_err());
    assert!(installed_version(&dir).is_none() && dir.join(PREVIOUS).join(KEPT).join("a.dll").is_file());
    // the next try gets it done
    fs::remove_dir_all(dir.join("a.dll")).unwrap();
    restore("en", &dir, true).unwrap();
    assert_eq!(installed_version(&dir).as_deref(), Some("0.9.0"));
}

#[test]
fn an_unreadable_plan_keeps_the_old_files() {
    let t = tmp("unreadable");
    let dir = t.join("lmb");
    install_zip("en", &dir, &zip_of(&t, "0.9.0", &[(EXE, "one")], &[])).unwrap();
    let kept = dir.join(PREVIOUS).join(KEPT).join("a.dll");
    put(&kept, "old");
    put(&dir.join(PREVIOUS).join(PLAN), "{\"old\":[\"a.d");
    assert!(is_lmb_dir(&dir) && installed_version(&dir).is_none());
    assert!(install_zip("en", &dir, &zip_of(&t, "0.9.1", &[(EXE, "two")], &[])).is_err());
    assert_eq!(fs::read_to_string(&kept).unwrap(), "old");
    assert_eq!(fs::read_to_string(dir.join(EXE)).unwrap(), "one");
}

#[test]
fn a_file_may_become_a_folder_and_back() {
    let t = tmp("shape");
    let dir = t.join("lmb");
    let file = [(EXE, "one"), ("tools/x", "file")];
    let folder = [(EXE, "two"), ("tools/x/y.dll", "y"), ("tools/x/sub/z.dll", "z")];
    install_zip("en", &dir, &zip_of(&t, "0.9.0", &file, &[])).unwrap();
    let before = tree(&dir);
    assert!(install_zip("en", &dir, &broken_zip(&t, "0.9.1", &folder)).is_err());
    assert_eq!(tree(&dir), before);
    assert!(!dir.join(PREVIOUS).exists());
    install_zip("en", &dir, &zip_of(&t, "0.9.2", &folder, &[])).unwrap();
    let before = tree(&dir);
    assert!(before.contains(&"tools/x/sub/z.dll".to_string()));
    assert!(install_zip("en", &dir, &broken_zip(&t, "0.9.3", &file)).is_err());
    assert_eq!(tree(&dir), before);
    assert!(!dir.join(PREVIOUS).exists());
    // a file of the user's in the folder stays
    put(&dir.join("tools/x/mine"), "mine");
    let last = zip_of(&t, "0.9.4", &file, &[]);
    assert!(install_zip("en", &dir, &last).is_err());
    assert!(dir.join("tools/x/mine").is_file() && dir.join("tools/x/y.dll").is_file());
    fs::remove_file(dir.join("tools/x/mine")).unwrap();
    install_zip("en", &dir, &last).unwrap();
    assert_eq!(fs::read_to_string(dir.join("tools/x")).unwrap(), "file");
}

#[test]
fn a_zip_without_a_listed_file_is_refused() {
    let t = tmp("missing");
    let path = t.join("m.zip");
    let mut z = zip::ZipWriter::new(fs::File::create(&path).unwrap());
    let options = zip::write::SimpleFileOptions::default();
    z.start_file(EXE, options).unwrap();
    z.start_file(MANIFEST, options).unwrap();
    z.write_all(b"{\"package_format\":\"moonshot-v1\",\"version\":\"1\",\"files\":{\"larp-launcher.exe\":{},\"b.dll\":{}}}").unwrap();
    z.finish().unwrap();
    assert_eq!(install_zip("en", &t.join("lmb"), &path), Err(tr("en", "err.zip_layout").to_string()));
    assert!(!t.join("lmb").exists());
}

#[test]
fn only_a_folder_of_its_own_is_taken() {
    let t = tmp("target");
    let check = |p: &Path| check_target("en", p, &[t.join("later"), t.join("games/larp")]);
    assert!(check(&t.join("new")).is_ok());
    put(&t.join("larp/bin/larp.exe"), "");
    fs::create_dir_all(t.join("larp/mods")).unwrap();
    assert!(check(&t.join("larp")).is_err() && check(&t.join("larp/mods")).is_err());
    // listed, but not installed yet
    fs::create_dir_all(t.join("later/data")).unwrap();
    fs::create_dir_all(t.join("games")).unwrap();
    assert!(check(&t.join("later")).is_err() && check(&t.join("later/data")).is_err());
    assert!(check(&t.join("games")).is_err(), "contains one");
    assert!(check(&t.join("later-lmb")).is_ok());
    put(&t.join("other/file"), "");
    let shown = t.join("other").display().to_string();
    assert_eq!(check(&t.join("other")), Err(trf("en", "err.lmb_not_empty", &[("p", &shown)])));
    assert!(check(Path::new("relative")).is_err());
    assert!(check(&t.join("no/parent")).is_err());
    let system = crate::paths::system_dirs();
    assert!(system.iter().all(|s| check(&s.join("lmb")).is_err()));
    // lock files and backups of an earlier install do not count
    put(&t.join("left").join(START_LOCK), "");
    put(&t.join("left").join(BACKUPS).join("1/lmb.toml"), "");
    assert!(check(&t.join("left")).is_ok());
}

#[test]
fn larp_never_takes_its_folder() {
    let t = tmp("notlarp");
    let dir = t.join("lmb");
    install_zip("en", &dir, &zip_of(&t, "0.9.0", &[(EXE, "one"), ("bin/larp.exe", "x"), ("bin/fsr/x.dll", "f")], &[])).unwrap();
    assert!(!crate::paths::is_larp_dir(&dir) && !crate::paths::is_damaged_larp_dir(&dir));
    for p in [dir.clone(), dir.join("new")] {
        assert_eq!(crate::paths::check_target("en", &p), Err(trf("en", "err.larp_lmb_dir", &[("p", &p.display().to_string())])));
    }
    assert!(check_target("en", &dir, &[]).is_ok());
}

#[test]
fn their_locks_and_their_pending_update_are_respected() {
    let t = tmp("locks");
    let busy = Some(tr("en", "err.lmb_busy").to_string());
    let held = lock("en", &t, &[START_LOCK, SETUP_LOCK]).unwrap();
    assert_eq!(lock("en", &t, &[START_LOCK]).err(), busy);
    drop(held);
    assert!(lock("en", &t, &[START_LOCK]).is_ok());
    // an older setup marks its work with text in the file
    fs::write(t.join(SETUP_LOCK), "busy").unwrap();
    assert_eq!(lock("en", &t, &[SETUP_LOCK]).err(), busy);
    // the fake tools of other tests count as setup tools at work
    #[cfg(target_os = "linux")]
    let _none = crate::lmb_linux::tests::TOOLS_AT_WORK.write().unwrap_or_else(|e| e.into_inner());
    assert!(check_idle("en", &t).is_ok());
    fs::create_dir(t.join(THEIR_UPDATE)).unwrap();
    assert_eq!(check_idle("en", &t).err(), Some(tr("en", "err.lmb_pending").to_string()));
}

/// As when another thread starts a program at that moment (Linux).
#[test]
fn a_lock_held_for_a_moment_only_is_waited_for() {
    let t = tmp("moment");
    let held = lock("en", &t, &[START_LOCK]).unwrap();
    let other = std::thread::spawn(move || {
        std::thread::sleep(std::time::Duration::from_millis(40));
        drop(held);
    });
    assert!(lock("en", &t, &[START_LOCK]).is_ok());
    other.join().unwrap();
}

#[test]
fn backup_copies_saves_and_settings_only() {
    let t = tmp("backup");
    assert_eq!(backup("en", &t, 1).unwrap(), None);
    let wanted = [
        "data/ABC/saves/slot",
        "data/ABC/storage/s",
        "data/ABC/save-backups/1/slot",
        "data/ABC/achievements.json",
        "data/ABC/settings.ini",
        "data/ABC/controls.ini",
        "settings.ini",
        "controls.ini",
        "lmb.toml",
        "lmb.toml.bak",
    ];
    for f in wanted.iter().chain(&["data/ABC/cache/c", "data/sites/s", "cache/c", EXE]) {
        put(&t.join(f), "x");
    }
    let to = backup("en", &t, 1).unwrap().unwrap();
    let mut files: Vec<String> = tree(&to).into_iter().filter(|f| !f.ends_with('/')).collect();
    files.sort();
    let mut wanted = wanted.map(str::to_string).to_vec();
    wanted.sort();
    assert_eq!(files, wanted);
    assert_ne!(backup("en", &t, 1).unwrap().unwrap(), to);
}

#[test]
fn backup_follows_a_moved_data_folder() {
    let t = tmp("moved");
    let dir = t.join("lmb");
    let moved = t.join("else where");
    put(&moved.join("ABC/saves/slot"), "save");
    put(&dir.join("lmb.toml"), &format!("[graphics]\nx = 1\n[overrides]\nlarp_data_dir = '{}' # moved\n", moved.display()));
    let to = backup("en", &dir, 1).unwrap().unwrap();
    assert!(to.join("LARP_DATA_DIR/ABC/saves/slot").is_file() && to.join("lmb.toml").is_file());
    // not there: a drive that is not connected
    let away = t.join("away");
    fs::rename(&moved, &away).unwrap();
    assert_eq!(backup("en", &dir, 2), Err(trf("en", "err.lmb_data_dir", &[("p", &moved.display().to_string())])));
    assert!(!dir.join(BACKUPS).join("2").exists());
    let of = |text: &str| override_of(text, "LARP_DATA_DIR");
    assert_eq!(of("[overrides]\r\n\"LARP_DATA_DIR\" = \"E:\\\\Saves\" # x\r\n").as_deref(), Some("E:\\Saves"));
    assert_eq!(of("[overrides]\nLARP_DATA_DIR = \"\"").as_deref(), Some(""));
    assert_eq!(of("[other]\nLARP_DATA_DIR = \"x\"\n[overrides]\n# LARP_DATA_DIR = \"y\"\n"), None);
    #[cfg(target_os = "linux")]
    {
        // as their window writes it under Wine
        let shown = moved.display().to_string().replace('/', "\\");
        fs::write(dir.join("lmb.toml"), format!("[overrides]\nLARP_DATA_DIR = 'Z:{shown}'")).unwrap();
        assert_eq!(moved_data(&dir), Some(moved));
    }
    // named, but the usual one
    fs::write(dir.join("lmb.toml"), "[overrides]\nLARP_DATA_DIR = \"data\"").unwrap();
    assert_eq!(moved_data(&dir), None);
}

#[test]
fn the_newest_stable_zip_with_a_checksum_is_offered() {
    let release = |tag: &str, pre: bool, digest: &str| {
        let v = tag.trim_start_matches('v');
        format!(
            "{{\"tag_name\":\"{tag}\",\"prerelease\":{pre},\"assets\":[{{\"name\":\"LarpMoreBetter-{v}.zip\",\"size\":1,\"browser_download_url\":\"u\"{digest}}}]}}"
        )
    };
    let ok = ",\"digest\":\"sha256:AB\"";
    let json = format!(
        "[{},{},{},{}]",
        release("v0.9.1", false, ok),
        release("v0.10.0", false, ok),
        release("v0.11.0", true, ok),
        release("v0.12.0", false, "")
    );
    let all = releases(&json);
    let l = all.latest(false).unwrap();
    assert_eq!((l.version.as_str(), l.asset.sha256.as_deref()), ("0.10.0", Some("ab")));
    assert!(newer("0.10.0", "0.9.1") && !newer("0.9.1", "0.9.1"));
    // a hotfix is no lower version; of equal ones the newer release, listed first, counts
    assert!(!newer("0.9.1", "0.9.1-hotfix") && newer("0.9.1-hotfix", "0.9.0"));
    assert!(newer("0.10.0", "0.10.0-beta.1") && !newer("0.10.0-rc1", "0.10.0") && newer("0.10.0-beta.1", "0.9.1"));
    // lmb's own name for a pre-release
    assert!(newer("0.10.0", "0.10.0-experimental.2"));
    let json = format!("[{},{}]", release("v0.9.1-hotfix", false, ok), release("v0.9.1", false, ok));
    assert_eq!(releases(&json).latest(false).unwrap().version, "0.9.1-hotfix");
}

/// GitHub's release list: tag, pre-release, the zip's name and whether it has a checksum.
fn list_of(rows: &[(&str, bool, &str, bool)]) -> Releases {
    let rows: Vec<serde_json::Value> = rows
        .iter()
        .map(|(tag, pre, name, sum)| {
            let digest = sum.then_some("sha256:AB");
            let asset = serde_json::json!({ "name": name, "size": 7, "browser_download_url": "u", "digest": digest });
            serde_json::json!({ "tag_name": tag, "prerelease": pre, "published_at": "2026-12-26T10:00:00Z", "assets": [asset] })
        })
        .collect();
    releases(&serde_json::to_string(&rows).unwrap())
}

#[test]
fn every_release_that_can_be_installed_is_listed() {
    let all = list_of(&[
        ("v0.9.0", false, "LarpMoreBetter-0.9.0.zip", true),
        ("v0.10.0-rc1", false, "LarpMoreBetter-0.10.0-rc1.zip", true),
        ("v0.9.2", false, "LarpMoreBetter-0.9.2.zip", false),
        ("v0.9.3", false, "source.zip", true),
        ("v0.9.1", false, "LarpMoreBetter-v0.9.1.zip", true),
        ("v0.8.1", false, "LarpMoreBetter-0.8.1.zip", true),
    ]);
    let versions: Vec<_> = all.list.iter().map(|r| (r.version.as_str(), r.prerelease)).collect();
    assert_eq!(versions, [("0.10.0-rc1", true), ("0.9.1", false), ("0.9.0", false)]);
    assert!(all.older, "0.8.1 is there, but its zip has another layout");
    assert_eq!(all.latest(false).unwrap().version, "0.9.1");
    assert_eq!(all.latest(true).unwrap().version, "0.10.0-rc1");
    assert_eq!(all.get("v0.9.0").unwrap().published, "2026-12-26T10:00:00Z");
    assert!(all.get("0.8.1").is_none() && all.get("0.9.2").is_none());
    assert_eq!(releases("no list"), Releases::default());
    assert!(!list_of(&[("v0.9.0", false, "LarpMoreBetter-0.9.0.zip", true)]).older);
}

#[test]
fn a_version_chosen_by_the_user_is_not_nagged_about() {
    assert!(update_offered("0.9.1", "0.9.0", None));
    assert!(!update_offered("0.9.1", "0.9.0", Some("0.9.0")));
    assert!(update_offered("0.9.2", "0.9.1", Some("0.9.0")), "its own updater went on from there");
    assert!(!update_offered("0.9.0", "0.9.1", None));
}

#[test]
fn going_back_and_forth_keeps_what_is_the_users() {
    let t = tmp("downgrade");
    let dir = t.join("lmb");
    let old = zip_of(&t, "0.9.0", &[(EXE, "old"), ("bin/a.dll", "a1"), ("bin/gone.dll", "g")], &[]);
    let new = zip_of(&t, "0.9.1", &[(EXE, "new"), ("bin/a.dll", "a2"), ("bin/more/b.dll", "b"), ("lmb.toml", "theirs")], &[]);
    install_zip("en", &dir, &new).unwrap();
    let mine = ["lmb.toml", "data/ABC/saves/C~0123456789abcdef/v2/slot", "mods/my.dll", "bin/dlssnr/user.bin", "larp.exe", "own.txt"];
    for rel in mine {
        put(&dir.join(rel), rel);
    }
    let kept = || mine.iter().all(|rel| fs::read_to_string(dir.join(rel)).unwrap() == *rel);
    let read = |rel: &str| fs::read_to_string(dir.join(rel)).unwrap();

    let copy = backup("en", &dir, 1).unwrap().unwrap();
    assert_eq!(install_zip("en", &dir, &old).unwrap(), "0.9.0");
    assert_eq!((installed_version(&dir).as_deref(), read(EXE), read("bin/a.dll")), (Some("0.9.0"), "old".into(), "a1".into()));
    assert!(dir.join("bin/gone.dll").is_file() && !dir.join("bin/more").exists(), "only the old version's files");
    assert!(kept());
    assert_eq!(fs::read_to_string(copy.join(mine[1])).unwrap(), mine[1]);
    assert!(copy.join("lmb.toml").is_file());

    assert_eq!(install_zip("en", &dir, &new).unwrap(), "0.9.1");
    assert_eq!((read(EXE), read("bin/more/b.dll")), ("new".into(), "b".into()));
    assert!(!dir.join("bin/gone.dll").exists() && kept());
}

#[test]
fn a_failed_downgrade_leaves_the_newer_version() {
    let t = tmp("downgrade-fails");
    let dir = t.join("lmb");
    install_zip("en", &dir, &zip_of(&t, "0.9.1", &[(EXE, "new"), ("bin/b.dll", "b")], &[])).unwrap();
    put(&dir.join("data/ABC/saves/slot"), "save");
    let before = tree(&dir);
    assert!(install_zip("en", &dir, &broken_zip(&t, "0.9.0", &[(EXE, "old")])).is_err());
    assert_eq!((tree(&dir), installed_version(&dir).as_deref()), (before, Some("0.9.1")));
    assert_eq!(fs::read_to_string(dir.join(EXE)).unwrap(), "new");
}

#[cfg(windows)]
#[test]
fn a_running_program_is_found_by_its_folder() {
    let exe = std::env::current_exe().unwrap();
    assert!(running_in(exe.parent().unwrap()));
    let d = tmp("running-in");
    assert!(!running_in(&d));
}
