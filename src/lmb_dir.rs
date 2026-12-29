//! How larp-more-better's folder is told from others, and the names in it. Apart from `lmb`, so that
//! `paths` and the setup tools can ask.

use serde::Deserialize;
use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

pub const OWNER: &str = "larp-more-better";
pub const REPO: &str = "larp-more-better";
/// Their launcher: the setup, the settings and `--play`.
pub const EXE: &str = "larp-launcher.exe";
pub const MANIFEST: &str = "release-manifest.json";
const FORMAT: &str = "moonshot-v1";
/// What an install replaces, until all of it is in place; `PLAN` in it says how to undo it.
pub(crate) const PREVIOUS: &str = ".launcher-update-previous";
pub(crate) const PLAN: &str = "plan.json";

#[derive(Deserialize)]
pub(crate) struct Manifest {
    package_format: String,
    pub(crate) version: String,
    #[serde(default)]
    pub(crate) files: BTreeMap<String, serde::de::IgnoredAny>,
}

pub(crate) fn parse_manifest(text: &str) -> Option<Manifest> {
    serde_json::from_str::<Manifest>(text).ok().filter(|m| m.package_format == FORMAT)
}

pub(crate) fn manifest_of(dir: &Path) -> Option<Manifest> {
    parse_manifest(&fs::read_to_string(dir.join(MANIFEST)).ok()?)
}

/// Whether `dir` is larp-more-better's folder, also with files missing or an install of ours
/// that did not finish. Such a folder is never a larp folder (`paths`).
pub fn is_lmb_dir(dir: &Path) -> bool {
    manifest_of(dir).is_some() || dir.join(PREVIOUS).join(PLAN).is_file()
}

/// The version of a build on top of release `base`. Upstream's launcher and `lmb::newer` offer
/// the next release over it, but not `base` itself: a suffix after `+` ranks above none there.
pub fn version(base: &str, short: &str) -> String {
    format!("{base}{MARK}{short}")
}
const MARK: &str = "+git.";

/// Whether `version` is one of ours.
#[cfg(target_os = "linux")]
pub fn is_build(version: &str) -> bool {
    version.contains(MARK)
}
