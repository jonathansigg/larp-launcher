//! The Mods card: a fixed catalog of two mods the user may install into `<install>\mods\`,
//! which larp loads at start (`.dll` and `.asi`; `LARP_NO_MODS=1` skips them).
//!
//! Each mod has a data-driven install recipe: the launcher downloads a release asset from
//! GitHub (`install::download`: github.com only, size and sha256), takes one DLL from it and
//! writes it under a fixed name. It never runs a mod's own scripts or programs. What it wrote is
//! recorded (`ModRecord`, in launcher.json), so Delete removes exactly those files, and only
//! while they are unchanged. Parsing, extraction, writing and deleting are here and need no
//! network; main.rs downloads and runs them as jobs.

use crate::hardware::Vendor;
use crate::i18n::trf;
use crate::releases::{sha256_of_digest, Asset};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;
use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};

/// The folder larp loads mods from, inside the larp folder.
pub const MODS_DIR: &str = "mods";

/// At most this many releases are offered under "Older version …".
pub const MAX_RELEASES: usize = 30;

/// The largest DLL taken out of a zip (MFG Unlocker's is about 15 MB): a bigger entry is
/// refused, so a broken or hostile zip cannot fill the memory.
const MAX_DLL_BYTES: u64 = 128 * 1024 * 1024;

/// How a mod is installed from one of its releases.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Recipe {
    /// The release asset named `asset` is the DLL; it is written as `mods\<target>`.
    Dll { asset: &'static str, target: &'static str },
    /// The release asset `<asset_prefix>*.zip` holds the DLL `dll` (at any folder depth); only
    /// that file is taken, written as `mods\<target>`. The asset `sums` (a `SHA256SUMS.txt`), when
    /// the release has it, must list the zip with the same sha256 (and the DLL, if it lists it).
    ZipDll { asset_prefix: &'static str, dll: &'static str, target: &'static str, sums: &'static str },
}

/// One entry of the catalog.
#[derive(Debug)]
pub struct ModEntry {
    pub id: &'static str,
    pub name: &'static str,
    /// `owner/name` on github.com.
    pub repo: &'static str,
    pub license: &'static str,
    /// The UI's text key for the description (ui/i18n.js).
    pub desc_key: &'static str,
    /// Install is refused on a GPU that is known not to be NVIDIA.
    pub nvidia_only: bool,
    /// Shown as "experimental under larp": the mod's own docs do not list larp.
    pub experimental: bool,
    /// The target file name belongs to this mod (worldsmith.dll): one the user put there by hand
    /// counts as this mod, installed manually, and an install may replace it. Otherwise
    /// (winmm.dll, a name other mods use too) a file that is not recorded as ours is never
    /// touched.
    pub own_name: bool,
    pub recipe: Recipe,
}

impl ModEntry {
    /// The file name the mod gets in `mods\`.
    pub fn target(&self) -> &'static str {
        match self.recipe {
            Recipe::Dll { target, .. } | Recipe::ZipDll { target, .. } => target,
        }
    }

    /// The repo's page, `https://github.com/<owner>/<name>`.
    pub fn url(&self) -> String {
        format!("https://github.com/{}", self.repo)
    }

    /// `(owner, name)` of the repo.
    pub fn owner_repo(&self) -> (&'static str, &'static str) {
        self.repo.split_once('/').unwrap_or((self.repo, ""))
    }
}

/// The mods the Mods card offers. Compiled in, never fetched.
pub static CATALOG: &[ModEntry] = &[
    ModEntry {
        id: "worldsmith",
        name: "WorldSmith Trainer VI",
        repo: "worldsmithh/WorldSmithTrainerVI",
        license: "GPL-3.0",
        desc_key: "mods.desc_worldsmith",
        nvidia_only: false,
        experimental: false,
        own_name: true,
        // its settings live in %LOCALAPPDATA%\worldsmith, which the launcher never touches
        recipe: Recipe::Dll { asset: "worldsmith.dll", target: "worldsmith.dll" },
    },
    ModEntry {
        id: "mfg-unlocker",
        name: "MFG Unlocker",
        repo: "dashdogy/MFG-Unlocker",
        license: "MIT",
        desc_key: "mods.desc_mfg_unlocker",
        nvidia_only: true,
        experimental: true,
        own_name: false,
        // the zip's DLL as winmm.dll in the mods folder, as AmericasLauncher does it; never
        // beside larp.exe or into the game folder
        recipe: Recipe::ZipDll {
            asset_prefix: "MFGUnlocker-v",
            dll: "MFGUnlocker.dll",
            target: "winmm.dll",
            sums: "SHA256SUMS.txt",
        },
    },
];

/// The catalog entry `id`.
pub fn find(id: &str) -> Option<&'static ModEntry> {
    CATALOG.iter().find(|m| m.id == id)
}

// ---------------------------------------------------------------- releases

/// A release of a mod with the asset its recipe uses.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ModRelease {
    pub tag: String,
    /// ISO 8601 (`published_at`), so it sorts as text.
    pub published: String,
    pub asset: Asset,
    /// The checksum list (`Recipe::ZipDll::sums`), when the release has one.
    pub sums: Option<Asset>,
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

#[derive(Deserialize)]
struct RawRelease {
    tag_name: String,
    #[serde(default)]
    prerelease: bool,
    #[serde(default)]
    draft: bool,
    #[serde(default)]
    published_at: Option<String>,
    #[serde(default)]
    assets: Vec<RawAsset>,
}

/// A plain file name, safe as a download name: no folder, no device-like or odd characters.
fn plain_name(name: &str) -> bool {
    !name.is_empty()
        && name != "."
        && name != ".."
        && !name.ends_with('.')
        && !name.ends_with(' ')
        && !name.chars().any(|c| c.is_control() || "/\\:*?\"<>|".contains(c))
}

fn to_asset(a: &RawAsset) -> Asset {
    Asset {
        name: a.name.clone(),
        url: a.browser_download_url.clone(),
        size: a.size,
        sha256: sha256_of_digest(a.digest.as_deref()),
    }
}

/// Whether the asset name `name` is the one `recipe` installs from.
fn recipe_asset(recipe: Recipe, name: &str) -> bool {
    match recipe {
        Recipe::Dll { asset, .. } => name.eq_ignore_ascii_case(asset),
        Recipe::ZipDll { asset_prefix, .. } => {
            let lower = name.to_ascii_lowercase();
            lower.starts_with(&asset_prefix.to_ascii_lowercase()) && lower.ends_with(".zip")
        }
    }
}

/// The releases of `entry` from the API's list `json`, newest first (by publication), at most
/// `MAX_RELEASES`: not drafts, not pre-releases, and only those with the recipe's asset (under a
/// plain file name). Broken JSON gives an empty list.
pub fn parse_releases(entry: &ModEntry, json: &str) -> Vec<ModRelease> {
    let raw: Vec<RawRelease> = serde_json::from_str(json.trim_start_matches('\u{feff}')).unwrap_or_default();
    let mut out: Vec<ModRelease> = raw
        .iter()
        .filter(|r| !r.draft && !r.prerelease)
        .filter_map(|r| {
            let asset = r.assets.iter().find(|a| plain_name(&a.name) && recipe_asset(entry.recipe, &a.name))?;
            let sums = match entry.recipe {
                Recipe::ZipDll { sums, .. } => r.assets.iter().find(|a| a.name.eq_ignore_ascii_case(sums)).map(to_asset),
                Recipe::Dll { .. } => None,
            };
            Some(ModRelease {
                tag: r.tag_name.clone(),
                published: r.published_at.clone().unwrap_or_default(),
                asset: to_asset(asset),
                sums,
            })
        })
        .collect();
    // stable: equal dates keep the API's order (newest first)
    out.sort_by(|a, b| b.published.cmp(&a.published));
    out.truncate(MAX_RELEASES);
    out
}

// ---------------------------------------------------------------- checks

/// Err `err.mod_nvidia_only` for an NVIDIA-only mod on a GPU known not to be NVIDIA (`vendor`;
/// None when no GPU was detected, which does not block).
pub fn gpu_check(lang: &str, entry: &ModEntry, vendor: Option<Vendor>) -> Result<(), String> {
    match vendor {
        Some(v) if entry.nvidia_only && v != Vendor::Nvidia => Err(trf(lang, "err.mod_nvidia_only", &[("name", entry.name)])),
        _ => Ok(()),
    }
}

/// The lowercase sha256 of `bytes`.
pub fn sha256_hex(bytes: &[u8]) -> String {
    Sha256::digest(bytes).iter().map(|b| format!("{b:02x}")).collect()
}

/// The lowercase sha256 of the file at `path`.
pub fn sha256_file(path: &Path) -> std::io::Result<String> {
    let mut f = fs::File::open(path)?;
    let mut h = Sha256::new();
    let mut buf = vec![0u8; 1 << 16];
    loop {
        let n = f.read(&mut buf)?;
        if n == 0 {
            break;
        }
        h.update(&buf[..n]);
    }
    Ok(h.finalize().iter().map(|b| format!("{b:02x}")).collect())
}

/// A `SHA256SUMS.txt`: `<hex>  <name>` or `<hex> *<name>` per line, as `lowercase name ->
/// lowercase hex`. Lines that do not fit are skipped.
pub fn parse_sums(text: &str) -> BTreeMap<String, String> {
    let mut out = BTreeMap::new();
    for line in text.trim_start_matches('\u{feff}').lines() {
        let line = line.trim();
        let Some((hex, name)) = line.split_once(char::is_whitespace) else { continue };
        let name = name.trim_start().trim_start_matches('*').trim();
        if hex.len() == 64 && hex.chars().all(|c| c.is_ascii_hexdigit()) && !name.is_empty() {
            out.insert(name.to_ascii_lowercase(), hex.to_ascii_lowercase());
        }
    }
    out
}

/// The bytes of the file `dll` (compared case-insensitively, at any folder depth) in the zip at
/// `zip_path`. Err `err.zip_unsafe` when any entry is unsafe (`..`, an absolute path, a link: the
/// whole zip is refused, as for larp's own zips), `err.mod_zip_no_dll` when it is missing,
/// `err.mod_zip_many` when there is more than one, `err.mod_too_big` past `MAX_DLL_BYTES`.
pub fn dll_from_zip(lang: &str, zip_path: &Path, dll: &str) -> Result<Vec<u8>, String> {
    let invalid = |e: &dyn std::fmt::Display| trf(lang, "err.zip_invalid", &[("e", &e.to_string())]);
    let f = fs::File::open(zip_path).map_err(|e| invalid(&e))?;
    let mut archive = zip::ZipArchive::new(std::io::BufReader::new(f)).map_err(|e| invalid(&e))?;
    let files = crate::install::checked_files(lang, &mut archive)?;
    let hits: Vec<&(usize, String, u64)> = files
        .iter()
        .filter(|(_, name, _)| name.rsplit('/').next().is_some_and(|n| n.eq_ignore_ascii_case(dll)))
        .collect();
    let (index, size) = match hits.as_slice() {
        [] => return Err(trf(lang, "err.mod_zip_no_dll", &[("dll", dll)])),
        [one] => (one.0, one.2),
        _ => return Err(trf(lang, "err.mod_zip_many", &[("dll", dll)])),
    };
    if size > MAX_DLL_BYTES {
        return Err(trf(lang, "err.mod_too_big", &[("dll", dll)]));
    }
    let entry = archive.by_index(index).map_err(|e| invalid(&e))?;
    let mut bytes = Vec::with_capacity(size as usize);
    // never more than the header says (plus one byte, so a lying header is noticed)
    entry.take(MAX_DLL_BYTES + 1).read_to_end(&mut bytes).map_err(|e| invalid(&e))?;
    if bytes.len() as u64 != size {
        return Err(invalid(&"size mismatch"));
    }
    Ok(bytes)
}

// ---------------------------------------------------------------- state on disk

/// One file the launcher wrote into `mods\`.
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Eq)]
pub struct ModFile {
    /// The file name in `mods\` (no folder).
    pub name: String,
    /// Lowercase hex.
    pub sha256: String,
}

/// What the launcher installed of one mod into one larp folder (launcher.json).
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Eq)]
pub struct ModRecord {
    pub tag: String,
    pub files: Vec<ModFile>,
}

/// A mod's state in a larp folder.
#[derive(Serialize, Debug, Clone, PartialEq, Eq, Default)]
pub struct ModState {
    pub installed: bool,
    /// The installed release, when the launcher installed it.
    pub tag: Option<String>,
    /// Installed by hand (own_name only): the version is unknown.
    pub manual: bool,
    /// Recorded files that were changed since (they stay on Delete).
    pub changed: Vec<String>,
}

fn mods_dir(install: &Path) -> PathBuf {
    install.join(MODS_DIR)
}

/// A file that `symlink_metadata` says is a plain file (not a link, not a folder).
fn is_plain_file(p: &Path) -> bool {
    fs::symlink_metadata(p).is_ok_and(|m| m.file_type().is_file())
}

/// The recorded files that name a plain file name (a hand-edited launcher.json cannot point
/// anywhere else) and exist.
fn present_files<'a>(install: &Path, rec: &'a ModRecord) -> Vec<&'a ModFile> {
    rec.files.iter().filter(|f| plain_name(&f.name) && is_plain_file(&mods_dir(install).join(&f.name))).collect()
}

/// The state of `entry` in the larp folder `install`, from its record: installed when every
/// recorded file exists. Without one (or with its files gone) a file under an `own_name` target
/// is a manual install.
pub fn mod_state(install: &Path, entry: &ModEntry, rec: Option<&ModRecord>) -> ModState {
    if let Some(r) = rec {
        let present = present_files(install, r);
        if !r.files.is_empty() && present.len() == r.files.len() {
            let changed = present
                .iter()
                .filter(|f| sha256_file(&mods_dir(install).join(&f.name)).ok().as_deref() != Some(f.sha256.as_str()))
                .map(|f| f.name.clone())
                .collect();
            return ModState { installed: true, tag: Some(r.tag.clone()), manual: false, changed };
        }
    }
    if entry.own_name && is_plain_file(&mods_dir(install).join(entry.target())) {
        return ModState { installed: true, tag: None, manual: true, changed: Vec::new() };
    }
    ModState::default()
}

/// The `.dll` and `.asi` files in `mods\` that no catalog mod accounts for (`managed`: the file
/// names the states cover), sorted. Not managed, only listed.
pub fn other_mod_files(install: &Path, managed: &[String]) -> Vec<String> {
    let Ok(entries) = fs::read_dir(mods_dir(install)) else { return Vec::new() };
    let mut out: Vec<String> = entries
        .flatten()
        .filter(|e| e.file_type().is_ok_and(|t| t.is_file()))
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .filter(|n| {
            let lower = n.to_ascii_lowercase();
            (lower.ends_with(".dll") || lower.ends_with(".asi")) && !managed.iter().any(|m| m.eq_ignore_ascii_case(n))
        })
        .collect();
    out.sort_by_key(|n| n.to_ascii_lowercase());
    out
}

/// The file names in `mods\` a state accounts for: the recorded files, or the target of a
/// manual install.
pub fn managed_names(entry: &ModEntry, state: &ModState, rec: Option<&ModRecord>) -> Vec<String> {
    match (state.installed, state.manual, rec) {
        (true, false, Some(r)) => r.files.iter().map(|f| f.name.clone()).collect(),
        (true, true, _) => vec![entry.target().to_string()],
        _ => Vec::new(),
    }
}

/// `mods\` as a plain folder, created when missing. Err when it is a link (junction or
/// symlink) or a file: the launcher writes only into a real folder of the larp folder.
fn ensure_mods_dir(lang: &str, install: &Path) -> Result<PathBuf, String> {
    let dir = mods_dir(install);
    match fs::symlink_metadata(&dir) {
        Ok(m) if m.file_type().is_dir() => Ok(dir),
        Ok(_) => Err(trf(lang, "err.mod_dir", &[("p", &dir.display().to_string())])),
        Err(_) => {
            fs::create_dir(&dir).map_err(|e| write_err(lang, &dir, &e))?;
            Ok(dir)
        }
    }
}

fn write_err(lang: &str, p: &Path, e: &dyn std::fmt::Display) -> String {
    trf(lang, "err.write_file", &[("file", &p.display().to_string()), ("e", &e.to_string())])
}

/// Whether the launcher may write `entry`'s target now: Err `err.mod_foreign_file` when a file
/// is there that is neither recorded as ours (unchanged) nor, for an `own_name` target, the
/// mod's own name. A folder or link under that name is always refused.
pub fn target_check(lang: &str, install: &Path, entry: &ModEntry, rec: Option<&ModRecord>) -> Result<(), String> {
    let target = mods_dir(install).join(entry.target());
    let foreign = || trf(lang, "err.mod_foreign_file", &[("file", &format!("{MODS_DIR}\\{}", entry.target()))]);
    let Ok(meta) = fs::symlink_metadata(&target) else { return Ok(()) };
    if !meta.file_type().is_file() {
        return Err(foreign());
    }
    if entry.own_name {
        return Ok(());
    }
    let ours = rec
        .and_then(|r| r.files.iter().find(|f| f.name.eq_ignore_ascii_case(entry.target())))
        .is_some_and(|f| sha256_file(&target).ok().as_deref() == Some(f.sha256.as_str()));
    if ours {
        Ok(())
    } else {
        Err(foreign())
    }
}

/// A downloaded release asset.
#[derive(Clone, Copy)]
pub struct Downloaded<'a> {
    /// The verified asset file.
    pub path: &'a Path,
    /// Its name in the release (what `sums` lists).
    pub asset_name: &'a str,
    /// The text of the release's checksum list, when it has one.
    pub sums: Option<&'a str>,
}

/// Installs a downloaded release of `entry` (`dl`) into `install\mods\` and returns the record
/// to store. For a zip: the zip must be listed in `sums` with its sha256 (when `sums` is given),
/// only the recipe's DLL is taken, and it must match `sums` too when listed there. The target is
/// written atomically (`<target>.tmp`, then a rename) after `target_check`. `on_line` gets the
/// steps for the job log.
pub fn install_downloaded(
    lang: &str,
    install: &Path,
    entry: &ModEntry,
    rec: Option<&ModRecord>,
    tag: &str,
    dl: &Downloaded,
    on_line: &dyn Fn(&str),
) -> Result<ModRecord, String> {
    let Downloaded { path: downloaded, asset_name, sums } = *dl;
    let bytes = match entry.recipe {
        Recipe::Dll { .. } => fs::read(downloaded).map_err(|e| trf(lang, "err.download", &[("e", &e.to_string())]))?,
        Recipe::ZipDll { dll, .. } => {
            let listed = sums.map(parse_sums);
            if let Some(list) = &listed {
                let got = sha256_file(downloaded).map_err(|e| trf(lang, "err.download", &[("e", &e.to_string())]))?;
                if list.get(&asset_name.to_ascii_lowercase()) != Some(&got) {
                    return Err(trf(lang, "err.mod_sums", &[("name", asset_name)]));
                }
                on_line(&trf(lang, "msg.mod_sums_ok", &[("name", asset_name)]));
            }
            on_line(&trf(lang, "msg.mod_extract", &[("dll", dll), ("file", entry.target())]));
            let bytes = dll_from_zip(lang, downloaded, dll)?;
            if let Some(want) = listed.as_ref().and_then(|l| l.get(&dll.to_ascii_lowercase())) {
                if &sha256_hex(&bytes) != want {
                    return Err(trf(lang, "err.mod_sums", &[("name", dll)]));
                }
                on_line(&trf(lang, "msg.mod_sums_ok", &[("name", dll)]));
            }
            bytes
        }
    };
    let dir = ensure_mods_dir(lang, install)?;
    target_check(lang, install, entry, rec)?;
    let target = dir.join(entry.target());
    on_line(&trf(lang, "msg.mod_write", &[("file", &format!("{MODS_DIR}\\{}", entry.target()))]));
    crate::durable::write_atomic(&target, &bytes).map_err(|e| write_err(lang, &target, &e))?;
    Ok(ModRecord {
        tag: tag.to_string(),
        files: vec![ModFile { name: entry.target().to_string(), sha256: sha256_hex(&bytes) }],
    })
}

/// What a Delete did.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Deleted {
    pub removed: Vec<String>,
    /// Recorded files that were changed since the install: kept.
    pub kept: Vec<String>,
}

/// Deletes `entry` from `install\mods\`: with a record, exactly the recorded files whose sha256
/// still matches (a changed file is kept and reported, a missing one is skipped); without one
/// (or with none of its files left), the manual install of an `own_name` target. Err
/// `err.mod_not_installed` when there is nothing of this mod.
pub fn delete(lang: &str, install: &Path, entry: &ModEntry, rec: Option<&ModRecord>, on_line: &dyn Fn(&str)) -> Result<Deleted, String> {
    let dir = mods_dir(install);
    let mut out = Deleted::default();
    let present = rec.map(|r| present_files(install, r)).unwrap_or_default();
    if !present.is_empty() {
        for f in present {
            let p = dir.join(&f.name);
            let shown = format!("{MODS_DIR}\\{}", f.name);
            if sha256_file(&p).ok().as_deref() == Some(f.sha256.as_str()) {
                fs::remove_file(&p).map_err(|e| write_err(lang, &p, &e))?;
                on_line(&trf(lang, "msg.mod_removed", &[("file", &shown)]));
                out.removed.push(f.name.clone());
            } else {
                out.kept.push(f.name.clone());
            }
        }
        return Ok(out);
    }
    let target = dir.join(entry.target());
    if entry.own_name && is_plain_file(&target) {
        fs::remove_file(&target).map_err(|e| write_err(lang, &target, &e))?;
        on_line(&trf(lang, "msg.mod_removed", &[("file", &format!("{MODS_DIR}\\{}", entry.target()))]));
        out.removed.push(entry.target().to_string());
        return Ok(out);
    }
    Err(trf(lang, "err.mod_not_installed", &[("name", entry.name)]))
}

/// `err.mod_no_checksum` unless the asset has a sha256: a mod is native code, so it is never
/// installed on its size alone.
pub fn need_checksum(lang: &str, asset: &Asset) -> Result<(), String> {
    if asset.sha256.is_some() {
        Ok(())
    } else {
        Err(trf(lang, "err.mod_no_checksum", &[("name", &asset.name)]))
    }
}

#[cfg(test)]
#[path = "mods_tests.rs"]
mod tests;
