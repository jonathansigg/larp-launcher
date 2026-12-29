//! The mods of larp-more-better for the Mods page: the `.dll` and `.asi` files its engine loads
//! from `mods\` and `bin\mods\`, and the plugins of its VISE in `bin\plugins\`.
//!
//! Off is what its own launcher makes of it (`launcher/apps/larp-launcher/src/mods/mod.rs`,
//! v0.9.1), so both show the same: `<name>.disabled` in the first two, `bin\plugins\.disabled\`
//! for a plugin. Nothing is deleted: a removed or replaced file moves to
//! `launcher-backups\mods\<stamp>\`.

use crate::custom_mods::{self, ModKind};
use crate::i18n::{tr, trf};
use crate::loadorder::rename_no_replace;
use crate::mods::write_err;
use crate::{durable, install, lmb};
use serde::Serialize;
use std::fs;
use std::path::{Path, PathBuf};

const MODS: &str = "mods";
const BIN_MODS: &str = "bin/mods";
const PLUGINS: &str = "bin/plugins";
const OFF: &str = ".disabled";
/// In `launcher-backups`, beside the backups of the saves.
const KEPT: &str = "mods";

/// Files their router refuses (`router.rs`): the engine's own, the drivers' and VISE's.
const PROTECTED: [&str; 9] = [
    "sdl3.dll",
    "d3d12core.dll",
    "d3d12sdklayers.dll",
    "d3d12.dll",
    "dxgi.dll",
    "vise_core.dll",
    "xinput1_4.dll",
    "winmm.dll",
    "vicehook.dll",
];
const PROTECTED_START: [&str; 5] = ["larp_", "larp-", "nvngx_", "sl.", "amd_ags"];

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ModFile {
    /// The path in the install, with `/`, as it is now; what `set_on` and `remove` name.
    pub id: String,
    /// The name without `.disabled`.
    pub name: String,
    /// The folder as the user reads it.
    pub folder: String,
    pub on: bool,
    pub size: u64,
}

#[derive(Debug, Serialize)]
pub struct Loaded {
    pub files: Vec<ModFile>,
    /// Its VISE is installed (in its own window), so plugins can be too.
    pub vise: bool,
    /// Mods in the data folder that larp uses too; the engine loads them, but they are not ours to
    /// change here.
    pub shared: Vec<String>,
}

fn is_mod(name: &str) -> bool {
    let lower = name.to_ascii_lowercase();
    !lower.starts_with("._") && (lower.ends_with(".dll") || lower.ends_with(".asi"))
}

fn plain_files(dir: &Path) -> Vec<(String, u64)> {
    let entries = fs::read_dir(dir).into_iter().flatten().flatten();
    let mut out: Vec<(String, u64)> = entries
        .filter(|e| e.file_type().is_ok_and(|t| t.is_file()))
        .map(|e| (e.file_name().to_string_lossy().into_owned(), e.metadata().map_or(0, |m| m.len())))
        .collect();
    out.sort_by_key(|(n, _)| n.to_lowercase());
    out
}

fn without_off(name: &str) -> Option<&str> {
    let at = name.len().checked_sub(OFF.len())?;
    name.get(at..).filter(|e| e.eq_ignore_ascii_case(OFF)).map(|_| &name[..at])
}

fn vise(dir: &Path) -> bool {
    dir.join("bin/vise_core.dll").is_file() && dir.join("bin/xinput1_4.dll").is_file()
}

fn files(dir: &Path) -> Vec<ModFile> {
    let shown = |f: &str| format!("{}\\", f.replace('/', "\\"));
    let mut out = Vec::new();
    for folder in [MODS, BIN_MODS] {
        for (file, size) in plain_files(&dir.join(folder)) {
            let (name, on) = without_off(&file).map_or((file.as_str(), true), |n| (n, false));
            if is_mod(name) {
                out.push(ModFile { id: format!("{folder}/{file}"), name: name.to_string(), folder: shown(folder), on, size });
            }
        }
    }
    for (folder, on) in [(PLUGINS.to_string(), true), (format!("{PLUGINS}/{OFF}"), false)] {
        for (name, size) in plain_files(&dir.join(&folder)) {
            if is_mod(&name) && name.to_ascii_lowercase().ends_with(".asi") {
                out.push(ModFile { id: format!("{folder}/{name}"), name, folder: shown(PLUGINS), on, size });
            }
        }
    }
    out
}

/// The mods in `dir`. Only reads.
pub fn load(dir: &Path) -> Loaded {
    let shared = lmb::default_data().and_then(|d| d.parent().map(|p| p.join(MODS)));
    let shared = shared.map(|d| plain_files(&d)).unwrap_or_default();
    Loaded { files: files(dir), vise: vise(dir), shared: shared.into_iter().map(|f| f.0).filter(|n| is_mod(n)).collect() }
}

/// The listed file `id` in `dir`; nothing else is ever renamed or moved.
fn find(lang: &str, dir: &Path, id: &str) -> Result<ModFile, String> {
    let file = files(dir).into_iter().find(|f| f.id == id);
    let file = file.filter(|f| !lmb::linked(dir, &dir.join(&f.id)));
    file.ok_or_else(|| trf(lang, "err.lmb_mod_gone", &[("name", id)]))
}

/// Moves `from` to `to`, never over another file.
fn relocate(lang: &str, from: &Path, to: &Path) -> Result<(), String> {
    let moved = fs::create_dir_all(to.parent().unwrap_or(to)).and_then(|()| rename_no_replace(from, to));
    moved.map_err(|e| write_err(lang, to, &e))
}

/// Switches the mod `id` on or off. The caller has checked that nothing runs, here and below.
pub fn set_on(lang: &str, dir: &Path, id: &str, on: bool) -> Result<(), String> {
    let f = find(lang, dir, id)?;
    if f.on == on {
        return Ok(());
    }
    let from = dir.join(id);
    let to = match (id.starts_with(PLUGINS), on) {
        (true, true) => dir.join(PLUGINS).join(&f.name),
        (true, false) => dir.join(PLUGINS).join(OFF).join(&f.name),
        (false, true) => from.with_file_name(&f.name),
        (false, false) => from.with_file_name(format!("{}{OFF}", f.name)),
    };
    if lmb::linked(dir, &to) {
        return Err(write_err(lang, &to, &"link"));
    }
    relocate(lang, &from, &to)
}

/// A new folder for files that go.
fn kept(dir: &Path, stamp: u64) -> PathBuf {
    let of = |n: u32| dir.join(lmb::BACKUPS).join(KEPT).join(if n == 1 { stamp.to_string() } else { format!("{stamp}-{n}") });
    (1..).map(of).find(|p| !p.exists()).unwrap_or_else(|| of(1))
}

/// Takes the mod `id` out; returns where it is now.
pub fn remove(lang: &str, dir: &Path, id: &str, stamp: u64) -> Result<PathBuf, String> {
    find(lang, dir, id)?;
    let to = kept(dir, stamp).join(id);
    if lmb::linked(dir, &to) {
        return Err(write_err(lang, &to, &"link"));
    }
    relocate(lang, &dir.join(id), &to)?;
    Ok(to)
}

/// Whether `bytes` are a 64-bit Windows library, as the engine can load.
fn is_library(bytes: &[u8]) -> bool {
    let at = |o: usize, n: usize| bytes.get(o..o.checked_add(n)?);
    let pe = at(0x3c, 4).map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]) as usize);
    let Some(head) = pe.filter(|_| bytes.starts_with(b"MZ")).and_then(|o| at(o, 24)) else { return false };
    let u16_at = |o: usize| u16::from_le_bytes([head[o], head[o + 1]]);
    head.starts_with(b"PE\0\0") && u16_at(4) == 0x8664 && u16_at(22) & 0x2000 != 0
}

/// Where the picked files go: relative path and content. Nothing is written yet.
fn sorted(lang: &str, dir: &Path, picked: &[PathBuf]) -> Result<Vec<(String, Vec<u8>)>, String> {
    let vise = vise(dir);
    let mut out: Vec<(String, Vec<u8>)> = Vec::new();
    for path in picked {
        let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        let wrong = |n: &str| trf(lang, "err.lmb_mod_type", &[("name", n)]);
        if !is_mod(&name) && !name.to_ascii_lowercase().ends_with(".zip") {
            return Err(wrong(&name));
        }
        let got = custom_mods::files_from_download(lang, path, &name, None)?;
        if got.kind == ModKind::VisePlugin && !vise {
            return Err(tr(lang, "err.lmb_mod_vise").into());
        }
        for (rel, bytes) in got.files {
            let last = rel.rsplit('/').next().unwrap_or(&rel).to_ascii_lowercase();
            if PROTECTED.contains(&last.as_str()) || PROTECTED_START.iter().any(|s| last.starts_with(s)) {
                return Err(trf(lang, "err.lmb_mod_protected", &[("name", &last)]));
            }
            if is_mod(&last) && !is_library(&bytes) {
                return Err(wrong(&last));
            }
            // as their own launcher sorts them: a plugin goes to VISE if that is there
            let plugin = got.kind == ModKind::VisePlugin || vise && !rel.contains('/') && last.ends_with(".asi");
            let to = format!("{}/{rel}", if plugin { PLUGINS } else { MODS });
            if !install::safe_rel(&to) || lmb::linked(dir, &dir.join(&to)) {
                return Err(trf(lang, "err.zip_unsafe", &[("name", &rel)]));
            }
            if out.iter().any(|(o, _)| o.eq_ignore_ascii_case(&to)) {
                return Err(trf(lang, "err.lmb_mod_twice", &[("name", &rel)]));
            }
            out.push((to, bytes));
        }
    }
    Ok(out)
}

/// The files that `rel` takes the place of: the same name in any case, on or off.
fn replaced(dir: &Path, rel: &str) -> Vec<String> {
    let (folder, name) = rel.rsplit_once('/').unwrap_or(("", rel));
    let same = |n: &str| n.eq_ignore_ascii_case(name) || without_off(n).is_some_and(|n| n.eq_ignore_ascii_case(name));
    let mut out: Vec<String> =
        plain_files(&dir.join(folder)).into_iter().filter(|(n, _)| same(n)).map(|(n, _)| format!("{folder}/{n}")).collect();
    if folder == PLUGINS {
        let off = format!("{PLUGINS}/{OFF}");
        out.extend(plain_files(&dir.join(&off)).into_iter().filter(|(n, _)| same(n)).map(|(n, _)| format!("{off}/{n}")));
    }
    out
}

/// Installs the picked `.dll`, `.asi` and `.zip` files: all of them, or on an error none. Returns
/// the mods' names.
pub fn install(lang: &str, dir: &Path, picked: &[PathBuf], stamp: u64) -> Result<Vec<String>, String> {
    let new = sorted(lang, dir, picked)?;
    let aside = kept(dir, stamp);
    if lmb::linked(dir, &aside) {
        return Err(write_err(lang, &aside, &"link"));
    }
    let (mut moved, mut added): (Vec<String>, Vec<&str>) = Default::default();
    let mut run = || -> Result<(), String> {
        for (rel, bytes) in &new {
            for old in replaced(dir, rel) {
                relocate(lang, &dir.join(&old), &aside.join(&old))?;
                moved.push(old);
            }
            let to = dir.join(rel);
            let written = fs::create_dir_all(to.parent().unwrap_or(dir)).and_then(|()| durable::write_atomic(&to, bytes));
            written.map_err(|e| write_err(lang, &to, &e))?;
            added.push(rel);
        }
        Ok(())
    };
    if let Err(e) = run() {
        for rel in &added {
            let _ = fs::remove_file(dir.join(rel));
        }
        for old in &moved {
            // what cannot go back stays in the backup folder
            let _ = rename_no_replace(&aside.join(old), &dir.join(old));
        }
        return Err(e);
    }
    Ok(new.iter().filter(|(rel, _)| is_mod(rel)).map(|(rel, _)| rel.rsplit('/').next().unwrap_or(rel).to_string()).collect())
}

#[cfg(test)]
#[path = "lmb_mods_tests.rs"]
mod tests;
