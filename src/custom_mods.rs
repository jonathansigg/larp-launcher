//! Own mods from GitHub (the Mods page's "Eigenen Mod hinzufügen") and the mod update check.
//!
//! The user names a GitHub repo (`https://github.com/<owner>/<repo>` or `owner/repo`); the
//! launcher reads its releases (the same release code and cache as the curated mods) and offers
//! the newest release's `.dll`, `.asi` and `.zip` assets. A zip installs every `.dll`/`.asi` at
//! its top level. Every file goes to `<larp>\mods\<name>` under the rules of the curated mods
//! (mods.rs): a file the launcher did not write is never overwritten, what it wrote is recorded
//! (name + sha256, in launcher.json as a `CustomMod`), Delete removes only recorded unchanged
//! files. A checksum comes from GitHub's asset `digest` and/or the release's SHA256SUMS(.txt);
//! with neither, the backend refuses unless the user ticked "Ich vertraue diesem Mod".
//!
//! `check_updates` compares every installed mod (curated, own, bundle) with its repo's newest
//! fitting release: one request per repo, an error per row. Nothing here needs the network.

use crate::i18n::{tr, trf};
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

/// An own mod in one larp folder (launcher.json `custom_mods`).
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Eq)]
pub struct CustomMod {
    /// `owner/repo` on github.com, as the user's address named it.
    pub repo: String,
    /// The chosen asset's name with each version number as `*` (`asset_pattern`): the update
    /// check takes the asset of a newer release that fits it.
    pub asset: String,
    /// The installed release; None while nothing is installed (after Delete).
    #[serde(default)]
    pub tag: Option<String>,
    /// The files written into `mods\`.
    #[serde(default)]
    pub files: Vec<ModFile>,
}

impl CustomMod {
    pub fn id(&self) -> String {
        custom_id(&self.repo)
    }
}

/// The id of an own mod in the UI and the update check: `custom:<owner/repo, lowercase>`.
pub fn custom_id(repo: &str) -> String {
    format!("custom:{}", repo.to_ascii_lowercase())
}

/// `https://github.com/<owner/repo>`.
pub fn repo_url(repo: &str) -> String {
    format!("https://github.com/{repo}")
}

// ---------------------------------------------------------------- repo address

/// GitHub's owner names: letters, digits and `-`; repo names also `.` and `_`.
fn github_name_ok(owner: &str, repo: &str) -> bool {
    !owner.is_empty()
        && owner.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-')
        && !repo.is_empty()
        && repo != "."
        && repo != ".."
        && repo.bytes().all(|b| b.is_ascii_alphanumeric() || b"-._".contains(&b))
}

/// `owner/repo` from the user's address: `https://github.com/<owner>/<repo>` (optional `.git`
/// or trailing `/`, checked by the Source page's `source::validate_repo`) or `owner/repo`.
/// Err with that check's translated message.
pub fn parse_repo_input(lang: &str, input: &str) -> Result<String, String> {
    let input = input.trim();
    let url = if input.contains("://") || input.to_ascii_lowercase().starts_with("http") {
        input.to_string()
    } else if input.split('/').count() == 2 && !input.contains(char::is_whitespace) {
        format!("https://github.com/{input}")
    } else {
        return Err(tr(lang, "err.repo_github").to_string());
    };
    let url = crate::source::validate_repo(lang, &url, crate::source::Mode::Release)?;
    match crate::source::github_owner_repo(&url) {
        Some((owner, repo)) if github_name_ok(&owner, &repo) => Ok(format!("{owner}/{repo}")),
        _ => Err(tr(lang, "err.repo_github").to_string()),
    }
}

/// The name of the curated mod (catalog or bundle) that lives in `repo`, if any: it cannot be
/// added again as an own mod.
pub fn curated_conflict(repo: &str) -> Option<&'static str> {
    mods::CATALOG
        .iter()
        .find(|m| m.repo.eq_ignore_ascii_case(repo))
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
            sums: r
                .assets
                .iter()
                .find(|a| SUMS_NAMES.iter().any(|s| a.name.eq_ignore_ascii_case(s)))
                .map(mods::to_asset),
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
    let r = parse_releases(json)
        .into_iter()
        .next()
        .ok_or_else(|| trf(lang, "err.mod_custom_no_release", &[("repo", repo)]))?;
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
            while j < chars.len() && (chars[j].is_ascii_digit() || (chars[j] == '.' && chars.get(j + 1).is_some_and(char::is_ascii_digit))) {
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
        let before_ok = at == 0 || !(bytes[at - 1].is_ascii_digit() || (bytes[at - 1] == b'.' && at >= 2 && bytes[at - 2].is_ascii_digit()));
        let after_ok = end >= bytes.len() || !(bytes[end].is_ascii_digit() || (bytes[end] == b'.' && bytes.get(end + 1).is_some_and(u8::is_ascii_digit)));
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
pub fn latest_matching<'a>(releases: &'a [CustomRelease], pattern: &str) -> Option<(&'a CustomRelease, &'a Asset)> {
    releases.iter().find_map(|r| {
        let hits: Vec<&Asset> = r.assets.iter().filter(|a| pattern_matches(pattern, &a.name)).collect();
        match hits.as_slice() {
            [one] => Some((r, *one)),
            _ => None,
        }
    })
}

// ---------------------------------------------------------------- checks

/// Err `err.mod_custom_untrusted` when the asset `name` cannot be checked (`checked`: it has a
/// GitHub digest or the release has a checksum list) and the user did not tick "Ich vertraue
/// diesem Mod" (`trust`).
pub fn need_trust(lang: &str, name: &str, checked: bool, trust: bool) -> Result<(), String> {
    if checked || trust {
        Ok(())
    } else {
        Err(trf(lang, "err.mod_custom_untrusted", &[("name", name)]))
    }
}

/// The files to install from the downloaded asset at `path` (named `asset_name` in the release):
/// a `.dll`/`.asi` asset is the mod itself; a zip gives every `.dll`/`.asi` at its top level
/// (Err `err.mod_custom_zip_empty`, naming what is inside, when there is none; `err.zip_unsafe`
/// for a traversal or link entry, `err.mod_too_big` past the size cap). `sums`: the release's
/// checksum list, which must list the asset with its sha256 and may list the files inside.
pub fn files_from_download(lang: &str, path: &Path, asset_name: &str, sums: Option<&str>) -> Result<Vec<(String, Vec<u8>)>, String> {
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
        return Ok(vec![(asset_name.to_string(), bytes)]);
    }
    let invalid = |e: &dyn std::fmt::Display| trf(lang, "err.zip_invalid", &[("e", &e.to_string())]);
    let f = fs::File::open(path).map_err(|e| invalid(&e))?;
    let mut archive = zip::ZipArchive::new(std::io::BufReader::new(f)).map_err(|e| invalid(&e))?;
    let entries = crate::install::checked_files(lang, &mut archive)?;
    let top: Vec<&(usize, String, u64)> = entries
        .iter()
        .filter(|(_, n, _)| {
            let lower = n.to_ascii_lowercase();
            !n.contains('/') && (lower.ends_with(".dll") || lower.ends_with(".asi"))
        })
        .collect();
    if top.is_empty() {
        let mut names: Vec<&str> = entries.iter().map(|(_, n, _)| n.as_str()).take(LISTED_MAX).collect();
        names.sort_by_key(|n| n.to_ascii_lowercase());
        let mut files = names.iter().map(|n| mods::display_name(n)).collect::<Vec<_>>().join(", ");
        if entries.len() > LISTED_MAX {
            files.push_str(", …");
        }
        return Err(trf(lang, "err.mod_custom_zip_empty", &[("files", &files)]));
    }
    let mut out: Vec<(String, Vec<u8>)> = Vec::new();
    let mut total: u64 = 0;
    for (index, name, size) in top {
        total = total.saturating_add(*size);
        if total > MAX_TOTAL {
            return Err(trf(lang, "err.mod_too_big", &[("dll", name)]));
        }
        if !plain_name(name) || out.iter().any(|(n, _)| n.eq_ignore_ascii_case(name)) {
            return Err(trf(lang, "err.zip_unsafe", &[("name", name)]));
        }
        if *size > mods::MAX_DLL_BYTES {
            return Err(trf(lang, "err.mod_too_big", &[("dll", name)]));
        }
        let entry = archive.by_index(*index).map_err(|e| invalid(&e))?;
        let mut bytes = Vec::with_capacity(*size as usize);
        entry.take(mods::MAX_DLL_BYTES + 1).read_to_end(&mut bytes).map_err(|e| invalid(&e))?;
        if bytes.len() as u64 != *size {
            return Err(invalid(&"size mismatch"));
        }
        if let Some(want) = listed.as_ref().and_then(|l| l.get(&name.to_ascii_lowercase())) {
            if &sha256_hex(&bytes) != want {
                return Err(trf(lang, "err.mod_sums", &[("name", name)]));
            }
        }
        out.push((name.clone(), bytes));
    }
    Ok(out)
}

// ---------------------------------------------------------------- install, delete, state

/// `name` in `mods\` as the user reads it.
pub fn shown(name: &str) -> String {
    format!("{MODS_DIR}\\{name}")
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

/// An install of an own mod: where it comes from, the record before it, and how a record is
/// stored (Some) or put back (the old one) in launcher.json.
pub struct CustomInstall<'a> {
    pub repo: &'a str,
    pub pattern: &'a str,
    pub tag: &'a str,
    pub old: Option<&'a CustomMod>,
    /// The user confirmed replacing recorded files that were changed since (kept as `.bak`).
    pub repair: bool,
    pub save: &'a dyn Fn(Option<&CustomMod>) -> Result<(), String>,
}

/// A target moved into place: its path, the old file set aside (if any), and whether that one
/// stays as a `.bak` (a changed file of ours).
type Moved = (PathBuf, Option<PathBuf>, bool);

/// Installs `files` (name, bytes) into `mods\` and returns the record it stored.
///
/// Every target is checked first: a file there that is not recorded in `old` is never touched
/// (Err `err.mod_foreign_file`, also with `repair`); a recorded file that was changed since is
/// replaced only with `repair`, kept as a free `.bak` name. Then every file is written and
/// flushed as `<name>.new`, the record is saved, and the `.new` files are renamed into place
/// (an existing target first set aside); a failure puts everything back and saves `old` again.
/// Recorded files the new version no longer has are deleted while unchanged.
pub fn install_custom(lang: &str, install: &Path, files: &[(String, Vec<u8>)], ci: &CustomInstall, on_line: &dyn Fn(&str)) -> Result<CustomMod, String> {
    let recorded = |name: &str| ci.old.and_then(|o| o.files.iter().find(|f| f.name.eq_ignore_ascii_case(name)));
    // a link or a file under the name mods is refused before anything is looked at through it
    let dir = mods_dir(lang, install, false)?.unwrap_or_else(|| install.join(MODS_DIR));
    // (name, an existing target to set aside, keep it as a .bak), checked before anything is
    // written
    let mut plan: Vec<(&str, bool, bool)> = Vec::new();
    for (name, _) in files {
        if !plain_name(name) {
            return Err(trf(lang, "err.zip_unsafe", &[("name", name)]));
        }
        let target = dir.join(name);
        let foreign = || trf(lang, "err.mod_foreign_file", &[("file", &shown(name))]);
        match fs::symlink_metadata(&target) {
            Err(_) => plan.push((name, false, false)),
            Ok(m) if !m.file_type().is_file() => return Err(foreign()),
            Ok(_) => {
                let Some(rec) = recorded(name) else { return Err(foreign()) };
                let unchanged = sha256_file(&target).ok().as_deref() == Some(rec.sha256.as_str());
                if !unchanged && !ci.repair {
                    return Err(foreign());
                }
                plan.push((name, true, !unchanged));
            }
        }
    }
    let dir = mods_dir(lang, install, true)?.unwrap_or(dir);
    // stage
    let staged = |name: &str| dir.join(format!("{name}.new"));
    let unstage = || {
        for (name, _) in files {
            let _ = fs::remove_file(staged(name));
        }
    };
    for (name, bytes) in files {
        on_line(&trf(lang, "msg.mod_write", &[("file", &shown(name))]));
        if let Err(e) = crate::durable::write_atomic(&staged(name), bytes) {
            unstage();
            return Err(write_err(lang, &staged(name), &e));
        }
    }
    let rec = CustomMod {
        repo: ci.repo.to_string(),
        asset: ci.pattern.to_string(),
        tag: Some(ci.tag.to_string()),
        files: files.iter().map(|(n, b)| ModFile { name: n.clone(), sha256: sha256_hex(b) }).collect(),
    };
    if let Err(e) = (ci.save)(Some(&rec)) {
        unstage();
        return Err(e);
    }
    let undo = |moved: &[Moved], e: String| {
        for (target, backup, _) in moved.iter().rev() {
            let _ = fs::remove_file(target);
            if let Some(b) = backup {
                let _ = fs::rename(b, target);
            }
        }
        unstage();
        let _ = (ci.save)(ci.old);
        Err(e)
    };
    let mut moved: Vec<Moved> = Vec::new();
    for (name, exists, keep) in &plan {
        let target = dir.join(name);
        let backup = if *exists {
            let Some(bak) = mods::free_backup(&target) else { return undo(&moved, write_err(lang, &target, &"no free .bak name")) };
            if let Err(e) = fs::rename(&target, &bak) {
                return undo(&moved, write_err(lang, &bak, &e));
            }
            Some(bak)
        } else {
            None
        };
        if let Err(e) = fs::rename(staged(name), &target) {
            if let Some(b) = &backup {
                let _ = fs::rename(b, &target);
            }
            return undo(&moved, write_err(lang, &target, &e));
        }
        moved.push((target, backup, *keep));
    }
    let file_name = |p: &Path| p.file_name().unwrap_or_default().to_string_lossy().into_owned();
    for (target, backup, keep) in &moved {
        match (backup, keep) {
            (Some(b), true) => on_line(&trf(lang, "msg.mod_backup", &[("file", &shown(&file_name(target))), ("bak", &shown(&file_name(b)))])),
            (Some(b), false) => {
                let _ = fs::remove_file(b);
            }
            _ => {}
        }
    }
    // files of the old version the new one no longer has
    if let Some(old) = ci.old {
        for f in old.files.iter().filter(|f| plain_name(&f.name) && !files.iter().any(|(n, _)| n.eq_ignore_ascii_case(&f.name))) {
            let p = dir.join(&f.name);
            if !is_plain_file(&p) {
                continue;
            }
            if sha256_file(&p).ok().as_deref() == Some(f.sha256.as_str()) {
                if fs::remove_file(&p).is_ok() {
                    on_line(&trf(lang, "msg.mod_removed", &[("file", &shown(&f.name))]));
                }
            } else {
                on_line(&trf(lang, "msg.mod_kept", &[("file", &shown(&f.name))]));
            }
        }
    }
    Ok(rec)
}

/// Deletes the recorded files of `rec` whose sha256 still matches (a changed one is kept and
/// reported, a missing one skipped). Nothing installed is fine (Remove from list).
pub fn delete_custom(lang: &str, install: &Path, rec: &CustomMod, on_line: &dyn Fn(&str)) -> Result<mods::Deleted, String> {
    let mut out = mods::Deleted::default();
    let Some(dir) = mods_dir(lang, install, false)? else { return Ok(out) };
    for f in rec.files.iter().filter(|f| plain_name(&f.name)) {
        let p = dir.join(&f.name);
        if !is_plain_file(&p) {
            continue;
        }
        if sha256_file(&p).ok().as_deref() == Some(f.sha256.as_str()) {
            fs::remove_file(&p).map_err(|e| write_err(lang, &p, &e))?;
            on_line(&trf(lang, "msg.mod_removed", &[("file", &shown(&f.name))]));
            out.removed.push(f.name.clone());
        } else {
            out.kept.push(f.name.clone());
        }
    }
    Ok(out)
}

/// The state of an own mod: installed when it has files and every recorded file exists.
pub fn custom_state(install: &Path, rec: &CustomMod) -> mods::ModState {
    let dir = install.join(MODS_DIR);
    let present: Vec<&ModFile> = rec.files.iter().filter(|f| plain_name(&f.name) && is_plain_file(&dir.join(&f.name))).collect();
    // changed files count also while another one is missing: a repair then replaces them
    let changed = present
        .iter()
        .filter(|f| sha256_file(&dir.join(&f.name)).ok().as_deref() != Some(f.sha256.as_str()))
        .map(|f| f.name.clone())
        .collect();
    if rec.files.is_empty() || present.len() != rec.files.len() {
        return mods::ModState { changed, ..Default::default() };
    }
    mods::ModState { installed: true, tag: rec.tag.clone(), manual: false, changed }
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
    /// `owner/repo`.
    pub repo: String,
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

/// Checks every item: `fetch(owner, repo)` gives the releases JSON and is asked once per repo
/// (case-insensitive); its error goes into the rows of that repo only. A newer tag than the
/// installed one (`releases::same_tag` differs) is an update.
pub fn check_updates(items: &[UpdateItem], fetch: &mut dyn FnMut(&str, &str) -> Result<String, String>) -> Vec<UpdateRow> {
    let mut lists: BTreeMap<String, Result<String, String>> = BTreeMap::new();
    items
        .iter()
        .map(|it| {
            let json = lists
                .entry(it.repo.to_ascii_lowercase())
                .or_insert_with(|| {
                    let (owner, repo) = it.repo.split_once('/').unwrap_or((&it.repo, ""));
                    fetch(owner, repo)
                })
                .clone();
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
