//! Optional backup of larp's shader and pipeline cache ("Shader- & Pipeline-Cache", the third
//! section of the "Sicherung" page): the folders under `<larp>\cache\` larp fills
//! while it plays (`pipelines`, `shaders`, `dstorage`, `images`), in a zip of its own. It is
//! never mixed into the settings and saves zip (`backup`), whose size caps stay.
//!
//! A cache only helps on the PC it was made on: the same GPU, the same driver version (larp
//! keys its pipeline blobs by adapter and driver, `blobs-windows-v1-<adapter>-<driver>-…`) and a
//! larp version whose cache is the same (BUILD.txt says "Shader Cache Impact: NONE vs …" for the
//! releases it shares the cache with). So the manifest records them, and a restore compares them
//! with this PC first (`compare`).
//!
//! The zip (format 1):
//! - `<sub>/<rel>`: every file of the chosen subfolders, STORED (the data is compressed
//!   already, and it is fast), streamed from disk (never a whole file in memory), zip64 for a
//!   file of 4 GiB or more (`needs_zip64`; the zip crate adds the zip64 end records for more
//!   than 65535 entries or 4 GiB of archive by itself).
//! - `manifest.json` (last, deflated): kind, format, launcher version, date, larp version and
//!   commit, GPU name, vendor and device id, driver version, the subfolders and every file with
//!   its size and CRC32. The zip stores the same CRC32; a restore checks both (the reader
//!   verifies the data against it at the end of each entry), so no slow sha256 of 15 GB.
//!
//! A restore moves the chosen subfolders aside to `<larp>\cache.pre-restore-<stamp>\` (a rename on
//! one volume), extracts the new ones and deletes the aside folder only after success; a failure
//! or a cancel removes what was written and moves the old folders back. Both directions check
//! the free space first (size + 10 %). Only entries under the manifest's subfolders with a safe
//! relative path are written, never through a link.

use crate::i18n::{tr, trf};
use crate::install::{fmt_size, is_link, safe_rel};
use crate::paths::larp_cache_dir;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::io::{BufReader, BufWriter, Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

/// `<larp>\cache`.
pub const CACHE_DIR: &str = "cache";
/// The subfolders a cache backup may hold, in this order.
pub const SUBDIRS: [&str; 4] = ["pipelines", "shaders", "dstorage", "images"];
/// What the card ticks first: the two that take long to build again.
pub const DEFAULT_PARTS: [&str; 2] = ["pipelines", "shaders"];
/// The zip format this launcher writes; it reads this one and older ones.
pub const FORMAT: u32 = 1;
/// The manifest's `kind`, so a settings backup is never taken for a cache backup.
pub const KIND: &str = "larp-cache";
pub const MANIFEST_FILE: &str = "manifest.json";
/// `<larp>\cache.pre-restore-<stamp>`: the old folders during a restore.
pub const ASIDE_PREFIX: &str = "cache.pre-restore-";
/// The prefix of a cache backup's file name (also in Google Drive).
pub const NAME_PREFIX: &str = "larp-cache-";

const MAX_MANIFEST: u64 = 512 * 1024 * 1024;
const MAX_FILES: usize = 4_000_000;
/// From this size on an entry needs zip64 (its sizes no longer fit 32 bits).
const ZIP64_LIMIT: u64 = 0xFFFF_FFFF;
const BUF: usize = 1 << 20;
/// How often progress is told at most.
const REPORT_EVERY: Duration = Duration::from_millis(200);

// ---------------------------------------------------------------- test hooks

#[cfg(test)]
pub(crate) mod hooks {
    use std::cell::Cell;
    thread_local! {
        /// Write every entry with zip64 headers, as a file of 4 GiB would get.
        pub static FORCE_ZIP64: Cell<bool> = const { Cell::new(false) };
        /// Fail the restore before writing the file with this index (0-based).
        pub static FAIL_AT_FILE: Cell<Option<usize>> = const { Cell::new(None) };
        /// Make every move back of a rollback fail.
        pub static FAIL_MOVE_BACK: Cell<bool> = const { Cell::new(false) };
        /// The free bytes `free_bytes` reports.
        pub static FREE: Cell<Option<u64>> = const { Cell::new(None) };
    }
}

// ---------------------------------------------------------------- identity

/// The GPU a cache was made with.
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Eq, Default)]
#[serde(default)]
pub struct GpuId {
    pub name: String,
    /// PCI vendor id (0x10DE NVIDIA, 0x1002 AMD, 0x8086 Intel); 0 unknown.
    pub vendor_id: u32,
    pub device_id: u32,
    /// The driver version as the vendor names it ("576.80" for NVIDIA); empty unknown.
    pub driver: String,
    /// The driver's file version, `a.b.c.d` ("32.0.15.7680"); empty unknown.
    pub driver_raw: String,
}

/// The larp a cache was made with.
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Eq, Default)]
#[serde(default)]
pub struct LarpId {
    /// The release tag from BUILD.txt (`v1.2.6-rc.2`).
    pub version: Option<String>,
    /// The commit (BUILD-LOCAL.txt of a local build, else BUILD.txt's).
    pub commit: Option<String>,
    /// A build of the launcher's own (BUILD-LOCAL.txt).
    pub local_build: bool,
    /// The releases BUILD.txt says share this one's cache ("Shader Cache Impact: NONE vs …").
    pub cache_same_as: Vec<String>,
}

/// The four parts of a driver's 64-bit user-mode version (DXGI `CheckInterfaceSupport`).
pub fn driver_parts(umd: u64) -> [u16; 4] {
    [(umd >> 48) as u16, (umd >> 32) as u16, (umd >> 16) as u16, umd as u16]
}

/// `a.b.c.d` of `umd`.
pub fn driver_raw(umd: u64) -> String {
    let p = driver_parts(umd);
    format!("{}.{}.{}.{}", p[0], p[1], p[2], p[3])
}

/// The version as the vendor names it: NVIDIA's from the last five digits (32.0.15.7680 is
/// 576.80), the file version for anyone else.
pub fn driver_display(vendor_id: u32, umd: u64) -> String {
    let p = driver_parts(umd);
    if vendor_id == 0x10DE {
        let n = u32::from(p[2] % 10) * 10_000 + u32::from(p[3]);
        format!("{}.{:02}", n / 100, n % 100)
    } else {
        driver_raw(umd)
    }
}

/// The releases a BUILD.txt's "Shader Cache Impact: NONE vs v1.2.6-rc.1, v1.2.5 and v1.2.4"
/// names; empty for any other impact or without the line.
pub fn cache_same_as(build_txt: &str) -> Vec<String> {
    let Some(line) = build_txt.lines().find(|l| l.trim_start().to_ascii_lowercase().starts_with("shader cache impact")) else {
        return Vec::new();
    };
    let Some((_, rest)) = line.split_once(':') else { return Vec::new() };
    let rest = rest.trim();
    if !rest.to_ascii_lowercase().starts_with("none") {
        return Vec::new();
    }
    // the tags up to the explanation in brackets
    let rest = rest.split('(').next().unwrap_or("");
    rest.split(|c: char| c.is_whitespace() || c == ',')
        .filter(|t| {
            let mut c = t.chars();
            c.next() == Some('v')
                && c.next().is_some_and(|d| d.is_ascii_digit())
                && t.chars().all(|c| c.is_ascii_alphanumeric() || ".-+".contains(c))
        })
        .map(String::from)
        .collect()
}

/// "Built from: main at <sha>" of a BUILD.txt.
fn built_from_commit(build_txt: &str) -> Option<String> {
    let line = build_txt.lines().find(|l| l.trim_start().starts_with("Built from:"))?;
    let sha = line.split_whitespace().find(|t| t.len() >= 7 && t.chars().all(|c| c.is_ascii_hexdigit()))?;
    Some(sha.to_ascii_lowercase())
}

fn read_text(p: &Path) -> Option<String> {
    fs::read(p).ok().map(|b| String::from_utf8_lossy(&b).into_owned())
}

/// The larp installed in `install`, from BUILD.txt and BUILD-LOCAL.txt.
pub fn larp_id(install: &Path) -> LarpId {
    let build = read_text(&install.join("BUILD.txt")).unwrap_or_default();
    let local = read_text(&install.join("BUILD-LOCAL.txt")).and_then(|t| crate::source::parse_build_local(&t));
    let release = crate::source::parse_build_txt(&build);
    let commit = local
        .as_ref()
        .and_then(|l| l.commit.clone())
        .or_else(|| release.as_ref().and_then(|r| r.commit.clone()))
        .or_else(|| built_from_commit(&build))
        .map(|c| c.to_ascii_lowercase());
    LarpId { version: release.map(|r| r.tag), commit, local_build: local.is_some(), cache_same_as: cache_same_as(&build) }
}

/// The main GPU of this PC with its driver version (DXGI); empty fields when unknown.
pub fn detect_gpu() -> GpuId {
    #[cfg(windows)]
    {
        win::gpu().unwrap_or_default()
    }
    #[cfg(not(windows))]
    {
        crate::linux::main_gpu().map_or_else(GpuId::default, |g| GpuId {
            name: g.name,
            vendor_id: g.vendor_id,
            device_id: g.device_id,
            driver_raw: g.driver.clone(),
            driver: g.driver,
        })
    }
}

#[cfg(windows)]
mod win {
    use super::*;
    use windows::core::Interface;
    use windows::Win32::Graphics::Dxgi::{CreateDXGIFactory1, IDXGIDevice, IDXGIFactory1, DXGI_ADAPTER_FLAG_SOFTWARE};

    /// The non-software adapter with the most dedicated memory (as `hardware::detect`), with the
    /// version of its user-mode driver.
    pub fn gpu() -> Option<GpuId> {
        // SAFETY: plain DXGI calls on interfaces this function owns; the descriptions are
        // copied out before the interfaces are released.
        unsafe {
            let factory = CreateDXGIFactory1::<IDXGIFactory1>().ok()?;
            let mut best: Option<(u64, GpuId)> = None;
            let mut i = 0;
            while let Ok(adapter) = factory.EnumAdapters1(i) {
                i += 1;
                let Ok(desc) = adapter.GetDesc1() else { continue };
                if desc.Flags & DXGI_ADAPTER_FLAG_SOFTWARE.0 as u32 != 0 {
                    continue;
                }
                let vram = desc.DedicatedVideoMemory as u64;
                if best.as_ref().is_some_and(|(v, _)| *v >= vram) {
                    continue;
                }
                let end = desc.Description.iter().position(|&c| c == 0).unwrap_or(desc.Description.len());
                let name = String::from_utf16_lossy(&desc.Description[..end]).trim().to_string();
                let umd = adapter.CheckInterfaceSupport(&IDXGIDevice::IID).ok().map(|v| v as u64);
                let gpu = GpuId {
                    name,
                    vendor_id: desc.VendorId,
                    device_id: desc.DeviceId,
                    driver: umd.map(|u| driver_display(desc.VendorId, u)).unwrap_or_default(),
                    driver_raw: umd.map(driver_raw).unwrap_or_default(),
                };
                best = Some((vram, gpu));
            }
            best.map(|(_, g)| g)
        }
    }
}

// ---------------------------------------------------------------- compatibility

/// One thing that differs between a backup and this PC. `what`: `gpu`, `driver`, `larp`
/// (another larp version), `larp_build` (the same version, another state of an own build),
/// `larp_same_cache` (another version that shares the cache: fits), or `gpu_unknown`,
/// `driver_unknown`, `larp_unknown` (one side does not say).
#[derive(Serialize, Debug, Clone, PartialEq, Eq)]
pub struct Diff {
    pub what: &'static str,
    pub from: String,
    pub to: String,
}

#[derive(Serialize, Debug, Clone, PartialEq, Eq)]
pub struct Compat {
    /// Everything matches (a `larp_same_cache` note is fine).
    pub fits: bool,
    pub diffs: Vec<Diff>,
}

fn same_text(a: &str, b: &str) -> bool {
    a.trim().eq_ignore_ascii_case(b.trim())
}

fn short(c: &str) -> String {
    c.chars().take(7).collect()
}

/// What differs between the backup's GPU and larp (`bg`, `bl`) and this PC's (`cg`, `cl`).
pub fn compare(bg: &GpuId, bl: &LarpId, cg: &GpuId, cl: &LarpId) -> Compat {
    let mut diffs = Vec::new();
    let d = |what, from: &str, to: &str| Diff { what, from: from.to_string(), to: to.to_string() };
    // the GPU: by its PCI ids when both know them, else by name
    let ids = bg.vendor_id != 0 && cg.vendor_id != 0 && bg.device_id != 0 && cg.device_id != 0;
    if ids {
        if (bg.vendor_id, bg.device_id) != (cg.vendor_id, cg.device_id) {
            diffs.push(d("gpu", &bg.name, &cg.name));
        }
    } else if bg.name.trim().is_empty() || cg.name.trim().is_empty() {
        diffs.push(d("gpu_unknown", &bg.name, &cg.name));
    } else if !same_text(&bg.name, &cg.name) {
        diffs.push(d("gpu", &bg.name, &cg.name));
    }
    // the driver: its file version, shown as the vendor names it
    let shown = |g: &GpuId| if g.driver.is_empty() { g.driver_raw.clone() } else { g.driver.clone() };
    if bg.driver_raw.trim().is_empty() || cg.driver_raw.trim().is_empty() {
        diffs.push(d("driver_unknown", &shown(bg), &shown(cg)));
    } else if !same_text(&bg.driver_raw, &cg.driver_raw) {
        diffs.push(d("driver", &shown(bg), &shown(cg)));
    }
    // larp
    match (bl.version.as_deref(), cl.version.as_deref()) {
        (Some(b), Some(c)) if same_text(b, c) => {
            if let (Some(bc), Some(cc)) = (&bl.commit, &cl.commit) {
                if !bc.eq_ignore_ascii_case(cc) {
                    diffs.push(d("larp_build", &format!("{b} {}", short(bc)), &format!("{c} {}", short(cc))));
                }
            }
        }
        (Some(b), Some(c)) => {
            let shared = cl.cache_same_as.iter().any(|v| same_text(v, b)) || bl.cache_same_as.iter().any(|v| same_text(v, c));
            let release = !bl.local_build && !cl.local_build;
            diffs.push(d(if shared && release { "larp_same_cache" } else { "larp" }, b, c));
        }
        (b, c) => diffs.push(d("larp_unknown", b.unwrap_or(""), c.unwrap_or(""))),
    }
    let fits = diffs.iter().all(|d| d.what == "larp_same_cache");
    Compat { fits, diffs }
}

// ---------------------------------------------------------------- the folders

/// The size of one subfolder of the cache.
#[derive(Serialize, Debug, Clone, PartialEq, Eq)]
pub struct SubSize {
    pub name: &'static str,
    pub exists: bool,
    pub bytes: u64,
    pub files: u64,
}

fn real_dir(p: &Path) -> bool {
    fs::symlink_metadata(p).is_ok_and(|m| m.is_dir() && !m.file_type().is_symlink())
}

/// The files under `dir` as (`rel/…`, path, size); links are left out.
fn walk(dir: &Path, rel: &str, out: &mut Vec<(String, PathBuf, u64)>) {
    let Ok(rd) = fs::read_dir(dir) else { return };
    let mut entries: Vec<_> = rd.flatten().collect();
    entries.sort_by_key(|e| e.file_name());
    for e in entries {
        let Ok(ft) = e.file_type() else { continue };
        if ft.is_symlink() {
            continue;
        }
        let name = e.file_name().to_string_lossy().into_owned();
        let r = format!("{rel}/{name}");
        if ft.is_dir() {
            walk(&e.path(), &r, out);
        } else if ft.is_file() {
            let size = e.metadata().map(|m| m.len()).unwrap_or(0);
            out.push((r, e.path(), size));
        }
    }
}

/// Sums the files under `dir` without collecting them.
fn sum(dir: &Path, bytes: &mut u64, files: &mut u64) {
    let Ok(rd) = fs::read_dir(dir) else { return };
    for e in rd.flatten() {
        let Ok(ft) = e.file_type() else { continue };
        if ft.is_symlink() {
            continue;
        }
        if ft.is_dir() {
            sum(&e.path(), bytes, files);
        } else if ft.is_file() {
            *bytes += e.metadata().map(|m| m.len()).unwrap_or(0);
            *files += 1;
        }
    }
}

/// The size of each subfolder of `<install>\cache` (reads only).
pub fn sizes(install: &Path) -> Vec<SubSize> {
    let cache = larp_cache_dir(install);
    SUBDIRS
        .iter()
        .map(|name| {
            let p = cache.join(name);
            let exists = real_dir(&p) && !is_link(&cache);
            let (mut bytes, mut files) = (0, 0);
            if exists {
                sum(&p, &mut bytes, &mut files);
            }
            SubSize { name, exists, bytes, files }
        })
        .collect()
}

/// `parts` as known subfolders, each once, in `SUBDIRS` order.
pub fn normalize(parts: &[String]) -> Vec<&'static str> {
    SUBDIRS.iter().copied().filter(|s| parts.iter().any(|p| p == s)).collect()
}

/// The files of `parts` under `<install>\cache` as (zip entry, path, size), and the ones left
/// out because their name is no portable path (`safe_rel`).
pub fn collect(install: &Path, parts: &[&str]) -> (Vec<(String, PathBuf, u64)>, Vec<String>) {
    let cache = larp_cache_dir(install);
    let mut found = Vec::new();
    for sub in parts {
        let p = cache.join(sub);
        if real_dir(&p) {
            walk(&p, sub, &mut found);
        }
    }
    let (ok, bad): (Vec<_>, Vec<_>) = found.into_iter().partition(|(r, _, _)| safe_rel(r));
    (ok, bad.into_iter().map(|(r, _, _)| r).collect())
}

/// The archive's size for `files` (entry, size): the data plus headers and the manifest line
/// of each entry.
pub fn estimate(files: &[(String, u64)]) -> u64 {
    files.iter().map(|(n, s)| s + 3 * n.len() as u64 + 160).sum::<u64>() + 64 * 1024
}

// ---------------------------------------------------------------- free space

/// `bytes` plus a reserve of 10 %.
pub fn need_with_margin(bytes: u64) -> u64 {
    bytes.saturating_add(bytes / 10)
}

/// Whether `free` bytes hold `need`; unknown free space does not refuse.
pub fn space_ok(need: u64, free: Option<u64>) -> bool {
    free.is_none_or(|f| f >= need)
}

/// The free bytes on the volume of `dir` (its nearest existing folder); None when unknown.
pub fn free_bytes(dir: &Path) -> Option<u64> {
    #[cfg(test)]
    if let Some(v) = hooks::FREE.with(|c| c.get()) {
        return Some(v);
    }
    let dir = dir.ancestors().find(|a| a.is_dir())?;
    #[cfg(windows)]
    {
        use std::os::windows::ffi::OsStrExt;
        use windows::core::PCWSTR;
        use windows::Win32::Storage::FileSystem::GetDiskFreeSpaceExW;
        let wide: Vec<u16> = dir.as_os_str().encode_wide().chain(std::iter::once(0)).collect();
        let mut free = 0u64;
        // SAFETY: `wide` is NUL-terminated and outlives the call; `free` is a valid out pointer.
        unsafe { GetDiskFreeSpaceExW(PCWSTR(wide.as_ptr()), Some(&mut free), None, None) }.ok()?;
        Some(free)
    }
    #[cfg(not(windows))]
    {
        crate::linux::free_bytes(dir)
    }
}

/// Err `err.cache_space` unless the volume of `dir` has `bytes` + 10 % free.
pub fn check_space(lang: &str, dir: &Path, bytes: u64) -> Result<(), String> {
    let need = need_with_margin(bytes);
    let free = free_bytes(dir);
    if space_ok(need, free) {
        return Ok(());
    }
    Err(trf(
        lang,
        "err.cache_space",
        &[("p", &dir.display().to_string()), ("need", &fmt_size(need)), ("free", &fmt_size(free.unwrap_or(0)))],
    ))
}

// ---------------------------------------------------------------- names

/// `s` as a part of a file name: letters, digits and dots, anything else one `-`, at most
/// `max` characters, never empty (`unknown`).
pub fn sanitize_part(s: &str, max: usize) -> String {
    let mut out = String::new();
    for c in s.chars() {
        if c.is_ascii_alphanumeric() || c == '.' {
            out.push(c);
        } else if !out.ends_with('-') {
            out.push('-');
        }
    }
    let cut: String = out.chars().take(max).collect();
    let cut = cut.trim_matches(|c| c == '-' || c == '.').to_string();
    if cut.is_empty() {
        "unknown".into()
    } else {
        cut
    }
}

/// The GPU's name without the vendor in front ("NVIDIA GeForce RTX 5080" → "GeForce RTX 5080").
fn short_gpu(name: &str) -> &str {
    let n = name.trim();
    for v in ["NVIDIA ", "AMD ", "Intel(R) ", "Intel "] {
        if n.len() > v.len() && n[..v.len()].eq_ignore_ascii_case(v) {
            return &n[v.len()..];
        }
    }
    n
}

/// `larp-cache-<gpu>-<driver>-<larp version>-<day>.zip`, every part sanitized.
pub fn default_name(gpu: &GpuId, larp: &LarpId, day: &str) -> String {
    let version = larp.version.clone().or_else(|| larp.commit.as_deref().map(short)).unwrap_or_default();
    let driver = if gpu.driver.is_empty() { &gpu.driver_raw } else { &gpu.driver };
    format!(
        "{NAME_PREFIX}{}-{}-{}-{}.zip",
        sanitize_part(short_gpu(&gpu.name), 40),
        sanitize_part(driver, 20),
        sanitize_part(&version, 30),
        sanitize_part(day, 10)
    )
}

/// Whether `name` looks like a cache backup's file name (`default_name`): the prefix, `.zip`,
/// only letters, digits, `.`, `-` and `_`.
pub fn is_cache_name(name: &str) -> bool {
    name.len() <= 180
        && name.starts_with(NAME_PREFIX)
        && name.ends_with(".zip")
        && name.len() > NAME_PREFIX.len() + 4
        && name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'.' || b == b'-' || b == b'_')
}

// ---------------------------------------------------------------- progress

/// What a backup or restore reports to, and its cancel flag.
pub struct Progress<'a> {
    pub cancel: &'a AtomicBool,
    /// (bytes done, bytes in all); called at most every 200 ms and once at the end.
    pub report: &'a dyn Fn(u64, u64),
}

struct Meter<'a, 'b> {
    p: &'a Progress<'b>,
    done: u64,
    total: u64,
    last: Instant,
}

impl<'a, 'b> Meter<'a, 'b> {
    fn new(p: &'a Progress<'b>, total: u64) -> Self {
        (p.report)(0, total);
        Meter { p, done: 0, total, last: Instant::now() }
    }

    fn add(&mut self, n: u64) {
        self.done += n;
        if self.last.elapsed() >= REPORT_EVERY {
            self.last = Instant::now();
            (self.p.report)(self.done, self.total.max(self.done));
        }
    }

    fn cancelled(&self) -> bool {
        self.p.cancel.load(Ordering::SeqCst)
    }

    fn finish(&self) {
        (self.p.report)(self.done, self.total.max(self.done));
    }
}

// ---------------------------------------------------------------- the manifest

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Eq)]
pub struct CacheFile {
    /// The zip entry: `<sub>/<rel>`, `/`-separated.
    pub path: String,
    pub size: u64,
    pub crc32: u32,
}

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Eq)]
pub struct CacheManifest {
    pub kind: String,
    pub format: u32,
    /// The launcher version that wrote it.
    pub launcher: String,
    /// Local time, `YYYY-MM-DDTHH:MM:SS`.
    pub created: String,
    pub larp: LarpId,
    pub gpu: GpuId,
    /// The subfolders it holds.
    pub parts: Vec<String>,
    /// The bytes of all files.
    pub total: u64,
    pub files: Vec<CacheFile>,
}

impl CacheManifest {
    /// The bytes and files of the subfolder `sub`.
    pub fn part_size(&self, sub: &str) -> (u64, u64) {
        self.files.iter().filter(|f| part_of(&f.path) == Some(sub)).fold((0, 0), |(b, n), f| (b + f.size, n + 1))
    }
}

/// The subfolder of a zip entry name.
fn part_of(name: &str) -> Option<&str> {
    name.split_once('/').map(|(p, _)| p)
}

/// The manifest of a backup written now.
pub fn new_manifest(gpu: &GpuId, larp: &LarpId, created: &str, parts: &[&str], files: Vec<CacheFile>) -> CacheManifest {
    CacheManifest {
        kind: KIND.into(),
        format: FORMAT,
        launcher: env!("CARGO_PKG_VERSION").into(),
        created: created.into(),
        larp: larp.clone(),
        gpu: gpu.clone(),
        parts: parts.iter().map(|s| s.to_string()).collect(),
        total: files.iter().map(|f| f.size).sum(),
        files,
    }
}

/// Parses and checks a manifest: our kind, a format this launcher reads, known subfolders
/// (each once), and files that are safe relative paths under them, each once.
pub fn parse_manifest(lang: &str, bytes: &[u8]) -> Result<CacheManifest, String> {
    let m: CacheManifest = serde_json::from_slice(bytes).map_err(|e| trf(lang, "err.cache_invalid", &[("e", &e.to_string())]))?;
    if m.kind != KIND {
        return Err(trf(lang, "err.cache_invalid", &[("e", &format!("kind {:?}", m.kind))]));
    }
    if m.format == 0 || m.format > FORMAT {
        return Err(trf(lang, "err.cache_format", &[("v", &m.format.to_string())]));
    }
    let mut parts = BTreeSet::new();
    for p in &m.parts {
        if !SUBDIRS.contains(&p.as_str()) || !parts.insert(p.as_str()) {
            return Err(trf(lang, "err.cache_entry", &[("name", p)]));
        }
    }
    if m.files.len() > MAX_FILES {
        return Err(trf(lang, "err.cache_invalid", &[("e", &format!("{} files", m.files.len()))]));
    }
    let mut seen = BTreeSet::new();
    for f in &m.files {
        let ok = safe_rel(&f.path) && part_of(&f.path).is_some_and(|p| parts.contains(p)) && f.path.split('/').count() >= 2;
        if !ok || !seen.insert(f.path.to_lowercase()) || f.path == MANIFEST_FILE {
            return Err(trf(lang, "err.cache_entry", &[("name", &f.path)]));
        }
    }
    Ok(m)
}

// ---------------------------------------------------------------- writing

/// Whether a file of `size` bytes needs zip64 headers.
pub fn needs_zip64(size: u64) -> bool {
    size >= ZIP64_LIMIT
}

fn entry_options(size: u64) -> zip::write::SimpleFileOptions {
    #[allow(unused_mut)]
    let mut zip64 = needs_zip64(size);
    #[cfg(test)]
    {
        zip64 |= hooks::FORCE_ZIP64.with(|c| c.get());
    }
    zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Stored).large_file(zip64)
}

fn werr(lang: &str, p: &Path, e: &dyn std::fmt::Display) -> String {
    trf(lang, "err.write_file", &[("file", &p.display().to_string()), ("e", &e.to_string())])
}

fn rerr(lang: &str, p: &Path, e: &dyn std::fmt::Display) -> String {
    trf(lang, "err.read_file", &[("file", &p.display().to_string()), ("e", &e.to_string())])
}

fn cancelled(lang: &str) -> String {
    tr(lang, "err.cache_cancelled").to_string()
}

/// `<path><suffix>`.
fn with_suffix(path: &Path, suffix: &str) -> PathBuf {
    let mut s = path.as_os_str().to_os_string();
    s.push(suffix);
    PathBuf::from(s)
}

#[derive(Debug, Clone)]
pub struct BackupOutcome {
    pub manifest: CacheManifest,
    /// Files left out: their name is no portable path.
    pub skipped: Vec<String>,
    /// The archive's size.
    pub bytes: u64,
}

/// Writes the cache backup of `parts` of `install` to `dest` (`<dest>.part` first, renamed once
/// complete), with progress and cancel. Checks the free space at `dest` first.
#[allow(clippy::too_many_arguments)]
pub fn backup(
    lang: &str,
    install: &Path,
    parts: &[String],
    gpu: &GpuId,
    larp: &LarpId,
    created: &str,
    dest: &Path,
    progress: &Progress,
) -> Result<BackupOutcome, String> {
    let parts = normalize(parts);
    if parts.is_empty() {
        return Err(tr(lang, "err.cache_none_chosen").to_string());
    }
    let cache = larp_cache_dir(install);
    if is_link(&cache) {
        return Err(trf(lang, "err.cache_link", &[("p", &cache.display().to_string())]));
    }
    let (files, skipped) = collect(install, &parts);
    if files.is_empty() {
        return Err(tr(lang, "err.cache_empty").to_string());
    }
    let sized: Vec<(String, u64)> = files.iter().map(|(n, _, s)| (n.clone(), *s)).collect();
    let dir = dest.parent().filter(|d| !d.as_os_str().is_empty()).unwrap_or(Path::new("."));
    check_space(lang, dir, estimate(&sized))?;
    fs::create_dir_all(dir).map_err(|e| werr(lang, dir, &e))?;
    let tmp = with_suffix(dest, ".part");
    let total: u64 = sized.iter().map(|(_, s)| s).sum();
    let written = (|| -> Result<CacheManifest, String> {
        let file = fs::File::create(&tmp).map_err(|e| werr(lang, &tmp, &e))?;
        let mut w = zip::ZipWriter::new(BufWriter::with_capacity(BUF, file));
        let mut meter = Meter::new(progress, total);
        let mut entries = Vec::with_capacity(files.len());
        let mut buf = vec![0u8; BUF];
        for (name, path, size) in &files {
            if meter.cancelled() {
                return Err(cancelled(lang));
            }
            let mut src = fs::File::open(path).map_err(|e| rerr(lang, path, &e))?;
            // a file that grew past 4 GiB since the scan still gets zip64
            let now = src.metadata().map(|m| m.len()).unwrap_or(*size);
            w.start_file(name.as_str(), entry_options(now.max(*size))).map_err(|e| werr(lang, &tmp, &e))?;
            let mut crc = crc32fast::Hasher::new();
            let mut n = 0u64;
            loop {
                let k = src.read(&mut buf).map_err(|e| rerr(lang, path, &e))?;
                if k == 0 {
                    break;
                }
                crc.update(&buf[..k]);
                w.write_all(&buf[..k]).map_err(|e| werr(lang, &tmp, &e))?;
                n += k as u64;
                meter.add(k as u64);
                if meter.cancelled() {
                    return Err(cancelled(lang));
                }
            }
            entries.push(CacheFile { path: name.clone(), size: n, crc32: crc.finalize() });
        }
        let manifest = new_manifest(gpu, larp, created, &parts, entries);
        let json = serde_json::to_vec(&manifest).map_err(|e| werr(lang, &tmp, &e))?;
        let opt = zip::write::SimpleFileOptions::default()
            .compression_method(zip::CompressionMethod::Deflated)
            .large_file(json.len() as u64 >= ZIP64_LIMIT);
        w.start_file(MANIFEST_FILE, opt).map_err(|e| werr(lang, &tmp, &e))?;
        w.write_all(&json).map_err(|e| werr(lang, &tmp, &e))?;
        let buf = w.finish().map_err(|e| werr(lang, &tmp, &e))?;
        let file = buf.into_inner().map_err(|e| werr(lang, &tmp, &e.error()))?;
        file.sync_all().map_err(|e| werr(lang, &tmp, &e))?;
        meter.finish();
        Ok(manifest)
    })();
    match written {
        Ok(manifest) => {
            if dest.exists() {
                let _ = fs::remove_file(dest);
            }
            fs::rename(&tmp, dest).map_err(|e| {
                let _ = fs::remove_file(&tmp);
                werr(lang, dest, &e)
            })?;
            let bytes = fs::metadata(dest).map(|m| m.len()).unwrap_or(0);
            Ok(BackupOutcome { manifest, skipped, bytes })
        }
        Err(e) => {
            let _ = fs::remove_file(&tmp);
            Err(e)
        }
    }
}

// ---------------------------------------------------------------- reading

type Archive = zip::ZipArchive<BufReader<fs::File>>;

fn open_zip(lang: &str, path: &Path) -> Result<Archive, String> {
    let f = fs::File::open(path).map_err(|e| rerr(lang, path, &e))?;
    if !f.metadata().map_err(|e| rerr(lang, path, &e))?.is_file() {
        return Err(trf(lang, "err.cache_invalid", &[("e", &path.display().to_string())]));
    }
    zip::ZipArchive::new(BufReader::with_capacity(BUF, f)).map_err(|e| trf(lang, "err.cache_invalid", &[("e", &e.to_string())]))
}

fn read_manifest_entry(lang: &str, archive: &mut Archive) -> Result<CacheManifest, String> {
    if archive.index_for_name(MANIFEST_FILE).is_none() {
        return Err(trf(lang, "err.cache_invalid", &[("e", MANIFEST_FILE)]));
    }
    let entry = archive.by_name(MANIFEST_FILE).map_err(|e| trf(lang, "err.cache_invalid", &[("e", &e.to_string())]))?;
    if entry.size() > MAX_MANIFEST {
        return Err(trf(lang, "err.cache_invalid", &[("e", MANIFEST_FILE)]));
    }
    let mut bytes = Vec::new();
    entry.take(MAX_MANIFEST + 1).read_to_end(&mut bytes).map_err(|e| trf(lang, "err.cache_invalid", &[("e", &e.to_string())]))?;
    parse_manifest(lang, &bytes)
}

/// Opens the cache backup `path` and checks it against its manifest (`parse_manifest`): no
/// link, no folder or file outside the manifest's list, every listed file there with the same
/// size and CRC32 in the zip's directory. Reads the directory only, not the data (the restore
/// checks that as it extracts).
pub fn read_backup(lang: &str, path: &Path) -> Result<CacheManifest, String> {
    let mut archive = open_zip(lang, path)?;
    let m = read_manifest_entry(lang, &mut archive)?;
    let listed: BTreeMap<&str, &CacheFile> = m.files.iter().map(|f| (f.path.as_str(), f)).collect();
    let mut seen = BTreeSet::new();
    for i in 0..archive.len() {
        let f = archive.by_index_raw(i).map_err(|e| trf(lang, "err.cache_invalid", &[("e", &e.to_string())]))?;
        let name = f.name().to_string();
        let link = f.is_symlink() || f.unix_mode().is_some_and(|m| m & 0o170000 == 0o120000);
        if link {
            return Err(trf(lang, "err.cache_entry", &[("name", &name)]));
        }
        if f.is_dir() {
            let dir = name.trim_end_matches('/');
            if !safe_rel(dir) || part_of(&format!("{dir}/")).is_none_or(|p| !m.parts.iter().any(|x| x == p)) {
                return Err(trf(lang, "err.cache_entry", &[("name", &name)]));
            }
            continue;
        }
        if name == MANIFEST_FILE {
            continue;
        }
        let Some(want) = listed.get(name.as_str()) else {
            return Err(trf(lang, "err.cache_entry", &[("name", &name)]));
        };
        if !seen.insert(name.clone()) {
            return Err(trf(lang, "err.cache_entry", &[("name", &name)]));
        }
        if f.size() != want.size || f.crc32() != want.crc32 {
            return Err(trf(lang, "err.cache_crc", &[("name", &name)]));
        }
    }
    if let Some(missing) = m.files.iter().find(|f| !seen.contains(&f.path)) {
        return Err(trf(lang, "err.cache_missing", &[("name", &missing.path)]));
    }
    Ok(m)
}

// ---------------------------------------------------------------- preview

#[derive(Serialize, Debug, Clone, PartialEq, Eq)]
pub struct PartInfo {
    pub name: String,
    pub bytes: u64,
    pub files: u64,
}

/// What a restore of a cache backup would do, for the card's preview.
#[derive(Serialize, Debug, Clone, PartialEq, Eq)]
pub struct Preview {
    pub created: String,
    pub launcher: String,
    pub gpu: GpuId,
    pub larp: LarpId,
    pub current_gpu: GpuId,
    pub current_larp: LarpId,
    pub compat: Compat,
    pub parts: Vec<PartInfo>,
    pub total: u64,
    /// Free bytes where the cache goes; None when unknown.
    pub free: Option<u64>,
}

/// Checks the backup `path` (`read_backup`) and compares it with this PC.
pub fn preview(lang: &str, path: &Path, install: &Path, gpu: &GpuId, larp: &LarpId) -> Result<Preview, String> {
    let m = read_backup(lang, path)?;
    let parts = m
        .parts
        .iter()
        .map(|p| {
            let (bytes, files) = m.part_size(p);
            PartInfo { name: p.clone(), bytes, files }
        })
        .collect();
    Ok(Preview {
        compat: compare(&m.gpu, &m.larp, gpu, larp),
        created: m.created,
        launcher: m.launcher,
        gpu: m.gpu,
        larp: m.larp,
        current_gpu: gpu.clone(),
        current_larp: larp.clone(),
        parts,
        total: m.total,
        free: free_bytes(&larp_cache_dir(install)),
    })
}

// ---------------------------------------------------------------- restore

#[derive(Debug, Clone)]
pub struct RestoreOutcome {
    pub files: usize,
    pub bytes: u64,
    pub parts: Vec<String>,
}

fn join_rel(base: &Path, rel: &str) -> PathBuf {
    let mut p = base.to_path_buf();
    for part in rel.split('/') {
        p.push(part);
    }
    p
}

fn move_back(aside: &Path, target: &Path) -> std::io::Result<()> {
    #[cfg(test)]
    if hooks::FAIL_MOVE_BACK.with(|c| c.get()) {
        return Err(std::io::Error::other("injected failure"));
    }
    fs::rename(aside, target)
}

/// `<install>\cache.pre-restore-<stamp>`, or `-2`, … when taken.
fn fresh_aside(install: &Path, stamp: &str) -> PathBuf {
    // beside the cache, so that moving it aside stays on one volume
    let cache = larp_cache_dir(install);
    let parent = cache.parent().unwrap_or(install);
    let mut p = parent.join(format!("{ASIDE_PREFIX}{stamp}"));
    let mut n = 2;
    while p.exists() {
        p = parent.join(format!("{ASIDE_PREFIX}{stamp}-{n}"));
        n += 1;
    }
    p
}

/// Restores the subfolders `want` of the cache backup `zip` into `<install>\cache` (see the
/// module docs), with progress and cancel. Subfolders not chosen stay as they are.
pub fn restore(
    lang: &str,
    zip: &Path,
    install: &Path,
    want: &[String],
    stamp: &str,
    progress: &Progress,
) -> Result<RestoreOutcome, String> {
    let m = read_backup(lang, zip)?;
    let chosen: Vec<&'static str> = normalize(want).into_iter().filter(|s| m.parts.iter().any(|p| p == s)).collect();
    if chosen.is_empty() {
        return Err(tr(lang, "err.cache_none_chosen").to_string());
    }
    let cache = larp_cache_dir(install);
    for p in std::iter::once(cache.clone()).chain(chosen.iter().map(|s| cache.join(s))) {
        if is_link(&p) {
            return Err(trf(lang, "err.cache_link", &[("p", &p.display().to_string())]));
        }
    }
    let files: Vec<&CacheFile> = m.files.iter().filter(|f| part_of(&f.path).is_some_and(|p| chosen.contains(&p))).collect();
    let bytes: u64 = files.iter().map(|f| f.size).sum();
    fs::create_dir_all(&cache).map_err(|e| werr(lang, &cache, &e))?;
    check_space(lang, &cache, bytes)?;
    let aside = fresh_aside(install, stamp);
    fs::create_dir(&aside).map_err(|e| werr(lang, &aside, &e))?;
    let existed: Vec<&str> = chosen.iter().copied().filter(|s| fs::symlink_metadata(cache.join(s)).is_ok()).collect();
    let mut moved: Vec<&str> = Vec::new();
    let result = (|| -> Result<(), String> {
        for sub in &chosen {
            let from = cache.join(sub);
            if fs::symlink_metadata(&from).is_ok() {
                fs::rename(&from, aside.join(sub)).map_err(|e| werr(lang, &from, &e))?;
                moved.push(sub);
            }
        }
        let mut archive = open_zip(lang, zip)?;
        let mut meter = Meter::new(progress, bytes);
        let mut buf = vec![0u8; BUF];
        for (i, f) in files.iter().enumerate() {
            #[cfg(test)]
            if hooks::FAIL_AT_FILE.with(|c| c.get()) == Some(i) {
                return Err("injected failure".to_string());
            }
            let _ = i;
            if meter.cancelled() {
                return Err(cancelled(lang));
            }
            let target = join_rel(&cache, &f.path);
            if let Some(dir) = target.parent() {
                fs::create_dir_all(dir).map_err(|e| werr(lang, dir, &e))?;
            }
            let mut entry = archive.by_name(&f.path).map_err(|e| trf(lang, "err.cache_invalid", &[("e", &e.to_string())]))?;
            let mut out = BufWriter::with_capacity(BUF, fs::File::create(&target).map_err(|e| werr(lang, &target, &e))?);
            let mut crc = crc32fast::Hasher::new();
            let mut n = 0u64;
            loop {
                // the zip reader checks the entry's CRC32 when it reaches its end
                let k = entry.read(&mut buf).map_err(|_| trf(lang, "err.cache_crc", &[("name", &f.path)]))?;
                if k == 0 {
                    break;
                }
                crc.update(&buf[..k]);
                out.write_all(&buf[..k]).map_err(|e| werr(lang, &target, &e))?;
                n += k as u64;
                meter.add(k as u64);
                if meter.cancelled() {
                    return Err(cancelled(lang));
                }
            }
            out.flush().map_err(|e| werr(lang, &target, &e))?;
            if n != f.size || crc.finalize() != f.crc32 {
                return Err(trf(lang, "err.cache_crc", &[("name", &f.path)]));
            }
        }
        meter.finish();
        Ok(())
    })();
    match result {
        Ok(()) => {
            let _ = fs::remove_dir_all(&aside);
            Ok(RestoreOutcome { files: files.len(), bytes, parts: chosen.iter().map(|s| s.to_string()).collect() })
        }
        Err(e) => {
            // back as it was: what was written goes, the old folders come back
            // (a folder that was there but could not be moved aside was not written to)
            for sub in chosen.iter().filter(|s| moved.contains(s) || !existed.contains(s)) {
                let _ = fs::remove_dir_all(cache.join(sub));
            }
            let mut stuck = false;
            for sub in &moved {
                if move_back(&aside.join(sub), &cache.join(sub)).is_err() {
                    stuck = true;
                }
            }
            if stuck {
                return Err(trf(lang, "err.cache_rollback", &[("e", &e), ("p", &aside.display().to_string())]));
            }
            let _ = fs::remove_dir_all(&aside);
            Err(trf(lang, "err.cache_restored", &[("e", &e)]))
        }
    }
}

// ---------------------------------------------------------------- copy into another installation

/// `<install>\cache.copy-part`: a copy into this installation's cache in progress. larp never
/// reads it; the finished subfolders are renamed into `cache\` only once complete.
pub const COPY_TMP: &str = "cache.copy-part";
/// The subfolders a copy into a new installation takes: the two that take long to build again
/// (`dstorage` and `images` fill again quickly and are large).
pub const COPY_PARTS: [&str; 2] = DEFAULT_PARTS;

/// The driver (DXGI user-mode version) of one of larp's native pipeline blob folders,
/// `blobs-windows-v1-<adapter>-<driver as 16 hex digits>-<mode>`; None for any other name
/// (Wine's `blobs`, `blobs-pix`, `blobs-<host>`, the lists beside them).
pub fn blob_dir_driver(name: &str) -> Option<u64> {
    let rest = name.strip_prefix("blobs-windows-v1-")?;
    let mut it = rest.split('-');
    let (adapter, driver, mode) = (it.next()?, it.next()?, it.next()?);
    if it.next().is_some() || adapter.is_empty() || mode.is_empty() || driver.len() != 16 {
        return None;
    }
    u64::from_str_radix(driver, 16).ok().filter(|&d| d != 0)
}

/// The drivers larp's native pipeline blob folders under `<install>\cache\pipelines` were made
/// with, each once, sorted.
pub fn blob_drivers(install: &Path) -> Vec<u64> {
    let dir = larp_cache_dir(install).join("pipelines");
    let mut out: Vec<u64> = fs::read_dir(&dir)
        .into_iter()
        .flatten()
        .flatten()
        .filter(|e| e.file_type().is_ok_and(|t| t.is_dir()))
        .filter_map(|e| blob_dir_driver(&e.file_name().to_string_lossy()))
        .collect();
    out.sort_unstable();
    out.dedup();
    out
}

/// Whether a cache with pipeline blobs for `recorded` drivers helps on `gpu`.
#[derive(Serialize, Debug, Clone, PartialEq, Eq)]
pub struct DriverCheck {
    /// No blob folder says otherwise: none recorded, this PC's driver unknown, or one of them
    /// is for this PC's driver.
    pub fits: bool,
    /// The recorded drivers as the vendor names them.
    pub recorded: Vec<String>,
    /// This PC's driver as the vendor names it (empty unknown).
    pub current: String,
}

/// The driver of `gpu` as a 64-bit user-mode version (from `driver_raw`, `a.b.c.d`).
fn gpu_umd(gpu: &GpuId) -> Option<u64> {
    let p: Vec<u64> = gpu.driver_raw.trim().split('.').map(|x| x.parse::<u16>().ok().map(u64::from)).collect::<Option<_>>()?;
    (p.len() == 4).then(|| (p[0] << 48) | (p[1] << 32) | (p[2] << 16) | p[3]).filter(|&v| v != 0)
}

pub fn driver_check(recorded: &[u64], gpu: &GpuId) -> DriverCheck {
    let current = gpu_umd(gpu);
    DriverCheck {
        fits: recorded.is_empty() || current.is_none_or(|c| recorded.contains(&c)),
        recorded: recorded.iter().map(|&d| driver_display(gpu.vendor_id, d)).collect(),
        current: if gpu.driver.is_empty() { gpu.driver_raw.clone() } else { gpu.driver.clone() },
    }
}

/// Why a copy of `from`'s cache into an installation with `to_larp` would be useless on `gpu`:
/// its pipeline blobs are all for another driver (`driver`), or the larp versions do not share
/// the cache (`larp`, `larp_build`, `larp_unknown`, see `compare`). None: it fits.
pub fn copy_blocker(from: &Path, gpu: &GpuId, from_larp: &LarpId, to_larp: &LarpId) -> Option<Diff> {
    let d = driver_check(&blob_drivers(from), gpu);
    if !d.fits {
        return Some(Diff { what: "driver", from: d.recorded.join(", "), to: d.current });
    }
    // the same PC on both sides: only larp can differ
    compare(gpu, from_larp, gpu, to_larp).diffs.into_iter().find(|x| x.what != "larp_same_cache")
}

/// The files a copy of `from`'s cache takes (`COPY_PARTS`, as `collect`), without the native
/// blob folders of a driver other than `gpu`'s (larp would never read them again).
pub fn copy_plan(from: &Path, gpu: &GpuId) -> Vec<(String, PathBuf, u64)> {
    let current = gpu_umd(gpu);
    let (files, _) = collect(from, &COPY_PARTS);
    files
        .into_iter()
        .filter(|(rel, _, _)| {
            let mut it = rel.split('/');
            let (sub, dir) = (it.next(), it.next());
            let other_driver = sub == Some("pipelines")
                && it.next().is_some()
                && dir.and_then(blob_dir_driver).is_some_and(|d| current.is_some_and(|c| c != d));
            !other_driver
        })
        .collect()
}

/// What a copy did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CopyOutcome {
    pub files: usize,
    pub bytes: u64,
    /// The subfolders copied.
    pub parts: Vec<String>,
    /// Subfolders the target had already (not empty): left as they were.
    pub kept: Vec<String>,
}

fn has_entries(p: &Path) -> bool {
    fs::read_dir(p).is_ok_and(|mut rd| rd.next().is_some())
}

/// Copies the shader and pipeline cache of the installation `from` into the installation `to`
/// (`copy_plan`), with progress and cancel: into `<to>\cache.copy-part\` first, each subfolder
/// renamed into `<to>\cache\` only once all files are there, so larp never sees half a cache;
/// a failure or a cancel removes what was written. Subfolders `to` has already stay untouched.
/// Checks the free space at `to` first (size + 10 %).
pub fn copy_cache(lang: &str, from: &Path, to: &Path, gpu: &GpuId, progress: &Progress) -> Result<CopyOutcome, String> {
    let (src, dst) = (larp_cache_dir(from), larp_cache_dir(to));
    for p in std::iter::once(src.clone()).chain(std::iter::once(dst.clone())).chain(COPY_PARTS.iter().map(|s| dst.join(s))) {
        if is_link(&p) {
            return Err(trf(lang, "err.cache_link", &[("p", &p.display().to_string())]));
        }
    }
    let plan = copy_plan(from, gpu);
    if plan.is_empty() {
        return Err(tr(lang, "err.cache_empty").to_string());
    }
    let kept: Vec<&str> = COPY_PARTS.iter().copied().filter(|s| has_entries(&dst.join(s))).collect();
    let files: Vec<_> = plan.into_iter().filter(|(rel, _, _)| part_of(rel).is_some_and(|p| !kept.contains(&p))).collect();
    let parts: Vec<&str> = COPY_PARTS.iter().copied().filter(|s| files.iter().any(|(r, _, _)| part_of(r) == Some(*s))).collect();
    let kept: Vec<String> = kept.iter().map(|s| s.to_string()).collect();
    if files.is_empty() {
        return Ok(CopyOutcome { files: 0, bytes: 0, parts: Vec::new(), kept });
    }
    let bytes: u64 = files.iter().map(|(_, _, s)| s).sum();
    let tmp = to.join(COPY_TMP);
    if is_link(&tmp) {
        return Err(trf(lang, "err.cache_link", &[("p", &tmp.display().to_string())]));
    }
    // left over from a copy that was killed
    if tmp.exists() {
        fs::remove_dir_all(&tmp).map_err(|e| werr(lang, &tmp, &e))?;
    }
    check_space(lang, to, bytes)?;
    let mut placed: Vec<&str> = Vec::new();
    let result = (|| -> Result<u64, String> {
        fs::create_dir_all(&tmp).map_err(|e| werr(lang, &tmp, &e))?;
        let mut meter = Meter::new(progress, bytes);
        let mut buf = vec![0u8; BUF];
        let mut done = 0u64;
        for (i, (rel, path, _)) in files.iter().enumerate() {
            #[cfg(test)]
            if hooks::FAIL_AT_FILE.with(|c| c.get()) == Some(i) {
                return Err("injected failure".to_string());
            }
            let _ = i;
            if meter.cancelled() {
                return Err(cancelled(lang));
            }
            let target = join_rel(&tmp, rel);
            if let Some(dir) = target.parent() {
                fs::create_dir_all(dir).map_err(|e| werr(lang, dir, &e))?;
            }
            let mut input = fs::File::open(path).map_err(|e| rerr(lang, path, &e))?;
            let mut out = BufWriter::with_capacity(BUF, fs::File::create(&target).map_err(|e| werr(lang, &target, &e))?);
            loop {
                let k = input.read(&mut buf).map_err(|e| rerr(lang, path, &e))?;
                if k == 0 {
                    break;
                }
                out.write_all(&buf[..k]).map_err(|e| werr(lang, &target, &e))?;
                done += k as u64;
                meter.add(k as u64);
                if meter.cancelled() {
                    return Err(cancelled(lang));
                }
            }
            let file = out.into_inner().map_err(|e| werr(lang, &target, &e.error()))?;
            file.sync_all().map_err(|e| werr(lang, &target, &e))?;
        }
        meter.finish();
        // all there: each subfolder into place in one rename
        fs::create_dir_all(&dst).map_err(|e| werr(lang, &dst, &e))?;
        for sub in &parts {
            let target = dst.join(sub);
            // an empty folder of that name (checked above) makes way
            if fs::symlink_metadata(&target).is_ok() {
                fs::remove_dir(&target).map_err(|e| werr(lang, &target, &e))?;
            }
            fs::rename(tmp.join(sub), &target).map_err(|e| werr(lang, &target, &e))?;
            placed.push(sub);
        }
        Ok(done)
    })();
    let _ = fs::remove_dir_all(&tmp);
    match result {
        Ok(done) => Ok(CopyOutcome { files: files.len(), bytes: done, parts: parts.iter().map(|s| s.to_string()).collect(), kept }),
        Err(e) => {
            // all or nothing: a subfolder already placed goes again
            for sub in &placed {
                let _ = fs::remove_dir_all(dst.join(sub));
            }
            Err(e)
        }
    }
}

#[cfg(test)]
#[path = "cachebackup_tests.rs"]
mod tests;
