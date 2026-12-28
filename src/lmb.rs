//! larp-more-better, a second engine beside larp (issue #15). It has its own launcher for setup and
//! settings; this module only installs and updates its release zip in a folder of its own, starts
//! it and copies its saves. It never writes anything that `release-manifest.json` does not name, and
//! nothing of the user's even if the manifest names it. Windows only: the release is.

use crate::i18n::{tr, trf};
use crate::releases::Asset;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fs;
use std::io::{self, Read};
use std::path::{Path, PathBuf};

pub const OWNER: &str = "larp-more-better";
pub const REPO: &str = "larp-more-better";
/// Their launcher: the setup, the settings and `--play`.
pub const EXE: &str = "larp-launcher.exe";
const MANIFEST: &str = "release-manifest.json";
const FORMAT: &str = "moonshot-v1";
const BACKUPS: &str = "launcher-backups";
const PREVIOUS: &str = ".launcher-update-previous";

/// First path parts the zip may never write, whatever its manifest says.
const USERS: [&str; 11] = ["data", "mods", "packs", "cache", "logs", "reports", "lmb.toml", "larp.exe", "game-dir.txt", BACKUPS, PREVIOUS];

#[derive(Deserialize)]
struct Manifest {
    package_format: String,
    version: String,
    #[serde(default)]
    files: BTreeMap<String, serde::de::IgnoredAny>,
}

fn parse_manifest(text: &str) -> Option<Manifest> {
    serde_json::from_str::<Manifest>(text).ok().filter(|m| m.package_format == FORMAT)
}

/// The version installed in `dir`; None when larp-more-better is not there.
pub fn installed_version(dir: &Path) -> Option<String> {
    if !dir.join(EXE).is_file() {
        return None;
    }
    parse_manifest(&fs::read_to_string(dir.join(MANIFEST)).ok()?).map(|m| m.version)
}

/// Whether their setup has run, so `--play` can start the game.
pub fn ready(dir: &Path) -> bool {
    dir.join("larp.exe").is_file()
}

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct Latest {
    pub version: String,
    #[serde(skip)]
    pub asset: Asset,
}

#[derive(Deserialize)]
struct RawRelease {
    tag_name: String,
    #[serde(default)]
    draft: bool,
    #[serde(default)]
    prerelease: bool,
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

fn numbers(version: &str) -> Vec<u64> {
    version.trim_start_matches('v').split('.').map(|p| p.parse().unwrap_or(0)).collect()
}

/// Whether `latest` is a higher version than `installed`.
pub fn newer(latest: &str, installed: &str) -> bool {
    numbers(latest) > numbers(installed)
}

/// The highest stable release with its zip and a sha256, from GitHub's release list.
pub fn latest(json: &str) -> Option<Latest> {
    let list: Vec<RawRelease> = serde_json::from_str(json).ok()?;
    list.into_iter()
        .filter(|r| !r.draft && !r.prerelease)
        .filter_map(|r| {
            let version = r.tag_name.trim_start_matches('v').to_string();
            let name = format!("LarpMoreBetter-{version}.zip");
            let a = r.assets.into_iter().find(|a| a.name == name)?;
            let sha256 = a.digest.as_deref().and_then(|d| d.strip_prefix("sha256:")).map(str::to_ascii_lowercase)?;
            Some(Latest { version, asset: Asset { name, url: a.browser_download_url, size: a.size, sha256: Some(sha256) } })
        })
        .max_by_key(|l| numbers(&l.version))
}

/// `dir` may take an install: new, empty (but for our lock and backups) or already larp-more-better.
pub fn check_target(lang: &str, dir: &Path) -> Result<(), String> {
    let shown = dir.display().to_string();
    if !dir.is_absolute() || dir.parent().is_none_or(|p| !p.is_dir()) {
        return Err(trf(lang, "err.dir_not_found", &[("p", &shown)]));
    }
    if crate::paths::is_larp_dir(dir) || crate::paths::is_damaged_larp_dir(dir) {
        return Err(trf(lang, "err.lmb_larp_dir", &[("p", &shown)]));
    }
    let own_folder = std::env::current_exe().ok().and_then(|e| e.parent().map(Path::to_path_buf));
    if own_folder.is_some_and(|f| fs::canonicalize(f).ok().is_some_and(|f| fs::canonicalize(dir).ok() == Some(f))) {
        return Err(trf(lang, "err.target_not_empty", &[("p", &shown)]));
    }
    let empty = match fs::read_dir(dir) {
        Ok(entries) => entries.flatten().all(|e| {
            let n = e.file_name().to_string_lossy().into_owned();
            n == crate::joblock::LOCK_FILE || n == BACKUPS
        }),
        Err(e) if e.kind() == io::ErrorKind::NotFound => true,
        Err(_) => false,
    };
    if empty || installed_version(dir).is_some() {
        Ok(())
    } else {
        Err(trf(lang, "err.target_not_empty", &[("p", &shown)]))
    }
}

fn is_users(rel: &str) -> bool {
    let first = rel.split('/').next().unwrap_or("").to_ascii_lowercase();
    USERS.contains(&first.as_str()) || first.starts_with("cache-")
}

fn write_err(lang: &str, file: &Path, e: &dyn std::fmt::Display) -> String {
    trf(lang, "err.write_file", &[("file", &file.display().to_string()), ("e", &e.to_string())])
}

/// Installs or updates from the verified `zip`. On a failed write everything is as before.
pub fn install_zip(lang: &str, dir: &Path, zip: &Path) -> Result<String, String> {
    check_target(lang, dir)?;
    let layout = || tr(lang, "err.zip_layout").to_string();
    let invalid = |e: &dyn std::fmt::Display| trf(lang, "err.zip_invalid", &[("e", &e.to_string())]);
    let file = fs::File::open(zip).map_err(|e| invalid(&e))?;
    let mut archive = zip::ZipArchive::new(file).map_err(|e| invalid(&e))?;
    let files = crate::install::checked_files(lang, &mut archive)?;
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

    // the manifest goes in last: it says which version is there
    let mut wanted: Vec<(usize, String)> = files
        .iter()
        .filter_map(|(i, n, _)| n.strip_prefix(&root).map(|rel| (*i, rel.to_string())))
        .filter(|(_, rel)| manifest.files.contains_key(rel) && !is_users(rel) && rel != MANIFEST)
        .collect();
    if !wanted.iter().any(|(_, rel)| rel == EXE) {
        return Err(layout());
    }
    wanted.push((index, MANIFEST.to_string()));

    fs::create_dir_all(dir).map_err(|e| write_err(lang, dir, &e))?;
    let previous = dir.join(PREVIOUS);
    let _ = fs::remove_dir_all(&previous);
    let mut done: Vec<(PathBuf, Option<PathBuf>)> = Vec::new();
    let mut put = |i: usize, rel: &str| -> Result<(), String> {
        let target = dir.join(rel);
        // a link below the folder would let the write leave it
        let mut parents = target.ancestors().take_while(|a| *a != dir);
        if parents.any(crate::install::is_link) {
            return Err(write_err(lang, &target, &"link"));
        }
        let fail = |e: io::Error| write_err(lang, &target, &e);
        fs::create_dir_all(target.parent().unwrap_or(dir)).map_err(fail)?;
        let kept = if target.exists() {
            let kept = previous.join(rel);
            fs::create_dir_all(kept.parent().unwrap_or(dir)).map_err(fail)?;
            fs::rename(&target, &kept).map_err(fail)?;
            Some(kept)
        } else {
            None
        };
        done.push((target.clone(), kept));
        let mut from = archive.by_index(i).map_err(|e| invalid(&e))?;
        let mut to = fs::File::create(&target).map_err(fail)?;
        io::copy(&mut from, &mut to).map_err(fail)?;
        to.sync_all().map_err(fail)
    };
    let result = wanted.iter().try_for_each(|(i, rel)| put(*i, rel));
    if let Err(e) = result {
        let mut restored = true;
        for (target, kept) in done.iter().rev() {
            let _ = fs::remove_file(target);
            if let Some(kept) = kept {
                restored &= fs::rename(kept, target).is_ok();
            }
        }
        // what could not go back stays in the folder for the user
        if restored {
            let _ = fs::remove_dir_all(&previous);
        }
        return Err(e);
    }
    let _ = fs::remove_dir_all(&previous);
    Ok(manifest.version)
}

fn copy_tree(from: &Path, to: &Path, copied: &mut usize) -> io::Result<()> {
    if crate::install::is_link(from) {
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

/// Copies saves, storage and `lmb.toml` into `launcher-backups\<stamp>\`. None: nothing to copy.
pub fn backup(lang: &str, dir: &Path, stamp: u64) -> Result<Option<PathBuf>, String> {
    let mut dest = dir.join(BACKUPS).join(stamp.to_string());
    let mut n = 1;
    while dest.exists() {
        n += 1;
        dest = dir.join(BACKUPS).join(format!("{stamp}-{n}"));
    }
    let mut copied = 0;
    let mut run = || -> io::Result<()> {
        if let Ok(titles) = fs::read_dir(dir.join("data")) {
            for title in titles {
                let title = title?;
                for part in ["saves", "storage"] {
                    copy_tree(&title.path().join(part), &dest.join("data").join(title.file_name()).join(part), &mut copied)?;
                }
            }
        }
        copy_tree(&dir.join("lmb.toml"), &dest.join("lmb.toml"), &mut copied)
    };
    run().map_err(|e| write_err(lang, &dest, &e))?;
    Ok((copied > 0).then_some(dest))
}

#[cfg(test)]
#[path = "lmb_tests.rs"]
mod tests;
