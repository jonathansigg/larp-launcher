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
    let mut v: Vec<String> = fs::read_dir(dir).map(|es| es.flatten().map(|e| e.file_name().to_string_lossy().into_owned()).collect()).unwrap_or_default();
    v.sort();
    v
}

fn ci<'a>(old: Option<&'a CustomMod>, tag: &'a str, repair: bool, save: &'a dyn Fn(Option<&CustomMod>) -> Result<(), String>) -> CustomInstall<'a> {
    CustomInstall { repo: "someone/cool-mod", pattern: "cool-mod-*.zip", tag, old, repair, save }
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
        assert_eq!(parse_repo_input("en", input).unwrap(), want, "{input}");
    }
    assert_eq!(parse_repo_input("en", "http://github.com/a/b").unwrap_err(), tr("en", "err.repo_scheme"));
    for bad in ["", "someone", "a/b/c", "https://gitlab.com/a/b", "https://github.com/a", "some one/x", "../x", "a/..", "a/b?x", "git@github.com:a/b.git", "a_b/c"] {
        assert!(parse_repo_input("en", bad).is_err(), "{bad}");
    }
}

#[test]
fn curated_repos_cannot_be_added_again() {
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
        release("v1.1", "2026-02-01", false, &[("cool-mod-1.1.zip", None), ("Cool.ASI", None), ("setup.exe", None), ("SHA256SUMS.txt", None)])
    );
    let r = newest("en", "someone/cool-mod", &json).unwrap();
    assert_eq!(r.tag, "v1.1");
    assert_eq!(r.assets.iter().map(|a| a.name.as_str()).collect::<Vec<_>>(), ["cool-mod-1.1.zip", "Cool.ASI"]);
    assert_eq!(r.sums.as_ref().map(|a| a.name.as_str()), Some("SHA256SUMS.txt"));
    // none suitable
    let json = format!("[{}]", release("v1.0", "2026-01-01", false, &[("setup.exe", None), ("readme.md", None)]));
    assert_eq!(newest("en", "someone/cool-mod", &json).unwrap_err(), trf("en", "err.mod_custom_no_asset", &[("repo", "someone/cool-mod"), ("tag", "v1.0")]));
    assert_eq!(newest("en", "someone/cool-mod", "[]").unwrap_err(), trf("en", "err.mod_custom_no_release", &[("repo", "someone/cool-mod")]));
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
    assert_eq!(files, bytes(&[("a.dll", "A"), ("b.ASI", "B")]));
    // a single dll asset is the mod itself
    let d = root.join("plain.dll");
    fs::write(&d, b"P").unwrap();
    assert_eq!(files_from_download("en", &d, "plain.dll", None).unwrap(), bytes(&[("plain.dll", "P")]));
}

#[test]
fn a_zip_with_nested_dlls_only_is_refused_with_its_contents() {
    let root = tmp("nested");
    let z = root.join("m.zip");
    make_zip(&z, &[("Mod/a.dll", b"A"), ("Mod/readme.txt", b"r")]);
    assert_eq!(
        files_from_download("en", &z, "m.zip", None).unwrap_err(),
        trf("en", "err.mod_custom_zip_empty", &[("files", "Mod/a.dll, Mod/readme.txt")])
    );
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
    assert_eq!(files_from_download("en", &z, "m.zip", Some(&good)).unwrap().len(), 1);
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
    let rec = install_custom("en", &install, &bytes(&[("a.dll", "A"), ("b.asi", "B")]), &ci(None, "v1.0", false, &ok_save), &no_line).unwrap();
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

#[test]
fn install_refuses_an_existing_foreign_file() {
    let root = tmp("foreign");
    let install = larp(&root);
    fs::create_dir_all(install.join("mods")).unwrap();
    fs::write(install.join("mods").join("worldsmith.dll"), b"ws").unwrap();
    let e = install_custom("en", &install, &bytes(&[("new.dll", "N"), ("WorldSmith.dll", "X")]), &ci(None, "v1.0", false, &ok_save), &no_line).unwrap_err();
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
    assert_eq!(install_custom("en", &install, &bytes(&[("a.dll", "A")]), &ci(None, "v1.0", false, &fail), &no_line).unwrap_err(), "disk full");
    assert!(files_in(&install.join("mods")).is_empty());
}

#[test]
fn delete_removes_only_recorded_unchanged_files() {
    let root = tmp("delete");
    let install = larp(&root);
    let rec = install_custom("en", &install, &bytes(&[("a.dll", "A"), ("b.dll", "B")]), &ci(None, "v1.0", false, &ok_save), &no_line).unwrap();
    fs::write(install.join("mods").join("b.dll"), b"changed").unwrap();
    fs::write(install.join("mods").join("other.dll"), b"o").unwrap();
    let d = delete_custom("en", &install, &rec, &no_line).unwrap();
    assert_eq!(d.removed, ["a.dll"]);
    assert_eq!(d.kept, ["b.dll"]);
    assert_eq!(files_in(&install.join("mods")), ["b.dll", "other.dll"]);
    // nothing installed: still fine (Remove from list)
    let empty = CustomMod { repo: "x/y".into(), asset: "y.dll".into(), tag: None, files: Vec::new() };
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
    };
    let mut st = crate::paths::LauncherState::default();
    set_custom(&mut st, &install, "someone/cool-mod", Some(rec.clone()));
    set_custom(&mut st, &install, "other/mod", Some(CustomMod { repo: "other/mod".into(), asset: "m.dll".into(), tag: None, files: Vec::new() }));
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
        UpdateItem { id: "custom:someone/cool-mod".into(), repo: "someone/cool-mod".into(), installed: Some("v1.1".into()), rule: Rule::Custom("cool-mod-*.zip".into()) },
        UpdateItem { id: "custom:someone/current".into(), repo: "someone/cool-mod".into(), installed: Some("1.2".into()), rule: Rule::Custom("cool-mod-*.zip".into()) },
        UpdateItem { id: "worldsmith".into(), repo: "worldsmithh/WorldSmithTrainerVI".into(), installed: Some("v1.0.0".into()), rule: Rule::Curated(crate::mods::find("worldsmith").unwrap()) },
        UpdateItem { id: "custom:gone/away".into(), repo: "gone/away".into(), installed: Some("v1".into()), rule: Rule::Custom("x.dll".into()) },
    ];
    let mut calls: Vec<String> = Vec::new();
    let mut fetch = |o: &str, r: &str| {
        calls.push(format!("{o}/{r}"));
        match r {
            "cool-mod" => Ok(custom_json.clone()),
            "WorldSmithTrainerVI" => Ok(ws_json.clone()),
            _ => Err("HTTP 404".to_string()),
        }
    };
    let rows = check_updates(&items, &mut fetch);
    // one request per repo
    assert_eq!(calls, ["someone/cool-mod", "worldsmithh/WorldSmithTrainerVI", "gone/away"]);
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
    let rows = check_updates(&items, &mut |_, _| Ok(cool_json()));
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
    let rec = install_custom("en", &install, &bytes(&[("a.dll", "A"), ("b.dll", "B")]), &ci(None, "v1.1", false, &ok_save), &no_line).unwrap();
    fs::remove_file(install.join("mods").join("b.dll")).unwrap();
    assert!(!custom_state(&install, &rec).installed);
    let items = update_items(&install, std::slice::from_ref(&rec));
    assert_eq!(items[0].installed, None);
    let rows = check_updates(&items, &mut |_, _| Ok(cool_json()));
    assert_eq!(rows[0].latest.as_deref(), Some("v1.2"));
    // the remaining file is ours and unchanged: the repair rewrites both
    let fixed = install_custom("en", &install, &bytes(&[("a.dll", "A"), ("b.dll", "B")]), &ci(Some(&rec), "v1.1", false, &ok_save), &no_line).unwrap();
    assert!(custom_state(&install, &fixed).installed);
    assert_eq!(files_in(&install.join("mods")), ["a.dll", "b.dll"]);
    // a changed remaining file is reported, so the row can ask for the repair
    fs::remove_file(install.join("mods").join("b.dll")).unwrap();
    fs::write(install.join("mods").join("a.dll"), b"changed").unwrap();
    assert_eq!(custom_state(&install, &fixed).changed, ["a.dll"]);
    // and an installed one still gives its tag
    let ok = install_custom("en", &install, &bytes(&[("a.dll", "A"), ("b.dll", "B")]), &ci(Some(&fixed), "v1.1", true, &ok_save), &no_line).unwrap();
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
    let items = vec![UpdateItem { id: "c".into(), repo: "someone/cool-mod".into(), installed: Some("v1.2".into()), rule: Rule::Custom("cool-mod-*.zip".into()) }];
    let rows = check_updates(&items, &mut |_, _| Ok(json.clone()));
    assert_eq!((rows[0].latest.as_deref(), rows[0].update), (Some("v1.1"), false));
}
