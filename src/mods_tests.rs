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

fn no_save(_: Option<&ModRecord>) -> Result<(), String> {
    Ok(())
}

/// `install_downloaded` without a repair, with a record store that always works.
fn inst(
    lang: &str,
    install: &Path,
    entry: &ModEntry,
    rec: Option<&ModRecord>,
    tag: &str,
    d: &Downloaded,
    on_line: &dyn Fn(&str),
) -> Result<ModRecord, String> {
    install_downloaded(lang, install, entry, tag, d, &Recording { old: rec, repair: false, save: &no_save }, on_line)
}

/// `target_check` without a repair.
fn tc(lang: &str, install: &Path, entry: &ModEntry, rec: Option<&ModRecord>) -> Result<(), String> {
    target_check(lang, install, entry, rec, false)
}

fn files_in(dir: &Path) -> Vec<String> {
    let mut v: Vec<String> =
        fs::read_dir(dir).map(|es| es.flatten().map(|e| e.file_name().to_string_lossy().into_owned()).collect()).unwrap_or_default();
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
        assert_eq!(crate::modhost::parse_input("en", &m.url()).as_deref(), Ok(m.repo), "{}", m.id);
        assert!(m.desc_key.starts_with("mods.desc_"), "{}", m.desc_key);
        let t = m.target();
        assert!(plain_name(t) && t.to_ascii_lowercase().ends_with(".dll"), "{t}");
        assert!(!t.eq_ignore_ascii_case("larp.exe"));
    }
    let w = ws();
    assert_eq!((w.name, w.repo, w.license), ("WorldSmith Trainer VI", "gitlab.com/WorldSmithVI/WorldSmithTrainerVI", "GPL-3.0"));
    assert_eq!(w.recipe, Recipe::Dll { asset: "worldsmith.dll", target: "worldsmith.dll" });
    assert!(!w.nvidia_only && !w.experimental && w.own_name);
    assert_eq!((w.dir, w.menu_key, w.shown_target().as_str()), (MODS_DIR, None, "mods\\worldsmith.dll"));
    let m = mfg();
    assert_eq!((m.name, m.repo, m.license), ("MFG Unlocker", "dashdogy/MFG-Unlocker", "MIT"));
    assert_eq!(
        m.recipe,
        Recipe::ZipDll { asset_prefix: "MFGUnlocker-v", dll: "MFGUnlocker.dll", target: "winmm.dll", sums: "SHA256SUMS.txt" }
    );
    assert!(m.nvidia_only && m.experimental && !m.own_name);
    // larp loads it from <larp-root>\mfg\winmm.dll while menu_style.ini mfg_unlocker is 1
    assert_eq!((m.dir, m.menu_key, m.shown_target().as_str()), (MFG_DIR, Some("mfg_unlocker"), "mfg\\winmm.dll"));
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

fn ws_at_gitlab() -> String {
    crate::modhost::github_shape(
        crate::modhost::Forge::GitLab,
        "gitlab.com",
        include_str!("../tests/fixtures/releases-worldsmith-gitlab.json"),
    )
    .unwrap()
}

/// Its releases at the new home, where the list names neither a size nor a digest.
#[test]
fn worldsmith_release_from_gitlab() {
    let json = ws_at_gitlab();
    let rs = parse_releases(ws(), &json);
    assert_eq!(rs.iter().map(|r| r.tag.as_str()).collect::<Vec<_>>(), ["v2026.12.10.3"]);
    assert_eq!(need_checksum("en", &rs[0].asset), Ok(()));
    // without the sum in its notes it is not offered
    assert!(parse_releases(ws(), &json.replace("sha256:", "")).is_empty());
}

/// A copy installed from the old address (launcher.json of an older launcher) is recognised and
/// gets the new home's release as an update.
#[test]
fn a_worldsmith_installed_from_github_is_updated_from_gitlab() {
    let root = tmp("moved");
    let install = larp(&root);
    let file = root.join("worldsmith.dll");
    fs::write(&file, b"old").unwrap();
    let rec = inst("en", &install, ws(), None, "v2026.12.06", &dl(&file, "worldsmith.dll", None), &no_line).unwrap();
    let key = crate::source::install_key(&install);
    let old = serde_json::json!({ "lang": "en", "mods": { key: { "worldsmith": rec } } });
    let st: crate::paths::LauncherState = serde_json::from_value(old).unwrap();
    let rec = crate::paths::mod_record(&st, &install, "worldsmith").unwrap();
    let state = mod_state(&install, ws(), Some(&rec));
    assert_eq!((state.installed, state.manual, state.tag.as_deref()), (true, false, Some("v2026.12.06")));
    let item = crate::custom_mods::UpdateItem {
        id: "worldsmith".into(),
        repo: ws().repo.into(),
        forge: None,
        installed: state.tag,
        rule: crate::custom_mods::Rule::Curated(ws()),
    };
    let rows = crate::custom_mods::check_updates(&[item], &mut |_| Ok(ws_at_gitlab()));
    assert_eq!((rows[0].latest.as_deref(), rows[0].update), (Some("v2026.12.10.3"), true));
    // the update replaces the recorded file and nothing else
    fs::write(install.join("mods").join("worldsmith.ini"), b"mine").unwrap();
    fs::write(&file, b"new").unwrap();
    inst("en", &install, ws(), Some(&rec), "v2026.12.10.3", &dl(&file, "worldsmith.dll", None), &no_line).unwrap();
    assert_eq!(files_in(&install.join("mods")), ["worldsmith.dll", "worldsmith.ini"]);
    assert_eq!(fs::read(install.join("mods").join("worldsmith.dll")).unwrap(), b"new");
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn mfg_release_from_the_fixture() {
    let rs = parse_releases(mfg(), include_str!("../tests/fixtures/releases-mfg-unlocker.json"));
    let tags: Vec<&str> = rs.iter().map(|r| r.tag.as_str()).collect();
    // the older RTXMFG / Universal zips are other packages, and `MFGUnlocker-v1.5.0-hotfix.1.zip`
    // is not `MFGUnlocker-v<digits and dots>.zip`: not offered
    assert_eq!(tags, ["v1.7.3", "v1.7.2", "v1.7.1", "v1.7.0", "v1.6.1", "v1.6.0", "v1.5.0"]);
    let newest = &rs[0];
    assert_eq!(newest.asset.name, "MFGUnlocker-v1.7.3.zip");
    assert_eq!(newest.asset.size, 5365303);
    assert_eq!(newest.asset.sha256.as_deref(), Some("004a22747fd00aa0ea906b5d9a6f2f7ef35578631b7f3849da73cba811cd1222"));
    assert!(newest.asset.url.starts_with("https://github.com/dashdogy/MFG-Unlocker/releases/download/v1.7.3/"));
    let sums = newest.sums.as_ref().unwrap();
    assert_eq!((sums.name.as_str(), sums.size), ("SHA256SUMS.txt", 171));
    assert!(sums.sha256.is_some());
    assert_eq!(rs[6].asset.name, "MFGUnlocker-v1.5.0.zip");
    assert!(rs.iter().all(|r| r.asset.sha256.is_some()));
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
    let many: Vec<String> =
        (0..40).map(|i| rel(&format!("v{i}"), false, false, &format!("2026-01-{:02}T00:00:00Z", (i % 28) + 1))).collect();
    let rs = parse_releases(ws(), &format!("[{}]", many.join(",")));
    assert_eq!(rs.len(), MAX_RELEASES);
    assert!(rs.windows(2).all(|w| w[0].published >= w[1].published));
    // an asset under an odd name never matches
    let odd = r#"[{"tag_name":"v1","published_at":"2026-01-01T00:00:00Z","assets":[{"name":"..\\MFGUnlocker-v1.zip","size":1,"browser_download_url":"https://github.com/a","digest":null}]}]"#;
    assert!(parse_releases(mfg(), odd).is_empty());
}

/// A release JSON with the given (asset name, digest) pairs.
fn release_with(tag: &str, assets: &[(&str, Option<&str>)]) -> String {
    let list: Vec<String> = assets
        .iter()
        .map(|(name, digest)| {
            let digest = digest.map_or("null".to_string(), |d| format!("\"sha256:{d}\""));
            format!(r#"{{"name":"{name}","size":1,"browser_download_url":"https://github.com/x/y/releases/download/{tag}/{name}","digest":{digest}}}"#)
        })
        .collect();
    format!(r#"{{"tag_name":"{tag}","published_at":"2026-01-01T00:00:00Z","assets":[{}]}}"#, list.join(","))
}

/// The MFG zip is matched exactly (`^MFGUnlocker-v[0-9.]+\.zip$`), and a release with two such
/// zips is left out rather than guessed.
#[test]
fn mfg_zip_name_is_exact_and_unique() {
    let one = |name: &str| parse_releases(mfg(), &format!("[{}]", release_with("v1", &[(name, Some("ab"))])));
    for good in ["MFGUnlocker-v1.8.0.zip", "mfgunlocker-v2.zip", "MFGUnlocker-v1.8.0.ZIP"] {
        assert_eq!(one(good).len(), 1, "{good}");
    }
    for bad in [
        "MFGUnlocker-v1.8.0-debug.zip",
        "MFGUnlocker-v1.8.0-OptiScaler.zip",
        "MFGUnlocker-v.zip",
        "MFGUnlocker-1.8.0.zip",
        "MFGUnlocker-v1.8.0.zip.exe",
        "xMFGUnlocker-v1.8.0.zip",
        "MFGUnlocker-v1 8.zip",
    ] {
        assert!(one(bad).is_empty(), "{bad}");
    }
    // two exact matches: skipped; one exact match beside a variant: taken
    let two = release_with("v2", &[("MFGUnlocker-v1.8.0.zip", Some("ab")), ("MFGUnlocker-v1.8.zip", Some("cd"))]);
    let fine = release_with("v1", &[("MFGUnlocker-v1.7.0.zip", Some("ab")), ("MFGUnlocker-v1.7.0-debug.zip", Some("cd"))]);
    let rs = parse_releases(mfg(), &format!("[{two},{fine}]"));
    assert_eq!(rs.iter().map(|r| r.tag.as_str()).collect::<Vec<_>>(), ["v1"]);
    assert_eq!(rs[0].asset.name, "MFGUnlocker-v1.7.0.zip");
    // the same for a plain DLL asset: two names that match case-insensitively are not guessed
    let ws_two = release_with("v3", &[("worldsmith.dll", Some("ab")), ("WorldSmith.dll", Some("cd"))]);
    assert!(parse_releases(ws(), &format!("[{ws_two}]")).is_empty());
}

/// Install needs a sha256, so a release whose asset has no digest is not offered at all.
#[test]
fn releases_without_a_digest_are_not_offered() {
    let json = format!(
        "[{},{},{}]",
        release_with("v3", &[("worldsmith.dll", None)]),
        release_with("v2", &[("worldsmith.dll", Some(""))]),
        release_with("v1", &[("worldsmith.dll", Some("AB12"))]),
    );
    let rs = parse_releases(ws(), &json);
    assert_eq!(rs.iter().map(|r| r.tag.as_str()).collect::<Vec<_>>(), ["v1"]);
    assert!(rs.iter().all(|r| need_checksum("en", &r.asset).is_ok()));
    let mfg_json = format!("[{}]", release_with("v1", &[("MFGUnlocker-v1.0.zip", None), ("SHA256SUMS.txt", Some("ab"))]));
    assert!(parse_releases(mfg(), &mfg_json).is_empty());
}

/// Recorded and asset names follow `install::safe_rel` for one part: no device names, no 8.3
/// aliases, no folders.
#[test]
fn plain_names_are_safe_single_parts() {
    for ok in ["worldsmith.dll", "winmm.dll", "MFGUnlocker-v1.7.3.zip", "SHA256SUMS.txt"] {
        assert!(plain_name(ok), "{ok}");
    }
    for bad in [
        "",
        ".",
        "..",
        "a/b.dll",
        "..\\x.dll",
        "C:x.dll",
        "NUL",
        "nul.dll",
        "COM1.dll",
        "lpt9",
        "WORLDS~1.DLL",
        "x.dll.",
        "x.dll ",
        "a\u{7}.dll",
        "a:b",
    ] {
        assert!(!plain_name(bad), "{bad:?}");
    }
}

#[test]
fn shown_names_hide_control_and_format_characters() {
    // U+202E (right-to-left override) would show `evil\u{202E}lld.asi` as `evilisa.dll`
    assert_eq!(display_name("evil\u{202E}lld.asi"), "evil\u{FFFD}lld.asi");
    assert_eq!(display_name("a\u{200B}b\u{7}.dll"), "a\u{FFFD}b\u{FFFD}.dll");
    assert_eq!(display_name("Ünïcode-名前.dll"), "Ünïcode-名前.dll");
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
    for evil in ["../winmm.dll", "/abs/x.dll", "a/../../x.dll", "C:/x.dll", "..\\winmm.dll", "sub\\..\\..\\x.dll"] {
        make_zip(&z, &[("MFGUnlocker.dll", b"DLL"), (evil, b"evil")]);
        let e = dll_from_zip("en", &z, "MFGUnlocker.dll").unwrap_err();
        assert_eq!(e, trf("en", "err.zip_unsafe", &[("name", evil)]), "{evil}");
        let r = inst("en", &install, mfg(), None, "v9", &dl(&z, "MFGUnlocker-v9.zip", None), &no_line);
        assert!(r.is_err(), "{evil}");
        assert!(!install.join("mfg").join("winmm.dll").exists());
        assert!(!root.join("winmm.dll").exists() && !root.join("x.dll").exists());
    }
    // a symlink entry, even one named like the DLL, refuses the whole zip
    for link in ["MFGUnlocker.dll", "other/link"] {
        let mut w = zip::ZipWriter::new(fs::File::create(&z).unwrap());
        let opt = SimpleFileOptions::default();
        if link != "MFGUnlocker.dll" {
            w.start_file("MFGUnlocker.dll", opt).unwrap();
            w.write_all(b"DLL").unwrap();
        }
        w.add_symlink(link, "C:/Windows/System32/winmm.dll", opt).unwrap();
        w.finish().unwrap();
        assert!(dll_from_zip("en", &z, "MFGUnlocker.dll").is_err(), "{link}");
        assert!(inst("en", &install, mfg(), None, "v9", &dl(&z, "MFGUnlocker-v9.zip", None), &no_line).is_err());
        assert!(!install.join("mfg").join("winmm.dll").exists());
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
    let rec =
        inst("de", &install, ws(), None, "v2026.12.06", &dl(&file, "worldsmith.dll", None), &|l| lines.borrow_mut().push(l.to_string()))
            .unwrap();
    let target = install.join("mods").join("worldsmith.dll");
    assert_eq!(fs::read(&target).unwrap(), b"worldsmith v1");
    assert_eq!(files_in(&install.join("mods")), ["worldsmith.dll"], "no temp file left");
    assert_eq!(
        rec,
        ModRecord {
            tag: "v2026.12.06".into(),
            files: vec![ModFile { name: "worldsmith.dll".into(), sha256: sha256_hex(b"worldsmith v1") }]
        }
    );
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
    let rec2 = inst("de", &install, ws(), Some(&rec), "v2026.12.07", &dl(&file, "worldsmith.dll", None), &no_line).unwrap();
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
    let rec = inst("en", &install, mfg(), None, "v9", &dl(&z, "MFGUnlocker-v9.zip", Some(&sums)), &no_line).unwrap();
    assert_eq!(files_in(&install.join("mfg")), ["winmm.dll"], "only the DLL, as winmm.dll");
    assert_eq!(fs::read(install.join("mfg").join("winmm.dll")).unwrap(), b"MFG");
    assert!(!install.join("mods").exists(), "never into mods\\, which larp loads on every start");
    assert_eq!(rec.files, [ModFile { name: "winmm.dll".into(), sha256: sha256_hex(b"MFG") }]);
    assert!(!install.join("bin").join("winmm.dll").exists(), "never beside larp.exe");
    // the zip does not match the list: nothing changes
    let bad = format!("{}  MFGUnlocker-v9.zip\n", "0".repeat(64));
    fs::remove_file(install.join("mfg").join("winmm.dll")).unwrap();
    let e = inst("en", &install, mfg(), None, "v9", &dl(&z, "MFGUnlocker-v9.zip", Some(&bad)), &no_line);
    assert_eq!(e, Err(trf("en", "err.mod_sums", &[("name", "MFGUnlocker-v9.zip")])));
    // a list without the zip is no proof either
    let e = inst("en", &install, mfg(), None, "v9", &dl(&z, "MFGUnlocker-v9.zip", Some("")), &no_line);
    assert!(e.is_err());
    // the DLL does not match the list
    let bad_dll = format!("{zip_sha}  MFGUnlocker-v9.zip\n{}  MFGUnlocker.dll\n", "1".repeat(64));
    let e = inst("en", &install, mfg(), None, "v9", &dl(&z, "MFGUnlocker-v9.zip", Some(&bad_dll)), &no_line);
    assert_eq!(e, Err(trf("en", "err.mod_sums", &[("name", "MFGUnlocker.dll")])));
    assert!(!install.join("mfg").join("winmm.dll").exists());
    // without a list (an older release): the zip's digest was checked by the download
    inst("en", &install, mfg(), None, "v9", &dl(&z, "MFGUnlocker-v9.zip", None), &no_line).unwrap();
    assert!(install.join("mfg").join("winmm.dll").is_file());
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn a_foreign_winmm_dll_is_never_overwritten() {
    let root = tmp("foreign");
    let install = larp(&root);
    let mfg_dir = install.join("mfg");
    fs::create_dir_all(&mfg_dir).unwrap();
    fs::write(mfg_dir.join("winmm.dll"), b"another unlocker").unwrap();
    let z = root.join("MFGUnlocker-v9.zip");
    make_zip(&z, &[("MFGUnlocker.dll", b"MFG")]);
    let foreign: Result<(), String> = Err(trf("de", "err.mod_foreign_file", &[("file", "mfg\\winmm.dll")]));
    assert_eq!(tc("de", &install, mfg(), None), foreign);
    // a repair is only for a file recorded as ours
    assert_eq!(target_check("de", &install, mfg(), None, true), foreign);
    let e = inst("de", &install, mfg(), None, "v9", &dl(&z, "MFGUnlocker-v9.zip", None), &no_line);
    assert_eq!(e.err(), foreign.clone().err());
    assert_eq!(fs::read(mfg_dir.join("winmm.dll")).unwrap(), b"another unlocker");
    assert_eq!(files_in(&mfg_dir), ["winmm.dll"], "no staged file left");
    assert_eq!(mod_state(&install, mfg(), None), ModState::default());
    // a winmm.dll in mods\ is another mod's (larp loads it on every start): listed, never touched
    let mods = install.join("mods");
    fs::create_dir_all(&mods).unwrap();
    fs::write(mods.join("winmm.dll"), b"another mod").unwrap();
    fs::remove_file(mfg_dir.join("winmm.dll")).unwrap();
    let rec = inst("de", &install, mfg(), None, "v9", &dl(&z, "MFGUnlocker-v9.zip", None), &no_line).unwrap();
    assert_eq!(fs::read(mods.join("winmm.dll")).unwrap(), b"another mod");
    let state = mod_state(&install, mfg(), Some(&rec));
    assert!(state.installed);
    assert!(managed_names(mfg(), &state, Some(&rec)).is_empty(), "mfg\\ is not mods\\");
    assert_eq!(other_mod_files(&install, &[]), ["winmm.dll"]);
    // ours (recorded, unchanged): an update may replace it
    assert_eq!(tc("de", &install, mfg(), Some(&rec)), Ok(()));
    let rec = inst("de", &install, mfg(), Some(&rec), "v10", &dl(&z, "MFGUnlocker-v9.zip", None), &no_line).unwrap();
    // ours but changed since (replaced by hand): refused, unless the user asked for a repair
    fs::write(mfg_dir.join("winmm.dll"), b"changed").unwrap();
    assert_eq!(mod_state(&install, mfg(), Some(&rec)).changed, ["winmm.dll"]);
    assert_eq!(tc("de", &install, mfg(), Some(&rec)), foreign);
    assert_eq!(target_check("de", &install, mfg(), Some(&rec), true), Ok(()));
    let repaired = install_downloaded(
        "de",
        &install,
        mfg(),
        "v10",
        &dl(&z, "MFGUnlocker-v9.zip", None),
        &Recording { old: Some(&rec), repair: true, save: &no_save },
        &no_line,
    )
    .unwrap();
    assert_eq!(fs::read(mfg_dir.join("winmm.dll")).unwrap(), b"MFG");
    assert!(mod_state(&install, mfg(), Some(&repaired)).changed.is_empty());
    // the changed file is kept as a backup, which larp does not load
    assert_eq!(fs::read(mfg_dir.join("winmm.dll.bak")).unwrap(), b"changed");
    assert_eq!(files_in(&mfg_dir), ["winmm.dll", "winmm.dll.bak"]);
    // an unchanged file of ours is replaced without a backup
    let again = install_downloaded(
        "de",
        &install,
        mfg(),
        "v10",
        &dl(&z, "MFGUnlocker-v9.zip", None),
        &Recording { old: Some(&repaired), repair: false, save: &no_save },
        &no_line,
    )
    .unwrap();
    assert_eq!(again, repaired);
    assert_eq!(files_in(&mfg_dir), ["winmm.dll", "winmm.dll.bak"]);
    // a folder under the name is refused for any mod, repair or not
    fs::remove_file(mfg_dir.join("winmm.dll")).unwrap();
    fs::create_dir(mfg_dir.join("winmm.dll")).unwrap();
    assert!(target_check("de", &install, mfg(), Some(&rec), true).is_err());
    fs::create_dir(mods.join("worldsmith.dll")).unwrap();
    assert!(tc("de", &install, ws(), None).is_err());
    let _ = fs::remove_dir_all(&root);
}

/// The record is saved before the file is renamed into place: when the save fails, the target
/// is untouched and nothing unrecorded is left.
#[test]
fn a_failed_record_save_leaves_no_unrecorded_file() {
    let root = tmp("nosave");
    let install = larp(&root);
    let z = root.join("MFGUnlocker-v9.zip");
    make_zip(&z, &[("MFGUnlocker.dll", b"MFG")]);
    let failing = |_: Option<&ModRecord>| Err("disk full".to_string());
    let rec_none = Recording { old: None, repair: false, save: &failing };
    let e = install_downloaded("en", &install, mfg(), "v9", &dl(&z, "MFGUnlocker-v9.zip", None), &rec_none, &no_line);
    assert_eq!(e, Err("disk full".to_string()));
    assert!(files_in(&install.join("mfg")).is_empty(), "no winmm.dll, no staged file");
    // an update whose save fails keeps the old file, which still matches the old record
    let rec = inst("en", &install, mfg(), None, "v9", &dl(&z, "MFGUnlocker-v9.zip", None), &no_line).unwrap();
    make_zip(&z, &[("MFGUnlocker.dll", b"MFG v10")]);
    let update = Recording { old: Some(&rec), repair: false, save: &failing };
    assert!(install_downloaded("en", &install, mfg(), "v10", &dl(&z, "MFGUnlocker-v9.zip", None), &update, &no_line).is_err());
    assert_eq!(files_in(&install.join("mfg")), ["winmm.dll"]);
    assert_eq!(fs::read(install.join("mfg").join("winmm.dll")).unwrap(), b"MFG");
    assert!(mod_state(&install, mfg(), Some(&rec)).changed.is_empty());
    // the order: the new record is saved while the target still holds the old bytes
    let seen = std::cell::RefCell::new(Vec::new());
    let watch = |r: Option<&ModRecord>| {
        let on_disk = fs::read(install.join("mfg").join("winmm.dll")).unwrap();
        seen.borrow_mut().push((r.map(|r| r.tag.clone()), on_disk));
        Ok(())
    };
    let ok = Recording { old: Some(&rec), repair: false, save: &watch };
    install_downloaded("en", &install, mfg(), "v10", &dl(&z, "MFGUnlocker-v9.zip", None), &ok, &no_line).unwrap();
    assert_eq!(*seen.borrow(), [(Some("v10".to_string()), b"MFG".to_vec())]);
    assert_eq!(fs::read(install.join("mfg").join("winmm.dll")).unwrap(), b"MFG v10");
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn mods_must_be_a_plain_folder() {
    let root = tmp("modsdir");
    let install = larp(&root);
    fs::write(install.join("mods"), b"a file").unwrap();
    let file = root.join("worldsmith.dll");
    fs::write(&file, b"w").unwrap();
    let e = inst("en", &install, ws(), None, "v1", &dl(&file, "worldsmith.dll", None), &no_line);
    assert_eq!(e, Err(trf("en", "err.mod_dir", &[("p", &install.join("mods").display().to_string())])));
    // the same for mfg\, on install and on delete
    fs::write(install.join("mfg"), b"a file").unwrap();
    let z = root.join("MFGUnlocker-v9.zip");
    make_zip(&z, &[("MFGUnlocker.dll", b"MFG")]);
    let mfg_dir_err = Err(trf("en", "err.mod_dir", &[("p", &install.join("mfg").display().to_string())]));
    assert_eq!(inst("en", &install, mfg(), None, "v9", &dl(&z, "MFGUnlocker-v9.zip", None), &no_line), mfg_dir_err.clone());
    let rec = ModRecord { tag: "v9".into(), files: vec![ModFile { name: "winmm.dll".into(), sha256: sha256_hex(b"MFG") }] };
    assert_eq!(delete("en", &install, mfg(), Some(&rec), &no_line).err(), mfg_dir_err.err());
    assert_eq!(fs::read(install.join("mfg")).unwrap(), b"a file");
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
    let rec = inst("en", &install, ws(), None, "v1", &dl(&file, "worldsmith.dll", None), &no_line).unwrap();
    fs::write(mods.join("other.asi"), b"o").unwrap();
    fs::write(mods.join("worldsmith.ini"), b"cfg").unwrap();
    let lines = std::cell::RefCell::new(Vec::new());
    let d = delete("en", &install, ws(), Some(&rec), &|l| lines.borrow_mut().push(l.to_string())).unwrap();
    assert_eq!(d, Deleted { removed: vec!["worldsmith.dll".into()], kept: vec![] });
    assert_eq!(*lines.borrow(), [trf("en", "msg.mod_removed", &[("file", "mods\\worldsmith.dll")])]);
    assert_eq!(files_in(&mods), ["other.asi", "worldsmith.ini"], "nothing else touched");
    // a changed file is kept and reported
    let rec = inst("en", &install, ws(), None, "v1", &dl(&file, "worldsmith.dll", None), &no_line).unwrap();
    fs::write(mods.join("worldsmith.dll"), b"edited").unwrap();
    assert_eq!(mod_state(&install, ws(), Some(&rec)).changed, ["worldsmith.dll"]);
    let d = delete("en", &install, ws(), Some(&rec), &no_line).unwrap();
    assert_eq!(d, Deleted { removed: vec![], kept: vec!["worldsmith.dll".into()] });
    assert_eq!(fs::read(mods.join("worldsmith.dll")).unwrap(), b"edited");
    // a record pointing outside mods\ (a hand-edited launcher.json) is ignored
    let outside = ModRecord { tag: "v1".into(), files: vec![ModFile { name: "..\\bin\\larp.exe".into(), sha256: sha256_hex(b"") }] };
    fs::remove_file(mods.join("worldsmith.dll")).unwrap();
    assert_eq!(mod_state(&install, ws(), Some(&outside)), ModState::default());
    assert_eq!(
        delete("en", &install, ws(), Some(&outside), &no_line),
        Err(trf("en", "err.mod_not_installed", &[("name", "WorldSmith Trainer VI")]))
    );
    assert!(install.join("bin").join("larp.exe").is_file());
    // nothing there at all
    assert!(delete("en", &install, mfg(), None, &no_line).is_err());
    let _ = fs::remove_dir_all(&root);
}

#[cfg(windows)]
#[test]
fn a_manual_worldsmith_dll_is_detected_replaced_only_on_request_and_never_deleted() {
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
    // a manual worldsmith.dll is not the launcher's: an install replaces it only when the user
    // confirmed (repair), and Delete never removes it
    let foreign: Result<(), String> = Err(trf("en", "err.mod_foreign_file", &[("file", "mods\\worldsmith.dll")]));
    assert_eq!(tc("en", &install, ws(), None), foreign);
    assert_eq!(target_check("en", &install, ws(), None, true), Ok(()));
    assert_eq!(delete("en", &install, ws(), None, &no_line), Err(trf("en", "err.mod_manual_delete", &[("file", "mods\\worldsmith.dll")])));
    assert_eq!(files_in(&mods), ["winmm.dll", "worldsmith.dll"]);
    let z = root.join("worldsmith.dll");
    fs::write(&z, b"WS").unwrap();
    let e = inst("en", &install, ws(), None, "v2", &dl(&z, "worldsmith.dll", None), &no_line);
    assert_eq!(e.err(), foreign.err());
    assert_eq!(fs::read(mods.join("worldsmith.dll")).unwrap(), b"by hand");
    let rec = install_downloaded(
        "en",
        &install,
        ws(),
        "v2",
        &dl(&z, "worldsmith.dll", None),
        &Recording { old: None, repair: true, save: &no_save },
        &no_line,
    )
    .unwrap();
    assert_eq!(fs::read(mods.join("worldsmith.dll")).unwrap(), b"WS");
    // the user's file is kept next to it, under a name larp does not load
    assert_eq!(fs::read(mods.join("worldsmith.dll.bak")).unwrap(), b"by hand");
    assert_eq!(other_mod_files(&install, &managed_names(ws(), &mod_state(&install, ws(), Some(&rec)), Some(&rec))), ["winmm.dll"]);
    // a second replace keeps both earlier files (a free .bak name)
    fs::write(mods.join("worldsmith.dll"), b"by hand 2").unwrap();
    install_downloaded(
        "en",
        &install,
        ws(),
        "v2",
        &dl(&z, "worldsmith.dll", None),
        &Recording { old: Some(&rec), repair: true, save: &no_save },
        &no_line,
    )
    .unwrap();
    assert_eq!(fs::read(mods.join("worldsmith.dll.bak2")).unwrap(), b"by hand 2");
    assert_eq!(fs::read(mods.join("worldsmith.dll.bak")).unwrap(), b"by hand");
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

/// Downloads each mod's newest asset from its host into a temp folder and checks its sha256 (the
/// download does), then installs it into a temp larp folder. Network: run with `--ignored`.
#[test]
#[ignore]
fn live_download_and_verify_each_mod() {
    let root = tmp("live");
    let install = larp(&root);
    let never = std::sync::atomic::AtomicBool::new(false);
    for m in CATALOG {
        let host = m.project().host;
        let json = crate::modhost::releases("en", m.repo, None, true).unwrap();
        let rs = parse_releases(m, &json);
        let r = rs.first().unwrap_or_else(|| panic!("{}: no release", m.id));
        need_checksum("en", &r.asset).unwrap();
        let file = root.join(&r.asset.name);
        crate::install::download_from(&host, "en", &r.asset, &file, &|_, _| {}, &never).unwrap();
        assert_eq!(Some(sha256_file(&file).unwrap()), r.asset.sha256);
        let sums = r.sums.as_ref().map(|a| {
            let p = root.join(&a.name);
            crate::install::download_from(&host, "en", a, &p, &|_, _| {}, &never).unwrap();
            fs::read_to_string(&p).unwrap()
        });
        let rec = inst("en", &install, m, None, &r.tag, &dl(&file, &r.asset.name, sums.as_deref()), &|l| println!("{l}")).unwrap();
        assert_eq!(rec.files[0].name, m.target());
        println!("{} {} ok: {}", m.id, r.tag, rec.files[0].sha256);
    }
    assert_eq!(files_in(&install.join("mods")), ["worldsmith.dll"]);
    assert_eq!(files_in(&install.join("mfg")), ["winmm.dll"], "MFG Unlocker goes into mfg");
    println!("mfg: {}", install.join("mfg").join("winmm.dll").display());
    let _ = fs::remove_dir_all(&root);
}
