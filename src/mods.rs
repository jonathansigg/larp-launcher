//! The Mods card: a fixed catalog of two mods the user may install into the larp folder.
//! larp loads them at start (larp `apps/larp/src/mods.rs`):
//! - `<install>\mods\`: every `.dll` and `.asi` there (`LARP_NO_MODS=1` skips them);
//! - `<install>\mfg\winmm.dll`: the external MFG Unlocker DLL, loaded only while MFG Unlocker is
//!   asked for (`LARP_MFG_UNLOCKER=1` or menu_style.ini `mfg_unlocker = on`, F10's "MFG
//!   Unlocker" start option); `LARP_NO_MODS` does not touch it.
//!
//! Each mod has a data-driven install recipe: the launcher downloads a release asset from
//! the mod's host (`modhost`; `install::download_from`: that host only, size and sha256), takes one DLL from it and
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

/// The folder larp looks for an external MFG Unlocker DLL in, inside the larp folder (larp
/// `apps/larp/src/mods.rs` `mfg_candidates`: `<larp-root>\mfg\winmm.dll`).
pub const MFG_DIR: &str = "mfg";

/// At most this many releases are offered under "Older version …".
pub const MAX_RELEASES: usize = 30;

/// The largest DLL taken out of a zip (MFG Unlocker's is about 15 MB): a bigger entry is
/// refused, so a broken or hostile zip cannot fill the memory.
pub(crate) const MAX_DLL_BYTES: u64 = 128 * 1024 * 1024;

/// How a mod is installed from one of its releases.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Recipe {
    /// The release asset named `asset` is the DLL; it is written as `<dir>\<target>`.
    Dll { asset: &'static str, target: &'static str },
    /// The release asset `<asset_prefix><digits and dots>.zip` (exactly one per release) holds
    /// the DLL `dll` (at any folder depth); only that file is taken, written as
    /// `<dir>\<target>`. The asset `sums` (a `SHA256SUMS.txt`), when the release has it, must
    /// list the zip with the same sha256 (and the DLL, if it lists it).
    ZipDll { asset_prefix: &'static str, dll: &'static str, target: &'static str, sums: &'static str },
}

/// One entry of the catalog.
#[derive(Debug)]
pub struct ModEntry {
    pub id: &'static str,
    pub name: &'static str,
    /// The project (`modhost::Repo::from_key`): `owner/name` on github.com, or with the host in
    /// front, `gitlab.com/group/name`.
    pub repo: &'static str,
    /// Where the project was before: not to be added as an own mod either. What the launcher
    /// installed is recorded under `id`, so a move changes nothing for it.
    pub former_repos: &'static [&'static str],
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
    /// The folder of the larp folder the target goes into (`MODS_DIR` or `MFG_DIR`).
    pub dir: &'static str,
    /// After the install, menu_style.ini gets this key set to `on` (larp only loads the
    /// external MFG Unlocker DLL while its start option is on).
    pub menu_key: Option<&'static str>,
    pub recipe: Recipe,
}

impl ModEntry {
    /// The file name the mod gets in its folder (`dir`).
    pub fn target(&self) -> &'static str {
        match self.recipe {
            Recipe::Dll { target, .. } | Recipe::ZipDll { target, .. } => target,
        }
    }

    /// `name` in the mod's folder as the user reads it: `mods\worldsmith.dll`.
    pub fn shown(&self, name: &str) -> String {
        format!("{}\\{name}", self.dir)
    }

    /// The target as the user reads it: `mfg\winmm.dll`.
    pub fn shown_target(&self) -> String {
        self.shown(self.target())
    }

    /// The project's host and path.
    pub fn project(&self) -> crate::modhost::Repo {
        crate::modhost::Repo::from_key(self.repo)
    }

    /// The project's page.
    pub fn url(&self) -> String {
        self.project().url()
    }
}

/// The mods the Mods card offers. Compiled in, never fetched.
pub static CATALOG: &[ModEntry] = &[
    ModEntry {
        id: "worldsmith",
        name: "WorldSmith Trainer VI",
        // the repository (and account) on GitHub is gone since 2026-12-09
        repo: "gitlab.com/WorldSmithVI/WorldSmithTrainerVI",
        former_repos: &["worldsmithh/WorldSmithTrainerVI"],
        license: "GPL-3.0",
        desc_key: "mods.desc_worldsmith",
        nvidia_only: false,
        experimental: false,
        own_name: true,
        // larp's mods.rs loads every .dll/.asi in <larp-root>\mods, <exe-dir>\mods and
        // %LOCALAPPDATA%\larp\mods; the launcher uses the first. Its settings live in
        // %LOCALAPPDATA%\worldsmith, which the launcher never touches.
        dir: MODS_DIR,
        menu_key: None,
        recipe: Recipe::Dll { asset: "worldsmith.dll", target: "worldsmith.dll" },
    },
    ModEntry {
        id: "mfg-unlocker",
        name: "MFG Unlocker",
        repo: "dashdogy/MFG-Unlocker",
        former_repos: &[],
        license: "MIT",
        desc_key: "mods.desc_mfg_unlocker",
        nvidia_only: true,
        experimental: true,
        own_name: false,
        // the zip's DLL as <larp-root>\mfg\winmm.dll, one of the places larp's mods.rs
        // (`mfg_candidates`) loads it from while MFG Unlocker is on; never into mods\ (larp
        // would load it there on every start), beside larp.exe or into the game folder
        dir: MFG_DIR,
        menu_key: Some("mfg_unlocker"),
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
pub(crate) struct RawAsset {
    pub(crate) name: String,
    #[serde(default)]
    pub(crate) size: u64,
    #[serde(default)]
    pub(crate) browser_download_url: String,
    #[serde(default)]
    pub(crate) digest: Option<String>,
}

#[derive(Deserialize)]
pub(crate) struct RawRelease {
    pub(crate) tag_name: String,
    #[serde(default)]
    pub(crate) prerelease: bool,
    #[serde(default)]
    pub(crate) draft: bool,
    #[serde(default)]
    pub(crate) published_at: Option<String>,
    #[serde(default)]
    pub(crate) assets: Vec<RawAsset>,
}

/// A plain file name, safe as a download name and as a recorded name: one part by the rules of
/// `install::safe_rel` (no folder, no device name, no 8.3 alias, no odd characters).
pub(crate) fn plain_name(name: &str) -> bool {
    !name.contains('/') && crate::install::safe_rel(name)
}

pub(crate) fn to_asset(a: &RawAsset) -> Asset {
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
        // exactly `^<prefix>[0-9.]+\.zip$` (case-insensitive), so a variant build such as
        // `MFGUnlocker-v1.8.0-debug.zip` is never taken
        Recipe::ZipDll { asset_prefix, .. } => {
            let lower = name.to_ascii_lowercase();
            lower
                .strip_prefix(&asset_prefix.to_ascii_lowercase())
                .and_then(|rest| rest.strip_suffix(".zip"))
                .is_some_and(|v| !v.is_empty() && v.chars().all(|c| c.is_ascii_digit() || c == '.'))
        }
    }
}

/// The releases of `entry` from the API's list `json`, newest first (by publication), at most
/// `MAX_RELEASES`: not drafts, not pre-releases, and only those with exactly one recipe asset
/// (under a plain file name) that has a sha256 (`digest`), as Install requires one; a release
/// with two matching assets is left out rather than guessed. Broken JSON gives an empty list.
pub fn parse_releases(entry: &ModEntry, json: &str) -> Vec<ModRelease> {
    let raw: Vec<RawRelease> = serde_json::from_str(json.trim_start_matches('\u{feff}')).unwrap_or_default();
    let mut out: Vec<ModRelease> = raw
        .iter()
        .filter(|r| !r.draft && !r.prerelease)
        .filter_map(|r| {
            let hits: Vec<&RawAsset> = r.assets.iter().filter(|a| recipe_asset(entry.recipe, &a.name)).collect();
            let [asset] = hits.as_slice() else { return None };
            if !plain_name(&asset.name) || sha256_of_digest(asset.digest.as_deref()).is_none() {
                return None;
            }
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

/// One file the launcher wrote into a mod's folder (`ModEntry::dir`).
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Eq)]
pub struct ModFile {
    /// The file name in the mod's folder (no folder).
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
    /// Recorded files that were changed since (they stay on Delete; Install may repair them).
    pub changed: Vec<String>,
}

/// The mod's folder in the larp folder `install`.
fn entry_dir(install: &Path, entry: &ModEntry) -> PathBuf {
    install.join(entry.dir)
}

/// A file that `symlink_metadata` says is a plain file (not a link, not a folder).
pub(crate) fn is_plain_file(p: &Path) -> bool {
    fs::symlink_metadata(p).is_ok_and(|m| m.file_type().is_file())
}

/// The recorded files that name a plain file name (a hand-edited launcher.json cannot point
/// anywhere else) and exist.
fn present_files<'a>(install: &Path, entry: &ModEntry, rec: &'a ModRecord) -> Vec<&'a ModFile> {
    let dir = entry_dir(install, entry);
    rec.files.iter().filter(|f| plain_name(&f.name) && is_plain_file(&dir.join(&f.name))).collect()
}

/// The state of `entry` in the larp folder `install`, from its record: installed when every
/// recorded file exists. Without one (or with its files gone) a file under an `own_name` target
/// is a manual install.
pub fn mod_state(install: &Path, entry: &ModEntry, rec: Option<&ModRecord>) -> ModState {
    let dir = entry_dir(install, entry);
    if let Some(r) = rec {
        let present = present_files(install, entry, r);
        if !r.files.is_empty() && present.len() == r.files.len() {
            let changed = present
                .iter()
                .filter(|f| sha256_file(&dir.join(&f.name)).ok().as_deref() != Some(f.sha256.as_str()))
                .map(|f| f.name.clone())
                .collect();
            return ModState { installed: true, tag: Some(r.tag.clone()), manual: false, changed };
        }
    }
    if entry.own_name && is_plain_file(&dir.join(entry.target())) {
        return ModState { installed: true, tag: None, manual: true, changed: Vec::new() };
    }
    ModState::default()
}

/// Whether `c` is a control or format character (Unicode `Cc`, `Cf`): bidi overrides and
/// invisible marks could make a file name read as another one.
fn hidden_char(c: char) -> bool {
    c.is_control()
        || matches!(c as u32,
            0xAD | 0x600..=0x605 | 0x61C | 0x6DD | 0x70F | 0x890..=0x891 | 0x8E2 | 0x180E
            | 0x200B..=0x200F | 0x202A..=0x202E | 0x2060..=0x2064 | 0x2066..=0x206F | 0xFEFF
            | 0xFFF9..=0xFFFB | 0x110BD | 0x110CD | 0x13430..=0x1343F | 0x1BCA0..=0x1BCA3
            | 0x1D173..=0x1D17A | 0xE0001 | 0xE0020..=0xE007F)
}

/// A file name as the card shows it: control and format characters become `�`.
pub fn display_name(name: &str) -> String {
    name.chars().map(|c| if hidden_char(c) { '\u{FFFD}' } else { c }).collect()
}

/// The `.dll` and `.asi` files in `mods\` that no catalog mod accounts for (`managed`: the file
/// names in `mods\` the states cover), sorted, as shown (`display_name`). Not managed, only
/// listed.
pub fn other_mod_files(install: &Path, managed: &[String]) -> Vec<String> {
    let Ok(entries) = fs::read_dir(install.join(MODS_DIR)) else { return Vec::new() };
    let mut out: Vec<String> = entries
        .flatten()
        .filter(|e| e.file_type().is_ok_and(|t| t.is_file()))
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .filter(|n| {
            let lower = n.to_ascii_lowercase();
            (lower.ends_with(".dll") || lower.ends_with(".asi")) && !managed.iter().any(|m| m.eq_ignore_ascii_case(n))
        })
        .map(|n| display_name(&n))
        .collect();
    out.sort_by_key(|n| n.to_ascii_lowercase());
    out
}

/// The file names in `mods\` a state accounts for: the recorded files, or the target of a
/// manual install. Empty for a mod in another folder (`mfg\`).
pub fn managed_names(entry: &ModEntry, state: &ModState, rec: Option<&ModRecord>) -> Vec<String> {
    if entry.dir != MODS_DIR {
        return Vec::new();
    }
    match (state.installed, state.manual, rec) {
        (true, false, Some(r)) => r.files.iter().map(|f| f.name.clone()).collect(),
        (true, true, _) => vec![entry.target().to_string()],
        _ => Vec::new(),
    }
}

/// The mod's folder when it is a plain folder or missing (Ok(None)). Err `err.mod_dir` when it
/// is a link (junction or symlink) or a file: the launcher writes and deletes only inside a
/// real folder of the larp folder.
fn real_dir(lang: &str, install: &Path, entry: &ModEntry) -> Result<Option<PathBuf>, String> {
    let dir = entry_dir(install, entry);
    match fs::symlink_metadata(&dir) {
        Ok(m) if m.file_type().is_dir() => Ok(Some(dir)),
        Ok(_) => Err(trf(lang, "err.mod_dir", &[("p", &dir.display().to_string())])),
        Err(_) => Ok(None),
    }
}

/// The mod's folder as a plain folder, created when missing (see `real_dir`).
fn ensure_dir(lang: &str, install: &Path, entry: &ModEntry) -> Result<PathBuf, String> {
    match real_dir(lang, install, entry)? {
        Some(dir) => Ok(dir),
        None => {
            let dir = entry_dir(install, entry);
            fs::create_dir(&dir).map_err(|e| write_err(lang, &dir, &e))?;
            Ok(dir)
        }
    }
}

pub(crate) fn write_err(lang: &str, p: &Path, e: &dyn std::fmt::Display) -> String {
    trf(lang, "err.write_file", &[("file", &p.display().to_string()), ("e", &e.to_string())])
}

/// The record of `entry`'s target file, when the record names it.
fn recorded_target<'a>(entry: &ModEntry, rec: Option<&'a ModRecord>) -> Option<&'a ModFile> {
    rec.and_then(|r| r.files.iter().find(|f| f.name.eq_ignore_ascii_case(entry.target())))
}

/// Whether the target file is there and is not the launcher's own unchanged file: replacing it
/// needs the user's confirmation (`repair`) and keeps it as a backup (`install_downloaded`).
fn target_needs_replace(install: &Path, entry: &ModEntry, rec: Option<&ModRecord>) -> bool {
    let target = entry_dir(install, entry).join(entry.target());
    is_plain_file(&target)
        && recorded_target(entry, rec).is_none_or(|f| sha256_file(&target).ok().as_deref() != Some(f.sha256.as_str()))
}

/// Whether the launcher may write `entry`'s target now. A file there that is not recorded as
/// ours and unchanged is replaced only when `repair` (the user confirmed replacing it in a
/// dialog that names the file; it is kept as a backup): a changed file of ours, or for an
/// `own_name` target a file under the mod's own name that was put there by hand. Anything else
/// is Err `err.mod_foreign_file`, as is a folder or link under that name.
pub fn target_check(lang: &str, install: &Path, entry: &ModEntry, rec: Option<&ModRecord>, repair: bool) -> Result<(), String> {
    let target = entry_dir(install, entry).join(entry.target());
    let foreign = || trf(lang, "err.mod_foreign_file", &[("file", &entry.shown_target())]);
    let Ok(meta) = fs::symlink_metadata(&target) else { return Ok(()) };
    if !meta.file_type().is_file() {
        return Err(foreign());
    }
    let ours = recorded_target(entry, rec).is_some_and(|f| repair || sha256_file(&target).ok().as_deref() == Some(f.sha256.as_str()));
    if ours || (entry.own_name && repair) {
        Ok(())
    } else {
        Err(foreign())
    }
}

/// A free backup name next to `target`: `<name>.bak`, else `<name>.bak2`, `<name>.bak3`, ...
/// (an existing file is never overwritten). larp loads only `.dll` and `.asi` files from
/// `mods\` and only `winmm.dll` from `mfg\`, so a backup stays inert.
pub(crate) fn free_backup(target: &Path) -> Option<PathBuf> {
    let name = target.file_name()?.to_string_lossy().into_owned();
    (1..=99)
        .map(|i| target.with_file_name(if i == 1 { format!("{name}.bak") } else { format!("{name}.bak{i}") }))
        .find(|p| fs::symlink_metadata(p).is_err())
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

/// The install record around an install: the record before it, whether a changed file of it may
/// be replaced (`target_check`'s `repair`), and how a record is stored (Some) or forgotten
/// (None) in launcher.json.
pub struct Recording<'a> {
    pub old: Option<&'a ModRecord>,
    pub repair: bool,
    pub save: &'a dyn Fn(Option<&ModRecord>) -> Result<(), String>,
}

/// Installs a downloaded release of `entry` (`dl`) into its folder and returns the record it
/// stored. For a zip: the zip must be listed in `sums` with its sha256 (when `sums` is given),
/// only the recipe's DLL is taken, and it must match `sums` too when listed there.
///
/// No file is left unrecorded: after `target_check` the bytes are written and flushed to
/// `<target>.new`, then the new record is saved, then `.new` is renamed over the target. A
/// failed save removes `.new` (the target is untouched); a failed rename removes it and saves
/// the old record again. Either way the error is returned. A file being replaced that is not
/// the launcher's own unchanged file (a changed one, or one put there by hand) is first renamed
/// to a free `<target>.bak` name, so nothing the user had is lost; a failure puts it back.
/// `on_line` gets the steps for the job log.
pub fn install_downloaded(
    lang: &str,
    install: &Path,
    entry: &ModEntry,
    tag: &str,
    dl: &Downloaded,
    recording: &Recording,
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
            on_line(&trf(lang, "msg.mod_extract", &[("dll", dll), ("file", &entry.shown_target())]));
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
    let dir = ensure_dir(lang, install, entry)?;
    target_check(lang, install, entry, recording.old, recording.repair)?;
    let replace = target_needs_replace(install, entry, recording.old);
    let target = dir.join(entry.target());
    let staged = dir.join(format!("{}.new", entry.target()));
    on_line(&trf(lang, "msg.mod_write", &[("file", &entry.shown_target())]));
    crate::durable::write_atomic(&staged, &bytes).map_err(|e| write_err(lang, &staged, &e))?;
    let rec = ModRecord {
        tag: tag.to_string(),
        files: vec![ModFile { name: entry.target().to_string(), sha256: sha256_hex(&bytes) }],
    };
    if let Err(e) = (recording.save)(Some(&rec)) {
        let _ = fs::remove_file(&staged);
        return Err(e);
    }
    let undo = |e: String| {
        let _ = fs::remove_file(&staged);
        let _ = (recording.save)(recording.old);
        Err(e)
    };
    let backup = if replace {
        let Some(bak) = free_backup(&target) else { return undo(write_err(lang, &target, &"no free .bak name")) };
        if let Err(e) = fs::rename(&target, &bak) {
            return undo(write_err(lang, &bak, &e));
        }
        on_line(&trf(lang, "msg.mod_backup", &[("file", &entry.shown_target()), ("bak", &entry.shown(&bak.file_name().unwrap_or_default().to_string_lossy()))]));
        Some(bak)
    } else {
        None
    };
    if let Err(e) = fs::rename(&staged, &target) {
        if let Some(bak) = &backup {
            let _ = fs::rename(bak, &target);
        }
        return undo(write_err(lang, &target, &e));
    }
    Ok(rec)
}

/// What a Delete did.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Deleted {
    pub removed: Vec<String>,
    /// Recorded files that were changed since the install: kept.
    pub kept: Vec<String>,
}

/// Deletes `entry` from its folder: with a record, exactly the recorded files whose sha256
/// still matches (a changed one is kept and reported, a missing one is skipped). A file the
/// launcher did not write is never deleted: without a record (or with none of its files left)
/// a file under an `own_name` target is Err `err.mod_manual_delete`. Err
/// `err.mod_not_installed` when there is nothing of this mod, `err.mod_dir` when its folder is a
/// link or a file.
pub fn delete(lang: &str, install: &Path, entry: &ModEntry, rec: Option<&ModRecord>, on_line: &dyn Fn(&str)) -> Result<Deleted, String> {
    let not_installed = || trf(lang, "err.mod_not_installed", &[("name", entry.name)]);
    let Some(dir) = real_dir(lang, install, entry)? else { return Err(not_installed()) };
    let mut out = Deleted::default();
    let present = rec.map(|r| present_files(install, entry, r)).unwrap_or_default();
    if !present.is_empty() {
        for f in present {
            let p = dir.join(&f.name);
            if sha256_file(&p).ok().as_deref() == Some(f.sha256.as_str()) {
                fs::remove_file(&p).map_err(|e| write_err(lang, &p, &e))?;
                on_line(&trf(lang, "msg.mod_removed", &[("file", &entry.shown(&f.name))]));
                out.removed.push(f.name.clone());
            } else {
                out.kept.push(f.name.clone());
            }
        }
        return Ok(out);
    }
    if entry.own_name && is_plain_file(&dir.join(entry.target())) {
        return Err(trf(lang, "err.mod_manual_delete", &[("file", &entry.shown_target())]));
    }
    Err(not_installed())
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
