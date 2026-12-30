//! The uninstaller: finds what the launcher and larp left on this PC (`inventory`), moves the
//! saves to the Documents folder (`move_saves`) and deletes what the user confirmed (`run`).
//! What the running launcher still uses (its WebView2 data, its exe) is deleted after it closed
//! by a small PowerShell script in `%TEMP%` (`cleanup_script`).
//!
//! Safety rules:
//! - only the fixed list below is ever looked at; the game folder and anything else never;
//! - a larp folder must be recognised as one (`recognised_larp`) and must not hold the game;
//! - drive roots, the user's own folders (profile, AppData, Documents, Desktop, Temp), Windows,
//!   Program Files and anything around or inside the game folder are refused;
//! - links (junctions, symlinks) are never followed: a link inside a folder is removed itself,
//!   a listed path that is a link is refused;
//! - a staging folder only with the launcher's marker, a shortcut only when it points to this
//!   launcher: what the launcher did not create is never deleted;
//! - the saves are moved before anything is deleted; when that fails nothing is deleted.

use crate::i18n::{tr, trf};
use serde::Serialize;
use std::fs;
use std::io;
use std::path::{Component, Path, PathBuf};

/// The folder in Documents the saves are moved to, one subfolder per uninstall.
pub const SAVES_DIR: &str = "larp Spielstände";
/// The launcher's shortcut on the Desktop and in the Start menu.
pub const SHORTCUT: &str = "larp Launcher.lnk";
/// `%LOCALAPPDATA%\larp-launcher` (build checkout) and `%APPDATA%\larp-launcher` (launcher.json).
const LAUNCHER_DIR: &str = "larp-launcher";
/// `%LOCALAPPDATA%\local.larp.launcher`: the WebView2 data of the Tauri identifier.
const WEBVIEW_DIR: &str = "local.larp.launcher";
/// `%LOCALAPPDATA%\larp`: larp's own data and cache root when `LARP_DATA_DIR` is not set.
const LARP_ROOT: &str = "larp";
/// What larp keeps in its data root.
const LARP_ROOT_DIRS: [&str; 5] = ["data", "cache", "mods", "logs", "mfg"];
/// v1 of the launcher kept its state beside the exe.
const OLD_STATE_FILE: &str = "launcher.json";

// ---------------------------------------------------------------- test hooks

#[cfg(test)]
pub(crate) mod hooks {
    use std::cell::Cell;
    thread_local! {
        /// Move the saves by copying, as across drives.
        pub static FORCE_COPY: Cell<bool> = const { Cell::new(false) };
        /// Fail the move of the saves source with this index.
        pub static FAIL_SAVES_AT: Cell<Option<usize>> = const { Cell::new(None) };
    }
}

// ---------------------------------------------------------------- where things are

/// The places the uninstaller looks at. `Env::real` reads them from Windows; the tests point
/// them at temp folders.
#[derive(Debug, Clone, Default)]
pub struct Env {
    /// The larp folder (`LARP_LAUNCHER_DIR`, launcher.json, else the default).
    pub larp_dir: PathBuf,
    /// `%LOCALAPPDATA%`
    pub local: Option<PathBuf>,
    /// `%APPDATA%`
    pub appdata: Option<PathBuf>,
    /// `%USERPROFILE%`
    pub profile: Option<PathBuf>,
    pub documents: Option<PathBuf>,
    pub desktop: Option<PathBuf>,
    /// The Start menu's Programs folder.
    pub programs: Option<PathBuf>,
    pub temp: Option<PathBuf>,
    /// This launcher's exe.
    pub exe: Option<PathBuf>,
    /// Windows and Program Files.
    pub system: Vec<PathBuf>,
    /// The user's other well-known folders (Downloads, Music, Pictures, Videos, Saved Games,
    /// Public and its folders, the OneDrive roots): never deleted, nor any folder above them.
    pub known: Vec<PathBuf>,
}

fn env_dir(name: &str) -> Option<PathBuf> {
    std::env::var_os(name).filter(|v| !v.is_empty()).map(PathBuf::from)
}

impl Env {
    pub fn real(larp_dir: PathBuf) -> Env {
        #[cfg(target_os = "linux")]
        {
            use crate::linux;
            // `local` and `appdata` stay unknown: what lies there on Linux (the Proton prefix,
            // saves and cache every larp folder shares) is never offered for deletion
            Env {
                larp_dir,
                documents: linux::user_dir("DOCUMENTS", "Documents"),
                desktop: linux::user_dir("DESKTOP", "Desktop"),
                temp: Some(std::env::temp_dir()),
                exe: std::env::current_exe().ok(),
                system: crate::paths::system_dirs(),
                known: known_folders(),
                profile: linux::home(),
                ..Env::default()
            }
        }
        #[cfg(not(target_os = "linux"))]
        Env::real_windows(larp_dir)
    }

    #[cfg(not(target_os = "linux"))]
    fn real_windows(larp_dir: PathBuf) -> Env {
        let profile = env_dir("USERPROFILE");
        let appdata = env_dir("APPDATA");
        Env {
            larp_dir,
            local: env_dir("LOCALAPPDATA"),
            documents: known_folder(Folder::Documents).or_else(|| profile.as_ref().map(|p| p.join("Documents"))),
            desktop: known_folder(Folder::Desktop).or_else(|| profile.as_ref().map(|p| p.join("Desktop"))),
            programs: known_folder(Folder::Programs)
                .or_else(|| appdata.as_ref().map(|a| a.join("Microsoft").join("Windows").join("Start Menu").join("Programs"))),
            temp: Some(std::env::temp_dir()),
            exe: std::env::current_exe().ok(),
            system: crate::paths::system_dirs(),
            known: known_folders(),
            appdata,
            profile,
        }
    }

    /// The user's own folders: never deleted, nor any folder above them.
    fn protected(&self) -> Vec<&Path> {
        [&self.profile, &self.local, &self.appdata, &self.documents, &self.desktop, &self.programs, &self.temp]
            .into_iter()
            .flatten()
            .chain(self.known.iter())
            .map(PathBuf::as_path)
            .collect()
    }
}

#[cfg(windows)]
enum Folder {
    Documents,
    Desktop,
    Programs,
}

/// A known folder of the user (Documents may be redirected to OneDrive, say).
#[cfg(windows)]
fn known_folder(which: Folder) -> Option<PathBuf> {
    use windows::Win32::UI::Shell::{FOLDERID_Desktop, FOLDERID_Documents, FOLDERID_Programs};
    known_folder_id(match which {
        Folder::Documents => &FOLDERID_Documents,
        Folder::Desktop => &FOLDERID_Desktop,
        Folder::Programs => &FOLDERID_Programs,
    })
}

#[cfg(windows)]
fn known_folder_id(id: &windows::core::GUID) -> Option<PathBuf> {
    // Windows does not take these from the environment: a run of the comparison tool must not get the
    // real ones
    #[cfg(test)]
    if crate::compare::stopped_clock().is_some() {
        return None;
    }
    use windows::Win32::System::Com::CoTaskMemFree;
    use windows::Win32::UI::Shell::{SHGetKnownFolderPath, KF_FLAG_DEFAULT};
    // SAFETY: `id` is a valid GUID; the returned string is freed with CoTaskMemFree once copied.
    unsafe {
        let p = SHGetKnownFolderPath(id, KF_FLAG_DEFAULT, None).ok()?;
        let s = p.to_string().ok();
        CoTaskMemFree(Some(p.0 as *const _));
        s.filter(|s| !s.is_empty()).map(PathBuf::from)
    }
}

/// The user's other well-known folders, from Windows and the environment.
#[cfg(windows)]
fn known_folders() -> Vec<PathBuf> {
    use windows::Win32::UI::Shell::{
        FOLDERID_Downloads, FOLDERID_Music, FOLDERID_Pictures, FOLDERID_Public, FOLDERID_PublicDesktop, FOLDERID_PublicDocuments,
        FOLDERID_PublicDownloads, FOLDERID_PublicMusic, FOLDERID_PublicPictures, FOLDERID_PublicVideos, FOLDERID_SavedGames,
        FOLDERID_SkyDrive, FOLDERID_Videos,
    };
    let ids = [
        &FOLDERID_Downloads,
        &FOLDERID_Music,
        &FOLDERID_Pictures,
        &FOLDERID_Videos,
        &FOLDERID_SavedGames,
        &FOLDERID_Public,
        &FOLDERID_PublicDesktop,
        &FOLDERID_PublicDocuments,
        &FOLDERID_PublicDownloads,
        &FOLDERID_PublicMusic,
        &FOLDERID_PublicPictures,
        &FOLDERID_PublicVideos,
        &FOLDERID_SkyDrive,
    ];
    let mut out: Vec<PathBuf> = ids.into_iter().filter_map(known_folder_id).collect();
    out.extend(["OneDrive", "OneDriveConsumer", "OneDriveCommercial", "PUBLIC"].into_iter().filter_map(env_dir));
    if let Some(profile) = env_dir("USERPROFILE") {
        out.extend(["Downloads", "Music", "Pictures", "Videos", "Saved Games", "OneDrive"].map(|d| profile.join(d)));
    }
    out
}

#[cfg(not(windows))]
fn known_folders() -> Vec<PathBuf> {
    use crate::linux;
    let user = ["DOWNLOAD", "MUSIC", "PICTURES", "VIDEOS", "PUBLICSHARE", "TEMPLATES", "PROJECTS"];
    let names = ["Downloads", "Music", "Pictures", "Videos", "Public", "Templates", "Projects"];
    let mut out: Vec<PathBuf> = user.iter().zip(names).filter_map(|(k, d)| linux::user_dir(k, d)).collect();
    out.extend(
        [linux::config_home(), linux::data_home(), linux::cache_home(), linux::data_root(), linux::cache_root()].into_iter().flatten(),
    );
    // the mounted drives themselves
    out.extend(["/home", "/mnt", "/media", "/run", "/srv", "/tmp"].map(PathBuf::from));
    out
}

// ---------------------------------------------------------------- path rules

/// `p` lowercased for comparing, without a `\\?\` prefix (a `\\?\UNC\` one stays).
fn key(p: &Path) -> PathBuf {
    let s = p.to_string_lossy();
    match s.strip_prefix(r"\\?\") {
        Some(rest) if !rest.to_ascii_uppercase().starts_with(r"UNC\") => crate::paths::lower_path(Path::new(rest)),
        _ => crate::paths::lower_path(p),
    }
}

/// `a` and `b` name the same path (case, trailing separators and a `\\?\` prefix aside), or both
/// exist and resolve to the same file (a short 8.3 name such as RUNNER~1 against the long one).
pub fn same_path(a: &Path, b: &Path) -> bool {
    if key(a) == key(b) {
        return true;
    }
    match (fs::canonicalize(a), fs::canonicalize(b)) {
        (Ok(ca), Ok(cb)) => key(&ca) == key(&cb),
        _ => false,
    }
}

/// `inner` lies inside `outer` or is it.
pub(crate) fn within(inner: &Path, outer: &Path) -> bool {
    key(inner).starts_with(key(outer))
}

/// Exists (a broken link too).
fn exists(p: &Path) -> bool {
    fs::symlink_metadata(p).is_ok()
}

fn real_dir(p: &Path) -> bool {
    fs::symlink_metadata(p).is_ok_and(|m| m.is_dir() && !m.file_type().is_symlink())
}

/// The game folder game-dir.txt of `larp` names, if any.
fn game_dir_of(larp: &Path) -> Option<PathBuf> {
    let s = crate::launch::game_dir_setting(larp);
    (!s.is_empty()).then(|| PathBuf::from(s))
}

/// Why `p` must not be deleted, or None. The cheap checks, without looking inside.
fn refusal(lang: &str, env: &Env, game: Option<&Path>, p: &Path) -> Option<String> {
    let shown = p.display().to_string();
    let err = |key: &str| Some(trf(lang, key, &[("p", &shown)]));
    if crate::common::is_link(p) {
        return err("err.uninst_link");
    }
    let parts = p.components().filter(|c| !matches!(c, Component::Prefix(_) | Component::RootDir)).count();
    if !p.is_absolute() || p.components().any(|c| matches!(c, Component::ParentDir)) || parts == 0 {
        return err("err.uninst_protected");
    }
    // the user's folders and everything above them (C:\Users, ...)
    if env.protected().into_iter().any(|u| within(u, p)) {
        return err("err.uninst_protected");
    }
    // Windows and Program Files, inside them and above them
    if env.system.iter().any(|s| within(p, s) || within(s, p)) {
        return err("err.uninst_protected");
    }
    if game.is_some_and(|g| within(p, g) || within(g, p)) || crate::paths::in_game_dir(p) {
        return err("err.uninst_game");
    }
    None
}

/// A larp folder as the launcher knows it: `bin\larp.exe`, a damaged one, a BUILD file or the
/// launcher's backup manifest. Never larp-more-better's folder.
fn recognised_larp(p: &Path) -> bool {
    !crate::lmb_dir::is_lmb_dir(p)
        && (crate::paths::is_larp_dir(p)
            || crate::paths::is_damaged_larp_dir(p)
            || p.join("BUILD.txt").is_file()
            || p.join("BUILD-LOCAL.txt").is_file()
            || p.join("bin").join("previous").join("manifest.json").is_file())
}

/// The top-level folders of a larp folder that larp, its release zips and the launcher write
/// (install.rs: the zip's `bin`, the user-data folders, the staging folder).
const LARP_DIRS: [&str; 7] = ["bin", "data", "cache", "mods", "mfg", "logs", crate::paths::STAGING];
/// Its top-level files: the release zips' and the launcher's (BUILD files, settings, game-dir.txt,
/// the lock file, the migration backup), larp's README/LICENSE, and larp's own `.cmd` files
/// (`Update-larp.cmd`, the `series-x`/`series-s` starters, `configure.cmd`). Any other `.cmd`
/// is the user's and stays.
const LARP_FILES: [&str; 19] = [
    "BUILD.txt",
    "BUILD-LOCAL.txt",
    "game-dir.txt",
    "options.ini",
    "options.ini.bak",
    "controls.ini",
    "controls.example.ini",
    "launcher-options.ini",
    "bindings.ini",
    "README.txt",
    "README.md",
    "LICENSE",
    "LICENSE.txt",
    "THIRD-PARTY-NOTICES.txt",
    "Update-larp.cmd",
    "series-x.cmd",
    "series-s.cmd",
    "configure.cmd",
    crate::joblock::LOCK_FILE,
];

/// Whether the top-level entry `name` of a larp folder is larp's or the launcher's own.
fn larp_entry(name: &str, is_dir: bool) -> bool {
    if is_dir {
        LARP_DIRS.iter().any(|d| d.eq_ignore_ascii_case(name))
    } else {
        LARP_FILES.iter().any(|f| f.eq_ignore_ascii_case(name))
    }
}

/// larp's own data root (`%LOCALAPPDATA%\larp`): one of its folders is in it.
fn recognised_root(p: &Path) -> bool {
    !crate::lmb_dir::is_lmb_dir(p) && LARP_ROOT_DIRS.iter().any(|d| p.join(d).is_dir())
}

// ---------------------------------------------------------------- inventory

#[derive(Serialize, Debug, Clone, Copy, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    /// The larp folder.
    Larp,
    /// `%LOCALAPPDATA%\larp`, larp's own data and cache root.
    LarpRoot,
    /// A first install's leftover `.<name>.larp-launcher-new` beside the larp folder.
    Staging,
    /// `%LOCALAPPDATA%\larp-launcher`: the build checkout.
    Build,
    /// `%APPDATA%\larp-launcher`: launcher.json and the download cache.
    State,
    /// `%LOCALAPPDATA%\local.larp.launcher`: the WebView2 data.
    Webview,
    /// `larp Launcher.lnk` on the Desktop or in the Start menu.
    Shortcut,
    /// The launcher's exe.
    Exe,
}

/// One thing the uninstaller can remove.
#[derive(Serialize, Debug, Clone, PartialEq)]
pub struct Item {
    pub kind: Kind,
    pub path: String,
    pub is_dir: bool,
    /// Why it is not removed (translated); the UI shows it, without a checkbox.
    pub refused: Option<String>,
    /// In use by the running launcher: removed after it closed.
    pub after_exit: bool,
    /// Holds saves (`data\`) or the launcher's pre-import backups (`backups\`).
    pub saves: bool,
    /// This launcher's exe is inside it.
    pub holds_exe: bool,
    /// Only larp's own entries in it go; the user's own files and the folder with them stay.
    pub only_own: bool,
}

#[derive(Serialize, Debug, Clone, PartialEq)]
pub struct Inventory {
    pub items: Vec<Item>,
    /// Where kept saves go: `<Documents>\larp Spielstände`.
    pub saves_root: Option<String>,
}

fn item(lang: &str, env: &Env, game: Option<&Path>, kind: Kind, p: &Path) -> Item {
    let is_dir = real_dir(p);
    let refused = match kind {
        Kind::Shortcut | Kind::Exe => None,
        _ => refusal(lang, env, game, p),
    };
    // the exe in a folder of the list (a launcher built in the build folder, say); a larp folder
    // is cleared entry by entry (`clear_larp`), so the exe stays there and only it waits
    let holds_exe = is_dir && env.exe.as_deref().is_some_and(|e| within(e, p));
    Item {
        kind,
        path: p.display().to_string(),
        is_dir,
        refused,
        after_exit: matches!(kind, Kind::Webview | Kind::Exe) || (holds_exe && !by_entries(env, kind, p)),
        saves: matches!(kind, Kind::Larp | Kind::LarpRoot) && kept_dirs(p).next().is_some(),
        holds_exe,
        only_own: by_entries(env, kind, p),
    }
}

/// Whether the item is cleared entry by entry: a larp folder anywhere but larp's own root
/// `%LOCALAPPDATA%\larp` may hold the user's own files beside larp (unpacked into a games
/// folder, say), which stay.
fn by_entries(env: &Env, kind: Kind, p: &Path) -> bool {
    kind == Kind::Larp && !env.local.as_ref().is_some_and(|l| same_path(&l.join(LARP_ROOT), p))
}

/// What exists of the list, in the order the dialog shows it. Nothing is written.
pub fn inventory(lang: &str, env: &Env) -> Inventory {
    let larp = env.larp_dir.as_path();
    let game = game_dir_of(larp);
    let game = game.as_deref();
    let mut items = Vec::new();
    let mut push = |kind: Kind, p: &Path, unknown: bool| {
        let mut it = item(lang, env, game, kind, p);
        if unknown && it.refused.is_none() {
            it.refused = Some(trf(lang, "err.uninst_unknown", &[("p", &it.path)]));
        }
        if !items.iter().any(|i: &Item| same_path(Path::new(&i.path), p)) {
            items.push(it);
        }
    };
    // on most PCs the larp folder is `%LOCALAPPDATA%\Larp`, which is larp's data root too: listed
    // once, as the larp folder when it is one, else as the data root
    let root = env.local.as_ref().map(|l| l.join(LARP_ROOT));
    let root_is_larp = root.as_deref().is_some_and(|r| same_path(r, larp));
    if exists(larp) && !larp.as_os_str().is_empty() && (!root_is_larp || recognised_larp(larp) || !recognised_root(larp)) {
        push(Kind::Larp, larp, !recognised_larp(larp) && !crate::common::is_link(larp));
    }
    if let Some(r) = root.as_deref().filter(|r| exists(r)) {
        push(Kind::LarpRoot, r, !recognised_root(r) && !crate::common::is_link(r));
    }
    for s in staging_leftovers(larp) {
        push(Kind::Staging, &s, false);
    }
    let fixed = [
        (Kind::Build, env.local.as_ref().map(|l| l.join(LAUNCHER_DIR))),
        (Kind::State, env.appdata.as_ref().map(|a| a.join(LAUNCHER_DIR))),
        (Kind::Webview, env.local.as_ref().map(|l| l.join(WEBVIEW_DIR))),
    ];
    for (kind, p) in fixed {
        if let Some(p) = p.filter(|p| exists(p)) {
            push(kind, &p, false);
        }
    }
    if let Some(exe) = env.exe.as_deref() {
        for dir in [&env.desktop, &env.programs].into_iter().flatten() {
            let lnk = dir.join(SHORTCUT);
            if fs::read(&lnk).ok().and_then(|b| lnk_target(&b)).is_some_and(|t| same_path(&t, exe)) {
                push(Kind::Shortcut, &lnk, false);
            }
        }
        if exe.is_file() {
            push(Kind::Exe, exe, false);
        }
    }
    Inventory { items, saves_root: env.documents.as_ref().map(|d| d.join(SAVES_DIR).display().to_string()) }
}

/// The first installs' leftovers beside the larp folder: `.<name>.larp-launcher-new` folders
/// with the launcher's marker in them (`install::is_own_new_dir`). Without it, never.
fn staging_leftovers(larp: &Path) -> Vec<PathBuf> {
    let Some(parent) = larp.parent().filter(|p| !p.as_os_str().is_empty()) else { return Vec::new() };
    let Ok(entries) = fs::read_dir(parent) else { return Vec::new() };
    let mut out: Vec<PathBuf> = entries
        .flatten()
        .filter(|e| {
            let n = e.file_name().to_string_lossy().to_lowercase();
            n.starts_with('.') && n.ends_with(crate::install::NEW_MARKER)
        })
        .map(|e| e.path())
        .filter(|p| crate::install::is_own_new_dir(p))
        .collect();
    out.sort();
    out
}

// ---------------------------------------------------------------- sizes and the deep check

/// Size of `p` in bytes, links not followed (a link counts nothing). Err `err.uninst_game` when
/// the game's exe is somewhere inside.
fn walk_size(lang: &str, p: &Path) -> Result<u64, String> {
    let Ok(m) = fs::symlink_metadata(p) else { return Ok(0) };
    if m.file_type().is_symlink() {
        return Ok(0);
    }
    if !m.is_dir() {
        if p.file_name().is_some_and(|n| n.to_string_lossy().eq_ignore_ascii_case(crate::paths::GAME_EXE)) {
            let shown = p.parent().unwrap_or(p).display().to_string();
            return Err(trf(lang, "err.uninst_game", &[("p", &shown)]));
        }
        return Ok(m.len());
    }
    let mut total = 0u64;
    if let Ok(entries) = fs::read_dir(p) {
        for e in entries.flatten() {
            total = total.saturating_add(walk_size(lang, &e.path())?);
        }
    }
    Ok(total)
}

#[derive(Serialize, Debug, Clone, PartialEq)]
pub struct Size {
    pub bytes: u64,
    /// The deep check refuses it (the game is inside).
    pub refused: Option<String>,
}

/// The size of the listed item `path` (and whether the deep check refuses it). Err for a path
/// that is not in the list.
pub fn size_of(lang: &str, env: &Env, path: &str) -> Result<Size, String> {
    let inv = inventory(lang, env);
    let it = inv
        .items
        .iter()
        .find(|i| same_path(Path::new(&i.path), Path::new(path)))
        .ok_or_else(|| trf(lang, "err.dir_not_found", &[("p", path)]))?;
    Ok(match walk_size(lang, Path::new(&it.path)) {
        Ok(bytes) => Size { bytes, refused: None },
        Err(e) => Size { bytes: 0, refused: Some(e) },
    })
}

// ---------------------------------------------------------------- deleting

/// Removes `p`: a link itself (never its target), a file (read-only too), a folder with all in
/// it. Goes on after a failure and returns the first one.
pub fn remove_tree(p: &Path) -> io::Result<()> {
    let m = match fs::symlink_metadata(p) {
        Ok(m) => m,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(()),
        Err(e) => return Err(e),
    };
    if m.file_type().is_symlink() {
        // a junction or folder symlink is a folder entry; a file symlink a file entry
        return fs::remove_dir(p).or_else(|_| fs::remove_file(p));
    }
    if m.is_dir() {
        let first = clear_dir(p, None).err();
        let r = fs::remove_dir(p);
        return match first {
            Some(e) => Err(e),
            None => r,
        };
    }
    remove_file(p, &m)
}

fn remove_file(p: &Path, m: &fs::Metadata) -> io::Result<()> {
    if m.permissions().readonly() {
        let mut perm = m.permissions();
        #[allow(clippy::permissions_set_readonly_false)]
        perm.set_readonly(false);
        let _ = fs::set_permissions(p, perm);
    }
    fs::remove_file(p)
}

/// Removes everything in the folder `dir` except `keep`; goes on after a failure.
fn clear_dir(dir: &Path, keep: Option<&Path>) -> io::Result<()> {
    let mut first = None;
    for e in fs::read_dir(dir)? {
        let r = e.and_then(|e| {
            let p = e.path();
            if keep.is_some_and(|k| same_path(k, &p)) {
                return Ok(());
            }
            remove_tree(&p)
        });
        if let Err(e) = r {
            first.get_or_insert(e);
        }
    }
    first.map_or(Ok(()), Err)
}

/// Removes the folder `p` that holds the larp folder's lock file `lock` (held by this job):
/// everything else first, then `unlock` lets go of the lock, then the lock file and the folder.
fn remove_holding_lock(p: &Path, lock: &Path, unlock: &mut dyn FnMut()) -> io::Result<()> {
    if !within(lock, p) {
        return remove_tree(p);
    }
    let r = if same_path(lock.parent().unwrap_or(p), p) {
        clear_dir(p, Some(lock))
    } else {
        // the lock lies deeper (the larp folder inside this one): let go of it first
        Ok(())
    };
    unlock();
    let r2 = remove_tree(p);
    r.and(r2)
}

/// Clears the larp folder `p` entry by entry: only larp's and the launcher's own top-level
/// entries (`larp_entry`) go, the lock file last, after `unlock`; the folder itself only when
/// nothing else is left. Returns the entries that stay (the user's own; `exe` is skipped, it is
/// removed after the launcher closed).
fn clear_larp(p: &Path, exe: Option<&Path>, unlock: &mut dyn FnMut()) -> (io::Result<()>, Vec<PathBuf>) {
    let lock = p.join(crate::joblock::LOCK_FILE);
    let mut first = None;
    let mut kept = Vec::new();
    match fs::read_dir(p) {
        Ok(entries) => {
            for e in entries.flatten() {
                let path = e.path();
                let name = e.file_name().to_string_lossy().into_owned();
                // a junction or symlink is never a folder here (`symlink_metadata`), so one
                // named like larp's folders (`mods`, `data`) does not match: it stays, listed
                let is_dir = fs::symlink_metadata(&path).is_ok_and(|m| m.is_dir());
                if same_path(&path, &lock) || exe.is_some_and(|x| same_path(x, &path)) {
                    continue;
                }
                if larp_entry(&name, is_dir) {
                    if let Err(e) = remove_tree(&path) {
                        first.get_or_insert(e);
                    }
                } else {
                    kept.push(path);
                }
            }
        }
        Err(e) => {
            first = Some(e);
        }
    }
    unlock();
    if let Err(e) = fs::remove_file(&lock) {
        if e.kind() != io::ErrorKind::NotFound {
            first.get_or_insert(e);
        }
    }
    if let Some(e) = first {
        return (Err(e), kept);
    }
    // only an empty folder goes (with the exe still inside it stays, see `run`)
    let empty = fs::read_dir(p).is_ok_and(|mut es| es.next().is_none());
    (if empty { fs::remove_dir(p) } else { Ok(()) }, kept)
}

/// The translated reason of a failed delete.
fn reason(lang: &str, e: &io::Error) -> String {
    // access denied, sharing violation, lock violation
    let in_use = e.kind() == io::ErrorKind::PermissionDenied || matches!(e.raw_os_error(), Some(5 | 32 | 33));
    trf(lang, if in_use { "err.uninst_in_use" } else { "err.uninst_remove" }, &[("e", &e.to_string())])
}

// ---------------------------------------------------------------- saves

/// The folders of a larp folder that "Spielstände behalten" keeps: the saves (`data\`) and
/// the launcher's pre-import backups (`backups\`, see `backup`), those that are real folders.
fn kept_dirs(larp: &Path) -> impl Iterator<Item = PathBuf> + '_ {
    ["data", crate::backup::BACKUPS_DIR].into_iter().map(|d| larp.join(d)).filter(|d| real_dir(d))
}

/// Copies the folder `src` to `dst` (links skipped: their targets are not the saves' own) and
/// checks every copied file against the original (size and sha256).
fn copy_verified(lang: &str, src: &Path, dst: &Path) -> Result<(), String> {
    let werr =
        |p: &Path, e: &dyn std::fmt::Display| trf(lang, "err.write_file", &[("file", &p.display().to_string()), ("e", &e.to_string())]);
    fs::create_dir_all(dst).map_err(|e| werr(dst, &e))?;
    let entries = fs::read_dir(src).map_err(|e| werr(src, &e))?;
    for e in entries {
        let e = e.map_err(|e| werr(src, &e))?;
        let (from, to) = (e.path(), dst.join(e.file_name()));
        let m = fs::symlink_metadata(&from).map_err(|e| werr(&from, &e))?;
        if m.file_type().is_symlink() {
            continue;
        }
        if m.is_dir() {
            copy_verified(lang, &from, &to)?;
        } else {
            crate::durable::copy_synced(&from, &to).map_err(|e| werr(&to, &e))?;
            let same = fs::metadata(&to).is_ok_and(|t| t.len() == m.len()) && sha256(&from).is_some() && sha256(&from) == sha256(&to);
            if !same {
                return Err(trf(lang, "err.uninst_verify", &[("file", &from.display().to_string())]));
            }
        }
    }
    Ok(())
}

fn sha256(p: &Path) -> Option<String> {
    crate::mods::sha256_file(p).ok()
}

enum Moved {
    Renamed,
    Copied,
}

/// `root\<stamp>`, or `root\<stamp> (2)`, ... when taken.
fn fresh_dest(root: &Path, stamp: &str) -> PathBuf {
    let mut d = root.join(stamp);
    let mut n = 2;
    while exists(&d) {
        d = root.join(format!("{stamp} ({n})"));
        n += 1;
    }
    d
}

/// Moves each kept folder (`data\`, `backups\`) of `sources` (folder, name to keep it under)
/// to `<root>\<stamp>\<name>\<folder name>`: a rename on one drive, else a verified copy and then the
/// original is deleted. All or nothing: on a failure what was moved goes back and Err says why;
/// the originals are deleted only once every copy is verified.
pub fn move_saves(lang: &str, sources: &[(PathBuf, String)], root: &Path, stamp: &str) -> Result<PathBuf, String> {
    let dest = fresh_dest(root, stamp);
    let werr =
        |p: &Path, e: &dyn std::fmt::Display| trf(lang, "err.write_file", &[("file", &p.display().to_string()), ("e", &e.to_string())]);
    fs::create_dir_all(&dest).map_err(|e| werr(&dest, &e))?;
    let mut done: Vec<(&Path, PathBuf, Moved)> = Vec::new();
    let mut failed = None;
    for (i, (src, name)) in sources.iter().enumerate() {
        let to = dest.join(name).join(src.file_name().unwrap_or_else(|| std::ffi::OsStr::new("data")));
        let r = (|| {
            #[cfg(test)]
            if hooks::FAIL_SAVES_AT.with(|c| c.get()) == Some(i) {
                return Err("injected failure".to_string());
            }
            let _ = i;
            fs::create_dir_all(dest.join(name)).map_err(|e| werr(&dest.join(name), &e))?;
            #[cfg(test)]
            let force_copy = hooks::FORCE_COPY.with(|c| c.get());
            #[cfg(not(test))]
            let force_copy = false;
            if !force_copy && crate::install::same_volume(src, &dest) && fs::rename(src, &to).is_ok() {
                return Ok(Moved::Renamed);
            }
            copy_verified(lang, src, &to).map(|_| Moved::Copied)
        })();
        match r {
            Ok(m) => done.push((src.as_path(), to, m)),
            Err(e) => {
                failed = Some(e);
                break;
            }
        }
    }
    if let Some(e) = failed {
        // back where they were; the copies go
        let mut all_back = true;
        for (src, to, m) in done.iter().rev() {
            if matches!(m, Moved::Renamed) && fs::rename(to, src).is_err() {
                all_back = false;
            }
        }
        if all_back {
            let _ = remove_tree(&dest);
            return Err(e);
        }
        return Err(trf(lang, "err.uninst_saves_kept", &[("e", &e), ("p", &dest.display().to_string())]));
    }
    for (src, _, m) in &done {
        if matches!(m, Moved::Copied) {
            // best effort: the folder around it is deleted next anyway
            let _ = remove_tree(src);
        }
    }
    Ok(dest)
}

// ---------------------------------------------------------------- the uninstall

#[derive(Serialize, Debug, Clone, PartialEq)]
pub struct Failure {
    pub path: String,
    pub reason: String,
}

#[derive(Debug, Default)]
pub struct Outcome {
    /// Where the saves went.
    pub saves_dir: Option<PathBuf>,
    /// What could not be removed, and why.
    pub failures: Vec<Failure>,
    /// What the cleanup script removes after the launcher closed.
    pub after_exit: Vec<PathBuf>,
    /// Folders the cleanup script removes after the launcher closed only when they are empty
    /// then (a larp folder that still held the exe).
    pub after_exit_empty: Vec<PathBuf>,
    /// What stays on purpose, and why: the user's own files in a larp folder, a `launcher.json`
    /// beside the exe.
    pub kept: Vec<Failure>,
    pub removed: Vec<PathBuf>,
}

/// The order things are removed in: the small ones first, the launcher's own last.
fn rank(k: Kind) -> u8 {
    match k {
        Kind::Shortcut => 0,
        Kind::Staging => 1,
        Kind::Larp => 2,
        Kind::LarpRoot => 3,
        Kind::Build => 4,
        Kind::State => 5,
        Kind::Webview => 6,
        Kind::Exe => 7,
    }
}

/// Uninstalls the items of `chosen` (paths from the dialog; only those also in a fresh
/// `inventory` count): moves the saves first when `keep_saves` (`<stamp>` names their folder),
/// then removes the rest, goes on after a failure and lists it. `unlock` lets go of the larp
/// folder's lock file right before that file is deleted. Err: nothing was deleted (larp runs,
/// the saves could not be moved).
pub fn run(
    lang: &str,
    env: &Env,
    chosen: &[String],
    keep_saves: bool,
    stamp: &str,
    unlock: &mut dyn FnMut(),
    on_line: &dyn Fn(&str),
) -> Result<Outcome, String> {
    if crate::install::larp_running() {
        return Err(crate::procs::running_text(lang).to_string());
    }
    let inv = inventory(lang, env);
    let mut out = Outcome::default();
    let mut todo: Vec<&Item> = Vec::new();
    for it in inv.items.iter().filter(|i| chosen.iter().any(|c| same_path(Path::new(c), Path::new(&i.path)))) {
        // the deep check: the game must not be anywhere inside a folder
        let refused = it.refused.clone().or_else(|| if it.is_dir { walk_size(lang, Path::new(&it.path)).err() } else { None });
        match refused {
            Some(reason) => {
                on_line(&trf(lang, "msg.uninst_failed", &[("p", &it.path), ("e", &reason)]));
                out.failures.push(Failure { path: it.path.clone(), reason });
            }
            None => todo.push(it),
        }
    }
    todo.sort_by_key(|i| rank(i.kind));
    if keep_saves {
        let mut sources: Vec<(PathBuf, String)> = Vec::new();
        for it in todo.iter().filter(|i| i.saves) {
            let dirs: Vec<PathBuf> = kept_dirs(Path::new(&it.path)).filter(|d| !sources.iter().any(|(s, _)| same_path(s, d))).collect();
            if dirs.is_empty() {
                continue;
            }
            let base = Path::new(&it.path).file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| "larp".into());
            let mut name = base.clone();
            let mut n = 2;
            while sources.iter().any(|(_, s)| s.eq_ignore_ascii_case(&name)) {
                name = format!("{base} ({n})");
                n += 1;
            }
            // the saves and the backups of one larp folder go under the same name
            sources.extend(dirs.into_iter().map(|d| (d, name.clone())));
        }
        if !sources.is_empty() {
            let root = env.documents.as_ref().map(|d| d.join(SAVES_DIR));
            let root = root.ok_or_else(|| trf(lang, "err.uninst_saves", &[("e", tr(lang, "err.uninst_no_documents"))]))?;
            on_line(&trf(lang, "msg.uninst_saves", &[("p", &root.display().to_string())]));
            let dest = move_saves(lang, &sources, &root, stamp).map_err(|e| trf(lang, "err.uninst_saves", &[("e", &e)]))?;
            on_line(&trf(lang, "msg.uninst_saves_done", &[("p", &dest.display().to_string())]));
            out.saves_dir = Some(dest);
        }
    }
    let lock = env.larp_dir.join(crate::joblock::LOCK_FILE);
    let exe_chosen = todo.iter().any(|i| i.kind == Kind::Exe);
    // folders that go whole (after exit, if the exe is in one): what is in them goes too
    let whole: Vec<PathBuf> = todo.iter().filter(|i| i.is_dir && !i.only_own).map(|i| PathBuf::from(&i.path)).collect();
    for it in todo {
        let p = Path::new(&it.path);
        if it.after_exit {
            on_line(&trf(lang, "msg.uninst_later", &[("p", &it.path)]));
            out.after_exit.push(p.to_path_buf());
            if it.kind == Kind::Exe {
                // a `launcher.json` beside the exe may be anyone's (a portable setup, another
                // program): it stays; the launcher's own is in %APPDATA%\larp-launcher
                let beside = p.with_file_name(OLD_STATE_FILE);
                let goes = whole.iter().any(|w| within(&beside, w));
                if beside.is_file() && !goes && !out.kept.iter().any(|k| same_path(Path::new(&k.path), &beside)) {
                    let shown = beside.display().to_string();
                    let why = tr(lang, "err.uninst_kept_state").to_string();
                    on_line(&trf(lang, "msg.uninst_kept", &[("p", &shown), ("e", &why)]));
                    out.kept.push(Failure { path: shown, reason: why });
                }
            }
            continue;
        }
        on_line(&trf(lang, "msg.uninst_removing", &[("p", &it.path)]));
        let r = if it.only_own {
            let exe = env.exe.as_deref().filter(|_| it.holds_exe);
            let (r, kept) = clear_larp(p, exe, unlock);
            for k in kept {
                let shown = k.display().to_string();
                let why = tr(lang, "err.uninst_foreign").to_string();
                on_line(&trf(lang, "msg.uninst_kept", &[("p", &shown), ("e", &why)]));
                out.kept.push(Failure { path: shown, reason: why });
            }
            // the exe kept it from going: once the exe is gone after exit, it goes if empty
            if r.is_ok() && it.holds_exe && exe_chosen && exists(p) {
                out.after_exit_empty.push(p.to_path_buf());
            }
            r
        } else {
            remove_holding_lock(p, &lock, unlock)
        };
        match r {
            Ok(()) if exists(p) => {}
            Ok(()) => {
                on_line(&trf(lang, "msg.uninst_removed", &[("p", &it.path)]));
                out.removed.push(p.to_path_buf());
            }
            // launcher.json is the running launcher's: what is left goes after it closed
            Err(_) if it.kind == Kind::State => {
                on_line(&trf(lang, "msg.uninst_later", &[("p", &it.path)]));
            }
            Err(e) => {
                let why = reason(lang, &e);
                on_line(&trf(lang, "msg.uninst_failed", &[("p", &it.path), ("e", &why)]));
                out.failures.push(Failure { path: it.path.clone(), reason: why });
            }
        }
        // the launcher may write launcher.json again until it closes: the script removes it then
        if it.kind == Kind::State {
            out.after_exit.push(p.to_path_buf());
        }
    }
    Ok(out)
}

// ---------------------------------------------------------------- the cleanup script

/// `s` as a PowerShell single-quoted string: every quote character PowerShell reads as a single
/// quote (also the typographic ones) is doubled, nothing else is special there.
pub fn ps_quote(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 2);
    out.push('\'');
    for c in s.chars() {
        if matches!(c, '\'' | '\u{2018}' | '\u{2019}' | '\u{201A}' | '\u{201B}') {
            out.push(c);
        }
        out.push(c);
    }
    out.push('\'');
    out
}

/// A path the script may name: absolute, no `..`, no control characters.
fn script_safe(p: &Path) -> bool {
    let s = p.to_string_lossy();
    p.is_absolute() && !p.components().any(|c| matches!(c, Component::ParentDir)) && !s.chars().any(char::is_control)
}

/// The cleanup script: waits until the launcher (`pid`) has exited, then deletes exactly
/// `paths` (a folder with all in it; a link inside is removed itself, never followed: .NET
/// Framework's recursive Directory.Delete refuses junctions), retrying for half a minute while
/// something is still in use, then the folders of `empty_dirs`, each only when it is empty by then, then deletes itself.
/// Paths `script_safe` refuses are left out. Windows PowerShell 5.1; to be saved as
/// UTF-8 with a BOM.
pub fn cleanup_script(pid: u32, paths: &[PathBuf], empty_dirs: &[PathBuf]) -> String {
    let quoted = |ps: &[PathBuf]| -> Vec<String> {
        ps.iter().filter(|p| script_safe(p)).map(|p| format!("  {}", ps_quote(&p.to_string_lossy()))).collect()
    };
    let list = quoted(paths);
    let empty = quoted(empty_dirs);
    let lines = [
        "# larp Launcher uninstall: deletes what the launcher used while it ran, after it closed.".to_string(),
        "# Only the paths listed here are deleted; then this script deletes itself.".to_string(),
        "$ErrorActionPreference = 'SilentlyContinue'".to_string(),
        "$paths = @(".to_string(),
        list.join(",\r\n"),
        ")".to_string(),
        "# folders removed only when they are empty by then".to_string(),
        "$emptyDirs = @(".to_string(),
        empty.join(",\r\n"),
        ")".to_string(),
        "# a link (junction, symlink) is removed itself, never followed".to_string(),
        "function Remove-Tree([string]$p) {".to_string(),
        "  $item = Get-Item -LiteralPath $p -Force".to_string(),
        "  if ($null -eq $item) { return }".to_string(),
        "  if ($item.Attributes -band [System.IO.FileAttributes]::ReparsePoint) {".to_string(),
        "    try { if ($item.PSIsContainer) { [System.IO.Directory]::Delete($p, $false) } else { [System.IO.File]::Delete($p) } } catch {}"
            .to_string(),
        "    return".to_string(),
        "  }".to_string(),
        "  if ($item.PSIsContainer) {".to_string(),
        "    foreach ($c in @([System.IO.Directory]::EnumerateFileSystemEntries($p))) { Remove-Tree $c }".to_string(),
        "    try { [System.IO.Directory]::Delete($p, $false) } catch {}".to_string(),
        "  } else {".to_string(),
        "    try { $item.Attributes = 'Normal'; [System.IO.File]::Delete($p) } catch {}".to_string(),
        "  }".to_string(),
        "}".to_string(),
        format!("Wait-Process -Id {pid}"),
        "for ($try = 0; $try -lt 15 -and $paths.Count -gt 0; $try++) {".to_string(),
        "  if ($try -gt 0) { Start-Sleep -Seconds 2 }".to_string(),
        "  $left = @()".to_string(),
        "  foreach ($p in $paths) {".to_string(),
        "    Remove-Tree $p".to_string(),
        "    if (Test-Path -LiteralPath $p) { $left += $p }".to_string(),
        "  }".to_string(),
        "  $paths = $left".to_string(),
        "}".to_string(),
        "foreach ($d in $emptyDirs) { try { [System.IO.Directory]::Delete($d, $false) } catch {} }".to_string(),
        "Remove-Item -LiteralPath $PSCommandPath -Force".to_string(),
    ];
    let mut s = lines.join("\r\n");
    s.push_str("\r\n");
    s
}

/// Writes the cleanup script for `paths` into `temp` and starts it hidden and detached; it waits
/// for this process to exit. Returns the script's path.
pub fn start_cleanup(temp: &Path, paths: &[PathBuf], empty_dirs: &[PathBuf]) -> io::Result<PathBuf> {
    let pid = std::process::id();
    let script = temp.join(format!("larp-launcher-uninstall-{pid}.ps1"));
    let mut bytes = "\u{feff}".as_bytes().to_vec();
    bytes.extend_from_slice(cleanup_script(pid, paths, empty_dirs).as_bytes());
    crate::durable::write_atomic(&script, &bytes)?;
    spawn_hidden(&script)?;
    Ok(script)
}

#[cfg(windows)]
fn spawn_hidden(script: &Path) -> io::Result<()> {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    const CREATE_NEW_PROCESS_GROUP: u32 = 0x0000_0200;
    // the system's own PowerShell, never one found on PATH
    let ps = env_dir("SystemRoot")
        .unwrap_or_else(|| PathBuf::from(r"C:\Windows"))
        .join("System32")
        .join("WindowsPowerShell")
        .join("v1.0")
        .join("powershell.exe");
    std::process::Command::new(ps)
        .args(["-NoProfile", "-NonInteractive", "-ExecutionPolicy", "Bypass", "-WindowStyle", "Hidden", "-File"])
        .arg(script)
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .creation_flags(CREATE_NO_WINDOW | CREATE_NEW_PROCESS_GROUP)
        .spawn()
        .map(|_| ())
}

#[cfg(not(windows))]
fn spawn_hidden(_script: &Path) -> io::Result<()> {
    Err(io::Error::other("not supported here"))
}

// ---------------------------------------------------------------- shortcuts

fn u16_at(b: &[u8], at: usize) -> Option<usize> {
    Some(u16::from_le_bytes(b.get(at..at + 2)?.try_into().ok()?) as usize)
}

fn u32_at(b: &[u8], at: usize) -> Option<usize> {
    Some(u32::from_le_bytes(b.get(at..at + 4)?.try_into().ok()?) as usize)
}

/// A NUL-terminated string at `at`: UTF-16 or (`wide` false) 8-bit, read as Latin-1, so a
/// non-ASCII path in the ANSI field never matches by accident.
fn cstr_at(b: &[u8], at: usize, wide: bool) -> Option<String> {
    if wide {
        let mut units = Vec::new();
        let mut i = at;
        loop {
            let u = u16::from_le_bytes(b.get(i..i + 2)?.try_into().ok()?);
            if u == 0 {
                break;
            }
            units.push(u);
            i += 2;
        }
        Some(String::from_utf16_lossy(&units))
    } else {
        let end = at + b.get(at..)?.iter().position(|&c| c == 0)?;
        Some(b[at..end].iter().map(|&c| c as char).collect())
    }
}

/// The local target path of a `.lnk` file (MS-SHLLINK: the LinkInfo's local base path plus its
/// common path suffix, Unicode when stored). None when it is no shell link or has no local path.
pub fn lnk_target(b: &[u8]) -> Option<PathBuf> {
    const CLSID: [u8; 16] = [0x01, 0x14, 0x02, 0, 0, 0, 0, 0, 0xC0, 0, 0, 0, 0, 0, 0, 0x46];
    if u32_at(b, 0)? != 0x4C || b.get(4..20)? != CLSID {
        return None;
    }
    let flags = u32_at(b, 0x14)?;
    let mut pos = 0x4C;
    if flags & 0x1 != 0 {
        pos += 2 + u16_at(b, pos)?;
    }
    if flags & 0x2 == 0 {
        return None;
    }
    let li = pos;
    let header = u32_at(b, li + 4)?;
    let li_flags = u32_at(b, li + 8)?;
    if li_flags & 0x1 == 0 {
        return None; // no local path (a network target)
    }
    let (base, suffix) = if header >= 0x24 {
        (cstr_at(b, li + u32_at(b, li + 28)?, true)?, cstr_at(b, li + u32_at(b, li + 32)?, true)?)
    } else {
        (cstr_at(b, li + u32_at(b, li + 16)?, false)?, cstr_at(b, li + u32_at(b, li + 24)?, false)?)
    };
    (!base.is_empty()).then(|| PathBuf::from(base + &suffix))
}

#[cfg(test)]
#[path = "uninstall_tests.rs"]
mod tests;
