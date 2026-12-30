use super::*;
use crate::i18n::tr;
use crate::kept::{hooks, kept_paths_in};
use std::cell::RefCell;
use std::io::Write;
use zip::write::SimpleFileOptions;

fn tmp(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("larp-launcher-bundle-{}-{}", name, std::process::id()));
    let _ = fs::remove_dir_all(&d);
    fs::create_dir_all(&d).unwrap();
    d
}

/// A temp larp folder (`bin\larp.exe`) under `root`.
fn larp(root: &Path) -> PathBuf {
    let d = root.join("Larp");
    fs::create_dir_all(d.join("bin")).unwrap();
    fs::write(d.join("bin").join("larp.exe"), b"exe").unwrap();
    d
}

fn make_zip(path: &Path, entries: &[(String, Vec<u8>)]) {
    let mut w = zip::ZipWriter::new(fs::File::create(path).unwrap());
    let opt = SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
    for (name, data) in entries {
        w.start_file(name.as_str(), opt).unwrap();
        w.write_all(data).unwrap();
    }
    w.finish().unwrap();
}

const MANIFEST: &str = r#"{"schema":"vise.bundle_manifest.v1","version":"0.3.1","platform":"windows-x64","target_build":"1.0.2.1","abi":"1.1","entry_proxy":"xinput1_4.dll","core_library":"vise_core.dll","bundled_plugins":["plugins/hello.asi","plugins/vise-luau.asi","plugins/vise-menu.asi","plugins/vise-mnk.asi","plugins/vise-vfs.asi"],"preserved_user_files":["vise.ini","plugins/vise-menu-settings.json","plugins/vise-mnk.ini"]}"#;

/// The files of the bundle fixture (relative to its top folder), with contents that carry
/// `ver`, so two versions differ.
fn bundle_files(ver: &str) -> Vec<(String, Vec<u8>)> {
    let mut v: Vec<(String, Vec<u8>)> = [
        "Install-VISE.cmd",
        "licenses/Luau.txt",
        "licenses/VISE.txt",
        "mods/README.txt",
        "mods/stream/README.txt",
        "plugins/hello.asi",
        "plugins/vise-luau.asi",
        "plugins/vise-menu.asi",
        "plugins/vise-mnk.asi",
        "plugins/vise-vfs.asi",
        "profiles/1.0.2.1.json",
        "profiles/natives.1.0.2.1.json",
        "profiles/natives.example.json",
        "README.md",
        "scripts/examples/hello.luau",
        "scripts/lib/util.luau",
        "scripts/reminder.luau",
        "scripts/vise_trainer.luau",
        "sdk/include/vise.h",
        "tools/vise-doctor.exe",
        "vise_core.dll",
        "vise.ini",
        "xinput1_4.dll",
    ]
    .iter()
    .map(|n| (n.to_string(), format!("{n} {ver}").into_bytes()))
    .collect();
    v.push(("vise-bundle.json".into(), MANIFEST.replace("0.3.1", ver).into_bytes()));
    v
}

/// The inner SHA256SUMS.txt for `files` (`<hex>  <path>`; `star`: `<hex> *<path>`).
fn sums_of(files: &[(String, Vec<u8>)], star: bool) -> String {
    files
        .iter()
        .map(
            |(n, d)| if star { format!("{} *{n}\n", crate::mods::sha256_hex(d)) } else { format!("{}  {n}\n", crate::mods::sha256_hex(d)) },
        )
        .collect()
}

fn asset_name(ver: &str) -> String {
    format!("VISE-Runner-Bundle-{ver}-windows-x64.zip")
}

/// Builds the release zip of `ver` from `files` under the top folder, with the inner sums
/// `inner`, and returns its path and the release's outer SHA256SUMS.txt.
fn build_zip(dir: &Path, ver: &str, files: &[(String, Vec<u8>)], inner: &str) -> (PathBuf, String) {
    let top = format!("VISE-Runner-Bundle-{ver}-windows-x64/");
    let mut entries: Vec<(String, Vec<u8>)> = files.iter().map(|(n, d)| (format!("{top}{n}"), d.clone())).collect();
    entries.push((format!("{top}SHA256SUMS.txt"), inner.as_bytes().to_vec()));
    let path = dir.join(asset_name(ver));
    make_zip(&path, &entries);
    let outer = format!("{}  {}\n", crate::mods::sha256_file(&path).unwrap(), asset_name(ver));
    (path, outer)
}

/// A good release zip of `ver`.
fn good_zip(dir: &Path, ver: &str) -> (PathBuf, String) {
    let files = bundle_files(ver);
    build_zip(dir, ver, &files, &sums_of(&files, false))
}

fn no_line(_: &str) {}

fn ok_save(_: Option<&BundleRecord>) -> Result<(), String> {
    Ok(())
}

fn inst(install: &Path, prep: &Prepared, tag: &str, old: Option<&BundleRecord>, confirm_proxy: bool) -> Result<Installed, String> {
    install_bundle("en", install, prep, &Install { tag, old, confirm_proxy, save: &ok_save }, &no_line)
}

/// Every file under `dir`, relative with `/`, sorted.
fn tree(dir: &Path) -> Vec<String> {
    let mut out = Vec::new();
    let mut stack = vec![(dir.to_path_buf(), String::new())];
    while let Some((d, prefix)) = stack.pop() {
        for e in fs::read_dir(&d).unwrap().flatten() {
            let name = e.file_name().to_string_lossy().into_owned();
            let rel = if prefix.is_empty() { name } else { format!("{prefix}/{name}") };
            if e.file_type().unwrap().is_dir() {
                stack.push((e.path(), rel));
            } else {
                out.push(rel);
            }
        }
    }
    out.sort();
    out
}

const INSTALLED: [&str; 19] = [
    "README.md",
    "licenses/Luau.txt",
    "licenses/VISE.txt",
    "mods/README.txt",
    "mods/stream/README.txt",
    "plugins/hello.asi",
    "plugins/vise-luau.asi",
    "plugins/vise-menu.asi",
    "plugins/vise-mnk.asi",
    "plugins/vise-vfs.asi",
    "profiles/1.0.2.1.json",
    "profiles/natives.1.0.2.1.json",
    "profiles/natives.example.json",
    "scripts/examples/hello.luau",
    "scripts/lib/util.luau",
    "scripts/reminder.luau",
    "scripts/vise_trainer.luau",
    "vise.ini",
    "vise_core.dll",
];

/// What bin holds after a fresh install: the demo trainer waits in scripts/.disabled/.
fn expected_bin() -> Vec<String> {
    let mut v: Vec<String> = INSTALLED
        .iter()
        .map(|s| if *s == TRAINER { "scripts/.disabled/vise_trainer.luau".to_string() } else { s.to_string() })
        .chain(["larp.exe".to_string(), PROXY.to_string()])
        .collect();
    v.sort();
    v
}

// ---------------------------------------------------------------- releases

fn release_json(tag: &str, pre: bool, assets: &[(&str, Option<&str>)]) -> String {
    let list: Vec<String> = assets
        .iter()
        .map(|(n, d)| {
            let digest = d.map(|d| format!(r#","digest":"sha256:{d}""#)).unwrap_or_default();
            format!(r#"{{"name":"{n}","size":10,"browser_download_url":"https://github.com/letilav0/VISE/releases/download/{tag}/{n}"{digest}}}"#)
        })
        .collect();
    format!(
        r#"{{"tag_name":"{tag}","prerelease":{pre},"draft":false,"published_at":"2026-12-0{}T00:00:00Z","assets":[{}]}}"#,
        tag.len() % 9,
        list.join(",")
    )
}

#[test]
fn releases_need_the_bundle_zip_and_its_sums() {
    let hex = "a".repeat(64);
    let json = format!(
        "[{},{},{},{}]",
        release_json("v0.4.0", true, &[("VISE-Runner-Bundle-0.4.0-windows-x64.zip", Some(&hex)), ("SHA256SUMS.txt", None)]),
        release_json("v0.3.2", false, &[("VISE-Runner-Bundle-0.3.2-windows-x64.zip", Some(&hex))]),
        release_json(
            "v0.3.1",
            false,
            &[
                ("VISE-Runner-Bundle-0.3.1-windows-x64.zip", Some(&hex)),
                ("VISE-Runner-Bundle-0.3.1-windows-x64-debug.zip", None),
                ("SHA256SUMS.txt", None)
            ]
        ),
        release_json("v0.3.0", false, &[("VISE-Runner-Bundle-0.3.0-windows-x64.zip", None), ("SHA256SUMS.txt", None)]),
    );
    let rels = parse_releases(&json);
    let tags: Vec<&str> = rels.iter().map(|r| r.tag.as_str()).collect();
    // the pre-release and the release without SHA256SUMS.txt are not offered; no digest is fine
    assert_eq!(tags, ["v0.3.1", "v0.3.0"]);
    assert_eq!(rels[0].asset.name, "VISE-Runner-Bundle-0.3.1-windows-x64.zip");
    assert_eq!(rels[0].asset.sha256.as_deref(), Some(hex.as_str()));
    assert_eq!(rels[0].sums.name, "SHA256SUMS.txt");
    assert!(parse_releases("not json").is_empty());
}

#[test]
fn wanted_paths_are_exactly_the_listed_ones() {
    for rel in INSTALLED.iter().chain([&PROXY]) {
        assert!(wanted(rel), "{rel}");
    }
    for rel in [
        "Install-VISE.cmd",
        "tools/vise-doctor.exe",
        "sdk/include/vise.h",
        "SHA256SUMS.txt",
        "vise-bundle.json",
        "plugins/sub/x.asi",
        "plugins/x.dll",
        "licenses/sub/x.txt",
        "profiles/sub/x.json",
        "larp.exe",
        "shader-replace/x.bin",
        "other.dll",
    ] {
        assert!(!wanted(rel), "{rel}");
    }
}

// ---------------------------------------------------------------- install

#[test]
fn install_writes_the_listed_files_only_and_records_them() {
    let root = tmp("listed");
    let install = larp(&root);
    let (zip, outer) = good_zip(&root, "0.3.1");
    let prep = prepare("en", &zip, &asset_name("0.3.1"), &outer).unwrap();
    assert_eq!(prep.manifest.version, "0.3.1");
    let done = inst(&install, &prep, "v0.3.1", None, false).unwrap();
    let bin = install.join("bin");
    assert_eq!(tree(&bin), expected_bin());
    let rec = done.record;
    assert_eq!(rec.tag, "v0.3.1");
    let mut paths: Vec<&str> = rec.files.iter().map(|f| f.path.as_str()).collect();
    paths.sort();
    let mut want: Vec<&str> = INSTALLED.iter().copied().chain([PROXY]).collect();
    want.sort();
    assert_eq!(paths, want);
    for f in &rec.files {
        assert_eq!(crate::mods::sha256_file(&current_path(&bin, &f.path, Some(&rec))).unwrap(), f.sha256, "{}", f.path);
    }
    assert!(!rec.proxy_backup);
    let st = bundle_state(&install, Some(&rec));
    assert!(st.installed && st.enabled && st.changed.is_empty() && !st.proxy_foreign);
    assert_eq!(st.tag.as_deref(), Some("v0.3.1"));
}

#[test]
fn inner_sums_with_a_star_are_accepted() {
    let root = tmp("star");
    let install = larp(&root);
    let files = bundle_files("0.3.1");
    let (zip, outer) = build_zip(&root, "0.3.1", &files, &sums_of(&files, true));
    let prep = prepare("en", &zip, &asset_name("0.3.1"), &outer).unwrap();
    inst(&install, &prep, "v0.3.1", None, false).unwrap();
    assert_eq!(tree(&install.join("bin")), expected_bin());
}

#[test]
fn a_traversal_path_refuses_the_zip() {
    let root = tmp("traversal");
    let install = larp(&root);
    let mut files = bundle_files("0.3.1");
    files.push(("scripts/../../evil.dll".into(), b"evil".to_vec()));
    let (zip, outer) = build_zip(&root, "0.3.1", &files, &sums_of(&files, false));
    let e = prepare("en", &zip, &asset_name("0.3.1"), &outer).unwrap_err();
    assert_eq!(e, trf("en", "err.zip_unsafe", &[("name", "VISE-Runner-Bundle-0.3.1-windows-x64/scripts/../../evil.dll")]));
    assert_eq!(tree(&install.join("bin")), ["larp.exe"]);
    // a backslash or drive letter is refused too
    for bad in ["scripts\\x.luau", "C:/x.luau", "/abs.luau"] {
        let mut files = bundle_files("0.3.1");
        files.push((bad.into(), b"x".to_vec()));
        let (zip, outer) = build_zip(&root, "0.3.1", &files, &sums_of(&files, false));
        assert!(prepare("en", &zip, &asset_name("0.3.1"), &outer).is_err(), "{bad}");
    }
}

#[test]
fn a_sha_mismatch_aborts_with_nothing_written() {
    let root = tmp("mismatch");
    let install = larp(&root);
    // a file that does not match the inner list
    let files = bundle_files("0.3.1");
    let mut sums = sums_of(&files, false);
    let core = files.iter().find(|(n, _)| n == "vise_core.dll").unwrap();
    sums = sums.replace(&crate::mods::sha256_hex(&core.1), &"0".repeat(64));
    let (zip, outer) = build_zip(&root, "0.3.1", &files, &sums);
    let e = prepare("en", &zip, &asset_name("0.3.1"), &outer).unwrap_err();
    assert_eq!(e, trf("en", "err.vise_sums", &[("file", "vise_core.dll")]));
    // a wanted file the inner list does not name
    let sums = sums_of(&files, false).lines().filter(|l| !l.ends_with("vise.ini")).map(|l| format!("{l}\n")).collect::<String>();
    let (zip, outer) = build_zip(&root, "0.3.1", &files, &sums);
    assert_eq!(prepare("en", &zip, &asset_name("0.3.1"), &outer).unwrap_err(), trf("en", "err.vise_sums", &[("file", "vise.ini")]));
    // the zip not matching the release's SHA256SUMS.txt
    let (zip, _) = good_zip(&root, "0.3.1");
    let outer = format!("{}  {}\n", "1".repeat(64), asset_name("0.3.1"));
    assert_eq!(
        prepare("en", &zip, &asset_name("0.3.1"), &outer).unwrap_err(),
        trf("en", "err.mod_sums", &[("name", &asset_name("0.3.1"))])
    );
    assert_eq!(tree(&install.join("bin")), ["larp.exe"]);
}

#[test]
fn an_unknown_schema_is_refused() {
    let root = tmp("schema");
    let mut files = bundle_files("0.3.1");
    for f in files.iter_mut().filter(|(n, _)| n == "vise-bundle.json") {
        f.1 = MANIFEST.replace("vise.bundle_manifest.v1", "vise.bundle_manifest.v2").into_bytes();
    }
    let (zip, outer) = build_zip(&root, "0.3.1", &files, &sums_of(&files, false));
    assert_eq!(
        prepare("en", &zip, &asset_name("0.3.1"), &outer).unwrap_err(),
        trf("en", "err.vise_schema", &[("schema", "vise.bundle_manifest.v2")])
    );
    // two top folders: not the bundle's layout
    let path = root.join("two.zip");
    make_zip(&path, &[("a/vise-bundle.json".into(), MANIFEST.as_bytes().to_vec()), ("b/x".into(), b"x".to_vec())]);
    let outer = format!("{}  two.zip\n", crate::mods::sha256_file(&path).unwrap());
    assert_eq!(prepare("en", &path, "two.zip", &outer).unwrap_err(), tr("en", "err.vise_layout"));
}

#[test]
fn the_manifest_must_be_the_one_of_the_release() {
    let root = tmp("version");
    let mut files = bundle_files("0.3.1");
    for f in files.iter_mut().filter(|(n, _)| n == "vise-bundle.json") {
        f.1 = MANIFEST.replace("\"version\":\"0.3.1\"", "\"version\":\"0.2.0\"").into_bytes();
    }
    let (zip, outer) = build_zip(&root, "0.3.1", &files, &sums_of(&files, false));
    assert_eq!(prepare("en", &zip, &asset_name("0.3.1"), &outer).unwrap_err(), tr("en", "err.vise_layout"));
}

#[test]
fn a_foreign_file_in_bin_is_never_overwritten() {
    let root = tmp("foreign");
    let install = larp(&root);
    fs::write(install.join("bin").join("vise_core.dll"), b"someone else's").unwrap();
    let (zip, outer) = good_zip(&root, "0.3.1");
    let prep = prepare("en", &zip, &asset_name("0.3.1"), &outer).unwrap();
    let e = inst(&install, &prep, "v0.3.1", None, false).unwrap_err();
    assert_eq!(e, trf("en", "err.mod_foreign_file", &[("file", "bin\\vise_core.dll")]));
    assert_eq!(tree(&install.join("bin")), ["larp.exe", "vise_core.dll"]);
    assert_eq!(fs::read(install.join("bin").join("vise_core.dll")).unwrap(), b"someone else's");
}

#[test]
fn update_keeps_a_changed_vise_ini_and_replaces_an_unchanged_one() {
    let root = tmp("update");
    let install = larp(&root);
    let bin = install.join("bin");
    let (zip, outer) = good_zip(&root, "0.3.1");
    let rec = inst(&install, &prepare("en", &zip, &asset_name("0.3.1"), &outer).unwrap(), "v0.3.1", None, false).unwrap().record;
    let (zip2, outer2) = good_zip(&root, "0.3.2");
    let prep2 = prepare("en", &zip2, &asset_name("0.3.2"), &outer2).unwrap();

    // unchanged: every file is replaced by the new version
    let plain = root.join("plain");
    fs::create_dir_all(&plain).unwrap();
    let copy = larp(&plain);
    let rec_copy = inst(&copy, &prepare("en", &zip, &asset_name("0.3.1"), &outer).unwrap(), "v0.3.1", None, false).unwrap().record;
    let done = inst(&copy, &prep2, "v0.3.2", Some(&rec_copy), false).unwrap();
    assert_eq!(fs::read_to_string(copy.join("bin").join("vise.ini")).unwrap(), "vise.ini 0.3.2");
    assert!(done.kept.is_empty());
    assert_eq!(tree(&copy.join("bin")), expected_bin());

    // changed: vise.ini and a script are user changes and stay; the rest is replaced
    fs::write(bin.join("vise.ini"), b"my settings").unwrap();
    fs::write(bin.join("scripts").join("reminder.luau"), b"my script").unwrap();
    let done = inst(&install, &prep2, "v0.3.2", Some(&rec), false).unwrap();
    assert_eq!(fs::read_to_string(bin.join("vise.ini")).unwrap(), "my settings");
    assert_eq!(fs::read_to_string(bin.join("scripts").join("reminder.luau")).unwrap(), "my script");
    assert_eq!(fs::read_to_string(bin.join("vise_core.dll")).unwrap(), "vise_core.dll 0.3.2");
    assert_eq!(done.kept, ["scripts/reminder.luau", "vise.ini"]);
    assert_eq!(done.record.tag, "v0.3.2");
    // the kept files keep their old record, so they still count as changed
    let st = bundle_state(&install, Some(&done.record));
    assert_eq!(st.changed, ["scripts/reminder.luau", "vise.ini"]);
    assert_eq!(tree(&bin), expected_bin());
}

#[test]
fn a_file_dropped_by_the_new_version_goes_unless_changed() {
    let root = tmp("dropped");
    let install = larp(&root);
    let (zip, outer) = good_zip(&root, "0.3.1");
    let rec = inst(&install, &prepare("en", &zip, &asset_name("0.3.1"), &outer).unwrap(), "v0.3.1", None, false).unwrap().record;
    let mut files: Vec<(String, Vec<u8>)> =
        bundle_files("0.3.2").into_iter().filter(|(n, _)| n != "plugins/hello.asi" && n != "scripts/lib/util.luau").collect();
    // a plugin the manifest names must be there
    let (zip_missing, outer_missing) = build_zip(&root, "0.3.2", &files, &sums_of(&files, false));
    assert_eq!(prepare("en", &zip_missing, &asset_name("0.3.2"), &outer_missing).unwrap_err(), tr("en", "err.vise_layout"));
    for f in files.iter_mut().filter(|(n, _)| n == "vise-bundle.json") {
        f.1 = String::from_utf8(f.1.clone()).unwrap().replace("\"plugins/hello.asi\",", "").into_bytes();
    }
    fs::write(install.join("bin").join("scripts").join("lib").join("util.luau"), b"mine").unwrap();
    let (zip2, outer2) = build_zip(&root, "0.3.2", &files, &sums_of(&files, false));
    let done = inst(&install, &prepare("en", &zip2, &asset_name("0.3.2"), &outer2).unwrap(), "v0.3.2", Some(&rec), false).unwrap();
    assert!(!install.join("bin").join("plugins").join("hello.asi").exists());
    assert_eq!(fs::read_to_string(install.join("bin").join("scripts").join("lib").join("util.luau")).unwrap(), "mine");
    assert!(done.kept.contains(&"scripts/lib/util.luau".to_string()));
}

#[test]
fn a_failed_record_save_writes_nothing() {
    let root = tmp("savefail");
    let install = larp(&root);
    let (zip, outer) = good_zip(&root, "0.3.1");
    let prep = prepare("en", &zip, &asset_name("0.3.1"), &outer).unwrap();
    let fail = |_: Option<&BundleRecord>| Err("disk full".to_string());
    let e = install_bundle("en", &install, &prep, &Install { tag: "v0.3.1", old: None, confirm_proxy: false, save: &fail }, &no_line)
        .unwrap_err();
    assert_eq!(e, "disk full");
    assert_eq!(tree(&install.join("bin")), ["larp.exe"]);
}

#[test]
fn a_foreign_proxy_is_backed_up_after_a_confirm_and_restored_on_removal() {
    let root = tmp("proxy");
    let install = larp(&root);
    let bin = install.join("bin");
    fs::write(bin.join(PROXY), b"reshade or so").unwrap();
    assert!(bundle_state(&install, None).proxy_foreign);
    let (zip, outer) = good_zip(&root, "0.3.1");
    let prep = prepare("en", &zip, &asset_name("0.3.1"), &outer).unwrap();
    assert_eq!(inst(&install, &prep, "v0.3.1", None, false).unwrap_err(), tr("en", "err.vise_proxy_foreign"));
    assert_eq!(tree(&bin), ["larp.exe", PROXY]);
    let rec = inst(&install, &prep, "v0.3.1", None, true).unwrap().record;
    assert!(rec.proxy_backup);
    assert_eq!(fs::read(bin.join(PROXY_BAK)).unwrap(), b"reshade or so");
    assert_eq!(fs::read_to_string(bin.join(PROXY)).unwrap(), "xinput1_4.dll 0.3.1");
    let lines = RefCell::new(Vec::new());
    let done = remove_bundle("en", &install, &rec, &|l| lines.borrow_mut().push(l.to_string())).unwrap();
    assert!(done.restored_proxy && done.kept.is_empty());
    assert_eq!(tree(&bin), ["larp.exe", PROXY]);
    assert_eq!(fs::read(bin.join(PROXY)).unwrap(), b"reshade or so");
}

#[test]
fn removal_deletes_recorded_files_and_keeps_user_changes() {
    let root = tmp("remove");
    let install = larp(&root);
    let bin = install.join("bin");
    let (zip, outer) = good_zip(&root, "0.3.1");
    let rec = inst(&install, &prepare("en", &zip, &asset_name("0.3.1"), &outer).unwrap(), "v0.3.1", None, false).unwrap().record;
    fs::write(bin.join("scripts").join("vise_trainer.luau"), b"mine").unwrap();
    fs::write(bin.join("plugins").join("vise-mnk.ini"), b"user settings, never recorded").unwrap();
    let done = remove_bundle("en", &install, &rec, &no_line).unwrap();
    assert_eq!(done.kept, ["scripts/vise_trainer.luau"]);
    // every recorded file went, the trainer's unchanged copy in scripts\.disabled\ too
    assert_eq!(done.removed.len(), INSTALLED.len() + 1);
    assert_eq!(tree(&bin), ["larp.exe", "plugins/vise-mnk.ini", "scripts/vise_trainer.luau"]);
    // emptied folders are gone, bin\ stays
    assert!(!bin.join("profiles").exists() && !bin.join("licenses").exists() && !bin.join("mods").exists());
    assert!(bin.is_dir());
}

#[test]
fn the_switch_renames_the_proxy() {
    let root = tmp("switch");
    let install = larp(&root);
    let bin = install.join("bin");
    let (zip, outer) = good_zip(&root, "0.3.1");
    let prep = prepare("en", &zip, &asset_name("0.3.1"), &outer).unwrap();
    let rec = inst(&install, &prep, "v0.3.1", None, false).unwrap().record;
    set_enabled("en", &install, &rec, false).unwrap();
    assert!(!bin.join(PROXY).exists() && bin.join(PROXY_OFF).is_file());
    let st = bundle_state(&install, Some(&rec));
    assert!(st.installed && !st.enabled && st.disabled);
    set_enabled("en", &install, &rec, false).unwrap(); // already off: nothing to do
    set_enabled("en", &install, &rec, true).unwrap();
    assert!(bin.join(PROXY).is_file() && !bin.join(PROXY_OFF).exists());
    assert!(bundle_state(&install, Some(&rec)).enabled);
    // off again, then removed: the .off file goes too
    set_enabled("en", &install, &rec, false).unwrap();
    remove_bundle("en", &install, &rec, &no_line).unwrap();
    assert_eq!(tree(&bin), ["larp.exe"]);
    // a foreign proxy is never renamed
    fs::write(bin.join(PROXY), b"foreign").unwrap();
    assert!(set_enabled("en", &install, &rec, false).is_err());
    assert_eq!(fs::read(bin.join(PROXY)).unwrap(), b"foreign");
}

// ---------------------------------------------------------------- keep-list

#[test]
fn the_release_update_keep_list_has_the_recorded_bundle_files() {
    let root = tmp("keep");
    let install = larp(&root);
    let (zip, outer) = good_zip(&root, "0.3.1");
    let rec = inst(&install, &prepare("en", &zip, &asset_name("0.3.1"), &outer).unwrap(), "v0.3.1", None, false).unwrap().record;
    let mut st = crate::paths::LauncherState::default();
    assert!(kept_paths_in(&st, &install).is_empty());
    set_record(&mut st, &install, Some(rec));
    let kept = kept_paths_in(&st, &install);
    for p in [
        "bin/xinput1_4.dll",
        "bin/xinput1_4.dll.off",
        "bin/xinput1_4.dll.vise-bak",
        "bin/vise_core.dll",
        "bin/vise.ini",
        "bin/plugins/vise-luau.asi",
        "bin/scripts/reminder.luau",
    ] {
        assert!(kept.contains(p), "{p}");
    }
    assert!(!kept.contains("bin/larp.exe"));

    // a larp release zip that would write a recorded file leaves it alone
    fs::write(install.join("bin").join("vise.ini"), b"my settings").unwrap();
    let rel_zip = root.join("larp-update.zip");
    make_zip(
        &rel_zip,
        &[
            ("Larp/bin/larp.exe".into(), b"new exe".to_vec()),
            ("Larp/bin/vise.ini".into(), b"larp's".to_vec()),
            ("Larp/bin/other.txt".into(), b"o".to_vec()),
        ],
    );
    hooks::KEPT.with(|k| *k.borrow_mut() = Some(kept));
    let r = crate::install::install_zip("en", &install, &rel_zip, false, &no_line);
    hooks::KEPT.with(|k| *k.borrow_mut() = None);
    r.unwrap();
    assert_eq!(fs::read(install.join("bin").join("larp.exe")).unwrap(), b"new exe");
    assert_eq!(fs::read(install.join("bin").join("other.txt")).unwrap(), b"o");
    assert_eq!(fs::read(install.join("bin").join("vise.ini")).unwrap(), b"my settings");
}

#[test]
fn bundle_records_survive_launcher_json() {
    let root = tmp("json");
    let install = larp(&root);
    let rec = BundleRecord {
        tag: "v0.3.1".into(),
        files: vec![BundleFile { path: "vise.ini".into(), sha256: "ab".repeat(32) }],
        preserved: vec!["vise.ini".into()],
        proxy_backup: true,
        trainer_checked: true,
    };
    let mut st = crate::paths::LauncherState::default();
    set_record(&mut st, &install, Some(rec.clone()));
    let json = serde_json::to_string(&st).unwrap();
    let back: crate::paths::LauncherState = serde_json::from_str(&json).unwrap();
    assert_eq!(record_of(&back, &install), Some(rec));
    set_record(&mut st, &install, None);
    assert!(st.bundles.is_empty());
}

#[test]
fn texts_used_here_exist() {
    for key in ["err.vise_layout", "err.vise_proxy_foreign", "err.vise_switch_foreign", "err.vise_no_release"] {
        for lang in crate::i18n::LANGS {
            assert_ne!(tr(lang, key), key, "{lang}: {key}");
        }
    }
}

// ---------------------------------------------------------------- review fixes

#[test]
fn a_foreign_proxy_over_ours_is_treated_as_foreign() {
    let root = tmp("proxyover");
    let install = larp(&root);
    let bin = install.join("bin");
    let (zip, outer) = good_zip(&root, "0.3.1");
    let prep = prepare("en", &zip, &asset_name("0.3.1"), &outer).unwrap();
    let rec = inst(&install, &prep, "v0.3.1", None, false).unwrap().record;
    fs::write(bin.join(PROXY), b"another tool").unwrap();
    let st = bundle_state(&install, Some(&rec));
    assert!(st.proxy_foreign && !st.enabled);
    assert_eq!(inst(&install, &prep, "v0.3.1", Some(&rec), false).unwrap_err(), tr("en", "err.vise_proxy_foreign"));
    let rec2 = inst(&install, &prep, "v0.3.1", Some(&rec), true).unwrap().record;
    assert!(rec2.proxy_backup);
    assert_eq!(fs::read(bin.join(PROXY_BAK)).unwrap(), b"another tool");
    let done = remove_bundle("en", &install, &rec2, &no_line).unwrap();
    assert!(done.restored_proxy);
    assert_eq!(tree(&bin), ["larp.exe", PROXY]);
    assert_eq!(fs::read(bin.join(PROXY)).unwrap(), b"another tool");
}

#[test]
fn an_unrecorded_preserved_file_is_kept_quietly() {
    let root = tmp("preserved");
    let install = larp(&root);
    fs::write(install.join("bin").join("vise.ini"), b"from a manual install").unwrap();
    let (zip, outer) = good_zip(&root, "0.3.1");
    let done = inst(&install, &prepare("en", &zip, &asset_name("0.3.1"), &outer).unwrap(), "v0.3.1", None, false).unwrap();
    assert!(done.kept.is_empty());
    assert!(!done.record.files.iter().any(|f| f.path == "vise.ini"));
    assert_eq!(fs::read(install.join("bin").join("vise.ini")).unwrap(), b"from a manual install");
}

#[test]
fn removal_names_proxy_leftovers() {
    let root = tmp("leftover");
    let install = larp(&root);
    let bin = install.join("bin");
    fs::write(bin.join(PROXY), b"reshade").unwrap();
    let (zip, outer) = good_zip(&root, "0.3.1");
    let rec = inst(&install, &prepare("en", &zip, &asset_name("0.3.1"), &outer).unwrap(), "v0.3.1", None, true).unwrap().record;
    // our proxy changed: it stays, and so does the backup, both named
    fs::write(bin.join(PROXY), b"patched").unwrap();
    let done = remove_bundle("en", &install, &rec, &no_line).unwrap();
    assert!(!done.restored_proxy);
    assert!(done.kept.contains(&PROXY.to_string()) && done.kept.contains(&PROXY_BAK.to_string()), "{:?}", done.kept);
}

#[cfg(windows)]
#[test]
fn a_release_update_keeps_every_recorded_bundle_file_under_the_same_key() {
    let root = tmp("keepall");
    let install = larp(&root);
    let bin = install.join("bin");
    let (zip, outer) = good_zip(&root, "0.3.1");
    let prep = prepare("en", &zip, &asset_name("0.3.1"), &outer).unwrap();
    // the record goes into launcher.json under the folder as current() names it ...
    let st = RefCell::new(crate::paths::LauncherState::default());
    let save = |r: Option<&BundleRecord>| {
        set_record(&mut st.borrow_mut(), &install, r.cloned());
        Ok(())
    };
    install_bundle("en", &install, &prep, &Install { tag: "v0.3.1", old: None, confirm_proxy: false, save: &save }, &no_line).unwrap();
    let rec = record_of(&st.borrow(), &install).unwrap();
    // ... and install_zip may get it spelled otherwise (case, a trailing separator, `/`)
    let other = PathBuf::from(format!("{}\\", install.display().to_string().to_uppercase().replace('\\', "/")));
    assert_eq!(crate::source::install_key(&other), crate::source::install_key(&install));
    let kept = kept_paths_in(&st.borrow(), &other);
    assert_eq!(
        kept.len(),
        rec.files.len() + 3 + 2,
        "every file, plus .off, .pre-vise.bak and .vise-bak, plus the .disabled place of both top-level scripts"
    );
    assert!(kept.contains("bin/scripts/.disabled/vise_trainer.luau") && kept.contains("bin/scripts/.disabled/reminder.luau"));
    // a release zip that ships every recorded name (and larp.exe) leaves all of them alone
    let before: Vec<(String, Vec<u8>)> =
        rec.files.iter().map(|f| (f.path.clone(), fs::read(current_path(&bin, &f.path, Some(&rec))).unwrap())).collect();
    let mut entries: Vec<(String, Vec<u8>)> = rec.files.iter().map(|f| (format!("Larp/bin/{}", f.path), b"larp's".to_vec())).collect();
    entries.push(("Larp/bin/larp.exe".into(), b"new exe".to_vec()));
    let rel_zip = root.join("larp-full.zip");
    make_zip(&rel_zip, &entries);
    hooks::KEPT.with(|k| *k.borrow_mut() = Some(kept));
    let r = crate::install::install_zip("en", &other, &rel_zip, false, &no_line);
    hooks::KEPT.with(|k| *k.borrow_mut() = None);
    r.unwrap();
    assert_eq!(fs::read(bin.join("larp.exe")).unwrap(), b"new exe");
    for (path, bytes) in before {
        assert_eq!(fs::read(current_path(&bin, &path, Some(&rec))).unwrap(), bytes, "{path}");
    }
}

// ---------------------------------------------------------------- VISE launcher integration guide

#[test]
fn an_update_while_switched_off_updates_the_off_proxy_and_keeps_it_off() {
    let root = tmp("offupdate");
    let install = larp(&root);
    let bin = install.join("bin");
    let (zip, outer) = good_zip(&root, "0.3.1");
    let rec = inst(&install, &prepare("en", &zip, &asset_name("0.3.1"), &outer).unwrap(), "v0.3.1", None, false).unwrap().record;
    set_enabled("en", &install, &rec, false).unwrap();
    // another tool drops its own xinput1_4.dll while VISE is off
    fs::write(bin.join(PROXY), b"other tool").unwrap();
    let st = bundle_state(&install, Some(&rec));
    assert!(st.disabled && st.proxy_foreign);
    let (zip2, outer2) = good_zip(&root, "0.3.2");
    let rec2 = inst(&install, &prepare("en", &zip2, &asset_name("0.3.2"), &outer2).unwrap(), "v0.3.2", Some(&rec), false).unwrap().record;
    assert!(!rec2.proxy_backup);
    // the new proxy went to .off, the foreign one is untouched, no backup was made
    assert_eq!(fs::read_to_string(bin.join(PROXY_OFF)).unwrap(), "xinput1_4.dll 0.3.2");
    assert_eq!(fs::read(bin.join(PROXY)).unwrap(), b"other tool");
    assert!(!bin.join(PROXY_BAK).exists() && !bin.join(format!("{PROXY_OFF}.bak")).exists());
    assert_eq!(fs::read_to_string(bin.join("vise_core.dll")).unwrap(), "vise_core.dll 0.3.2");
    let st = bundle_state(&install, Some(&rec2));
    assert!(st.installed && st.disabled && !st.enabled && st.changed.is_empty());
    // switching on would clobber the foreign proxy: refused, nothing renamed
    assert_eq!(set_enabled("en", &install, &rec2, true).unwrap_err(), tr("en", "err.vise_switch_foreign"));
    assert_eq!(fs::read(bin.join(PROXY)).unwrap(), b"other tool");
    assert!(bin.join(PROXY_OFF).is_file());
    // once it is gone, on works and gives the updated proxy
    fs::remove_file(bin.join(PROXY)).unwrap();
    set_enabled("en", &install, &rec2, true).unwrap();
    assert_eq!(fs::read_to_string(bin.join(PROXY)).unwrap(), "xinput1_4.dll 0.3.2");
    assert!(bundle_state(&install, Some(&rec2)).enabled);
}

#[test]
fn a_foreign_proxy_is_backed_up_under_the_pre_vise_name_and_the_old_name_is_still_restored() {
    assert_eq!(PROXY_BAK, "xinput1_4.dll.pre-vise.bak");
    let root = tmp("oldbak");
    let install = larp(&root);
    let bin = install.join("bin");
    fs::write(bin.join(PROXY), b"reshade").unwrap();
    let (zip, outer) = good_zip(&root, "0.3.1");
    let rec = inst(&install, &prepare("en", &zip, &asset_name("0.3.1"), &outer).unwrap(), "v0.3.1", None, true).unwrap().record;
    assert_eq!(fs::read(bin.join(PROXY_BAK)).unwrap(), b"reshade");
    // as launcher 0.3.0 named it
    fs::rename(bin.join(PROXY_BAK), bin.join(PROXY_BAK_OLD)).unwrap();
    let done = remove_bundle("en", &install, &rec, &no_line).unwrap();
    assert!(done.restored_proxy);
    assert_eq!(tree(&bin), ["larp.exe", PROXY]);
    assert_eq!(fs::read(bin.join(PROXY)).unwrap(), b"reshade");
}

#[test]
fn third_party_plugins_survive_a_vise_update_and_removal() {
    let root = tmp("thirdparty");
    let install = larp(&root);
    let bin = install.join("bin");
    let (zip, outer) = good_zip(&root, "0.3.1");
    let rec = inst(&install, &prepare("en", &zip, &asset_name("0.3.1"), &outer).unwrap(), "v0.3.1", None, false).unwrap().record;
    fs::create_dir_all(bin.join("plugins").join(".disabled")).unwrap();
    fs::create_dir_all(bin.join("plugins").join("modmee_core")).unwrap();
    fs::write(bin.join("plugins").join("modmee.asi"), b"m").unwrap();
    fs::write(bin.join("plugins").join("modmee_core").join("modmee_core.dll"), b"c").unwrap();
    fs::write(bin.join("plugins").join(".disabled").join("other.asi"), b"o").unwrap();
    let (zip2, outer2) = good_zip(&root, "0.3.2");
    let rec2 = inst(&install, &prepare("en", &zip2, &asset_name("0.3.2"), &outer2).unwrap(), "v0.3.2", Some(&rec), false).unwrap().record;
    remove_bundle("en", &install, &rec2, &no_line).unwrap();
    assert_eq!(tree(&bin), ["larp.exe", "plugins/.disabled/other.asi", "plugins/modmee.asi", "plugins/modmee_core/modmee_core.dll"]);
}

// ---------------------------------------------------------------- scripts in scripts\.disabled\

/// A fresh install of 0.3.1 into a new larp folder under `root`: (install, bin, record).
fn fresh(root: &Path) -> (PathBuf, PathBuf, BundleRecord) {
    let install = larp(root);
    let (zip, outer) = good_zip(root, "0.3.1");
    let rec = inst(&install, &prepare("en", &zip, &asset_name("0.3.1"), &outer).unwrap(), "v0.3.1", None, false).unwrap().record;
    let bin = install.join("bin");
    (install, bin, rec)
}

fn prep_of(root: &Path, ver: &str) -> Prepared {
    let (zip, outer) = good_zip(root, ver);
    prepare("en", &zip, &asset_name(ver), &outer).unwrap()
}

#[test]
fn script_off_paths_are_only_for_top_level_scripts() {
    assert_eq!(script_off_rel("scripts/vise_trainer.luau").as_deref(), Some("scripts/.disabled/vise_trainer.luau"));
    assert_eq!(script_off_rel("Scripts/A.LUAU").as_deref(), Some("Scripts/.disabled/A.LUAU"));
    for rel in [
        "scripts/lib/util.luau",
        "scripts/examples/hello.luau",
        "scripts/readme.txt",
        "scripts/.disabled/x.luau",
        "mods/x.luau",
        "vise.ini",
    ] {
        assert_eq!(script_off_rel(rel), None, "{rel}");
    }
}

#[test]
fn a_fresh_install_puts_the_demo_trainer_off() {
    let root = tmp("trainer-fresh");
    let (install, bin, rec) = fresh(&root);
    assert!(!bin.join("scripts").join("vise_trainer.luau").exists());
    assert_eq!(
        fs::read_to_string(bin.join("scripts").join(".disabled").join("vise_trainer.luau")).unwrap(),
        "scripts/vise_trainer.luau 0.3.1"
    );
    // recorded under its own path, unchanged, and listed as off
    assert!(rec.files.iter().any(|f| f.path == TRAINER));
    assert!(bundle_state(&install, Some(&rec)).changed.is_empty());
    let scripts = crate::vise_scripts::list_scripts(&install, &[]);
    let names: Vec<_> = scripts.iter().map(|s| (s.name.as_str(), s.enabled)).collect();
    assert_eq!(names, [("reminder.luau", true), ("vise_trainer.luau", false)]);
    // a trainer the user already has (recorded by an earlier install, switched on) stays on
    crate::vise_scripts::set_script_enabled("en", &install, "vise_trainer.luau", true).unwrap();
    let done = inst(&install, &prep_of(&root, "0.3.2"), "v0.3.2", Some(&rec), false).unwrap();
    assert_eq!(fs::read_to_string(bin.join("scripts").join("vise_trainer.luau")).unwrap(), "scripts/vise_trainer.luau 0.3.2");
    assert!(!bin.join("scripts").join(".disabled").exists());
    assert!(done.kept.is_empty());
}

#[test]
fn the_unchanged_demo_trainer_is_switched_off_once_on_an_older_install() {
    let root = tmp("trainer-once");
    let (install, bin, fresh_rec) = fresh(&root);
    assert!(fresh_rec.trainer_checked, "this launcher's installs need no check");
    let on = bin.join("scripts").join("vise_trainer.luau");
    let off = bin.join("scripts").join(".disabled").join("vise_trainer.luau");
    // an older launcher's install: no mark, the shipped trainer on
    crate::vise_scripts::set_script_enabled("en", &install, "vise_trainer.luau", true).unwrap();
    let old = BundleRecord { trainer_checked: false, ..fresh_rec.clone() };
    let mut st = crate::paths::LauncherState::default();
    set_record(&mut st, &install, Some(old.clone()));
    // an update by this launcher leaves the check to come
    let done = inst(&install, &prep_of(&root, "0.3.2"), "v0.3.2", Some(&old), false).unwrap();
    assert!(!done.record.trainer_checked && on.is_file());
    set_record(&mut st, &install, Some(done.record.clone()));

    let saved = RefCell::new(None);
    let save = |s: &crate::paths::LauncherState| {
        *saved.borrow_mut() = Some(s.clone());
        Ok(())
    };
    assert!(trainer_off_once("en", &install, &mut st, &save).unwrap());
    assert!(!on.exists() && off.is_file());
    assert!(record_of(&st, &install).unwrap().trainer_checked);
    assert_eq!(saved.borrow().as_ref(), Some(&st));
    // the user turns it on again: it stays on
    crate::vise_scripts::set_script_enabled("en", &install, "vise_trainer.luau", true).unwrap();
    assert!(!trainer_off_once("en", &install, &mut st, &save).unwrap());
    assert!(on.is_file() && !off.exists());
    // the mark survives launcher.json
    let back: crate::paths::LauncherState = serde_json::from_str(&serde_json::to_string(&st).unwrap()).unwrap();
    assert!(record_of(&back, &install).unwrap().trainer_checked);
    // a record from before has no mark
    let json = r#"{"tag":"v0.3.1","files":[],"preserved":[],"proxy_backup":false}"#;
    assert!(!serde_json::from_str::<BundleRecord>(json).unwrap().trainer_checked);
}

#[test]
fn a_changed_demo_trainer_is_never_switched_off_and_a_failed_save_changes_nothing() {
    let root = tmp("trainer-once-changed");
    let (install, bin, rec) = fresh(&root);
    let on = bin.join("scripts").join("vise_trainer.luau");
    crate::vise_scripts::set_script_enabled("en", &install, "vise_trainer.luau", true).unwrap();
    let old = BundleRecord { trainer_checked: false, ..rec };
    let mut st = crate::paths::LauncherState::default();
    set_record(&mut st, &install, Some(old.clone()));
    // a failed save: the trainer is on again and nothing is marked
    let before = st.clone();
    assert_eq!(trainer_off_once("en", &install, &mut st, &|_| Err("disk full".into())).unwrap_err(), "disk full");
    assert!(on.is_file() && st == before);
    // edited by the user: stays on, only marked
    fs::write(&on, b"my trainer").unwrap();
    assert!(!trainer_off_once("en", &install, &mut st, &|_| Ok(())).unwrap());
    assert_eq!(fs::read(&on).unwrap(), b"my trainer");
    assert!(record_of(&st, &install).unwrap().trainer_checked);
    // no VISE record (VISE installed by hand): nothing to do
    let mut empty = crate::paths::LauncherState::default();
    assert!(!trainer_off_once("en", &install, &mut empty, &|_| panic!("nothing to save")).unwrap());
}

#[test]
fn an_update_keeps_switched_off_scripts_off() {
    let root = tmp("trainer-update");
    let (install, bin, rec) = fresh(&root);
    let scripts = bin.join("scripts");
    crate::vise_scripts::set_script_enabled("en", &install, "reminder.luau", false).unwrap();
    let done = inst(&install, &prep_of(&root, "0.3.2"), "v0.3.2", Some(&rec), false).unwrap();
    // the new versions go into .disabled\, no active copy comes back
    assert!(!scripts.join("vise_trainer.luau").exists() && !scripts.join("reminder.luau").exists());
    assert_eq!(fs::read_to_string(scripts.join(".disabled").join("vise_trainer.luau")).unwrap(), "scripts/vise_trainer.luau 0.3.2");
    assert_eq!(fs::read_to_string(scripts.join(".disabled").join("reminder.luau")).unwrap(), "scripts/reminder.luau 0.3.2");
    assert!(done.kept.is_empty());
    let st = bundle_state(&install, Some(&done.record));
    assert!(st.installed && st.changed.is_empty());
    assert!(!tree(&bin).iter().any(|p| p.ends_with(".vise-new") || p.ends_with(".vise-old")));
}

#[test]
fn a_changed_switched_off_script_stays_on_update_and_removal() {
    let root = tmp("trainer-changed");
    let (install, bin, rec) = fresh(&root);
    let off = bin.join("scripts").join(".disabled").join("vise_trainer.luau");
    fs::write(&off, b"my trainer").unwrap();
    assert_eq!(bundle_state(&install, Some(&rec)).changed, [TRAINER]);
    let done = inst(&install, &prep_of(&root, "0.3.2"), "v0.3.2", Some(&rec), false).unwrap();
    assert_eq!(done.kept, [TRAINER]);
    assert_eq!(fs::read(&off).unwrap(), b"my trainer");
    assert!(!bin.join("scripts").join("vise_trainer.luau").exists());
    // removal: the changed copy stays, the rest of VISE goes
    let removed = remove_bundle("en", &install, &done.record, &no_line).unwrap();
    assert_eq!(removed.kept, [TRAINER]);
    assert_eq!(tree(&bin), ["larp.exe", "scripts/.disabled/vise_trainer.luau"]);
}

#[test]
fn removal_finds_unchanged_scripts_in_either_place() {
    let root = tmp("trainer-remove");
    let (install, bin, rec) = fresh(&root);
    crate::vise_scripts::set_script_enabled("en", &install, "reminder.luau", false).unwrap();
    let removed = remove_bundle("en", &install, &rec, &no_line).unwrap();
    assert!(removed.kept.is_empty());
    assert!(removed.removed.contains(&TRAINER.to_string()) && removed.removed.contains(&"scripts/reminder.luau".to_string()));
    assert_eq!(tree(&bin), ["larp.exe"]);
    // a user's own script in .disabled\ is never touched
    let (install2, bin2, rec2) = fresh(&root.join("own"));
    fs::write(bin2.join("scripts").join(".disabled").join("mine.luau"), b"m").unwrap();
    remove_bundle("en", &install2, &rec2, &no_line).unwrap();
    assert_eq!(tree(&bin2), ["larp.exe", "scripts/.disabled/mine.luau"]);
}

#[test]
fn a_switched_off_script_dropped_by_the_new_version_goes_unless_changed() {
    let root = tmp("trainer-dropped");
    let (install, bin, rec) = fresh(&root);
    let files: Vec<(String, Vec<u8>)> = bundle_files("0.3.2").into_iter().filter(|(n, _)| n != TRAINER).collect();
    let (zip2, outer2) = build_zip(&root, "0.3.2", &files, &sums_of(&files, false));
    let done = inst(&install, &prepare("en", &zip2, &asset_name("0.3.2"), &outer2).unwrap(), "v0.3.2", Some(&rec), false).unwrap();
    assert!(done.kept.is_empty());
    assert!(!bin.join("scripts").join(".disabled").exists());
    assert!(!done.record.files.iter().any(|f| f.path == TRAINER));
}
