use super::*;
use crate::custom_mods::CustomMod;
use crate::mods::{sha256_hex, ModRecord};
use std::cell::RefCell;
use std::path::PathBuf;

fn tmp(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("larp-launcher-order-{}-{}", name, std::process::id()));
    let _ = fs::remove_dir_all(&d);
    fs::create_dir_all(&d).unwrap();
    d
}

/// A temp larp folder (`bin\larp.exe`) with `mods\` under `root`.
fn larp(root: &Path) -> PathBuf {
    let d = root.join("Larp");
    fs::create_dir_all(d.join("bin")).unwrap();
    fs::create_dir_all(d.join(MODS_DIR)).unwrap();
    fs::write(d.join("bin").join("larp.exe"), b"").unwrap();
    d
}

fn s(v: &[&str]) -> Vec<String> {
    v.iter().map(|x| x.to_string()).collect()
}

fn files_in(dir: &Path) -> Vec<String> {
    let mut v: Vec<String> = fs::read_dir(dir).unwrap().map(|e| e.unwrap().file_name().to_string_lossy().into_owned()).collect();
    v.sort();
    v
}

/// Writes `name` with `content` into `mods\` and gives its record.
fn put(install: &Path, name: &str, content: &[u8]) -> ModFile {
    fs::write(install.join(MODS_DIR).join(name), content).unwrap();
    ModFile { name: name.to_string(), sha256: sha256_hex(content) }
}

fn custom(repo: &str, files: Vec<ModFile>) -> CustomMod {
    CustomMod { repo: repo.into(), asset: "x.dll".into(), tag: Some("v1".into()), files, kind: ModKind::Mods, forge: None }
}

fn no_line(_: &str) {}

fn ok_save(_: &LauncherState) -> Result<(), String> {
    Ok(())
}

// ---------------------------------------------------------------- effective order

#[test]
fn effective_order_sorts_like_larp_byte_order() {
    let names = s(&["b.dll", "a.dll", "A.dll", "_u.dll", "Z.asi", "2.asi", "10-x.dll", "09-y.asi"]);
    // digits before upper case before `_` before lower case; prefixes by their digits
    assert_eq!(effective_order(&names), s(&["09-y.asi", "10-x.dll", "2.asi", "A.dll", "Z.asi", "_u.dll", "a.dll", "b.dll"]));
}

#[test]
fn effective_order_leaves_asi_to_a_plugin_host_after_the_dlls() {
    // larp's own test: Kerosene.asi sorts before ViceHook.dll but is the host's
    let names = s(&["zeta.dll", "Kerosene.asi", "ViceHook.dll", "alpha.dll"]);
    assert_eq!(effective_order(&names), s(&["ViceHook.dll", "alpha.dll", "zeta.dll", "Kerosene.asi"]));
    assert_eq!(host_of(&names).as_deref(), Some("ViceHook.dll"));
    assert_eq!(effective_order(&s(&["b.asi", "a.dll"])), s(&["a.dll", "b.asi"]));
}

#[test]
fn prefixes_and_fixed_names() {
    assert_eq!(split_prefix("10-cool.dll"), (Some(10), "cool.dll"));
    assert_eq!(split_prefix("1-cool.dll"), (None, "1-cool.dll"));
    assert_eq!(split_prefix("10-"), (None, "10-"));
    assert!(is_fixed_name("dxgi.dll") && is_fixed_name("DXGI.DLL") && is_fixed_name("20-version.dll") && is_fixed_name("ViceHook.dll"));
    assert!(!is_fixed_name("worldsmith.dll"));
    assert!(is_load_file("a.ASI") && is_load_file("b.Dll") && !is_load_file("c.dll.bak"));
}

// ---------------------------------------------------------------- plan

#[test]
fn plan_numbers_in_steps_of_ten_and_moves_one_up_or_down() {
    let current = s(&["a.dll", "b.asi", "c.dll"]);
    // c up one place: a, c, b
    let p = plan_renames(&current, &s(&["a.dll", "c.dll", "b.asi"]), &[]).unwrap();
    assert_eq!(
        p.renames,
        vec![("a.dll".into(), "10-a.dll".into()), ("c.dll".into(), "20-c.dll".into()), ("b.asi".into(), "30-b.asi".into())]
    );
    assert_eq!(p.result, s(&["10-a.dll", "20-c.dll", "30-b.asi"]));
    assert!(p.exact);
    // then a down one place: c, a, b; the old prefixes are replaced, unchanged names stay
    let now = p.result.clone();
    let p = plan_renames(&now, &s(&["20-c.dll", "10-a.dll", "30-b.asi"]), &[]).unwrap();
    assert_eq!(p.renames, vec![("20-c.dll".into(), "10-c.dll".into()), ("10-a.dll".into(), "20-a.dll".into())]);
    assert_eq!(p.result, s(&["10-c.dll", "20-a.dll", "30-b.asi"]));
    // the same order again renames nothing
    assert!(plan_renames(&p.result, &p.result, &[]).unwrap().renames.is_empty());
}

#[test]
fn plan_never_renames_fixed_or_foreign_files() {
    let current = s(&["dxgi.dll", "hand.asi", "15-mine.dll", "a.dll", "b.dll"]);
    let fixed = s(&["dxgi.dll", "hand.asi", "15-mine.dll"]);
    let p = plan_renames(&current, &s(&["15-mine.dll", "b.dll", "a.dll", "dxgi.dll", "hand.asi"]), &fixed).unwrap();
    assert!(p.renames.iter().all(|(f, _)| !fixed.contains(f)));
    assert_eq!(p.renames, vec![("b.dll".into(), "10-b.dll".into()), ("a.dll".into(), "20-a.dll".into())]);
    // 15-mine.dll sorts between the two: the result says so
    assert_eq!(p.result, s(&["10-b.dll", "15-mine.dll", "20-a.dll", "dxgi.dll", "hand.asi"]));
    assert!(!p.exact);
}

#[test]
fn plan_refuses_a_name_a_fixed_file_has_and_too_many_files() {
    let current = s(&["10-a.dll", "a.dll"]);
    assert_eq!(plan_renames(&current, &current, &s(&["10-a.dll"])), Err(PlanError::Taken("10-a.dll".into())));
    // two movable files with the same name without prefix still get different names
    let current = s(&["20-a.dll", "a.dll"]);
    assert_eq!(plan_renames(&current, &current, &[]).unwrap().result, s(&["10-a.dll", "20-a.dll"]));
    let many: Vec<String> = (0..100).map(|i| format!("m{i}.dll")).collect();
    assert_eq!(plan_renames(&many, &many, &[]), Err(PlanError::TooMany));
    // more than nine: closer steps, still in order
    let twelve: Vec<String> = (0..12).map(|i| format!("m{i:02}.dll")).collect();
    let p = plan_renames(&twelve, &twelve, &[]).unwrap();
    assert_eq!(p.renames[0].1, "08-m00.dll");
    assert_eq!(p.renames[11].1, "96-m11.dll");
    assert!(p.exact);
}

// ---------------------------------------------------------------- renaming

#[test]
fn apply_never_overwrites_an_existing_file() {
    let root = tmp("no-overwrite");
    let dir = root.join("mods");
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join("a.dll"), b"a").unwrap();
    fs::write(dir.join("10-a.dll"), b"someone else's").unwrap();
    let e = apply_renames("en", &dir, &[("a.dll".into(), "10-a.dll".into())]).unwrap_err();
    assert_eq!(e, trf("en", "err.order_taken", &[("file", "10-a.dll")]));
    assert_eq!(fs::read(dir.join("10-a.dll")).unwrap(), b"someone else's");
    assert_eq!(fs::read(dir.join("a.dll")).unwrap(), b"a");
    // the no-replace rename itself refuses too
    assert!(rename_no_replace(&dir.join("a.dll"), &dir.join("10-a.dll")).is_err());
    assert_eq!(fs::read(dir.join("10-a.dll")).unwrap(), b"someone else's");
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn apply_swaps_names_through_temp_names() {
    let root = tmp("swap");
    let dir = root.join("mods");
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join("10-a.dll"), b"a").unwrap();
    fs::write(dir.join("20-b.dll"), b"b").unwrap();
    apply_renames("en", &dir, &[("10-a.dll".into(), "20-a.dll".into()), ("20-b.dll".into(), "10-b.dll".into())]).unwrap();
    assert_eq!(files_in(&dir), ["10-b.dll", "20-a.dll"]);
    assert_eq!(fs::read(dir.join("20-a.dll")).unwrap(), b"a");
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn a_failed_rename_puts_every_name_back() {
    let root = tmp("rollback");
    let dir = root.join("mods");
    fs::create_dir_all(&dir).unwrap();
    for n in ["a.dll", "b.dll", "c.dll"] {
        fs::write(dir.join(n), n.as_bytes()).unwrap();
    }
    let renames =
        vec![("a.dll".to_string(), "10-a.dll".to_string()), ("b.dll".into(), "20-b.dll".into()), ("c.dll".into(), "30-c.dll".into())];
    for fail_at in 0..6 {
        let mut n = 0;
        let r = apply_with("en", &dir, &renames, &mut |a, b| {
            n += 1;
            if n == fail_at + 1 {
                Err(io::Error::other("disk says no"))
            } else {
                rename_no_replace(a, b)
            }
        });
        assert!(r.unwrap_err().contains("disk says no"));
        assert_eq!(files_in(&dir), ["a.dll", "b.dll", "c.dll"], "after a failure at step {fail_at}");
        assert_eq!(fs::read(dir.join("b.dll")).unwrap(), b"b.dll");
    }
    let _ = fs::remove_dir_all(&root);
}

// ---------------------------------------------------------------- state and moves

#[test]
fn a_mod_with_data_keeps_its_names_and_lists_its_programs_only() {
    let root = tmp("data");
    let install = larp(&root);
    let mut st = LauncherState::default();
    let asi = put(&install, "voices.asi", b"asi");
    let ini = put(&install, "voices.ini", b"ini");
    let data = ModFile { name: "voices/anims.tsv".into(), sha256: "x".into() };
    custom_mods::set_custom(&mut st, &install, "me/voices", Some(custom("me/voices", vec![asi, ini, data])));
    let list = managed(&st, &install, Folder::Mods);
    assert_eq!(list.iter().map(|m| (m.name.as_str(), m.fixed)).collect::<Vec<_>>(), [("voices.asi", true)]);
}

#[test]
fn a_move_renames_the_files_and_updates_records_and_order() {
    let root = tmp("move");
    let install = larp(&root);
    let mut st = LauncherState::default();
    let ws = put(&install, "worldsmith.dll", b"ws");
    crate::paths::set_mod_record(&mut st, &install, "worldsmith", Some(ModRecord { tag: "v1".into(), files: vec![ws.clone()] }));
    let cool = put(&install, "cool.asi", b"cool");
    let proxy = put(&install, "dxgi.dll", b"proxy");
    custom_mods::set_custom(&mut st, &install, "me/cool", Some(custom("me/cool", vec![cool.clone(), proxy.clone()])));
    put(&install, "hand.dll", b"by hand");
    // a VISE plugin is not in mods\ and not listed
    custom_mods::set_custom(
        &mut st,
        &install,
        "me/plug",
        Some(CustomMod { kind: ModKind::VisePlugin, ..custom("me/plug", vec![ModFile { name: "plug.asi".into(), sha256: "x".into() }]) }),
    );

    let v = view(&st, &install, Folder::Mods);
    let rows: Vec<(&str, &str, bool, bool)> = v.rows.iter().map(|r| (r.file.as_str(), r.kind, r.can_up, r.can_down)).collect();
    assert_eq!(
        rows,
        [
            ("cool.asi", "movable", false, true),
            ("dxgi.dll", "fixed", false, false),
            ("hand.dll", "foreign", false, false),
            ("worldsmith.dll", "movable", true, false)
        ]
    );
    assert!(!v.ordered);
    assert_eq!(v.rows[0].title.as_deref(), Some("me/cool"));
    assert_eq!(v.rows[2].title, None);

    let saved = RefCell::new(None);
    let save = |s: &LauncherState| {
        *saved.borrow_mut() = Some(s.clone());
        Ok(())
    };
    let exact = move_file("en", &install, Folder::Mods, &mut st, "worldsmith.dll", true, &save).unwrap();
    // dxgi.dll and hand.dll keep their names, so they now load after both: said, not forced
    assert!(!exact);
    assert_eq!(files_in(&install.join(MODS_DIR)), ["10-worldsmith.dll", "20-cool.asi", "dxgi.dll", "hand.dll"]);
    // records hold the new names, the sha256 unchanged; the fixed file keeps its name
    let rec = crate::paths::mod_record(&st, &install, "worldsmith").unwrap();
    assert_eq!(rec.files, vec![ModFile { name: "10-worldsmith.dll".into(), sha256: ws.sha256.clone() }]);
    let c = custom_mods::custom_of(&st, &install, "me/cool").unwrap();
    assert_eq!(c.files, vec![ModFile { name: "20-cool.asi".into(), sha256: cool.sha256.clone() }, proxy.clone()]);
    assert_eq!(
        order_of(&st, &install, Folder::Mods),
        vec![
            OrderEntry { owner: "mod:worldsmith".into(), base: "worldsmith.dll".into() },
            OrderEntry { owner: "custom:me/cool".into(), base: "cool.asi".into() }
        ]
    );
    assert_eq!(saved.borrow().as_ref(), Some(&st), "what was saved is the new state");
    // the mods stay installed under their new names (hash check)
    assert!(mods::mod_state(&install, mods::find("worldsmith").unwrap(), Some(&rec)).installed);
    assert!(custom_mods::custom_state(&install, &c).changed.is_empty());
    // and the files list of the Mods card still counts them as managed
    let managed_names = mods::managed_names(
        mods::find("worldsmith").unwrap(),
        &mods::mod_state(&install, mods::find("worldsmith").unwrap(), Some(&rec)),
        Some(&rec),
    );
    assert_eq!(managed_names, ["10-worldsmith.dll"]);

    // a file that keeps its name cannot be moved
    let e = move_file("en", &install, Folder::Mods, &mut st, "hand.dll", true, &save).unwrap_err();
    assert_eq!(e, trf("en", "err.order_fixed", &[("file", "hand.dll")]));
    // the first one up does nothing
    assert!(move_file("en", &install, Folder::Mods, &mut st, "10-worldsmith.dll", true, &save).unwrap());
    assert_eq!(files_in(&install.join(MODS_DIR)), ["10-worldsmith.dll", "20-cool.asi", "dxgi.dll", "hand.dll"]);
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn a_failed_save_renames_everything_back() {
    let root = tmp("save-fails");
    let install = larp(&root);
    let mut st = LauncherState::default();
    let a = put(&install, "a.dll", b"a");
    let b = put(&install, "b.dll", b"b");
    custom_mods::set_custom(&mut st, &install, "me/ab", Some(custom("me/ab", vec![a, b])));
    let before = st.clone();
    let e = move_file("en", &install, Folder::Mods, &mut st, "b.dll", true, &|_| Err("disk full".into())).unwrap_err();
    assert_eq!(e, "disk full");
    assert_eq!(files_in(&install.join(MODS_DIR)), ["a.dll", "b.dll"]);
    assert_eq!(st, before);
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn an_impossible_order_is_reported_not_forced() {
    let root = tmp("inexact");
    let install = larp(&root);
    let mut st = LauncherState::default();
    let files = vec![put(&install, "a.dll", b"a"), put(&install, "b.dll", b"b"), put(&install, "c.dll", b"c")];
    custom_mods::set_custom(&mut st, &install, "me/abc", Some(custom("me/abc", files)));
    // put there by hand, sorts before them now; after numbering it sorts between 30- and 40-
    put(&install, "35-hand.dll", b"hand");
    let exact = move_file("en", &install, Folder::Mods, &mut st, "c.dll", true, &ok_save).unwrap();
    assert!(!exact);
    assert_eq!(files_in(&install.join(MODS_DIR)), ["10-a.dll", "20-c.dll", "30-b.dll", "35-hand.dll"]);
    let _ = fs::remove_dir_all(&root);
}

// ---------------------------------------------------------------- installs, updates, deletes

#[test]
fn a_curated_update_keeps_its_place_and_drops_the_old_file() {
    let root = tmp("update");
    let install = larp(&root);
    let entry = mods::find("worldsmith").unwrap();
    let st = RefCell::new(LauncherState::default());
    let ws = put(&install, "worldsmith.dll", b"ws v1");
    let cool = put(&install, "cool.asi", b"cool");
    crate::paths::set_mod_record(&mut st.borrow_mut(), &install, "worldsmith", Some(ModRecord { tag: "v1".into(), files: vec![ws] }));
    custom_mods::set_custom(&mut st.borrow_mut(), &install, "me/cool", Some(custom("me/cool", vec![cool])));
    move_file("en", &install, Folder::Mods, &mut st.borrow_mut(), "worldsmith.dll", true, &ok_save).unwrap();
    assert_eq!(files_in(&install.join(MODS_DIR)), ["10-worldsmith.dll", "20-cool.asi"]);

    // the update writes worldsmith.dll (mods.rs knows nothing of prefixes)
    let old = crate::paths::mod_record(&st.borrow(), &install, "worldsmith").unwrap();
    let file = root.join("worldsmith.dll");
    fs::write(&file, b"ws v2").unwrap();
    let dl = mods::Downloaded { path: &file, asset_name: "worldsmith.dll", sums: None };
    let save = |r: Option<&ModRecord>| {
        crate::paths::set_mod_record(&mut st.borrow_mut(), &install, "worldsmith", r.cloned());
        Ok(())
    };
    let recording = mods::Recording { old: Some(&old), repair: false, save: &save };
    let new = mods::install_downloaded("en", &install, entry, "v2", &dl, &recording, &no_line).unwrap();
    let lines = RefCell::new(Vec::new());
    let mut state = st.borrow().clone();
    let warnings =
        settle("en", &install, Folder::Mods, (&old.files, &new.files), &mut state, &ok_save, &|l| lines.borrow_mut().push(l.to_string()));
    assert!(warnings.is_empty(), "{warnings:?}");
    assert_eq!(files_in(&install.join(MODS_DIR)), ["10-worldsmith.dll", "20-cool.asi"]);
    assert_eq!(fs::read(install.join(MODS_DIR).join("10-worldsmith.dll")).unwrap(), b"ws v2");
    assert_eq!(lines.borrow()[0], trf("en", "msg.mod_removed", &[("file", "mods\\10-worldsmith.dll")]));
    let rec = crate::paths::mod_record(&state, &install, "worldsmith").unwrap();
    assert_eq!(rec.files, vec![ModFile { name: "10-worldsmith.dll".into(), sha256: sha256_hex(b"ws v2") }]);

    // and Delete still finds it by its prefixed name, with the hash check
    let done = mods::delete("en", &install, entry, Some(&rec), &no_line).unwrap();
    assert_eq!(done.removed, ["10-worldsmith.dll"]);
    assert_eq!(files_in(&install.join(MODS_DIR)), ["20-cool.asi"]);
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn a_changed_old_file_is_kept_as_bak_so_larp_never_loads_both() {
    let root = tmp("update-changed");
    let install = larp(&root);
    let old = vec![put(&install, "10-cool.asi", b"cool v1")];
    fs::write(install.join(MODS_DIR).join("10-cool.asi"), b"edited by the user").unwrap();
    let new = vec![put(&install, "cool.asi", b"cool v2")];
    let mut st = LauncherState::default();
    let warnings = settle("en", &install, Folder::Mods, (&old, &new), &mut st, &ok_save, &no_line);
    assert!(warnings.is_empty());
    assert_eq!(files_in(&install.join(MODS_DIR)), ["10-cool.asi.bak", "cool.asi"]);
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn a_new_mod_goes_to_the_end_once_an_order_exists_and_none_without() {
    let root = tmp("new-mod");
    let install = larp(&root);
    let mut st = LauncherState::default();
    let z = put(&install, "zed.dll", b"z");
    let y = put(&install, "why.dll", b"y");
    custom_mods::set_custom(&mut st, &install, "me/z", Some(custom("me/z", vec![z])));
    custom_mods::set_custom(&mut st, &install, "me/y", Some(custom("me/y", vec![y])));
    // without an order nothing is renamed
    let n = put(&install, "aaa.dll", b"a");
    custom_mods::set_custom(&mut st, &install, "me/a", Some(custom("me/a", vec![n.clone()])));
    assert!(settle("en", &install, Folder::Mods, (&[], &[n]), &mut st, &ok_save, &no_line).is_empty());
    assert_eq!(files_in(&install.join(MODS_DIR)), ["aaa.dll", "why.dll", "zed.dll"]);
    // zed before why
    move_file("en", &install, Folder::Mods, &mut st, "zed.dll", true, &ok_save).unwrap();
    assert_eq!(files_in(&install.join(MODS_DIR)), ["10-aaa.dll", "20-zed.dll", "30-why.dll"]);
    // a new mod is appended (it would sort first by name)
    let b = put(&install, "bbb.dll", b"b");
    custom_mods::set_custom(&mut st, &install, "me/b", Some(custom("me/b", vec![b.clone()])));
    assert!(settle("en", &install, Folder::Mods, (&[], &[b]), &mut st, &ok_save, &no_line).is_empty());
    assert_eq!(files_in(&install.join(MODS_DIR)), ["10-aaa.dll", "20-zed.dll", "30-why.dll", "40-bbb.dll"]);
    // an update whose file name changed (version in the name) takes its old place
    let old = custom_mods::custom_of(&st, &install, "me/z").unwrap().files;
    fs::remove_file(install.join(MODS_DIR).join("20-zed.dll")).unwrap(); // install_custom deletes the old unchanged file
    let z2 = put(&install, "zed-2.dll", b"z2");
    custom_mods::set_custom(&mut st, &install, "me/z", Some(custom("me/z", vec![z2.clone()])));
    assert!(settle("en", &install, Folder::Mods, (&old, &[z2]), &mut st, &ok_save, &no_line).is_empty());
    assert_eq!(files_in(&install.join(MODS_DIR)), ["10-aaa.dll", "20-zed-2.dll", "30-why.dll", "40-bbb.dll"]);
    // an own mod's delete works with prefixed names too
    let c = custom_mods::custom_of(&st, &install, "me/b").unwrap();
    let done = custom_mods::delete_custom("en", &install, &c, &no_line).unwrap();
    assert_eq!(done.removed, ["40-bbb.dll"]);
    let _ = fs::remove_dir_all(&root);
}

// ---------------------------------------------------------------- VISE plugins

/// Writes `name` with `content` into `bin\plugins\` (folders created) and gives its record.
fn put_plugin(install: &Path, name: &str, content: &[u8]) -> ModFile {
    let p = name.split('/').fold(Folder::VisePlugins.dir(install), |p, part| p.join(part));
    fs::create_dir_all(p.parent().unwrap()).unwrap();
    fs::write(&p, content).unwrap();
    ModFile { name: name.to_string(), sha256: sha256_hex(content) }
}

fn plugin(repo: &str, files: Vec<ModFile>) -> CustomMod {
    CustomMod { kind: ModKind::VisePlugin, ..custom(repo, files) }
}

#[test]
fn vise_plugins_are_ordered_by_file_name_like_vise_loads_them() {
    let root = tmp("vise-order");
    let install = larp(&root);
    let mut st = LauncherState::default();
    // no plugins folder: nothing to list, and the page knows VISE is not there
    let v = view(&st, &install, Folder::VisePlugins);
    assert!(v.rows.is_empty() && !v.exists);

    fs::write(install.join("bin").join("vise_core.dll"), b"core").unwrap();
    put_plugin(&install, "vise-luau.asi", b"vise's own");
    put_plugin(&install, "vise.ini.asi.bak", b"not loaded");
    let zed = put_plugin(&install, "zed.asi", b"zed");
    let zed_cfg = put_plugin(&install, "zed/config.json", b"{}");
    let abc = put_plugin(&install, "abc.asi", b"abc");
    put_plugin(&install, "hand.asi", b"by hand");
    put_plugin(&install, ".disabled/off.asi", b"switched off");
    custom_mods::set_custom(&mut st, &install, "me/zed", Some(plugin("me/zed", vec![zed.clone(), zed_cfg.clone()])));
    custom_mods::set_custom(&mut st, &install, "me/abc", Some(plugin("me/abc", vec![abc.clone()])));
    // a mod in mods\ is not part of this order
    let m = put(&install, "cool.dll", b"cool");
    custom_mods::set_custom(&mut st, &install, "me/cool", Some(custom("me/cool", vec![m])));

    let v = view(&st, &install, Folder::VisePlugins);
    assert!(v.exists && v.host.is_none() && !v.ordered);
    let rows: Vec<(&str, &str, Option<&str>)> = v.rows.iter().map(|r| (r.file.as_str(), r.kind, r.title.as_deref())).collect();
    assert_eq!(
        rows,
        [
            ("abc.asi", "movable", Some("me/abc")),
            ("hand.asi", "foreign", None),
            ("vise-luau.asi", "fixed", Some("VISE")),
            ("zed.asi", "movable", Some("me/zed"))
        ]
    );

    let exact = move_file("en", &install, Folder::VisePlugins, &mut st, "zed.asi", true, &ok_save).unwrap();
    assert!(!exact, "hand.asi and vise-luau.asi keep their names and now load after both");
    let dir = Folder::VisePlugins.dir(&install);
    assert_eq!(files_in(&dir), [".disabled", "10-zed.asi", "20-abc.asi", "hand.asi", "vise-luau.asi", "vise.ini.asi.bak", "zed"]);
    // the plugin's folder and other files keep their names; the record holds the new name
    let c = custom_mods::custom_of(&st, &install, "me/zed").unwrap();
    assert_eq!(c.files, vec![ModFile { name: "10-zed.asi".into(), sha256: zed.sha256.clone() }, zed_cfg.clone()]);
    assert!(custom_mods::custom_state(&install, &c).installed);
    assert_eq!(
        order_of(&st, &install, Folder::VisePlugins),
        vec![
            OrderEntry { owner: "custom:me/zed".into(), base: "zed.asi".into() },
            OrderEntry { owner: "custom:me/abc".into(), base: "abc.asi".into() }
        ]
    );
    assert!(order_of(&st, &install, Folder::Mods).is_empty(), "the mods order is separate");
    assert_eq!(files_in(&install.join(MODS_DIR)), ["cool.dll"]);
    // VISE's own plugin cannot be moved
    let e = move_file("en", &install, Folder::VisePlugins, &mut st, "vise-luau.asi", true, &ok_save).unwrap_err();
    assert_eq!(e, trf("en", "err.order_fixed", &[("file", "vise-luau.asi")]));

    // the plugin's switch works with the new name, and on again it keeps its place
    custom_mods::set_plugin_enabled("en", &install, &c, false).unwrap();
    assert!(dir.join(".disabled").join("10-zed.asi").is_file());
    assert_eq!(view(&st, &install, Folder::VisePlugins).rows.iter().filter(|r| r.kind == "movable").count(), 1);
    custom_mods::set_plugin_enabled("en", &install, &c, true).unwrap();
    assert_eq!(view(&st, &install, Folder::VisePlugins).rows[0].file, "10-zed.asi");

    // an update writes zed.asi (install_custom deletes the old unchanged 10-zed.asi): back to its place
    let old = c.files.clone();
    fs::remove_file(dir.join("10-zed.asi")).unwrap();
    let zed2 = put_plugin(&install, "zed.asi", b"zed v2");
    custom_mods::set_custom(&mut st, &install, "me/zed", Some(plugin("me/zed", vec![zed2.clone(), zed_cfg.clone()])));
    assert!(settle("en", &install, Folder::VisePlugins, (&old, &[zed2, zed_cfg]), &mut st, &ok_save, &no_line).is_empty());
    assert_eq!(files_in(&dir), [".disabled", "10-zed.asi", "20-abc.asi", "hand.asi", "vise-luau.asi", "vise.ini.asi.bak", "zed"]);
    assert_eq!(fs::read(dir.join("10-zed.asi")).unwrap(), b"zed v2");

    // and Delete finds it under its prefixed name
    let c = custom_mods::custom_of(&st, &install, "me/zed").unwrap();
    let done = custom_mods::delete_custom("en", &install, &c, &no_line).unwrap();
    assert!(done.removed.contains(&"10-zed.asi".to_string()));
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn vise_plugin_rename_errors_name_the_plugins_folder() {
    let install = PathBuf::from(r"C:\Games\Larp");
    assert_eq!(shown_at(&Folder::VisePlugins.dir(&install), "10-a.asi"), r"bin\plugins\10-a.asi");
    assert_eq!(shown_at(&Folder::Mods.dir(&install), "10-a.dll"), r"mods\10-a.dll");
    assert!(Folder::VisePlugins.loads("a.ASI") && !Folder::VisePlugins.loads("a.dll") && !Folder::VisePlugins.loads(".asi"));
}

#[test]
fn the_vise_order_round_trips_and_is_forgotten_with_the_folder() {
    let install = PathBuf::from(r"C:\Games\Larp");
    let mut st = LauncherState::default();
    assert_eq!(serde_json::to_value(&st).unwrap().get("vise_load_order"), None, "not written while empty");
    set_order(&mut st, &install, Folder::VisePlugins, vec![OrderEntry { owner: "custom:me/zed".into(), base: "zed.asi".into() }]);
    let back: LauncherState = serde_json::from_str(&serde_json::to_string(&st).unwrap()).unwrap();
    assert_eq!(order_of(&back, &install, Folder::VisePlugins), order_of(&st, &install, Folder::VisePlugins));
    crate::installs::forget_folder(&mut st, &install);
    assert!(st.vise_load_order.is_empty());
}

// ---------------------------------------------------------------- WorldSmith Trainer

#[test]
fn worldsmith_is_not_fixed_name_because_it_does_not_need_its_name() {
    // its loader takes only the folder of its own path (core and data are found from there),
    // so the order prefix is safe; a catalog mod that needs its name goes into FIXED_MODS
    assert!(mods::find("worldsmith").is_some_and(|m| m.dir == MODS_DIR));
    assert!(!is_fixed_mod("worldsmith") && !is_fixed_name("worldsmith.dll") && !is_fixed_name("10-worldsmith.dll"));
    assert!(FIXED_MODS.iter().all(|id| mods::find(id).is_some()), "FIXED_MODS names catalog mods");
}

// ---------------------------------------------------------------- launcher.json

#[test]
fn the_order_round_trips_and_old_files_have_none() {
    let install = PathBuf::from(r"C:\Games\Larp");
    let mut st = LauncherState::default();
    assert_eq!(serde_json::to_value(&st).unwrap().get("load_order"), None, "not written while empty");
    set_order(&mut st, &install, Folder::Mods, vec![OrderEntry { owner: "mod:worldsmith".into(), base: "worldsmith.dll".into() }]);
    let json = serde_json::to_string(&st).unwrap();
    let back: LauncherState = serde_json::from_str(&json).unwrap();
    assert_eq!(order_of(&back, &install, Folder::Mods), order_of(&st, &install, Folder::Mods));
    // a launcher.json from before: no order, nothing renamed
    let old: LauncherState = serde_json::from_str(r#"{"larp_dir":null,"series":"x","lang":"de"}"#).unwrap();
    assert!(order_of(&old, &install, Folder::Mods).is_empty());
    // a broken entry is dropped, the rest stays
    let mixed: LauncherState = serde_json::from_str(r#"{"load_order":{"a":[{"owner":"mod:x","base":"x.dll"}],"b":"broken"}}"#).unwrap();
    assert_eq!(mixed.load_order.len(), 1);
    set_order(&mut st, &install, Folder::Mods, Vec::new());
    assert!(st.load_order.is_empty());
}

// ---------------------------------------------------------------- UI texts

#[test]
fn ui_load_order_keys_exist_in_all_languages() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("ui");
    let i18n = fs::read_to_string(root.join("i18n.js")).unwrap();
    let mut used = 0;
    for file in ["loadorder.js", "index.html"] {
        let src = fs::read_to_string(root.join(file)).unwrap();
        for (pos, _) in src.match_indices("\"mods.order.").chain(src.match_indices("\"mods.viseorder.")) {
            let rest = &src[pos + 1..];
            let key = &rest[..rest.find('"').unwrap()];
            let n = i18n.matches(&format!("    \"{key}\":")).count();
            assert_eq!(n, crate::i18n::LANGS.len(), "{file}: {key} in {n} languages");
            used += 1;
        }
    }
    assert!(used > 8, "only {used} keys found");
    let html = fs::read_to_string(root.join("index.html")).unwrap();
    let at = |s: &str| html.find(&format!("<script src=\"{s}\"></script>")).unwrap_or_else(|| panic!("{s} not loaded"));
    assert!(at("mods.js") < at("loadorder.js") && at("loadorder.js") < at("app.js"));
}
