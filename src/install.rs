//! Installing a release: download and verify the zip, extract it into a staging folder inside
//! the larp folder, back up every file it will replace into `bin\previous\`, move the staged
//! files into place, and put everything back when any step of that fails. `restore` is also the
//! "restore previous version" action, and the build copy reuses `stage_backup` and
//! `commit_backup`.
//!
//! Safety rules (see the plan's Global Constraints): protected paths are never written, nothing
//! is written while larp runs, zip entries cannot point outside the larp folder, and downloads
//! only talk to GitHub's hosts.

use crate::i18n::{tr, trf};
use crate::modhost::{self, GITHUB};
use crate::releases::{Asset, Release};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::HashSet;
use std::fs;
use std::io::{self, BufReader, Read, Seek, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use zip::ZipArchive;

/// The staging folder inside the larp folder, so the final moves stay on one volume.
pub const STAGING: &str = ".larp-launcher-staging";

/// The BUILD files backed up with every install and build copy, in this order.
const BUILD_FILES: [&str; 2] = ["BUILD.txt", "BUILD-LOCAL.txt"];

/// Files that are never written (relative to the larp folder, lowercase, `/`).
const PROTECTED_FILES: [&str; 8] = [
    "options.ini",
    "controls.ini",
    "launcher-options.ini",
    "game-dir.txt",
    "launcher.json",
    "build-local.txt",
    "bin/update-from-git.ps1",
    "update-larp.cmd",
];

/// User-data folders: a FULL zip may add a file there that does not exist yet, nothing else.
const DATA_DIRS: [&str; 5] = ["data", "cache", "mods", "mfg", "logs"];

/// The most a file from a host other than GitHub may hold.
const MAX_ELSEWHERE: u64 = 512 * 1024 * 1024;
const MAX_HOPS: usize = 5;

/// Kept free on top of what an install needs.
const SPACE_MARGIN: u64 = 64 * 1024 * 1024;

/// What an install or build copy changed, stored as `bin\previous\manifest.json`. Paths are
/// relative to the larp folder and use `/`.
#[derive(Serialize, Deserialize, Debug, Clone, Default, PartialEq, Eq)]
pub struct Manifest {
    /// Files that existed and were copied to `bin\previous\files\` before being replaced.
    pub replaced: Vec<String>,
    /// Files that did not exist; a restore deletes them.
    pub added: Vec<String>,
    /// BUILD.txt / BUILD-LOCAL.txt as they were, copied to `bin\previous\build\`.
    pub build_files: Vec<String>,
    /// Folders created for added files; a restore removes them when they are empty again.
    #[serde(default)]
    pub added_dirs: Vec<String>,
    /// Set by `install_zip` when the install is complete but the older backup could not be
    /// set aside (`err.install_commit`): the backup stays pending until the user restores or
    /// discards it. Not stored.
    #[serde(skip)]
    pub commit_warning: Option<String>,
}

// ---------------------------------------------------------------- test hooks

#[cfg(test)]
pub(crate) mod hooks {
    use std::cell::{Cell, RefCell};
    thread_local! {
        /// What the running check answers in tests (tests never ask tasklist).
        pub static RUNNING: Cell<bool> = const { Cell::new(false) };
        /// Answers for the next running checks, one per call, before `RUNNING` applies.
        pub static RUNNING_SEQ: RefCell<Vec<bool>> = const { RefCell::new(Vec::new()) };
        /// Fail the backup after copying the first file.
        pub static FAIL_BACKUP: Cell<bool> = const { Cell::new(false) };
        /// Stop before this move without restoring, as if the process were killed there.
        pub static CRASH_AT_MOVE: Cell<Option<usize>> = const { Cell::new(None) };
        /// Make the rename of `previous.old` to the trash fail in `commit_backup`.
        pub static FAIL_TRASH_RENAME: Cell<bool> = const { Cell::new(false) };
        /// Skip deleting the trash in `commit_backup`, as if a file were locked.
        pub static FAIL_TRASH_DELETE: Cell<bool> = const { Cell::new(false) };
        /// Make the rename with this index fail in `abandon`.
        pub static FAIL_ABANDON_AT: Cell<Option<usize>> = const { Cell::new(None) };
        /// Called with the move index right before each move of an install.
        #[allow(clippy::type_complexity)]
        pub static BEFORE_MOVE: RefCell<Option<Box<dyn Fn(usize)>>> = const { RefCell::new(None) };
        /// Free bytes to report instead of asking Windows.
        pub static FREE: Cell<Option<u64>> = const { Cell::new(None) };
        /// Fail the move with this index (0-based) during an install.
        pub static FAIL_AT_MOVE: Cell<Option<usize>> = const { Cell::new(None) };
        /// Fail this many renames of `previous.old` back to `previous` at the end of a restore.
        pub static FAIL_BRING_BACK: Cell<u32> = const { Cell::new(0) };
        /// Called at the steps of `install_first`; an Err fails the install there.
        #[allow(clippy::type_complexity)]
        pub static FRESH_STEP: RefCell<Option<Box<dyn Fn(&str) -> Result<(), String>>>> = const { RefCell::new(None) };
        /// Stop `install_first` after the extraction as a killed process would: nothing cleaned up.
        pub static CRASH_FRESH: Cell<bool> = const { Cell::new(false) };
    }
}

pub(crate) fn larp_running() -> bool {
    #[cfg(test)]
    {
        let next = hooks::RUNNING_SEQ.with(|q| {
            let mut q = q.borrow_mut();
            (!q.is_empty()).then(|| q.remove(0))
        });
        next.unwrap_or_else(|| hooks::RUNNING.with(|c| c.get()))
    }
    #[cfg(not(test))]
    {
        crate::procs::larp_running_strict()
    }
}

// ---------------------------------------------------------------- paths

/// `rel` split into its parts (both separators accepted), without empty and `.` parts.
fn parts_of(rel: &str) -> Vec<&str> {
    rel.split(['/', '\\']).filter(|p| !p.is_empty() && *p != ".").collect()
}

/// `rel` normalized to `/`.
fn norm(rel: &str) -> String {
    parts_of(rel).join("/")
}

fn join_rel(base: &Path, rel: &str) -> PathBuf {
    let mut p = base.to_path_buf();
    for part in parts_of(rel) {
        p.push(part);
    }
    p
}

/// Whether an install or build must not write `rel` (relative to the larp folder,
/// case-insensitive). `exists`: the file is there already. `own_exe_name`: the running
/// launcher's file name ("" when unknown).
pub fn is_protected(rel: &Path, from_full: bool, exists: bool, own_exe_name: &str) -> bool {
    let s = rel.to_string_lossy().to_lowercase();
    if s.split(['/', '\\']).any(|p| p == "..") {
        return true;
    }
    let parts = parts_of(&s);
    let Some(&first) = parts.first() else { return true };
    if PROTECTED_FILES.contains(&parts.join("/").as_str()) {
        return true;
    }
    if parts.len() == 1 {
        if first.starts_with("larp launcher") && first.ends_with(".exe") {
            return true;
        }
        if !own_exe_name.is_empty() && first == own_exe_name.to_lowercase() {
            return true;
        }
    }
    if first == "launcher-v1-backup" || first == STAGING || first == crate::backup::BACKUPS_DIR || first == crate::backup::STAGING_DIR {
        return true;
    }
    if first == "bin"
        && parts.len() >= 2
        && (["previous", "previous.new", "previous.old"].contains(&parts[1])
            || parts[1].starts_with("previous.abandoned-")
            || parts[1].starts_with("previous.trash-")
            || parts[1].starts_with("release-"))
    {
        return true;
    }
    if DATA_DIRS.contains(&first) {
        return !(from_full && !exists);
    }
    false
}

/// Whether a zip entry or manifest path is a plain relative path that stays inside the larp
/// folder and names the same file on every Windows file system: no `..`, no absolute path, no
/// drive letter or stream (`:`), no backslash, no empty part, no part ending in a dot or space,
/// no device name and no 8.3 alias (`NAME~1`), which could all point at a protected file.
pub(crate) fn safe_rel(rel: &str) -> bool {
    if rel.is_empty() || rel.starts_with('/') {
        return false;
    }
    if rel.chars().any(|c| c.is_control() || "\\:*?\"<>|".contains(c)) {
        return false;
    }
    rel.split('/').all(|part| {
        let lower = part.to_ascii_lowercase();
        // `NUL .txt` and `COM¹` are device names too
        let stem = lower.split('.').next().unwrap_or("").trim_end_matches(' ');
        let device = matches!(stem, "con" | "prn" | "aux" | "nul" | "conin$" | "conout$")
            || ((stem.starts_with("com") || stem.starts_with("lpt"))
                && matches!(&stem[3..], "0" | "1" | "2" | "3" | "4" | "5" | "6" | "7" | "8" | "9" | "¹" | "²" | "³"));
        // 8 characters at most before the dot: a save's folder is `<name>~<16 hex digits>`
        let short_alias = part.split('.').next().unwrap_or("").chars().count() <= 8
            && part.as_bytes().windows(2).any(|w| w[0] == b'~' && w[1].is_ascii_digit());
        !part.is_empty() && part != "." && part != ".." && !part.ends_with('.') && !part.ends_with(' ') && !device && !short_alias
    })
}

/// Whether `rel` lies under one of the user-data folders (`DATA_DIRS`).
fn is_data_path(rel: &str) -> bool {
    let parts = parts_of(rel);
    parts.len() > 1 && DATA_DIRS.contains(&parts[0].to_lowercase().as_str())
}

fn is_build_file(rel: &str) -> bool {
    BUILD_FILES.iter().any(|b| b.eq_ignore_ascii_case(rel))
}

fn previous_dir(install: &Path) -> PathBuf {
    install.join("bin").join("previous")
}

fn previous_new(install: &Path) -> PathBuf {
    install.join("bin").join("previous.new")
}

fn previous_old(install: &Path) -> PathBuf {
    install.join("bin").join("previous.old")
}

/// Written into `bin\previous\` when a restore did not finish; installs wait for a restore.
const PENDING_MARKER: &str = "RESTORE-PENDING";

/// Whether a restore must be finished before the next install or build copy: the backup in
/// `bin\previous\` is valid and either carries the `RESTORE-PENDING` marker (a restore failed,
/// or an install was interrupted after its backup) or sits next to `bin\previous.old\` (an
/// install was interrupted right after the swap). A marker without a valid manifest means
/// nothing; `stage_backup` clears it away.
pub fn restore_pending(install: &Path) -> bool {
    read_manifest(install).is_some() && (previous_dir(install).join(PENDING_MARKER).exists() || previous_old(install).exists())
}

fn mark_pending(install: &Path) {
    let prev = previous_dir(install);
    if prev.is_dir() {
        let _ = fs::write(prev.join(PENDING_MARKER), b"");
    }
}

/// Whether `p` is a symlink, junction or mount point: a reparse point whose tag is a name
/// surrogate, which is what `is_symlink` reports on Windows. Other reparse points (OneDrive
/// Files-On-Demand, dedup, containers) are ordinary folders here.
pub(crate) fn is_link(p: &Path) -> bool {
    fs::symlink_metadata(p).is_ok_and(|m| m.file_type().is_symlink())
}

/// The first folder between `base` and the file `rel` that is a link (relative, `/`), since a
/// write through it would leave `base`.
fn linked_parent(base: &Path, rel: &str) -> Option<String> {
    let parts = parts_of(rel);
    (1..parts.len()).map(|d| parts[..d].join("/")).find(|dir| is_link(&join_rel(base, dir)))
}

fn linked_err(lang: &str, folder: &str) -> String {
    trf(lang, "err.linked_folder", &[("folder", &folder.replace('/', "\\"))])
}

/// Moves the backup folders (`previous`, `previous.old`, `previous.new`, whichever exist) into
/// `bin\previous.abandoned-<unix seconds>\`. Nothing is deleted.
fn abandon(lang: &str, install: &Path, which: &[PathBuf]) -> Result<(), String> {
    let which: Vec<&PathBuf> = which.iter().filter(|p| p.exists()).collect();
    if which.is_empty() {
        return Ok(());
    }
    let dest = unique_dir(install, "previous.abandoned-");
    fs::create_dir_all(&dest).map_err(|e| write_err(lang, &dest, &e))?;
    // all or nothing: on a failure, what already moved goes back
    let mut moved: Vec<(&PathBuf, PathBuf)> = Vec::new();
    for (i, p) in which.into_iter().enumerate() {
        let to = dest.join(p.file_name().unwrap_or_default());
        #[cfg(test)]
        let injected = hooks::FAIL_ABANDON_AT.with(|c| c.get()) == Some(i);
        #[cfg(not(test))]
        let injected = false;
        let _ = i;
        let r = if injected { Err(io::Error::other("injected rename failure")) } else { fs::rename(p, &to) };
        if let Err(e) = r {
            for (from, to) in moved.iter().rev() {
                let _ = fs::rename(to, from);
            }
            let _ = fs::remove_dir(&dest);
            return Err(write_err(lang, p, &e));
        }
        moved.push((p, to));
    }
    Ok(())
}

/// `bin\<prefix><unix seconds>` (with `-N` when taken), not created yet.
fn unique_dir(install: &Path, prefix: &str) -> PathBuf {
    let ts = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
    let bin = install.join("bin");
    let mut dest = bin.join(format!("{prefix}{ts}"));
    let mut n = 1;
    while dest.exists() {
        dest = bin.join(format!("{prefix}{ts}-{n}"));
        n += 1;
    }
    dest
}

/// Gives up the backup: `bin\previous\` and any leftover `previous.old\` / `previous.new\`
/// are moved to `bin\previous.abandoned-<unix seconds>\` (nothing is deleted), which also
/// ends a pending restore. Refused while larp runs.
pub fn discard_previous(lang: &str, install: &Path) -> Result<(), String> {
    if larp_running() {
        return Err(crate::procs::running_text(lang).to_string());
    }
    // `.old` first and `previous` last: should a rename fail half-way despite the roll-back,
    // a lone `.old` is never left next to a missing `previous` it would be promoted over
    abandon(lang, install, &[previous_old(install), previous_new(install), previous_dir(install)])
}

fn own_exe_name() -> String {
    std::env::current_exe().ok().and_then(|p| p.file_name().map(|n| n.to_string_lossy().into_owned())).unwrap_or_default()
}

/// Removes a folder when dropped, on success, error and panic alike.
struct DirGuard(PathBuf);

impl Drop for DirGuard {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// Deletes a file when dropped, unless its path was cleared.
struct FileGuard(PathBuf);

impl Drop for FileGuard {
    fn drop(&mut self) {
        if !self.0.as_os_str().is_empty() {
            let _ = fs::remove_file(&self.0);
        }
    }
}

fn write_err(lang: &str, p: &Path, e: &dyn std::fmt::Display) -> String {
    trf(lang, "err.write_file", &[("file", &p.display().to_string()), ("e", &e.to_string())])
}

// ---------------------------------------------------------------- download

/// The lowercase host of an `https://` URL, or None when it is not a plain one: no
/// credentials, no port but 443, no backslash, space or control character.
pub(crate) fn https_host(url: &str) -> Option<String> {
    let scheme = "https://";
    if url.len() < scheme.len() || !url[..scheme.len()].eq_ignore_ascii_case(scheme) {
        return None;
    }
    if url.chars().any(|c| c.is_whitespace() || c.is_control() || c == '\\') {
        return None;
    }
    let rest = &url[scheme.len()..];
    let auth = &rest[..rest.find(['/', '?', '#']).unwrap_or(rest.len())];
    if auth.contains('@') {
        return None;
    }
    let host = match auth.rsplit_once(':') {
        Some((h, "443")) => h,
        Some(_) => return None,
        None => auth,
    };
    if host.is_empty() || !host.chars().all(|c| c.is_ascii_alphanumeric() || c == '.' || c == '-') {
        return None;
    }
    Some(host.to_ascii_lowercase())
}

/// The URL a redirect from `from` to `location` leads to, when its host is one of `allowed`. A
/// `/path` location stays on `from`'s host. Err holds what to show as the refused address.
fn next_hop(from: &str, location: &str, allowed: &[&str]) -> Result<String, String> {
    let url = if location.starts_with('/') && !location.starts_with("//") {
        let host = https_host(from).ok_or_else(|| from.to_string())?;
        format!("https://{host}{location}")
    } else {
        location.to_string()
    };
    match https_host(&url) {
        Some(h) if allowed.contains(&h.as_str()) => Ok(url),
        Some(h) => Err(h),
        None => Err(location.to_string()),
    }
}

/// `<dest>.part`.
fn part_path(dest: &Path) -> PathBuf {
    let mut s = dest.as_os_str().to_owned();
    s.push(".part");
    PathBuf::from(s)
}

/// Checks that `path` has `size` bytes and, when given, the sha256 (hex, any case). On a
/// mismatch, or when it cannot be read, the file is deleted and `err.checksum` returned.
pub fn verify_file(lang: &str, path: &Path, size: u64, sha256: Option<&str>) -> Result<(), String> {
    let fail = || {
        let _ = fs::remove_file(path);
        Err(tr(lang, "err.checksum").to_string())
    };
    let Ok(f) = fs::File::open(path) else { return fail() };
    let mut reader = BufReader::with_capacity(1 << 20, f);
    let mut hasher = Sha256::new();
    let mut len = 0u64;
    let mut buf = vec![0u8; 1 << 16];
    let read_ok = loop {
        match reader.read(&mut buf) {
            Ok(0) => break true,
            Ok(n) => {
                hasher.update(&buf[..n]);
                len += n as u64;
            }
            Err(e) if e.kind() == io::ErrorKind::Interrupted => {}
            Err(_) => break false,
        }
    };
    drop(reader); // close it before a delete
    if !read_ok || len != size {
        return fail();
    }
    if let Some(want) = sha256 {
        let got: String = hasher.finalize().iter().map(|b| format!("{b:02x}")).collect();
        if !got.eq_ignore_ascii_case(want.trim()) {
            return fail();
        }
    }
    Ok(())
}

/// `download_from` GitHub: larp's releases and the launcher's own.
pub fn download(lang: &str, asset: &Asset, dest: &Path, progress: &dyn Fn(u64, u64), cancel: &AtomicBool) -> Result<(), String> {
    download_from(GITHUB, lang, asset, dest, progress, cancel)
}

/// The size a download from `host` must have: the one the release list names, or, when that is
/// none (0: GitLab names none), the one the server announces (`Content-Length`). From any host
/// but GitHub it must be known and at most `MAX_ELSEWHERE`.
fn expected_size(host: &str, listed: u64, announced: Option<&str>) -> Result<u64, &'static str> {
    if host == GITHUB {
        return Ok(listed);
    }
    let size = if listed > 0 { Some(listed) } else { announced.and_then(|s| s.trim().parse().ok()) };
    match size {
        Some(n) if n > MAX_ELSEWHERE => Err("the file is too large"),
        Some(n) if n > 0 => Ok(n),
        _ => Err("the server did not say how large the file is"),
    }
}

/// Downloads `asset` of a project on `host` to `dest`: streamed into `dest.part`, verified (size
/// always, see `expected_size`; sha256 when known), then renamed. Only an `https://` address on
/// `host` is accepted; redirects are followed by hand (at most 5) and only to its download hosts
/// (`modhost::download_hosts`, and `storage_host` when the sha256 is known); `modhost::agent` refuses addresses that are not public.
/// `progress(done, total)` is called about every MiB; setting `cancel` stops it. On any failure
/// nothing is left at `dest.part`.
pub fn download_from(
    host: &str,
    lang: &str,
    asset: &Asset,
    dest: &Path,
    progress: &dyn Fn(u64, u64),
    cancel: &AtomicBool,
) -> Result<(), String> {
    let refused = |host: &str| trf(lang, "err.download_host", &[("host", host)]);
    if https_host(&asset.url).as_deref() != Some(host) {
        return Err(refused(&asset.url));
    }
    let cancelled = || tr(lang, "err.download_cancelled").to_string();
    let failed = |e: &dyn std::fmt::Display| trf(lang, "err.download", &[("e", &e.to_string())]);
    if cancel.load(Ordering::Relaxed) {
        return Err(cancelled());
    }
    let agent = modhost::agent(host).build();
    let mut hosts = modhost::download_hosts(host);
    if asset.sha256.is_some() {
        hosts.extend(modhost::storage_host(host));
    }
    let mut url = asset.url.clone();
    let mut hops = 0;
    let resp = loop {
        let resp = match agent.get(&url).call() {
            Ok(r) => r,
            Err(ureq::Error::Status(code, _)) => return Err(failed(&format!("HTTP {code}"))),
            Err(e) if host == GITHUB => return Err(failed(&e)),
            Err(e) => {
                let at = https_host(&url).unwrap_or_default();
                return Err(trf(lang, "err.download_unreachable", &[("host", &at), ("e", &e.to_string())]));
            }
        };
        let status = resp.status();
        if (300..400).contains(&status) {
            hops += 1;
            if hops > MAX_HOPS {
                return Err(failed(&"too many redirects"));
            }
            let loc = resp.header("Location").unwrap_or("").to_string();
            url = next_hop(&url, &loc, &hosts).map_err(|h| refused(&h))?;
            if cancel.load(Ordering::Relaxed) {
                return Err(cancelled());
            }
            continue;
        }
        if status != 200 {
            return Err(failed(&format!("HTTP {status}")));
        }
        break resp;
    };
    let size = expected_size(host, asset.size, resp.header("Content-Length")).map_err(|e| failed(&e))?;

    if let Some(dir) = dest.parent() {
        fs::create_dir_all(dir).map_err(|e| failed(&e))?;
    }
    let part = part_path(dest);
    let mut part_guard = FileGuard(part.clone());
    let mut out = fs::File::create(&part).map_err(|e| failed(&e))?;
    // read at most one byte more than announced, so an oversized body fails the size check
    let mut body = resp.into_reader().take(size.saturating_add(1));
    let mut buf = vec![0u8; 1 << 16];
    let (mut done, mut reported) = (0u64, 0u64);
    loop {
        if cancel.load(Ordering::Relaxed) {
            return Err(cancelled());
        }
        let n = match body.read(&mut buf) {
            Ok(0) => break,
            Ok(n) => n,
            Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
            Err(e) => return Err(failed(&e)),
        };
        out.write_all(&buf[..n]).map_err(|e| failed(&e))?;
        done += n as u64;
        if done - reported >= 1 << 20 {
            reported = done;
            progress(done, size);
        }
    }
    out.sync_all().map_err(|e| failed(&e))?;
    drop(out);
    progress(done, size);
    verify_file(lang, &part, size, asset.sha256.as_deref())?;
    fs::rename(&part, dest).map_err(|e| failed(&e))?;
    part_guard.0 = PathBuf::new();
    Ok(())
}

// ---------------------------------------------------------------- zip

/// The zip's file entries as (index, name, size), checked: Err `err.zip_unsafe` for a symlink
/// or a path that is not `safe_rel`. Folder entries are checked and left out.
pub(crate) fn checked_files<R: Read + Seek>(lang: &str, archive: &mut ZipArchive<R>) -> Result<Vec<(usize, String, u64)>, String> {
    let mut files = Vec::new();
    for i in 0..archive.len() {
        let f = archive.by_index_raw(i).map_err(|e| trf(lang, "err.zip_invalid", &[("e", &e.to_string())]))?;
        let name = f.name().to_string();
        let symlink = f.is_symlink() || f.unix_mode().is_some_and(|m| m & 0o170000 == 0o120000);
        let is_dir = f.is_dir();
        let path = if is_dir { name.strip_suffix('/').unwrap_or(&name) } else { name.as_str() };
        if symlink || !safe_rel(path) {
            return Err(trf(lang, "err.zip_unsafe", &[("name", &name)]));
        }
        if !is_dir {
            files.push((i, name, f.size()));
        }
    }
    Ok(files)
}

/// `name` without the folder prefix `root` (compared case-insensitively); None when it lies
/// outside `root`.
fn strip_root<'a>(name: &'a str, root: &str) -> Option<&'a str> {
    let head = name.get(..root.len())?;
    head.eq_ignore_ascii_case(root).then(|| &name[root.len()..]).filter(|r| !r.is_empty())
}

/// The top-level folder prefix (e.g. `"Larp/"`, or `""` when the zip has none) that holds
/// `bin/larp.exe`, or, for an UPDATE zip without larp.exe, the one that holds `bin/`. Err
/// `err.zip_layout` when there is none, more than one, or a file in another folder; Err
/// `err.zip_unsafe` for an unsafe entry. A loose file beside the folder is fine and never
/// installed (`strip_root`): larp's UPDATE zips bring an `INSTALL-UPDATE.txt` there.
pub fn zip_root<R: Read + Seek>(lang: &str, archive: &mut ZipArchive<R>) -> Result<String, String> {
    let files = checked_files(lang, archive)?;
    // the root a file implies when `below` follows it, at most one folder deep
    let root_of = |name: &str, below: &str, exact: bool| -> Option<String> {
        let fits = |rest: &str| {
            let lower = rest.to_ascii_lowercase();
            if exact {
                lower == below
            } else {
                lower.starts_with(below)
            }
        };
        if fits(name) {
            return Some(String::new());
        }
        let (first, rest) = name.split_once('/')?;
        fits(rest).then(|| format!("{first}/"))
    };
    let roots_for = |below: &str, exact: bool| -> Vec<String> {
        let mut roots: Vec<String> = Vec::new();
        for (_, name, _) in &files {
            if let Some(r) = root_of(name, below, exact) {
                if !roots.iter().any(|x| x.eq_ignore_ascii_case(&r)) {
                    roots.push(r);
                }
            }
        }
        roots
    };
    let mut roots = roots_for("bin/larp.exe", true);
    if roots.is_empty() {
        roots = roots_for("bin/", false);
    }
    let layout = || tr(lang, "err.zip_layout").to_string();
    if roots.len() != 1 {
        return Err(layout());
    }
    let root = roots.remove(0);
    if files.iter().any(|(_, n, _)| n.contains('/') && strip_root(n, &root).is_none()) {
        return Err(layout());
    }
    Ok(root)
}

// ---------------------------------------------------------------- disk space

fn free_bytes(dir: &Path) -> Option<u64> {
    #[cfg(test)]
    if let Some(v) = hooks::FREE.with(|c| c.get()) {
        return Some(v);
    }
    #[cfg(windows)]
    {
        use std::os::windows::ffi::OsStrExt;
        use windows::core::PCWSTR;
        use windows::Win32::Storage::FileSystem::GetDiskFreeSpaceExW;
        let wide: Vec<u16> = dir.as_os_str().encode_wide().chain(std::iter::once(0)).collect();
        let mut free = 0u64;
        // SAFETY: `wide` is a NUL-terminated UTF-16 string that outlives the call, and `free`
        // is a valid out pointer.
        unsafe { GetDiskFreeSpaceExW(PCWSTR(wide.as_ptr()), Some(&mut free), None, None) }.ok()?;
        Some(free)
    }
    #[cfg(not(windows))]
    {
        crate::linux::free_bytes(dir)
    }
}

/// `1.5 GB`, `500 MB`.
pub(crate) fn fmt_size(bytes: u64) -> String {
    const MB: u64 = 1024 * 1024;
    const GB: u64 = 1024 * MB;
    if bytes >= GB {
        let tenths = (bytes.saturating_mul(10) + GB / 2) / GB;
        if tenths.is_multiple_of(10) {
            format!("{} GB", tenths / 10)
        } else {
            format!("{}.{} GB", tenths / 10, tenths % 10)
        }
    } else {
        format!("{} MB", bytes.div_ceil(MB))
    }
}

/// The volume (mount point) `p` lies on, lowercased; None when Windows cannot tell.
fn volume_of(p: &Path) -> Option<String> {
    #[cfg(windows)]
    {
        use std::os::windows::ffi::OsStrExt;
        use windows::core::PCWSTR;
        use windows::Win32::Storage::FileSystem::GetVolumePathNameW;
        let wide: Vec<u16> = p.as_os_str().encode_wide().chain(std::iter::once(0)).collect();
        let mut buf = vec![0u16; 1024];
        // SAFETY: `wide` is NUL-terminated and outlives the call; `buf` is a valid buffer.
        unsafe { GetVolumePathNameW(PCWSTR(wide.as_ptr()), &mut buf) }.ok()?;
        let len = buf.iter().position(|&c| c == 0)?;
        Some(String::from_utf16_lossy(&buf[..len]).to_lowercase())
    }
    #[cfg(not(windows))]
    {
        crate::linux::volume_of(p)
    }
}

/// Whether `a` and `b` lie on one volume; when that cannot be told, true (the stricter check).
pub(crate) fn same_volume(a: &Path, b: &Path) -> bool {
    match (volume_of(a), volume_of(b)) {
        (Some(x), Some(y)) => x == y,
        _ => true,
    }
}

/// The free bytes a download of a `size`-byte zip needs before it starts, as (on the download
/// volume, on the install volume). On one volume the zip and at least as much again for the
/// staged files must fit there; otherwise each volume needs the zip's size. `install_zip`
/// checks the install's exact need once the zip is there.
fn download_need(size: u64, same_volume: bool) -> (u64, u64) {
    if same_volume {
        (size.saturating_mul(2), 0)
    } else {
        (size, size)
    }
}

/// The disk-space pre-check before downloading a `size`-byte zip into `dl_dir` (which must
/// exist) for an install into `install`. Err `err.disk_space`.
pub fn check_download_space(lang: &str, dl_dir: &Path, install: &Path, size: u64) -> Result<(), String> {
    let (dl, inst) = download_need(size, same_volume(dl_dir, install));
    check_space(lang, dl_dir, dl)?;
    if inst > 0 {
        check_space(lang, install, inst)?;
    }
    Ok(())
}

/// Err `err.disk_space` when the drive of `dir` has less than `need` bytes (plus a margin)
/// free. When Windows cannot tell, the install goes ahead.
fn check_space(lang: &str, dir: &Path, need: u64) -> Result<(), String> {
    let need = need.saturating_add(SPACE_MARGIN);
    match free_bytes(dir) {
        Some(free) if free < need => Err(trf(lang, "err.disk_space", &[("need", &fmt_size(need)), ("free", &fmt_size(free))])),
        _ => Ok(()),
    }
}

// ---------------------------------------------------------------- backup / restore

fn file_len(p: &Path) -> u64 {
    fs::symlink_metadata(p).map(|m| m.len()).unwrap_or(0)
}

/// Copies `src` to `dst` (creating folders), clears the copy's read-only flag, so the backup
/// folder can always be removed, and flushes it to disk before it counts as backed up.
fn copy_plain(src: &Path, dst: &Path) -> io::Result<()> {
    if let Some(dir) = dst.parent() {
        fs::create_dir_all(dir)?;
    }
    crate::durable::copy_synced(src, dst)
}

/// Backs up before a change, see `stage_backup`, and drops the older backup once the new one
/// is in place. Err `err.restore_pending` while a failed restore waits to be finished. The
/// product stages and commits in two steps around its writes; the tests use this one-step form.
#[cfg(test)]
pub fn backup_files(lang: &str, install: &Path, rels: &[&str], added: &[&str]) -> Result<Manifest, String> {
    let m = stage_backup(lang, install, rels, added)?;
    commit_backup(install).map_err(|e| trf(lang, "err.backup_commit", &[("e", &e)]))?;
    Ok(m)
}

/// Builds the new backup in `bin\previous.new\`: each existing file of `rels` is copied into
/// `files\`, the missing ones and `added` are recorded as added (an `added` file that exists
/// is backed up instead), BUILD.txt and BUILD-LOCAL.txt are copied into `build\` when present,
/// and the manifest is written last. BUILD files named in `rels` or `added` are left to the
/// BUILD rule. Then it is swapped in by renames: `previous` -> `previous.old`, `previous.new` ->
/// `previous`. On any error the older backup stays as it was.
pub(crate) fn stage_backup(lang: &str, install: &Path, rels: &[&str], added: &[&str]) -> Result<Manifest, String> {
    if restore_pending(install) {
        return Err(tr(lang, "err.restore_pending").to_string());
    }
    let (prev, new, old) = (previous_dir(install), previous_new(install), previous_old(install));
    // `previous` without a valid manifest is what is left of a consumed backup (or a stray
    // marker): set it aside, never delete it
    if prev.exists() && read_manifest(install).is_none() {
        abandon(lang, install, std::slice::from_ref(&prev))?;
    }
    // a restore or swap that stopped half-way left `previous.old` alone: it is the older backup
    if !prev.exists() && old.exists() {
        fs::rename(&old, &prev).map_err(|e| write_err(lang, &old, &e))?;
    }
    // `previous` next to `previous.old` is an interrupted install: restore_pending refused it
    // above, so `old` cannot exist here
    if new.exists() {
        fs::remove_dir_all(&new).map_err(|e| write_err(lang, &new, &e))?;
    }
    let m = match backup_into(lang, install, &new, rels, added) {
        Ok(m) => m,
        Err(e) => {
            let _ = fs::remove_dir_all(&new);
            return Err(e);
        }
    };
    if prev.exists() {
        if let Err(e) = fs::rename(&prev, &old) {
            let _ = fs::remove_dir_all(&new);
            return Err(write_err(lang, &prev, &e));
        }
    }
    if let Err(e) = fs::rename(&new, &prev) {
        if old.exists() {
            let _ = fs::rename(&old, &prev);
        }
        let _ = fs::remove_dir_all(&new);
        return Err(write_err(lang, &new, &e));
    }
    // until `commit_backup`, a crash leaves a half-changed tree: block installs until a restore
    mark_pending(install);
    Ok(m)
}

/// The change is done: moves the older backup kept by `stage_backup` out of the way in one
/// rename (to `bin\previous.trash-<ts>\`), then removes the marker, then deletes the trash as
/// far as it goes. A leftover trash folder never counts for pending or restore. When the
/// rename or the marker removal fails, the state stays pending and Err holds the reason.
pub(crate) fn commit_backup(install: &Path) -> Result<(), String> {
    let old = previous_old(install);
    let mut trash = None;
    if old.exists() {
        let to = unique_dir(install, "previous.trash-");
        #[cfg(test)]
        let injected = hooks::FAIL_TRASH_RENAME.with(|c| c.get());
        #[cfg(not(test))]
        let injected = false;
        let r = if injected { Err(io::Error::other("injected rename failure")) } else { fs::rename(&old, &to) };
        r.map_err(|e| e.to_string())?;
        trash = Some(to);
    }
    remove_if_there(&previous_dir(install).join(PENDING_MARKER)).map_err(|e| e.to_string())?;
    if let Some(t) = trash {
        #[cfg(test)]
        if hooks::FAIL_TRASH_DELETE.with(|c| c.get()) {
            return Ok(()); // as if a scanner held a file: the trash stays
        }
        let _ = fs::remove_dir_all(t);
    }
    Ok(())
}

fn backup_into(lang: &str, install: &Path, dir: &Path, rels: &[&str], added: &[&str]) -> Result<Manifest, String> {
    fs::create_dir_all(dir).map_err(|e| write_err(lang, dir, &e))?;
    let own = own_exe_name();
    let mut m = Manifest::default();
    let mut seen = HashSet::new();
    for rel in rels.iter().chain(added) {
        let rel = norm(rel);
        if !safe_rel(&rel) {
            return Err(trf(lang, "err.zip_unsafe", &[("name", &rel)]));
        }
        if is_build_file(&rel) || !seen.insert(rel.to_lowercase()) {
            continue;
        }
        if let Some(dir) = linked_parent(install, &rel) {
            return Err(linked_err(lang, &dir));
        }
        let src = join_rel(install, &rel);
        match fs::symlink_metadata(&src) {
            Ok(meta) if meta.is_file() => {
                // a backed-up file is put back by a restore, so it must not be a protected one
                if is_protected(Path::new(&rel), false, true, &own) {
                    return Err(trf(lang, "err.install_conflict", &[("file", &rel)]));
                }
                copy_plain(&src, &join_rel(&dir.join("files"), &rel)).map_err(|e| write_err(lang, &src, &e))?;
                m.replaced.push(rel);
                #[cfg(test)]
                if hooks::FAIL_BACKUP.with(|c| c.get()) {
                    return Err("injected backup failure".to_string());
                }
            }
            Ok(_) => return Err(trf(lang, "err.install_conflict", &[("file", &rel)])),
            Err(e) if e.kind() == io::ErrorKind::NotFound => {
                // the folders this file needs that do not exist yet
                let parts = parts_of(&rel);
                for depth in 1..parts.len() {
                    let d = parts[..depth].join("/");
                    if !join_rel(install, &d).exists() && !m.added_dirs.contains(&d) {
                        m.added_dirs.push(d);
                    }
                }
                m.added.push(rel);
            }
            Err(e) => return Err(write_err(lang, &src, &e)),
        }
    }
    for name in BUILD_FILES {
        let src = install.join(name);
        if src.is_file() {
            copy_plain(&src, &dir.join("build").join(name)).map_err(|e| write_err(lang, &src, &e))?;
            m.build_files.push(name.to_string());
        }
    }
    let json = serde_json::to_string_pretty(&m).map_err(|e| write_err(lang, dir, &e))?;
    // flushed before the rename: an empty manifest after a power loss would make the backup
    // look spent
    let manifest = dir.join("manifest.json");
    crate::durable::write_atomic(&manifest, json.as_bytes()).map_err(|e| write_err(lang, &manifest, &e))?;
    Ok(m)
}

/// The manifest in `bin\previous\`, when it exists, parses, names only safe paths and backs up
/// no protected file (a restore would overwrite the user's file with it).
fn read_manifest(install: &Path) -> Option<Manifest> {
    let text = fs::read_to_string(previous_dir(install).join("manifest.json")).ok()?;
    let m: Manifest = serde_json::from_str(&text).ok()?;
    let own = own_exe_name();
    let all_safe = m.replaced.iter().chain(&m.added).chain(&m.added_dirs).all(|r| safe_rel(r))
        && !m.replaced.iter().any(|r| is_protected(Path::new(r), false, true, &own))
        && m.build_files.iter().all(|b| is_build_file(b));
    all_safe.then_some(m)
}

/// Whether there is a backup to restore.
pub fn has_previous(install: &Path) -> bool {
    read_manifest(install).is_some()
}

/// The "restore previous version" action: refused while larp runs, otherwise `restore_inner`.
/// Err `err.nothing_to_restore` when there is no backup.
pub fn restore(lang: &str, install: &Path) -> Result<(), String> {
    if larp_running() {
        return Err(crate::procs::running_text(lang).to_string());
    }
    // the last restore put the live files back but left the older backup in `previous.old`:
    // finish that
    if read_manifest(install).is_none() && !previous_dir(install).exists() && previous_old(install).exists() {
        return bring_back_older(lang, install);
    }
    restore_inner(lang, install, None)
}

/// Takes back a backup staged by `stage_backup` before any live file was written: nothing is
/// deleted (no added file was written), the unchanged files are left alone, the older backup
/// comes back. Runs while larp runs too, since it writes no live file that changed.
pub(crate) fn unstage_backup(lang: &str, install: &Path) -> Result<(), String> {
    restore_inner(lang, install, Some(&HashSet::new()))
}

/// Copies `src` over `dst` unless `dst` already has the same bytes (which also leaves an
/// untouched read-only file alone).
fn put_back(src: &Path, dst: &Path) -> io::Result<()> {
    if let (Ok(a), Ok(b)) = (fs::metadata(src), fs::metadata(dst)) {
        if b.is_file() && a.len() == b.len() && fs::read(src)? == fs::read(dst)? {
            return Ok(());
        }
    }
    // a live file: written as `<file>.new`, flushed, then renamed over the old one
    if let Some(dir) = dst.parent() {
        fs::create_dir_all(dir)?;
    }
    crate::durable::replace_with_copy(src, dst)
}

fn remove_if_there(p: &Path) -> io::Result<()> {
    match fs::remove_file(p) {
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(()),
        r => r,
    }
}

/// Puts the replaced files back, deletes the added ones (and their folders once empty),
/// restores the BUILD files (a BUILD-LOCAL.txt that was not backed up is deleted), then clears
/// `bin\previous\` and brings back an older backup kept in `bin\previous.old\`.
/// - An added file under a protected path (`data\` etc.) is never deleted: the user may have
///   written to it since. A default file left behind is harmless.
/// - `moved`: after a failed install, only these added files are deleted; the others were
///   never written by the install.
/// - Nothing is written through a linked folder.
///
/// When a step fails the rest still runs, the backup is kept and marked `RESTORE-PENDING`.
fn restore_inner(lang: &str, install: &Path, moved: Option<&HashSet<String>>) -> Result<(), String> {
    let m = read_manifest(install).ok_or_else(|| tr(lang, "err.nothing_to_restore").to_string())?;
    let prev = previous_dir(install);
    let own = own_exe_name();
    let mut errs: Vec<String> = Vec::new();
    for rel in &m.replaced {
        let r = if let Some(dir) = linked_parent(install, rel) {
            Err(io::Error::other(linked_err(lang, &dir)))
        } else {
            put_back(&join_rel(&prev.join("files"), rel), &join_rel(install, rel))
        };
        if let Err(e) = r {
            errs.push(format!("{rel}: {e}"));
        }
    }
    for rel in &m.added {
        if is_protected(Path::new(rel), false, true, &own) || moved.is_some_and(|mv| !mv.contains(rel)) {
            continue;
        }
        let r = if let Some(dir) = linked_parent(install, rel) {
            Err(io::Error::other(linked_err(lang, &dir)))
        } else {
            remove_if_there(&join_rel(install, rel))
        };
        if let Err(e) = r {
            errs.push(format!("{rel}: {e}"));
        }
    }
    let mut dirs = m.added_dirs.clone();
    dirs.sort_by_key(|d| std::cmp::Reverse(parts_of(d).len()));
    for d in dirs {
        if is_protected(Path::new(&d), false, true, &own) || linked_parent(install, &d).is_some() || is_link(&join_rel(install, &d)) {
            continue;
        }
        let _ = fs::remove_dir(join_rel(install, &d)); // only succeeds when empty
    }
    for name in BUILD_FILES {
        let dst = install.join(name);
        let r = if m.build_files.iter().any(|b| b.eq_ignore_ascii_case(name)) {
            put_back(&prev.join("build").join(name), &dst)
        } else if name == "BUILD-LOCAL.txt" {
            remove_if_there(&dst)
        } else {
            Ok(())
        };
        if let Err(e) = r {
            errs.push(format!("{name}: {e}"));
        }
    }
    if !errs.is_empty() {
        mark_pending(install);
        return Err(trf(lang, "err.restore_failed", &[("e", &errs.join("; "))]));
    }
    // The live files are back. Removing the manifest is the point of no return: without it the
    // backup is spent and a leftover marker means nothing. The marker goes last.
    if let Err(e) = fs::remove_file(prev.join("manifest.json")) {
        mark_pending(install);
        return Err(trf(lang, "err.restore_failed", &[("e", &e.to_string())]));
    }
    let _ = fs::remove_dir_all(prev.join("files"));
    let _ = fs::remove_dir_all(prev.join("build"));
    let _ = fs::remove_file(prev.join(PENDING_MARKER));
    let _ = fs::remove_dir_all(&prev);
    // if `previous` could not be removed, `stage_backup` sets it aside and brings `.old` back
    // later
    bring_back_older(lang, install)
}

/// Renames a lone `bin\previous.old\` (the older backup, left alone by a restore) back to
/// `bin\previous\`, with a few retries for a scanner holding a handle. Err
/// `err.restore_older_kept` when it stays: the live files are restored already, and the next
/// restore or install finishes the rename.
fn bring_back_older(lang: &str, install: &Path) -> Result<(), String> {
    let (prev, old) = (previous_dir(install), previous_old(install));
    if !old.exists() || prev.exists() {
        return Ok(());
    }
    let mut last = None;
    for attempt in 0..5 {
        if attempt > 0 {
            std::thread::sleep(std::time::Duration::from_millis(200));
        }
        #[cfg(test)]
        let injected = hooks::FAIL_BRING_BACK.with(|c| {
            let n = c.get();
            c.set(n.saturating_sub(1));
            n > 0
        });
        #[cfg(not(test))]
        let injected = false;
        let r = if injected { Err(io::Error::other("injected rename failure")) } else { fs::rename(&old, &prev) };
        match r {
            Ok(()) => return Ok(()),
            Err(e) => last = Some(e),
        }
    }
    let e = last.map(|e| e.to_string()).unwrap_or_default();
    Err(trf(lang, "err.restore_older_kept", &[("e", &e)]))
}

/// Removes the staging folder an install left when it was killed during extraction, before it
/// touched any live file (a restore is not pending then). Nothing while larp runs or a restore
/// is pending. True when one was removed.
pub fn clear_stale_staging(lang: &str, install: &Path) -> Result<bool, String> {
    let staging = install.join(STAGING);
    if fs::symlink_metadata(&staging).is_err() || restore_pending(install) || larp_running() {
        return Ok(false);
    }
    // a link is removed itself, never followed
    let r = if is_link(&staging) { fs::remove_dir(&staging).or_else(|_| fs::remove_file(&staging)) } else { fs::remove_dir_all(&staging) };
    r.map_err(|e| write_err(lang, &staging, &e))?;
    Ok(true)
}

/// Runs the restore when dropped during a panic while armed.
struct RestoreOnPanic<'a> {
    lang: &'a str,
    install: &'a Path,
    moved: HashSet<String>,
    armed: bool,
}

impl Drop for RestoreOnPanic<'_> {
    fn drop(&mut self) {
        if self.armed && std::thread::panicking() {
            let _ = restore_inner(self.lang, self.install, Some(&self.moved));
        }
    }
}

// ---------------------------------------------------------------- install

struct Planned {
    index: usize,
    rel: String,
    size: u64,
    exists: bool,
}

/// Installs a release zip into `install`:
/// 1. refuses while larp runs or a failed restore waits; reads the zip, finds its root folder
///    and checks every entry;
/// 2. plans the files to write, leaving out protected paths (`from_full`: the FULL zip, which
///    may add missing files under `data\` etc.) and checks the free space. A file below a
///    linked folder (junction or symlink) refuses the install, except under the user-data
///    folders, where it is skipped with a note;
/// 3. extracts the planned files into `install\.larp-launcher-staging\`;
/// 4. checks again that larp is not running, then backs up into `bin\previous\` (the older
///    backup is kept until the install has succeeded);
/// 5. moves the staged files into place; when a move fails, everything is restored, the older
///    backup included.
///
/// The staging folder is removed on every path, a panic included. When every file is in place
/// but the older backup cannot be set aside, the install counts as done: Ok, with the reason in
/// `Manifest::commit_warning` and the backup left pending.
pub fn install_zip(lang: &str, install: &Path, zip_path: &Path, from_full: bool, on_line: &dyn Fn(&str)) -> Result<Manifest, String> {
    if larp_running() {
        return Err(crate::procs::running_text(lang).to_string());
    }
    if !install.is_dir() {
        return Err(trf(lang, "err.dir_not_found", &[("p", &install.display().to_string())]));
    }
    // only into a larp folder: a first install goes through `install_first`, and a folder that
    // is neither (it lost larp, or other files came in) is never filled with larp
    if restore_pending(install) {
        return Err(tr(lang, "err.restore_pending").to_string());
    }
    // a damaged larp folder (bin\larp.exe gone) may be repaired: the caller installs the full
    // package (start_install), with the usual backup of what it replaces
    if !crate::paths::is_larp_dir(install) && !crate::paths::is_damaged_larp_dir(install) {
        return Err(trf(lang, "err.not_larp_dir", &[("p", &install.display().to_string())]));
    }
    let invalid = |e: &dyn std::fmt::Display| trf(lang, "err.zip_invalid", &[("e", &e.to_string())]);
    let file = fs::File::open(zip_path)
        .map_err(|e| trf(lang, "err.read_file", &[("file", &zip_path.display().to_string()), ("e", &e.to_string())]))?;
    let mut archive = ZipArchive::new(BufReader::new(file)).map_err(|e| invalid(&e))?;
    let root = zip_root(lang, &mut archive)?;
    let files = checked_files(lang, &mut archive)?;

    // plan
    let own = own_exe_name();
    // files a bundle mod (VISE) recorded under bin\ stay as they are (bundle.rs)
    let kept = crate::bundle::kept_paths(install);
    let mut plan: Vec<Planned> = Vec::new();
    let mut seen = HashSet::new();
    let mut skipped_links: Vec<String> = Vec::new();
    for (index, name, size) in files {
        let Some(rel) = strip_root(&name, &root) else { continue };
        let rel = rel.to_string();
        if !seen.insert(rel.to_lowercase()) {
            return Err(trf(lang, "err.zip_unsafe", &[("name", &name)]));
        }
        let exists = match fs::symlink_metadata(join_rel(install, &rel)) {
            Ok(m) if m.is_file() => true,
            Ok(_) => return Err(trf(lang, "err.install_conflict", &[("file", &rel)])),
            Err(_) => false,
        };
        if is_protected(Path::new(&rel), from_full, exists, &own) || kept.contains(&norm(&rel).to_lowercase()) {
            continue;
        }
        if let Some(dir) = linked_parent(install, &rel) {
            // a user-data folder moved elsewhere by a link (`mklink /J cache D:\...`): its new
            // files are skipped, the rest is installed; any other linked folder refuses all
            if !is_data_path(&rel) {
                return Err(linked_err(lang, &dir));
            }
            if !skipped_links.contains(&dir) {
                on_line(&trf(lang, "msg.install_skip_linked", &[("folder", &dir.replace('/', "\\"))]));
                skipped_links.push(dir);
            }
            continue;
        }
        plan.push(Planned { index, rel, size, exists });
    }
    let backup_bytes: u64 = plan.iter().filter(|p| p.exists).map(|p| file_len(&join_rel(install, &p.rel))).sum::<u64>()
        + BUILD_FILES.iter().map(|b| file_len(&install.join(b))).sum::<u64>();
    let staged_bytes: u64 = plan.iter().map(|p| p.size).sum();
    check_space(lang, install, staged_bytes.saturating_add(backup_bytes))?;

    // stage
    let staging = install.join(STAGING);
    if is_link(&staging) {
        return Err(linked_err(lang, STAGING));
    }
    let _staging_guard = DirGuard(staging.clone());
    on_line(tr(lang, "msg.install_extract"));
    stage(lang, &mut archive, &staging, &plan)?;

    // back up
    if larp_running() {
        return Err(crate::procs::running_text(lang).to_string());
    }
    on_line(tr(lang, "msg.install_backup"));
    let replaced: Vec<&str> = plan.iter().filter(|p| p.exists).map(|p| p.rel.as_str()).collect();
    let added: Vec<&str> = plan.iter().filter(|p| !p.exists).map(|p| p.rel.as_str()).collect();
    let manifest = stage_backup(lang, install, &replaced, &added)?;

    // move into place
    on_line(tr(lang, "msg.install_apply"));
    let mut guard = RestoreOnPanic { lang, install, moved: HashSet::new(), armed: true };
    for (i, p) in plan.iter().enumerate() {
        #[cfg(test)]
        if hooks::CRASH_AT_MOVE.with(|c| c.get()) == Some(i) {
            guard.armed = false; // a killed process runs no restore
            return Err("simulated crash".to_string());
        }
        if let Err(e) = move_one(lang, &staging, install, p, i) {
            guard.armed = false;
            on_line(tr(lang, "msg.install_restoring"));
            return Err(match restore_inner(lang, install, Some(&guard.moved)) {
                Ok(()) => trf(lang, "err.install_failed", &[("e", &e)]),
                Err(re) => trf(lang, "err.install_restore_failed", &[("e", &e), ("restore", &re)]),
            });
        }
        guard.moved.insert(p.rel.clone());
    }
    guard.armed = false;
    let mut manifest = manifest;
    manifest.commit_warning = commit_backup(install).err().map(|e| trf(lang, "err.install_commit", &[("e", &e)]));
    Ok(manifest)
}

/// Extracts the planned files into `staging` (created anew), each one size-checked and flushed
/// to disk. The caller has refused a `staging` that is a link and removes it afterwards (a
/// `DirGuard`).
fn stage<R: Read + Seek>(lang: &str, archive: &mut ZipArchive<R>, staging: &Path, plan: &[Planned]) -> Result<(), String> {
    let invalid = |e: &dyn std::fmt::Display| trf(lang, "err.zip_invalid", &[("e", &e.to_string())]);
    if staging.exists() {
        fs::remove_dir_all(staging).map_err(|e| write_err(lang, staging, &e))?;
    }
    fs::create_dir_all(staging).map_err(|e| write_err(lang, staging, &e))?;
    for p in plan {
        let mut entry = archive.by_index(p.index).map_err(|e| invalid(&e))?;
        let out_path = join_rel(staging, &p.rel);
        if let Some(dir) = out_path.parent() {
            fs::create_dir_all(dir).map_err(|e| write_err(lang, dir, &e))?;
        }
        let mut out = fs::File::create(&out_path).map_err(|e| write_err(lang, &out_path, &e))?;
        // at most one byte more than announced; the zip crate checks the CRC at the end
        let n = io::copy(&mut (&mut entry).take(p.size.saturating_add(1)), &mut out).map_err(|e| invalid(&e))?;
        if n != p.size {
            return Err(invalid(&format!("{}: size", p.rel)));
        }
        // on disk before it is moved into place
        out.sync_all().map_err(|e| write_err(lang, &out_path, &e))?;
    }
    Ok(())
}

/// The marker a first install writes into its folder beside the target before anything else, so
/// that a leftover of a killed install is recognised as the launcher's own (`clear_stale_new`).
pub const NEW_MARKER: &str = ".larp-launcher-new";

/// The folder in the new-install folder that becomes the larp folder (renamed onto the target).
const NEW_CONTENT: &str = "Larp";

/// Where a first install into `install` builds the new larp folder: beside it, in the same
/// parent (so the final rename stays on one drive), as `.<name>.larp-launcher-new`.
pub fn new_dir_of(install: &Path) -> Option<PathBuf> {
    let name = install.file_name()?.to_string_lossy().into_owned();
    Some(install.parent()?.join(format!(".{name}{NEW_MARKER}")))
}

/// Whether `dir` is a first install's folder the launcher made: a real folder (no link) with
/// the marker file in it.
pub(crate) fn is_own_new_dir(dir: &Path) -> bool {
    fs::symlink_metadata(dir).is_ok_and(|m| m.is_dir() && !m.file_type().is_symlink())
        && fs::symlink_metadata(dir.join(NEW_MARKER)).is_ok_and(|m| m.is_file())
}

/// Removes what a killed first install into `install` left beside it: the folder from
/// `new_dir_of`, only when it has the marker and is no link (links inside are removed, never
/// followed). The caller makes sure no job runs for `install` (this window's slot, and the
/// folder lock of other windows). True when one was removed.
pub fn clear_stale_new(lang: &str, install: &Path) -> Result<bool, String> {
    let Some(dir) = new_dir_of(install) else { return Ok(false) };
    if !is_own_new_dir(&dir) {
        return Ok(false);
    }
    fs::remove_dir_all(&dir).map_err(|e| write_err(lang, &dir, &e))?;
    Ok(true)
}

/// Removes the new-install folder when dropped (error, panic, and after the rename, when only
/// the marker is left), unless it became a link meanwhile.
struct NewDirGuard {
    dir: PathBuf,
    armed: bool,
}

impl Drop for NewDirGuard {
    fn drop(&mut self) {
        if self.armed && !is_link(&self.dir) {
            let _ = fs::remove_dir_all(&self.dir);
        }
    }
}

/// Test hook of `install_first`: called at its steps ("staged": everything extracted; "swap":
/// right before the target is replaced); an Err there fails the install.
#[cfg(test)]
fn fresh_step(step: &str) -> Result<(), String> {
    hooks::FRESH_STEP.with(|h| h.borrow().as_ref().map_or(Ok(()), |f| f(step)))
}

/// A first install into `install`, which must be missing (its parent exists) or hold only the
/// launcher's own entries (`paths::is_fresh_dir`), else `err.target_not_empty`: needs the FULL
/// zip (`from_full`, and `bin/larp.exe` in it). Builds the complete larp folder beside the
/// target (`new_dir_of`, marker first) and only then puts it in place in one step: `unlock`
/// releases the caller's job lock in the target, the empty target is removed (`remove_dir`,
/// never more) and the new folder is renamed onto it. A target that is no longer empty then is
/// refused (`err.target_not_empty`) and left as it is. On any failure, a panic included, only
/// the folder beside it is removed, so nothing in the target is ever deleted; a killed install
/// leaves that folder, which `clear_stale_new` recognises. There is nothing to back up: no
/// `bin\previous`, no manifest. Protected paths are still left out.
pub fn install_first(
    lang: &str,
    install: &Path,
    zip_path: &Path,
    from_full: bool,
    unlock: &mut dyn FnMut(),
    on_line: &dyn Fn(&str),
) -> Result<Manifest, String> {
    if larp_running() {
        return Err(crate::procs::running_text(lang).to_string());
    }
    let shown = install.display().to_string();
    if !crate::paths::is_fresh_dir(install) {
        return Err(trf(lang, "err.target_not_empty", &[("p", &shown)]));
    }
    let parent = install.parent().filter(|p| p.is_dir());
    let (Some(_), Some(new_dir)) = (parent, new_dir_of(install)) else {
        let p = install.parent().unwrap_or(install).display().to_string();
        return Err(trf(lang, "err.dir_not_found", &[("p", &p)]));
    };
    if !from_full {
        return Err(tr(lang, "err.fresh_needs_full").to_string());
    }
    let invalid = |e: &dyn std::fmt::Display| trf(lang, "err.zip_invalid", &[("e", &e.to_string())]);
    let file = fs::File::open(zip_path)
        .map_err(|e| trf(lang, "err.read_file", &[("file", &zip_path.display().to_string()), ("e", &e.to_string())]))?;
    let mut archive = ZipArchive::new(BufReader::new(file)).map_err(|e| invalid(&e))?;
    let root = zip_root(lang, &mut archive)?;
    let files = checked_files(lang, &mut archive)?;
    let own = own_exe_name();
    let mut plan: Vec<Planned> = Vec::new();
    let mut seen = HashSet::new();
    for (index, name, size) in files {
        let Some(rel) = strip_root(&name, &root) else { continue };
        let rel = rel.to_string();
        if !seen.insert(rel.to_lowercase()) {
            return Err(trf(lang, "err.zip_unsafe", &[("name", &name)]));
        }
        if is_protected(Path::new(&rel), true, false, &own) {
            continue;
        }
        plan.push(Planned { index, rel, size, exists: false });
    }
    let is_exe = |p: &Planned| norm(&p.rel).eq_ignore_ascii_case("bin/larp.exe");
    if !plan.iter().any(is_exe) {
        return Err(tr(lang, "err.zip_layout").to_string());
    }
    // larp.exe last: a new folder that stops half-way is no larp folder
    plan.sort_by_key(is_exe);
    let staged_bytes: u64 = plan.iter().map(|p| p.size).sum();
    check_space(lang, parent.unwrap_or(install), staged_bytes)?;

    // the folder beside the target: a leftover of a killed install goes first (the caller holds
    // the job slot and the target's lock); anything else of that name is not ours
    clear_stale_new(lang, install)?;
    if fs::symlink_metadata(&new_dir).is_ok() {
        return Err(trf(lang, "err.target_not_empty", &[("p", &new_dir.display().to_string())]));
    }
    fs::create_dir(&new_dir).map_err(|e| write_err(lang, &new_dir, &e))?;
    #[cfg_attr(not(test), allow(unused_mut))]
    let mut guard = NewDirGuard { dir: new_dir.clone(), armed: true };
    crate::durable::write_atomic(&new_dir.join(NEW_MARKER), shown.as_bytes())
        .map_err(|e| write_err(lang, &new_dir.join(NEW_MARKER), &e))?;
    on_line(&trf(lang, "msg.install_fresh", &[("p", &shown)]));
    on_line(tr(lang, "msg.install_extract"));
    let content = new_dir.join(NEW_CONTENT);
    stage(lang, &mut archive, &content, &plan)?;
    #[cfg(test)]
    {
        if hooks::CRASH_FRESH.with(|c| c.get()) {
            guard.armed = false; // a killed process cleans nothing up
            return Err("simulated crash".to_string());
        }
        fresh_step("staged")?;
    }

    // put it in place
    on_line(tr(lang, "msg.install_apply"));
    unlock();
    #[cfg(test)]
    fresh_step("swap")?;
    let existed = fs::symlink_metadata(install).is_ok();
    if existed {
        if !crate::paths::is_fresh_dir(install) {
            return Err(trf(lang, "err.target_not_empty", &[("p", &shown)]));
        }
        // only the launcher's own entries are there: a lock file nobody holds, a staging folder
        let _ = fs::remove_file(install.join(crate::joblock::LOCK_FILE));
        let staging = install.join(STAGING);
        let _ = if is_link(&staging) { fs::remove_dir(&staging) } else { fs::remove_dir_all(&staging) };
        // only an empty folder goes; anything that arrived meanwhile stops the install
        if fs::remove_dir(install).is_err() {
            return Err(trf(lang, "err.target_not_empty", &[("p", &shown)]));
        }
    }
    if let Err(e) = rename_retrying(&content, install) {
        if existed {
            let _ = fs::create_dir(install); // the empty folder the user had
        }
        return Err(trf(lang, "err.install_failed", &[("e", &format!("{}: {e}", install.display()))]));
    }
    // the guard removes the folder beside it, only the marker is left there
    drop(guard);
    Ok(Manifest::default())
}

/// `fs::rename` of a folder, tried a few times: right after extraction a virus scanner or the
/// search indexer may still hold a file in it for a moment.
fn rename_retrying(from: &Path, to: &Path) -> io::Result<()> {
    let mut tries = 0;
    loop {
        match fs::rename(from, to) {
            Ok(()) => return Ok(()),
            Err(e) if tries < 9 && e.kind() != io::ErrorKind::AlreadyExists && fs::symlink_metadata(to).is_err() => {
                tries += 1;
                std::thread::sleep(std::time::Duration::from_millis(100));
            }
            Err(e) => return Err(e),
        }
    }
}

fn move_one(lang: &str, staging: &Path, install: &Path, p: &Planned, index: usize) -> Result<(), String> {
    #[cfg(test)]
    {
        hooks::BEFORE_MOVE.with(|h| {
            if let Some(f) = h.borrow().as_ref() {
                f(index)
            }
        });
        if hooks::FAIL_AT_MOVE.with(|c| c.get()) == Some(index) {
            return Err("injected failure".to_string());
        }
    }
    let _ = index;
    let src = join_rel(staging, &p.rel);
    let dst = join_rel(install, &p.rel);
    // a file that appeared since the plan has no backup: do not replace it
    if !p.exists && fs::symlink_metadata(&dst).is_ok() {
        return Err(trf(lang, "err.install_conflict", &[("file", &p.rel)]));
    }
    if let Some(dir) = linked_parent(install, &p.rel) {
        return Err(linked_err(lang, &dir));
    }
    if let Some(dir) = dst.parent() {
        fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", p.rel))?;
    }
    fs::rename(&src, &dst).map_err(|e| format!("{}: {e}", p.rel))
}

/// After a successful release install: BUILD-LOCAL.txt no longer describes what is installed,
/// so it is removed in every case (`install_zip` backed it up). Saving the installed tag in
/// launcher.json is the caller's job (Task 5).
pub fn finish_release_install(install: &Path, _release: &Release) -> io::Result<()> {
    remove_if_there(&install.join("BUILD-LOCAL.txt"))
}

#[cfg(test)]
#[path = "install_tests.rs"]
mod tests;
