//! The game folder, larp's configure step: finding folders that hold `game_scarlett_master.exe`
//! and writing `game-dir.txt` the way larp's `bin\configure.ps1` does.
//!
//! The search is bounded: it lists a few known places (`Games` and `XboxGames` on every fixed
//! drive, Program Files and the Steam libraries) and looks at most 3 folder levels below each.
//! It never walks a whole drive and never follows a link.

use crate::i18n::{tr, trf};
use crate::launch::GAME_EXE;
use std::collections::VecDeque;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

/// The file in the larp folder that names the game folder.
pub const GAME_DIR_FILE: &str = "game-dir.txt";

/// Folder levels below a searched place that are looked at (`<place>\a\b\c`).
const MAX_DEPTH: usize = 3;

/// Folders looked at per searched place at most, so a huge Program Files stays quick.
const MAX_DIRS: usize = 5000;

/// The whole search stops after this long and gives what it found so far.
const BUDGET: Duration = Duration::from_secs(10);

/// The folders on this PC that hold the game, in search order, each once.
pub fn detect_game_dirs() -> Vec<PathBuf> {
    let drives = fixed_drives();
    let program = program_dirs(&drives);
    let steam = steam_roots(&drives, &program);
    detect_in(&drives, &program, &steam, BUDGET)
}

/// `detect_game_dirs` over the given places: `<drive>\Games` and `<drive>\XboxGames` of each
/// drive root, then each Program Files folder (its `Rockstar Games` folder first), then the
/// `steamapps\common` folder of each Steam library (the roots themselves and the libraries
/// their `steamapps\libraryfolders.vdf` lists). Only libraries on one of `drives` are
/// searched: a network share or a disconnected disk could stall the search for a minute. Stops
/// after `budget` with what it found so far.
pub fn detect_in(drives: &[PathBuf], program: &[PathBuf], steam_roots: &[PathBuf], budget: Duration) -> Vec<PathBuf> {
    let deadline = Instant::now() + budget;
    let mut places: Vec<PathBuf> = Vec::new();
    for d in drives {
        places.push(d.join("Games"));
        places.push(d.join("XboxGames"));
    }
    places.extend(program.iter().map(|p| p.join("Rockstar Games")));
    places.extend(program.iter().cloned());
    let roots: Vec<PathBuf> = steam_roots.iter().filter(|r| on_drives(r, drives)).cloned().collect();
    for lib in steam_libraries(&roots).into_iter().filter(|l| on_drives(l, drives)) {
        places.push(lib.join("steamapps").join("common"));
    }
    let mut found = Vec::new();
    for place in dedupe(places) {
        scan(&place, &mut found, deadline);
    }
    dedupe(found)
}

/// Whether `p` is below one of the drive roots `drives` (compared case-insensitively); a UNC
/// path never is.
fn on_drives(p: &Path, drives: &[PathBuf]) -> bool {
    let low = |p: &Path| -> PathBuf { p.components().map(|c| c.as_os_str().to_string_lossy().to_lowercase()).collect() };
    let lp = low(p);
    drives.iter().any(|d| lp.starts_with(low(d)))
}

/// Each path once (compared case-insensitively), in their first order.
fn dedupe(paths: Vec<PathBuf>) -> Vec<PathBuf> {
    let mut seen = std::collections::HashSet::new();
    paths.into_iter().filter(|p| seen.insert(p.to_string_lossy().to_lowercase())).collect()
}

fn has_game(dir: &Path) -> bool {
    dir.join(GAME_EXE).is_file()
}

/// The subfolders of `dir` that are real folders (no links or junctions).
fn subdirs(dir: &Path) -> Vec<PathBuf> {
    let Ok(entries) = std::fs::read_dir(dir) else { return Vec::new() };
    let mut out: Vec<PathBuf> = entries
        .flatten()
        .filter(|e| e.file_type().is_ok_and(|t| t.is_dir() && !t.is_symlink()))
        .map(|e| e.path())
        .collect();
    out.sort();
    out
}

/// Breadth first below `place` (not `place` itself), at most `MAX_DEPTH` levels and `MAX_DIRS`
/// folders; a folder with the game is noted and not entered.
fn scan(place: &Path, found: &mut Vec<PathBuf>, deadline: Instant) {
    if Instant::now() >= deadline {
        return;
    }
    let mut queue: VecDeque<(PathBuf, usize)> = subdirs(place).into_iter().map(|d| (d, 1)).collect();
    let mut seen = 0;
    while let Some((dir, depth)) = queue.pop_front() {
        seen += 1;
        if seen > MAX_DIRS || Instant::now() >= deadline {
            break;
        }
        if has_game(&dir) {
            found.push(dir);
        } else if depth < MAX_DEPTH {
            queue.extend(subdirs(&dir).into_iter().map(|d| (d, depth + 1)));
        }
    }
}

/// The Steam libraries: each root, then the paths its `steamapps\libraryfolders.vdf` lists.
fn steam_libraries(roots: &[PathBuf]) -> Vec<PathBuf> {
    let mut libs = Vec::new();
    for root in roots {
        libs.push(root.clone());
        let vdf = root.join("steamapps").join("libraryfolders.vdf");
        if let Ok(bytes) = std::fs::read(&vdf) {
            libs.extend(library_paths(&String::from_utf8_lossy(&bytes)));
        }
    }
    dedupe(libs)
}

/// The quoted strings of a vdf line, with `\\` and `\"` unescaped.
fn vdf_tokens(line: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut chars = line.chars();
    while let Some(c) = chars.next() {
        if c != '"' {
            continue;
        }
        let mut tok = String::new();
        while let Some(c) = chars.next() {
            match c {
                '"' => break,
                '\\' => {
                    if let Some(n) = chars.next() {
                        tok.push(n);
                    }
                }
                _ => tok.push(c),
            }
        }
        out.push(tok);
    }
    out
}

/// The library paths of a `libraryfolders.vdf`: the `"path"` values, and in the old format the
/// values of numbered keys that look like a path.
pub fn library_paths(vdf: &str) -> Vec<PathBuf> {
    vdf.lines()
        .filter_map(|line| {
            let t = vdf_tokens(line);
            let (key, value) = (t.first()?, t.get(1)?);
            let pathlike = value.contains(":\\") || value.starts_with("\\\\");
            let fits = key.eq_ignore_ascii_case("path") || (key.bytes().all(|b| b.is_ascii_digit()) && pathlike);
            (fits && !value.trim().is_empty()).then(|| PathBuf::from(value.trim()))
        })
        .collect()
}

/// The Program Files folders: from the environment, and `Program Files` / `Program Files (x86)`
/// on every fixed drive.
fn program_dirs(drives: &[PathBuf]) -> Vec<PathBuf> {
    let mut out: Vec<PathBuf> = ["ProgramFiles", "ProgramFiles(x86)", "ProgramW6432"]
        .iter()
        .filter_map(|v| std::env::var_os(v).filter(|s| !s.is_empty()).map(PathBuf::from))
        .collect();
    for d in drives {
        out.push(d.join("Program Files"));
        out.push(d.join("Program Files (x86)"));
    }
    dedupe(out)
}

/// Where Steam may live: its registry entry, `Steam` in each Program Files folder, and `Steam`
/// and `SteamLibrary` on each drive.
fn steam_roots(drives: &[PathBuf], program: &[PathBuf]) -> Vec<PathBuf> {
    let mut out: Vec<PathBuf> = steam_path_from_registry().into_iter().collect();
    out.extend(program.iter().map(|p| p.join("Steam")));
    for d in drives {
        out.push(d.join("Steam"));
        out.push(d.join("SteamLibrary"));
    }
    dedupe(out.into_iter().filter(|p| p.is_dir()).collect())
}

#[cfg(windows)]
fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

/// `HKCU\Software\Valve\Steam\SteamPath` (written with `/`).
#[cfg(windows)]
fn steam_path_from_registry() -> Option<PathBuf> {
    use windows::core::PCWSTR;
    use windows::Win32::System::Registry::{RegGetValueW, HKEY_CURRENT_USER, RRF_RT_REG_SZ};
    let (key, value) = (wide(r"Software\Valve\Steam"), wide("SteamPath"));
    let mut buf = [0u16; 1024];
    let mut size = std::mem::size_of_val(&buf) as u32;
    // SAFETY: `buf` holds `size` bytes; the strings are NUL-terminated and outlive the call.
    let err = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            PCWSTR(key.as_ptr()),
            PCWSTR(value.as_ptr()),
            RRF_RT_REG_SZ,
            None,
            Some(buf.as_mut_ptr().cast()),
            Some(&mut size),
        )
    };
    if err.is_err() {
        return None;
    }
    let len = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
    let s = String::from_utf16_lossy(&buf[..len]).replace('/', "\\");
    (!s.trim().is_empty()).then(|| PathBuf::from(s.trim()))
}

#[cfg(not(windows))]
fn steam_path_from_registry() -> Option<PathBuf> {
    None
}

/// The roots (`C:\`) of the fixed drives that are ready (a locked BitLocker drive is not).
#[cfg(windows)]
fn fixed_drives() -> Vec<PathBuf> {
    use windows::core::PCWSTR;
    use windows::Win32::Storage::FileSystem::{GetDriveTypeW, GetLogicalDrives};
    /// DRIVE_FIXED
    const FIXED: u32 = 3;
    // SAFETY: no arguments.
    let mask = unsafe { GetLogicalDrives() };
    (0..26u8)
        .filter(|i| mask & (1 << i) != 0)
        .map(|i| format!("{}:\\", (b'A' + i) as char))
        .filter(|root| {
            let w = wide(root);
            // SAFETY: `w` is NUL-terminated and outlives the call.
            unsafe { GetDriveTypeW(PCWSTR(w.as_ptr())) == FIXED }
        })
        .map(PathBuf::from)
        .filter(|root| std::fs::metadata(root).is_ok())
        .collect()
}

/// On Linux the home folder and the mounted drives (`/mnt/*`, `/run/media/<user>/*`, `/media/<user>/*`).
#[cfg(not(windows))]
fn fixed_drives() -> Vec<PathBuf> {
    let user = crate::paths::user_name();
    let mounts = [PathBuf::from("/mnt"), Path::new("/run/media").join(&user), Path::new("/media").join(&user)];
    crate::linux::home().into_iter().chain(mounts.iter().flat_map(|m| subdirs(m))).collect()
}

/// What `configure.ps1` writes into game-dir.txt for the game folder `full`: Windows
/// PowerShell's `Set-Content -Encoding utf8`, so UTF-8 with a BOM, then the path and CRLF.
pub fn game_dir_file_bytes(full: &Path) -> Vec<u8> {
    format!("\u{feff}{}\r\n", full.display()).into_bytes()
}

/// `dir` as `Resolve-Path` gives it: absolute, `.` and `..` resolved; a trailing backslash
/// stays, as it does there.
fn resolved(dir: &Path) -> std::io::Result<PathBuf> {
    std::path::absolute(dir)
}

/// The folder with the game for what the user gave: the folder itself, the folder of a given
/// `game_scarlett_master.exe`, or its `game` or `Content` subfolder (the game's install root
/// was picked). A `\\?\` prefix (not `\\?\UNC\`) is dropped, as `Resolve-Path` gives none.
/// None for a relative path or when none of them has the game.
fn game_folder_of(p: &Path) -> Option<PathBuf> {
    let s = p.to_string_lossy();
    let p = match s.strip_prefix(r"\\?\") {
        Some(rest) if !rest.to_ascii_uppercase().starts_with(r"UNC\") => PathBuf::from(rest),
        _ => p.to_path_buf(),
    };
    if !p.is_absolute() {
        return None;
    }
    let is_exe = p.file_name().is_some_and(|n| n.to_string_lossy().eq_ignore_ascii_case(GAME_EXE)) && p.is_file();
    if is_exe {
        return p.parent().map(Path::to_path_buf);
    }
    [p.clone(), p.join("game"), p.join("Content")].into_iter().find(|d| has_game(d))
}

/// The configure step: checks that `dir` (quotes and blanks around it stripped) holds the game,
/// then writes its resolved path into `<install>\game-dir.txt` (`game_dir_file_bytes`), in one
/// step. Returns the folder written. The caller makes sure `install` is a larp folder and that
/// larp is not running.
pub fn set_game_dir(lang: &str, install: &Path, dir: &str) -> Result<PathBuf, String> {
    let d = dir.trim().trim_matches('"').trim();
    if d.is_empty() {
        return Err(tr(lang, "err.no_game_dir").to_string());
    }
    let Some(p) = game_folder_of(Path::new(d)) else {
        return Err(trf(lang, "err.game_dir_no_exe", &[("p", d)]));
    };
    let full = resolved(&p).map_err(|e| trf(lang, "err.game_dir_no_exe", &[("p", &format!("{d}: {e}"))]))?;
    let file = install.join(GAME_DIR_FILE);
    crate::durable::write_atomic(&file, &game_dir_file_bytes(&full))
        .map_err(|e| trf(lang, "err.write_file", &[("file", &file.display().to_string()), ("e", &e.to_string())]))?;
    Ok(full)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    fn tmp(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("larp-launcher-gamedir-{}-{}", name, std::process::id()));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(&d).unwrap();
        d
    }

    fn game(dir: &Path) {
        fs::create_dir_all(dir).unwrap();
        fs::write(dir.join(GAME_EXE), b"").unwrap();
    }

    #[test]
    fn finds_games_in_known_places_within_three_levels() {
        let root = tmp("detect");
        let c = root.join("C");
        let d = root.join("D");
        // <drive>\Games\<name>\game (an install with a game subfolder)
        game(&c.join("Games").join("Grand Theft Auto VI").join("game"));
        // <drive>\XboxGames\<name>\Content
        game(&d.join("XboxGames").join("GTA VI").join("Content"));
        // three levels deep is still found
        game(&d.join("Games").join("a").join("b").join("c"));
        // four levels deep is not
        game(&c.join("Games").join("w").join("x").join("y").join("z"));
        // a folder next to the searched places is not searched
        game(&c.join("Other").join("GTA"));
        // Program Files
        let pf = root.join("PF");
        game(&pf.join("Rockstar Games").join("GTA VI"));
        // Steam: the root's own library and one listed in libraryfolders.vdf (on the drives)
        let steam = d.join("Steam");
        game(&steam.join("steamapps").join("common").join("GTA VI Steam"));
        let lib = d.join("Lib Two");
        // one not on the searched drives (a network share, a missing disk): not searched
        let away = root.join("Away");
        game(&away.join("steamapps").join("common").join("GTA VI"));
        game(&lib.join("steamapps").join("common").join("GTA VI").join("game"));
        let vdf = format!(
            "\"libraryfolders\"\n{{\n\t\"0\"\n\t{{\n\t\t\"path\"\t\t\"{}\"\n\t}}\n\t\"1\"\n\t{{\n\t\t\"path\"\t\t\"{}\"\n\t\t\"apps\"\n\t\t{{\n\t\t}}\n\t}}\n\t\"2\"\n\t{{\n\t\t\"path\"\t\t\"{}\"\n\t}}\n\t\"3\"\n\t{{\n\t\t\"path\"\t\t\"\\\\\\\\nas\\\\steam\"\n\t}}\n}}\n",
            steam.display().to_string().replace('\\', "\\\\"),
            lib.display().to_string().replace('\\', "\\\\"),
            away.display().to_string().replace('\\', "\\\\"),
        );
        fs::write(steam.join("steamapps").join("libraryfolders.vdf"), vdf).unwrap();

        let found = detect_in(&[c.clone(), d.clone()], std::slice::from_ref(&pf), &[steam.clone(), away.clone()], BUDGET);
        assert_eq!(
            found,
            vec![
                c.join("Games").join("Grand Theft Auto VI").join("game"),
                d.join("Games").join("a").join("b").join("c"),
                d.join("XboxGames").join("GTA VI").join("Content"),
                pf.join("Rockstar Games").join("GTA VI"),
                steam.join("steamapps").join("common").join("GTA VI Steam"),
                lib.join("steamapps").join("common").join("GTA VI").join("game"),
            ]
        );
        // nothing anywhere: empty
        assert!(detect_in(&[root.join("none")], &[], &[], BUDGET).is_empty());
        // out of time: stops with what it has (here nothing)
        assert!(detect_in(&[c.clone(), d.clone()], &[], &[], Duration::ZERO).is_empty());
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn a_found_game_folder_is_not_entered() {
        let root = tmp("nested");
        game(&root.join("C").join("Games").join("GTA"));
        game(&root.join("C").join("Games").join("GTA").join("game"));
        let found = detect_in(&[root.join("C")], &[], &[], BUDGET);
        assert_eq!(found, vec![root.join("C").join("Games").join("GTA")]);
        let _ = fs::remove_dir_all(&root);
    }

    /// A manual check on a real PC (reads only): `cargo test detect_on_this_pc -- --ignored --nocapture`.
    #[test]
    #[ignore]
    fn detect_on_this_pc() {
        let t = std::time::Instant::now();
        let found = detect_game_dirs();
        println!("{found:?} in {:?}", t.elapsed());
    }

    #[test]
    fn library_paths_of_both_vdf_formats() {
        let new = "\"libraryfolders\"\n{\n\t\"0\"\n\t{\n\t\t\"path\"\t\t\"C:\\\\Program Files (x86)\\\\Steam\"\n\t\t\"label\"\t\t\"\"\n\t}\n\t\"1\"\n\t{\n\t\t\"path\"\t\t\"E:\\\\SteamLibrary\"\n\t}\n}\n";
        assert_eq!(
            library_paths(new),
            vec![PathBuf::from(r"C:\Program Files (x86)\Steam"), PathBuf::from(r"E:\SteamLibrary")]
        );
        let old = "\"LibraryFolders\"\n{\n\t\"TimeNextStatsReport\"\t\t\"1700000000\"\n\t\"ContentStatsID\"\t\t\"-123\"\n\t\"1\"\t\t\"D:\\\\Games\\\\Steam\"\n}\n";
        assert_eq!(library_paths(old), vec![PathBuf::from(r"D:\Games\Steam")]);
        assert!(library_paths("").is_empty());
    }

    #[cfg(windows)]
    #[test]
    fn set_game_dir_writes_what_configure_writes() {
        let root = tmp("set");
        let install = root.join("Larp");
        fs::create_dir_all(install.join("bin")).unwrap();
        let g = root.join("Grand Theft Auto VI").join("game");
        game(&g);
        // quotes and blanks as a user may paste them
        let typed = format!("  \"{}\"  ", g.display());
        let written = set_game_dir("de", &install, &typed).unwrap();
        assert_eq!(written, g);
        let bytes = fs::read(install.join(GAME_DIR_FILE)).unwrap();
        // UTF-8 with BOM, the path, CRLF: Windows PowerShell 5.1's Set-Content -Encoding utf8
        let mut want = vec![0xEF, 0xBB, 0xBF];
        want.extend_from_slice(g.display().to_string().as_bytes());
        want.extend_from_slice(b"\r\n");
        assert_eq!(bytes, want);
        assert_eq!(bytes, game_dir_file_bytes(&g));
        // the launcher reads it back as the game's exe
        assert_eq!(crate::launch::game_exe("de", &install).unwrap(), g.join(GAME_EXE));
        assert_eq!(crate::launch::game_dir_setting(&install), g.display().to_string());
        // `..` is resolved; a trailing backslash stays, as Resolve-Path keeps it
        let dotted = format!("{}\\..\\game", g.display());
        assert_eq!(set_game_dir("en", &install, &dotted).unwrap(), g);
        let slash = format!("{}\\", g.display());
        assert_eq!(set_game_dir("en", &install, &slash).unwrap().display().to_string(), slash);
        assert_eq!(crate::launch::game_exe("de", &install).unwrap(), g.join(GAME_EXE));
        // the exe itself, the game's install root (with `game\`), a `\\?\` path: its folder
        let exe = g.join(GAME_EXE).display().to_string();
        assert_eq!(set_game_dir("en", &install, &exe).unwrap(), g);
        let install_root = g.parent().unwrap().display().to_string();
        assert_eq!(set_game_dir("en", &install, &install_root).unwrap(), g);
        let xbox = root.join("XboxGames").join("GTA VI");
        game(&xbox.join("Content"));
        assert_eq!(set_game_dir("en", &install, &xbox.display().to_string()).unwrap(), xbox.join("Content"));
        let verbatim = format!(r"\\?\{}", g.display());
        assert_eq!(set_game_dir("en", &install, &verbatim).unwrap(), g);
        assert_eq!(fs::read(install.join(GAME_DIR_FILE)).unwrap(), game_dir_file_bytes(&g));
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn set_game_dir_refuses_a_folder_without_the_game() {
        let root = tmp("refuse");
        let install = root.join("Larp");
        fs::create_dir_all(&install).unwrap();
        fs::write(install.join(GAME_DIR_FILE), b"keep").unwrap();
        let empty = root.join("Empty");
        fs::create_dir_all(&empty).unwrap();
        let e = set_game_dir("de", &install, &empty.display().to_string()).unwrap_err();
        assert_eq!(e, trf("de", "err.game_dir_no_exe", &[("p", &empty.display().to_string())]));
        assert_eq!(set_game_dir("en", &install, "  ").unwrap_err(), tr("en", "err.no_game_dir"));
        assert!(set_game_dir("en", &install, "relative\\game").is_err());
        // the old file stays as it was
        assert_eq!(fs::read(install.join(GAME_DIR_FILE)).unwrap(), b"keep");
        let _ = fs::remove_dir_all(&root);
    }
}
