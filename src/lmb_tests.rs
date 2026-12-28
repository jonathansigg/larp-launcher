//! Tests of larp-more-better's install, update and backup, in temp folders only.

use super::*;
use std::io::Write;

fn tmp(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("larp-launcher-lmb-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&d);
    fs::create_dir_all(&d).unwrap();
    d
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
    let first = zip_of(&t, "0.9.0", &[(EXE, "one"), ("bin/a.dll", "a1")], &["extra.txt"]);
    assert_eq!(install_zip("en", &dir, &first).unwrap(), "0.9.0");
    assert_eq!(installed_version(&dir).as_deref(), Some("0.9.0"));
    assert!(!dir.join("extra.txt").exists(), "only the manifest's files are written");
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

#[test]
fn only_a_folder_of_its_own_is_taken() {
    let t = tmp("target");
    assert!(check_target("en", &t.join("new")).is_ok());
    put(&t.join("larp/bin/larp.exe"), "");
    assert!(check_target("en", &t.join("larp")).is_err());
    put(&t.join("other/file"), "");
    assert!(check_target("en", &t.join("other")).is_err());
    assert!(check_target("en", Path::new("relative")).is_err());
}

#[test]
fn backup_copies_saves_and_settings_only() {
    let t = tmp("backup");
    assert_eq!(backup("en", &t, 1).unwrap(), None);
    put(&t.join("data/ABC/saves/slot"), "save");
    put(&t.join("data/ABC/storage/s"), "s");
    put(&t.join("data/ABC/cache/c"), "c");
    put(&t.join("lmb.toml"), "mine");
    let to = backup("en", &t, 1).unwrap().unwrap();
    assert!(to.join("data/ABC/saves/slot").is_file() && to.join("data/ABC/storage/s").is_file() && to.join("lmb.toml").is_file());
    assert!(!to.join("data/ABC/cache").exists());
    assert_ne!(backup("en", &t, 1).unwrap().unwrap(), to);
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
    let l = latest(&json).unwrap();
    assert_eq!((l.version.as_str(), l.asset.sha256.as_deref()), ("0.10.0", Some("ab")));
    assert!(newer("0.10.0", "0.9.1") && !newer("0.9.1", "0.9.1"));
}
