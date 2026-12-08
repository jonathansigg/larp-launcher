use super::*;
use crate::i18n::tr;
use std::io::Write;
use zip::write::SimpleFileOptions;

fn tmp(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("larp-launcher-mods-{}-{}", name, std::process::id()));
    let _ = fs::remove_dir_all(&d);
    fs::create_dir_all(&d).unwrap();
    d
}

/// A temp larp folder (`bin\larp.exe`) under `root`.
fn larp(root: &Path) -> PathBuf {
    let d = root.join("Larp");
    fs::create_dir_all(d.join("bin")).unwrap();
    fs::write(d.join("bin").join("larp.exe"), b"").unwrap();
    d
}

fn make_zip(path: &Path, entries: &[(&str, &[u8])]) {
    let mut w = zip::ZipWriter::new(fs::File::create(path).unwrap());
    let opt = SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
    for (name, data) in entries {
        w.start_file(*name, opt).unwrap();
        w.write_all(data).unwrap();
    }
    w.finish().unwrap();
}

fn ws() -> &'static ModEntry {
    find("worldsmith").unwrap()
}

fn mfg() -> &'static ModEntry {
    find("mfg-unlocker").unwrap()
}

fn no_line(_: &str) {}

fn dl<'a>(path: &'a Path, asset_name: &'a str, sums: Option<&'a str>) -> Downloaded<'a> {
    Downloaded { path, asset_name, sums }
}

fn files_in(dir: &Path) -> Vec<String> {
    let mut v: Vec<String> = fs::read_dir(dir).map(|es| es.flatten().map(|e| e.file_name().to_string_lossy().into_owned()).collect()).unwrap_or_default();
    v.sort();
    v
}

// ---------------------------------------------------------------- catalog

#[test]
fn catalog_is_sane() {
    assert_eq!(CATALOG.len(), 2);
    let ids: Vec<&str> = CATALOG.iter().map(|m| m.id).collect();
    assert_eq!(ids, ["worldsmith", "mfg-unlocker"]);
    for m in CATALOG {
        assert!(m.id.bytes().all(|b| b.is_ascii_lowercase() || b == b'-'), "{}", m.id);
        let (owner, repo) = m.owner_repo();
        assert!(!owner.is_empty() && !repo.is_empty() && !repo.contains('/'), "{}", m.repo);
        assert_eq!(m.url(), format!("https://github.com/{owner}/{repo}"));
        assert!(m.desc_key.starts_with("mods.desc_"), "{}", m.desc_key);
        let t = m.target();
        assert!(plain_name(t) && t.to_ascii_lowercase().ends_with(".dll"), "{t}");
        assert!(!t.eq_ignore_ascii_case("larp.exe"));
    }
    let w = ws();
    assert_eq!((w.name, w.repo, w.license), ("WorldSmith Trainer VI", "worldsmithh/WorldSmithTrainerVI", "GPL-3.0"));
    assert_eq!(w.recipe, Recipe::Dll { asset: "worldsmith.dll", target: "worldsmith.dll" });
    assert!(!w.nvidia_only && !w.experimental && w.own_name);
    let m = mfg();
    assert_eq!((m.name, m.repo, m.license), ("MFG Unlocker", "dashdogy/MFG-Unlocker", "MIT"));
    assert_eq!(
        m.recipe,
        Recipe::ZipDll { asset_prefix: "MFGUnlocker-v", dll: "MFGUnlocker.dll", target: "winmm.dll", sums: "SHA256SUMS.txt" }
    );
    assert!(m.nvidia_only && m.experimental && !m.own_name);
    assert!(find("other").is_none());
}

/// Each description key is a UI text in all five languages.
#[test]
fn catalog_descriptions_are_translated() {
    let ui = fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("ui").join("i18n.js")).unwrap();
    for m in CATALOG {
        assert_eq!(ui.matches(&format!("    \"{}\":", m.desc_key)).count(), crate::i18n::LANGS.len(), "{}", m.desc_key);
    }
}

// ---------------------------------------------------------------- releases

#[test]
fn worldsmith_release_from_the_fixture() {
    let rs = parse_releases(ws(), include_str!("../tests/fixtures/releases-worldsmith.json"));
    let tags: Vec<&str> = rs.iter().map(|r| r.tag.as_str()).collect();
    assert_eq!(tags, ["v2026.12.06", "v2026.12.05.3", "v2026.12.05.2", "v2026.12.05", "v2026.12.04.2", "v2026.12.04"]);
    let newest = &rs[0];
    assert_eq!(newest.asset.name, "worldsmith.dll");
    assert_eq!(newest.asset.size, 7007232);
    assert_eq!(newest.asset.url, "https://github.com/worldsmithh/WorldSmithTrainerVI/releases/download/v2026.12.06/worldsmith.dll");
    assert_eq!(newest.asset.sha256.as_deref(), Some("22cf7837a63690cd15a98936a4f34e43f55d41f9a28ca60094a5812e5ca3777c"));
    assert!(newest.sums.is_none());
    // never the zip, the scripts or anything else of the release
    assert!(rs.iter().all(|r| r.asset.name == "worldsmith.dll"));
}

#[test]
fn mfg_release_from_the_fixture() {
    let rs = parse_releases(mfg(), include_str!("../tests/fixtures/releases-mfg-unlocker.json"));
    let tags: Vec<&str> = rs.iter().map(|r| r.tag.as_str()).collect();
    // the older RTXMFG / Universal zips are other packages: not offered
    assert_eq!(tags, ["v1.7.3", "v1.7.2", "v1.7.1", "v1.7.0", "v1.6.1", "v1.6.0", "v1.5.0-hotfix.1", "v1.5.0"]);
    let newest = &rs[0];
    assert_eq!(newest.asset.name, "MFGUnlocker-v1.7.3.zip");
    assert_eq!(newest.asset.size, 5365303);
    assert_eq!(newest.asset.sha256.as_deref(), Some("004a22747fd00aa0ea906b5d9a6f2f7ef35578631b7f3849da73cba811cd1222"));
    assert!(newest.asset.url.starts_with("https://github.com/dashdogy/MFG-Unlocker/releases/download/v1.7.3/"));
    let sums = newest.sums.as_ref().unwrap();
    assert_eq!((sums.name.as_str(), sums.size), ("SHA256SUMS.txt", 171));
    assert!(sums.sha256.is_some());
    assert_eq!(rs[6].asset.name, "MFGUnlocker-v1.5.0-hotfix.1.zip");
}

#[test]
fn drafts_prereleases_and_broken_json_are_left_out() {
    let rel = |tag: &str, draft: bool, pre: bool, date: &str| {
        format!(
            r#"{{"tag_name":"{tag}","draft":{draft},"prerelease":{pre},"published_at":"{date}","assets":[{{"name":"worldsmith.dll","size":5,"browser_download_url":"https://github.com/x/y/releases/download/{tag}/worldsmith.dll","digest":"sha256:AB"}}]}}"#
        )
    };
    let json = format!(
        "[{},{},{},{}]",
        rel("v3", true, false, "2026-03-01T00:00:00Z"),
        rel("v2", false, true, "2026-02-01T00:00:00Z"),
        rel("v1", false, false, "2026-01-01T00:00:00Z"),
        rel("v0", false, false, "2025-01-01T00:00:00Z"),
    );
    let rs = parse_releases(ws(), &json);
    assert_eq!(rs.iter().map(|r| r.tag.as_str()).collect::<Vec<_>>(), ["v1", "v0"]);
    assert_eq!(rs[0].asset.sha256.as_deref(), Some("ab"));
    assert!(parse_releases(ws(), "not json").is_empty());
    assert!(parse_releases(ws(), "{}").is_empty());
    // at most 30, newest first even when the API's order is not
    let many: Vec<String> = (0..40).map(|i| rel(&format!("v{i}"), false, false, &format!("2026-01-{:02}T00:00:00Z", (i % 28) + 1))).collect();
    let rs = parse_releases(ws(), &format!("[{}]", many.join(",")));
    assert_eq!(rs.len(), MAX_RELEASES);
    assert!(rs.windows(2).all(|w| w[0].published >= w[1].published));
    // an asset under an odd name never matches
    let odd = r#"[{"tag_name":"v1","published_at":"2026-01-01T00:00:00Z","assets":[{"name":"..\\MFGUnlocker-v1.zip","size":1,"browser_download_url":"https://github.com/a","digest":null}]}]"#;
    assert!(parse_releases(mfg(), odd).is_empty());
}

#[test]
fn sums_file_lines() {
    let text = "\u{feff}004A22747FD00AA0EA906B5D9A6F2F7EF35578631B7F3849DA73CBA811CD1222  MFGUnlocker-v1.7.3.zip\n\
                ae31d1d40ad47c017e7a61c94b40ee828475ebc544bf4a84711c70b7fa46db7c *MFGUnlocker.dll\r\n\
                nonsense line\n";
    let s = parse_sums(text);
    assert_eq!(s.len(), 2);
    assert_eq!(s["mfgunlocker-v1.7.3.zip"], "004a22747fd00aa0ea906b5d9a6f2f7ef35578631b7f3849da73cba811cd1222");
    assert_eq!(s["mfgunlocker.dll"], "ae31d1d40ad47c017e7a61c94b40ee828475ebc544bf4a84711c70b7fa46db7c");
}

// ---------------------------------------------------------------- checks

#[test]
fn nvidia_only_is_refused_on_amd() {
    let refused = Err(trf("de", "err.mod_nvidia_only", &[("name", "MFG Unlocker")]));
    assert_eq!(gpu_check("de", mfg(), Some(Vendor::Amd)), refused);
    assert_eq!(gpu_check("de", mfg(), Some(Vendor::Intel)), refused);
    assert_eq!(gpu_check("de", mfg(), Some(Vendor::Nvidia)), Ok(()));
    // no GPU detected: not refused (the badge still says NVIDIA only)
    assert_eq!(gpu_check("de", mfg(), None), Ok(()));
    assert_eq!(gpu_check("de", ws(), Some(Vendor::Amd)), Ok(()));
}

#[test]
fn a_mod_is_never_installed_without_a_sha256() {
    let mut a = Asset { name: "worldsmith.dll".into(), url: String::new(), size: 1, sha256: None };
    assert_eq!(need_checksum("en", &a), Err(trf("en", "err.mod_no_checksum", &[("name", "worldsmith.dll")])));
    a.sha256 = Some("ab".into());
    assert_eq!(need_checksum("en", &a), Ok(()));
}

// ---------------------------------------------------------------- zip

#[test]
fn mfg_zip_gives_only_the_dll() {
    let root = tmp("zip");
    let z = root.join("MFGUnlocker-v9.zip");
    make_zip(&z, &[("readme.txt", b"r"), ("MFGUnlocker-v9/sub/MFGUnlocker.dll", b"DLL"), ("MFGUnlocker-v9/version.dll", b"other")]);
    assert_eq!(dll_from_zip("en", &z, "MFGUnlocker.dll").unwrap(), b"DLL");
    // the real layout: the DLL alone at the top
    make_zip(&z, &[("MFGUnlocker.dll", b"top")]);
    assert_eq!(dll_from_zip("en", &z, "mfgunlocker.dll").unwrap(), b"top");
    // missing, twice
    make_zip(&z, &[("RTXMFG.dll", b"x")]);
    assert_eq!(dll_from_zip("en", &z, "MFGUnlocker.dll"), Err(trf("en", "err.mod_zip_no_dll", &[("dll", "MFGUnlocker.dll")])));
    make_zip(&z, &[("a/MFGUnlocker.dll", b"1"), ("b/MFGUnlocker.dll", b"2")]);
    assert_eq!(dll_from_zip("en", &z, "MFGUnlocker.dll"), Err(trf("en", "err.mod_zip_many", &[("dll", "MFGUnlocker.dll")])));
    // not a zip
    fs::write(&z, b"no zip").unwrap();
    assert!(dll_from_zip("en", &z, "MFGUnlocker.dll").is_err());
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn a_zip_slip_entry_refuses_the_whole_zip() {
    let root = tmp("slip");
    let install = larp(&root);
    let z = root.join("MFGUnlocker-v9.zip");
    for evil in ["../winmm.dll", "/abs/x.dll", "a/../../x.dll", "C:/x.dll"] {
        make_zip(&z, &[("MFGUnlocker.dll", b"DLL"), (evil, b"evil")]);
        let e = dll_from_zip("en", &z, "MFGUnlocker.dll").unwrap_err();
        assert_eq!(e, trf("en", "err.zip_unsafe", &[("name", evil)]), "{evil}");
        let r = install_downloaded("en", &install, mfg(), None, "v9", &dl(&z, "MFGUnlocker-v9.zip", None), &no_line);
        assert!(r.is_err(), "{evil}");
        assert!(!install.join("mods").join("winmm.dll").exists());
        assert!(!root.join("winmm.dll").exists() && !root.join("x.dll").exists());
    }
    let _ = fs::remove_dir_all(&root);
}

// ---------------------------------------------------------------- install

#[test]
fn worldsmith_installs_into_mods_and_is_recorded() {
    let root = tmp("ws-install");
    let install = larp(&root);
    let file = root.join("worldsmith.dll");
    fs::write(&file, b"worldsmith v1").unwrap();
    let lines = std::cell::RefCell::new(Vec::new());
    let rec = install_downloaded("de", &install, ws(), None, "v2026.12.06", &dl(&file, "worldsmith.dll", None), &|l| {
        lines.borrow_mut().push(l.to_string())
    })
    .unwrap();
    let target = install.join("mods").join("worldsmith.dll");
    assert_eq!(fs::read(&target).unwrap(), b"worldsmith v1");
    assert_eq!(files_in(&install.join("mods")), ["worldsmith.dll"], "no temp file left");
    assert_eq!(rec, ModRecord { tag: "v2026.12.06".into(), files: vec![ModFile { name: "worldsmith.dll".into(), sha256: sha256_hex(b"worldsmith v1") }] });
    assert_eq!(*lines.borrow(), [trf("de", "msg.mod_write", &[("file", "mods\\worldsmith.dll")])]);
    // the record goes into launcher.json's state per install key, and back
    let mut st = crate::paths::LauncherState::default();
    crate::paths::set_mod_record(&mut st, &install, "worldsmith", Some(rec.clone()));
    let json = serde_json::to_string(&st).unwrap();
    let back: crate::paths::LauncherState = serde_json::from_str(&json).unwrap();
    assert_eq!(crate::paths::mod_record(&back, &install, "worldsmith"), Some(rec.clone()));
    let state = mod_state(&install, ws(), Some(&rec));
    assert_eq!(state, ModState { installed: true, tag: Some("v2026.12.06".into()), manual: false, changed: vec![] });
    // an update replaces it
    fs::write(&file, b"worldsmith v2").unwrap();
    let rec2 = install_downloaded("de", &install, ws(), Some(&rec), "v2026.12.07", &dl(&file, "worldsmith.dll", None), &no_line).unwrap();
    assert_eq!(fs::read(&target).unwrap(), b"worldsmith v2");
    assert_eq!(rec2.tag, "v2026.12.07");
    // forgetting the record
    crate::paths::set_mod_record(&mut st, &install, "worldsmith", None);
    assert!(st.mods.is_empty());
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn mfg_installs_as_winmm_dll_checked_against_sha256sums() {
    let root = tmp("mfg-install");
    let install = larp(&root);
    let z = root.join("MFGUnlocker-v9.zip");
    make_zip(&z, &[("MFGUnlocker.dll", b"MFG"), ("docs/readme.md", b"r")]);
    let zip_sha = sha256_file(&z).unwrap();
    let sums = format!("{}  MFGUnlocker-v9.zip\n{}  MFGUnlocker.dll\n", zip_sha.to_uppercase(), sha256_hex(b"MFG").to_uppercase());
    let rec = install_downloaded("en", &install, mfg(), None, "v9", &dl(&z, "MFGUnlocker-v9.zip", Some(&sums)), &no_line).unwrap();
    assert_eq!(files_in(&install.join("mods")), ["winmm.dll"], "only the DLL, as winmm.dll");
    assert_eq!(fs::read(install.join("mods").join("winmm.dll")).unwrap(), b"MFG");
    assert_eq!(rec.files, [ModFile { name: "winmm.dll".into(), sha256: sha256_hex(b"MFG") }]);
    assert!(!install.join("bin").join("winmm.dll").exists(), "never beside larp.exe");
    // the zip does not match the list: nothing changes
    let bad = format!("{}  MFGUnlocker-v9.zip\n", "0".repeat(64));
    fs::remove_file(install.join("mods").join("winmm.dll")).unwrap();
    let e = install_downloaded("en", &install, mfg(), None, "v9", &dl(&z, "MFGUnlocker-v9.zip", Some(&bad)), &no_line);
    assert_eq!(e, Err(trf("en", "err.mod_sums", &[("name", "MFGUnlocker-v9.zip")])));
    // a list without the zip is no proof either
    let e = install_downloaded("en", &install, mfg(), None, "v9", &dl(&z, "MFGUnlocker-v9.zip", Some("")), &no_line);
    assert!(e.is_err());
    // the DLL does not match the list
    let bad_dll = format!("{zip_sha}  MFGUnlocker-v9.zip\n{}  MFGUnlocker.dll\n", "1".repeat(64));
    let e = install_downloaded("en", &install, mfg(), None, "v9", &dl(&z, "MFGUnlocker-v9.zip", Some(&bad_dll)), &no_line);
    assert_eq!(e, Err(trf("en", "err.mod_sums", &[("name", "MFGUnlocker.dll")])));
    assert!(!install.join("mods").join("winmm.dll").exists());
    // without a list (an older release): the zip's digest was checked by the download
    install_downloaded("en", &install, mfg(), None, "v9", &dl(&z, "MFGUnlocker-v9.zip", None), &no_line).unwrap();
    assert!(install.join("mods").join("winmm.dll").is_file());
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn a_foreign_winmm_dll_is_never_overwritten() {
    let root = tmp("foreign");
    let install = larp(&root);
    let mods = install.join("mods");
    fs::create_dir_all(&mods).unwrap();
    fs::write(mods.join("winmm.dll"), b"another mod").unwrap();
    let z = root.join("MFGUnlocker-v9.zip");
    make_zip(&z, &[("MFGUnlocker.dll", b"MFG")]);
    let foreign: Result<(), String> = Err(trf("de", "err.mod_foreign_file", &[("file", "mods\\winmm.dll")]));
    assert_eq!(target_check("de", &install, mfg(), None), foreign);
    let e = install_downloaded("de", &install, mfg(), None, "v9", &dl(&z, "MFGUnlocker-v9.zip", None), &no_line);
    assert_eq!(e.err(), foreign.clone().err());
    assert_eq!(fs::read(mods.join("winmm.dll")).unwrap(), b"another mod");
    // not shown as MFG Unlocker either: it is one of the other files
    assert_eq!(mod_state(&install, mfg(), None), ModState::default());
    assert_eq!(other_mod_files(&install, &[]), ["winmm.dll"]);
    // ours (recorded, unchanged): an update may replace it
    fs::remove_file(mods.join("winmm.dll")).unwrap();
    let rec = install_downloaded("de", &install, mfg(), None, "v9", &dl(&z, "MFGUnlocker-v9.zip", None), &no_line).unwrap();
    assert_eq!(target_check("de", &install, mfg(), Some(&rec)), Ok(()));
    install_downloaded("de", &install, mfg(), Some(&rec), "v10", &dl(&z, "MFGUnlocker-v9.zip", None), &no_line).unwrap();
    // ours but changed since (replaced by hand): refused
    fs::write(mods.join("winmm.dll"), b"changed").unwrap();
    assert_eq!(target_check("de", &install, mfg(), Some(&rec)), foreign);
    // a folder under the name is refused for any mod
    fs::remove_file(mods.join("winmm.dll")).unwrap();
    fs::create_dir(mods.join("winmm.dll")).unwrap();
    assert!(target_check("de", &install, mfg(), Some(&rec)).is_err());
    fs::create_dir(mods.join("worldsmith.dll")).unwrap();
    assert!(target_check("de", &install, ws(), None).is_err());
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn mods_must_be_a_plain_folder() {
    let root = tmp("modsdir");
    let install = larp(&root);
    fs::write(install.join("mods"), b"a file").unwrap();
    let file = root.join("worldsmith.dll");
    fs::write(&file, b"w").unwrap();
    let e = install_downloaded("en", &install, ws(), None, "v1", &dl(&file, "worldsmith.dll", None), &no_line);
    assert_eq!(e, Err(trf("en", "err.mod_dir", &[("p", &install.join("mods").display().to_string())])));
    let _ = fs::remove_dir_all(&root);
}

// ---------------------------------------------------------------- delete and state

#[test]
fn delete_removes_only_recorded_unchanged_files() {
    let root = tmp("delete");
    let install = larp(&root);
    let mods = install.join("mods");
    let file = root.join("worldsmith.dll");
    fs::write(&file, b"w").unwrap();
    let rec = install_downloaded("en", &install, ws(), None, "v1", &dl(&file, "worldsmith.dll", None), &no_line).unwrap();
    fs::write(mods.join("other.asi"), b"o").unwrap();
    fs::write(mods.join("worldsmith.ini"), b"cfg").unwrap();
    let lines = std::cell::RefCell::new(Vec::new());
    let d = delete("en", &install, ws(), Some(&rec), &|l| lines.borrow_mut().push(l.to_string())).unwrap();
    assert_eq!(d, Deleted { removed: vec!["worldsmith.dll".into()], kept: vec![] });
    assert_eq!(*lines.borrow(), [trf("en", "msg.mod_removed", &[("file", "mods\\worldsmith.dll")])]);
    assert_eq!(files_in(&mods), ["other.asi", "worldsmith.ini"], "nothing else touched");
    // a changed file is kept and reported
    let rec = install_downloaded("en", &install, ws(), None, "v1", &dl(&file, "worldsmith.dll", None), &no_line).unwrap();
    fs::write(mods.join("worldsmith.dll"), b"edited").unwrap();
    assert_eq!(mod_state(&install, ws(), Some(&rec)).changed, ["worldsmith.dll"]);
    let d = delete("en", &install, ws(), Some(&rec), &no_line).unwrap();
    assert_eq!(d, Deleted { removed: vec![], kept: vec!["worldsmith.dll".into()] });
    assert_eq!(fs::read(mods.join("worldsmith.dll")).unwrap(), b"edited");
    // a record pointing outside mods\ (a hand-edited launcher.json) is ignored
    let outside = ModRecord { tag: "v1".into(), files: vec![ModFile { name: "..\\bin\\larp.exe".into(), sha256: sha256_hex(b"") }] };
    fs::remove_file(mods.join("worldsmith.dll")).unwrap();
    assert_eq!(mod_state(&install, ws(), Some(&outside)), ModState::default());
    assert_eq!(delete("en", &install, ws(), Some(&outside), &no_line), Err(trf("en", "err.mod_not_installed", &[("name", "WorldSmith Trainer VI")])));
    assert!(install.join("bin").join("larp.exe").is_file());
    // nothing there at all
    assert!(delete("en", &install, mfg(), None, &no_line).is_err());
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn a_manual_worldsmith_dll_is_detected_and_can_be_deleted() {
    let root = tmp("manual");
    let install = larp(&root);
    let mods = install.join("mods");
    fs::create_dir_all(&mods).unwrap();
    assert_eq!(mod_state(&install, ws(), None), ModState::default());
    fs::write(mods.join("WorldSmith.dll"), b"by hand").unwrap();
    fs::write(mods.join("winmm.dll"), b"by hand").unwrap();
    let st = mod_state(&install, ws(), None);
    assert_eq!(st, ModState { installed: true, tag: None, manual: true, changed: vec![] });
    // a recorded install whose file is gone is not installed
    let gone = ModRecord { tag: "v1".into(), files: vec![ModFile { name: "worldsmith.dll".into(), sha256: "00".into() }] };
    fs::remove_file(mods.join("WorldSmith.dll")).unwrap();
    assert_eq!(mod_state(&install, ws(), Some(&gone)), ModState::default());
    fs::write(mods.join("worldsmith.dll"), b"by hand").unwrap();
    let manual = mod_state(&install, ws(), None);
    // the others line leaves the manual worldsmith.dll out, but not the winmm.dll
    let managed = managed_names(ws(), &manual, None);
    assert_eq!(other_mod_files(&install, &managed), ["winmm.dll"]);
    // an install may replace a manual worldsmith.dll (the mod's own name)
    assert_eq!(target_check("en", &install, ws(), None), Ok(()));
    let d = delete("en", &install, ws(), None, &no_line).unwrap();
    assert_eq!(d.removed, ["worldsmith.dll"]);
    assert_eq!(files_in(&mods), ["winmm.dll"]);
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn other_mod_files_lists_dll_and_asi_only() {
    let root = tmp("others");
    let install = larp(&root);
    assert!(other_mod_files(&install, &[]).is_empty(), "no mods folder");
    let mods = install.join("mods");
    fs::create_dir_all(mods.join("sub.dll")).unwrap();
    for f in ["b.ASI", "a.dll", "notes.txt", "a.ini", "winmm.dll"] {
        fs::write(mods.join(f), b"x").unwrap();
    }
    assert_eq!(other_mod_files(&install, &[]), ["a.dll", "b.ASI", "winmm.dll"]);
    assert_eq!(other_mod_files(&install, &["WINMM.dll".to_string()]), ["a.dll", "b.ASI"]);
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn a_broken_mod_record_does_not_cost_the_rest_of_launcher_json() {
    let json = r#"{"lang":"de","mods":{"k1":{"worldsmith":{"tag":"v1","files":[{"name":"worldsmith.dll","sha256":"ab"}]},"mfg-unlocker":{"tag":5}},"k2":7}}"#;
    let st: crate::paths::LauncherState = serde_json::from_str(json).unwrap();
    assert_eq!(st.lang.as_deref(), Some("de"));
    assert_eq!(st.mods.len(), 1);
    assert_eq!(st.mods["k1"].keys().collect::<Vec<_>>(), ["worldsmith"]);
    // no mods: the key is not written at all
    let plain = serde_json::to_string(&crate::paths::LauncherState::default()).unwrap();
    assert!(!plain.contains("mods"), "{plain}");
}

#[test]
fn texts_used_here_exist() {
    for key in ["err.mod_dir", "err.mod_foreign_file", "msg.mod_write"] {
        assert_ne!(tr("en", key), key);
    }
}

// ---------------------------------------------------------------- live

/// Downloads each mod's newest asset from GitHub into a temp folder and checks its sha256 (the
/// download does), then installs it into a temp larp folder. Network: run with `--ignored`.
#[test]
#[ignore]
fn live_download_and_verify_each_mod() {
    let root = tmp("live");
    let install = larp(&root);
    let get = |url: &str| -> String {
        ureq::get(url)
            .set("Accept", "application/vnd.github+json")
            .set("User-Agent", "larp-launcher-test")
            .call()
            .unwrap()
            .into_string()
            .unwrap()
    };
    let never = std::sync::atomic::AtomicBool::new(false);
    for m in CATALOG {
        let json = get(&format!("https://api.github.com/repos/{}/releases?per_page=50", m.repo));
        let rs = parse_releases(m, &json);
        let r = rs.first().unwrap_or_else(|| panic!("{}: no release", m.id));
        need_checksum("en", &r.asset).unwrap();
        let file = root.join(&r.asset.name);
        crate::install::download("en", &r.asset, &file, &|_, _| {}, &never).unwrap();
        assert_eq!(Some(sha256_file(&file).unwrap()), r.asset.sha256);
        let sums = r.sums.as_ref().map(|a| {
            let p = root.join(&a.name);
            crate::install::download("en", a, &p, &|_, _| {}, &never).unwrap();
            fs::read_to_string(&p).unwrap()
        });
        let rec = install_downloaded("en", &install, m, None, &r.tag, &dl(&file, &r.asset.name, sums.as_deref()), &|l| println!("{l}")).unwrap();
        assert_eq!(rec.files[0].name, m.target());
        println!("{} {} ok: {}", m.id, r.tag, rec.files[0].sha256);
    }
    assert_eq!(files_in(&install.join("mods")), ["winmm.dll", "worldsmith.dll"]);
    let _ = fs::remove_dir_all(&root);
}
