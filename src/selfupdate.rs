//! The launcher's own update: the newest stable release of the launcher's repository, checked
//! against the running version, downloaded next to the running exe and swapped in by renaming
//! (Windows lets a running exe be renamed). The network, the start of the new exe and the
//! renames are passed in, so the decisions run offline on files in a temp folder in tests.

use crate::i18n::{tr, trf};
use crate::releases::{sha256_of_digest, Asset};
use serde::{Deserialize, Serialize};
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};

/// The launcher's repository (the only place an update comes from).
pub const REPO_URL: &str = "https://github.com/jonathansigg/larp-launcher";
pub const OWNER_REPO: (&str, &str) = ("jonathansigg", "larp-launcher");

/// The download next to the running exe, until it is swapped in.
pub const DOWNLOAD_NAME: &str = ".larp-launcher-update.exe";

/// The largest exe taken (the real one is about 10 MiB).
const MAX_EXE_BYTES: u64 = 200 * 1024 * 1024;
/// The largest `.sha256` file taken.
const MAX_SHA_BYTES: u64 = 1024;

/// A newer launcher release whose exe and checksum file both exist and agree.
#[derive(Serialize, Debug, Clone, PartialEq, Eq)]
pub struct Offer {
    /// `0.3.1`
    pub version: String,
    /// The release's tag as GitHub has it (`v0.3.1`).
    pub tag: String,
    /// The release page, with the notes.
    pub release_url: String,
    /// The exe, with the checksum from its `.sha256` file.
    #[serde(skip)]
    pub exe: Asset,
}

/// The answer of a check: an offer, or why none is made (a translated reason, for the log).
#[derive(Serialize, Debug, Clone, PartialEq, Eq)]
pub struct LauncherCheck {
    pub offer: Option<Offer>,
    pub note: Option<String>,
}

/// What `apply` did.
#[derive(Serialize, Debug, Clone, Copy, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Applied {
    /// The new exe is in place and started: this instance may close.
    Started,
    /// The exe's folder is not writable: nothing changed, the release page is to be opened.
    NotWritable,
}

/// `X.Y.Z` (a `v` in front is fine) as numbers; None for anything else, such as a
/// pre-release (`0.4.0-rc1`) or a build tag.
pub fn parse_version(s: &str) -> Option<(u64, u64, u64)> {
    let mut parts = s.trim().trim_start_matches(['v', 'V']).split('.');
    let mut next = || {
        let p = parts.next()?;
        (!p.is_empty() && p.bytes().all(|b| b.is_ascii_digit())).then(|| p.parse::<u64>().ok()).flatten()
    };
    let v = (next()?, next()?, next()?);
    parts.next().is_none().then_some(v)
}

/// "☕ Unterstützen" (sidebar, Backup page): the maintainer's Buy Me a Coffee page. The only page
/// `open_support_link` opens; the UI never passes a URL.
pub const SUPPORT_URL: &str = "https://buymeacoffee.com/jonathansigg";

/// The page of the release `tag` (`v0.3.1`); None unless the tag is a plain version.
pub fn release_url(tag: &str) -> Option<String> {
    parse_version(tag)?;
    Some(format!("{REPO_URL}/releases/tag/{tag}"))
}

/// The hash in a `.sha256` file (`<hex>  <name>`): the first word, 64 hex digits, lowercase.
pub fn parse_sha_file(text: &str) -> Option<String> {
    let word = text.trim_start_matches('\u{feff}').split_whitespace().next()?;
    (word.len() == 64 && word.bytes().all(|b| b.is_ascii_hexdigit())).then(|| word.to_ascii_lowercase())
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
    assets: Vec<RawAsset>,
}

fn to_asset(a: &RawAsset) -> Asset {
    Asset {
        name: a.name.clone(),
        url: a.browser_download_url.clone(),
        size: a.size,
        sha256: sha256_of_digest(a.digest.as_deref()),
    }
}

/// The offer for the release list `json`, when its newest stable release is newer than
/// `current`. `fetch_sha` returns the text of the `.sha256` asset. Err: why no offer is made
/// (translated). Only the newest stable release counts: when its files are wrong, an older
/// newer one is not offered instead.
pub fn find_offer(
    lang: &str,
    json: &str,
    current: &str,
    fetch_sha: &dyn Fn(&Asset) -> Result<String, String>,
) -> Result<Option<Offer>, String> {
    let Some(have) = parse_version(current) else { return Ok(None) };
    let raw: Vec<RawRelease> = serde_json::from_str(json.trim_start_matches('\u{feff}')).unwrap_or_default();
    let newest = raw
        .iter()
        .filter(|r| !r.draft && !r.prerelease)
        .filter_map(|r| parse_version(&r.tag_name).map(|v| (v, r)))
        .max_by_key(|(v, _)| *v);
    let Some((v, rel)) = newest.filter(|(v, _)| *v > have) else { return Ok(None) };
    let version = format!("{}.{}.{}", v.0, v.1, v.2);
    let tag = rel.tag_name.clone();
    let name = format!("larp-launcher-v{version}.exe");
    let find = |n: &str| rel.assets.iter().find(|a| a.name.eq_ignore_ascii_case(n));
    let (Some(exe), Some(sha_asset)) = (find(&name), find(&format!("{name}.sha256"))) else {
        return Err(trf(lang, "selfupdate.no_pair", &[("tag", &tag)]));
    };
    let (exe, sha_asset) = (to_asset(exe), to_asset(sha_asset));
    if exe.size == 0 || exe.size > MAX_EXE_BYTES || sha_asset.size > MAX_SHA_BYTES {
        return Err(trf(lang, "selfupdate.too_big", &[("tag", &tag)]));
    }
    let text = fetch_sha(&sha_asset).map_err(|e| trf(lang, "selfupdate.sha_unreadable", &[("tag", &tag), ("e", &e)]))?;
    let Some(sha) = parse_sha_file(&text) else {
        return Err(trf(lang, "selfupdate.sha_unreadable", &[("tag", &tag), ("e", "?")]));
    };
    if exe.sha256.as_deref().is_some_and(|d| d != sha) {
        return Err(trf(lang, "selfupdate.sha_mismatch", &[("tag", &tag)]));
    }
    Ok(Some(Offer {
        release_url: release_url(&tag).unwrap_or_else(|| format!("{REPO_URL}/releases")),
        version,
        tag,
        exe: Asset { sha256: Some(sha), ..exe },
    }))
}

/// `<exe>.old`
pub fn old_path(exe: &Path) -> PathBuf {
    let mut s = exe.as_os_str().to_owned();
    s.push(".old");
    PathBuf::from(s)
}

/// `<exe dir>\.larp-launcher-update.exe`
pub fn download_path(exe: &Path) -> PathBuf {
    exe.parent().unwrap_or(Path::new("")).join(DOWNLOAD_NAME)
}

/// Deletes `<own exe name>.old` next to `own_exe`, and nothing else. Whether it is gone
/// (false while the old launcher still runs, or when that name is a folder).
pub fn remove_old(own_exe: &Path) -> bool {
    let old = old_path(own_exe);
    if !old.exists() {
        return true;
    }
    old.is_file() && fs::remove_file(&old).is_ok()
}

/// Renames `exe` to `<exe>.old` and `new` onto `exe`, with `rename` as the file operation. A
/// failure leaves `exe` as it was: before the first rename nothing is touched, and when the
/// second fails the first is undone.
pub fn swap_with(exe: &Path, new: &Path, rename: &dyn Fn(&Path, &Path) -> io::Result<()>) -> io::Result<()> {
    if !new.is_file() || !exe.is_file() {
        return Err(io::Error::new(io::ErrorKind::NotFound, "the file to swap is missing"));
    }
    let old = old_path(exe);
    // the .old of an earlier update (its launcher is long gone)
    if old.is_file() {
        fs::remove_file(&old)?;
    }
    rename(exe, &old)?;
    if let Err(e) = rename(new, exe) {
        let _ = rename(&old, exe);
        return Err(e);
    }
    Ok(())
}

/// Whether files can be created in `dir`.
pub fn dir_writable(dir: &Path) -> bool {
    let probe = dir.join(format!(".larp-launcher-write-test-{}", std::process::id()));
    let ok = fs::File::create(&probe).is_ok();
    let _ = fs::remove_file(&probe);
    ok
}

/// The swap, then `start(exe)` for the new exe; when that fails the old exe is put back.
pub fn swap_and_start(lang: &str, exe: &Path, new: &Path, start: &dyn Fn(&Path) -> io::Result<()>) -> Result<(), String> {
    swap_with(exe, new, &|a, b| fs::rename(a, b)).map_err(|e| trf(lang, "selfupdate.swap_failed", &[("e", &e.to_string())]))?;
    if let Err(e) = start(exe) {
        // the new exe never ran: take it away and bring the old one back
        let back = fs::remove_file(exe).and_then(|_| fs::rename(old_path(exe), exe));
        let mut msg = trf(lang, "selfupdate.start_failed", &[("e", &e.to_string())]);
        if let Err(b) = back {
            msg = format!("{msg} ({b})");
        }
        return Err(msg);
    }
    Ok(())
}

// ---------------------------------------------------------------- network and files

/// The text of a small release asset: downloaded like any asset (https://github.com only,
/// size checked) into a temp file, read, deleted.
fn download_text(lang: &str, asset: &Asset) -> Result<String, String> {
    static N: AtomicU64 = AtomicU64::new(0);
    let n = N.fetch_add(1, Ordering::Relaxed);
    let path = std::env::temp_dir().join(format!("larp-launcher-sha-{}-{n}.txt", std::process::id()));
    let result = crate::install::download(lang, asset, &path, &|_, _| {}, &AtomicBool::new(false))
        .and_then(|_| fs::read_to_string(&path).map_err(|e| e.to_string()));
    let _ = fs::remove_file(&path);
    result
}

/// The launcher check: the newest stable release against the running version. Err when the
/// release list cannot be fetched; a release that is not good enough gives `note` instead
/// (the command writes it to the launcher's log).
pub fn check(lang: &str, refresh: bool) -> Result<LauncherCheck, String> {
    // the releases hold a Windows exe only
    if cfg!(not(windows)) {
        return Ok(LauncherCheck { offer: None, note: None });
    }
    let json = crate::releases::fetch_repo_releases(lang, OWNER_REPO.0, OWNER_REPO.1, refresh)?;
    match find_offer(lang, &json, env!("CARGO_PKG_VERSION"), &|a| download_text(lang, a)) {
        Ok(offer) => Ok(LauncherCheck { offer, note: None }),
        Err(reason) => Ok(LauncherCheck { offer: None, note: Some(reason) }),
    }
}

/// Updates the running launcher to the release `tag` (the one the user confirmed): download
/// next to the exe, then the swap and the start of the new exe. `running` says whether a job or
/// larp runs (asked again right before the swap). Any failure leaves the current exe in place.
pub fn apply(
    lang: &str,
    tag: &str,
    progress: &dyn Fn(u64, u64),
    running: &dyn Fn() -> Option<String>,
    start: &dyn Fn(&Path) -> io::Result<()>,
) -> Result<Applied, String> {
    let exe = std::env::current_exe().map_err(|e| trf(lang, "selfupdate.exe_unknown", &[("e", &e.to_string())]))?;
    apply_with(
        lang,
        tag,
        &exe,
        &|| check(lang, false),
        &|asset, dest, progress| {
            crate::install::download(lang, asset, dest, progress, &AtomicBool::new(false))
        },
        progress,
        running,
        start,
    )
}

type Download<'a> = &'a dyn Fn(&Asset, &Path, &dyn Fn(u64, u64)) -> Result<(), String>;

/// `apply` with the exe's path, the check and the download passed in.
#[allow(clippy::too_many_arguments)]
pub fn apply_with(
    lang: &str,
    tag: &str,
    exe: &Path,
    check: &dyn Fn() -> Result<LauncherCheck, String>,
    download: Download,
    progress: &dyn Fn(u64, u64),
    running: &dyn Fn() -> Option<String>,
    start: &dyn Fn(&Path) -> io::Result<()>,
) -> Result<Applied, String> {
    let dir = exe.parent().map(Path::to_path_buf).unwrap_or_default();
    if let Some(why) = running() {
        return Err(why);
    }
    let checked = check()?;
    let offer = match checked.offer {
        Some(o) if o.tag == tag => o,
        Some(_) => return Err(tr(lang, "selfupdate.changed").to_string()),
        None => return Err(checked.note.unwrap_or_else(|| tr(lang, "selfupdate.changed").to_string())),
    };
    if !dir_writable(&dir) {
        return Ok(Applied::NotWritable);
    }
    let dest = download_path(exe);
    let result = download(&offer.exe, &dest, progress).and_then(|_| {
        if let Some(why) = running() {
            return Err(why);
        }
        swap_and_start(lang, exe, &dest, start)
    });
    if result.is_err() {
        let _ = fs::remove_file(&dest);
    }
    result.map(|_| Applied::Started)
}

/// Starts `exe` as a new process (the updated launcher).
pub fn start_exe(exe: &Path) -> io::Result<()> {
    std::process::Command::new(exe).current_dir(exe.parent().unwrap_or(Path::new("."))).spawn().map(|_| ())
}

/// At startup: deletes the `.old` of the launcher that updated to this one. That launcher may
/// still be closing, so it tries for a few seconds (no timers afterwards).
pub fn clean_up_old() {
    let Ok(exe) = std::env::current_exe() else { return };
    for _ in 0..20 {
        if remove_old(&exe) {
            return;
        }
        std::thread::sleep(std::time::Duration::from_millis(500));
    }
}

#[cfg(test)]
#[path = "selfupdate_tests.rs"]
mod tests;
