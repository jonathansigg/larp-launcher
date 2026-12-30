//! larp-more-better, a second engine beside larp (issue #15). It has its own launcher for setup and
//! settings; this module only installs and updates its release zip in a folder of its own, starts
//! it and copies its saves. It never writes anything that `release-manifest.json` does not name, and
//! never replaces or removes what is the user's, even if the manifest names it. The release is for
//! Windows; what Linux needs besides is in `lmb_linux` and `lmb_tools`.

use crate::i18n::{tr, trf};
use crate::lmb_dir::{is_lmb_dir, manifest_of, parse_manifest, EXE, MANIFEST, PLAN, PREVIOUS};
use crate::mods::write_err;
use crate::releases::Asset;
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;
use std::fs;
use std::io::{self, Read};
use std::path::{Path, PathBuf};

pub(crate) const BACKUPS: &str = "launcher-backups";
/// The folder in a backup for a data folder outside of the install.
pub(crate) const MOVED_DATA: &str = "LARP_DATA_DIR";
/// The folder in `PREVIOUS` with the replaced files.
const KEPT: &str = "files";
/// Held by their launcher while it starts the game, changes saves or updates itself.
pub const START_LOCK: &str = ".launcher-start.lock";
/// Held by their setup and updater. One that is not empty is an older setup at work.
pub const SETUP_LOCK: &str = "moonshot-setup.lock";
/// The journal of their own updater: there while an update waits for its end.
const THEIR_UPDATE: &str = ".launcher-update";
/// What their updater keeps for its "previous version" button.
const THEIR_ROLLBACK: &str = ".update-rollback";

/// First path parts that are the user's or what their setup made (their updater's
/// `is_protected_user_path`, and the settings files beside it).
const USERS: [&str; 24] = [
    "data",
    "saves",
    "mods",
    "mfg",
    "packs",
    "shaders",
    "cache",
    "logs",
    "reports",
    "settings-backup",
    "settings.ini",
    "controls.ini",
    "bindings.ini",
    "options.ini",
    "env.ini",
    "game-dir.txt",
    "larp.exe",
    "larp-game-dir.txt",
    "larp-hosted-legacy.json",
    "larp_hal.dll",
    "larp_runtime.dll",
    "moonshot-setup.json",
    SETUP_LOCK,
    BACKUPS,
];
/// The same as beginnings of the first part. A dot: working files, theirs and ours.
const USERS_START: [&str; 5] = [".", "cache-", "lmb.toml", "larp-manifest.", "native"];
/// The user's own additions in `bin`, by the beginning of the second part.
const USERS_BIN: [&str; 11] =
    ["dlssnr", "mfg", "sm86", "xinput1_4.dll", "vise", "vicehook.dll", "plugins", "scripts", "mods", "dxgi.dll", "d3d12.dll"];

/// The version installed in `dir`; None when larp-more-better is not there, or only a part of it.
pub fn installed_version(dir: &Path) -> Option<String> {
    let whole = plan_of(dir).is_ok_and(|p| p.is_none_or(|p| settled(dir, &p)));
    if !whole || !dir.join(EXE).is_file() {
        return None;
    }
    manifest_of(dir).map(|m| m.version)
}

/// Whether their setup has run, so `--play` can start the game.
pub fn ready(dir: &Path) -> bool {
    dir.join("larp.exe").is_file()
}

/// A release that `install_zip` can take, with its zip.
#[derive(Debug, Clone, PartialEq)]
pub struct Release {
    pub version: String,
    pub prerelease: bool,
    /// When it was published, as GitHub gives it (ISO 8601).
    pub published: String,
    pub asset: Asset,
}

/// The first version whose zip has the manifest `install_zip` needs; upstream's source also has
/// the setup tools that Linux needs (`lmb_tools`) only since then.
pub const FIRST: &str = "0.9.0";

/// What the release list has for us.
#[derive(Debug, Default, PartialEq)]
pub struct Releases {
    /// The highest version first, pre-releases among them.
    pub list: Vec<Release>,
    /// There are versions before `FIRST` as well, which are left out.
    pub older: bool,
}

#[derive(Deserialize)]
struct RawRelease {
    tag_name: String,
    #[serde(default)]
    draft: bool,
    #[serde(default)]
    prerelease: bool,
    #[serde(default)]
    published_at: Option<String>,
    #[serde(default)]
    assets: Vec<RawAsset>,
}

#[derive(Deserialize)]
struct RawAsset {
    name: String,
    #[serde(default)]
    size: u64,
    #[serde(default)]
    browser_download_url: String,
    #[serde(default)]
    digest: Option<String>,
}

/// A version to compare: its numbers, and whether it is a final one, which comes after its
/// pre-releases. Any other suffix (`-hotfix`) does not count.
fn rank(version: &str) -> (Vec<u64>, bool) {
    let (core, suffix) = version.trim_start_matches('v').split_once(['-', '+']).unwrap_or((version.trim_start_matches('v'), ""));
    let suffix = suffix.to_ascii_lowercase();
    let early = ["alpha", "beta", "rc", "pre", "dev", "nightly", "test", "experimental"].iter().any(|s| suffix.starts_with(s));
    (core.split('.').map(|p| p.parse().unwrap_or(0)).collect(), !early)
}

/// Whether `latest` is a higher version than `installed`.
pub fn newer(latest: &str, installed: &str) -> bool {
    rank(latest) > rank(installed)
}

/// The releases from `FIRST` on that have their zip and a sha256, from GitHub's release list. Of
/// equal versions (a hotfix) the newer release comes first, as GitHub lists them.
pub fn releases(json: &str) -> Releases {
    let raw: Vec<RawRelease> = serde_json::from_str(json).unwrap_or_default();
    let (new, old): (Vec<_>, Vec<_>) = raw.into_iter().filter(|r| !r.draft).partition(|r| rank(&r.tag_name).0 >= rank(FIRST).0);
    let zip = |r: RawRelease| {
        let version = r.tag_name.trim_start_matches('v').to_string();
        let names = [format!("LarpMoreBetter-{version}.zip"), format!("LarpMoreBetter-v{version}.zip")];
        let a = r.assets.into_iter().find(|a| names.contains(&a.name))?;
        let sha256 = a.digest.as_deref().and_then(|d| d.strip_prefix("sha256:")).map(str::to_ascii_lowercase)?;
        let asset = Asset { name: a.name, url: a.browser_download_url, size: a.size, sha256: Some(sha256) };
        // a suffix such as `-rc1` counts too, if the mark was forgotten
        let prerelease = r.prerelease || !rank(&version).1;
        Some(Release { version, prerelease, published: r.published_at.unwrap_or_default(), asset })
    };
    let mut list: Vec<Release> = new.into_iter().filter_map(zip).collect();
    list.sort_by_key(|r| std::cmp::Reverse(rank(&r.version)));
    Releases { list, older: !old.is_empty() }
}

impl Releases {
    /// The newest one, of the pre-releases too if `test`.
    pub fn latest(&self, test: bool) -> Option<&Release> {
        self.list.iter().find(|r| test || !r.prerelease)
    }

    /// The one of this version.
    pub fn get(&self, version: &str) -> Option<&Release> {
        self.list.iter().find(|r| crate::releases::same_tag(&r.version, version))
    }
}

/// Whether `latest` is offered as an update of `installed`: it is newer, and the user did not
/// choose the installed version over a newer one themself (`chosen`). A choice of another version
/// is over: larp-more-better was updated since.
pub fn update_offered(latest: &str, installed: &str, chosen: Option<&str>) -> bool {
    newer(latest, installed) && chosen != Some(installed)
}

/// The one of the `taken` folders that `dir` is, lies in or contains.
fn overlap<'a>(dir: &Path, taken: &'a [PathBuf]) -> Option<&'a PathBuf> {
    let key = |p: &Path| PathBuf::from(crate::source::install_key(p));
    let d = key(dir);
    taken.iter().find(|t| {
        let t = key(t);
        d.starts_with(&t) || t.starts_with(&d)
    })
}

/// `dir` may take an install: new, empty (but for lock files and our backups) or already
/// larp-more-better's, and apart from the `taken` folders and every larp folder.
pub fn check_target(lang: &str, dir: &Path, taken: &[PathBuf]) -> Result<(), String> {
    let shown = dir.display().to_string();
    let err = |key: &str| Err(trf(lang, key, &[("p", &shown)]));
    if !dir.is_absolute() {
        return err("err.target_relative");
    }
    if dir.ancestors().any(|a| crate::paths::is_larp_dir(a) || crate::paths::is_damaged_larp_dir(a)) {
        return err("err.lmb_larp_dir");
    }
    if let Some(t) = overlap(dir, taken) {
        return Err(trf(lang, "err.lmb_overlap", &[("p", &shown), ("q", &t.display().to_string())]));
    }
    // our own exe has the name of theirs
    let own_folder = std::env::current_exe().ok().and_then(|e| e.parent().map(Path::to_path_buf));
    if own_folder.is_some_and(|f| crate::uninstall::same_path(&f, dir)) {
        return err("err.lmb_not_empty");
    }
    if is_lmb_dir(dir) {
        return Ok(());
    }
    crate::paths::check_place(lang, dir, &crate::paths::system_dirs())?;
    let ours = |n: &str| [crate::joblock::LOCK_FILE, BACKUPS, PREVIOUS, START_LOCK, SETUP_LOCK].contains(&n);
    match fs::read_dir(dir) {
        Ok(mut entries) => {
            let empty = entries.all(|e| e.is_ok_and(|e| ours(&e.file_name().to_string_lossy())));
            if empty {
                Ok(())
            } else {
                err("err.lmb_not_empty")
            }
        }
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(()),
        Err(_) => err("err.lmb_not_empty"),
    }
}

/// Whether a program from the folder `dir` runs, whatever its name; true when Windows does not
/// say which programs run.
#[cfg(windows)]
fn running_in(dir: &Path) -> bool {
    use windows::core::PWSTR;
    use windows::Win32::Foundation::CloseHandle;
    use windows::Win32::System::ProcessStatus::EnumProcesses;
    use windows::Win32::System::Threading::{
        OpenProcess, QueryFullProcessImageNameW, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION,
    };
    let mut pids = vec![0u32; 1024];
    let count = loop {
        let size = (pids.len() * 4) as u32;
        let mut used = 0;
        // SAFETY: `size` is the buffer's size in bytes
        if unsafe { EnumProcesses(pids.as_mut_ptr(), size, &mut used) }.is_err() {
            return true;
        }
        if used < size {
            break used as usize / 4;
        }
        pids.resize(pids.len() * 2, 0);
    };
    let image = |pid: u32| -> Option<String> {
        let mut buf = vec![0u16; 32 * 1024];
        let mut len = buf.len() as u32;
        // SAFETY: the handle is closed right after, `len` is the buffer's length
        unsafe {
            let process = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
            let r = QueryFullProcessImageNameW(process, PROCESS_NAME_WIN32, PWSTR(buf.as_mut_ptr()), &mut len);
            let _ = CloseHandle(process);
            r.ok()?;
        }
        Some(String::from_utf16_lossy(&buf[..len as usize]))
    };
    let key = |p: &Path| crate::source::install_key(p);
    let dir = key(dir);
    pids[..count].iter().filter_map(|p| image(*p)).any(|p| Path::new(&key(Path::new(&p))).starts_with(&dir))
}

/// Whether larp-more-better works in the folder `dir`: a program from it, the game or a setup tool
/// runs, or Proton is about to start one.
#[cfg(target_os = "linux")]
fn running_in(dir: &Path) -> bool {
    crate::lmb_tools::started() || crate::lmb_linux::running_in(Path::new("/proc"), dir)
}

/// Err while larp-more-better must not be changed: one of its programs runs (its window, the
/// setup's tools, the game) or an update of its own waits for its end.
pub fn check_idle(lang: &str, dir: &Path) -> Result<(), String> {
    if running_in(dir) {
        return Err(tr(lang, "err.lmb_busy").into());
    }
    if dir.join(THEIR_UPDATE).exists() {
        return Err(tr(lang, "err.lmb_pending").into());
    }
    Ok(())
}

/// Takes their lock files `names` in `dir` as their launcher does, so that it waits for us; Err
/// while it holds one for longer than a moment. Dropping the files lets go.
pub fn lock(lang: &str, dir: &Path, names: &[&str]) -> Result<Vec<fs::File>, String> {
    let take = |name: &&str| {
        let path = dir.join(name);
        let fail = |e: io::Error| write_err(lang, &path, &e);
        let file = fs::OpenOptions::new().read(true).write(true).create(true).truncate(false).open(&path).map_err(fail)?;
        // on Linux a program started by another thread holds a copy of every open file until it
        // runs, so a lock just let go of can seem held for a moment
        let mut tries = 0;
        loop {
            match file.try_lock() {
                Ok(()) => break,
                Err(fs::TryLockError::WouldBlock) if tries < 10 => {
                    tries += 1;
                    std::thread::sleep(std::time::Duration::from_millis(20));
                }
                Err(fs::TryLockError::WouldBlock) => return Err(tr(lang, "err.lmb_busy").into()),
                Err(fs::TryLockError::Error(e)) => return Err(fail(e)),
            }
        }
        if *name == SETUP_LOCK && file.metadata().map_err(fail)?.len() > 0 {
            return Err(tr(lang, "err.lmb_busy").into());
        }
        Ok(file)
    };
    names.iter().map(take).collect()
}

fn is_users(rel: &str) -> bool {
    let rel = rel.to_ascii_lowercase();
    let mut parts = rel.split('/');
    let first = parts.next().unwrap_or("");
    let second = parts.next().unwrap_or("");
    USERS.contains(&first)
        || USERS_START.iter().any(|s| first.starts_with(s))
        || first == "bin" && (USERS_BIN.iter().any(|s| second.starts_with(s)) || second.starts_with("reshade") || second.contains(".addon"))
        || rel.split('/').any(is_achievements)
}

fn is_achievements(name: &str) -> bool {
    ["achievements.", "achievements-", "achievement-"].iter().any(|s| name.starts_with(s))
}

/// How to undo an install: the files it moves to `PREVIOUS`, the files and folders it adds.
#[derive(Serialize, Deserialize, Default)]
struct Plan {
    /// The version it replaces; None: a first install.
    from: Option<String>,
    old: Vec<String>,
    new: Vec<String>,
    dirs: Vec<String>,
}

/// The plan of an install that did not finish. Err: there is one, but it cannot be read.
fn plan_of(dir: &Path) -> io::Result<Option<Plan>> {
    match fs::read(dir.join(PREVIOUS).join(PLAN)) {
        Ok(bytes) => Ok(Some(serde_json::from_slice(&bytes)?)),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(e),
    }
}

/// Whether the unfinished install of `plan` is over: another version than the one it replaces is
/// there. The manifest goes in last, so either all of ours is in place or larp-more-better was
/// updated since (by its own updater, say); the kept files no longer belong to it.
fn settled(dir: &Path, plan: &Plan) -> bool {
    manifest_of(dir).is_some_and(|m| Some(&m.version) != plan.from.as_ref())
}

/// Removes the folder `dir` if there are no files in it, only folders.
fn remove_empty(dir: &Path) -> io::Result<()> {
    for e in fs::read_dir(dir)? {
        let e = e?;
        // a file or link in it: `remove_dir` below says that it is not empty
        if e.file_type()?.is_dir() {
            remove_empty(&e.path())?;
        }
    }
    fs::remove_dir(dir)
}

/// Whether a link at or above `target` would let a write leave `dir`.
pub(crate) fn linked(dir: &Path, target: &Path) -> bool {
    target.ancestors().take_while(|a| *a != dir).any(crate::common::is_link)
}

/// Undoes an install that did not finish. What cannot go back stays in `PREVIOUS`, with the
/// plan, for the next try. `earlier`: one of an earlier run, after which the user may have
/// used the folder: nothing that may be theirs is removed, and nothing at all is undone when
/// it is `settled`.
fn restore(lang: &str, dir: &Path, earlier: bool) -> Result<(), String> {
    let previous = dir.join(PREVIOUS);
    let unread = |e: io::Error| trf(lang, "err.read_file", &[("file", &previous.join(PLAN).display().to_string()), ("e", &e.to_string())]);
    let Some(plan) = plan_of(dir).map_err(unread)? else { return Ok(()) };
    let finish = || {
        fs::remove_file(previous.join(PLAN)).map_err(|e| write_err(lang, &previous, &e))?;
        let _ = fs::remove_dir_all(&previous);
        Ok(())
    };
    if earlier && settled(dir, &plan) {
        return finish();
    }
    let safe = |rel: &&String| crate::common::safe_rel(rel) && !linked(dir, &dir.join(rel));
    let remove = |rel: &str| {
        let target = dir.join(rel);
        // a folder: the file that takes its place was not written yet
        if fs::symlink_metadata(&target).is_ok_and(|m| !m.is_dir()) {
            fs::remove_file(&target).map_err(|e| write_err(lang, &target, &e))?;
        }
        Ok(())
    };
    // the new version's manifest goes first: with it a half undone install would count as settled
    if plan.new.iter().any(|r| r == MANIFEST) || previous.join(KEPT).join(MANIFEST).is_file() {
        remove(MANIFEST)?;
    }
    let mut failed = None;
    for rel in plan.new.iter().filter(safe).filter(|r| !(earlier && is_users(r))) {
        if let Err(e) = remove(rel) {
            failed.get_or_insert(e);
        }
    }
    // before the old files: one of them may have the name of a new folder
    for rel in plan.dirs.iter().rev().filter(safe) {
        let _ = fs::remove_dir(dir.join(rel)); // only succeeds when empty
    }
    for rel in plan.old.iter().filter(safe) {
        let (kept, target) = (previous.join(KEPT).join(rel), dir.join(rel));
        // not there: it was not moved yet, or is back already
        if kept.is_file() {
            let back = fs::create_dir_all(target.parent().unwrap_or(dir)).and_then(|()| fs::rename(&kept, &target));
            if let Err(e) = back {
                failed.get_or_insert(write_err(lang, &target, &e));
            }
        }
    }
    failed.map_or_else(finish, Err)
}

/// Installs or updates from the verified `zip`: writes the files its manifest names and removes
/// those only the installed version's manifest names. On a failed write everything is as before.
pub fn install_zip(lang: &str, dir: &Path, zip: &Path) -> Result<String, String> {
    check_target(lang, dir, &[])?;
    let layout = || tr(lang, "err.zip_layout").to_string();
    let invalid = |e: &dyn std::fmt::Display| trf(lang, "err.zip_invalid", &[("e", &e.to_string())]);
    let file = fs::File::open(zip).map_err(|e| invalid(&e))?;
    let mut archive = zip::ZipArchive::new(file).map_err(|e| invalid(&e))?;
    let files = crate::common::checked_files(lang, &mut archive)?;
    // at the top, or in the one folder the release has
    let root = files
        .iter()
        .find_map(|(_, n, _)| n.strip_suffix(MANIFEST).filter(|r| r.matches('/').count() <= 1 && (r.is_empty() || r.ends_with('/'))))
        .ok_or_else(layout)?
        .to_string();
    let mut text = String::new();
    let index = files.iter().find(|(_, n, _)| *n == format!("{root}{MANIFEST}")).map(|f| f.0).ok_or_else(layout)?;
    archive.by_index(index).map_err(|e| invalid(&e))?.read_to_string(&mut text).map_err(|e| invalid(&e))?;
    let manifest = parse_manifest(&text).ok_or_else(layout)?;

    let listed: Vec<(usize, String)> = files
        .iter()
        .filter_map(|(i, n, _)| n.strip_prefix(&root).map(|rel| (*i, rel.to_string())))
        .filter(|(_, rel)| manifest.files.contains_key(rel))
        .collect();
    let names: BTreeSet<String> = listed.iter().map(|(_, rel)| rel.to_lowercase()).collect();
    // each file once, none missing, their launcher among them
    if names.len() != listed.len() || listed.len() != manifest.files.len() || !names.contains(EXE) {
        return Err(layout());
    }

    restore(lang, dir, true)?;
    let installed = manifest_of(dir);
    let exists = |rel: &str| fs::symlink_metadata(dir.join(rel)).is_ok();
    // a first install also brings what is the user's from then on
    let left_out = |rel: &str| {
        let reserved = rel.starts_with('.') || rel.starts_with(BACKUPS);
        rel == MANIFEST || reserved || is_users(rel) && (installed.is_some() || exists(rel))
    };
    let mut wanted: Vec<(usize, String)> = listed.into_iter().filter(|(_, rel)| !left_out(rel)).collect();
    // the manifest goes in last: it says which version is there
    wanted.push((index, MANIFEST.to_string()));
    let retired: Vec<String> = installed
        .iter()
        .flat_map(|m| m.files.keys())
        .filter(|rel| crate::common::safe_rel(rel) && !is_users(rel) && *rel != MANIFEST && !names.contains(&rel.to_lowercase()))
        .filter(|rel| dir.join(rel).is_file() && !linked(dir, &dir.join(rel)))
        .cloned()
        .collect();

    let mut plan = Plan { from: installed.as_ref().map(|m| m.version.clone()), old: retired.clone(), ..Plan::default() };
    for (_, rel) in &wanted {
        let target = dir.join(rel);
        if linked(dir, &target) {
            return Err(write_err(lang, &target, &"link"));
        }
        if exists(rel) && !target.is_dir() { &mut plan.old } else { &mut plan.new }.push(rel.clone());
        for (at, _) in rel.match_indices('/') {
            let parent = &rel[..at];
            if !dir.join(parent).is_dir() && !plan.dirs.iter().any(|d| d == parent) {
                plan.dirs.push(parent.to_string());
            }
        }
    }
    let previous = dir.join(PREVIOUS);
    let keep_plan = || -> io::Result<()> {
        if previous.exists() {
            fs::remove_dir_all(&previous)?;
        }
        fs::create_dir_all(&previous)?;
        let new = previous.join("plan.new");
        fs::write(&new, serde_json::to_vec(&plan)?)?;
        fs::OpenOptions::new().write(true).open(&new)?.sync_all()?;
        fs::rename(&new, previous.join(PLAN))
    };
    keep_plan().map_err(|e| write_err(lang, &previous, &e))?;

    let set_aside = |rel: &str| -> io::Result<()> {
        let kept = previous.join(KEPT).join(rel);
        fs::create_dir_all(kept.parent().unwrap_or(dir))?;
        fs::rename(dir.join(rel), kept)
    };
    let mut put = |i: usize, rel: &str| -> Result<(), String> {
        let target = dir.join(rel);
        let fail = |e: io::Error| write_err(lang, &target, &e);
        if target.is_dir() {
            // of the installed version, its files are set aside; one of the user's stops here
            remove_empty(&target).map_err(fail)?;
        } else if exists(rel) {
            set_aside(rel).map_err(fail)?;
        }
        fs::create_dir_all(target.parent().unwrap_or(dir)).map_err(fail)?;
        let mut from = archive.by_index(i).map_err(|e| invalid(&e))?;
        let mut to = fs::File::create(&target).map_err(fail)?;
        io::copy(&mut from, &mut to).map_err(fail)?;
        to.sync_all().map_err(fail)
    };
    let result = retired
        .iter()
        .try_for_each(|rel| set_aside(rel).map_err(|e| write_err(lang, &dir.join(rel), &e)))
        .and_then(|()| wanted.iter().try_for_each(|(i, rel)| put(*i, rel)))
        // without its plan the install counts as done
        .and_then(|()| fs::remove_file(previous.join(PLAN)).map_err(|e| write_err(lang, &previous, &e)));
    if let Err(e) = result {
        let _ = restore(lang, dir, false);
        return Err(e);
    }
    let _ = fs::remove_dir_all(&previous);
    for rel in &retired {
        let target = dir.join(rel);
        // the folders it leaves empty
        let _ = target.ancestors().skip(1).take_while(|a| *a != dir).try_for_each(fs::remove_dir);
    }
    // "previous version" in their launcher would now mix an older version into this one. Without
    // this marker it is not offered; the copies, with a lmb.toml among them, stay
    let theirs = dir.join(THEIR_ROLLBACK);
    let _ = fs::rename(theirs.join("committed"), theirs.join("outdated"));
    Ok(manifest.version)
}

pub(crate) fn copy_tree(from: &Path, to: &Path, copied: &mut usize) -> io::Result<()> {
    if crate::common::is_link(from) {
        return Ok(());
    }
    if from.is_dir() {
        for e in fs::read_dir(from)? {
            let e = e?;
            copy_tree(&e.path(), &to.join(e.file_name()), copied)?;
        }
    } else if from.is_file() {
        fs::create_dir_all(to.parent().unwrap_or(to))?;
        fs::copy(from, to)?;
        *copied += 1;
    }
    Ok(())
}

/// The value of `key` in the `[overrides]` of a `lmb.toml`.
fn override_of(text: &str, key: &str) -> Option<String> {
    let mut inside = false;
    for line in text.trim_start_matches('\u{feff}').lines().map(str::trim) {
        if let Some(section) = line.strip_prefix('[') {
            inside = section.split(']').next().is_some_and(|s| s.trim() == "overrides");
            continue;
        }
        let Some((k, v)) = line.split_once('=').filter(|_| inside) else { continue };
        if !k.trim().trim_matches(['"', '\'']).trim().eq_ignore_ascii_case(key) {
            continue;
        }
        let v = v.trim();
        return match v.strip_prefix('\'') {
            Some(literal) => literal.split('\'').next().map(str::to_string),
            // a basic string has JSON's escapes; a comment may follow
            None => serde_json::Deserializer::from_str(v).into_iter::<String>().next()?.ok(),
        };
    }
    None
}

/// The data folder outside of `dir` that `LARP_DATA_DIR` in `lmb.toml` names; set but empty it is
/// the engine's default, if that is there.
pub(crate) fn moved_data(dir: &Path) -> Option<PathBuf> {
    let text = fs::read(dir.join("lmb.toml")).ok()?;
    let value = override_of(&String::from_utf8_lossy(&text), "LARP_DATA_DIR")?;
    let moved = if value.is_empty() { default_data()? } else { dir.join(named_path(&value)?) };
    (!crate::uninstall::same_path(&moved, &dir.join("data"))).then_some(moved)
}

#[cfg(not(target_os = "linux"))]
pub(crate) fn default_data() -> Option<PathBuf> {
    let local = PathBuf::from(std::env::var_os("LOCALAPPDATA").filter(|v| !v.is_empty())?);
    Some(local.join("larp").join("data")).filter(|d| d.is_dir())
}

#[cfg(target_os = "linux")]
pub(crate) fn default_data() -> Option<PathBuf> {
    crate::lmb_tools::default_data(&crate::lmb_tools::prefix()?)
}

/// The path a setting in `lmb.toml` names; on Linux it is one inside Wine.
#[cfg(not(target_os = "linux"))]
fn named_path(value: &str) -> Option<PathBuf> {
    Some(PathBuf::from(value))
}

#[cfg(target_os = "linux")]
fn named_path(value: &str) -> Option<PathBuf> {
    Some(crate::lmb_tools::unix_path(value, &crate::lmb_tools::prefix()?))
}

/// Whether a file or folder of this name is worth a backup: saves, achievements and settings,
/// not the caches beside them.
pub(crate) fn backed_up(name: &str) -> bool {
    let name = name.to_ascii_lowercase();
    ["saves", "storage", "save-backups"].contains(&name.as_str())
        || ["settings.ini", "controls.ini", "bindings.ini", "options.ini", "env.ini", "lmb.toml"].iter().any(|s| name.starts_with(s))
        || is_achievements(&name)
}

/// Copies what is `backed_up` in `from`, and with `titles` also in the folders in it.
fn copy_wanted(from: &Path, to: &Path, titles: bool, copied: &mut usize) -> io::Result<()> {
    let entries = match fs::read_dir(from) {
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(()),
        r => r?,
    };
    for e in entries {
        let e = e?;
        let (path, to) = (e.path(), to.join(e.file_name()));
        if backed_up(&e.file_name().to_string_lossy()) {
            // a saves folder moved elsewhere by a link is followed, links below it are not
            copy_tree(&fs::canonicalize(&path).unwrap_or(path), &to, copied)?;
        } else if titles && path.is_dir() {
            copy_wanted(&path, &to, false, copied)?;
        }
    }
    Ok(())
}

/// Copies saves, achievements and settings into `launcher-backups\<stamp>\`, those of a data
/// folder outside of `dir` into `LARP_DATA_DIR` there. None: nothing to copy. Err also when that
/// folder is not there (a drive that is not connected): a backup without the saves is none.
pub fn backup(lang: &str, dir: &Path, stamp: u64) -> Result<Option<PathBuf>, String> {
    let mut dest = dir.join(BACKUPS).join(stamp.to_string());
    let mut n = 1;
    while dest.exists() {
        n += 1;
        dest = dir.join(BACKUPS).join(format!("{stamp}-{n}"));
    }
    Ok((backup_to(lang, dir, &dest)? > 0).then_some(dest))
}

/// `backup` into the new folder `dest`; returns how many files it has.
pub(crate) fn backup_to(lang: &str, dir: &Path, dest: &Path) -> Result<usize, String> {
    let moved = moved_data(dir);
    if let Some(m) = moved.as_ref().filter(|m| !m.is_dir()) {
        return Err(trf(lang, "err.lmb_data_dir", &[("p", &m.display().to_string())]));
    }
    let mut copied = 0;
    let mut run = || -> io::Result<()> {
        copy_wanted(&dir.join("data"), &dest.join("data"), true, &mut copied)?;
        if let Some(moved) = &moved {
            copy_wanted(moved, &dest.join(MOVED_DATA), true, &mut copied)?;
        }
        copy_wanted(dir, dest, false, &mut copied)
    };
    if let Err(e) = run() {
        // a part of a backup must not pass for one
        let _ = fs::remove_dir_all(dest);
        return Err(write_err(lang, dest, &e));
    }
    Ok(copied)
}

#[cfg(test)]
#[path = "lmb_tests.rs"]
mod tests;
