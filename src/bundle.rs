//! VISE (https://github.com/letilav0/VISE, MIT) as a curated bundle mod: a script extender
//! that larp loads through `bin\xinput1_4.dll` (next to larp.exe), so "Ohne Mods starten" does
//! not switch it off; the Mods card has its own switch (`xinput1_4.dll` <-> `.off`).
//!
//! The release asset `VISE-Runner-Bundle-<X.Y.Z>-windows-x64.zip` must match its line in the
//! release's `SHA256SUMS.txt` (and GitHub's `digest`, checked by the download). Inside, one top
//! folder holds `vise-bundle.json` (schema `vise.bundle_manifest.v1`) and an inner
//! `SHA256SUMS.txt`; exactly the files `wanted` names are installed into `<larp>\bin\`, each
//! checked against the inner list before anything is written. The launcher never runs any of
//! the bundle's files (`Install-VISE.cmd`, `tools\`, `sdk\` are skipped).
//!
//! Every written path is recorded with its sha256 (launcher.json `bundles`). A recorded file
//! that changed since is the user's: `preserved_user_files` and anything under `scripts\` or
//! `mods\` stay on update and on removal; another changed file is kept as `.bak` on update and
//! kept on removal. A `xinput1_4.dll` that is not ours is moved to `xinput1_4.dll.pre-vise.bak` (launcher 0.3.0: `.vise-bak`)
//! after a confirm and put back on removal. larp release updates leave every recorded file alone
//! (`kept_paths`, used by `install::install_zip`).
//!
//! A top-level script `scripts\<name>.luau` may wait in `scripts\.disabled\` (VISE ignores that
//! folder; vise_scripts.rs switches it): it keeps its recorded path, and update, state and removal
//! find it there. A fresh install puts the demo trainer (`TRAINER`) there right away; on a VISE
//! installed by an older launcher, `trainer_off_once` switches the demo trainer off once while
//! it is unchanged (launcher.json remembers it, so turned on again it stays on).

use crate::i18n::{tr, trf};
use crate::mods::{free_backup, parse_sums, sha256_file, sha256_hex, write_err};
use crate::releases::Asset;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashSet};
use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};

pub const VISE_ID: &str = "vise";
pub const VISE_NAME: &str = "VISE";
/// `owner/name` on github.com.
pub const VISE_REPO: &str = "letilav0/VISE";
pub const VISE_LICENSE: &str = "MIT";

const ASSET_PREFIX: &str = "VISE-Runner-Bundle-";
const ASSET_SUFFIX: &str = "-windows-x64.zip";
const SUMS: &str = "SHA256SUMS.txt";
const MANIFEST_FILE: &str = "vise-bundle.json";
const SCHEMA: &str = "vise.bundle_manifest.v1";
pub const CORE: &str = "vise_core.dll";

/// The folder of the larp folder VISE goes into (next to larp.exe).
pub const BIN: &str = "bin";
/// The proxy DLL larp loads (the bundle's `entry_proxy`).
pub const PROXY: &str = "xinput1_4.dll";
/// The proxy while the card's switch is off.
pub const PROXY_OFF: &str = "xinput1_4.dll.off";
/// Where a foreign proxy waits while VISE is installed (the name VISE's own installer uses).
pub const PROXY_BAK: &str = "xinput1_4.dll.pre-vise.bak";
/// The backup name of launcher 0.3.0: still restored on removal.
pub const PROXY_BAK_OLD: &str = "xinput1_4.dll.vise-bak";

/// The folder in `scripts\` VISE ignores: a script there is switched off.
pub const SCRIPTS_OFF: &str = ".disabled";
/// VISE's demo trainer (cheats on F4..F11, F10 is larp's menu): off after a fresh install.
pub const TRAINER: &str = "scripts/vise_trainer.luau";

/// The largest file taken from the bundle, and the most all of them may hold together.
const MAX_FILE: u64 = 128 * 1024 * 1024;
const MAX_TOTAL: u64 = 512 * 1024 * 1024;

pub fn url() -> String {
    format!("https://github.com/{VISE_REPO}")
}

// ---------------------------------------------------------------- releases

/// A release of VISE with its bundle zip and checksum list.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BundleRelease {
    pub tag: String,
    pub published: String,
    pub asset: Asset,
    pub sums: Asset,
}

/// Whether `name` is the bundle zip: `^VISE-Runner-Bundle-[0-9.]+-windows-x64\.zip$`
/// (case-insensitive).
fn bundle_asset(name: &str) -> bool {
    let lower = name.to_ascii_lowercase();
    lower
        .strip_prefix(&ASSET_PREFIX.to_ascii_lowercase())
        .and_then(|r| r.strip_suffix(ASSET_SUFFIX))
        .is_some_and(|v| !v.is_empty() && v.chars().all(|c| c.is_ascii_digit() || c == '.'))
}

/// The releases from the API's list `json`, newest first, at most `mods::MAX_RELEASES`: not
/// drafts or pre-releases, with exactly one bundle zip and a `SHA256SUMS.txt` (without one the
/// zip cannot be checked, so it is not offered). Broken JSON gives an empty list.
pub fn parse_releases(json: &str) -> Vec<BundleRelease> {
    let raw: Vec<crate::mods::RawRelease> = serde_json::from_str(json.trim_start_matches('\u{feff}')).unwrap_or_default();
    let mut out: Vec<BundleRelease> = raw
        .iter()
        .filter(|r| !r.draft && !r.prerelease)
        .filter_map(|r| {
            let hits: Vec<_> = r.assets.iter().filter(|a| bundle_asset(&a.name)).collect();
            let [asset] = hits.as_slice() else { return None };
            let sums = r.assets.iter().find(|a| a.name.eq_ignore_ascii_case(SUMS))?;
            Some(BundleRelease {
                tag: r.tag_name.clone(),
                published: r.published_at.clone().unwrap_or_default(),
                asset: crate::mods::to_asset(asset),
                sums: crate::mods::to_asset(sums),
            })
        })
        .collect();
    out.sort_by(|a, b| b.published.cmp(&a.published));
    out.truncate(crate::mods::MAX_RELEASES);
    out
}

// ---------------------------------------------------------------- the bundle

/// `vise-bundle.json`.
#[derive(Deserialize, Debug, Clone)]
pub struct Manifest {
    pub schema: String,
    #[serde(default)]
    pub version: String,
    #[serde(default)]
    pub entry_proxy: String,
    #[serde(default)]
    pub core_library: String,
    #[serde(default)]
    pub bundled_plugins: Vec<String>,
    #[serde(default)]
    pub preserved_user_files: Vec<String>,
}

/// Whether the bundle path `rel` (relative to its top folder, `/`) is installed: exactly
/// `xinput1_4.dll`, `vise_core.dll`, `vise.ini`, `README.md`, `plugins/*.asi`, `profiles/*`,
/// `licenses/*`, `scripts/**` and `mods/**`. Never `Install-VISE.cmd`, `tools/`, `sdk/` or the
/// checksum list.
pub fn wanted(rel: &str) -> bool {
    let lower = rel.to_ascii_lowercase();
    let parts: Vec<&str> = lower.split('/').collect();
    match parts.as_slice() {
        [one] => [PROXY, CORE, "vise.ini", "readme.md"].contains(one),
        ["plugins", f] => f.ends_with(".asi"),
        ["profiles", _] | ["licenses", _] => true,
        ["scripts", ..] | ["mods", ..] => parts.len() >= 2,
        _ => false,
    }
}

/// A file a user may change: one of `preserved` or anything under `scripts/` or `mods/`.
fn user_file(rel: &str, preserved: &[String]) -> bool {
    let lower = rel.to_ascii_lowercase();
    preserved.iter().any(|p| p.eq_ignore_ascii_case(rel)) || lower.starts_with("scripts/") || lower.starts_with("mods/")
}

/// A checked bundle, ready to install: its manifest and the wanted files with their bytes.
#[derive(Debug)]
pub struct Prepared {
    pub manifest: Manifest,
    /// (path relative to `bin\`, bytes, sha256), sorted by path.
    pub files: Vec<(String, Vec<u8>, String)>,
}

/// Reads and checks the downloaded bundle zip at `zip_path` (named `asset_name`):
/// - it must be listed in the release's `outer_sums` with its sha256 (`err.mod_sums`);
/// - every entry must be safe (`err.zip_unsafe`: `..`, absolute paths, drive letters, links);
/// - one top folder with `vise-bundle.json` of the known schema, the proxy and core names
///   (`err.vise_layout`, `err.vise_schema`) and an inner `SHA256SUMS.txt`;
/// - every wanted file must be listed there with its sha256 (`err.vise_sums`).
///
/// Nothing is written.
pub fn prepare(lang: &str, zip_path: &Path, asset_name: &str, outer_sums: &str) -> Result<Prepared, String> {
    let got = sha256_file(zip_path).map_err(|e| trf(lang, "err.download", &[("e", &e.to_string())]))?;
    if parse_sums(outer_sums).get(&asset_name.to_ascii_lowercase()) != Some(&got) {
        return Err(trf(lang, "err.mod_sums", &[("name", asset_name)]));
    }
    let invalid = |e: &dyn std::fmt::Display| trf(lang, "err.zip_invalid", &[("e", &e.to_string())]);
    let f = fs::File::open(zip_path).map_err(|e| invalid(&e))?;
    let mut archive = zip::ZipArchive::new(std::io::BufReader::new(f)).map_err(|e| invalid(&e))?;
    let entries = crate::install::checked_files(lang, &mut archive)?;
    let layout = || tr(lang, "err.vise_layout").to_string();
    // one top folder holds everything
    let mut roots: Vec<&str> = entries.iter().map(|(_, n, _)| n.split_once('/').map_or("", |(r, _)| r)).collect();
    roots.sort_unstable();
    roots.dedup();
    let [root] = roots.as_slice() else { return Err(layout()) };
    if root.is_empty() {
        return Err(layout());
    }
    let prefix = format!("{root}/");
    let read =
        |archive: &mut zip::ZipArchive<std::io::BufReader<fs::File>>, index: usize, size: u64, name: &str| -> Result<Vec<u8>, String> {
            if size > MAX_FILE {
                return Err(trf(lang, "err.mod_too_big", &[("dll", name)]));
            }
            let entry = archive.by_index(index).map_err(|e| invalid(&e))?;
            let mut bytes = Vec::with_capacity(size as usize);
            entry.take(MAX_FILE + 1).read_to_end(&mut bytes).map_err(|e| invalid(&e))?;
            if bytes.len() as u64 != size {
                return Err(invalid(&"size mismatch"));
            }
            Ok(bytes)
        };
    let find = |rel: &str| entries.iter().find(|(_, n, _)| n.get(prefix.len()..).is_some_and(|r| r.eq_ignore_ascii_case(rel)));
    let (mi, _, ms) = find(MANIFEST_FILE).ok_or_else(layout)?;
    let manifest_bytes = read(&mut archive, *mi, (*ms).min(MAX_FILE), MANIFEST_FILE)?;
    let manifest: Manifest = serde_json::from_slice(&manifest_bytes).map_err(|_| layout())?;
    if manifest.schema != SCHEMA {
        return Err(trf(lang, "err.vise_schema", &[("schema", &manifest.schema)]));
    }
    // the launcher installs under the fixed names it knows
    if !manifest.entry_proxy.eq_ignore_ascii_case(PROXY) || !manifest.core_library.eq_ignore_ascii_case(CORE) {
        return Err(trf(lang, "err.vise_schema", &[("schema", &format!("{} / {}", manifest.entry_proxy, manifest.core_library))]));
    }
    let (si, _, ss) = find(SUMS).ok_or_else(layout)?;
    let inner: BTreeMap<String, String> = parse_sums(&String::from_utf8_lossy(&read(&mut archive, *si, *ss, SUMS)?))
        .into_iter()
        .map(|(k, v)| (k.trim_start_matches("./").to_string(), v))
        .collect();
    let mut files: Vec<(String, Vec<u8>, String)> = Vec::new();
    let mut total: u64 = 0;
    for (index, name, size) in &entries {
        let rel = &name[prefix.len()..];
        if !wanted(rel) {
            continue;
        }
        if files.iter().any(|(r, _, _)| r.eq_ignore_ascii_case(rel)) {
            return Err(trf(lang, "err.zip_unsafe", &[("name", name)]));
        }
        total = total.saturating_add(*size);
        if total > MAX_TOTAL {
            return Err(trf(lang, "err.mod_too_big", &[("dll", rel)]));
        }
        let bytes = read(&mut archive, *index, *size, rel)?;
        let hash = sha256_hex(&bytes);
        if inner.get(&rel.to_ascii_lowercase()) != Some(&hash) {
            return Err(trf(lang, "err.vise_sums", &[("file", rel)]));
        }
        files.push((rel.to_string(), bytes, hash));
    }
    // the proxy, the core and every plugin the manifest names are there, and the manifest is
    // the one of this release (`VISE-Runner-Bundle-<version>-windows-x64.zip`)
    let has = |rel: &str| files.iter().any(|(r, _, _)| r.eq_ignore_ascii_case(rel));
    if !has(PROXY) || !has(CORE) || !manifest.bundled_plugins.iter().all(|p| has(p)) {
        return Err(layout());
    }
    let asset_version = asset_name.get(ASSET_PREFIX.len()..asset_name.len().saturating_sub(ASSET_SUFFIX.len()));
    if bundle_asset(asset_name) && asset_version != Some(manifest.version.as_str()) {
        return Err(layout());
    }
    files.sort_by(|a, b| a.0.cmp(&b.0));
    Ok(Prepared { manifest, files })
}

// ---------------------------------------------------------------- records

/// One file the launcher wrote under `bin\`.
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Eq)]
pub struct BundleFile {
    /// Relative to `bin\`, with `/`.
    pub path: String,
    /// Lowercase hex.
    pub sha256: String,
}

/// What the launcher installed of a bundle into one larp folder (launcher.json `bundles`).
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Eq)]
pub struct BundleRecord {
    pub tag: String,
    pub files: Vec<BundleFile>,
    /// The bundle's `preserved_user_files` (relative to `bin\`).
    #[serde(default)]
    pub preserved: Vec<String>,
    /// A foreign `xinput1_4.dll` was moved to `xinput1_4.dll.pre-vise.bak` (launcher 0.3.0: `.vise-bak`); removal puts it back.
    #[serde(default)]
    pub proxy_backup: bool,
    /// The demo trainer was looked at once (`trainer_off_once`): never switched off again. Set
    /// by every install of this launcher (a fresh one puts the trainer off itself); missing in
    /// records of launcher 0.3.2 and older.
    #[serde(default)]
    pub trainer_checked: bool,
}

/// The VISE record of `install`.
pub fn record_of(st: &crate::paths::LauncherState, install: &Path) -> Option<BundleRecord> {
    st.bundles.get(&crate::source::install_key(install)).and_then(|m| m.get(VISE_ID)).cloned()
}

/// Once per VISE record of an older launcher (`trainer_checked` not set): switches the demo
/// trainer (`TRAINER`) off (into `scripts\.disabled\`) when it is on and byte-identical to the
/// shipped one (its recorded sha256), then marks the record checked and saves it with `save`; a
/// changed, already switched-off or missing trainer is only marked. A failed save switches it
/// back on. Ok(true): it was switched off now.
pub fn trainer_off_once(
    lang: &str,
    install: &Path,
    st: &mut crate::paths::LauncherState,
    save: &dyn Fn(&crate::paths::LauncherState) -> Result<(), String>,
) -> Result<bool, String> {
    let Some(mut rec) = record_of(st, install).filter(|r| !r.trainer_checked) else { return Ok(false) };
    let name = TRAINER.rsplit('/').next().unwrap_or(TRAINER);
    let on_path = join_rel(&bin_of(install), TRAINER);
    let shipped = rec.files.iter().find(|f| f.path.eq_ignore_ascii_case(TRAINER)).map(|f| f.sha256.clone());
    let unchanged = is_file(&on_path) && shipped.is_some_and(|h| sha256_file(&on_path).ok().as_deref() == Some(h.as_str()));
    if unchanged {
        crate::vise_scripts::set_script_enabled(lang, install, name, false)?;
    }
    rec.trainer_checked = true;
    let mut next = st.clone();
    set_record(&mut next, install, Some(rec));
    if let Err(e) = save(&next) {
        if unchanged {
            let _ = crate::vise_scripts::set_script_enabled(lang, install, name, true);
        }
        return Err(e);
    }
    *st = next;
    Ok(unchanged)
}

/// Stores (Some) or forgets (None) the VISE record of `install`.
pub fn set_record(st: &mut crate::paths::LauncherState, install: &Path, rec: Option<BundleRecord>) {
    let key = crate::source::install_key(install);
    match rec {
        Some(r) => {
            st.bundles.entry(key).or_default().insert(VISE_ID.to_string(), r);
        }
        None => {
            if let Some(m) = st.bundles.get_mut(&key) {
                m.remove(VISE_ID);
                if m.is_empty() {
                    st.bundles.remove(&key);
                }
            }
        }
    }
}

/// The paths (relative to the larp folder, lowercase, `/`) a larp release update must not
/// write in `install`: every recorded bundle file, and the proxy's `.off`, `.pre-vise.bak` and `.vise-bak`; also the files of own VISE plugins.
pub fn kept_paths_in(st: &crate::paths::LauncherState, install: &Path) -> HashSet<String> {
    let mut out = HashSet::new();
    for rec in st.bundles.get(&crate::source::install_key(install)).into_iter().flat_map(|m| m.values()) {
        out.extend(rec.files.iter().map(|f| format!("{BIN}/{}", f.path).to_ascii_lowercase()));
        out.extend(rec.files.iter().filter_map(|f| script_off_rel(&f.path)).map(|off| format!("{BIN}/{off}").to_ascii_lowercase()));
        out.insert(format!("{BIN}/{PROXY}"));
        out.insert(format!("{BIN}/{PROXY_OFF}"));
        out.insert(format!("{BIN}/{PROXY_BAK}"));
        out.insert(format!("{BIN}/{PROXY_BAK_OLD}"));
    }
    // the files of own VISE plugins (custom_mods.rs) under bin\plugins\
    for c in st.custom_mods.get(&crate::source::install_key(install)).into_iter().flatten() {
        out.extend(crate::custom_mods::kept_paths(c));
    }
    out
}

/// `kept_paths_in` for launcher.json (tests: what `hooks::KEPT` holds, else nothing, so a test
/// never reads the real launcher.json).
pub fn kept_paths(install: &Path) -> HashSet<String> {
    #[cfg(test)]
    {
        let _ = install;
        hooks::KEPT.with(|k| k.borrow().clone()).unwrap_or_default()
    }
    #[cfg(not(test))]
    {
        kept_paths_in(&crate::paths::load_state(), install)
    }
}

#[cfg(test)]
pub(crate) mod hooks {
    use std::cell::RefCell;
    use std::collections::HashSet;
    thread_local! {
        /// What `kept_paths` answers in tests.
        pub static KEPT: RefCell<Option<HashSet<String>>> = const { RefCell::new(None) };
    }
}

// ---------------------------------------------------------------- state

/// VISE's state in a larp folder.
#[derive(Serialize, Debug, Clone, PartialEq, Eq, Default)]
pub struct BundleState {
    /// The recorded proxy (on or off) and core library are there.
    pub installed: bool,
    pub tag: Option<String>,
    /// The proxy is `xinput1_4.dll` (not `.off`).
    pub enabled: bool,
    /// Recorded files changed since (relative to `bin\`, sorted).
    pub changed: Vec<String>,
    /// A `xinput1_4.dll` that is not ours is there: an install moves it aside after a confirm.
    pub proxy_foreign: bool,
    /// Installed and switched off (`xinput1_4.dll.off`): an update keeps it off and leaves a
    /// foreign `xinput1_4.dll` alone.
    pub disabled: bool,
}

fn bin_of(install: &Path) -> PathBuf {
    install.join(BIN)
}

fn join_rel(base: &Path, rel: &str) -> PathBuf {
    rel.split('/').fold(base.to_path_buf(), |p, part| p.join(part))
}

fn is_file(p: &Path) -> bool {
    fs::symlink_metadata(p).is_ok_and(|m| m.file_type().is_file())
}

/// `scripts/.disabled/<name>.luau` for a top-level script `scripts/<name>.luau`, else None.
pub fn script_off_rel(rel: &str) -> Option<String> {
    let (dir, name) = rel.split_once('/')?;
    let script = dir.eq_ignore_ascii_case("scripts")
        && !name.contains('/')
        && !name.starts_with('.')
        && name.to_ascii_lowercase().ends_with(".luau");
    script.then(|| format!("{dir}/{SCRIPTS_OFF}/{name}"))
}

fn recorded<'a>(rec: Option<&'a BundleRecord>, rel: &str) -> Option<&'a BundleFile> {
    rec.and_then(|r| r.files.iter().find(|f| f.path.eq_ignore_ascii_case(rel)))
}

/// Where a recorded file is now: the proxy may be switched off (`.off`), also while a foreign
/// `xinput1_4.dll` appeared next to it; a top-level script may wait in `scripts\.disabled\`.
fn current_path(bin: &Path, rel: &str, rec: Option<&BundleRecord>) -> PathBuf {
    let p = join_rel(bin, rel);
    if rel.eq_ignore_ascii_case(PROXY) && ((!is_file(&p) && is_file(&bin.join(PROXY_OFF))) || proxy_off(bin, rec)) {
        return bin.join(PROXY_OFF);
    }
    match script_off_rel(rel).map(|off| join_rel(bin, &off)) {
        Some(off) if !is_file(&p) && is_file(&off) => off,
        _ => p,
    }
}

/// A recorded path that stays inside `bin\` (a hand-edited launcher.json cannot point elsewhere).
fn safe_recorded(rel: &str) -> bool {
    crate::install::safe_rel(rel) && wanted(rel)
}

fn proxy_is_ours(rec: Option<&BundleRecord>, p: &Path) -> bool {
    is_file(p) && recorded(rec, PROXY).is_some_and(|f| sha256_file(p).ok().as_deref() == Some(f.sha256.as_str()))
}

/// VISE is recorded and switched off: `xinput1_4.dll.off` is there and `xinput1_4.dll` is not
/// ours (missing, or a foreign one that appeared meanwhile).
fn proxy_off(bin: &Path, rec: Option<&BundleRecord>) -> bool {
    rec.is_some() && is_file(&bin.join(PROXY_OFF)) && !proxy_is_ours(rec, &bin.join(PROXY))
}

/// The state of VISE in `install` from its record.
pub fn bundle_state(install: &Path, rec: Option<&BundleRecord>) -> BundleState {
    let bin = bin_of(install);
    let on = bin.join(PROXY);
    let proxy_foreign = is_file(&on) && !proxy_is_ours(rec, &on);
    let Some(r) = rec else { return BundleState { proxy_foreign, ..Default::default() } };
    let proxy_there = is_file(&on) || is_file(&bin.join(PROXY_OFF));
    let installed = proxy_there && is_file(&bin.join(CORE));
    let mut changed: Vec<String> = r
        .files
        .iter()
        .filter(|f| safe_recorded(&f.path))
        .filter(|f| {
            let p = current_path(&bin, &f.path, rec);
            is_file(&p) && sha256_file(&p).ok().as_deref() != Some(f.sha256.as_str())
        })
        .map(|f| f.path.clone())
        .collect();
    changed.sort();
    let disabled = installed && proxy_off(&bin, rec);
    BundleState {
        installed,
        tag: Some(r.tag.clone()),
        enabled: installed && is_file(&on) && !proxy_foreign,
        changed,
        proxy_foreign,
        disabled,
    }
}

// ---------------------------------------------------------------- install

/// The install of a prepared bundle: its release, the record before it, whether the user
/// confirmed moving a foreign proxy aside, and how a record is stored (Some) or put back.
pub struct Install<'a> {
    pub tag: &'a str,
    pub old: Option<&'a BundleRecord>,
    pub confirm_proxy: bool,
    pub save: &'a dyn Fn(Option<&BundleRecord>) -> Result<(), String>,
}

/// What an install did.
#[derive(Debug)]
pub struct Installed {
    pub record: BundleRecord,
    /// User changes that stayed (relative to `bin\`, sorted).
    pub kept: Vec<String>,
}

/// What happens to the file at one path.
enum Step {
    /// Written; the existing file (if any) is set aside first: to a temporary name dropped after
    /// the install (`Drop`), to a kept `.bak` (`Bak`) or, for a foreign proxy, to `.pre-vise.bak`.
    Write(Aside),
    /// A user change (or a preserved file the user has): stays as it is.
    Keep,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Aside {
    None,
    Drop,
    Bak,
    ProxyBak,
}

/// `<bin>\<rel>` as the user reads it.
fn shown(rel: &str) -> String {
    format!("{BIN}\\{}", rel.replace('/', "\\"))
}

/// Err `err.mod_dir` when a folder between `bin` and `rel` is a link or a file.
fn check_parents(lang: &str, bin: &Path, rel: &str) -> Result<(), String> {
    let mut p = bin.to_path_buf();
    let parts: Vec<&str> = rel.split('/').collect();
    for part in &parts[..parts.len() - 1] {
        p.push(part);
        match fs::symlink_metadata(&p) {
            Ok(m) if m.file_type().is_dir() => {}
            Ok(_) => return Err(trf(lang, "err.mod_dir", &[("p", &p.display().to_string())])),
            Err(_) => break,
        }
    }
    Ok(())
}

/// Ok when a foreign proxy may be moved to `.pre-vise.bak`: the user confirmed it (else Err
/// `err.vise_proxy_foreign`) and that name is free (else Err `err.mod_foreign_file`).
fn proxy_aside(lang: &str, bin: &Path, confirmed: bool) -> Result<(), String> {
    if !confirmed {
        return Err(tr(lang, "err.vise_proxy_foreign").to_string());
    }
    if fs::symlink_metadata(bin.join(PROXY_BAK)).is_ok() {
        return Err(trf(lang, "err.mod_foreign_file", &[("file", &shown(PROXY_BAK))]));
    }
    Ok(())
}

/// Installs the prepared bundle `prep` into `<install>\bin\` and returns the record it stored.
///
/// Every path is planned before anything is written: a file that is not recorded as ours is
/// never overwritten (Err `err.mod_foreign_file`), except a preserved user file (kept as it is)
/// and the proxy (moved to `.pre-vise.bak`, only with `confirm_proxy`, else Err
/// `err.vise_proxy_foreign`). A recorded file the user changed is kept when it is a user file,
/// else set aside as `.bak`. Then the files are written as `<path>.vise-new`, the record is
/// saved, and they are renamed into place; a failure puts everything back and saves `old` again.
/// Recorded files the new version no longer has are deleted while unchanged. While the switch is
/// off the new proxy goes to `xinput1_4.dll.off` (it stays off) and a foreign `xinput1_4.dll`
/// is left alone. A top-level script the user switched off (only in `scripts\.disabled\`) is
/// updated there; on a fresh install (`TRAINER` not recorded, in neither place) the demo trainer
/// goes to `scripts\.disabled\`.
pub fn install_bundle(lang: &str, install: &Path, prep: &Prepared, i: &Install, on_line: &dyn Fn(&str)) -> Result<Installed, String> {
    let bin = bin_of(install);
    match fs::symlink_metadata(&bin) {
        Ok(m) if m.file_type().is_dir() => {}
        _ => return Err(trf(lang, "err.mod_dir", &[("p", &bin.display().to_string())])),
    }
    // switched off: the proxy is updated as `.off`
    let off = proxy_off(&bin, i.old);
    // top-level scripts that go to scripts\.disabled\ (lowercase): switched off by the user, or
    // the demo trainer on a fresh install
    let absent = |p: &Path| fs::symlink_metadata(p).is_err();
    let scripts_off: HashSet<String> = prep
        .files
        .iter()
        .filter(|(rel, _, _)| {
            let Some(off_rel) = script_off_rel(rel) else { return false };
            let (on_p, off_p) = (join_rel(&bin, rel), join_rel(&bin, &off_rel));
            let user_off = absent(&on_p) && is_file(&off_p);
            let fresh_trainer = rel.eq_ignore_ascii_case(TRAINER) && recorded(i.old, rel).is_none() && absent(&on_p) && absent(&off_p);
            user_off || fresh_trainer
        })
        .map(|(rel, _, _)| rel.to_ascii_lowercase())
        .collect();
    let dst_rel = |rel: &str| match script_off_rel(rel) {
        Some(off_rel) if scripts_off.contains(&rel.to_ascii_lowercase()) => off_rel,
        _ => rel.to_string(),
    };
    let dst_of = |rel: &str| if off && rel.eq_ignore_ascii_case(PROXY) { bin.join(PROXY_OFF) } else { join_rel(&bin, &dst_rel(rel)) };
    let preserved = &prep.manifest.preserved_user_files;
    let mut plan: Vec<(&str, &[u8], &str, Step)> = Vec::new();
    let mut kept: Vec<String> = Vec::new();
    let mut kept_records: Vec<BundleFile> = Vec::new();
    let mut proxy_moved = false;
    for (rel, bytes, hash) in &prep.files {
        check_parents(lang, &bin, &dst_rel(rel))?;
        let dst = dst_of(rel);
        let foreign = || trf(lang, "err.mod_foreign_file", &[("file", &shown(rel))]);
        let step = match fs::symlink_metadata(&dst) {
            Err(_) => Step::Write(Aside::None),
            Ok(m) if !m.file_type().is_file() => return Err(foreign()),
            Ok(_) => match recorded(i.old, rel) {
                Some(f) => {
                    let unchanged = sha256_file(&dst).ok().as_deref() == Some(f.sha256.as_str());
                    if unchanged {
                        Step::Write(Aside::Drop)
                    } else if rel.eq_ignore_ascii_case(PROXY) && !off {
                        // another program replaced our proxy: foreign, as an unrecorded one
                        proxy_aside(lang, &bin, i.confirm_proxy)?;
                        proxy_moved = true;
                        Step::Write(Aside::ProxyBak)
                    } else if user_file(rel, preserved) {
                        kept_records.push(f.clone());
                        Step::Keep
                    } else {
                        Step::Write(Aside::Bak)
                    }
                }
                None if rel.eq_ignore_ascii_case(PROXY) => {
                    proxy_aside(lang, &bin, i.confirm_proxy)?;
                    proxy_moved = true;
                    Step::Write(Aside::ProxyBak)
                }
                // the user's own settings from an earlier install by hand: kept, not recorded
                // (and not reported as changed: the launcher never installed it)
                None if preserved.iter().any(|p| p.eq_ignore_ascii_case(rel)) => {
                    plan.push((rel, bytes, hash, Step::Keep));
                    continue;
                }
                None => return Err(foreign()),
            },
        };
        if matches!(step, Step::Keep) {
            kept.push(rel.clone());
        }
        plan.push((rel, bytes, hash, step));
    }
    // stage
    let staged = |rel: &str| {
        let p = dst_of(rel);
        let name = p.file_name().unwrap_or_default().to_string_lossy().into_owned();
        p.with_file_name(format!("{name}.vise-new"))
    };
    let mut made_dirs: Vec<PathBuf> = Vec::new();
    let cleanup = |made_dirs: &[PathBuf]| {
        for (rel, _, _, step) in &plan {
            if matches!(step, Step::Write(_)) {
                let _ = fs::remove_file(staged(rel));
            }
        }
        for d in made_dirs.iter().rev() {
            let _ = fs::remove_dir(d);
        }
    };
    for (rel, bytes, _, step) in &plan {
        if !matches!(step, Step::Write(_)) {
            continue;
        }
        let dst = dst_of(rel);
        // the folders it needs, remembered so a failure removes them again
        let mut missing = Vec::new();
        let mut d = dst.parent().map(Path::to_path_buf);
        while let Some(dir) = d.filter(|d| *d != bin && !d.exists()) {
            missing.push(dir.clone());
            d = dir.parent().map(Path::to_path_buf);
        }
        for dir in missing.into_iter().rev() {
            if let Err(e) = fs::create_dir(&dir) {
                cleanup(&made_dirs);
                return Err(write_err(lang, &dir, &e));
            }
            made_dirs.push(dir);
        }
        on_line(&trf(lang, "msg.mod_write", &[("file", &shown(rel))]));
        if let Err(e) = crate::durable::write_atomic(&staged(rel), bytes) {
            cleanup(&made_dirs);
            return Err(write_err(lang, &staged(rel), &e));
        }
    }
    let mut files: Vec<BundleFile> = plan
        .iter()
        .filter(|(_, _, _, s)| matches!(s, Step::Write(_)))
        .map(|(rel, _, hash, _)| BundleFile { path: rel.to_string(), sha256: hash.to_string() })
        .chain(kept_records)
        .collect();
    files.sort_by(|a, b| a.path.cmp(&b.path));
    let record = BundleRecord {
        tag: i.tag.to_string(),
        files,
        preserved: preserved.clone(),
        proxy_backup: proxy_moved || i.old.is_some_and(|o| o.proxy_backup),
        // an update of an older launcher's install leaves the once-only check to trainer_off_once
        trainer_checked: i.old.is_none_or(|o| o.trainer_checked),
    };
    if let Err(e) = (i.save)(Some(&record)) {
        cleanup(&made_dirs);
        return Err(e);
    }
    // move into place: (target, the old file set aside, how)
    let mut moved: Vec<(PathBuf, Option<PathBuf>, Aside)> = Vec::new();
    let undo = |moved: &[(PathBuf, Option<PathBuf>, Aside)], made_dirs: &[PathBuf], e: String| {
        for (dst, aside, _) in moved.iter().rev() {
            let _ = fs::remove_file(dst);
            if let Some(a) = aside {
                let _ = fs::rename(a, dst);
            }
        }
        cleanup(made_dirs);
        let _ = (i.save)(i.old);
        Err(e)
    };
    for (rel, _, _, step) in &plan {
        let Step::Write(how) = step else { continue };
        let dst = dst_of(rel);
        let aside = match how {
            Aside::None => None,
            Aside::Drop => Some(dst.with_file_name(format!("{}.vise-old", dst.file_name().unwrap_or_default().to_string_lossy()))),
            Aside::Bak => free_backup(&dst),
            Aside::ProxyBak => Some(bin.join(PROXY_BAK)),
        };
        if *how != Aside::None {
            let Some(a) = &aside else { return undo(&moved, &made_dirs, write_err(lang, &dst, &"no free .bak name")) };
            if *how == Aside::Drop {
                let _ = fs::remove_file(a); // a stale one from a killed install
            }
            if let Err(e) = fs::rename(&dst, a) {
                return undo(&moved, &made_dirs, write_err(lang, a, &e));
            }
        }
        if let Err(e) = fs::rename(staged(rel), &dst) {
            if let Some(a) = &aside {
                let _ = fs::rename(a, &dst);
            }
            return undo(&moved, &made_dirs, write_err(lang, &dst, &e));
        }
        moved.push((dst, aside, *how));
    }
    let rel_of = |p: &Path| p.strip_prefix(&bin).map(|r| r.to_string_lossy().replace('\\', "/")).unwrap_or_default();
    for (dst, aside, how) in &moved {
        match (aside, how) {
            (Some(a), Aside::Drop) => {
                let _ = fs::remove_file(a);
            }
            (Some(a), Aside::Bak | Aside::ProxyBak) => {
                on_line(&trf(lang, "msg.mod_backup", &[("file", &shown(&rel_of(dst))), ("bak", &shown(&rel_of(a)))]));
            }
            _ => {}
        }
    }
    // files of the old version the new one no longer has
    if let Some(old) = i.old {
        for f in old.files.iter().filter(|f| safe_recorded(&f.path) && !prep.files.iter().any(|(r, _, _)| r.eq_ignore_ascii_case(&f.path)))
        {
            let p = current_path(&bin, &f.path, i.old);
            if !is_file(&p) {
                continue;
            }
            if sha256_file(&p).ok().as_deref() == Some(f.sha256.as_str()) {
                if fs::remove_file(&p).is_ok() {
                    on_line(&trf(lang, "msg.mod_removed", &[("file", &shown(&f.path))]));
                    remove_empty_parents(&bin, &p);
                }
            } else {
                kept.push(f.path.clone());
            }
        }
    }
    kept.sort();
    for k in &kept {
        on_line(&trf(lang, "msg.mod_kept", &[("file", &shown(k))]));
    }
    Ok(Installed { record, kept })
}

/// Removes the folders above `file` up to (not including) `bin` while they are empty.
fn remove_empty_parents(bin: &Path, file: &Path) {
    let mut d = file.parent().map(Path::to_path_buf);
    while let Some(dir) = d.filter(|d| d.starts_with(bin) && d != bin) {
        if fs::remove_dir(&dir).is_err() {
            break;
        }
        d = dir.parent().map(Path::to_path_buf);
    }
}

// ---------------------------------------------------------------- removal, switch

/// What a removal did (paths relative to `bin\`).
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Removed {
    pub removed: Vec<String>,
    /// Recorded files that were changed since: kept (sorted).
    pub kept: Vec<String>,
    /// The foreign proxy came back from its backup.
    pub restored_proxy: bool,
}

/// Removes VISE from `<install>\bin\`: exactly the recorded files whose sha256 still matches
/// (the proxy also while switched off, a top-level script in `scripts\` and in
/// `scripts\.disabled\`, each copy on its own); changed ones stay and are reported. Emptied
/// folders go. A foreign proxy moved aside by the install comes back.
pub fn remove_bundle(lang: &str, install: &Path, rec: &BundleRecord, on_line: &dyn Fn(&str)) -> Result<Removed, String> {
    let bin = bin_of(install);
    match fs::symlink_metadata(&bin) {
        Ok(m) if m.file_type().is_dir() => {}
        _ => return Err(trf(lang, "err.mod_dir", &[("p", &bin.display().to_string())])),
    }
    let mut out = Removed::default();
    for f in rec.files.iter().filter(|f| safe_recorded(&f.path)) {
        check_parents(lang, &bin, &f.path)?;
        let places = match script_off_rel(&f.path) {
            Some(off) => {
                check_parents(lang, &bin, &off)?;
                vec![join_rel(&bin, &f.path), join_rel(&bin, &off)]
            }
            None => vec![current_path(&bin, &f.path, Some(rec))],
        };
        for p in places.iter().filter(|p| is_file(p)) {
            if sha256_file(p).ok().as_deref() == Some(f.sha256.as_str()) {
                fs::remove_file(p).map_err(|e| write_err(lang, p, &e))?;
                on_line(&trf(lang, "msg.mod_removed", &[("file", &shown(&f.path))]));
                if !out.removed.contains(&f.path) {
                    out.removed.push(f.path.clone());
                }
                remove_empty_parents(&bin, p);
            } else if !out.kept.contains(&f.path) {
                out.kept.push(f.path.clone());
            }
        }
    }
    out.kept.sort();
    for k in &out.kept {
        on_line(&trf(lang, "msg.mod_kept", &[("file", &shown(k))]));
    }
    // the backup under today's name, else under the name of launcher 0.3.0
    let bak = [PROXY_BAK, PROXY_BAK_OLD].iter().map(|n| bin.join(n)).find(|p| is_file(p)).unwrap_or_else(|| bin.join(PROXY_BAK));
    if rec.proxy_backup && is_file(&bak) && fs::symlink_metadata(bin.join(PROXY)).is_err() {
        fs::rename(&bak, bin.join(PROXY)).map_err(|e| write_err(lang, &bak, &e))?;
        on_line(&trf(lang, "msg.vise_proxy_restored", &[("file", &shown(PROXY))]));
        out.restored_proxy = true;
    }
    // what is left of the proxy once the record is gone: named, so it is not forgotten
    for (name, ours) in [(PROXY_OFF, true), (PROXY_BAK, rec.proxy_backup), (PROXY_BAK_OLD, rec.proxy_backup)] {
        if ours && is_file(&bin.join(name)) && !out.kept.iter().any(|k| k == name) {
            on_line(&trf(lang, "msg.mod_kept", &[("file", &shown(name))]));
            out.kept.push(name.to_string());
        }
    }
    Ok(out)
}

/// The card's switch: on renames `xinput1_4.dll.off` to `xinput1_4.dll`, off the other way.
/// Only our own proxy is renamed (Err `err.vise_switch` otherwise); already in the asked state
/// is Ok. Switching on while a foreign `xinput1_4.dll` appeared meanwhile is refused
/// (`err.vise_switch_foreign`): it is never overwritten.
pub fn set_enabled(lang: &str, install: &Path, rec: &BundleRecord, on: bool) -> Result<(), String> {
    let bin = bin_of(install);
    let (dll, off) = (bin.join(PROXY), bin.join(PROXY_OFF));
    let ours =
        |p: &Path| is_file(p) && recorded(Some(rec), PROXY).is_some_and(|f| sha256_file(p).ok().as_deref() == Some(f.sha256.as_str()));
    let refuse = || Err(tr(lang, "err.vise_switch").to_string());
    let (from, to) = if on { (&off, &dll) } else { (&dll, &off) };
    if ours(to) && fs::symlink_metadata(from).is_err() {
        return Ok(());
    }
    if on && ours(from) && is_file(to) && !ours(to) {
        return Err(tr(lang, "err.vise_switch_foreign").to_string());
    }
    if !ours(from) || fs::symlink_metadata(to).is_ok() {
        return refuse();
    }
    fs::rename(from, to).map_err(|e| write_err(lang, to, &e))
}

#[cfg(test)]
#[path = "bundle_tests.rs"]
mod tests;
