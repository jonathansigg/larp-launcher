use crate::bundle::BundleRecord;
use crate::custom_mods::CustomMod;
use crate::i18n;
use crate::mods::ModRecord;
use crate::source::Source;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

const STORE_PACKAGE: &str = "Claude_pzs8sxrjxfjjc";
const LARP_DIR_NAME: &str = "CNF-Larp-v1.2.3";
const STATE_FILE: &str = "launcher.json";
/// The launcher's folder under `%APPDATA%`.
const STATE_DIR: &str = "larp-launcher";
/// An environment variable that, when set and not empty, forces the larp folder (over
/// launcher.json and the default). For development: point it at a temp copy so the
/// launcher never migrates or writes a real install.
pub const LARP_DIR_ENV: &str = "LARP_LAUNCHER_DIR";

/// The larp folder `LARP_LAUNCHER_DIR` forces, if set.
pub fn larp_dir_override() -> Option<PathBuf> {
    let v = std::env::var_os(LARP_DIR_ENV)?;
    let s = v.to_string_lossy();
    let s = s.trim().trim_matches('"').trim();
    (!s.is_empty()).then(|| PathBuf::from(s))
}

/// A larp folder has `bin\larp.exe`, and is not larp-more-better's, which may have one too.
pub fn is_larp_dir(p: &Path) -> bool {
    p.join("bin").join("larp.exe").is_file() && !crate::lmb::is_lmb_dir(p)
}

/// A larp folder that lost `bin\larp.exe` (a virus scanner's quarantine, say): a real folder
/// with a `bin` folder that still holds larp's own parts (`shader-replace`, `dlss`, `fsr`, the
/// launcher's backup `previous`) or a `BUILD.txt`. A repair (a full install into it, with the
/// usual backup) gets larp back without losing the settings, mods and game folder there.
/// larp-more-better's folder has a `bin\fsr` as well and is none.
pub fn is_damaged_larp_dir(p: &Path) -> bool {
    let real = std::fs::symlink_metadata(p).is_ok_and(|m| m.is_dir() && !m.file_type().is_symlink());
    let bin = p.join("bin");
    real && !is_larp_dir(p)
        && bin.is_dir()
        && !crate::lmb::is_lmb_dir(p)
        && (["shader-replace", "dlss", "fsr", "previous"].iter().any(|d| bin.join(d).is_dir()) || p.join("BUILD.txt").is_file())
}

/// One part of a complete larp package, for the system check.
#[derive(Serialize, Debug, Clone, PartialEq)]
pub struct PackageItem {
    /// The path inside the larp folder, as shown (e.g. `bin\larp.exe`).
    pub item: String,
    pub ok: bool,
}

/// What a larp package needs: `bin\larp.exe` (a file) and the shader-replace, DLSS and FSR
/// folders beside it.
const PACKAGE_PARTS: &[(&str, bool)] = &[("larp.exe", true), ("shader-replace", false), ("dlss", false), ("fsr", false)];

/// Which parts of a larp package `install` has.
pub fn package_check(install: &Path) -> Vec<PackageItem> {
    let bin = install.join("bin");
    PACKAGE_PARTS
        .iter()
        .map(|&(name, file)| {
            let p = bin.join(name);
            PackageItem { item: format!("bin{}{name}", std::path::MAIN_SEPARATOR), ok: if file { p.is_file() } else { p.is_dir() } }
        })
        .collect()
}

/// Default larp install dir, when launcher.json names none: the v1.2.3 folder (its packaged-app
/// redirect location first, then the plain `%LOCALAPPDATA%` one) when it is a larp folder, or
/// else when it still holds something (a damaged install, say larp.exe quarantined: the user
/// sees their own folder and what is wrong with it, not an empty new one); otherwise
/// `%LOCALAPPDATA%\Larp`, the release zips' root folder name, for a first install.
pub fn default_larp_dir() -> PathBuf {
    #[cfg(target_os = "linux")]
    if let Some(home) = crate::linux::home() {
        return default_larp_dir_linux(&home);
    }
    let local = std::env::var_os("LOCALAPPDATA").map(PathBuf::from).unwrap_or_default();
    default_larp_dir_in(&local)
}

/// On Linux `~/Games/Larp`, or `~/Larp` while there is no `~/Games`.
#[cfg(target_os = "linux")]
fn default_larp_dir_linux(home: &Path) -> PathBuf {
    let games = home.join("Games");
    let all = [games.join(FRESH_DIR_NAME), games.join("larp"), home.join(FRESH_DIR_NAME), home.join("larp")];
    all.iter().find(|d| is_larp_dir(d)).cloned().unwrap_or_else(|| {
        if games.is_dir() {
            games.join(FRESH_DIR_NAME)
        } else {
            home.join(FRESH_DIR_NAME)
        }
    })
}

fn default_larp_dir_in(local: &Path) -> PathBuf {
    let packaged = local.join("Packages").join(STORE_PACKAGE).join("LocalCache").join("Local").join(LARP_DIR_NAME);
    let old = [packaged, local.join(LARP_DIR_NAME)];
    old.iter()
        .find(|d| is_larp_dir(d))
        .or_else(|| old.iter().find(|d| d.exists() && !is_fresh_dir(d)))
        .cloned()
        .unwrap_or_else(|| local.join(FRESH_DIR_NAME))
}

/// The default folder of a first install, as the release zips name their root folder.
const FRESH_DIR_NAME: &str = "Larp";

/// What a chosen larp folder is: a larp folder already, or a place for a first install.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Target {
    Larp,
    /// Missing (its parent exists) or empty: a first install creates and fills it.
    Fresh,
    /// A larp folder without `bin\larp.exe` (`is_damaged_larp_dir`): a full install repairs it.
    Damaged,
}

/// Entries the launcher itself may leave in a folder before anything is installed there: its
/// job lock and a staging folder.
fn launcher_own(name: &std::ffi::OsStr) -> bool {
    let n = name.to_string_lossy();
    n.eq_ignore_ascii_case(crate::joblock::LOCK_FILE) || n.eq_ignore_ascii_case(crate::install::STAGING)
}

/// Whether `p` is missing, or a folder that holds nothing but the launcher's own entries
/// (`launcher_own`). A link is never fresh.
pub fn is_fresh_dir(p: &Path) -> bool {
    match std::fs::symlink_metadata(p) {
        Err(e) => e.kind() == std::io::ErrorKind::NotFound,
        Ok(m) if m.is_dir() => std::fs::read_dir(p).is_ok_and(|mut es| es.all(|e| e.is_ok_and(|e| launcher_own(&e.file_name())))),
        Ok(_) => false,
    }
}

/// `p` lowercased, component by component, for prefix tests.
pub(crate) fn lower_path(p: &Path) -> PathBuf {
    p.components().map(|c| c.as_os_str().to_string_lossy().to_lowercase()).collect()
}

/// System folders a first install must never go into: Program Files (both), Windows; on Linux
/// the root folders that belong to the system.
pub(crate) fn system_dirs() -> Vec<PathBuf> {
    if cfg!(target_os = "linux") {
        return ["/bin", "/boot", "/dev", "/etc", "/lib", "/lib64", "/nix", "/opt", "/proc", "/root", "/sbin", "/sys", "/usr", "/var"]
            .map(PathBuf::from)
            .to_vec();
    }
    ["ProgramFiles", "ProgramFiles(x86)", "ProgramW6432", "SystemRoot", "windir"]
        .iter()
        .filter_map(|v| std::env::var_os(v).filter(|s| !s.is_empty()).map(PathBuf::from))
        .collect()
}

/// Whether `p` is or lies inside a game folder: it or a folder above it holds
/// `game_scarlett_master.exe`, directly or in its `game` or `Content` subfolder.
pub(crate) fn in_game_dir(p: &Path) -> bool {
    p.ancestors().any(|a| {
        !a.as_os_str().is_empty()
            && [a.to_path_buf(), a.join("game"), a.join("Content")].iter().any(|d| d.join(crate::launch::GAME_EXE).is_file())
    })
}

/// Checks a folder chosen as the larp folder (`set_larp_dir`, a first install):
/// - a larp folder is taken as it is, and so is a damaged one (`is_damaged_larp_dir`);
/// - a folder that does not exist yet (its parent does) or is empty is a place for a first
///   install, unless it is relative, inside a game folder (`in_game_dir`) or inside Program
///   Files or Windows;
/// - anything else is refused, above all a folder with other files in it (Documents, ...).
///
/// Err: the translated reason.
pub fn check_target(lang: &str, dir: &Path) -> Result<Target, String> {
    check_target_with(lang, dir, &system_dirs())
}

fn check_target_with(lang: &str, dir: &Path, system: &[PathBuf]) -> Result<Target, String> {
    if is_larp_dir(dir) {
        return Ok(Target::Larp);
    }
    if is_damaged_larp_dir(dir) {
        return Ok(Target::Damaged);
    }
    let err = |key: &str| Err(i18n::trf(lang, key, &[("p", &dir.display().to_string())]));
    if dir.ancestors().any(crate::lmb::is_lmb_dir) {
        return err("err.larp_lmb_dir");
    }
    check_place(lang, dir, system)?;
    if is_fresh_dir(dir) {
        Ok(Target::Fresh)
    } else {
        err("err.target_not_empty")
    }
}

/// Whether something may be installed at `dir`, whatever is in it: a full path outside the
/// `system` folders and the game, no link, and the folder or at least its parent exists.
pub(crate) fn check_place(lang: &str, dir: &Path, system: &[PathBuf]) -> Result<(), String> {
    let shown = dir.display().to_string();
    let err = |key: &str| Err(i18n::trf(lang, key, &[("p", &shown)]));
    if !dir.is_absolute() || dir.components().any(|c| matches!(c, std::path::Component::ParentDir)) {
        return err("err.target_relative");
    }
    let lower = lower_path(dir);
    if system.iter().any(|s| lower.starts_with(lower_path(s))) {
        return err("err.target_system");
    }
    if in_game_dir(dir) {
        return err("err.target_game");
    }
    match std::fs::symlink_metadata(dir) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            if dir.parent().is_some_and(Path::is_dir) {
                Ok(())
            } else {
                let parent = dir.parent().unwrap_or(dir).display().to_string();
                Err(i18n::trf(lang, "err.dir_not_found", &[("p", &parent)]))
            }
        }
        Err(e) => Err(i18n::trf(lang, "err.read_file", &[("file", &shown), ("e", &e.to_string())])),
        Ok(m) if m.file_type().is_symlink() => err("err.target_link"),
        Ok(_) => Ok(()),
    }
}

/// Reads the `$src = '...'` line of update-from-git.ps1.
pub fn build_src(update_script: &str) -> Option<String> {
    update_script.lines().find_map(|line| {
        let rest = line.trim().strip_prefix("$src")?.trim_start();
        let rest = rest.strip_prefix('=')?.trim_start();
        let rest = rest.strip_prefix('\'')?;
        let end = rest.find('\'')?;
        Some(rest[..end].to_string())
    })
}

/// Keeps the `sources` entries that parse; a bad one (or a bad map) must not cost the rest of
/// launcher.json.
fn lenient_sources<'de, D>(d: D) -> Result<BTreeMap<String, Source>, D::Error>
where
    D: serde::Deserializer<'de>,
{
    let raw = serde_json::Value::deserialize(d)?;
    let serde_json::Value::Object(map) = raw else { return Ok(BTreeMap::new()) };
    Ok(map.into_iter().filter_map(|(k, v)| serde_json::from_value::<Source>(v).ok().map(|s| (k, s))).collect())
}

/// The mods the launcher installed, per larp folder: the entries that parse are kept, like
/// `lenient_sources`.
fn lenient_mods<'de, D>(d: D) -> Result<BTreeMap<String, BTreeMap<String, ModRecord>>, D::Error>
where
    D: serde::Deserializer<'de>,
{
    let raw = serde_json::Value::deserialize(d)?;
    let serde_json::Value::Object(map) = raw else { return Ok(BTreeMap::new()) };
    Ok(map
        .into_iter()
        .filter_map(|(k, v)| {
            let serde_json::Value::Object(per) = v else { return None };
            let recs: BTreeMap<String, ModRecord> =
                per.into_iter().filter_map(|(id, r)| serde_json::from_value::<ModRecord>(r).ok().map(|r| (id, r))).collect();
            Some((k, recs))
        })
        .collect())
}

/// The entries per larp folder that parse (`lenient_sources`), for own mods and bundles: a
/// broken entry costs only that larp folder's list.
fn lenient_per_dir<'de, D, T>(d: D) -> Result<BTreeMap<String, T>, D::Error>
where
    D: serde::Deserializer<'de>,
    T: serde::de::DeserializeOwned,
{
    let raw = serde_json::Value::deserialize(d)?;
    let serde_json::Value::Object(map) = raw else { return Ok(BTreeMap::new()) };
    Ok(map.into_iter().filter_map(|(k, v)| serde_json::from_value::<T>(v).ok().map(|t| (k, t))).collect())
}

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
#[serde(default)]
pub struct LauncherState {
    pub larp_dir: Option<String>,
    /// The engine PLAY and the pages are about: "larp" or "lmb" (larp-more-better); None: never
    /// chosen (main's `selected_engine`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub engine: Option<String>,
    /// The folder of larp-more-better (`src/lmb.rs`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub lmb_dir: Option<String>,
    /// The game folder larp-more-better is set up from (Linux, `src/lmb_linux.rs`); None: larp's.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub lmb_game_dir: Option<String>,
    /// Where larp-more-better comes from (`src/lmb_build.rs`); None: upstream's releases.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub lmb_source: Option<Source>,
    /// "x" or "s"
    pub series: String,
    /// UI language (one of `i18n::LANGS`); None until the UI has picked one.
    pub lang: Option<String>,
    /// The install source per larp folder, keyed by `source::install_key`.
    #[serde(default, deserialize_with = "lenient_sources")]
    pub sources: BTreeMap<String, Source>,
    /// The mods the launcher installed (Mods card), per larp folder (`source::install_key`),
    /// then per mod id: the release tag and the files written, with their sha256.
    #[serde(default, deserialize_with = "lenient_mods", skip_serializing_if = "BTreeMap::is_empty")]
    pub mods: BTreeMap<String, BTreeMap<String, ModRecord>>,
    /// Own mods from GitHub (Mods page), per larp folder (`source::install_key`): the repo, the
    /// asset name pattern, the installed tag and the files written, with their sha256.
    #[serde(default, deserialize_with = "lenient_per_dir", skip_serializing_if = "BTreeMap::is_empty")]
    pub custom_mods: BTreeMap<String, Vec<CustomMod>>,
    /// Bundle mods (VISE) per larp folder, then per id: the files written under `bin\`.
    #[serde(default, deserialize_with = "lenient_per_dir", skip_serializing_if = "BTreeMap::is_empty")]
    pub bundles: BTreeMap<String, BTreeMap<String, BundleRecord>>,
    /// The title's own setting values per larp folder (`source::install_key`), as larp reported
    /// them in play.log on its last run (`titlevalues`): key → larp's value word.
    #[serde(default, deserialize_with = "lenient_per_dir", skip_serializing_if = "BTreeMap::is_empty")]
    pub title_values: BTreeMap<String, BTreeMap<String, String>>,
    /// The mod load order the user chose per larp folder (`source::install_key`), see
    /// `loadorder`. Missing: larp's own order by file name, nothing renamed.
    #[serde(default, deserialize_with = "lenient_per_dir", skip_serializing_if = "BTreeMap::is_empty")]
    pub load_order: BTreeMap<String, Vec<crate::loadorder::OrderEntry>>,
    /// The VISE plugin load order the user chose per larp folder (`source::install_key`), see
    /// `loadorder::Folder::VisePlugins`. Missing: VISE's own order by file name.
    #[serde(default, deserialize_with = "lenient_per_dir", skip_serializing_if = "BTreeMap::is_empty")]
    pub vise_load_order: BTreeMap<String, Vec<crate::loadorder::OrderEntry>>,
    /// The automatic backup after every run (`backup`, System page); a broken entry is the
    /// default (off).
    #[serde(default, deserialize_with = "lenient_value", skip_serializing_if = "is_default_auto")]
    pub auto_backup: crate::backup::AutoBackup,
    /// The Google Drive backup (`gdrive`): the connected account's email, our folder's id and
    /// the "after every run" choice; never a token (that is in the Credential Manager).
    #[serde(default, deserialize_with = "lenient_value", skip_serializing_if = "is_default_drive")]
    pub google_drive: crate::gdrive::DriveState,
    /// The newest backup that worked (`backup::LastBackup`); None before the first one.
    #[serde(default, deserialize_with = "lenient_value", skip_serializing_if = "Option::is_none")]
    pub last_backup: Option<crate::backup::LastBackup>,
    /// The larp installations side by side (`installs`); `larp_dir` is the current one's
    /// folder. Empty in a launcher.json from before: `installs::ensure` fills it.
    #[serde(default, deserialize_with = "crate::installs::lenient_list", skip_serializing_if = "Vec::is_empty")]
    pub installations: Vec<crate::installs::Installation>,
    /// The id of the default installation (★), preselected on the Start page.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub default_install: Option<String>,
    /// The local AI assistants switched on and the default one (`aiagents`, System page); a
    /// broken entry is the default (none).
    #[serde(default, deserialize_with = "lenient_value", skip_serializing_if = "crate::aiagents::AiSettings::is_default")]
    pub ai_agents: crate::aiagents::AiSettings,
    /// The adapted recommendations per larp folder (`source::install_key`), see `adapted`:
    /// key → value learned from play.log or an AI answer.
    #[serde(default, deserialize_with = "lenient_per_dir", skip_serializing_if = "BTreeMap::is_empty")]
    pub adapted_recs: BTreeMap<String, crate::adapted::AdaptedMap>,
    /// "Record frame times with PresentMon" (Start page): PLAY starts PresentMon elevated
    /// beside larp (`presentmon`). Off by default.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub presentmon: bool,
    /// The screen the game opens on (`screen`); None: where Windows opens it.
    #[serde(default, deserialize_with = "lenient_value", skip_serializing_if = "Option::is_none")]
    pub screen: Option<crate::screen::Choice>,
}

fn is_default_drive(d: &crate::gdrive::DriveState) -> bool {
    *d == crate::gdrive::DriveState::default()
}

fn is_default_auto(a: &crate::backup::AutoBackup) -> bool {
    *a == crate::backup::AutoBackup::default()
}

/// The value when it parses, else its default: a broken entry costs only itself.
fn lenient_value<'de, D, T>(d: D) -> Result<T, D::Error>
where
    D: serde::Deserializer<'de>,
    T: serde::de::DeserializeOwned + Default,
{
    let raw = serde_json::Value::deserialize(d)?;
    Ok(serde_json::from_value(raw).unwrap_or_default())
}

impl Default for LauncherState {
    fn default() -> Self {
        LauncherState {
            larp_dir: None,
            engine: None,
            series: "x".into(),
            lang: None,
            sources: BTreeMap::new(),
            mods: BTreeMap::new(),
            custom_mods: BTreeMap::new(),
            bundles: BTreeMap::new(),
            title_values: BTreeMap::new(),
            load_order: BTreeMap::new(),
            vise_load_order: BTreeMap::new(),
            auto_backup: crate::backup::AutoBackup::default(),
            google_drive: crate::gdrive::DriveState::default(),
            last_backup: None,
            installations: Vec::new(),
            default_install: None,
            ai_agents: crate::aiagents::AiSettings::default(),
            lmb_dir: None,
            lmb_game_dir: None,
            lmb_source: None,
            adapted_recs: BTreeMap::new(),
            presentmon: false,
            screen: None,
        }
    }
}

impl LauncherState {
    /// Series falls back to "x" unless it is "x" or "s"; an unknown language becomes None.
    fn normalized(mut self) -> Self {
        if self.series != "x" && self.series != "s" {
            self.series = "x".into();
        }
        if self.lang.as_deref().and_then(i18n::supported).is_none() {
            self.lang = None;
        }
        self
    }

    /// The language for backend messages: the stored one, else `i18n::FALLBACK`.
    pub fn lang(&self) -> &str {
        self.lang.as_deref().unwrap_or(i18n::FALLBACK)
    }

    pub(crate) fn parse(text: &str) -> Self {
        serde_json::from_str::<LauncherState>(text).map(LauncherState::normalized).unwrap_or_default()
    }
}

/// The source stored for the larp folder `install`, if any.
pub fn source_for(state: &LauncherState, install: &Path) -> Option<Source> {
    state.sources.get(&crate::source::install_key(install)).cloned()
}

/// Stores `s` as the source of the larp folder `install`.
pub fn set_source(state: &mut LauncherState, install: &Path, s: Source) {
    state.sources.insert(crate::source::install_key(install), s);
}

/// The mod `id`'s install record for the larp folder `install`, if any.
pub fn mod_record(state: &LauncherState, install: &Path, id: &str) -> Option<ModRecord> {
    state.mods.get(&crate::source::install_key(install)).and_then(|m| m.get(id)).cloned()
}

/// Stores (Some) or forgets (None) the mod `id`'s install record for `install`.
pub fn set_mod_record(state: &mut LauncherState, install: &Path, id: &str, rec: Option<ModRecord>) {
    let key = crate::source::install_key(install);
    match rec {
        Some(r) => {
            state.mods.entry(key).or_default().insert(id.to_string(), r);
        }
        None => {
            if let Some(m) = state.mods.get_mut(&key) {
                m.remove(id);
                if m.is_empty() {
                    state.mods.remove(&key);
                }
            }
        }
    }
}

/// `%APPDATA%`; on Linux `$XDG_CONFIG_HOME` (`~/.config`).
pub(crate) fn appdata() -> Option<PathBuf> {
    #[cfg(target_os = "linux")]
    {
        crate::linux::config_home()
    }
    #[cfg(not(target_os = "linux"))]
    {
        std::env::var_os("APPDATA").filter(|v| !v.is_empty()).map(PathBuf::from)
    }
}

/// larp's data folder (saves, settings.ini) of the larp folder `install`: `<install>\data`; on
/// Linux larp's own place outside of it, which run.sh insists on (`linux::data_root`).
pub fn data_dir(install: &Path) -> PathBuf {
    #[cfg(target_os = "linux")]
    if crate::linux::run_script(install).is_file() {
        if let Some(d) = crate::linux::data_root() {
            return d.join("data");
        }
    }
    install.join("data")
}

/// larp's shader and pipeline cache of `install`: `<install>\cache`, on Linux outside of it like
/// `data_dir`.
pub fn larp_cache_dir(install: &Path) -> PathBuf {
    #[cfg(target_os = "linux")]
    if crate::linux::run_script(install).is_file() {
        if let Some(d) = crate::linux::cache_root() {
            return d;
        }
    }
    install.join(crate::cachebackup::CACHE_DIR)
}

/// The user's name, the computer's and the profile folder: what `aihelp::redact` takes out of
/// every text that may leave this PC. "" when unknown.
pub fn user_name() -> String {
    let var = |n: &str| std::env::var(n).unwrap_or_default();
    if cfg!(windows) {
        var("USERNAME")
    } else {
        [var("USER"), var("LOGNAME")].into_iter().find(|v| !v.is_empty()).unwrap_or_default()
    }
}

pub fn pc_name() -> String {
    #[cfg(target_os = "linux")]
    {
        crate::linux::host_name()
    }
    #[cfg(not(target_os = "linux"))]
    {
        std::env::var("COMPUTERNAME").unwrap_or_default()
    }
}

pub fn profile_dir() -> String {
    std::env::var(if cfg!(windows) { "USERPROFILE" } else { "HOME" }).unwrap_or_default()
}

/// `%APPDATA%\larp-launcher\launcher.json`, so the exe may sit in a folder it cannot write.
fn state_path() -> Option<PathBuf> {
    Some(state_path_in(&appdata()?))
}

/// `%APPDATA%\larp-launcher\cache\`, for the release-list cache.
pub fn cache_dir() -> Option<PathBuf> {
    Some(appdata()?.join(STATE_DIR).join("cache"))
}

fn state_path_in(appdata: &Path) -> PathBuf {
    appdata.join(STATE_DIR).join(STATE_FILE)
}

/// Where v1 kept the state: beside the exe.
fn exe_state_path() -> Option<PathBuf> {
    Some(std::env::current_exe().ok()?.parent()?.join(STATE_FILE))
}

/// Copies the state beside the exe (`old`) to `new` once: only while `new` does not exist.
/// The old file stays (the exe's folder may not be writable). True when it copied.
fn migrate_state(old: &Path, new: &Path) -> std::io::Result<bool> {
    if new.exists() || !old.is_file() {
        return Ok(false);
    }
    if let Some(dir) = new.parent() {
        std::fs::create_dir_all(dir)?;
    }
    std::fs::copy(old, new)?;
    Ok(true)
}

/// Loads `%APPDATA%\larp-launcher\launcher.json`, after taking over v1's file beside the exe
/// once; default on a missing or broken file.
pub fn load_state() -> LauncherState {
    let path = state_path();
    if let (Some(new), Some(old)) = (&path, exe_state_path()) {
        let _ = migrate_state(&old, new);
    }
    path.and_then(|p| std::fs::read_to_string(p).ok()).map(|t| LauncherState::parse(t.trim_start_matches('\u{feff}'))).unwrap_or_default()
}

/// Saves launcher.json atomically (`save_state_to`). The caller holds main's `STATE_LOCK` around
/// its load-modify-save.
pub fn save_state(state: &LauncherState) -> std::io::Result<()> {
    let path = state_path().ok_or_else(|| std::io::Error::new(std::io::ErrorKind::NotFound, i18n::tr(state.lang(), "err.state_path")))?;
    save_state_to(&path, state)
}

/// Writes `launcher.json.tmp`, flushes it and renames it over `path`: a full disk or a crash
/// leaves the old file whole, never an empty or half one.
fn save_state_to(path: &Path, state: &LauncherState) -> std::io::Result<()> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let json = serde_json::to_string_pretty(state).map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e))?;
    crate::durable::write_atomic(path, json.as_bytes())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn state_is_saved_atomically() {
        let d = std::env::temp_dir().join(format!("larp-launcher-atomic-state-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        let path = d.join("larp-launcher").join("launcher.json");
        let mut st = LauncherState { lang: Some("de".into()), ..Default::default() };
        save_state_to(&path, &st).unwrap();
        st.lang = Some("fr".into());
        save_state_to(&path, &st).unwrap();
        let back = LauncherState::parse(&std::fs::read_to_string(&path).unwrap());
        assert_eq!(back.lang.as_deref(), Some("fr"));
        assert!(!d.join("larp-launcher").join("launcher.json.tmp").exists());
        // a write that cannot finish keeps the old file whole
        let blocked = d.join("blocked.json");
        std::fs::create_dir_all(blocked.join("x")).unwrap();
        assert!(save_state_to(&blocked, &st).is_err());
        assert_eq!(LauncherState::parse(&std::fs::read_to_string(&path).unwrap()).lang.as_deref(), Some("fr"));
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn package_check_lists_each_part() {
        let d = std::env::temp_dir().join(format!("larp-launcher-pkg-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(d.join("bin").join("dlss")).unwrap();
        // a file where a folder belongs does not count
        std::fs::write(d.join("bin").join("fsr"), "").unwrap();
        let ok = |items: &[PackageItem]| items.iter().map(|i| (i.item.clone(), i.ok)).collect::<Vec<_>>();
        let shown = |n: &str| format!("bin{}{n}", std::path::MAIN_SEPARATOR);
        assert_eq!(
            ok(&package_check(&d)),
            [(shown("larp.exe"), false), (shown("shader-replace"), false), (shown("dlss"), true), (shown("fsr"), false),]
        );
        std::fs::write(d.join("bin").join("larp.exe"), "").unwrap();
        std::fs::create_dir_all(d.join("bin").join("shader-replace")).unwrap();
        std::fs::remove_file(d.join("bin").join("fsr")).unwrap();
        std::fs::create_dir_all(d.join("bin").join("fsr")).unwrap();
        assert!(package_check(&d).iter().all(|i| i.ok));
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn build_src_reads_line() {
        let script = "# comment\n$src = 'C:\\Users\\example\\source\\larp-daily'\n$x = 1\n";
        assert_eq!(build_src(script).as_deref(), Some(r"C:\Users\example\source\larp-daily"));
    }

    #[test]
    fn build_src_reads_crlf() {
        let script = "$src = 'C:\\a b'\r\nfoo\r\n";
        assert_eq!(build_src(script).as_deref(), Some(r"C:\a b"));
    }

    #[test]
    fn build_src_none() {
        assert_eq!(build_src("# $src mentioned in comment\n$x = 1\n"), None);
        assert_eq!(build_src(""), None);
    }

    #[test]
    fn state_defaults_to_series_x() {
        assert_eq!(LauncherState::default().series, "x");
        let s: LauncherState = serde_json::from_str("{}").unwrap();
        assert_eq!(s.series, "x");
        assert_eq!(s.larp_dir, None);
        assert_eq!(s.lang, None);
        assert_eq!(s.lang(), "en");
    }

    #[test]
    fn state_lang_kept_if_supported() {
        let s = LauncherState::parse(r#"{"series":"s","lang":"fr"}"#);
        assert_eq!(s.lang.as_deref(), Some("fr"));
        assert_eq!(s.lang(), "fr");
        let s = LauncherState::parse(r#"{"series":"s","lang":"klingon"}"#);
        assert_eq!(s.lang, None);
        assert_eq!(s.series, "s");
        // a launcher.json written before languages existed
        let s = LauncherState::parse(r#"{"larp_dir":null,"series":"x"}"#);
        assert_eq!(s.lang, None);
    }

    #[test]
    fn state_invalid_series_becomes_x() {
        let s = LauncherState {
            larp_dir: None,
            series: "q".into(),
            lang: None,
            sources: BTreeMap::new(),
            mods: BTreeMap::new(),
            ..Default::default()
        }
        .normalized();
        assert_eq!(s.series, "x");
        let s = LauncherState {
            larp_dir: None,
            series: "".into(),
            lang: None,
            sources: BTreeMap::new(),
            mods: BTreeMap::new(),
            ..Default::default()
        }
        .normalized();
        assert_eq!(s.series, "x");
        let s = LauncherState {
            larp_dir: None,
            series: "s".into(),
            lang: None,
            sources: BTreeMap::new(),
            mods: BTreeMap::new(),
            ..Default::default()
        }
        .normalized();
        assert_eq!(s.series, "s");
    }

    /// The automatic backup setting: left out while off, kept when set, and a broken entry
    /// costs only itself (off), not the rest of launcher.json.
    #[test]
    fn state_auto_backup() {
        let st = LauncherState { lang: Some("de".into()), ..Default::default() };
        assert!(!serde_json::to_string(&st).unwrap().contains("auto_backup"));
        let mut on = st.clone();
        on.auto_backup = crate::backup::AutoBackup { enabled: true, dir: Some(r"D:\OneDrive\larp".into()), ..Default::default() };
        let back = LauncherState::parse(&serde_json::to_string(&on).unwrap());
        assert_eq!(back.auto_backup, on.auto_backup);
        assert!(back.auto_backup.parts.settings && back.auto_backup.parts.saves, "both by default");
        let broken = LauncherState::parse(r#"{"lang":"fr","auto_backup":{"enabled":"yes"}}"#);
        assert_eq!(broken.lang.as_deref(), Some("fr"));
        assert_eq!(broken.auto_backup, crate::backup::AutoBackup::default());
    }

    #[test]
    fn state_roundtrip_json() {
        let st = LauncherState {
            larp_dir: Some(r"D:\x".into()),
            series: "s".into(),
            lang: Some("pt-BR".into()),
            sources: BTreeMap::new(),
            mods: BTreeMap::new(),
            ..Default::default()
        };
        let json = serde_json::to_string(&st).unwrap();
        let back: LauncherState = serde_json::from_str(&json).unwrap();
        assert_eq!(st, back);
    }

    #[test]
    fn state_migrates_from_exe_dir() {
        let root = std::env::temp_dir().join(format!("larp-launcher-state-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let exe_dir = root.join("exe");
        std::fs::create_dir_all(&exe_dir).unwrap();
        let old = exe_dir.join(STATE_FILE);
        let new = state_path_in(&root.join("appdata"));
        assert!(new.ends_with(Path::new("larp-launcher").join("launcher.json")));
        // nothing to take over
        assert!(!migrate_state(&old, &new).unwrap());
        assert!(!new.exists());
        let v1 = r#"{"larp_dir":"D:\\larp","series":"s","lang":"fr"}"#;
        std::fs::write(&old, v1).unwrap();
        assert!(migrate_state(&old, &new).unwrap());
        assert_eq!(std::fs::read_to_string(&new).unwrap(), v1);
        let st = LauncherState::parse(&std::fs::read_to_string(&new).unwrap());
        assert_eq!((st.lang(), st.larp_dir.as_deref()), ("fr", Some(r"D:\larp")));
        assert!(old.exists(), "the old file stays");
        // once only: a later change beside the exe does not overwrite the new state
        std::fs::write(&old, "{}").unwrap();
        assert!(!migrate_state(&old, &new).unwrap());
        assert_eq!(std::fs::read_to_string(&new).unwrap(), v1);
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn larp_dir_needs_larp_exe() {
        let d = std::env::temp_dir().join(format!("larp-launcher-isdir-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(d.join("bin")).unwrap();
        std::fs::write(d.join("bin").join("launch.ps1"), "").unwrap();
        assert!(!is_larp_dir(&d));
        std::fs::write(d.join("bin").join("larp.exe"), "").unwrap();
        assert!(is_larp_dir(&d));
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn bad_source_entry_keeps_the_rest_of_the_state() {
        let st = LauncherState::parse(
            r#"{"larp_dir":"D:\\larp","series":"s","lang":"fr","sources":{
                "d:\\bad":{"mode":"foo"},"d:\\good":{"mode":"branch","branch":"dev"},"d:\\worse":7}}"#,
        );
        assert_eq!((st.series.as_str(), st.lang(), st.larp_dir.as_deref()), ("s", "fr", Some(r"D:\larp")));
        assert_eq!(st.sources.len(), 1);
        assert_eq!(st.sources[r"d:\good"].branch, "dev");
        let st = LauncherState::parse(r#"{"series":"s","sources":[1,2]}"#);
        assert_eq!((st.series.as_str(), st.sources.len()), ("s", 0));
    }

    fn tmp_dir(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("larp-launcher-target-{}-{}", name, std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    fn make_larp(d: &Path) {
        std::fs::create_dir_all(d.join("bin")).unwrap();
        std::fs::write(d.join("bin").join("larp.exe"), b"").unwrap();
    }

    #[test]
    fn target_accepts_larp_missing_and_empty_folders() {
        let root = tmp_dir("ok");
        let sys = [root.join("Program Files")];
        let check = |p: &Path| check_target_with("de", p, &sys);
        // a larp folder
        let larp = root.join("CNF-Larp-v1.2.3");
        make_larp(&larp);
        assert_eq!(check(&larp), Ok(Target::Larp));
        // missing, its parent exists
        assert_eq!(check(&root.join("Larp")), Ok(Target::Fresh));
        assert!(!root.join("Larp").exists(), "nothing is created");
        // empty, or holding only the launcher's lock file and staging folder
        let empty = root.join("Empty");
        std::fs::create_dir_all(&empty).unwrap();
        assert_eq!(check(&empty), Ok(Target::Fresh));
        std::fs::write(empty.join(crate::joblock::LOCK_FILE), b"").unwrap();
        std::fs::create_dir_all(empty.join(crate::install::STAGING).join("bin")).unwrap();
        assert_eq!(check(&empty), Ok(Target::Fresh));
        assert!(is_fresh_dir(&empty) && is_fresh_dir(&root.join("Larp")));
        // a larp folder that lost larp.exe (quarantined): damaged, repaired in place
        let damaged = root.join("Damaged");
        make_larp(&damaged);
        std::fs::create_dir_all(damaged.join("bin").join("shader-replace")).unwrap();
        std::fs::remove_file(damaged.join("bin").join("larp.exe")).unwrap();
        assert!(is_damaged_larp_dir(&damaged) && !is_larp_dir(&damaged));
        assert_eq!(check(&damaged), Ok(Target::Damaged));
        // a BUILD.txt marks it too; a bare `bin` folder does not
        let built = root.join("Built");
        std::fs::create_dir_all(built.join("bin")).unwrap();
        assert!(!is_damaged_larp_dir(&built));
        std::fs::write(built.join("BUILD.txt"), b"LARP v1.2.3").unwrap();
        assert!(is_damaged_larp_dir(&built));
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn target_refuses_other_folders() {
        let root = tmp_dir("refuse");
        let pf = root.join("Program Files");
        std::fs::create_dir_all(&pf).unwrap();
        let sys = [pf.clone(), root.join("Windows")];
        let check = |p: &Path| check_target_with("de", p, &sys);
        let msg = |key: &str, p: &Path| Err(i18n::trf("de", key, &[("p", &p.display().to_string())]));
        // a folder with other files in it (Documents) never gets larp dumped into it
        let docs = root.join("Documents");
        std::fs::create_dir_all(&docs).unwrap();
        std::fs::write(docs.join("letter.txt"), b"keep").unwrap();
        assert_eq!(check(&docs), msg("err.target_not_empty", &docs));
        assert!(!is_fresh_dir(&docs));
        // a file
        assert_eq!(check(&docs.join("letter.txt")), msg("err.target_not_empty", &docs.join("letter.txt")));
        // the game folder, inside it, and inside the install root around its `game` folder
        let gta = root.join("Grand Theft Auto VI");
        let game = gta.join("game");
        std::fs::create_dir_all(&game).unwrap();
        std::fs::write(game.join(crate::launch::GAME_EXE), b"").unwrap();
        assert_eq!(check(&game), msg("err.target_game", &game));
        assert_eq!(check(&game.join("Larp")), msg("err.target_game", &game.join("Larp")));
        assert_eq!(check(&gta.join("Larp")), msg("err.target_game", &gta.join("Larp")));
        // Program Files and Windows, any case, also when the folder does not exist yet
        let inside = root.join("program files").join("Larp");
        assert_eq!(check(&inside), msg("err.target_system", &inside));
        let win = root.join("Windows").join("Larp");
        assert_eq!(check(&win), msg("err.target_system", &win));
        // a missing parent
        let deep = root.join("nope").join("Larp");
        assert_eq!(check(&deep), msg("err.dir_not_found", &root.join("nope")));
        // relative paths and `..`
        assert_eq!(check(Path::new("Larp")), msg("err.target_relative", Path::new("Larp")));
        let dotted = root.join("Documents").join("..").join("Larp");
        assert_eq!(check(&dotted), msg("err.target_relative", &dotted));
        // an empty junction: refused as a link, not as "other files"
        let empty = root.join("EmptyTarget");
        std::fs::create_dir_all(&empty).unwrap();
        let link = root.join("Linked");
        let made = std::process::Command::new("cmd")
            .args(["/C", "mklink", "/J", &link.display().to_string(), &empty.display().to_string()])
            .output()
            .is_ok_and(|o| o.status.success());
        if made {
            assert_eq!(check(&link), msg("err.target_link", &link));
            let _ = std::fs::remove_dir(&link);
        }
        // a larp folder is taken wherever it is
        make_larp(&pf.join("Larp"));
        assert_eq!(check(&pf.join("Larp")), Ok(Target::Larp));
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn real_program_files_is_refused() {
        // the real environment's folders, without writing anything there
        let Some(pf) = std::env::var_os("ProgramFiles").map(PathBuf::from) else { return };
        let p = pf.join(format!("larp-launcher-test-{}", std::process::id()));
        assert_eq!(check_target("en", &p), Err(i18n::trf("en", "err.target_system", &[("p", &p.display().to_string())])));
        assert!(!p.exists());
    }

    #[test]
    fn default_folder_is_the_old_larp_folder_else_larp() {
        let local = tmp_dir("default");
        // nothing there: the zip's root folder name
        assert_eq!(default_larp_dir_in(&local), local.join("Larp"));
        // an old folder that is no larp folder (moved away, left empty) does not count
        std::fs::create_dir_all(local.join(LARP_DIR_NAME)).unwrap();
        assert_eq!(default_larp_dir_in(&local), local.join("Larp"));
        // one that still holds something (larp.exe quarantined): kept, the user sees what is wrong
        std::fs::write(local.join(LARP_DIR_NAME).join("options.ini"), b"").unwrap();
        assert_eq!(default_larp_dir_in(&local), local.join(LARP_DIR_NAME));
        make_larp(&local.join(LARP_DIR_NAME));
        assert_eq!(default_larp_dir_in(&local), local.join(LARP_DIR_NAME));
        // the packaged-app redirect location first
        let packaged = local.join("Packages").join(STORE_PACKAGE).join("LocalCache").join("Local").join(LARP_DIR_NAME);
        make_larp(&packaged);
        assert_eq!(default_larp_dir_in(&local), packaged);
        let _ = std::fs::remove_dir_all(&local);
    }

    #[test]
    fn parse_state_broken_gives_default() {
        assert_eq!(LauncherState::parse("not json"), LauncherState::default());
        assert_eq!(LauncherState::parse(""), LauncherState::default());
    }
}
