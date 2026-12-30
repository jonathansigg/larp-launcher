//! Restoring larp-more-better's saves and settings, and its backups as a zip (a file, or Google
//! Drive). A backup is a folder `launcher-backups\<stamp>\` as `lmb::backup` makes it; a zip is the
//! same tree with a `MARKER` and becomes such a folder before anything of it is restored.

use crate::i18n::{tr, trf};
use crate::lmb::{self, BACKUPS, MOVED_DATA};
use crate::lmb_settings;
use crate::mods::write_err;
use serde::{Deserialize, Serialize};
use std::fs;
use std::io::{self, Read};
use std::path::{Path, PathBuf};

const MARKER: &str = "larp-more-better-backup.json";
const FORMAT: u32 = 1;
const DATA: &str = "data";
/// The work folder of a zip made or read here.
const WORK: &str = ".zip";
/// Saves are small; more than this is not a backup.
const MAX_BYTES: u64 = 4 << 30;

#[derive(Serialize, Deserialize)]
struct Marker {
    format: u32,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Entry {
    /// The folder's name, what `restore` takes.
    pub id: String,
    /// Unix seconds.
    pub created: u64,
    pub files: usize,
    pub size: u64,
}

/// The time in a backup folder's name, `<stamp>` or `<stamp>-<n>`; None: another folder.
fn stamp_of(name: &str) -> Option<u64> {
    let digits = |s: &str| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit());
    let (stamp, n) = name.split_once('-').unwrap_or((name, "1"));
    (digits(stamp) && digits(n)).then(|| stamp.parse().ok()).flatten()
}

fn count(dir: &Path, files: &mut usize, size: &mut u64) {
    for e in fs::read_dir(dir).into_iter().flatten().flatten() {
        match e.metadata() {
            Ok(m) if m.is_dir() => count(&e.path(), files, size),
            Ok(m) if m.is_file() => {
                *files += 1;
                *size += m.len();
            }
            _ => {}
        }
    }
}

/// The backups in `dir`, newest first. Only reads.
pub fn list(dir: &Path) -> Vec<Entry> {
    let mut out = Vec::new();
    for e in fs::read_dir(dir.join(BACKUPS)).into_iter().flatten().flatten() {
        let id = e.file_name().to_string_lossy().into_owned();
        let Some(created) = stamp_of(&id).filter(|_| e.file_type().is_ok_and(|t| t.is_dir())) else { continue };
        let (mut files, mut size) = (0, 0);
        count(&e.path(), &mut files, &mut size);
        if files > 0 {
            out.push(Entry { id, created, files, size });
        }
    }
    out.sort_by(|a, b| b.created.cmp(&a.created).then_with(|| b.id.len().cmp(&a.id.len())).then_with(|| b.id.cmp(&a.id)));
    out
}

/// What is restored as a whole, with its place: the saves folder of a title, a settings file. The
/// same choice as `lmb::copy_wanted`; links in a backup are not followed.
fn units(from: &Path, to: &Path, titles: bool, out: &mut Vec<(PathBuf, PathBuf)>) -> io::Result<()> {
    let entries = match fs::read_dir(from) {
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(()),
        r => r?,
    };
    for e in entries {
        let e = e?;
        let (path, to) = (e.path(), to.join(e.file_name()));
        if crate::common::is_link(&path) {
            continue;
        }
        if lmb::backed_up(&e.file_name().to_string_lossy()) {
            // a saves folder that a link moved elsewhere stays there, as `copy_wanted` follows it
            out.push((path, fs::canonicalize(&to).unwrap_or(to)));
        } else if titles && path.is_dir() {
            units(&path, &to, false, out)?;
        }
    }
    Ok(())
}

fn beside(path: &Path, end: &str) -> PathBuf {
    let mut name = path.file_name().unwrap_or_default().to_os_string();
    name.push(end);
    path.with_file_name(name)
}

fn delete(path: &Path) -> io::Result<()> {
    match fs::symlink_metadata(path) {
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(()),
        Err(e) => Err(e),
        Ok(m) if m.is_dir() => fs::remove_dir_all(path),
        Ok(_) => fs::remove_file(path),
    }
}

/// Puts the backup `id` back: each saves folder and settings file in it replaces the one that is
/// there, what the backup does not have stays. What is there now is backed up first; returns that
/// backup. On an error everything is as before. The caller has checked that nothing runs and holds
/// their start lock.
pub fn restore(lang: &str, dir: &Path, id: &str, stamp: u64) -> Result<Option<PathBuf>, String> {
    restore_with(lang, dir, id, stamp, &mut |from, to| fs::rename(from, to))
}

/// `mv` puts a restored copy in place (a test makes it fail).
fn restore_with(
    lang: &str,
    dir: &Path,
    id: &str,
    stamp: u64,
    mv: &mut dyn FnMut(&Path, &Path) -> io::Result<()>,
) -> Result<Option<PathBuf>, String> {
    let from = dir.join(BACKUPS).join(id);
    let read = |e: io::Error| trf(lang, "err.read_file", &[("file", &from.display().to_string()), ("e", &e.to_string())]);
    if stamp_of(id).is_none() || !from.is_dir() || lmb::linked(dir, &from) {
        return Err(trf(lang, "err.lmb_backup_invalid", &[("p", id)]));
    }
    // their unfinished settings change would come over the restored file
    if dir.join(lmb_settings::PENDING).exists() {
        return Err(tr(lang, "err.lmb_settings_open").into());
    }
    let mut list = Vec::new();
    units(&from.join(DATA), &dir.join(DATA), true, &mut list).map_err(read)?;
    if from.join(MOVED_DATA).is_dir() {
        // only where the engine keeps them now; a path from a backup's own settings is not trusted
        let now = lmb::moved_data(dir).filter(|d| d.is_dir()).ok_or_else(|| tr(lang, "err.lmb_restore_moved").to_string())?;
        units(&from.join(MOVED_DATA), &now, true, &mut list).map_err(read)?;
    }
    units(&from, dir, false, &mut list).map_err(read)?;
    if list.is_empty() {
        return Err(trf(lang, "err.lmb_backup_invalid", &[("p", id)]));
    }
    let safety = lmb::backup(lang, dir, stamp)?;

    let mut done: Vec<&Path> = Vec::new();
    let mut run = || -> Result<(), String> {
        // all copies first: a full disk changes nothing
        for (src, to) in &list {
            let new = beside(to, ".launcher-new");
            let mut copied = 0;
            let staged = delete(&new).and_then(|()| {
                if src.is_dir() {
                    // also when it is empty
                    fs::create_dir_all(&new)?;
                }
                lmb::copy_tree(src, &new, &mut copied)
            });
            staged.map_err(|e| write_err(lang, to, &e))?;
        }
        for (_, to) in &list {
            let (new, old) = (beside(to, ".launcher-new"), beside(to, ".launcher-old"));
            let there = fs::symlink_metadata(to).is_ok();
            let mut swap = || -> io::Result<()> {
                delete(&old)?;
                if there {
                    fs::rename(to, &old)?;
                }
                mv(&new, to).inspect_err(|_| {
                    if there {
                        let _ = fs::rename(&old, to);
                    }
                })
            };
            swap().map_err(|e| write_err(lang, to, &e))?;
            done.push(to);
        }
        Ok(())
    };
    let result = run();
    if result.is_err() {
        for to in done.iter().rev() {
            let old = beside(to, ".launcher-old");
            let _ = delete(to);
            if fs::symlink_metadata(&old).is_ok() {
                let _ = fs::rename(&old, to);
            }
        }
    }
    for (_, to) in &list {
        let _ = delete(&beside(to, ".launcher-new"));
        // what could not go back after an error stays
        if result.is_ok() {
            let _ = delete(&beside(to, ".launcher-old"));
        }
    }
    result.map(|()| safety)
}

// ---------------------------------------------------------------- zip

/// `larp-more-better-backup-<stamp>.zip`, `stamp` as `backup::now_stamps` has it.
pub fn zip_name(stamp: &str) -> String {
    format!("larp-more-better-backup-{stamp}.zip")
}

pub fn is_zip_name(name: &str) -> bool {
    name.strip_prefix("larp-more-better-backup-").is_some_and(|r| crate::backup::is_auto_name(&format!("larp-backup-{r}")))
}

fn work(lang: &str, dir: &Path) -> Result<PathBuf, String> {
    let work = dir.join(BACKUPS).join(WORK);
    if lmb::linked(dir, &work) {
        return Err(write_err(lang, &work, &"link"));
    }
    delete(&work).map_err(|e| write_err(lang, &work, &e))?;
    Ok(work)
}

/// Writes a new backup of `dir` as the zip `to`; returns how many files it has, 0 without a zip
/// when there is nothing to back up.
pub fn export(lang: &str, dir: &Path, to: &Path) -> Result<usize, String> {
    let work = work(lang, dir)?;
    let files = lmb::backup_to(lang, dir, &work)?;
    if files == 0 {
        return Ok(0);
    }
    let part = beside(to, ".part");
    let written = zip_folder(&work, &part).and_then(|()| fs::rename(&part, to));
    let _ = delete(&work);
    written.map_err(|e| {
        let _ = fs::remove_file(&part);
        write_err(lang, to, &e)
    })?;
    Ok(files)
}

fn zip_folder(from: &Path, to: &Path) -> io::Result<()> {
    fn add(z: &mut zip::ZipWriter<fs::File>, from: &Path, at: &str) -> io::Result<()> {
        let options = zip::write::SimpleFileOptions::default().large_file(true);
        for e in fs::read_dir(from)? {
            let e = e?;
            let name = format!("{at}{}", e.file_name().to_string_lossy());
            if e.file_type()?.is_dir() {
                add(z, &e.path(), &format!("{name}/"))?;
            } else {
                z.start_file(name, options)?;
                io::copy(&mut fs::File::open(e.path())?, z)?;
            }
        }
        Ok(())
    }
    let mut z = zip::ZipWriter::new(fs::File::create(to)?);
    z.start_file(MARKER, zip::write::SimpleFileOptions::default())?;
    serde_json::to_writer(&mut z, &Marker { format: FORMAT })?;
    add(&mut z, from, "")?;
    z.finish()?.sync_all()
}

/// Whether a backup of ours has a file at `rel`.
fn expected(rel: &str) -> bool {
    let parts: Vec<&str> = rel.split('/').collect();
    match parts[..] {
        [DATA | MOVED_DATA, second, ..] if lmb::backed_up(second) => true,
        [DATA | MOVED_DATA, _, third, ..] => lmb::backed_up(third),
        [first, ..] => lmb::backed_up(first),
        [] => false,
    }
}

/// Unpacks the backup `zip` into a new folder in `launcher-backups`; returns its id for `restore`.
pub fn import(lang: &str, dir: &Path, zip: &Path, stamp: u64) -> Result<String, String> {
    let shown = zip.file_name().unwrap_or_default().to_string_lossy().into_owned();
    let none = || trf(lang, "err.lmb_backup_invalid", &[("p", &shown)]);
    let mut archive = fs::File::open(zip).ok().and_then(|f| zip::ZipArchive::new(f).ok()).ok_or_else(none)?;
    let files = crate::common::checked_files(lang, &mut archive)?;
    let marker = files.iter().find(|f| f.1 == MARKER).map(|f| f.0).ok_or_else(none)?;
    let mut text = String::new();
    archive.by_index(marker).ok().and_then(|f| f.take(4096).read_to_string(&mut text).ok()).ok_or_else(none)?;
    let known = serde_json::from_str::<Marker>(&text).is_ok_and(|m| m.format == FORMAT);
    let files: Vec<_> = files.into_iter().filter(|f| f.0 != marker).collect();
    let size = files.iter().try_fold(0u64, |a, f| a.checked_add(f.2));
    if !known || files.is_empty() || !files.iter().all(|f| expected(&f.1)) || size.is_none_or(|s| s > MAX_BYTES) {
        return Err(none());
    }
    let work = work(lang, dir)?;
    let result = files.iter().try_for_each(|(i, rel, size)| {
        let to = work.join(rel);
        let fail = |e: io::Error| write_err(lang, &to, &e);
        fs::create_dir_all(to.parent().unwrap_or(&work)).map_err(fail)?;
        let mut from = archive.by_index(*i).map_err(|_| none())?.take(size + 1);
        let mut out = fs::File::create(&to).map_err(fail)?;
        // a wrong checksum is an error of the copy
        if io::copy(&mut from, &mut out).map_err(fail)? != *size {
            return Err(none());
        }
        Ok(())
    });
    let id = (1..).map(|n| if n == 1 { stamp.to_string() } else { format!("{stamp}-{n}") }).find(|n| !dir.join(BACKUPS).join(n).exists());
    let id = id.unwrap_or_default();
    let result = result.and_then(|()| fs::rename(&work, dir.join(BACKUPS).join(&id)).map_err(|e| write_err(lang, &work, &e)));
    let _ = delete(&work);
    result.map(|()| id)
}

#[cfg(test)]
#[path = "lmb_backup_tests.rs"]
mod tests;
