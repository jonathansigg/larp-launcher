//! The launcher's own update: the newest stable release of the launcher's repository, checked
//! against the running version, downloaded next to the running program and swapped in by
//! renaming (Windows and Linux both let a running program be renamed). Windows takes the
//! release's exe, Linux the binary from its `tar.gz`. The network, the start of the new program
//! and the renames are passed in, so the decisions run offline on files in a temp folder in tests.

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

/// The new program next to the running one, until it is swapped in.
#[cfg(windows)]
pub const DOWNLOAD_NAME: &str = ".larp-launcher-update.exe";
#[cfg(not(windows))]
pub const DOWNLOAD_NAME: &str = ".larp-launcher-update";
/// The Linux archive next to the running program, until its binary is taken out.
pub const ARCHIVE_NAME: &str = ".larp-launcher-update.tar.gz";
/// The Linux release's archive and the binary in it (`release.yml`).
pub const LINUX_ARCHIVE: &str = "larp-launcher-linux-x86_64.tar.gz";
pub const LINUX_BINARY: &str = "larp-launcher";

/// Which file of a release updates this launcher.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// `larp-launcher-vX.Y.Z.exe` (Windows)
    Exe,
    /// `larp-launcher` in `larp-launcher-linux-x86_64.tar.gz` (Linux, x86_64)
    LinuxTar,
}

impl Kind {
    /// The kind for this system; None where no release file fits (another CPU or system).
    pub fn here() -> Option<Kind> {
        if cfg!(windows) {
            Some(Kind::Exe)
        } else if cfg!(all(target_os = "linux", target_arch = "x86_64")) {
            Some(Kind::LinuxTar)
        } else {
            None
        }
    }

    /// The release asset for `version` (`0.6.1`).
    pub fn asset_name(self, version: &str) -> String {
        match self {
            Kind::Exe => format!("larp-launcher-v{version}.exe"),
            Kind::LinuxTar => LINUX_ARCHIVE.to_string(),
        }
    }
}

/// The largest exe or archive taken (the real ones are about 8 to 22 MiB).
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
    /// The exe or the Linux archive, with the checksum from its `.sha256` file.
    #[serde(skip)]
    pub exe: Asset,
    /// What `exe` is.
    #[serde(skip)]
    pub kind: Kind,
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
    Asset { name: a.name.clone(), url: a.browser_download_url.clone(), size: a.size, sha256: sha256_of_digest(a.digest.as_deref()) }
}

/// The offer for the release list `json`, when its newest stable release is newer than
/// `current`. `fetch_sha` returns the text of the `.sha256` asset. Err: why no offer is made
/// (translated). Only the newest stable release counts: when its files are wrong, an older
/// newer one is not offered instead.
pub fn find_offer(
    kind: Kind,
    lang: &str,
    json: &str,
    current: &str,
    fetch_sha: &dyn Fn(&Asset) -> Result<String, String>,
) -> Result<Option<Offer>, String> {
    let Some(have) = parse_version(current) else { return Ok(None) };
    let raw: Vec<RawRelease> = serde_json::from_str(json.trim_start_matches('\u{feff}')).unwrap_or_default();
    let newest =
        raw.iter().filter(|r| !r.draft && !r.prerelease).filter_map(|r| parse_version(&r.tag_name).map(|v| (v, r))).max_by_key(|(v, _)| *v);
    let Some((v, rel)) = newest.filter(|(v, _)| *v > have) else { return Ok(None) };
    let version = format!("{}.{}.{}", v.0, v.1, v.2);
    let tag = rel.tag_name.clone();
    let name = kind.asset_name(&version);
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
        kind,
    }))
}

/// `<exe>.old`
pub fn old_path(exe: &Path) -> PathBuf {
    let mut s = exe.as_os_str().to_owned();
    s.push(".old");
    PathBuf::from(s)
}

/// `<exe dir>\.larp-launcher-update.exe` (Linux: `<dir>/.larp-launcher-update`)
pub fn download_path(exe: &Path) -> PathBuf {
    exe.parent().unwrap_or(Path::new("")).join(DOWNLOAD_NAME)
}

/// `<dir>/.larp-launcher-update.tar.gz`: the Linux archive while its binary is taken out.
pub fn archive_path(exe: &Path) -> PathBuf {
    exe.parent().unwrap_or(Path::new("")).join(ARCHIVE_NAME)
}

/// A number in a tar header: octal digits, ended by NUL or space.
fn tar_octal(field: &[u8]) -> Option<u64> {
    let digits: Vec<u8> = field.iter().copied().skip_while(|b| *b == b' ').take_while(|b| *b != 0 && *b != b' ').collect();
    if digits.is_empty() || !digits.iter().all(|b| (b'0'..=b'7').contains(b)) {
        return None;
    }
    u64::from_str_radix(std::str::from_utf8(&digits).ok()?, 8).ok()
}

/// Writes the file `LINUX_BINARY` of the tar stream `tar` (top level, `./` allowed) to `dest`,
/// at most `MAX_EXE_BYTES`, and makes it executable. It must be an ELF program. Err (English,
/// for the translated message): no such file, a damaged header, or a write that failed.
pub fn unpack_binary_from(mut tar: impl io::Read, dest: &Path) -> Result<(), String> {
    use std::io::{Read, Write};
    let mut header = [0u8; 512];
    loop {
        tar.read_exact(&mut header).map_err(|_| format!("no {LINUX_BINARY} in the archive"))?;
        if header.iter().all(|b| *b == 0) {
            return Err(format!("no {LINUX_BINARY} in the archive"));
        }
        let stored = tar_octal(&header[148..156]).ok_or("damaged archive")?;
        let sum: u64 = header.iter().enumerate().map(|(i, b)| if (148..156).contains(&i) { 32 } else { *b as u64 }).sum();
        if sum != stored {
            return Err("damaged archive".into());
        }
        let size = tar_octal(&header[124..136]).ok_or("damaged archive")?;
        let field = |r: std::ops::Range<usize>| String::from_utf8_lossy(header[r].split(|b| *b == 0).next().unwrap_or(&[])).into_owned();
        let name = field(0..100);
        let prefix = if header[257..262] == *b"ustar" { field(345..500) } else { String::new() };
        let full = if prefix.is_empty() { name } else { format!("{prefix}/{name}") };
        let regular = matches!(header[156], b'0' | 0);
        if regular && full.trim_start_matches("./") == LINUX_BINARY {
            if size == 0 || size > MAX_EXE_BYTES {
                return Err("implausible size".into());
            }
            let mut body = (&mut tar).take(size);
            let mut magic = [0u8; 4];
            body.read_exact(&mut magic).map_err(|e| e.to_string())?;
            if magic != *b"\x7fELF" {
                return Err(format!("{LINUX_BINARY} is not a Linux program"));
            }
            let mut out = fs::File::create(dest).map_err(|e| e.to_string())?;
            let written = out.write_all(&magic).and_then(|_| io::copy(&mut body, &mut out)).map_err(|e| e.to_string())?;
            if written + 4 != size {
                drop(out);
                let _ = fs::remove_file(dest);
                return Err("the archive ends early".into());
            }
            out.sync_all().map_err(|e| e.to_string())?;
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                fs::set_permissions(dest, fs::Permissions::from_mode(0o755)).map_err(|e| e.to_string())?;
            }
            return Ok(());
        }
        // another entry: skip its data, padded to 512 bytes
        let padded = size.div_ceil(512) * 512;
        let skipped = io::copy(&mut (&mut tar).take(padded), &mut io::sink()).map_err(|e| e.to_string())?;
        if skipped != padded {
            return Err(format!("no {LINUX_BINARY} in the archive"));
        }
    }
}

/// `unpack_binary_from` for the gzip archive `archive`; a failure leaves nothing at `dest`.
pub fn unpack_binary(lang: &str, archive: &Path, dest: &Path) -> Result<(), String> {
    let result = fs::File::open(archive)
        .map_err(|e| e.to_string())
        .and_then(|f| unpack_binary_from(flate2::read::GzDecoder::new(io::BufReader::new(f)), dest));
    if result.is_err() {
        let _ = fs::remove_file(dest);
    }
    result.map_err(|e| trf(lang, "selfupdate.unpack_failed", &[("e", &e)]))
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
    // the releases hold a Windows exe and a Linux x86_64 archive
    let Some(kind) = Kind::here() else {
        return Ok(LauncherCheck { offer: None, note: Some(tr(lang, "selfupdate.unsupported").to_string()) });
    };
    let json = crate::releases::fetch_repo_releases(lang, OWNER_REPO.0, OWNER_REPO.1, refresh)?;
    match find_offer(kind, lang, &json, env!("CARGO_PKG_VERSION"), &|a| download_text(lang, a)) {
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
        &|asset, dest, progress| crate::install::download(lang, asset, dest, progress, &AtomicBool::new(false)),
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
    let result = match offer.kind {
        Kind::Exe => download(&offer.exe, &dest, progress),
        Kind::LinuxTar => {
            let archive = archive_path(exe);
            let r = download(&offer.exe, &archive, progress).and_then(|_| unpack_binary(lang, &archive, &dest));
            let _ = fs::remove_file(&archive);
            r
        }
    }
    .and_then(|_| {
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
