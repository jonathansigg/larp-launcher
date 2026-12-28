//! Tests of the uninstaller. Everything happens in temp folders: a fake profile with its own
//! AppData, Documents, Desktop and Start menu. Nothing real is ever deleted, and the cleanup
//! script is only generated, never run.

use super::*;
use crate::i18n::trf;
use std::path::{Path, PathBuf};

fn root_dir(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("larp-launcher-uninst-{name}-{}", std::process::id()));
    let _ = remove_tree(&d);
    fs::create_dir_all(&d).unwrap();
    d
}

fn put(p: &Path, bytes: &[u8]) {
    fs::create_dir_all(p.parent().unwrap()).unwrap();
    fs::write(p, bytes).unwrap();
}

/// A fake PC under `root`: the user's folders, Windows and Program Files, and this launcher's
/// exe in `root\Tools`. The larp folder is `%LOCALAPPDATA%\CNF-Larp-v1.2.3` (not created).
fn fake(root: &Path) -> Env {
    let profile = root.join("Users").join("me");
    let local = profile.join("AppData").join("Local");
    let appdata = profile.join("AppData").join("Roaming");
    let env = Env {
        larp_dir: local.join("CNF-Larp-v1.2.3"),
        documents: Some(profile.join("Documents")),
        desktop: Some(profile.join("Desktop")),
        programs: Some(appdata.join("Microsoft").join("Windows").join("Start Menu").join("Programs")),
        temp: Some(local.join("Temp")),
        exe: Some(root.join("Tools").join("larp Launcher.exe")),
        system: vec![root.join("Windows"), root.join("Program Files")],
        known: vec![
            profile.join("Downloads"),
            profile.join("Videos"),
            profile.join("Saved Games"),
            root.join("Users").join("Public").join("Documents"),
            root.join("OneDrive - Firma"),
            root.join("Data").join("Bilder"),
        ],
        local: Some(local),
        appdata: Some(appdata),
        profile: Some(profile),
    };
    for d in [&env.local, &env.appdata, &env.documents, &env.desktop, &env.programs, &env.temp].into_iter().flatten() {
        fs::create_dir_all(d).unwrap();
    }
    put(env.exe.as_ref().unwrap(), b"launcher");
    env
}

fn make_larp(d: &Path) {
    put(&d.join("bin").join("larp.exe"), b"larp");
    put(&d.join("BUILD.txt"), b"LARP v1.2.3");
    put(&d.join("options.ini"), b"[x]");
}

fn local(env: &Env) -> PathBuf {
    env.local.clone().unwrap()
}

fn kinds(inv: &Inventory) -> Vec<(Kind, String)> {
    inv.items.iter().map(|i| (i.kind, i.path.clone())).collect()
}

fn shown(p: &Path) -> String {
    p.display().to_string()
}

fn all_paths(inv: &Inventory) -> Vec<String> {
    inv.items.iter().map(|i| i.path.clone()).collect()
}

/// Runs the uninstall of `chosen` with no lock, collecting the log lines.
fn uninstall(env: &Env, chosen: &[String], keep_saves: bool) -> (Result<Outcome, String>, Vec<String>) {
    let lines = std::cell::RefCell::new(Vec::new());
    let r = run("de", env, chosen, keep_saves, "2026-12-09 14-30", &mut || {}, &|l| lines.borrow_mut().push(l.to_string()));
    (r, lines.into_inner())
}

#[test]
fn inventory_lists_only_what_exists() {
    let root = root_dir("inv");
    let env = fake(&root);
    // a clean PC: only the launcher's exe itself
    let inv = inventory("de", &env);
    assert_eq!(kinds(&inv), [(Kind::Exe, shown(env.exe.as_ref().unwrap()))]);
    assert!(inv.items[0].after_exit && !inv.items[0].is_dir);
    assert_eq!(inv.saves_root, Some(shown(&env.documents.as_ref().unwrap().join(SAVES_DIR))));
    // larp and the launcher's folders
    make_larp(&env.larp_dir);
    put(&env.larp_dir.join("data").join("7952987A").join("saves").join("slot1.sav"), b"save");
    put(&local(&env).join("larp-launcher").join("build").join("x").join("README.md"), b"");
    put(&env.appdata.as_ref().unwrap().join("larp-launcher").join("launcher.json"), b"{}");
    put(&local(&env).join("local.larp.launcher").join("EBWebView").join("Local State"), b"");
    // look-alikes that are not on the list
    fs::create_dir_all(local(&env).join("larp-launcher-old")).unwrap();
    fs::create_dir_all(local(&env).join("worldsmith")).unwrap();
    let inv = inventory("de", &env);
    assert_eq!(
        kinds(&inv),
        [
            (Kind::Larp, shown(&env.larp_dir)),
            (Kind::Build, shown(&local(&env).join("larp-launcher"))),
            (Kind::State, shown(&env.appdata.as_ref().unwrap().join("larp-launcher"))),
            (Kind::Webview, shown(&local(&env).join("local.larp.launcher"))),
            (Kind::Exe, shown(env.exe.as_ref().unwrap())),
        ]
    );
    let by = |k: Kind| inv.items.iter().find(|i| i.kind == k).unwrap();
    assert!(by(Kind::Larp).saves && by(Kind::Larp).refused.is_none() && !by(Kind::Larp).after_exit);
    assert!(by(Kind::Webview).after_exit && !by(Kind::Build).after_exit && !by(Kind::State).after_exit);
    assert!(inv.items.iter().all(|i| i.refused.is_none()), "{inv:?}");
    // sizes: the files' bytes
    let size = size_of("de", &env, &shown(&env.larp_dir)).unwrap();
    assert_eq!(size, Size { bytes: 4 + 11 + 3 + 4, refused: None });
    assert!(size_of("de", &env, &shown(&root.join("elsewhere"))).is_err(), "only listed paths");
    let _ = remove_tree(&root);
}

#[test]
fn larp_folder_that_is_larps_data_root_is_listed_once() {
    let root = root_dir("dedupe");
    let mut env = fake(&root);
    // the user's PC: the larp folder is %LOCALAPPDATA%\larp, larp's own data root too
    env.larp_dir = local(&env).join("larp");
    make_larp(&env.larp_dir);
    put(&env.larp_dir.join("data").join("7952987A").join("saves").join("a.sav"), b"a");
    let inv = inventory("de", &env);
    let larpish: Vec<_> = inv.items.iter().filter(|i| matches!(i.kind, Kind::Larp | Kind::LarpRoot)).collect();
    assert_eq!(larpish.len(), 1, "{inv:?}");
    assert_eq!((larpish[0].kind, larpish[0].saves), (Kind::Larp, true));
    // the same folder named in another case (the first install's default `Larp`), holding only
    // larp's data and cache: listed once, as larp's data root
    let _ = remove_tree(&env.larp_dir);
    env.larp_dir = local(&env).join("Larp");
    put(&local(&env).join("larp").join("cache").join("x.bin"), b"c");
    put(&local(&env).join("larp").join("data").join("7952987A").join("saves").join("a.sav"), b"a");
    let inv = inventory("de", &env);
    let larpish: Vec<_> = inv.items.iter().filter(|i| matches!(i.kind, Kind::Larp | Kind::LarpRoot)).collect();
    assert_eq!(larpish.len(), 1, "{inv:?}");
    assert_eq!((larpish[0].kind, larpish[0].saves, larpish[0].refused.clone()), (Kind::LarpRoot, true, None));
    // keeping the saves moves that one data folder once, then the folder goes
    let (r, _) = uninstall(&env, &all_paths(&inv), true);
    let out = r.unwrap();
    assert!(out.failures.is_empty(), "{:?}", out.failures);
    let saves = out.saves_dir.unwrap();
    assert_eq!(fs::read(saves.join("larp").join("data").join("7952987A").join("saves").join("a.sav")).unwrap(), b"a");
    assert_eq!(fs::read_dir(&saves).unwrap().count(), 1);
    assert!(!local(&env).join("larp").exists());
    let _ = remove_tree(&root);
}

#[test]
fn a_larp_more_better_folder_is_never_removed_as_larp() {
    let root = root_dir("lmb");
    let mut env = fake(&root);
    for dir in [root.join("D").join("lmb"), env.local.clone().unwrap().join(LARP_ROOT)] {
        env.larp_dir = dir.clone();
        make_larp(&dir);
        fs::write(dir.join("release-manifest.json"), r#"{"package_format":"moonshot-v1","version":"0.9.1"}"#).unwrap();
        let inv = inventory("en", &env);
        let items: Vec<_> = inv.items.iter().filter(|i| same_path(Path::new(&i.path), &dir)).collect();
        assert!(!items.is_empty() && items.iter().all(|i| i.refused.is_some()), "{items:?}");
    }
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn larp_data_root_beside_another_larp_folder() {
    let root = root_dir("tworoots");
    let env = fake(&root);
    make_larp(&env.larp_dir);
    put(&env.larp_dir.join("data").join("7952987A").join("saves").join("x.sav"), b"x");
    let larp_root = local(&env).join("larp");
    put(&larp_root.join("data").join("7952987A").join("saves").join("y.sav"), b"y");
    let inv = inventory("de", &env);
    assert_eq!(inv.items.iter().filter(|i| i.saves).count(), 2);
    let (r, lines) = uninstall(&env, &all_paths(&inv), true);
    let out = r.unwrap();
    let saves = out.saves_dir.unwrap();
    assert_eq!(saves, env.documents.as_ref().unwrap().join(SAVES_DIR).join("2026-12-09 14-30"));
    assert_eq!(fs::read(saves.join("CNF-Larp-v1.2.3").join("data").join("7952987A").join("saves").join("x.sav")).unwrap(), b"x");
    assert_eq!(fs::read(saves.join("larp").join("data").join("7952987A").join("saves").join("y.sav")).unwrap(), b"y");
    assert!(!env.larp_dir.exists() && !larp_root.exists());
    // the saves were safe before the first folder went
    let saved = lines.iter().position(|l| *l == trf("de", "msg.uninst_saves_done", &[("p", &shown(&saves))])).unwrap();
    let removing = lines.iter().position(|l| *l == trf("de", "msg.uninst_removing", &[("p", &shown(&env.larp_dir))])).unwrap();
    assert!(saved < removing, "{lines:?}");
    let _ = remove_tree(&root);
}

#[test]
fn saves_are_copied_and_verified_across_drives() {
    let root = root_dir("copy");
    let env = fake(&root);
    make_larp(&env.larp_dir);
    let sav = env.larp_dir.join("data").join("7952987A").join("saves").join("slot1.sav");
    put(&sav, b"progress 87%");
    put(&env.larp_dir.join("data").join("7952987A").join("storage").join("x.bin"), &[7u8; 5000]);
    // a later uninstall the same minute gets its own folder
    fs::create_dir_all(env.documents.as_ref().unwrap().join(SAVES_DIR).join("2026-12-09 14-30")).unwrap();
    hooks::FORCE_COPY.with(|c| c.set(true));
    let (r, _) = uninstall(&env, &[shown(&env.larp_dir)], true);
    hooks::FORCE_COPY.with(|c| c.set(false));
    let saves = r.unwrap().saves_dir.unwrap();
    assert!(saves.ends_with("2026-12-09 14-30 (2)"));
    let data = saves.join("CNF-Larp-v1.2.3").join("data").join("7952987A");
    assert_eq!(fs::read(data.join("saves").join("slot1.sav")).unwrap(), b"progress 87%");
    assert_eq!(fs::read(data.join("storage").join("x.bin")).unwrap(), vec![7u8; 5000]);
    assert!(!env.larp_dir.exists());
    let _ = remove_tree(&root);
}

#[test]
fn a_failed_saves_move_deletes_nothing() {
    let root = root_dir("savefail");
    let mut env = fake(&root);
    make_larp(&env.larp_dir);
    let sav = env.larp_dir.join("data").join("7952987A").join("saves").join("slot1.sav");
    put(&sav, b"keep me");
    let larp_root = local(&env).join("larp");
    put(&larp_root.join("data").join("a.sav"), b"root save");
    put(&local(&env).join("larp-launcher").join("x"), b"");
    let inv = inventory("de", &env);
    let chosen = all_paths(&inv);
    // the second source fails: the first, already moved, goes back
    hooks::FAIL_SAVES_AT.with(|c| c.set(Some(1)));
    let (r, _) = uninstall(&env, &chosen, true);
    hooks::FAIL_SAVES_AT.with(|c| c.set(None));
    let e = r.unwrap_err();
    assert!(e.starts_with(&trf("de", "err.uninst_saves", &[("e", "")])), "{e}");
    assert_eq!(fs::read(&sav).unwrap(), b"keep me");
    assert_eq!(fs::read(larp_root.join("data").join("a.sav")).unwrap(), b"root save");
    assert!(env.larp_dir.join("bin").join("larp.exe").is_file() && local(&env).join("larp-launcher").join("x").is_file());
    assert!(!env.documents.as_ref().unwrap().join(SAVES_DIR).join("2026-12-09 14-30").exists(), "the half move is undone");
    // Documents cannot take the saves (a file is in the way)
    let docs = root.join("NotADir");
    put(&docs, b"");
    env.documents = Some(docs);
    let (r, lines) = uninstall(&env, &chosen, true);
    assert!(r.is_err());
    assert!(!lines.iter().any(|l| l.starts_with(&trf("de", "msg.uninst_removing", &[("p", "")]))), "{lines:?}");
    assert_eq!(fs::read(&sav).unwrap(), b"keep me");
    assert!(env.larp_dir.join("bin").join("larp.exe").is_file() && local(&env).join("larp-launcher").join("x").is_file());
    // without saves to keep the uninstall goes on
    let (r, _) = uninstall(&env, &chosen, false);
    assert!(r.unwrap().saves_dir.is_none());
    assert!(!env.larp_dir.exists() && !larp_root.exists());
    let _ = remove_tree(&root);
}

#[test]
fn refuses_a_folder_with_the_game_and_protected_folders() {
    let root = root_dir("refuse");
    let mut env = fake(&root);
    let msg = |key: &str, p: &Path| Some(trf("de", key, &[("p", &shown(p))]));
    // drive root, profile root and the folders above it, the user's folders, Windows
    assert_eq!(refusal("de", &env, None, Path::new(r"C:\")), msg("err.uninst_protected", Path::new(r"C:\")));
    let profile = env.profile.clone().unwrap();
    assert_eq!(refusal("de", &env, None, &profile), msg("err.uninst_protected", &profile));
    assert_eq!(refusal("de", &env, None, profile.parent().unwrap()), msg("err.uninst_protected", profile.parent().unwrap()));
    assert_eq!(refusal("de", &env, None, &local(&env)), msg("err.uninst_protected", &local(&env)));
    let docs = env.documents.clone().unwrap();
    assert_eq!(refusal("de", &env, None, &docs), msg("err.uninst_protected", &docs));
    let win = root.join("windows").join("larp");
    assert_eq!(refusal("de", &env, None, &win), msg("err.uninst_protected", &win));
    let pf = root.join("Program Files");
    assert_eq!(refusal("de", &env, None, &pf), msg("err.uninst_protected", &pf));
    assert_eq!(refusal("de", &env, None, Path::new(r"relative\larp")), msg("err.uninst_protected", Path::new(r"relative\larp")));
    // the game folder from game-dir.txt: itself, inside it and any folder above it
    let game = root.join("Games").join("GTA VI").join("game");
    assert_eq!(refusal("de", &env, Some(&game), &root.join("Games")), msg("err.uninst_game", &root.join("Games")));
    assert_eq!(refusal("de", &env, Some(&game), &game), msg("err.uninst_game", &game));
    assert_eq!(refusal("de", &env, Some(&game), &game.join("larp")), msg("err.uninst_game", &game.join("larp")));
    assert_eq!(refusal("de", &env, Some(&game), &local(&env).join("larp")), None);
    // a larp folder whose game-dir.txt names a folder inside it is refused as listed
    make_larp(&env.larp_dir);
    put(&env.larp_dir.join("game-dir.txt"), format!("\u{feff}{}\r\n", shown(&env.larp_dir.join("GTA").join("game"))).as_bytes());
    let it = inventory("de", &env).items.into_iter().find(|i| i.kind == Kind::Larp).unwrap();
    assert_eq!(it.refused, msg("err.uninst_game", &env.larp_dir));
    let (r, _) = uninstall(&env, &[shown(&env.larp_dir)], false);
    assert_eq!(r.unwrap().failures, [Failure { path: shown(&env.larp_dir), reason: msg("err.uninst_game", &env.larp_dir).unwrap() }]);
    assert!(env.larp_dir.join("bin").join("larp.exe").is_file());
    fs::remove_file(env.larp_dir.join("game-dir.txt")).unwrap();
    // the game's exe somewhere deep inside: the deep check refuses it, nothing is deleted
    let deep = env.larp_dir.join("mods").join("odd").join("x");
    put(&deep.join(crate::launch::GAME_EXE), b"game");
    let size = size_of("de", &env, &shown(&env.larp_dir)).unwrap();
    assert_eq!(size.refused, msg("err.uninst_game", &deep));
    let (r, _) = uninstall(&env, &[shown(&env.larp_dir)], false);
    let out = r.unwrap();
    assert_eq!(out.failures.len(), 1);
    assert!(out.removed.is_empty() && deep.join(crate::launch::GAME_EXE).is_file() && env.larp_dir.join("options.ini").is_file());
    // a folder that is no larp folder is listed, refused
    let other = local(&env).join("Mine");
    put(&other.join("letter.txt"), b"mine");
    env.larp_dir = other.clone();
    let it = inventory("de", &env).items.into_iter().find(|i| i.kind == Kind::Larp).unwrap();
    assert_eq!(it.refused, msg("err.uninst_unknown", &other));
    let (r, _) = uninstall(&env, &[shown(&other)], false);
    assert_eq!(r.unwrap().failures.len(), 1);
    assert!(other.join("letter.txt").is_file());
    let _ = remove_tree(&root);
}

/// Makes a junction `link` → `target`; false when mklink is not available.
fn junction(link: &Path, target: &Path) -> bool {
    std::process::Command::new("cmd").args(["/C", "mklink", "/J", &shown(link), &shown(target)]).output().is_ok_and(|o| o.status.success())
}

#[cfg(windows)]
#[test]
fn a_junction_inside_is_unlinked_and_its_target_survives() {
    let root = root_dir("junction");
    let env = fake(&root);
    make_larp(&env.larp_dir);
    let target = root.join("Elsewhere");
    put(&target.join("precious.txt"), b"precious");
    fs::create_dir_all(env.larp_dir.join("mods")).unwrap();
    // a safety test must not skip itself: mklink /J needs no admin rights
    assert!(junction(&env.larp_dir.join("mods").join("linked"), &target), "mklink /J failed");
    // sizes do not count through it
    assert_eq!(size_of("de", &env, &shown(&env.larp_dir)).unwrap().bytes, 4 + 11 + 3);
    let (r, _) = uninstall(&env, &[shown(&env.larp_dir)], true);
    let out = r.unwrap();
    assert!(out.failures.is_empty(), "{:?}", out.failures);
    assert!(!env.larp_dir.exists());
    assert_eq!(fs::read(target.join("precious.txt")).unwrap(), b"precious");
    // a listed folder that is itself a junction is refused, not followed
    let mut env2 = env.clone();
    env2.larp_dir = local(&env).join("LinkedLarp");
    make_larp(&target);
    assert!(junction(&env2.larp_dir, &target));
    let it = inventory("de", &env2).items.into_iter().find(|i| i.kind == Kind::Larp).unwrap();
    assert_eq!(it.refused, Some(trf("de", "err.uninst_link", &[("p", &shown(&env2.larp_dir))])));
    let (r, _) = uninstall(&env2, &[shown(&env2.larp_dir)], false);
    assert_eq!(r.unwrap().failures.len(), 1);
    assert!(target.join("bin").join("larp.exe").is_file() && target.join("precious.txt").is_file());
    let _ = fs::remove_dir(&env2.larp_dir);
    let _ = remove_tree(&root);
}

#[test]
fn the_held_folder_lock_is_let_go_before_its_file_goes() {
    let root = root_dir("lock");
    let env = fake(&root);
    make_larp(&env.larp_dir);
    let held = std::cell::RefCell::new(Some(crate::joblock::acquire(&env.larp_dir).unwrap()));
    let lines = std::cell::RefCell::new(Vec::new());
    let out = run("de", &env, &[shown(&env.larp_dir)], false, "s", &mut || drop(held.borrow_mut().take()), &|l| {
        lines.borrow_mut().push(l.to_string())
    })
    .unwrap();
    assert!(held.borrow().is_none(), "unlocked");
    assert!(out.failures.is_empty(), "{:?}", out.failures);
    assert!(!env.larp_dir.exists());
    let _ = remove_tree(&root);
}

/// `run` with the larp folder's lock held, as `start_uninstall` does: `unlock` lets go of it.
fn uninstall_locked(env: &Env, chosen: &[String], keep: bool) -> (Outcome, bool) {
    let held = std::cell::RefCell::new(Some(crate::joblock::acquire(&env.larp_dir).unwrap()));
    let out = run("de", env, chosen, keep, "s", &mut || drop(held.borrow_mut().take()), &|_| {}).unwrap();
    let unlocked = held.borrow().is_none();
    (out, unlocked)
}

#[cfg(windows)]
#[test]
fn the_held_lock_is_let_go_whatever_kind_holds_it() {
    let root = root_dir("lockroot");
    let mut env = fake(&root);
    // the larp folder is %LOCALAPPDATA%\Larp holding only larp's data and cache: listed as
    // larp's data root, and the launcher's own lock file inside it must not keep it there
    env.larp_dir = local(&env).join("Larp");
    put(&env.larp_dir.join("cache").join("x.bin"), b"c");
    put(&env.larp_dir.join("data").join("7952987A").join("saves").join("a.sav"), b"a");
    let inv = inventory("de", &env);
    assert!(inv.items.iter().any(|i| i.kind == Kind::LarpRoot && same_path(Path::new(&i.path), &env.larp_dir)), "{inv:?}");
    let (out, unlocked) = uninstall_locked(&env, &all_paths(&inv), true);
    assert!(unlocked);
    assert!(out.failures.is_empty(), "{:?}", out.failures);
    assert!(!env.larp_dir.exists());
    // a larp install that is larp's own root: removed whole, the lock let go first
    env.larp_dir = local(&env).join("larp");
    make_larp(&env.larp_dir);
    put(&env.larp_dir.join("notes.txt"), b"n");
    let (out, unlocked) = uninstall_locked(&env, &[shown(&env.larp_dir)], false);
    assert!(unlocked);
    assert!(out.failures.is_empty() && out.kept.is_empty(), "{out:?}");
    assert!(!env.larp_dir.exists());
    let _ = remove_tree(&root);
}

#[test]
fn a_larp_folder_with_the_users_own_files_keeps_them_and_itself() {
    let root = root_dir("foreign");
    let mut env = fake(&root);
    // larp unpacked into a folder of the user's own (a games folder, not a known one)
    env.larp_dir = root.join("D").join("Spiele");
    make_larp(&env.larp_dir);
    put(&env.larp_dir.join("data").join("7952987A").join("saves").join("a.sav"), b"a");
    put(&env.larp_dir.join("cache").join("shaders.bin"), b"c");
    put(&env.larp_dir.join("game-dir.txt"), b"C:\\Games\\x\r\n");
    put(&env.larp_dir.join("Update-larp.cmd"), b"@echo off");
    put(&env.larp_dir.join("series-x.cmd"), b"@echo off");
    // a script of the user's own: only larp's known .cmd names go
    put(&env.larp_dir.join("backup-fotos.cmd"), b"@echo off");
    put(&env.larp_dir.join("Urlaub.jpg"), b"jpg");
    put(&env.larp_dir.join("Steuer").join("2025.pdf"), b"pdf");
    let it = inventory("de", &env).items.into_iter().find(|i| i.kind == Kind::Larp).unwrap();
    assert!(it.only_own && it.refused.is_none(), "{it:?}");
    let (out, unlocked) = uninstall_locked(&env, &[shown(&env.larp_dir)], true);
    assert!(unlocked);
    assert!(out.failures.is_empty(), "{:?}", out.failures);
    // larp's entries are gone, the user's own and the folder stay
    let mut left: Vec<String> =
        fs::read_dir(&env.larp_dir).unwrap().map(|e| e.unwrap().file_name().to_string_lossy().into_owned()).collect();
    left.sort();
    assert_eq!(left, ["Steuer", "Urlaub.jpg", "backup-fotos.cmd"]);
    assert_eq!(fs::read(env.larp_dir.join("Steuer").join("2025.pdf")).unwrap(), b"pdf");
    let mut kept: Vec<(String, String)> = out.kept.iter().map(|k| (k.path.clone(), k.reason.clone())).collect();
    kept.sort();
    let why = crate::i18n::tr("de", "err.uninst_foreign").to_string();
    let expect: Vec<(String, String)> =
        ["Steuer", "Urlaub.jpg", "backup-fotos.cmd"].iter().map(|n| (shown(&env.larp_dir.join(n)), why.clone())).collect();
    assert_eq!(kept, expect);
    assert!(!out.removed.iter().any(|p| same_path(p, &env.larp_dir)));
    // the saves were moved first
    assert!(out.saves_dir.unwrap().join("Spiele").join("data").join("7952987A").join("saves").join("a.sav").is_file());
    let _ = remove_tree(&root);
}

#[test]
fn the_launcher_inside_a_larp_folder_stays_unless_chosen() {
    let root = root_dir("exeinside");
    let mut env = fake(&root);
    env.larp_dir = root.join("D").join("Spiele");
    make_larp(&env.larp_dir);
    env.exe = Some(env.larp_dir.join("larp Launcher.exe"));
    put(env.exe.as_ref().unwrap(), b"exe");
    let inv = inventory("de", &env);
    let it = inv.items.iter().find(|i| i.kind == Kind::Larp).unwrap();
    assert!(it.holds_exe && !it.after_exit, "{it:?}");
    // the larp folder alone: the launcher stays, and so does the folder with it
    let (out, _) = uninstall_locked(&env, &[shown(&env.larp_dir)], false);
    assert!(out.failures.is_empty() && out.after_exit.is_empty() && out.after_exit_empty.is_empty(), "{out:?}");
    assert!(env.exe.as_ref().unwrap().is_file() && !env.larp_dir.join("bin").exists());
    // with the launcher: it goes after exit, then the folder if it is empty by then
    make_larp(&env.larp_dir);
    let exe = shown(env.exe.as_ref().unwrap());
    let (out, _) = uninstall_locked(&env, &[shown(&env.larp_dir), exe.clone()], false);
    assert!(out.failures.is_empty(), "{:?}", out.failures);
    assert_eq!(out.after_exit, [PathBuf::from(&exe)]);
    assert_eq!(out.after_exit_empty, [env.larp_dir.clone()]);
    let _ = remove_tree(&root);
}

#[test]
fn known_folders_and_their_parents_are_refused() {
    let root = root_dir("known");
    let mut env = fake(&root);
    let profile = env.profile.clone().unwrap();
    let protected = |p: &Path| Some(trf("de", "err.uninst_protected", &[("p", &shown(p))]));
    for p in [
        profile.join("Downloads"),
        profile.join("Videos"),
        profile.join("Saved Games"),
        root.join("Users").join("Public"),
        root.join("Users").join("Public").join("Documents"),
        root.join("OneDrive - Firma"),
        root.join("Data"),
        root.join("Data").join("Bilder"),
    ] {
        assert_eq!(refusal("de", &env, None, &p), protected(&p), "{}", p.display());
    }
    // inside a known folder is fine (a larp folder in Downloads)
    assert_eq!(refusal("de", &env, None, &profile.join("Downloads").join("Larp")), None);
    // the same folder written with a `\\?\` prefix is still refused
    let long = PathBuf::from(format!(r"\\?\{}", profile.join("Downloads").display()));
    assert_eq!(refusal("de", &env, None, &long), protected(&long));
    // larp unpacked straight into Downloads: listed refused, nothing is deleted
    env.larp_dir = profile.join("Downloads");
    make_larp(&env.larp_dir);
    put(&env.larp_dir.join("Rechnung.pdf"), b"pdf");
    let it = inventory("de", &env).items.into_iter().find(|i| i.kind == Kind::Larp).unwrap();
    assert_eq!(it.refused, protected(&env.larp_dir));
    let (out, _) = uninstall_locked(&env, &[shown(&env.larp_dir)], false);
    assert_eq!(out.failures.len(), 1);
    assert!(env.larp_dir.join("bin").join("larp.exe").is_file() && env.larp_dir.join("Rechnung.pdf").is_file());
    let _ = remove_tree(&root);
}

#[test]
fn nothing_while_larp_runs() {
    let root = root_dir("running");
    let env = fake(&root);
    make_larp(&env.larp_dir);
    crate::install::hooks::RUNNING.with(|c| c.set(true));
    let (r, _) = uninstall(&env, &[shown(&env.larp_dir)], false);
    crate::install::hooks::RUNNING.with(|c| c.set(false));
    assert_eq!(r.unwrap_err(), crate::i18n::tr("de", "err.running"));
    assert!(env.larp_dir.join("bin").join("larp.exe").is_file());
    let _ = remove_tree(&root);
}

#[test]
fn staging_leftovers_only_with_the_launchers_marker() {
    let root = root_dir("staging");
    let env = fake(&root);
    make_larp(&env.larp_dir);
    let own = crate::install::new_dir_of(&env.larp_dir).unwrap();
    put(&own.join(crate::install::NEW_MARKER), b"x");
    put(&own.join("Larp").join("bin").join("larp.exe"), b"");
    let foreign = local(&env).join(format!(".Other{}", crate::install::NEW_MARKER));
    put(&foreign.join("Larp").join("keep.txt"), b"keep");
    let inv = inventory("de", &env);
    let staging: Vec<_> = inv.items.iter().filter(|i| i.kind == Kind::Staging).map(|i| i.path.clone()).collect();
    assert_eq!(staging, [shown(&own)]);
    // asked for both (a forged dialog): only the listed one goes
    let mut chosen = all_paths(&inv);
    chosen.push(shown(&foreign));
    let (r, _) = uninstall(&env, &chosen, false);
    assert!(r.unwrap().failures.is_empty());
    assert!(!own.exists());
    assert_eq!(fs::read(foreign.join("Larp").join("keep.txt")).unwrap(), b"keep");
    let _ = remove_tree(&root);
}

#[test]
fn only_chosen_items_go_and_the_launchers_own_wait_for_exit() {
    let root = root_dir("chosen");
    let env = fake(&root);
    make_larp(&env.larp_dir);
    let build = local(&env).join("larp-launcher");
    let state = env.appdata.as_ref().unwrap().join("larp-launcher");
    let webview = local(&env).join("local.larp.launcher");
    put(&build.join("build").join("h").join(".git").join("objects").join("ab"), b"ro");
    // git's objects are read-only
    let mut perm = fs::metadata(build.join("build").join("h").join(".git").join("objects").join("ab")).unwrap().permissions();
    perm.set_readonly(true);
    fs::set_permissions(build.join("build").join("h").join(".git").join("objects").join("ab"), perm).unwrap();
    put(&state.join("launcher.json"), b"{}");
    put(&webview.join("EBWebView").join("x"), b"");
    let old_state = env.exe.as_ref().unwrap().with_file_name("launcher.json");
    put(&old_state, b"{}");
    let exe = shown(env.exe.as_ref().unwrap());
    // larp stays: not chosen
    let (r, _) = uninstall(&env, &[shown(&build), shown(&state), shown(&webview), exe.clone()], false);
    let out = r.unwrap();
    assert!(out.failures.is_empty(), "{:?}", out.failures);
    assert!(env.larp_dir.join("bin").join("larp.exe").is_file());
    assert!(!build.exists() && !state.exists());
    // in use by the launcher: left for the script, with launcher.json (written until it closes)
    assert!(webview.exists() && env.exe.as_ref().unwrap().exists());
    assert_eq!(out.after_exit, [state.clone(), webview.clone(), PathBuf::from(&exe)]);
    // a launcher.json beside the exe may be anyone's: it stays, and the result says so
    assert_eq!(fs::read(&old_state).unwrap(), b"{}");
    assert_eq!(out.kept.len(), 1, "{:?}", out.kept);
    let kept = (out.kept[0].path.as_str(), out.kept[0].reason.as_str());
    assert_eq!(kept, (shown(&old_state).as_str(), crate::i18n::tr("de", "err.uninst_kept_state")));
    assert!(out.after_exit_empty.is_empty());
    // a launcher built in the build folder waits with that folder
    let mut env2 = env.clone();
    env2.exe = Some(build.join("target").join("release").join("larp-launcher.exe"));
    put(env2.exe.as_ref().unwrap(), b"exe");
    let it = inventory("de", &env2).items.into_iter().find(|i| i.kind == Kind::Build).unwrap();
    assert!(it.after_exit);
    // a launcher.json beside that exe goes with the folder: no "stays" note
    put(&env2.exe.as_ref().unwrap().with_file_name("launcher.json"), b"{}");
    let (r, _) = uninstall(&env2, &[shown(&build), shown(env2.exe.as_ref().unwrap())], false);
    let out = r.unwrap();
    assert!(out.kept.is_empty(), "{:?}", out.kept);
    assert!(out.after_exit.contains(&build));
    let _ = remove_tree(&root);
}

/// A minimal shell link to `target` (MS-SHLLINK: header, LinkInfo with a local base path, ANSI
/// or also Unicode).
fn lnk_bytes(target: &str, unicode: bool) -> Vec<u8> {
    let mut b = vec![0u8; 0x4C];
    b[0..4].copy_from_slice(&0x4Cu32.to_le_bytes());
    b[4..20].copy_from_slice(&[0x01, 0x14, 0x02, 0, 0, 0, 0, 0, 0xC0, 0, 0, 0, 0, 0, 0, 0x46]);
    b[0x14..0x18].copy_from_slice(&0x2u32.to_le_bytes()); // HasLinkInfo
    let header: u32 = if unicode { 0x24 } else { 0x1C };
    let mut li = vec![0u8; header as usize];
    let ansi: Vec<u8> = target.chars().map(|c| if (c as u32) < 0x80 { c as u8 } else { b'?' }).chain([0]).collect();
    let base = li.len();
    li.extend_from_slice(&ansi);
    let suffix = li.len();
    li.push(0);
    let (mut base_w, mut suffix_w) = (0, 0);
    if unicode {
        base_w = li.len();
        for u in target.encode_utf16().chain([0]) {
            li.extend_from_slice(&u.to_le_bytes());
        }
        suffix_w = li.len();
        li.extend_from_slice(&[0, 0]);
    }
    let size = li.len() as u32;
    li[0..4].copy_from_slice(&size.to_le_bytes());
    li[4..8].copy_from_slice(&header.to_le_bytes());
    li[8..12].copy_from_slice(&1u32.to_le_bytes()); // VolumeIDAndLocalBasePath
    li[16..20].copy_from_slice(&(base as u32).to_le_bytes());
    li[24..28].copy_from_slice(&(suffix as u32).to_le_bytes());
    if unicode {
        li[28..32].copy_from_slice(&(base_w as u32).to_le_bytes());
        li[32..36].copy_from_slice(&(suffix_w as u32).to_le_bytes());
    }
    b.extend_from_slice(&li);
    b
}

#[test]
fn lnk_target_reads_the_local_path() {
    assert_eq!(lnk_target(&lnk_bytes(r"C:\Tools\larp Launcher.exe", false)), Some(PathBuf::from(r"C:\Tools\larp Launcher.exe")));
    assert_eq!(lnk_target(&lnk_bytes(r"C:\Jörg\larp Launcher.exe", true)), Some(PathBuf::from(r"C:\Jörg\larp Launcher.exe")));
    // no shell link, or cut short
    assert_eq!(lnk_target(b"not a link"), None);
    let full = lnk_bytes(r"C:\x.exe", false);
    for n in [0, 20, 0x4C, 0x60] {
        assert_eq!(lnk_target(&full[..n]), None);
    }
}

/// A real shortcut made by Windows Script Host; false when PowerShell cannot make one.
fn wsh_shortcut(lnk: &Path, target: &Path) -> bool {
    let q = |p: &Path| shown(p).replace('\'', "''");
    let cmd =
        format!("$s = (New-Object -ComObject WScript.Shell).CreateShortcut('{}'); $s.TargetPath = '{}'; $s.Save()", q(lnk), q(target));
    std::process::Command::new("powershell")
        .args(["-NoProfile", "-NonInteractive", "-Command", &cmd])
        .output()
        .is_ok_and(|o| o.status.success())
        && lnk.is_file()
}

#[test]
fn a_shortcut_goes_only_when_it_points_to_this_launcher() {
    let root = root_dir("lnk");
    let env = fake(&root);
    let exe = env.exe.clone().unwrap();
    let mine = env.desktop.as_ref().unwrap().join(SHORTCUT);
    let other_exe = root.join("Other").join("larp Launcher.exe");
    put(&other_exe, b"another copy");
    let theirs = env.programs.as_ref().unwrap().join(SHORTCUT);
    if wsh_shortcut(&mine, &exe) && wsh_shortcut(&theirs, &other_exe) {
        assert!(same_path(&lnk_target(&fs::read(&mine).unwrap()).unwrap(), &exe));
    } else {
        eprintln!("WScript.Shell not available; using made-up links");
        put(&mine, &lnk_bytes(&shown(&exe), true));
        put(&theirs, &lnk_bytes(&shown(&other_exe), true));
    }
    let inv = inventory("de", &env);
    let links: Vec<_> = inv.items.iter().filter(|i| i.kind == Kind::Shortcut).map(|i| i.path.clone()).collect();
    assert_eq!(links, [shown(&mine)]);
    let mut chosen = all_paths(&inv);
    chosen.retain(|p| *p != shown(&exe));
    chosen.push(shown(&theirs));
    let (r, _) = uninstall(&env, &chosen, false);
    assert!(r.unwrap().failures.is_empty());
    assert!(!mine.exists() && theirs.is_file() && other_exe.is_file() && exe.is_file());
    let _ = remove_tree(&root);
}

#[cfg(windows)]
#[test]
fn cleanup_script_names_only_the_confirmed_paths_quoted() {
    let paths = [
        PathBuf::from(r"C:\Users\me\AppData\Local\local.larp.launcher"),
        PathBuf::from(r"C:\Users\O'Brien\Tools\larp Launcher.exe"),
        PathBuf::from("C:\\Users\\me\\Spiele \u{2019}n\u{2018} $(rm -r C:\\) `x %TEMP%\\a.exe"),
        // never in a script: relative, `..`, a line break
        PathBuf::from(r"relative\x"),
        PathBuf::from(r"C:\Users\me\..\..\Windows"),
        PathBuf::from("C:\\a\r\nRemove-Item C:\\"),
    ];
    let s = cleanup_script(4242, &paths, &[]);
    let start = s.find("$paths = @(\r\n").unwrap() + "$paths = @(\r\n".len();
    let end = start + s[start..].find("\r\n)\r\n").unwrap();
    let listed: Vec<&str> = s[start..end].split(",\r\n").collect();
    assert_eq!(
        listed,
        [
            r"  'C:\Users\me\AppData\Local\local.larp.launcher'",
            r"  'C:\Users\O''Brien\Tools\larp Launcher.exe'",
            "  'C:\\Users\\me\\Spiele \u{2019}\u{2019}n\u{2018}\u{2018} $(rm -r C:\\) `x %TEMP%\\a.exe'",
        ]
    );
    // every quote inside a path is doubled: each listed entry is one string
    for l in &listed {
        let inner = &l[3..l.len() - 1];
        let q = |c: char| matches!(c, '\'' | '\u{2018}' | '\u{2019}' | '\u{201A}' | '\u{201B}');
        let mut chars = inner.chars().peekable();
        while let Some(c) = chars.next() {
            if q(c) {
                assert_eq!(chars.next(), Some(c), "{l}");
            }
        }
    }
    // the rest is the fixed script: it waits for the launcher, deletes only `$paths`, then itself
    let rest = format!("{}{}", &s[..start], &s[end..]);
    assert!(rest.contains("Wait-Process -Id 4242\r\n"));
    assert!(!rest.contains(r"C:\"), "no other path: {rest}");
    let deletes: Vec<&str> = rest.lines().filter(|l| l.contains("Delete(") || l.contains("Remove-")).map(str::trim).collect();
    assert_eq!(
        deletes,
        [
            "function Remove-Tree([string]$p) {",
            "try { if ($item.PSIsContainer) { [System.IO.Directory]::Delete($p, $false) } else { [System.IO.File]::Delete($p) } } catch {}",
            "foreach ($c in @([System.IO.Directory]::EnumerateFileSystemEntries($p))) { Remove-Tree $c }",
            "try { [System.IO.Directory]::Delete($p, $false) } catch {}",
            "try { $item.Attributes = 'Normal'; [System.IO.File]::Delete($p) } catch {}",
            "Remove-Tree $p",
            "foreach ($d in $emptyDirs) { try { [System.IO.Directory]::Delete($d, $false) } catch {} }",
            "Remove-Item -LiteralPath $PSCommandPath -Force",
        ]
    );
    // the folders removed only when empty: listed the same way, deleted non-recursively only
    let s2 = cleanup_script(7, &[], &[PathBuf::from(r"D:\Spiele\O'Larp"), PathBuf::from(r"rel\x")]);
    assert!(s2.contains("$emptyDirs = @(\r\n  'D:\\Spiele\\O''Larp'\r\n)\r\n"), "{s2}");
    assert!(!s2.contains("rel\\x"));
    // Remove-Tree only gets the listed paths (and, inside it, the entries of a folder it removes)
    assert!(rest.contains("  foreach ($p in $paths) {\r\n    Remove-Tree $p\r\n"));
    assert!(s.ends_with("\r\n"));
    // nothing confirmed: an empty list
    let empty = cleanup_script(1, &[], &[]);
    assert!(empty.contains("$paths = @(\r\n\r\n)\r\n"));
}

#[test]
fn remove_tree_removes_read_only_files_and_missing_is_fine() {
    let root = root_dir("rm");
    let f = root.join("a").join("b.txt");
    put(&f, b"x");
    let mut perm = fs::metadata(&f).unwrap().permissions();
    perm.set_readonly(true);
    fs::set_permissions(&f, perm).unwrap();
    remove_tree(&root.join("a")).unwrap();
    assert!(!root.join("a").exists());
    remove_tree(&root.join("missing")).unwrap();
    let _ = remove_tree(&root);
}

/// The launcher's pre-import backups (`<larp>ackups`) are kept with the saves, under the same
/// name, never deleted silently; a larp folder with only backups counts as holding saves.
#[test]
fn keeping_saves_keeps_the_backups_folder() {
    let root = root_dir("backups");
    let env = fake(&root);
    make_larp(&env.larp_dir);
    put(&env.larp_dir.join("data").join("7952987A").join("saves").join("a.sav"), b"a");
    put(&env.larp_dir.join("backups").join("pre-import-2026-12-09_101010.zip"), b"zip");
    let inv = inventory("de", &env);
    assert!(inv.items.iter().any(|i| i.kind == Kind::Larp && i.saves));
    let (r, _) = uninstall(&env, &all_paths(&inv), true);
    let out = r.unwrap();
    let kept = out.saves_dir.unwrap().join("CNF-Larp-v1.2.3");
    assert_eq!(fs::read(kept.join("data").join("7952987A").join("saves").join("a.sav")).unwrap(), b"a");
    assert_eq!(fs::read(kept.join("backups").join("pre-import-2026-12-09_101010.zip")).unwrap(), b"zip");
    assert!(!env.larp_dir.exists());
    let _ = remove_tree(&root);

    // only backups, no saves: still offered and kept
    let root = root_dir("backups-only");
    let env = fake(&root);
    make_larp(&env.larp_dir);
    put(&env.larp_dir.join("backups").join("pre-import-x.zip"), b"zip");
    let inv = inventory("de", &env);
    assert!(inv.items.iter().any(|i| i.kind == Kind::Larp && i.saves));
    let (r, _) = uninstall(&env, &all_paths(&inv), true);
    let kept = r.unwrap().saves_dir.unwrap().join("CNF-Larp-v1.2.3");
    assert!(kept.join("backups").join("pre-import-x.zip").is_file());
    assert!(!kept.join("data").exists());
    let _ = remove_tree(&root);
}
