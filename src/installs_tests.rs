//! Tests of the installations list. Everything happens in temp folders; nothing real is read
//! or written (no launcher.json, no %LOCALAPPDATA%).

use super::*;
use crate::source::Extra;

fn tmp(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("larp-launcher-inst-{name}-{}", std::process::id()));
    let _ = crate::uninstall::remove_tree(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

fn put(p: &Path, bytes: &[u8]) {
    std::fs::create_dir_all(p.parent().unwrap()).unwrap();
    std::fs::write(p, bytes).unwrap();
}

fn make_larp(d: &Path) {
    put(&d.join("bin").join("larp.exe"), b"");
}

fn release(tag: Option<&str>) -> Source {
    Source { release_tag: tag.map(String::from), ..Source::default() }
}

fn branch(name: &str, extras: usize) -> Source {
    Source {
        mode: Mode::Branch,
        branch: name.into(),
        extras: (0..extras).map(|k| Extra { repo: "https://github.com/a/b".into(), branch: format!("x{k}") }).collect(),
        ..Source::default()
    }
}

/// A launcher.json from before installations: one installation for the larp folder in use,
/// named after its source, made the default; its per-folder records stay where they were.
#[test]
fn old_launcher_json_migrates_to_one_installation() {
    let root = tmp("migrate");
    let larp = root.join("CNF-Larp-v1.2.3");
    make_larp(&larp);
    let old = format!(r#"{{"larp_dir":{},"series":"x","lang":"de"}}"#, serde_json::to_string(&larp.display().to_string()).unwrap());
    let mut st: LauncherState = serde_json::from_str(&old).unwrap();
    assert!(st.installations.is_empty() && st.default_install.is_none());
    crate::paths::set_source(&mut st, &larp, release(Some("v1.2.4")));
    let cur = effective_dir(&st, || root.join("Larp"));
    assert_eq!(cur, larp);
    let snap = st.clone();
    assert!(ensure(&mut st, &cur, || derive_name("de", crate::paths::source_for(&snap, &cur).as_ref(), None), "2026-12-09 10:00"));
    assert_eq!(st.installations.len(), 1);
    let i = &st.installations[0];
    assert_eq!((i.id.as_str(), i.name.as_str(), i.created.as_str()), ("inst-1", "Release v1.2.4", "2026-12-09 10:00"));
    assert_eq!(st.default_install.as_deref(), Some("inst-1"));
    assert_eq!(crate::paths::source_for(&st, &larp).unwrap().release_tag.as_deref(), Some("v1.2.4"), "kept by folder");
    // once only
    assert!(!ensure(&mut st, &cur, || "other".into(), "x"));
    assert_eq!(st.installations.len(), 1);
    // no larp_dir at all: the default folder
    let mut fresh = LauncherState::default();
    let cur = effective_dir(&fresh, || root.join("Larp"));
    assert_eq!(cur, root.join("Larp"));
    ensure(&mut fresh, &cur, || "larp".into(), "t");
    assert_eq!(fresh.installations[0].dir, root.join("Larp").display().to_string());
    let _ = crate::uninstall::remove_tree(&root);
}

#[test]
fn derived_names() {
    assert_eq!(derive_name("de", Some(&release(Some("v1.2.4"))), None), "Release v1.2.4");
    assert_eq!(derive_name("de", Some(&release(Some("v1.2.4"))), Some("v1.2.5")), "Release v1.2.5", "installed first");
    assert_eq!(derive_name("en", Some(&release(None)), None), "Latest release");
    assert_eq!(derive_name("de", Some(&branch("main", 0)), None), "main");
    assert_eq!(derive_name("de", Some(&branch("main", 1)), None), "main + 1 Erweiterung");
    assert_eq!(derive_name("de", Some(&branch("main", 2)), None), "main + 2 Erweiterungen");
    assert_eq!(derive_name("en", Some(&branch("", 3)), None), "main + 3 extensions");
    assert_eq!(derive_name("de", None, None), "larp");
    let long = derive_name("de", Some(&branch(&"b".repeat(60), 0)), None);
    assert_eq!(long.chars().count(), NAME_MAX);
}

#[test]
fn names_are_unique() {
    let mut st = LauncherState::default();
    let root = tmp("unique");
    let a = add(&mut st, "de", "main", &root.join("a"), None, "t").unwrap();
    let b = add(&mut st, "de", "main", &root.join("b"), None, "t").unwrap();
    let c = add(&mut st, "de", "MAIN", &root.join("c"), None, "t").unwrap();
    let names: Vec<_> = st.installations.iter().map(|i| i.name.as_str()).collect();
    assert_eq!(names, ["main", "main (2)", "MAIN (3)"]);
    assert_eq!((a.as_str(), b.as_str(), c.as_str()), ("inst-1", "inst-2", "inst-3"));
    // renaming to its own name keeps it; to another's gets a suffix
    assert_eq!(rename(&mut st, "de", &b, "main (2)").unwrap(), "main (2)");
    assert_eq!(rename(&mut st, "de", &c, "main").unwrap(), "main (3)");
    // the suffix fits into the length limit
    let long = "x".repeat(NAME_MAX);
    add(&mut st, "de", &long, &root.join("d"), None, "t").unwrap();
    let e = add(&mut st, "de", &long, &root.join("e"), None, "t").unwrap();
    let n = &by_id(&st, &e).unwrap().name;
    assert!(n.ends_with(" (2)") && n.chars().count() == NAME_MAX, "{n}");
    // a folder is listed once
    assert_eq!(
        add(&mut st, "de", "again", &root.join("a"), None, "t"),
        Err(trf("de", "err.inst_dup_dir", &[("p", &root.join("a").display().to_string()), ("name", "main")]))
    );
    // ids are not reused after a remove
    remove(&mut st, "de", &e, &root.join("a")).unwrap();
    assert_eq!(add(&mut st, "de", "f", &root.join("f"), None, "t").unwrap(), "inst-5");
    let _ = crate::uninstall::remove_tree(&root);
}

#[test]
fn rename_validation() {
    assert_eq!(validate_name("de", "  Mein larp  "), Ok("Mein larp".into()));
    assert_eq!(validate_name("de", "   "), Err(tr("de", "err.inst_name_empty").into()));
    assert_eq!(validate_name("de", ""), Err(tr("de", "err.inst_name_empty").into()));
    assert_eq!(validate_name("de", "a\tb"), Err(tr("de", "err.inst_name_control").into()));
    assert_eq!(validate_name("de", "a\u{7}"), Err(tr("de", "err.inst_name_control").into()));
    let forty = "ä".repeat(40);
    assert_eq!(validate_name("de", &forty), Ok(forty.clone()), "characters, not bytes");
    assert_eq!(validate_name("de", &format!("{forty}x")), Err(trf("de", "err.inst_name_long", &[("n", "40")])));
    let mut st = LauncherState::default();
    let id = add(&mut st, "de", "a", Path::new(r"C:\x\a"), None, "t").unwrap();
    assert!(rename(&mut st, "de", &id, "\n").is_err());
    assert_eq!(by_id(&st, &id).unwrap().name, "a", "unchanged after a refusal");
    assert_eq!(rename(&mut st, "de", "inst-99", "b"), Err(trf("de", "err.inst_unknown", &[("id", "inst-99")])));
}

#[test]
fn default_follows_removal() {
    let root = tmp("default");
    let mut st = LauncherState::default();
    let a = add(&mut st, "de", "a", &root.join("a"), None, "2026-01-01 10:00").unwrap();
    let b = add(&mut st, "de", "b", &root.join("b"), None, "t").unwrap();
    let c = add(&mut st, "de", "c", &root.join("c"), None, "t").unwrap();
    assert_eq!(st.default_install.as_deref(), Some(a.as_str()), "the first one added");
    switch_to(&mut st, "de", &c, "2026-03-01 10:00").unwrap();
    switch_to(&mut st, "de", &b, "2026-02-01 10:00").unwrap();
    set_default(&mut st, "de", &b).unwrap();
    assert!(set_default(&mut st, "de", "nope").is_err());
    // the default (and current) goes: the most recently used of the rest is the default and
    // the current folder switches to it
    let r = remove(&mut st, "de", &b, &root.join("b")).unwrap();
    assert_eq!(st.default_install.as_deref(), Some(c.as_str()));
    assert_eq!(r.switched_to.as_deref(), Some(root.join("c").as_path()));
    assert_eq!(effective_dir(&st, PathBuf::new), root.join("c"));
    // a non-current, non-default one: nothing else changes
    let r = remove(&mut st, "de", &a, &root.join("c")).unwrap();
    assert_eq!(r.switched_to, None);
    assert_eq!(st.default_install.as_deref(), Some(c.as_str()));
    // the last one stays
    assert_eq!(remove(&mut st, "de", &c, &root.join("c")), Err(tr("de", "err.inst_last").to_string()));
    // a default that points nowhere is repaired by ensure
    st.default_install = Some("gone".into());
    assert!(ensure(&mut st, &root.join("c"), || "x".into(), "t"));
    assert_eq!(st.default_install.as_deref(), Some(c.as_str()));
    let _ = crate::uninstall::remove_tree(&root);
}

#[test]
fn switching_changes_the_effective_folder() {
    let root = tmp("switch");
    let mut st = LauncherState::default();
    let cur = effective_dir(&st, || root.join("Larp"));
    ensure(&mut st, &cur, || "main".into(), "t");
    let b = add(&mut st, "de", "b", &root.join("larp-b"), None, "t").unwrap();
    assert_eq!(effective_dir(&st, || root.join("Larp")), root.join("Larp"), "adding does not switch");
    assert_eq!(switch_to(&mut st, "de", &b, "2026-12-09 12:00").unwrap(), root.join("larp-b"));
    assert_eq!(effective_dir(&st, || root.join("Larp")), root.join("larp-b"));
    assert_eq!(by_id(&st, &b).unwrap().last_used.as_deref(), Some("2026-12-09 12:00"));
    assert!(view(&st, &root.join("larp-b"), by_id(&st, &b).unwrap()).is_current);
    assert!(!view(&st, &root.join("larp-b"), &st.installations[0]).is_current);
    assert!(switch_to(&mut st, "de", "inst-77", "t").is_err());
    // the folder row moves the current installation along, unless the new folder is listed
    retarget(&mut st, &root.join("larp-b"), &root.join("moved"));
    assert_eq!(by_id(&st, &b).unwrap().dir, root.join("moved").display().to_string());
    retarget(&mut st, &root.join("moved"), &root.join("Larp"));
    assert_eq!(by_id(&st, &b).unwrap().dir, root.join("moved").display().to_string());
    // a start notes the last use
    touch(&mut st, &root.join("moved"), "2026-12-10 08:00");
    assert_eq!(by_id(&st, &b).unwrap().last_used.as_deref(), Some("2026-12-10 08:00"));
    let _ = crate::uninstall::remove_tree(&root);
}

#[test]
fn new_installation_folder_suggestion_and_checks() {
    let root = tmp("suggest");
    let none = |_: &Path| false;
    assert_eq!(suggest_dir(&root, "Release v1.2.4", none), root.join("larp-release-v1-2-4"));
    assert_eq!(suggest_dir(&root, "main + 2 Erweiterungen", none), root.join("larp-main-2-erweiterungen"));
    assert_eq!(suggest_dir(&root, "Ärger!", none), root.join("larp-rger"));
    assert_eq!(suggest_dir(&root, "§§§", none), root.join("larp-2"));
    // taken (listed, or a folder with other files in it): the next number
    std::fs::create_dir_all(root.join("larp-main")).unwrap();
    put(&root.join("larp-main").join("notes.txt"), b"mine");
    let taken = |p: &Path| crate::paths::check_target("de", p).is_err();
    assert_eq!(suggest_dir(&root, "main", taken), root.join("larp-main-2"));
    // the suggested folder passes the same checks as the folder picker; others do not
    assert_eq!(crate::paths::check_target("de", &root.join("larp-main-2")), Ok(crate::paths::Target::Fresh));
    assert!(crate::paths::check_target("de", &root.join("larp-main")).is_err());
    assert!(crate::paths::check_target("de", Path::new("larp-main")).is_err(), "relative");
    assert!(crate::paths::check_target("de", &root.join("nope").join("larp-x")).is_err(), "missing parent");
    let _ = crate::uninstall::remove_tree(&root);
}

/// Settings and saves go over once larp is installed in the new folder; markers of the old
/// folder stay behind, files the new one has already stay.
#[test]
fn settings_and_saves_are_taken_over_after_the_first_install() {
    let root = tmp("copy");
    let (from, to) = (root.join("a"), root.join("b"));
    make_larp(&from);
    put(&from.join("controls.ini"), b"[keys]\njump = space\n");
    put(&from.join("launcher-options.ini"), b"hdr = on\nlarp_started = true\nframe_rate_copied = true\n[x]\nlarp_started = keep\n");
    put(&from.join("data").join("7952987A").join("settings.ini"), b"[a]\nb = 1\n");
    put(&from.join("data").join("7952987A").join("saves").join("slot1.sav"), b"save");
    put(&from.join("cache").join("shader.bin"), b"cache");
    let mut st = LauncherState::default();
    let id = add(&mut st, "de", "b", &to, Some(&from), "t").unwrap();
    assert!(view(&st, &to, by_id(&st, &id).unwrap()).copy_pending);
    // not installed yet: nothing to do, still pending
    assert_eq!(take_pending_copy(&mut st, &to), None);
    assert!(by_id(&st, &id).unwrap().copy_from.is_some());
    make_larp(&to);
    put(&to.join("controls.ini"), b"new");
    let src = take_pending_copy(&mut st, &to).unwrap();
    assert_eq!(src, from);
    assert!(by_id(&st, &id).unwrap().copy_from.is_none(), "taken once");
    let n = copy_data("de", &src, &to).unwrap();
    assert_eq!(n, 3);
    assert_eq!(std::fs::read(to.join("controls.ini")).unwrap(), b"new", "kept");
    assert_eq!(std::fs::read_to_string(to.join("launcher-options.ini")).unwrap(), "hdr = on\n[x]\nlarp_started = keep\n");
    assert_eq!(std::fs::read(to.join("data").join("7952987A").join("saves").join("slot1.sav")).unwrap(), b"save");
    assert!(!to.join("cache").exists(), "the shader cache stays per installation");
    // a copy from itself is never pending
    add(&mut st, "de", "c", &root.join("c"), Some(&root.join("c")), "t").unwrap();
    assert!(st.installations[1].copy_from.is_none());
    let _ = crate::uninstall::remove_tree(&root);
}

/// "Also copy the shader & pipeline cache": noted on the new installation, taken once after its
/// first install, never from its own folder, kept in launcher.json only while pending.
#[test]
fn pending_cache_copy_is_taken_once_after_the_install() {
    let root = tmp("cachecopy");
    let (from, to) = (root.join("a"), root.join("b"));
    make_larp(&from);
    let mut st = LauncherState::default();
    let id = add(&mut st, "de", "b", &to, None, "t").unwrap();
    let json = serde_json::to_string(by_id(&st, &id).unwrap()).unwrap();
    assert!(!json.contains("cache_from"), "{json}");
    set_pending_cache(&mut st, "de", &id, &from).unwrap();
    let v = view(&st, &to, by_id(&st, &id).unwrap());
    assert!(v.cache_pending && !v.copy_pending);
    let json = serde_json::to_string(by_id(&st, &id).unwrap()).unwrap();
    let back: Installation = serde_json::from_str(&json).unwrap();
    assert_eq!(back.cache_from.as_deref(), Some(from.display().to_string().as_str()));
    // not installed yet: still pending
    assert_eq!(take_pending_cache(&mut st, &to), None);
    make_larp(&to);
    assert_eq!(take_pending_cache(&mut st, &to), Some(from.clone()));
    assert_eq!(take_pending_cache(&mut st, &to), None, "taken once");
    assert!(!view(&st, &to, by_id(&st, &id).unwrap()).cache_pending);
    // never from its own folder; an unknown id is refused
    set_pending_cache(&mut st, "de", &id, &to).unwrap();
    assert!(by_id(&st, &id).unwrap().cache_from.is_none());
    assert!(set_pending_cache(&mut st, "de", "inst-99", &from).is_err());
    let _ = crate::uninstall::remove_tree(&root);
}

fn fake_env(root: &Path, larp: &Path) -> crate::uninstall::Env {
    let profile = root.join("Users").join("me");
    crate::uninstall::Env {
        larp_dir: larp.to_path_buf(),
        local: Some(profile.join("AppData").join("Local")),
        appdata: Some(profile.join("AppData").join("Roaming")),
        documents: Some(profile.join("Documents")),
        temp: Some(root.join("Temp")),
        system: vec![root.join("Windows"), root.join("Program Files")],
        profile: Some(profile),
        ..Default::default()
    }
}

/// "Remove from list" leaves the folder; "delete folder too" goes through the uninstaller's
/// checks: a folder it does not recognise or protects is never deleted.
#[test]
fn remove_from_list_or_delete_the_folder() {
    let root = tmp("remove");
    let local = root.join("Users").join("me").join("AppData").join("Local");
    let (a, b) = (local.join("Larp"), local.join("larp-test"));
    make_larp(&a);
    make_larp(&b);
    put(&b.join("data").join("7952987A").join("saves").join("slot1.sav"), b"save");
    put(&b.join("my-notes.txt"), b"mine");
    let mut st = LauncherState::default();
    ensure(&mut st, &a, || "main".into(), "t");
    let id_b = add(&mut st, "de", "test", &b, None, "t").unwrap();
    crate::paths::set_source(&mut st, &b, branch("dev", 0));
    // only from the list: the folder and its records stay
    let mut only = st.clone();
    remove(&mut only, "de", &id_b, &a).unwrap();
    assert!(by_dir(&only, &b).is_none() && crate::paths::is_larp_dir(&b));
    assert!(crate::paths::source_for(&only, &b).is_some());
    // the folder too, with the saves rescued to Documents
    let env = fake_env(&root, &b);
    let out = delete_folder("de", &env, true, "2026-12-09 10-00", &mut || {}, &|_| {}).unwrap();
    assert!(out.failures.is_empty(), "{:?}", out.failures);
    assert!(!crate::paths::is_larp_dir(&b) && !b.join("bin").exists() && !b.join("data").exists());
    assert_eq!(std::fs::read(b.join("my-notes.txt")).unwrap(), b"mine", "the user's own file stays");
    let saves = out.saves_dir.expect("saves moved");
    assert!(saves.starts_with(root.join("Users").join("me").join("Documents")));
    remove(&mut st, "de", &id_b, &a).unwrap();
    forget_folder(&mut st, &b);
    assert!(crate::paths::source_for(&st, &b).is_none());
    // a folder that is no larp folder is refused, nothing deleted
    let docs_like = local.join("Stuff");
    put(&docs_like.join("letter.txt"), b"keep");
    let e = delete_folder("de", &fake_env(&root, &docs_like), false, "s", &mut || {}, &|_| {}).unwrap_err();
    assert!(e.contains(&docs_like.display().to_string()), "{e}");
    assert!(docs_like.join("letter.txt").is_file());
    // a protected folder (the user's Documents, made to look like larp) is refused
    let docs = root.join("Users").join("me").join("Documents");
    make_larp(&docs);
    let e = delete_folder("de", &fake_env(&root, &docs), false, "s", &mut || {}, &|_| {}).unwrap_err();
    assert_eq!(e, trf("de", "err.uninst_protected", &[("p", &docs.display().to_string())]));
    assert!(crate::paths::is_larp_dir(&docs));
    // a missing folder: nothing to delete
    assert!(delete_folder("de", &fake_env(&root, &local.join("gone")), false, "s", &mut || {}, &|_| {}).is_ok());
    let _ = crate::uninstall::remove_tree(&root);
}

/// launcher.json's shape: the list and the default only when there is one; a broken entry
/// costs only itself; the rest of an old file loads as before.
#[test]
fn json_shape() {
    let st = LauncherState { lang: Some("de".into()), ..Default::default() };
    let json = serde_json::to_string(&st).unwrap();
    assert!(!json.contains("installations") && !json.contains("default_install"), "{json}");
    let mut st = st;
    let id = add(&mut st, "de", "Release v1.2.4", Path::new(r"C:\Users\me\AppData\Local\Larp"), None, "2026-12-09 10:00").unwrap();
    let v: serde_json::Value = serde_json::to_value(&st).unwrap();
    assert_eq!(v["default_install"], serde_json::json!(id));
    assert_eq!(
        v["installations"],
        serde_json::json!([{ "id": "inst-1", "name": "Release v1.2.4", "dir": r"C:\Users\me\AppData\Local\Larp", "created": "2026-12-09 10:00" }])
    );
    let back: LauncherState = serde_json::from_value(v).unwrap();
    assert_eq!(back, st);
    let broken: LauncherState = serde_json::from_str(
        r#"{"lang":"fr","installations":[{"id":"inst-1","name":"a","dir":"C:\\a"},7,{"id":"","dir":"C:\\b"},{"id":"inst-3","dir":" "},{"id":"inst-2","name":"b","dir":"C:\\b","last_used":"2026-12-01 10:00"}],"default_install":"inst-2"}"#,
    )
    .unwrap();
    assert_eq!(broken.lang.as_deref(), Some("fr"));
    assert_eq!(broken.installations.iter().map(|i| i.id.as_str()).collect::<Vec<_>>(), ["inst-1", "inst-2"]);
    let bad_list: LauncherState = serde_json::from_str(r#"{"lang":"fr","installations":{"a":1}}"#).unwrap();
    assert!(bad_list.installations.is_empty() && bad_list.lang.as_deref() == Some("fr"));
}
