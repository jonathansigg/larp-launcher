use super::*;
use crate::i18n::tr;
use std::io::Write;
use zip::write::SimpleFileOptions;

fn tmp(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("larp-launcher-custom-{}-{}", name, std::process::id()));
    let _ = fs::remove_dir_all(&d);
    fs::create_dir_all(&d).unwrap();
    d
}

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

fn no_line(_: &str) {}

fn ok_save(_: Option<&CustomMod>) -> Result<(), String> {
    Ok(())
}

fn files_in(dir: &Path) -> Vec<String> {
    let mut v: Vec<String> =
        fs::read_dir(dir).map(|es| es.flatten().map(|e| e.file_name().to_string_lossy().into_owned()).collect()).unwrap_or_default();
    v.sort();
    v
}

fn ci<'a>(
    old: Option<&'a CustomMod>,
    tag: &'a str,
    repair: bool,
    save: &'a dyn Fn(Option<&CustomMod>) -> Result<(), String>,
) -> CustomInstall<'a> {
    CustomInstall { repo: "someone/cool-mod", pattern: "cool-mod-*.zip", tag, old, repair, save, kind: ModKind::Mods, protected: &[] }
}

fn bytes(files: &[(&str, &str)]) -> Vec<(String, Vec<u8>)> {
    files.iter().map(|(n, d)| (n.to_string(), d.as_bytes().to_vec())).collect()
}

// ---------------------------------------------------------------- repo address

#[test]
fn repo_addresses_in_both_forms() {
    for (input, want) in [
        ("https://github.com/someone/cool-mod", "someone/cool-mod"),
        ("  https://github.com/someone/cool-mod.git/ ", "someone/cool-mod"),
        ("https://GitHub.com/Some-One/Cool.Mod_2/", "Some-One/Cool.Mod_2"),
        ("someone/cool-mod", "someone/cool-mod"),
        (" someone/cool-mod ", "someone/cool-mod"),
    ] {
        assert_eq!(crate::modhost::parse_input("en", input).unwrap(), want, "{input}");
    }
    assert_eq!(crate::modhost::parse_input("en", "http://github.com/a/b").unwrap_err(), tr("en", "err.repo_scheme"));
    for bad in ["", "someone", "a/b/c", "https://github.com/a", "some one/x", "../x", "a/..", "a/b?x", "a_b/c"] {
        assert!(crate::modhost::parse_input("en", bad).is_err(), "{bad}");
    }
}

#[test]
fn curated_repos_cannot_be_added_again() {
    assert_eq!(curated_conflict("gitlab.com/worldsmithvi/WorldSmithTrainerVI"), Some("WorldSmith Trainer VI"));
    // where it was before
    assert_eq!(curated_conflict("worldsmithh/WorldSmithTrainerVI"), Some("WorldSmith Trainer VI"));
    assert_eq!(curated_conflict("DashDogy/mfg-unlocker"), Some("MFG Unlocker"));
    assert_eq!(curated_conflict("letilav0/vise"), Some("VISE"));
    assert_eq!(curated_conflict("someone/cool-mod"), None);
    assert_eq!(custom_id("Someone/Cool-Mod"), "custom:someone/cool-mod");
}

// ---------------------------------------------------------------- releases and assets

fn release(tag: &str, date: &str, pre: bool, assets: &[(&str, Option<&str>)]) -> String {
    let list: Vec<String> = assets
        .iter()
        .map(|(n, d)| {
            let digest = d.map(|d| format!(r#","digest":"sha256:{d}""#)).unwrap_or_default();
            format!(r#"{{"name":"{n}","size":5,"browser_download_url":"https://github.com/someone/cool-mod/releases/download/{tag}/{n}"{digest}}}"#)
        })
        .collect();
    format!(r#"{{"tag_name":"{tag}","prerelease":{pre},"draft":false,"published_at":"{date}","assets":[{}]}}"#, list.join(","))
}

#[test]
fn asset_selection_single_several_and_none() {
    let hex = "c".repeat(64);
    // single
    let json = format!("[{}]", release("v1.0", "2026-01-01", false, &[("cool.dll", Some(&hex)), ("notes.txt", None)]));
    let r = newest("en", "someone/cool-mod", &json).unwrap();
    assert_eq!(r.tag, "v1.0");
    assert_eq!(r.assets.iter().map(|a| a.name.as_str()).collect::<Vec<_>>(), ["cool.dll"]);
    assert_eq!(r.assets[0].sha256.as_deref(), Some(hex.as_str()));
    assert!(r.sums.is_none());
    // several, and the newest pre-release is skipped
    let json = format!(
        "[{},{}]",
        release("v2.0-beta", "2026-03-01", true, &[("cool.dll", None)]),
        release(
            "v1.1",
            "2026-02-01",
            false,
            &[("cool-mod-1.1.zip", None), ("Cool.ASI", None), ("setup.exe", None), ("SHA256SUMS.txt", None)]
        )
    );
    let r = newest("en", "someone/cool-mod", &json).unwrap();
    assert_eq!(r.tag, "v1.1");
    assert_eq!(r.assets.iter().map(|a| a.name.as_str()).collect::<Vec<_>>(), ["cool-mod-1.1.zip", "Cool.ASI"]);
    assert_eq!(r.sums.as_ref().map(|a| a.name.as_str()), Some("SHA256SUMS.txt"));
    // none suitable
    let json = format!("[{}]", release("v1.0", "2026-01-01", false, &[("setup.exe", None), ("readme.md", None)]));
    assert_eq!(
        newest("en", "someone/cool-mod", &json).unwrap_err(),
        trf("en", "err.mod_custom_no_asset", &[("repo", "someone/cool-mod"), ("tag", "v1.0")])
    );
    assert_eq!(
        newest("en", "someone/cool-mod", "[]").unwrap_err(),
        trf("en", "err.mod_custom_no_release", &[("repo", "someone/cool-mod")])
    );
}

#[test]
fn asset_patterns_follow_the_version() {
    assert_eq!(asset_pattern("cool-mod-1.1.zip"), "cool-mod-*.zip");
    assert_eq!(asset_pattern("CoolMod_v2.10.3-x64.dll"), "CoolMod_v*-x*.dll");
    assert_eq!(asset_pattern("cool.dll"), "cool.dll");
    assert!(pattern_matches("cool-mod-*.zip", "cool-mod-1.2.zip"));
    assert!(pattern_matches("cool-mod-*.zip", "COOL-MOD-10.0.1.zip"));
    assert!(!pattern_matches("cool-mod-*.zip", "cool-mod-.zip"));
    assert!(!pattern_matches("cool-mod-*.zip", "cool-mod-1.2-debug.zip"));
    assert!(pattern_matches("cool.dll", "Cool.dll"));
    assert!(!pattern_matches("cool.dll", "cool2.dll"));
}

// ---------------------------------------------------------------- zips

#[test]
fn a_zip_gives_every_top_level_dll_and_asi() {
    let root = tmp("zip");
    let z = root.join("cool-mod-1.1.zip");
    make_zip(&z, &[("a.dll", b"A"), ("b.ASI", b"B"), ("readme.txt", b"r"), ("sub/c.dll", b"C")]);
    let files = files_from_download("en", &z, "cool-mod-1.1.zip", None).unwrap();
    assert_eq!(files.files, bytes(&[("a.dll", "A"), ("b.ASI", "B")]));
    assert_eq!(files.kind, ModKind::Mods);
    // a single dll asset is the mod itself
    let d = root.join("plain.dll");
    fs::write(&d, b"P").unwrap();
    assert_eq!(files_from_download("en", &d, "plain.dll", None).unwrap().files, bytes(&[("plain.dll", "P")]));
}

#[test]
fn a_zip_with_nested_dlls_only_is_refused_with_its_contents() {
    let root = tmp("nested");
    let z = root.join("m.zip");
    make_zip(&z, &[("Mod/x/a.dll", b"A"), ("Mod/readme.txt", b"r")]);
    assert_eq!(
        files_from_download("en", &z, "m.zip", None).unwrap_err(),
        trf("en", "err.mod_custom_zip_empty", &[("files", "Mod/readme.txt, Mod/x/a.dll")])
    );
}

/// A zip laid out like the larp folder below its own folder, as several mods ship it.
fn voices_zip(path: &Path, top: &str, ver: &str) {
    let entries: Vec<(String, Vec<u8>)> = [
        ("README.txt", "copy the content of mods".to_string()),
        ("licenses/GPL.txt", "gpl".to_string()),
        ("mods/Voices.asi", format!("asi {ver}")),
        ("mods/ViceHook.dll", "host".to_string()),
        ("mods/Voices/anims.tsv", format!("anims {ver}")),
        ("mods/Voices/service/install.bat", "echo".to_string()),
    ]
    .iter()
    .map(|(n, d)| (format!("{top}{n}"), d.clone().into_bytes()))
    .collect();
    let borrowed: Vec<(&str, &[u8])> = entries.iter().map(|(n, d)| (n.as_str(), d.as_slice())).collect();
    make_zip(path, &borrowed);
}

const VOICES: [&str; 4] = ["ViceHook.dll", "Voices.asi", "Voices/anims.tsv", "Voices/service/install.bat"];

#[test]
fn a_mods_folder_gives_its_whole_content() {
    let root = tmp("modsroot");
    for top in ["", "Voices-v1.2.0/"] {
        let z = root.join("v.zip");
        voices_zip(&z, top, "1");
        let d = files_from_download("en", &z, "v.zip", None).unwrap();
        let mut names: Vec<&str> = d.files.iter().map(|(n, _)| n.as_str()).collect();
        names.sort();
        assert_eq!((d.kind, names), (ModKind::Mods, VOICES.to_vec()));
        assert_eq!(d.skipped, [format!("{top}README.txt"), format!("{top}licenses/GPL.txt")]);
    }
    // no program directly in mods/, or mods/ deeper than one common folder: not guessed
    assert_eq!(mods_root(&["mods/x/a.dll", "mods/readme.txt"]), None);
    assert_eq!(mods_root(&["a/mods/x.dll", "b/readme.txt"]), None);
    assert_eq!(mods_root(&["a/b/mods/x.dll"]), None);
    // a common folder with the dll directly in it counts as the top level
    let z = root.join("w.zip");
    make_zip(&z, &[("Cool/a.dll", b"A"), ("Cool/readme.txt", b"r"), ("Cool/src/b.dll", b"B")]);
    let d = files_from_download("en", &z, "w.zip", None).unwrap();
    assert_eq!((d.kind, d.files), (ModKind::Mods, bytes(&[("a.dll", "A")])));
    assert_eq!(d.skipped, ["Cool/readme.txt", "Cool/src/b.dll"]);
    // leaving mods/ is refused
    let z = root.join("s.zip");
    make_zip(&z, &[("mods/a.dll", b"A"), ("mods/../../evil.dll", b"E")]);
    assert_eq!(files_from_download("en", &z, "s.zip", None).unwrap_err(), trf("en", "err.zip_unsafe", &[("name", "mods/../../evil.dll")]));
}

#[test]
fn a_mod_with_data_installs_updates_and_deletes_with_its_folders() {
    let root = tmp("modsdata");
    let install = larp(&root);
    let files = |ver: &str| {
        let z = root.join("v.zip");
        voices_zip(&z, "Voices/", ver);
        files_from_download("en", &z, "v.zip", None).unwrap().files
    };
    let mods = install.join("mods");
    let rec = install_custom("en", &install, &files("1"), &ci(None, "v1", false, &ok_save), &no_line).unwrap();
    assert_eq!(tree(&mods), VOICES);
    assert!(custom_state(&install, &rec).installed && has_data(&rec));
    // a changed data file is the user's: it stays on an update and on a repair, unnamed
    fs::write(mods.join("Voices").join("anims.tsv"), b"mine").unwrap();
    assert!(custom_state(&install, &rec).changed.is_empty());
    let rec = install_custom("en", &install, &files("2"), &ci(Some(&rec), "v2", true, &ok_save), &no_line).unwrap();
    assert_eq!(fs::read(mods.join("Voices").join("anims.tsv")).unwrap(), b"mine");
    assert_eq!(fs::read(mods.join("Voices.asi")).unwrap(), b"asi 2");
    // a changed program is named and replaced only on a repair
    fs::write(mods.join("Voices.asi"), b"other").unwrap();
    assert_eq!(custom_state(&install, &rec).changed, ["Voices.asi"]);
    assert!(install_custom("en", &install, &files("2"), &ci(Some(&rec), "v2", false, &ok_save), &no_line).is_err());
    fs::write(mods.join("Voices.asi"), b"asi 2").unwrap();
    // what the mod wrote itself and the user's file stay; emptied folders go
    fs::write(mods.join("Voices.log"), b"log").unwrap();
    let out = delete_custom("en", &install, &rec, &no_line).unwrap();
    assert_eq!(out.kept, ["Voices/anims.tsv"]);
    assert_eq!(tree(&mods), ["Voices.log", "Voices/anims.tsv"]);
    assert!(!mods.join("Voices").join("service").exists() && mods.is_dir());
}

#[test]
fn a_foreign_data_file_is_never_overwritten() {
    let root = tmp("modsforeign");
    let install = larp(&root);
    let mods = install.join("mods");
    fs::create_dir_all(mods.join("Voices")).unwrap();
    fs::write(mods.join("Voices").join("anims.tsv"), b"mine").unwrap();
    let files = bytes(&[("Voices.asi", "A"), ("Voices/anims.tsv", "new")]);
    let e = install_custom("en", &install, &files, &ci(None, "v1", true, &ok_save), &no_line).unwrap_err();
    assert_eq!(e, trf("en", "err.mod_foreign_file", &[("file", r"mods\Voices\anims.tsv")]));
    assert_eq!(tree(&mods), ["Voices/anims.tsv"]);
}

#[test]
fn a_zip_traversal_entry_is_refused() {
    let root = tmp("slip");
    let z = root.join("m.zip");
    make_zip(&z, &[("a.dll", b"A"), ("../evil.dll", b"E")]);
    assert_eq!(files_from_download("en", &z, "m.zip", None).unwrap_err(), trf("en", "err.zip_unsafe", &[("name", "../evil.dll")]));
}

#[test]
fn sha256sums_are_checked_when_the_release_has_them() {
    let root = tmp("sums");
    let z = root.join("m.zip");
    make_zip(&z, &[("a.dll", b"A")]);
    let good = format!("{}  m.zip\n{}  a.dll\n", crate::mods::sha256_file(&z).unwrap(), crate::mods::sha256_hex(b"A"));
    assert_eq!(files_from_download("en", &z, "m.zip", Some(&good)).unwrap().files.len(), 1);
    let unlisted = format!("{}  other.zip\n", "0".repeat(64));
    assert_eq!(files_from_download("en", &z, "m.zip", Some(&unlisted)).unwrap_err(), trf("en", "err.mod_sums", &[("name", "m.zip")]));
    let bad_inner = format!("{}  m.zip\n{}  a.dll\n", crate::mods::sha256_file(&z).unwrap(), "0".repeat(64));
    assert_eq!(files_from_download("en", &z, "m.zip", Some(&bad_inner)).unwrap_err(), trf("en", "err.mod_sums", &[("name", "a.dll")]));
}

#[test]
fn without_digest_or_sums_the_trust_flag_is_required() {
    assert_eq!(need_trust("en", "cool.dll", false, false).unwrap_err(), trf("en", "err.mod_custom_untrusted", &[("name", "cool.dll")]));
    need_trust("en", "cool.dll", false, true).unwrap();
    need_trust("en", "cool.dll", true, false).unwrap();
}

// ---------------------------------------------------------------- install, delete

#[test]
fn install_writes_into_mods_and_records() {
    let root = tmp("install");
    let install = larp(&root);
    let rec =
        install_custom("en", &install, &bytes(&[("a.dll", "A"), ("b.asi", "B")]), &ci(None, "v1.0", false, &ok_save), &no_line).unwrap();
    assert_eq!(files_in(&install.join("mods")), ["a.dll", "b.asi"]);
    assert_eq!(rec.repo, "someone/cool-mod");
    assert_eq!(rec.asset, "cool-mod-*.zip");
    assert_eq!(rec.tag.as_deref(), Some("v1.0"));
    assert_eq!(rec.files.iter().map(|f| f.name.as_str()).collect::<Vec<_>>(), ["a.dll", "b.asi"]);
    let st = custom_state(&install, &rec);
    assert!(st.installed && st.changed.is_empty());

    // an update replaces our files and drops one the new version no longer has
    let rec2 = install_custom("en", &install, &bytes(&[("a.dll", "A2")]), &ci(Some(&rec), "v1.1", false, &ok_save), &no_line).unwrap();
    assert_eq!(files_in(&install.join("mods")), ["a.dll"]);
    assert_eq!(fs::read(install.join("mods").join("a.dll")).unwrap(), b"A2");
    assert_eq!(rec2.tag.as_deref(), Some("v1.1"));
}

#[cfg(windows)]
#[test]
fn install_refuses_an_existing_foreign_file() {
    let root = tmp("foreign");
    let install = larp(&root);
    fs::create_dir_all(install.join("mods")).unwrap();
    fs::write(install.join("mods").join("worldsmith.dll"), b"ws").unwrap();
    let e =
        install_custom("en", &install, &bytes(&[("new.dll", "N"), ("WorldSmith.dll", "X")]), &ci(None, "v1.0", false, &ok_save), &no_line)
            .unwrap_err();
    assert_eq!(e, trf("en", "err.mod_foreign_file", &[("file", "mods\\WorldSmith.dll")]));
    // nothing written, also not the other file
    assert_eq!(files_in(&install.join("mods")), ["worldsmith.dll"]);
    assert_eq!(fs::read(install.join("mods").join("worldsmith.dll")).unwrap(), b"ws");
    // repair does not make a foreign file ours
    assert!(install_custom("en", &install, &bytes(&[("worldsmith.dll", "X")]), &ci(None, "v1.0", true, &ok_save), &no_line).is_err());
}

#[test]
fn a_changed_file_of_ours_is_replaced_only_on_repair_and_kept_as_bak() {
    let root = tmp("repair");
    let install = larp(&root);
    let rec = install_custom("en", &install, &bytes(&[("a.dll", "A")]), &ci(None, "v1.0", false, &ok_save), &no_line).unwrap();
    fs::write(install.join("mods").join("a.dll"), b"changed").unwrap();
    assert_eq!(custom_state(&install, &rec).changed, ["a.dll"]);
    assert!(install_custom("en", &install, &bytes(&[("a.dll", "A2")]), &ci(Some(&rec), "v1.1", false, &ok_save), &no_line).is_err());
    install_custom("en", &install, &bytes(&[("a.dll", "A2")]), &ci(Some(&rec), "v1.1", true, &ok_save), &no_line).unwrap();
    assert_eq!(files_in(&install.join("mods")), ["a.dll", "a.dll.bak"]);
    assert_eq!(fs::read(install.join("mods").join("a.dll.bak")).unwrap(), b"changed");
}

#[test]
fn a_failed_record_save_leaves_nothing() {
    let root = tmp("savefail");
    let install = larp(&root);
    let fail = |_: Option<&CustomMod>| Err("disk full".to_string());
    assert_eq!(
        install_custom("en", &install, &bytes(&[("a.dll", "A")]), &ci(None, "v1.0", false, &fail), &no_line).unwrap_err(),
        "disk full"
    );
    assert!(files_in(&install.join("mods")).is_empty());
}

#[test]
fn delete_removes_only_recorded_unchanged_files() {
    let root = tmp("delete");
    let install = larp(&root);
    let rec =
        install_custom("en", &install, &bytes(&[("a.dll", "A"), ("b.dll", "B")]), &ci(None, "v1.0", false, &ok_save), &no_line).unwrap();
    fs::write(install.join("mods").join("b.dll"), b"changed").unwrap();
    fs::write(install.join("mods").join("other.dll"), b"o").unwrap();
    let d = delete_custom("en", &install, &rec, &no_line).unwrap();
    assert_eq!(d.removed, ["a.dll"]);
    assert_eq!(d.kept, ["b.dll"]);
    assert_eq!(files_in(&install.join("mods")), ["b.dll", "other.dll"]);
    // nothing installed: still fine (Remove from list)
    let empty = CustomMod { repo: "x/y".into(), asset: "y.dll".into(), tag: None, files: Vec::new(), kind: ModKind::Mods, forge: None };
    assert_eq!(delete_custom("en", &install, &empty, &no_line).unwrap(), crate::mods::Deleted::default());
}

#[test]
fn custom_entries_survive_launcher_json() {
    let root = tmp("json");
    let install = larp(&root);
    let rec = CustomMod {
        repo: "someone/cool-mod".into(),
        asset: "cool-mod-*.zip".into(),
        tag: Some("v1.1".into()),
        files: vec![crate::mods::ModFile { name: "a.dll".into(), sha256: "ab".repeat(32) }],
        kind: ModKind::Mods,
        forge: None,
    };
    let mut st = crate::paths::LauncherState::default();
    set_custom(&mut st, &install, "someone/cool-mod", Some(rec.clone()));
    set_custom(
        &mut st,
        &install,
        "other/mod",
        Some(CustomMod { repo: "other/mod".into(), asset: "m.dll".into(), tag: None, files: Vec::new(), kind: ModKind::Mods, forge: None }),
    );
    // stored again under the same repo (any case): replaced, not doubled
    set_custom(&mut st, &install, "Someone/Cool-Mod", Some(rec.clone()));
    let json = serde_json::to_string_pretty(&st).unwrap();
    let back: crate::paths::LauncherState = serde_json::from_str(&json).unwrap();
    let list = customs_of(&back, &install);
    assert_eq!(list.len(), 2);
    assert_eq!(list[0], rec);
    assert_eq!(custom_of(&back, &install, "SOMEONE/cool-mod"), Some(rec));
    set_custom(&mut st, &install, "someone/cool-mod", None);
    set_custom(&mut st, &install, "other/mod", None);
    assert!(st.custom_mods.is_empty());
    // a broken entry costs only its folder's list
    let st = crate::paths::LauncherState::default();
    let mut v = serde_json::to_value(&st).unwrap();
    v["custom_mods"] = serde_json::json!({"a": [{"repo": 5}], "b": [{"repo": "x/y", "asset": "y.dll"}]});
    let back: crate::paths::LauncherState = serde_json::from_value(v).unwrap();
    assert_eq!(back.custom_mods.len(), 1);
}

// ---------------------------------------------------------------- update check

#[test]
fn the_update_check_marks_newer_tags_ignores_prereleases_and_reports_errors_per_row() {
    let hex = "d".repeat(64);
    let custom_json = format!(
        "[{},{},{}]",
        release("v2.0-rc", "2026-03-01", true, &[("cool-mod-2.0.zip", Some(&hex))]),
        release("v1.2", "2026-02-01", false, &[("cool-mod-1.2.zip", None)]),
        release("v1.1", "2026-01-01", false, &[("cool-mod-1.1.zip", None)])
    );
    let ws_json = format!("[{}]", release("v1.0.0", "2026-01-01", false, &[("worldsmith.dll", Some(&hex))]));
    let items = vec![
        UpdateItem {
            id: "custom:someone/cool-mod".into(),
            repo: "someone/cool-mod".into(),
            forge: None,
            installed: Some("v1.1".into()),
            rule: Rule::Custom("cool-mod-*.zip".into()),
        },
        UpdateItem {
            id: "custom:someone/current".into(),
            repo: "someone/cool-mod".into(),
            forge: None,
            installed: Some("1.2".into()),
            rule: Rule::Custom("cool-mod-*.zip".into()),
        },
        UpdateItem {
            id: "worldsmith".into(),
            repo: "gitlab.com/WorldSmithVI/WorldSmithTrainerVI".into(),
            forge: None,
            installed: Some("v1.0.0".into()),
            rule: Rule::Curated(crate::mods::find("worldsmith").unwrap()),
        },
        UpdateItem {
            id: "custom:gone/away".into(),
            repo: "gone/away".into(),
            forge: None,
            installed: Some("v1".into()),
            rule: Rule::Custom("x.dll".into()),
        },
    ];
    let mut calls: Vec<String> = Vec::new();
    let mut fetch = |it: &UpdateItem| {
        calls.push(it.repo.clone());
        match it.repo.as_str() {
            "someone/cool-mod" => Ok(custom_json.clone()),
            "gitlab.com/WorldSmithVI/WorldSmithTrainerVI" => Ok(ws_json.clone()),
            _ => Err("HTTP 404".to_string()),
        }
    };
    let rows = check_updates(&items, &mut fetch);
    // one request per repo
    assert_eq!(calls, ["someone/cool-mod", "gitlab.com/WorldSmithVI/WorldSmithTrainerVI", "gone/away"]);
    assert_eq!(rows.len(), 4);
    assert_eq!((rows[0].latest.as_deref(), rows[0].update, rows[0].error.as_deref()), (Some("v1.2"), true, None));
    assert_eq!((rows[1].latest.as_deref(), rows[1].update), (Some("v1.2"), false));
    assert_eq!((rows[2].latest.as_deref(), rows[2].update), (Some("v1.0.0"), false));
    assert_eq!((rows[3].latest.as_deref(), rows[3].update, rows[3].error.as_deref()), (None, false, Some("HTTP 404")));
    assert_eq!(rows[0].id, "custom:someone/cool-mod");
    // the custom asset of the newest release, and that nothing can check it
    assert_eq!((rows[0].asset.as_deref(), rows[0].unchecked), (Some("cool-mod-1.2.zip"), true));
    assert_eq!((rows[2].asset.as_deref(), rows[2].unchecked), (None, false));
}

#[test]
fn texts_used_here_exist() {
    for key in ["err.mod_custom_curated", "err.mod_custom_exists", "err.mod_custom_unknown", "msg.mod_custom_unchecked"] {
        for lang in crate::i18n::LANGS {
            assert_ne!(tr(lang, key), key, "{lang}: {key}");
        }
    }
}

// ---------------------------------------------------------------- review fixes

fn cool_json() -> String {
    format!(
        "[{},{}]",
        release("v1.2", "2026-02-01", false, &[("cool-mod-1.2.zip", Some(&"d".repeat(64)))]),
        release("v1.1", "2026-01-01", false, &[("cool-mod-1.1.zip", None)])
    )
}

#[test]
fn a_deleted_own_mod_is_checked_and_can_be_installed_again() {
    let root = tmp("reinstall");
    let install = larp(&root);
    let rec = install_custom("en", &install, &bytes(&[("a.dll", "A")]), &ci(None, "v1.1", false, &ok_save), &no_line).unwrap();
    delete_custom("en", &install, &rec, &no_line).unwrap();
    // what Delete stores: the entry without files
    let deleted = CustomMod { tag: None, files: Vec::new(), ..rec.clone() };
    let items = update_items(&install, std::slice::from_ref(&deleted));
    assert_eq!(items.len(), 1);
    assert_eq!(items[0].installed, None);
    let rows = check_updates(&items, &mut |_| Ok(cool_json()));
    assert_eq!((rows[0].latest.as_deref(), rows[0].update), (Some("v1.2"), false));
    // the row's Install: the newest fitting release, from the stored entry
    let list = parse_releases(&cool_json());
    let (r, a) = latest_matching(&list, &deleted.asset).unwrap();
    assert_eq!((r.tag.as_str(), a.name.as_str()), ("v1.2", "cool-mod-1.2.zip"));
    let again = install_custom("en", &install, &bytes(&[("a.dll", "A2")]), &ci(Some(&deleted), &r.tag, false, &ok_save), &no_line).unwrap();
    assert!(custom_state(&install, &again).installed);
    assert_eq!(fs::read(install.join("mods").join("a.dll")).unwrap(), b"A2");
}

#[test]
fn an_own_mod_missing_a_file_is_checked_and_repaired() {
    let root = tmp("repairmissing");
    let install = larp(&root);
    let rec =
        install_custom("en", &install, &bytes(&[("a.dll", "A"), ("b.dll", "B")]), &ci(None, "v1.1", false, &ok_save), &no_line).unwrap();
    fs::remove_file(install.join("mods").join("b.dll")).unwrap();
    assert!(!custom_state(&install, &rec).installed);
    let items = update_items(&install, std::slice::from_ref(&rec));
    assert_eq!(items[0].installed, None);
    let rows = check_updates(&items, &mut |_| Ok(cool_json()));
    assert_eq!(rows[0].latest.as_deref(), Some("v1.2"));
    // the remaining file is ours and unchanged: the repair rewrites both
    let fixed =
        install_custom("en", &install, &bytes(&[("a.dll", "A"), ("b.dll", "B")]), &ci(Some(&rec), "v1.1", false, &ok_save), &no_line)
            .unwrap();
    assert!(custom_state(&install, &fixed).installed);
    assert_eq!(files_in(&install.join("mods")), ["a.dll", "b.dll"]);
    // a changed remaining file is reported, so the row can ask for the repair
    fs::remove_file(install.join("mods").join("b.dll")).unwrap();
    fs::write(install.join("mods").join("a.dll"), b"changed").unwrap();
    assert_eq!(custom_state(&install, &fixed).changed, ["a.dll"]);
    // and an installed one still gives its tag
    let ok = install_custom("en", &install, &bytes(&[("a.dll", "A"), ("b.dll", "B")]), &ci(Some(&fixed), "v1.1", true, &ok_save), &no_line)
        .unwrap();
    assert_eq!(update_items(&install, &[ok])[0].installed.as_deref(), Some("v1.1"));
}

#[test]
fn patterns_follow_only_the_tag_version() {
    assert_eq!(asset_pattern_for("mod-x64-1.2.dll", "v1.2"), "mod-x64-*.dll");
    assert_eq!(asset_pattern_for("CoolMod_v2.10.3-x64.dll", "2.10.3"), "CoolMod_v*-x64.dll");
    assert_eq!(asset_pattern_for("cool-mod-1.1.zip", "release-1.1"), "cool-mod-*.zip");
    // without the tag's version in the name: every number
    assert_eq!(asset_pattern_for("cool-1.0.dll", "v2"), "cool-*.dll");
    assert_eq!(asset_pattern_for("cool.dll", "v1"), "cool.dll");
    // x64 and x86 builds of one release no longer fit one pattern
    let hex = "a".repeat(64);
    let json = format!("[{}]", release("v1.3", "2026-03-01", false, &[("mod-x64-1.3.dll", Some(&hex)), ("mod-x86-1.3.dll", Some(&hex))]));
    let list = parse_releases(&json);
    let (r, a) = latest_matching(&list, &asset_pattern_for("mod-x64-1.2.dll", "v1.2")).unwrap();
    assert_eq!((r.tag.as_str(), a.name.as_str()), ("v1.3", "mod-x64-1.3.dll"));
}

#[test]
fn an_older_fallback_release_is_no_update() {
    assert!(is_newer("v1.2", "v1.1"));
    assert!(is_newer("1.10", "v1.9"));
    assert!(!is_newer("v1.1", "v1.2"));
    assert!(!is_newer("v1.2", "1.2.0"));
    assert!(is_newer("nightly-b", "nightly-a"));
    // the newest release lost its fitting asset: v1.1 is found, the installed v1.2 is newer
    let json = format!("[{}]", release("v1.1", "2026-01-01", false, &[("cool-mod-1.1.zip", None)]));
    let items = vec![UpdateItem {
        id: "c".into(),
        repo: "someone/cool-mod".into(),
        forge: None,
        installed: Some("v1.2".into()),
        rule: Rule::Custom("cool-mod-*.zip".into()),
    }];
    let rows = check_updates(&items, &mut |_| Ok(json.clone()));
    assert_eq!((rows[0].latest.as_deref(), rows[0].update), (Some("v1.1"), false));
}

// ---------------------------------------------------------------- VISE plugins

/// A larp folder with VISE (by hand: only `bin\vise_core.dll`).
fn larp_with_vise(root: &Path) -> PathBuf {
    let install = larp(root);
    fs::write(install.join("bin").join("vise_core.dll"), b"core").unwrap();
    install
}

fn plugin_ci<'a>(
    old: Option<&'a CustomMod>,
    tag: &'a str,
    protected: &'a [String],
    save: &'a dyn Fn(Option<&CustomMod>) -> Result<(), String>,
) -> CustomInstall<'a> {
    CustomInstall {
        repo: "Modmee/modmee-character-editor",
        pattern: "ModmeeCharacterEditor-*.zip",
        tag,
        old,
        repair: false,
        save,
        kind: ModKind::VisePlugin,
        protected,
    }
}

/// Every file under `dir`, relative with `/`, sorted.
fn tree(dir: &Path) -> Vec<String> {
    let mut out = Vec::new();
    let mut stack = vec![(dir.to_path_buf(), String::new())];
    while let Some((d, prefix)) = stack.pop() {
        for e in fs::read_dir(&d).into_iter().flatten().flatten() {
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

/// The modmee release zip's layout (shortened).
fn modmee_zip(path: &Path, top: &str, ver: &str) {
    let txt = format!("controls {ver}");
    let entries: Vec<(String, Vec<u8>)> = [
        ("assets/banner.png", "png".to_string()),
        ("plugins/modmee.asi", format!("asi {ver}")),
        ("plugins/modmee_controls_default.txt", txt),
        ("plugins/modmee_core/modmee_core.dll", format!("core {ver}")),
        ("source/CMakeLists.txt", "cmake".to_string()),
    ]
    .iter()
    .map(|(n, d)| (format!("{top}{n}"), d.clone().into_bytes()))
    .collect();
    let borrowed: Vec<(&str, &[u8])> = entries.iter().map(|(n, d)| (n.as_str(), d.as_slice())).collect();
    make_zip(path, &borrowed);
}

fn modmee_files(ver: &str) -> Vec<(String, Vec<u8>)> {
    static N: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let n = N.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
    let z = std::env::temp_dir().join(format!("larp-launcher-custom-modmee-{ver}-{}-{n}.zip", std::process::id()));
    modmee_zip(&z, "", ver);
    let d = files_from_download("en", &z, "ModmeeCharacterEditor-0.22.8.zip", None).unwrap();
    let _ = fs::remove_file(&z);
    d.files
}

#[test]
fn a_vise_plugin_is_detected_by_its_plugins_folder() {
    assert_eq!(
        vise_plugin_root(&["assets/logo.png", "plugins/modmee.asi", "plugins/modmee_core/modmee_core.dll"]).as_deref(),
        Some("plugins/")
    );
    assert_eq!(vise_plugin_root(&["Modmee-0.22/plugins/modmee.asi", "Modmee-0.22/source/x.c"]).as_deref(), Some("Modmee-0.22/plugins/"));
    assert_eq!(vise_plugin_root(&["Plugins/A.ASI"]).as_deref(), Some("Plugins/"));
    // no .asi directly in plugins/
    assert_eq!(vise_plugin_root(&["plugins/readme.txt", "plugins/sub/a.asi"]), None);
    // two top folders
    assert_eq!(vise_plugin_root(&["a/plugins/x.asi", "b/y.txt"]), None);
    // deeper than one top folder
    assert_eq!(vise_plugin_root(&["a/b/plugins/x.asi"]), None);

    let root = tmp("detect");
    let z = root.join("ModmeeCharacterEditor-0.22.8.zip");
    modmee_zip(&z, "", "0.22.8");
    let d = files_from_download("en", &z, "ModmeeCharacterEditor-0.22.8.zip", None).unwrap();
    assert_eq!(d.kind, ModKind::VisePlugin);
    assert_eq!(
        d.files.iter().map(|(n, _)| n.as_str()).collect::<Vec<_>>(),
        ["modmee.asi", "modmee_controls_default.txt", "modmee_core/modmee_core.dll"]
    );
    assert_eq!(d.skipped, ["assets/banner.png", "source/CMakeLists.txt"]);
    assert!(skipped_line("en", &d.skipped).contains("assets/banner.png, source/CMakeLists.txt"));
    // the same below one common top folder
    let z2 = root.join("top.zip");
    modmee_zip(&z2, "ModmeeCharacterEditor-0.22.8/", "0.22.8");
    let d2 = files_from_download("en", &z2, "top.zip", None).unwrap();
    assert_eq!((d2.kind, d2.files.len(), d2.skipped.len()), (ModKind::VisePlugin, 3, 2));
    // plugins/ without an .asi: neither kind
    let z3 = root.join("noasi.zip");
    make_zip(&z3, &[("plugins/readme.txt", b"r"), ("plugins/core.dll", b"c")]);
    assert_eq!(
        files_from_download("en", &z3, "noasi.zip", None).unwrap_err(),
        trf("en", "err.mod_custom_zip_empty", &[("files", "plugins/core.dll, plugins/readme.txt")])
    );
    // a top-level dll wins: the old kind, plugins/ ignored
    let z4 = root.join("both.zip");
    make_zip(&z4, &[("mod.dll", b"M"), ("plugins/x.asi", b"X")]);
    let d4 = files_from_download("en", &z4, "both.zip", None).unwrap();
    assert_eq!((d4.kind, d4.files), (ModKind::Mods, bytes(&[("mod.dll", "M")])));
}

#[test]
fn a_vise_plugin_traversal_or_disabled_entry_is_refused() {
    let root = tmp("plugslip");
    let z = root.join("m.zip");
    make_zip(&z, &[("plugins/a.asi", b"A"), ("plugins/../../evil.dll", b"E")]);
    assert_eq!(
        files_from_download("en", &z, "m.zip", None).unwrap_err(),
        trf("en", "err.zip_unsafe", &[("name", "plugins/../../evil.dll")])
    );
    let z2 = root.join("d.zip");
    make_zip(&z2, &[("plugins/a.asi", b"A"), ("plugins/.disabled/b.asi", b"B")]);
    assert_eq!(
        files_from_download("en", &z2, "d.zip", None).unwrap_err(),
        trf("en", "err.zip_unsafe", &[("name", "plugins/.disabled/b.asi")])
    );
    // and install_custom checks the names again
    let install = larp_with_vise(&root);
    let bad = bytes(&[("../x.asi", "X")]);
    assert_eq!(
        install_custom("en", &install, &bad, &plugin_ci(None, "v1", &[], &ok_save), &no_line).unwrap_err(),
        trf("en", "err.zip_unsafe", &[("name", "../x.asi")])
    );
}

#[test]
fn a_vise_plugin_installs_only_its_plugins_folder_into_bin_plugins() {
    let root = tmp("pluginst");
    let install = larp_with_vise(&root);
    let protected = vise_protected(None);
    let lines = std::cell::RefCell::new(Vec::new());
    let rec = install_custom("en", &install, &modmee_files("0.22.8"), &plugin_ci(None, "v0.22.8", &protected, &ok_save), &|l| {
        lines.borrow_mut().push(l.to_string())
    })
    .unwrap();
    assert_eq!(rec.kind, ModKind::VisePlugin);
    assert_eq!(
        tree(&install.join("bin")),
        ["larp.exe", "plugins/modmee.asi", "plugins/modmee_controls_default.txt", "plugins/modmee_core/modmee_core.dll", "vise_core.dll"]
    );
    assert!(!install.join("mods").exists());
    assert_eq!(
        rec.files.iter().map(|f| f.name.as_str()).collect::<Vec<_>>(),
        ["modmee.asi", "modmee_controls_default.txt", "modmee_core/modmee_core.dll"]
    );
    assert!(lines.borrow().iter().any(|l| l.contains(r"bin\plugins\modmee_core\modmee_core.dll")), "{:?}", lines.borrow());
    assert_eq!(shown_in(rec.kind, "modmee_core/modmee_core.dll"), r"bin\plugins\modmee_core\modmee_core.dll");
    let st = custom_state(&install, &rec);
    assert!(st.installed && st.changed.is_empty());
    assert!(plugin_enabled(&install, &rec));
    // a larp release update keeps them (both places of the switchable .asi)
    let kept = kept_paths(&rec);
    for p in ["bin/plugins/modmee.asi", "bin/plugins/.disabled/modmee.asi", "bin/plugins/modmee_core/modmee_core.dll"] {
        assert!(kept.contains(&p.to_string()), "{p}");
    }
    let mut lstate = crate::paths::LauncherState::default();
    set_custom(&mut lstate, &install, &rec.repo, Some(rec.clone()));
    assert!(crate::bundle::kept_paths_in(&lstate, &install).contains("bin/plugins/modmee.asi"));
}

#[test]
fn a_vise_plugin_is_refused_without_vise() {
    let root = tmp("plugnovise");
    let install = larp(&root);
    assert_eq!(
        install_custom("en", &install, &modmee_files("0.22.8"), &plugin_ci(None, "v0.22.8", &[], &ok_save), &no_line).unwrap_err(),
        tr("en", "err.mod_vise_plugin_no_vise")
    );
    assert_eq!(tree(&install.join("bin")), ["larp.exe"]);
}

#[test]
fn a_vise_plugin_never_overwrites_vise_files_or_foreign_files() {
    let root = tmp("plugprot");
    let install = larp_with_vise(&root);
    let plugins = install.join("bin").join("plugins");
    // a bundled plugin name: refused even when the file is missing
    let protected = vise_protected(None);
    let e = install_custom(
        "en",
        &install,
        &bytes(&[("mine.asi", "M"), ("vise-menu.asi", "X")]),
        &plugin_ci(None, "v1", &protected, &ok_save),
        &no_line,
    )
    .unwrap_err();
    assert_eq!(e, trf("en", "err.mod_foreign_file", &[("file", r"bin\plugins\vise-menu.asi")]));
    assert!(!plugins.exists());
    // a file the VISE record holds or preserves
    let vrec = crate::bundle::BundleRecord {
        tag: "v0.3.1".into(),
        files: vec![crate::bundle::BundleFile { path: "plugins/extra.asi".into(), sha256: "ab".repeat(32) }],
        preserved: vec!["plugins/vise-mnk.ini".into()],
        proxy_backup: false,
        trainer_checked: false,
    };
    let protected = vise_protected(Some(&vrec));
    for name in ["extra.asi", "VISE-MNK.ini"] {
        assert!(
            install_custom(
                "en",
                &install,
                &bytes(&[("mine.asi", "M"), (name, "X")]),
                &plugin_ci(None, "v1", &protected, &ok_save),
                &no_line
            )
            .is_err(),
            "{name}"
        );
    }
    // a foreign file: nothing written, no folder made
    fs::create_dir_all(&plugins).unwrap();
    fs::write(plugins.join("modmee.asi"), b"by hand").unwrap();
    let e =
        install_custom("en", &install, &modmee_files("0.22.8"), &plugin_ci(None, "v0.22.8", &protected, &ok_save), &no_line).unwrap_err();
    assert_eq!(e, trf("en", "err.mod_foreign_file", &[("file", r"bin\plugins\modmee.asi")]));
    assert_eq!(tree(&plugins), ["modmee.asi"]);
    assert!(!plugins.join("modmee_core").exists());
    assert_eq!(fs::read(plugins.join("modmee.asi")).unwrap(), b"by hand");
}

#[test]
fn a_vise_plugin_update_keeps_a_user_changed_file() {
    let root = tmp("plugupd");
    let install = larp_with_vise(&root);
    let plugins = install.join("bin").join("plugins");
    let rec = install_custom("en", &install, &modmee_files("0.22.8"), &plugin_ci(None, "v0.22.8", &[], &ok_save), &no_line).unwrap();
    fs::write(plugins.join("modmee_controls_default.txt"), b"my keys").unwrap();
    assert_eq!(custom_state(&install, &rec).changed, ["modmee_controls_default.txt"]);
    let rec2 = install_custom("en", &install, &modmee_files("0.23.0"), &plugin_ci(Some(&rec), "v0.23.0", &[], &ok_save), &no_line).unwrap();
    assert_eq!(fs::read(plugins.join("modmee_controls_default.txt")).unwrap(), b"my keys");
    assert_eq!(fs::read(plugins.join("modmee.asi")).unwrap(), b"asi 0.23.0");
    assert_eq!(fs::read(plugins.join("modmee_core").join("modmee_core.dll")).unwrap(), b"core 0.23.0");
    // no .bak, and the kept file keeps its old record: still the user's change
    assert_eq!(tree(&plugins), ["modmee.asi", "modmee_controls_default.txt", "modmee_core/modmee_core.dll"]);
    let old_hash = &rec.files.iter().find(|f| f.name == "modmee_controls_default.txt").unwrap().sha256;
    assert_eq!(&rec2.files.iter().find(|f| f.name == "modmee_controls_default.txt").unwrap().sha256, old_hash);
    let st = custom_state(&install, &rec2);
    assert!(st.installed);
    assert_eq!(st.changed, ["modmee_controls_default.txt"]);
}

#[test]
fn a_vise_plugin_delete_removes_only_recorded_unchanged_files_and_emptied_folders() {
    let root = tmp("plugdel");
    let install = larp_with_vise(&root);
    let plugins = install.join("bin").join("plugins");
    fs::create_dir_all(&plugins).unwrap();
    fs::write(plugins.join("vise-menu.asi"), b"vise's").unwrap();
    let rec =
        install_custom("en", &install, &modmee_files("0.22.8"), &plugin_ci(None, "v0.22.8", &vise_protected(None), &ok_save), &no_line)
            .unwrap();
    fs::write(plugins.join("modmee_controls_default.txt"), b"my keys").unwrap();
    let d = delete_custom("en", &install, &rec, &no_line).unwrap();
    assert_eq!(d.removed, ["modmee.asi", "modmee_core/modmee_core.dll"]);
    assert_eq!(d.kept, ["modmee_controls_default.txt"]);
    assert_eq!(tree(&plugins), ["modmee_controls_default.txt", "vise-menu.asi"]);
    assert!(!plugins.join("modmee_core").exists());
    assert!(plugins.is_dir() && install.join("bin").join("vise_core.dll").is_file());
}

#[test]
fn a_vise_plugin_switches_through_the_disabled_folder() {
    let root = tmp("plugswitch");
    let install = larp_with_vise(&root);
    let plugins = install.join("bin").join("plugins");
    let rec = install_custom("en", &install, &modmee_files("0.22.8"), &plugin_ci(None, "v0.22.8", &[], &ok_save), &no_line).unwrap();
    set_plugin_enabled("en", &install, &rec, false).unwrap();
    assert!(!plugins.join("modmee.asi").exists() && plugins.join(".disabled").join("modmee.asi").is_file());
    // only the .asi moves
    assert!(plugins.join("modmee_core").join("modmee_core.dll").is_file());
    assert!(!plugin_enabled(&install, &rec));
    assert!(custom_state(&install, &rec).installed, "switched off is still installed");
    set_plugin_enabled("en", &install, &rec, false).unwrap(); // already off
                                                              // an update keeps it off
    let rec2 = install_custom("en", &install, &modmee_files("0.23.0"), &plugin_ci(Some(&rec), "v0.23.0", &[], &ok_save), &no_line).unwrap();
    assert_eq!(fs::read(plugins.join(".disabled").join("modmee.asi")).unwrap(), b"asi 0.23.0");
    assert!(!plugins.join("modmee.asi").exists() && !plugin_enabled(&install, &rec2));
    // on is refused while its place is taken, nothing moves
    fs::write(plugins.join("modmee.asi"), b"by hand").unwrap();
    assert_eq!(
        set_plugin_enabled("en", &install, &rec2, true).unwrap_err(),
        trf("en", "err.mod_plugin_switch", &[("file", r"bin\plugins\modmee.asi")])
    );
    assert!(plugins.join(".disabled").join("modmee.asi").is_file());
    fs::remove_file(plugins.join("modmee.asi")).unwrap();
    set_plugin_enabled("en", &install, &rec2, true).unwrap();
    assert_eq!(fs::read(plugins.join("modmee.asi")).unwrap(), b"asi 0.23.0");
    assert!(!plugins.join(".disabled").exists() && plugin_enabled(&install, &rec2));
    // switched off, delete finds it in .disabled
    set_plugin_enabled("en", &install, &rec2, false).unwrap();
    let d = delete_custom("en", &install, &rec2, &no_line).unwrap();
    assert_eq!(d.removed.len(), 3);
    assert!(tree(&plugins).is_empty());
    // a mod in mods\ has no switch
    let m = CustomMod { repo: "x/y".into(), asset: "y.dll".into(), tag: None, files: Vec::new(), kind: ModKind::Mods, forge: None };
    assert!(set_plugin_enabled("en", &install, &m, false).is_err());
}

#[test]
fn a_mod_that_changes_its_kind_is_refused_while_installed() {
    let root = tmp("plugkind");
    let install = larp_with_vise(&root);
    let rec = install_custom("en", &install, &bytes(&[("a.dll", "A")]), &ci(None, "v1.0", false, &ok_save), &no_line).unwrap();
    assert_eq!(
        install_custom("en", &install, &modmee_files("0.22.8"), &plugin_ci(Some(&rec), "v2", &[], &ok_save), &no_line).unwrap_err(),
        trf("en", "err.mod_custom_kind_changed", &[("repo", "someone/cool-mod")])
    );
    // without files (deleted) it may change
    let empty = CustomMod { files: Vec::new(), tag: None, ..rec };
    install_custom("en", &install, &modmee_files("0.22.8"), &plugin_ci(Some(&empty), "v2", &[], &ok_save), &no_line).unwrap();
}

#[test]
fn the_kind_survives_launcher_json_and_old_entries_are_mods() {
    let root = tmp("plugjson");
    let install = larp(&root);
    let rec = CustomMod {
        repo: "Modmee/modmee-character-editor".into(),
        asset: "ModmeeCharacterEditor-*.zip".into(),
        tag: Some("v0.22.8".into()),
        files: vec![crate::mods::ModFile { name: "modmee_core/modmee_core.dll".into(), sha256: "ab".repeat(32) }],
        kind: ModKind::VisePlugin,
        forge: None,
    };
    let mut st = crate::paths::LauncherState::default();
    set_custom(&mut st, &install, &rec.repo, Some(rec.clone()));
    let json = serde_json::to_string(&st).unwrap();
    assert!(json.contains(r#""kind":"vise_plugin""#), "{json}");
    let back: crate::paths::LauncherState = serde_json::from_str(&json).unwrap();
    assert_eq!(custom_of(&back, &install, &rec.repo), Some(rec));
    let old: CustomMod = serde_json::from_str(r#"{"repo":"x/y","asset":"y.dll","tag":"v1","files":[]}"#).unwrap();
    assert_eq!(old.kind, ModKind::Mods);
}

// ---------------------------------------------------------------- an added repo is listed at once

fn two_asset_release() -> CustomRelease {
    let a = |n: &str| Asset { name: n.into(), url: String::new(), size: 1, sha256: None };
    CustomRelease {
        tag: "v1.2".into(),
        published: "2026-01-01".into(),
        assets: vec![a("mod-x64-1.2.dll"), a("mod-x86-1.2.dll")],
        sums: None,
    }
}

#[test]
fn a_lookup_stores_a_not_installed_entry() {
    let root = tmp("lookup");
    let install = larp(&root);
    let mut r = two_asset_release();
    // several assets: no pattern yet; it fits any single asset only
    let e = lookup_entry("someone/cool-mod", None, &r);
    assert_eq!((e.asset.as_str(), e.tag.as_deref(), e.files.len(), e.kind), ("", None, 0, ModKind::Mods));
    assert!(latest_matching(std::slice::from_ref(&r), "").is_none());
    r.assets.truncate(1);
    assert!(latest_matching(std::slice::from_ref(&r), "").is_some());
    // one asset: its pattern
    let e = lookup_entry("someone/cool-mod", None, &r);
    assert_eq!(e.asset, "mod-x64-*.dll");
    let mut st = crate::paths::LauncherState::default();
    set_custom(&mut st, &install, &e.repo, Some(e.clone()));
    let list = customs_of(&st, &install);
    assert_eq!(list, std::slice::from_ref(&e));
    assert!(!custom_state(&install, &list[0]).installed);
    assert_eq!(update_items(&install, &list)[0].installed, None);
}

#[test]
fn a_failed_install_leaves_the_entry_listed_and_remove_just_forgets_it() {
    let root = tmp("lookupfail");
    let install = larp(&root);
    let e = lookup_entry("someone/cool-mod", None, &two_asset_release());
    let st = std::cell::RefCell::new(crate::paths::LauncherState::default());
    set_custom(&mut st.borrow_mut(), &install, &e.repo, Some(e.clone()));
    let save = |r: Option<&CustomMod>| {
        // the record save fails (disk full); putting the old entry back works
        match r {
            Some(r) if !r.files.is_empty() => Err("disk full".to_string()),
            _ => {
                set_custom(&mut st.borrow_mut(), &install, "someone/cool-mod", r.cloned());
                Ok(())
            }
        }
    };
    // a VISE plugin without VISE, then a failing save: the entry stays either way
    assert!(install_custom("en", &install, &modmee_files("0.22.8"), &plugin_ci(Some(&e), "v1", &[], &save), &no_line).is_err());
    assert_eq!(
        install_custom("en", &install, &bytes(&[("a.dll", "A")]), &ci(Some(&e), "v1.2", false, &save), &no_line).unwrap_err(),
        "disk full"
    );
    assert_eq!(customs_of(&st.borrow(), &install), std::slice::from_ref(&e));
    assert!(files_in(&install.join("mods")).is_empty());
    // Remove from list: nothing to delete, the entry goes
    assert_eq!(delete_custom("en", &install, &e, &no_line).unwrap(), crate::mods::Deleted::default());
    set_custom(&mut st.borrow_mut(), &install, &e.repo, None);
    assert!(customs_of(&st.borrow(), &install).is_empty());
}

#[test]
fn texts_of_vise_plugins_exist() {
    for key in [
        "err.mod_vise_plugin_no_vise",
        "err.mod_custom_kind_changed",
        "err.mod_custom_pick",
        "err.mod_plugin_switch",
        "msg.mod_vise_plugin",
        "msg.mod_vise_plugin_skipped",
    ] {
        for lang in crate::i18n::LANGS {
            assert_ne!(tr(lang, key), key, "{lang}: {key}");
        }
    }
}
