//! What launcher.json holds of each feature (`paths::LauncherState` puts it together). Only the data
//! is here, so that the state can be read without the features; what they do with it is in their
//! modules, which give the types out under their own name too (`backup::Parts`).

use crate::repo::Forge;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Store {
    Settings,
    Menu,
    Controls,
    Launcher,
}

impl Store {
    /// The file's name, for messages.
    pub fn file_name(self) -> &'static str {
        match self {
            Store::Settings => "settings.ini",
            Store::Menu => "menu_style.ini",
            Store::Controls => "controls.ini",
            Store::Launcher => "launcher-options.ini",
        }
    }
}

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

/// Where an own mod's files go.
#[derive(Serialize, Deserialize, Debug, Clone, Copy, PartialEq, Eq, Default)]
#[serde(rename_all = "snake_case")]
pub enum ModKind {
    /// Files in `<larp>\mods\`: `.dll`/`.asi` and, from a zip's `mods/` folder, its data (names
    /// relative to it, with `/`). Entries without a kind are this one.
    #[default]
    Mods,
    /// A VISE plugin: the content of the zip's `plugins/` folder in `<larp>\bin\plugins\` (names
    /// relative to it, with `/`). VISE loads it, so "Ohne Mods starten" does not reach it.
    VisePlugin,
}

/// An own mod in one larp folder (launcher.json `custom_mods`).
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Eq)]
pub struct CustomMod {
    /// The project as `modhost` writes it: `owner/repo` on github.com, else with its host in
    /// front, `gitlab.com/group/project`; spelled as in the user's address.
    pub repo: String,
    /// The chosen asset's name with each version number as `*` (`asset_pattern`): the update
    /// check takes the asset of a newer release that fits it.
    pub asset: String,
    /// The installed release; None while nothing is installed (after Delete).
    #[serde(default)]
    pub tag: Option<String>,
    /// The files written into `mods\` (or `bin\plugins\`, see `kind`).
    #[serde(default)]
    pub files: Vec<ModFile>,
    #[serde(default)]
    pub kind: ModKind,
    /// What the project's site runs (`modhost::detect`); None for GitHub.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub forge: Option<Forge>,
}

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

/// One place in the stored order: the mod (`owner`: `mod:<id>` or `custom:<repo>`) and the file
/// name without the order prefix (`base`).
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Eq)]
pub struct OrderEntry {
    pub owner: String,
    pub base: String,
}

/// Which parts a backup holds, or an export or import takes.
#[derive(Serialize, Deserialize, Debug, Clone, Copy, PartialEq, Eq, Default)]
#[serde(default)]
pub struct Parts {
    pub settings: bool,
    pub saves: bool,
}

/// The automatic backup's settings, in launcher.json.
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Eq)]
#[serde(default)]
pub struct AutoBackup {
    pub enabled: bool,
    /// The folder the backups go to (e.g. inside OneDrive); None until chosen.
    pub dir: Option<String>,
    pub parts: Parts,
}

impl Default for AutoBackup {
    fn default() -> Self {
        AutoBackup { enabled: false, dir: None, parts: Parts { settings: true, saves: true } }
    }
}

/// The newest backup the launcher made that worked (a zip export, the automatic folder backup or
/// one into Google Drive), in launcher.json: the Start page's backup status and the Backup
/// page's menu dot read it. Pre-import backups do not count.
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Eq, Default)]
#[serde(default)]
pub struct LastBackup {
    /// Unix seconds.
    pub at: u64,
    /// "file", "folder" or "drive" (`LastBackup::KINDS`).
    pub kind: String,
}

pub const DEFAULT_KEEP: u32 = 10;

pub const DEFAULT_CACHE_LIMIT_MB: u64 = 2048;

/// What launcher.json keeps of the Drive backup (never a token).
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Eq)]
#[serde(default)]
pub struct DriveState {
    /// The connected account, for display.
    pub email: Option<String>,
    /// Our backup folder in that Drive.
    pub folder_id: Option<String>,
    /// Back up to Drive after every run too.
    pub auto: bool,
    /// The parts that backup takes (the card's ticks).
    pub parts: Parts,
    /// How many backups without a label stay in Drive ("Behalten"); 0: all.
    pub keep: u32,
    /// The largest cache backup offered for Drive, in MiB (`cache_limit_or_default`).
    pub cache_limit_mb: u64,
}

impl Default for DriveState {
    fn default() -> Self {
        DriveState {
            email: None,
            folder_id: None,
            auto: false,
            parts: Parts { settings: true, saves: true },
            keep: DEFAULT_KEEP,
            cache_limit_mb: DEFAULT_CACHE_LIMIT_MB,
        }
    }
}

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Default)]
#[serde(default)]
pub struct Installation {
    /// Stable id (`inst-<n>`), never reused within one list.
    pub id: String,
    pub name: String,
    /// The larp folder.
    pub dir: String,
    /// Local time it was added, `YYYY-MM-DD HH:MM`.
    pub created: String,
    /// Local time larp was last started from it (or it was switched to).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub last_used: Option<String>,
    /// The larp folder whose settings and saves this one takes over once its first install has
    /// finished (`copy_data`); cleared then.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub copy_from: Option<String>,
    /// The larp folder whose shader and pipeline cache this one takes over once its first
    /// install has finished (`cachebackup::copy_cache`, if the larp versions share the cache);
    /// cleared then.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cache_from: Option<String>,
}

/// The list entries that parse; a broken entry costs only itself.
pub fn lenient_list<'de, D>(d: D) -> Result<Vec<Installation>, D::Error>
where
    D: serde::Deserializer<'de>,
{
    use serde::Deserialize as _;
    let raw = serde_json::Value::deserialize(d)?;
    let serde_json::Value::Array(items) = raw else { return Ok(Vec::new()) };
    Ok(items
        .into_iter()
        .filter_map(|v| serde_json::from_value::<Installation>(v).ok())
        .filter(|i| !i.id.is_empty() && !i.dir.trim().is_empty())
        .collect())
}

/// launcher.json `ai_agents`: which assistants the user switched on and the default one.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct AiSettings {
    /// Ids of `AGENTS` switched on ("verwenden").
    pub enabled: Vec<String>,
    /// The id used by default; one of `enabled`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub default: Option<String>,
    /// The user's own instructions (Markdown), appended to every run's instructions
    /// (`aifix::instructions_md`, capped at `aifix::USER_MAX_CHARS`).
    #[serde(skip_serializing_if = "String::is_empty")]
    pub user_instructions: String,
}

impl AiSettings {
    pub fn is_default(&self) -> bool {
        *self == AiSettings::default()
    }
}

/// Where an adapted recommendation comes from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum AdaptedSource {
    Log,
    Ai,
}

/// What an adapted recommendation was learned on; a change of either drops it.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Basis {
    /// The main GPU's driver version ("32.0.15.6614 (NVIDIA 566.14)"); empty when unknown.
    pub driver: String,
    /// The larp build (`source::build_label`); empty when unknown.
    pub larp: String,
}

/// One adapted recommendation (the map's key is the setting's key).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Adapted {
    pub store: Store,
    #[serde(default)]
    pub section: String,
    pub value: String,
    pub source: AdaptedSource,
    /// The AI assistant's name (source `ai`).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub agent: String,
    /// The perf finding's id (source `log`; the UI shows its title).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub finding: String,
    /// Why, in the user's words of the time (the AI's `why`); empty for log findings.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub reason: String,
    /// The day it was learned, "YYYY-MM-DD".
    pub date: String,
    #[serde(default)]
    pub basis: Basis,
}

/// key → adapted recommendation, of one installation.
pub type AdaptedMap = BTreeMap<String, Adapted>;
