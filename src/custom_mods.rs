//! Own mods from GitHub and other Git sites (the Mods page's "Eigenen Mod hinzufügen") and the mod update check.
//!
//! The user names a project (`modhost::parse_input`: an address, or `owner/repo` on GitHub); the
//! launcher reads its releases (the same release code and cache as the curated mods) and offers
//! the newest release's `.dll`, `.asi` and `.zip` assets. A zip installs every `.dll`/`.asi` at
//! its top level. Otherwise the folder that holds the mod counts, at the top or below one common
//! top folder: the whole content of `mods/`, subfolders included, goes to
//! `<larp>\mods\`, and a common top folder with the `.dll`/`.asi` directly in it counts as the top
//! level. A `plugins/` folder holding an `.asi` is a VISE plugin: that folder's content goes to
//! `<larp>\bin\plugins\` (VISE must be there; its own files are never written, user-changed files
//! of the plugin stay). Every other file goes to `<larp>\mods\<name>` under the rules of the curated mods
//! (mods.rs; a changed data or settings file stays, as with a VISE plugin): a file the launcher did not write is never overwritten, what it wrote is recorded
//! (name + sha256, in launcher.json as a `CustomMod`), Delete removes only recorded unchanged
//! files. A checksum comes from the asset's `digest` (GitHub's, or one
//! the release notes state, `modhost::notes_sums`) and/or the release's SHA256SUMS(.txt);
//! with neither, the backend refuses unless the user ticked "Ich vertraue diesem Mod".
//!
//! `check_updates` compares every installed mod (curated, own, bundle) with its repo's newest
//! fitting release: one request per repo, an error per row. Nothing here needs the network.

use crate::i18n::{tr, trf};
use crate::modhost::Forge;
use crate::mods::{self, is_plain_file, parse_sums, plain_name, sha256_file, sha256_hex, write_err, ModFile, MODS_DIR};
use crate::releases::{same_tag, Asset};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};

/// The checksum lists a release may carry (compared case-insensitively).
const SUMS_NAMES: [&str; 2] = ["SHA256SUMS.txt", "SHA256SUMS"];

/// At most this many names of a zip's contents in `err.mod_custom_zip_empty`.
const LISTED_MAX: usize = 12;

/// The most all files taken from one zip may hold together.
const MAX_TOTAL: u64 = 512 * 1024 * 1024;

/// The folder VISE loads plugins from, under `bin\`.
pub const PLUGINS_DIR: &str = "plugins";

/// Where a switched-off VISE plugin's `.asi` waits under `plugins\` (VISE ignores it; VISE's
/// `tools/vise-manage.py` uses the same folder).
const DISABLED_DIR: &str = ".disabled";

/// The plugins of VISE's bundle: never written by an own plugin, also with VISE installed by hand.
const VISE_BUNDLED: [&str; 5] = ["hello.asi", "vise-luau.asi", "vise-menu.asi", "vise-mnk.asi", "vise-vfs.asi"];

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

impl CustomMod {
    pub fn id(&self) -> String {
        custom_id(&self.repo)
    }
}

/// The id of an own mod in the UI and the update check: `custom:<project, lowercase>`.
pub fn custom_id(repo: &str) -> String {
    format!("custom:{}", repo.to_ascii_lowercase())
}

/// The page of the project `repo`.
pub fn repo_url(repo: &str) -> String {
    crate::modhost::Repo::from_key(repo).url()
}

/// The name of the curated mod (catalog or bundle) that lives in `repo`, if any: it cannot be
/// added again as an own mod.
pub fn curated_conflict(repo: &str) -> Option<&'static str> {
    mods::CATALOG
        .iter()
        .find(|m| std::iter::once(&m.repo).chain(m.former_repos).any(|r| r.eq_ignore_ascii_case(repo)))
        .map(|m| m.name)
        .or_else(|| crate::bundle::VISE_REPO.eq_ignore_ascii_case(repo).then_some(crate::bundle::VISE_NAME))
}

// ---------------------------------------------------------------- releases

/// A release of an own mod with its mod assets.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CustomRelease {
    pub tag: String,
    pub published: String,
    /// The `.dll`, `.asi` and `.zip` assets under a plain file name, in the API's order.
    pub assets: Vec<Asset>,
    /// The checksum list, when the release has one.
    pub sums: Option<Asset>,
}

/// Whether `name` is a mod asset: a plain file name ending in `.dll`, `.asi` or `.zip`.
pub fn is_mod_asset(name: &str) -> bool {
    let lower = name.to_ascii_lowercase();
    plain_name(name) && [".dll", ".asi", ".zip"].iter().any(|e| lower.ends_with(e))
}

/// The releases from the API's list `json`, newest first (by publication), at most
/// `mods::MAX_RELEASES`: not drafts, not pre-releases. Broken JSON gives an empty list.
pub fn parse_releases(json: &str) -> Vec<CustomRelease> {
    let raw: Vec<mods::RawRelease> = serde_json::from_str(json.trim_start_matches('\u{feff}')).unwrap_or_default();
    let mut out: Vec<CustomRelease> = raw
        .iter()
        .filter(|r| !r.draft && !r.prerelease)
        .map(|r| CustomRelease {
            tag: r.tag_name.clone(),
            published: r.published_at.clone().unwrap_or_default(),
            assets: r.assets.iter().filter(|a| is_mod_asset(&a.name)).map(mods::to_asset).collect(),
            sums: r.assets.iter().find(|a| SUMS_NAMES.iter().any(|s| a.name.eq_ignore_ascii_case(s))).map(mods::to_asset),
        })
        .collect();
    out.sort_by(|a, b| b.published.cmp(&a.published));
    out.truncate(mods::MAX_RELEASES);
    out
}

/// The newest release of `repo` from `json`, with at least one mod asset. Err
/// `err.mod_custom_no_release` without a release, `err.mod_custom_no_asset` when the newest has
/// no `.dll`, `.asi` or `.zip`.
pub fn newest(lang: &str, repo: &str, json: &str) -> Result<CustomRelease, String> {
    let r = parse_releases(json).into_iter().next().ok_or_else(|| trf(lang, "err.mod_custom_no_release", &[("repo", repo)]))?;
    if r.assets.is_empty() {
        return Err(trf(lang, "err.mod_custom_no_asset", &[("repo", repo), ("tag", &r.tag)]));
    }
    Ok(r)
}

/// `name` with each version number (`1`, `1.2`, `10.0.3`) as `*`: `cool-mod-1.1.zip` gives
/// `cool-mod-*.zip`.
pub fn asset_pattern(name: &str) -> String {
    let chars: Vec<char> = name.chars().collect();
    let mut out = String::new();
    let mut i = 0;
    while i < chars.len() {
        if chars[i].is_ascii_digit() {
            // digits, and dots between digits
            let mut j = i;
            while j < chars.len() && (chars[j].is_ascii_digit() || (chars[j] == '.' && chars.get(j + 1).is_some_and(char::is_ascii_digit)))
            {
                j += 1;
            }
            out.push('*');
            i = j;
        } else {
            out.push(chars[i]);
            i += 1;
        }
    }
    out
}

/// The pattern for the asset `name` of release `tag`: only a number that is the tag's version
/// (`v1.2` → `1.2`) becomes `*`, so `mod-x64-1.2.dll` gives `mod-x64-*.dll` and its x86 sibling
/// does not fit it. A name without the tag's version falls back to `asset_pattern`.
pub fn asset_pattern_for(name: &str, tag: &str) -> String {
    let version = tag.trim().trim_start_matches(|c: char| !c.is_ascii_digit());
    let version: String = version.chars().take_while(|c| c.is_ascii_digit() || *c == '.').collect();
    let version = version.trim_end_matches('.');
    if version.is_empty() || !name.contains(version) {
        return asset_pattern(name);
    }
    // the last occurrence that stands alone (no digit or dot-digit around it)
    let bytes = name.as_bytes();
    let alone = |at: usize| {
        let end = at + version.len();
        let before_ok =
            at == 0 || !(bytes[at - 1].is_ascii_digit() || (bytes[at - 1] == b'.' && at >= 2 && bytes[at - 2].is_ascii_digit()));
        let after_ok = end >= bytes.len()
            || !(bytes[end].is_ascii_digit() || (bytes[end] == b'.' && bytes.get(end + 1).is_some_and(u8::is_ascii_digit)));
        before_ok && after_ok
    };
    match name.match_indices(version).map(|(i, _)| i).filter(|&i| alone(i)).last() {
        Some(i) => format!("{}*{}", &name[..i], &name[i + version.len()..]),
        None => asset_pattern(name),
    }
}

/// Whether `name` fits `pattern` (case-insensitive): a `*` stands for a version number (digits,
/// and dots between digits).
pub fn pattern_matches(pattern: &str, name: &str) -> bool {
    /// Every end of a version number at the start of `n`.
    fn version_ends(n: &[char]) -> Vec<usize> {
        let mut ends = Vec::new();
        let mut j = 0;
        while j < n.len() && n[j].is_ascii_digit() {
            j += 1;
            if j == n.len() || !n[j].is_ascii_digit() {
                ends.push(j);
                if j + 1 < n.len() && n[j] == '.' && n[j + 1].is_ascii_digit() {
                    j += 1;
                }
            }
        }
        ends
    }
    fn go(p: &[char], n: &[char]) -> bool {
        match p.first() {
            None => n.is_empty(),
            Some('*') => version_ends(n).into_iter().any(|e| go(&p[1..], &n[e..])),
            Some(c) => n.first().is_some_and(|d| d.eq_ignore_ascii_case(c)) && go(&p[1..], &n[1..]),
        }
    }
    let p: Vec<char> = pattern.chars().collect();
    let n: Vec<char> = name.chars().collect();
    go(&p, &n)
}

/// The newest release in `releases` (newest first) with exactly one asset that fits `pattern`.
/// An empty pattern (an entry added from a release with several assets, none picked yet) fits
/// every asset, so only a release with a single one is taken.
pub fn latest_matching<'a>(releases: &'a [CustomRelease], pattern: &str) -> Option<(&'a CustomRelease, &'a Asset)> {
    releases.iter().find_map(|r| {
        let hits: Vec<&Asset> = r.assets.iter().filter(|a| pattern.is_empty() || pattern_matches(pattern, &a.name)).collect();
        match hits.as_slice() {
            [one] => Some((r, *one)),
            _ => None,
        }
    })
}

// ---------------------------------------------------------------- checks

/// Err `err.mod_custom_untrusted` when the asset `name` cannot be checked (`checked`: it has a
/// digest or the release has a checksum list) and the user did not tick "Ich vertraue
/// diesem Mod" (`trust`).
pub fn need_trust(lang: &str, name: &str, checked: bool, trust: bool) -> Result<(), String> {
    if checked || trust {
        Ok(())
    } else {
        Err(trf(lang, "err.mod_custom_untrusted", &[("name", name)]))
    }
}

/// What a downloaded asset installs.
#[derive(Debug, PartialEq, Eq)]
pub struct Download {
    pub kind: ModKind,
    /// (name relative to the target folder, bytes).
    pub files: Vec<(String, Vec<u8>)>,
    /// The zip's files outside the mod's folder (or no `.dll`/`.asi` at the top): not installed.
    pub skipped: Vec<String>,
}

/// `name` without the folder prefix `root` (compared case-insensitively).
fn strip_ci<'a>(name: &'a str, root: &str) -> Option<&'a str> {
    let head = name.get(..root.len())?;
    head.eq_ignore_ascii_case(root).then(|| &name[root.len()..])
}

/// The folder of a VISE plugin among a zip's file `names`: `plugins/` at the top, or below
/// exactly one common top folder (`<top>/plugins/`), spelled as in the zip, when it holds an
/// `.asi` directly. None otherwise.
pub fn vise_plugin_root(names: &[&str]) -> Option<String> {
    folder_root(names, PLUGINS_DIR, &|f| f.to_ascii_lowercase().ends_with(".asi"))
}

/// The `mods/` folder of a zip that is laid out like the larp folder, found as `vise_plugin_root`
/// finds `plugins/`, when it holds a `.dll` or `.asi` directly.
pub fn mods_root(names: &[&str]) -> Option<String> {
    folder_root(names, MODS_DIR, &is_program)
}

/// The one folder every file of a zip is in (`<top>/`), when a `.dll` or `.asi` is directly in it
/// and its name does not say that the files belong elsewhere (`bin/`, `plugins/`).
fn wrapper_root(names: &[&str]) -> Option<String> {
    let top = names.first()?.split_once('/')?.0;
    if [crate::bundle::BIN, PLUGINS_DIR].iter().any(|d| top.eq_ignore_ascii_case(d)) {
        return None;
    }
    let root = format!("{top}/");
    let rest: Option<Vec<&str>> = names.iter().map(|n| strip_ci(n, &root)).collect();
    rest?.iter().any(|r| !r.contains('/') && is_program(r)).then_some(root)
}

/// Whether larp (or a plugin host) loads `name`: a `.dll` or `.asi`.
fn is_program(name: &str) -> bool {
    let lower = name.to_ascii_lowercase();
    lower.ends_with(".dll") || lower.ends_with(".asi")
}

/// The folder `folder` among a zip's file `names`, at the top or below exactly one common top
/// folder, spelled as in the zip, when it directly holds a file that `is_mod` takes.
fn folder_root(names: &[&str], folder: &str, is_mod: &dyn Fn(&str) -> bool) -> Option<String> {
    let holds_mod = |root: &String| names.iter().any(|n| strip_ci(n, root).is_some_and(|r| !r.contains('/') && is_mod(r)));
    let root_below = |prefix: &str| {
        names.iter().find_map(|n| {
            let (dir, _) = strip_ci(n, prefix)?.split_once('/')?;
            dir.eq_ignore_ascii_case(folder).then(|| format!("{}{dir}/", &n[..prefix.len()]))
        })
    };
    if let Some(root) = root_below("").filter(holds_mod) {
        return Some(root);
    }
    let first = names.first()?.split_once('/')?.0;
    let one_top = names.iter().all(|n| n.split_once('/').is_some_and(|(t, _)| t.eq_ignore_ascii_case(first)));
    if one_top {
        return root_below(&format!("{first}/")).filter(holds_mod);
    }
    None
}

/// Up to `LISTED_MAX` names, sorted, as shown, `…` for the rest.
fn listed_names(names: &[&str]) -> String {
    let mut shown: Vec<&str> = names.iter().copied().take(LISTED_MAX).collect();
    shown.sort_by_key(|n| n.to_ascii_lowercase());
    let mut out = shown.iter().map(|n| mods::display_name(n)).collect::<Vec<_>>().join(", ");
    if names.len() > LISTED_MAX {
        out.push_str(", …");
    }
    out
}

/// The files of a zip that are not installed, for the log (`msg.mod_vise_plugin_skipped`).
pub fn skipped_line(lang: &str, skipped: &[String]) -> String {
    let names: Vec<&str> = skipped.iter().map(String::as_str).collect();
    trf(lang, "msg.mod_vise_plugin_skipped", &[("files", &listed_names(&names))])
}

/// The files to install from the downloaded asset at `path` (named `asset_name` in the release):
/// a `.dll`/`.asi` asset is the mod itself; a zip gives every `.dll`/`.asi` at its top level, or,
/// without one, the content of a VISE plugin's `plugins/` folder (`vise_plugin_root`) or of its
/// `mods/` folder (`mods_root`), subfolders included, or the `.dll`/`.asi` directly in its one top
/// folder (`wrapper_root`); everything else is skipped. Err `err.mod_custom_zip_empty`, naming what is inside,
/// when it is neither; `err.zip_unsafe` for a traversal or link entry, `err.mod_too_big` past the
/// size caps. `sums`: the release's checksum list, which must list the asset with its sha256 and
/// may list the files inside.
pub fn files_from_download(lang: &str, path: &Path, asset_name: &str, sums: Option<&str>) -> Result<Download, String> {
    let read_err = |e: &dyn std::fmt::Display| trf(lang, "err.download", &[("e", &e.to_string())]);
    let listed = sums.map(parse_sums);
    if let Some(list) = &listed {
        let got = sha256_file(path).map_err(|e| read_err(&e))?;
        if list.get(&asset_name.to_ascii_lowercase()) != Some(&got) {
            return Err(trf(lang, "err.mod_sums", &[("name", asset_name)]));
        }
    }
    if !asset_name.to_ascii_lowercase().ends_with(".zip") {
        if fs::metadata(path).map_err(|e| read_err(&e))?.len() > mods::MAX_DLL_BYTES {
            return Err(trf(lang, "err.mod_too_big", &[("dll", asset_name)]));
        }
        let bytes = fs::read(path).map_err(|e| read_err(&e))?;
        return Ok(Download { kind: ModKind::Mods, files: vec![(asset_name.to_string(), bytes)], skipped: Vec::new() });
    }
    let invalid = |e: &dyn std::fmt::Display| trf(lang, "err.zip_invalid", &[("e", &e.to_string())]);
    let f = fs::File::open(path).map_err(|e| invalid(&e))?;
    let mut archive = zip::ZipArchive::new(std::io::BufReader::new(f)).map_err(|e| invalid(&e))?;
    let entries = crate::install::checked_files(lang, &mut archive)?;
    // (index, name in the zip, name in the target folder, size)
    let top: Vec<(usize, String, String, u64)> =
        entries.iter().filter(|(_, n, _)| !n.contains('/') && is_program(n)).map(|(i, n, s)| (*i, n.clone(), n.clone(), *s)).collect();
    let names: Vec<&str> = entries.iter().map(|(_, n, _)| n.as_str()).collect();
    // every file below `root` that `takes` takes, by its name without `root`
    let below = |root: &str, takes: &dyn Fn(&str) -> bool| -> Vec<(usize, String, String, u64)> {
        let inside = |n: &str| strip_ci(n, root).filter(|r| !r.is_empty() && takes(r)).map(str::to_string);
        entries.iter().filter_map(|(i, n, s)| Some((*i, n.clone(), inside(n)?, *s))).collect()
    };
    let (kind, chosen) = if !top.is_empty() {
        (ModKind::Mods, top)
    } else if let Some(root) = vise_plugin_root(&names) {
        (ModKind::VisePlugin, below(&root, &|_| true))
    } else if let Some(root) = mods_root(&names) {
        (ModKind::Mods, below(&root, &|_| true))
    } else if let Some(root) = wrapper_root(&names) {
        (ModKind::Mods, below(&root, &|r| !r.contains('/') && is_program(r)))
    } else {
        return Err(trf(lang, "err.mod_custom_zip_empty", &[("files", &listed_names(&names))]));
    };
    let skipped = entries.iter().filter(|(i, ..)| !chosen.iter().any(|(c, ..)| c == i)).map(|(_, n, _)| n.clone()).collect();
    let mut out: Vec<(String, Vec<u8>)> = Vec::new();
    let mut total: u64 = 0;
    for (index, zip_name, name, size) in &chosen {
        total = total.saturating_add(*size);
        if total > MAX_TOTAL {
            return Err(trf(lang, "err.mod_too_big", &[("dll", zip_name)]));
        }
        if !name_ok(kind, name) || out.iter().any(|(n, _)| n.eq_ignore_ascii_case(name)) {
            return Err(trf(lang, "err.zip_unsafe", &[("name", zip_name)]));
        }
        if *size > mods::MAX_DLL_BYTES {
            return Err(trf(lang, "err.mod_too_big", &[("dll", zip_name)]));
        }
        let entry = archive.by_index(*index).map_err(|e| invalid(&e))?;
        let mut bytes = Vec::with_capacity(*size as usize);
        entry.take(mods::MAX_DLL_BYTES + 1).read_to_end(&mut bytes).map_err(|e| invalid(&e))?;
        if bytes.len() as u64 != *size {
            return Err(invalid(&"size mismatch"));
        }
        let want = listed.as_ref().and_then(|l| l.get(&zip_name.to_ascii_lowercase()).or_else(|| l.get(&name.to_ascii_lowercase())));
        if let Some(want) = want {
            if &sha256_hex(&bytes) != want {
                return Err(trf(lang, "err.mod_sums", &[("name", zip_name)]));
            }
        }
        out.push((name.clone(), bytes));
    }
    Ok(Download { kind, files: out, skipped })
}

// ---------------------------------------------------------------- install, delete, state

/// `name` in `mods\` as the user reads it.
pub fn shown(name: &str) -> String {
    format!("{MODS_DIR}\\{}", name.replace('/', "\\"))
}

/// `name` (relative to the target folder of `kind`) as the user reads it: `mods\cool.dll`,
/// `bin\plugins\modmee_core\modmee_core.dll`.
pub fn shown_in(kind: ModKind, name: &str) -> String {
    match kind {
        ModKind::Mods => shown(name),
        ModKind::VisePlugin => format!("{}\\{PLUGINS_DIR}\\{}", crate::bundle::BIN, name.replace('/', "\\")),
    }
}

/// The folder the files of `kind` go into.
fn target_dir(install: &Path, kind: ModKind) -> PathBuf {
    match kind {
        ModKind::Mods => install.join(MODS_DIR),
        ModKind::VisePlugin => install.join(crate::bundle::BIN).join(PLUGINS_DIR),
    }
}

/// Whether a recorded or zipped `name` may be written: a safe relative path that does not end in
/// `.new` (the staging name) and, in `plugins\`, is not under `.disabled\`.
fn name_ok(kind: ModKind, name: &str) -> bool {
    crate::install::safe_rel(name)
        && !name.to_ascii_lowercase().ends_with(".new")
        && !(kind == ModKind::VisePlugin && name.split('/').next().is_some_and(|t| t.eq_ignore_ascii_case(DISABLED_DIR)))
}

/// Whether the user's changes to the file `name` stay on an update, also on a repair: every file
/// of a VISE plugin, and in `mods\` what is not a program (settings and data).
fn keeps_changes(kind: ModKind, name: &str) -> bool {
    kind == ModKind::VisePlugin || !is_program(name)
}

/// Whether the mod's files keep their names in the load order: a mod with data of its own may
/// find it by the name of its `.dll` or `.asi`.
pub fn has_data(rec: &CustomMod) -> bool {
    rec.files.iter().any(|f| !plain_name(&f.name) || !is_program(&f.name))
}

fn join_rel(base: &Path, rel: &str) -> PathBuf {
    rel.split('/').fold(base.to_path_buf(), |p, part| p.join(part))
}

/// A VISE plugin's switchable file: an `.asi` directly in `plugins\`.
fn switchable(kind: ModKind, name: &str) -> bool {
    kind == ModKind::VisePlugin && !name.contains('/') && name.to_ascii_lowercase().ends_with(".asi")
}

fn plain_dir(p: &Path) -> bool {
    fs::symlink_metadata(p).is_ok_and(|m| m.file_type().is_dir())
}

/// Where the recorded file `name` is now: a switched-off plugin's `.asi` is in `.disabled\`.
fn current_path(dir: &Path, kind: ModKind, name: &str) -> PathBuf {
    let p = join_rel(dir, name);
    if switchable(kind, name)
        && !is_plain_file(&p)
        && plain_dir(&dir.join(DISABLED_DIR))
        && is_plain_file(&dir.join(DISABLED_DIR).join(name))
    {
        return dir.join(DISABLED_DIR).join(name);
    }
    p
}

/// `mods\` as a plain folder (created when missing and `create`); Err `err.mod_dir` for a link
/// or a file.
fn mods_dir(lang: &str, install: &Path, create: bool) -> Result<Option<PathBuf>, String> {
    let dir = install.join(MODS_DIR);
    match fs::symlink_metadata(&dir) {
        Ok(m) if m.file_type().is_dir() => Ok(Some(dir)),
        Ok(_) => Err(trf(lang, "err.mod_dir", &[("p", &dir.display().to_string())])),
        Err(_) if create => {
            fs::create_dir(&dir).map_err(|e| write_err(lang, &dir, &e))?;
            Ok(Some(dir))
        }
        Err(_) => Ok(None),
    }
}

/// `bin\plugins\` for a VISE plugin (it may be missing): Err `err.mod_vise_plugin_no_vise`
/// without `bin\vise_core.dll` (VISE installed by the launcher or by hand), `err.mod_dir` when
/// `bin` or `plugins` is a link or a file.
fn plugins_dir(lang: &str, install: &Path) -> Result<PathBuf, String> {
    let bin = install.join(crate::bundle::BIN);
    if !is_plain_file(&bin.join(crate::bundle::CORE)) {
        return Err(tr(lang, "err.mod_vise_plugin_no_vise").to_string());
    }
    let dir = bin.join(PLUGINS_DIR);
    for p in [&bin, &dir] {
        match fs::symlink_metadata(p) {
            Ok(m) if m.file_type().is_dir() => {}
            Err(_) if p == &dir => {}
            _ => return Err(trf(lang, "err.mod_dir", &[("p", &p.display().to_string())])),
        }
    }
    Ok(dir)
}

/// Err `err.mod_dir` when a folder between `dir` and the file `rel` is a link or a file.
fn check_parents(lang: &str, dir: &Path, rel: &str) -> Result<(), String> {
    let mut p = dir.to_path_buf();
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

/// Creates the missing folders above `file` below `stop` (which must exist or be created too,
/// when it is below `top`), remembering each in `made`.
fn make_parents(top: &Path, file: &Path, made: &mut Vec<PathBuf>) -> std::io::Result<()> {
    let mut missing = Vec::new();
    let mut d = file.parent().map(Path::to_path_buf);
    while let Some(dir) = d.filter(|d| d.starts_with(top) && d != top && fs::symlink_metadata(d).is_err()) {
        missing.push(dir.clone());
        d = dir.parent().map(Path::to_path_buf);
    }
    for dir in missing.into_iter().rev() {
        fs::create_dir(&dir)?;
        made.push(dir);
    }
    Ok(())
}

/// Removes the folders above `file` up to (not including) `stop` while they are empty.
fn remove_empty_parents(stop: &Path, file: &Path) {
    let mut d = file.parent().map(Path::to_path_buf);
    while let Some(dir) = d.filter(|d| d.starts_with(stop) && d != stop) {
        if fs::remove_dir(&dir).is_err() {
            break;
        }
        d = dir.parent().map(Path::to_path_buf);
    }
}

/// The names (relative to `bin\plugins\`) an own VISE plugin never writes: VISE's bundled
/// plugins, and every file under `plugins\` the VISE record `rec` holds or preserves.
pub fn vise_protected(rec: Option<&crate::bundle::BundleRecord>) -> Vec<String> {
    let mut out: Vec<String> = VISE_BUNDLED.iter().map(|s| s.to_string()).collect();
    if let Some(r) = rec {
        for p in r.files.iter().map(|f| &f.path).chain(r.preserved.iter()) {
            if let Some(rest) = strip_ci(p, &format!("{PLUGINS_DIR}/")).filter(|r| !r.is_empty()) {
                out.push(rest.to_string());
            }
        }
    }
    out
}

/// The paths (relative to the larp folder, lowercase, `/`) of an own VISE plugin a larp release
/// update must not write (`bundle::kept_paths_in`); nothing for a mod in `mods\`.
pub fn kept_paths(c: &CustomMod) -> Vec<String> {
    if c.kind != ModKind::VisePlugin {
        return Vec::new();
    }
    let base = format!("{}/{PLUGINS_DIR}", crate::bundle::BIN);
    let mut out = Vec::new();
    for f in c.files.iter().filter(|f| name_ok(c.kind, &f.name)) {
        out.push(format!("{base}/{}", f.name).to_ascii_lowercase());
        if switchable(c.kind, &f.name) {
            out.push(format!("{base}/{DISABLED_DIR}/{}", f.name).to_ascii_lowercase());
        }
    }
    out
}

/// An install of an own mod: where it comes from, the record before it, and how a record is
/// stored (Some) or put back (the old one) in launcher.json.
pub struct CustomInstall<'a> {
    pub repo: &'a str,
    pub pattern: &'a str,
    pub tag: &'a str,
    pub old: Option<&'a CustomMod>,
    /// The user confirmed replacing recorded files that were changed since (kept as `.bak`).
    /// Not for a VISE plugin or a mod's data: those changed files always stay (`keeps_changes`).
    pub repair: bool,
    pub save: &'a dyn Fn(Option<&CustomMod>) -> Result<(), String>,
    /// Where the files go (`Download::kind`).
    pub kind: ModKind,
    /// Names (relative to the target folder) that are never written (`vise_protected`).
    pub protected: &'a [String],
}

/// A target moved into place: its path, the old file set aside (if any), and whether that one
/// stays as a `.bak` (a changed file of ours).
type Moved = (PathBuf, Option<PathBuf>, bool);

/// Installs `files` (name, bytes) into `mods\` (or, for a VISE plugin, `bin\plugins\`, only with
/// `bin\vise_core.dll` there: else Err `err.mod_vise_plugin_no_vise`) and returns the record it
/// stored.
///
/// Every target is checked first: a file there that is not recorded in `old`, or a `protected`
/// name, is never touched (Err `err.mod_foreign_file`, also with `repair`); a recorded file that
/// was changed since is replaced only with `repair`, kept as a free `.bak` name; a VISE plugin's
/// changed file, and changed data of a mod, stays as it is (and keeps its record). A switched-off plugin stays off (its
/// `.asi` files go to `.disabled\`). Then every file is written and flushed as `<name>.new`, the
/// record is saved, and the `.new` files are renamed into place (an existing target first set
/// aside); a failure puts everything back and saves `old` again. Recorded files the new version
/// no longer has are deleted while unchanged. A mod whose new release installs to the other
/// place is refused while files are recorded (`err.mod_custom_kind_changed`).
pub fn install_custom(
    lang: &str,
    install: &Path,
    files: &[(String, Vec<u8>)],
    ci: &CustomInstall,
    on_line: &dyn Fn(&str),
) -> Result<CustomMod, String> {
    let kind = ci.kind;
    if let Some(old) = ci.old.filter(|o| !o.files.is_empty() && o.kind != kind) {
        return Err(trf(lang, "err.mod_custom_kind_changed", &[("repo", &old.repo)]));
    }
    let recorded = |name: &str| ci.old.and_then(|o| o.files.iter().find(|f| f.name.eq_ignore_ascii_case(name)));
    // a link or a file under the name mods (bin, plugins) is refused before anything is looked
    // at through it
    let (dir, top) = match kind {
        ModKind::Mods => {
            let d = mods_dir(lang, install, false)?.unwrap_or_else(|| install.join(MODS_DIR));
            (d.clone(), d)
        }
        ModKind::VisePlugin => (plugins_dir(lang, install)?, install.join(crate::bundle::BIN)),
    };
    // a switched-off plugin stays off: its .asi files go to .disabled\
    let off = kind == ModKind::VisePlugin
        && ci.old.is_some_and(|o| o.files.iter().any(|f| switchable(kind, &f.name)) && !plugin_enabled(install, o));
    let place = |name: &str| if off && switchable(kind, name) { format!("{DISABLED_DIR}/{name}") } else { name.to_string() };
    // (name, bytes, an existing target to set aside, keep it as a .bak), checked before anything
    // is written; changed files of a plugin that stay
    let mut plan: Vec<(&str, &[u8], bool, bool)> = Vec::new();
    let mut kept: Vec<ModFile> = Vec::new();
    for (name, bytes) in files {
        if !name_ok(kind, name) {
            return Err(trf(lang, "err.zip_unsafe", &[("name", name)]));
        }
        let foreign = || trf(lang, "err.mod_foreign_file", &[("file", &shown_in(kind, &place(name)))]);
        if ci.protected.iter().any(|p| p.eq_ignore_ascii_case(name)) {
            return Err(foreign());
        }
        check_parents(lang, &dir, &place(name))?;
        let target = join_rel(&dir, &place(name));
        match fs::symlink_metadata(&target) {
            Err(_) => plan.push((name, bytes, false, false)),
            Ok(m) if !m.file_type().is_file() => return Err(foreign()),
            Ok(_) => {
                let Some(rec) = recorded(name) else { return Err(foreign()) };
                let unchanged = sha256_file(&target).ok().as_deref() == Some(rec.sha256.as_str());
                if unchanged {
                    plan.push((name, bytes, true, false));
                } else if keeps_changes(kind, name) {
                    kept.push(rec.clone());
                } else if ci.repair {
                    plan.push((name, bytes, true, true));
                } else {
                    return Err(foreign());
                }
            }
        }
    }
    let dir = match kind {
        ModKind::Mods => mods_dir(lang, install, true)?.unwrap_or(dir),
        ModKind::VisePlugin => dir,
    };
    // stage
    let staged = |name: &str| {
        let t = join_rel(&dir, &place(name));
        let file = t.file_name().unwrap_or_default().to_string_lossy().into_owned();
        t.with_file_name(format!("{file}.new"))
    };
    let cleanup = |made: &[PathBuf]| {
        for (name, ..) in &plan {
            let _ = fs::remove_file(staged(name));
        }
        for d in made.iter().rev() {
            let _ = fs::remove_dir(d);
        }
    };
    let mut made: Vec<PathBuf> = Vec::new();
    for (name, bytes, ..) in &plan {
        if let Err(e) = make_parents(&top, &staged(name), &mut made) {
            cleanup(&made);
            return Err(write_err(lang, &staged(name), &e));
        }
        on_line(&trf(lang, "msg.mod_write", &[("file", &shown_in(kind, &place(name)))]));
        if let Err(e) = crate::durable::write_atomic(&staged(name), bytes) {
            cleanup(&made);
            return Err(write_err(lang, &staged(name), &e));
        }
    }
    let rec = CustomMod {
        repo: ci.repo.to_string(),
        asset: ci.pattern.to_string(),
        tag: Some(ci.tag.to_string()),
        files: files
            .iter()
            .map(|(n, b)| {
                kept.iter()
                    .find(|k| k.name.eq_ignore_ascii_case(n))
                    .cloned()
                    .unwrap_or_else(|| ModFile { name: n.clone(), sha256: sha256_hex(b) })
            })
            .collect(),
        kind,
        forge: ci.old.and_then(|o| o.forge),
    };
    if let Err(e) = (ci.save)(Some(&rec)) {
        cleanup(&made);
        return Err(e);
    }
    let undo = |moved: &[Moved], made: &[PathBuf], e: String| {
        for (target, backup, _) in moved.iter().rev() {
            let _ = fs::remove_file(target);
            if let Some(b) = backup {
                let _ = fs::rename(b, target);
            }
        }
        cleanup(made);
        let _ = (ci.save)(ci.old);
        Err(e)
    };
    let mut moved: Vec<Moved> = Vec::new();
    for (name, _, exists, keep) in &plan {
        let target = join_rel(&dir, &place(name));
        let backup = if *exists {
            let Some(bak) = mods::free_backup(&target) else { return undo(&moved, &made, write_err(lang, &target, &"no free .bak name")) };
            if let Err(e) = fs::rename(&target, &bak) {
                return undo(&moved, &made, write_err(lang, &bak, &e));
            }
            Some(bak)
        } else {
            None
        };
        if let Err(e) = fs::rename(staged(name), &target) {
            if let Some(b) = &backup {
                let _ = fs::rename(b, &target);
            }
            return undo(&moved, &made, write_err(lang, &target, &e));
        }
        moved.push((target, backup, *keep));
    }
    let rel_of = |p: &Path| p.strip_prefix(&dir).map(|r| r.to_string_lossy().replace('\\', "/")).unwrap_or_default();
    for (target, backup, keep) in &moved {
        match (backup, keep) {
            (Some(b), true) => {
                on_line(&trf(lang, "msg.mod_backup", &[("file", &shown_in(kind, &rel_of(target))), ("bak", &shown_in(kind, &rel_of(b)))]))
            }
            (Some(b), false) => {
                let _ = fs::remove_file(b);
            }
            _ => {}
        }
    }
    for k in &kept {
        on_line(&trf(lang, "msg.mod_kept", &[("file", &shown_in(kind, &k.name))]));
    }
    // files of the old version the new one no longer has
    if let Some(old) = ci.old.filter(|o| o.kind == kind) {
        for f in old.files.iter().filter(|f| name_ok(kind, &f.name) && !files.iter().any(|(n, _)| n.eq_ignore_ascii_case(&f.name))) {
            if check_parents(lang, &dir, &f.name).is_err() {
                continue;
            }
            let p = current_path(&dir, kind, &f.name);
            if !is_plain_file(&p) {
                continue;
            }
            if sha256_file(&p).ok().as_deref() == Some(f.sha256.as_str()) {
                if fs::remove_file(&p).is_ok() {
                    on_line(&trf(lang, "msg.mod_removed", &[("file", &shown_in(kind, &f.name))]));
                    remove_empty_parents(&dir, &p);
                }
            } else {
                on_line(&trf(lang, "msg.mod_kept", &[("file", &shown_in(kind, &f.name))]));
            }
        }
    }
    Ok(rec)
}

/// Deletes the recorded files of `rec` whose sha256 still matches (a changed one is kept and
/// reported, a missing one skipped; a switched-off plugin's `.asi` is found in `.disabled\`).
/// Subfolders emptied by this go too. Nothing installed is fine (Remove from list).
pub fn delete_custom(lang: &str, install: &Path, rec: &CustomMod, on_line: &dyn Fn(&str)) -> Result<mods::Deleted, String> {
    let mut out = mods::Deleted::default();
    let kind = rec.kind;
    let dir = match kind {
        ModKind::Mods => match mods_dir(lang, install, false)? {
            Some(d) => d,
            None => return Ok(out),
        },
        ModKind::VisePlugin => {
            let bin = install.join(crate::bundle::BIN);
            let dir = bin.join(PLUGINS_DIR);
            for p in [&bin, &dir] {
                match fs::symlink_metadata(p) {
                    Ok(m) if m.file_type().is_dir() => {}
                    Err(_) => return Ok(out),
                    Ok(_) => return Err(trf(lang, "err.mod_dir", &[("p", &p.display().to_string())])),
                }
            }
            dir
        }
    };
    for f in rec.files.iter().filter(|f| name_ok(kind, &f.name)) {
        check_parents(lang, &dir, &f.name)?;
        let p = current_path(&dir, kind, &f.name);
        if !is_plain_file(&p) {
            continue;
        }
        if sha256_file(&p).ok().as_deref() == Some(f.sha256.as_str()) {
            fs::remove_file(&p).map_err(|e| write_err(lang, &p, &e))?;
            on_line(&trf(lang, "msg.mod_removed", &[("file", &shown_in(kind, &f.name))]));
            out.removed.push(f.name.clone());
            remove_empty_parents(&dir, &p);
        } else {
            out.kept.push(f.name.clone());
        }
    }
    Ok(out)
}

/// The state of an own mod: installed when it has files and every recorded file exists (a
/// switched-off plugin's `.asi` in `.disabled\`). Changed data of a mod in `mods\` is not named:
/// it is the user's, and a repair would not replace it.
pub fn custom_state(install: &Path, rec: &CustomMod) -> mods::ModState {
    let dir = target_dir(install, rec.kind);
    let present: Vec<&ModFile> =
        rec.files.iter().filter(|f| name_ok(rec.kind, &f.name) && is_plain_file(&current_path(&dir, rec.kind, &f.name))).collect();
    // changed files count also while another one is missing: a repair then replaces them
    let changed = present
        .iter()
        .filter(|f| rec.kind == ModKind::VisePlugin || is_program(&f.name))
        .filter(|f| sha256_file(&current_path(&dir, rec.kind, &f.name)).ok().as_deref() != Some(f.sha256.as_str()))
        .map(|f| f.name.clone())
        .collect();
    if rec.files.is_empty() || present.len() != rec.files.len() {
        return mods::ModState { changed, ..Default::default() };
    }
    mods::ModState { installed: true, tag: rec.tag.clone(), manual: false, changed }
}

/// Whether an own VISE plugin is switched on: none of its `.asi` files waits in `.disabled\`.
/// Always true for a mod in `mods\`.
pub fn plugin_enabled(install: &Path, rec: &CustomMod) -> bool {
    let dir = target_dir(install, rec.kind);
    !rec.files
        .iter()
        .filter(|f| switchable(rec.kind, &f.name) && name_ok(rec.kind, &f.name))
        .any(|f| current_path(&dir, rec.kind, &f.name) != dir.join(&f.name))
}

/// The switch of an own VISE plugin: off moves each recorded `plugins\<name>.asi` to
/// `plugins\.disabled\<name>.asi` (VISE ignores that folder), on moves it back. Err
/// `err.mod_plugin_switch` when a file is missing or its other place is taken (nothing is
/// moved then); already in the asked state is Ok.
pub fn set_plugin_enabled(lang: &str, install: &Path, rec: &CustomMod, on: bool) -> Result<(), String> {
    let kind = rec.kind;
    let dir = target_dir(install, kind);
    let disabled = dir.join(DISABLED_DIR);
    if kind != ModKind::VisePlugin || !plain_dir(&dir) || (fs::symlink_metadata(&disabled).is_ok() && !plain_dir(&disabled)) {
        return Err(trf(lang, "err.mod_plugin_switch", &[("file", &shown_in(ModKind::VisePlugin, DISABLED_DIR))]));
    }
    let mut moves: Vec<(PathBuf, PathBuf)> = Vec::new();
    for f in rec.files.iter().filter(|f| switchable(kind, &f.name) && name_ok(kind, &f.name)) {
        let (on_p, off_p) = (dir.join(&f.name), disabled.join(&f.name));
        let (from, to, to_rel) = if on { (off_p, on_p, f.name.clone()) } else { (on_p, off_p, format!("{DISABLED_DIR}/{}", f.name)) };
        if is_plain_file(&to) && fs::symlink_metadata(&from).is_err() {
            continue;
        }
        if !is_plain_file(&from) || fs::symlink_metadata(&to).is_ok() {
            return Err(trf(lang, "err.mod_plugin_switch", &[("file", &shown_in(kind, &to_rel))]));
        }
        moves.push((from, to));
    }
    if !on && !moves.is_empty() && fs::symlink_metadata(&disabled).is_err() {
        fs::create_dir(&disabled).map_err(|e| write_err(lang, &disabled, &e))?;
    }
    let mut done: Vec<&(PathBuf, PathBuf)> = Vec::new();
    for m in &moves {
        if let Err(e) = fs::rename(&m.0, &m.1) {
            for (from, to) in done.iter().rev().map(|m| (&m.0, &m.1)) {
                let _ = fs::rename(to, from);
            }
            return Err(write_err(lang, &m.1, &e));
        }
        done.push(m);
    }
    if on {
        let _ = fs::remove_dir(&disabled); // only when empty
    }
    Ok(())
}

/// The entry a successful lookup stores (not installed yet, so the row shows at once): the
/// pattern of the release's only asset; with several, none yet (the user picks one).
pub fn lookup_entry(repo: &str, forge: Option<Forge>, release: &CustomRelease) -> CustomMod {
    let asset = match release.assets.as_slice() {
        [one] => asset_pattern_for(&one.name, &release.tag),
        _ => String::new(),
    };
    CustomMod { repo: repo.to_string(), asset, tag: None, files: Vec::new(), kind: ModKind::default(), forge }
}

// ---------------------------------------------------------------- launcher.json

/// The own mods of the larp folder `install`, in the order they were added.
pub fn customs_of(st: &crate::paths::LauncherState, install: &Path) -> Vec<CustomMod> {
    st.custom_mods.get(&crate::source::install_key(install)).cloned().unwrap_or_default()
}

/// The own mod of `repo` (case-insensitive) in `install`.
pub fn custom_of(st: &crate::paths::LauncherState, install: &Path, repo: &str) -> Option<CustomMod> {
    customs_of(st, install).into_iter().find(|c| c.repo.eq_ignore_ascii_case(repo))
}

/// Stores (Some: replaces the entry of the same repo or appends) or forgets (None) the own mod
/// of `repo` in `install`.
pub fn set_custom(st: &mut crate::paths::LauncherState, install: &Path, repo: &str, rec: Option<CustomMod>) {
    let key = crate::source::install_key(install);
    let list = st.custom_mods.entry(key.clone()).or_default();
    let at = list.iter().position(|c| c.repo.eq_ignore_ascii_case(repo));
    match (rec, at) {
        (Some(r), Some(i)) => list[i] = r,
        (Some(r), None) => list.push(r),
        (None, Some(i)) => {
            list.remove(i);
        }
        (None, None) => {}
    }
    if list.is_empty() {
        st.custom_mods.remove(&key);
    }
}

// ---------------------------------------------------------------- update check

/// How the newest fitting release of a mod is found.
pub enum Rule {
    /// A catalog mod: its recipe's asset with a digest (`mods::parse_releases`).
    Curated(&'static mods::ModEntry),
    /// An own mod: the asset that fits the pattern.
    Custom(String),
    /// The VISE bundle (`bundle::parse_releases`).
    Bundle,
}

/// One installed mod to check.
pub struct UpdateItem {
    pub id: String,
    /// The project (`modhost`), and what its site runs.
    pub repo: String,
    pub forge: Option<Forge>,
    /// The installed release; None for a manual install (never an update).
    pub installed: Option<String>,
    pub rule: Rule,
}

/// The update-check items of the own mods `list` in `install`: every entry, installed or not
/// (deleted, or a recorded file missing); `installed` is the tag only while every recorded file
/// is there, so the row can offer Install (repair) from the newest fitting release.
pub fn update_items(install: &Path, list: &[CustomMod]) -> Vec<UpdateItem> {
    list.iter()
        .map(|c| UpdateItem {
            id: c.id(),
            repo: c.repo.clone(),
            forge: c.forge,
            installed: custom_state(install, c).installed.then(|| c.tag.clone()).flatten(),
            rule: Rule::Custom(c.asset.clone()),
        })
        .collect()
}

/// Whether `latest` is an update over `installed`: both as version numbers (digits and dots
/// after an optional prefix) when both read as one, compared part by part; else any other tag.
pub fn is_newer(latest: &str, installed: &str) -> bool {
    fn parts(t: &str) -> Option<Vec<u64>> {
        let v = t.trim().trim_start_matches(|c: char| !c.is_ascii_digit());
        let v = v.trim_end_matches(|c: char| !c.is_ascii_digit());
        if v.is_empty() {
            return None;
        }
        v.split('.').map(|p| p.parse().ok()).collect()
    }
    match (parts(latest), parts(installed)) {
        (Some(mut a), Some(mut b)) => {
            let n = a.len().max(b.len());
            a.resize(n, 0);
            b.resize(n, 0);
            a > b
        }
        _ => !same_tag(latest, installed),
    }
}

/// The result for one mod.
#[derive(Serialize, Debug, Clone, PartialEq, Eq)]
pub struct UpdateRow {
    pub id: String,
    pub installed: Option<String>,
    /// The newest fitting release; None when there is none (or on an error).
    pub latest: Option<String>,
    pub update: bool,
    /// The repo's release list could not be read (translated).
    pub error: Option<String>,
    /// An own mod: the asset of `latest`, and whether neither a digest nor a checksum list can
    /// check it (an update then needs the user's trust tick).
    pub asset: Option<String>,
    pub unchecked: bool,
}

/// Checks every item: `fetch` gives the releases JSON of its project and is asked once per repo
/// (case-insensitive); its error goes into the rows of that repo only. A newer tag than the
/// installed one (`releases::same_tag` differs) is an update.
pub fn check_updates(items: &[UpdateItem], fetch: &mut dyn FnMut(&UpdateItem) -> Result<String, String>) -> Vec<UpdateRow> {
    let mut lists: BTreeMap<String, Result<String, String>> = BTreeMap::new();
    items
        .iter()
        .map(|it| {
            let json = lists.entry(it.repo.to_ascii_lowercase()).or_insert_with(|| fetch(it)).clone();
            let (mut asset, mut unchecked) = (None, false);
            let (latest, error) = match json {
                Err(e) => (None, Some(e)),
                Ok(json) => {
                    let latest = match &it.rule {
                        Rule::Curated(entry) => mods::parse_releases(entry, &json).into_iter().next().map(|r| r.tag),
                        Rule::Custom(pattern) => latest_matching(&parse_releases(&json), pattern).map(|(r, a)| {
                            asset = Some(a.name.clone());
                            unchecked = a.sha256.is_none() && r.sums.is_none();
                            r.tag.clone()
                        }),
                        Rule::Bundle => crate::bundle::parse_releases(&json).into_iter().next().map(|r| r.tag),
                    };
                    (latest, None)
                }
            };
            // an older release found as a fallback is no update
            let update = matches!((&it.installed, &latest), (Some(i), Some(l)) if is_newer(l, i));
            UpdateRow { id: it.id.clone(), installed: it.installed.clone(), latest, update, error, asset, unchecked }
        })
        .collect()
}

#[cfg(test)]
#[path = "custom_mods_tests.rs"]
mod tests;
