//! Debug mode: PLAY starts larp with its own diagnostic switches (only `LARP_*` variables larp
//! reads, see `OPTIONS`), the launcher notes the session's start and end, and afterwards a
//! "Debug-Paket" zip holds what a bug report or a PR's evidence needs: the session's logs,
//! larp's frame lines summed up (FPS, frame-time p99, VRAM), system facts, versions, settings
//! files and the screenshots taken during the session. User and computer names are masked
//! (`aihelp::redact`). `report.md` follows the PR template's "Before / After Evidence" and
//! "Tested on hardware" parts, ready to paste.
//!
//! State: `<larp>\logs\launcher-debug.json` (the switch, the options, the last session); the
//! session's copies (play.log, captured frames) in `<larp>\logs\debug\`. `logs\` is user data:
//! an install never writes there.

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::io::Write;
use std::path::{Path, PathBuf};

/// The state file, in `<larp>\logs`.
pub const STATE_FILE: &str = "launcher-debug.json";
/// The session's copies, in `<larp>\logs`.
pub const DEBUG_DIR: &str = "debug";
/// Where `LARP_CAPTURE` writes its frames, in `DEBUG_DIR`.
pub const CAPTURE_DIR: &str = "capture";
/// Seconds of leeway around a session for file times (FAT and network drives round to 2 s).
pub const TIME_SLACK: u64 = 2;
/// Text files larger than this are taken from their end only.
pub const TEXT_MAX_BYTES: u64 = 48 * 1024 * 1024;
/// The value marking `LARP_CAPTURE`'s folder in `OPTIONS` (filled in at the start).
const FOLDER_VALUE: &str = "<folder>";

/// A diagnostic switch of larp the debug mode can set. Every variable here is read by larp
/// (larp `docs/environment-variables.md`, and `LARP_CARD_TIMES` in `larp-gpu/src/cardzones.rs`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DebugOption {
    /// UI key part: `dbg.opt.<id>` and `dbg.opt.<id>.help`.
    pub id: &'static str,
    pub env: &'static str,
    /// The value set; `FOLDER_VALUE` for the capture folder.
    pub value: &'static str,
    pub default_on: bool,
    /// Makes the game noticeably slower (the UI warns).
    pub slow: bool,
    /// larp leaves this variable out of its warm-manifest identity (`RUNTIME_ONLY` in larp's
    /// `pipeline/manifest.rs`); any other `LARP_*` variable makes the next start (and the next
    /// one without it) rebuild that manifest, which takes longer once.
    pub cache_neutral: bool,
}

const fn opt(id: &'static str, env: &'static str, value: &'static str, default_on: bool, slow: bool, cache_neutral: bool) -> DebugOption {
    DebugOption { id, env, value, default_on, slow, cache_neutral }
}

/// larp's diagnostic switches, safe ones first.
pub const OPTIONS: [DebugOption; 10] = [
    // tracing filter of play.log; a release build caps it at info, a diagnostics build logs larp's debug lines
    opt("verbose_log", "LARP_LOG", "info,larp=debug", true, false, true),
    // the performance panel (F9) from the start
    opt("perf_overlay", "LARP_PERF_OVERLAY", "1", true, false, false),
    // every thread's stack in play.log when the title's 30 s watchdog kills the run
    opt("stacks_at_kill", "LARP_STACKS_AT_KILL", "1", true, false, false),
    // device removal: the command each list stopped at and the faulting GPU address
    opt("dred", "LARP_D3D12_DRED", "1", false, false, false),
    // NVIDIA NGX (DLSS) log messages in play.log
    opt("dlss_log", "LARP_DLSS_LOG", "1", false, false, false),
    // the card's time per frame by what ran, in play.log behind the frame line
    opt("card_times", "LARP_CARD_TIMES", "1", false, false, true),
    // names the D3D12 objects for external tools (Nsight crash dumps)
    opt("name_objects", "LARP_NAME_OBJECTS", "1", false, false, false),
    // presented frames (1, 2, 4, 8, … — those the log reports) as half-size PNGs
    opt("capture", "LARP_CAPTURE", FOLDER_VALUE, false, false, false),
    // no late submission: each submission waited for before the next (slower)
    opt("gpu_timing", "LARP_GPU_TIMING", "1", false, true, false),
    // the Windows D3D12 debug layer (needs the "Graphics Tools" optional feature; very slow)
    opt("d3d12_debug", "LARP_D3D12_DEBUG", "1", false, true, false),
];

/// The option `id`.
pub fn option(id: &str) -> Option<&'static DebugOption> {
    OPTIONS.iter().find(|o| o.id == id)
}

/// The switch and the options the user picked (missing ones at their default).
#[derive(Serialize, Deserialize, Debug, Clone, Default, PartialEq, Eq)]
#[serde(default)]
pub struct DebugConfig {
    pub enabled: bool,
    pub options: BTreeMap<String, bool>,
}

impl DebugConfig {
    pub fn is_on(&self, o: &DebugOption) -> bool {
        self.options.get(o.id).copied().unwrap_or(o.default_on)
    }
}

/// A run of larp started in debug mode.
#[derive(Serialize, Deserialize, Debug, Clone, Default, PartialEq, Eq)]
#[serde(default)]
pub struct Session {
    pub started_unix: u64,
    /// None while it runs (or when the launcher was closed before it ended).
    pub ended_unix: Option<u64>,
    /// The variables it was started with.
    pub env: Vec<(String, String)>,
}

impl Session {
    pub fn has(&self, env: &str) -> bool {
        self.env.iter().any(|(k, v)| k == env && !v.is_empty() && v != "0")
    }
}

#[derive(Serialize, Deserialize, Debug, Clone, Default, PartialEq, Eq)]
#[serde(default)]
pub struct DebugFile {
    #[serde(flatten)]
    pub config: DebugConfig,
    pub session: Option<Session>,
}

/// The variables for `cfg`'s options that are on, `LARP_CAPTURE` pointing at `capture_dir`.
/// Empty when the debug mode is off.
pub fn build_env(cfg: &DebugConfig, capture_dir: &Path) -> Vec<(String, String)> {
    if !cfg.enabled {
        return Vec::new();
    }
    OPTIONS
        .iter()
        .filter(|o| cfg.is_on(o))
        .map(|o| {
            let value = if o.value == FOLDER_VALUE { capture_dir.to_string_lossy().into_owned() } else { o.value.to_string() };
            (o.env.to_string(), value)
        })
        .collect()
}

pub fn state_path(install: &Path) -> PathBuf {
    install.join("logs").join(STATE_FILE)
}

pub fn debug_dir(install: &Path) -> PathBuf {
    install.join("logs").join(DEBUG_DIR)
}

pub fn capture_dir(install: &Path) -> PathBuf {
    debug_dir(install).join(CAPTURE_DIR)
}

/// The state of `install`; defaults when missing or unreadable.
pub fn load(install: &Path) -> DebugFile {
    std::fs::read(state_path(install)).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default()
}

pub fn save(install: &Path, f: &DebugFile) -> Result<(), String> {
    let path = state_path(install);
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    }
    let text = serde_json::to_vec_pretty(f).map_err(|e| e.to_string())?;
    crate::durable::write_atomic(&path, &text).map_err(|e| e.to_string())
}

/// Stores the switch and the options (unknown option ids are dropped); the session stays.
pub fn set_config(install: &Path, enabled: bool, options: BTreeMap<String, bool>) -> Result<(), String> {
    let mut f = load(install);
    f.config.enabled = enabled;
    f.config.options = options.into_iter().filter(|(k, _)| option(k).is_some()).collect();
    save(install, &f)
}

/// At a start of larp (`launch::start`): the variables of the debug mode, after noting the
/// session (empty, and nothing noted, when it is off). The capture folder is emptied of the
/// last session's frames.
pub fn begin(install: &Path) -> Vec<(String, String)> {
    let mut f = load(install);
    let capture = capture_dir(install);
    let env = build_env(&f.config, &capture);
    if env.is_empty() {
        return env;
    }
    if env.iter().any(|(k, _)| k == "LARP_CAPTURE") {
        let _ = std::fs::create_dir_all(&capture);
        if let Ok(rd) = std::fs::read_dir(&capture) {
            for e in rd.flatten() {
                let name = e.file_name().to_string_lossy().to_ascii_lowercase();
                if name.starts_with("frame-") && name.ends_with(".png") {
                    let _ = std::fs::remove_file(e.path());
                }
            }
        }
    }
    f.session = Some(Session { started_unix: crate::common::unix_now(), ended_unix: None, env: env.clone() });
    if let Err(e) = save(install, &f) {
        eprintln!("debug session not noted: {e}");
    }
    env
}

/// At the end of a run (`play`'s end callback): an open debug session gets its end, and its
/// play.log is copied to `logs\debug\play.log` (the next start writes play.log anew).
pub fn end(install: &Path) {
    let mut f = load(install);
    let Some(s) = f.session.as_mut().filter(|s| s.ended_unix.is_none()) else { return };
    s.ended_unix = Some(crate::common::unix_now());
    let dir = debug_dir(install);
    let _ = std::fs::create_dir_all(&dir);
    if let Err(e) = std::fs::copy(install.join("logs").join("play.log"), dir.join("play.log")) {
        eprintln!("debug play.log copy: {e}");
    }
    if let Err(e) = save(install, &f) {
        eprintln!("debug session end not noted: {e}");
    }
}

/// The play.log of `session`: the copy made at its end, else (still running, or the launcher
/// was closed meanwhile) the current one.
pub fn session_play_log(install: &Path, session: &Session) -> PathBuf {
    let copy = debug_dir(install).join("play.log");
    if session.ended_unix.is_some() && copy.is_file() {
        copy
    } else {
        install.join("logs").join("play.log")
    }
}

/// The end of `session` for file times: its noted end, else `now`.
pub fn session_end(session: &Session, now: u64) -> u64 {
    session.ended_unix.unwrap_or(now)
}

// ---------------------------------------------------------------- screenshots

/// Picture files that count as screenshots (Game Bar writes `.png`, with HDR also `.jxr`).
pub const SHOT_EXTENSIONS: [&str; 6] = ["png", "jpg", "jpeg", "bmp", "jxr", "webp"];

/// A screenshot found for a session.
#[derive(Serialize, Debug, Clone, PartialEq, Eq)]
pub struct Shot {
    pub path: String,
    pub name: String,
    pub modified_unix: u64,
    pub size: u64,
    /// "gamebar", "screenshots" or "larp" (the UI names the folder).
    pub source: String,
}

/// Whether a file changed at `mtime` belongs to the session from `start` to `end`.
pub fn in_window(mtime: u64, start: u64, end: u64) -> bool {
    mtime + TIME_SLACK >= start && mtime <= end + TIME_SLACK
}

fn unix_of(t: std::time::SystemTime) -> u64 {
    t.duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

/// The picture files directly in each of `dirs` (source, folder) changed within the session,
/// oldest first; a folder seen twice (both names pointing at one place) counts once.
pub fn find_screenshots(dirs: &[(String, PathBuf)], start: u64, end: u64) -> Vec<Shot> {
    let mut out: Vec<Shot> = Vec::new();
    let mut seen_dirs: Vec<String> = Vec::new();
    for (source, dir) in dirs {
        let key = dir.to_string_lossy().to_lowercase();
        if seen_dirs.contains(&key) {
            continue;
        }
        seen_dirs.push(key);
        let Ok(rd) = std::fs::read_dir(dir) else { continue };
        for e in rd.flatten() {
            let path = e.path();
            let ext = path.extension().map(|x| x.to_string_lossy().to_ascii_lowercase()).unwrap_or_default();
            if !SHOT_EXTENSIONS.contains(&ext.as_str()) {
                continue;
            }
            let Ok(meta) = e.metadata() else { continue };
            if !meta.is_file() {
                continue;
            }
            let mtime = meta.modified().map(unix_of).unwrap_or(0);
            if !in_window(mtime, start, end) {
                continue;
            }
            out.push(Shot {
                path: path.to_string_lossy().into_owned(),
                name: e.file_name().to_string_lossy().into_owned(),
                modified_unix: mtime,
                size: meta.len(),
                source: source.clone(),
            });
        }
    }
    out.sort_by(|a, b| a.modified_unix.cmp(&b.modified_unix).then_with(|| a.name.cmp(&b.name)));
    out
}

/// Where screenshots land: the Xbox Game Bar's captures folder (Win+Alt+PrtScn), Windows'
/// Screenshots folder (Win+PrtScn, Snipping Tool) and larp's capture folder.
pub fn screenshot_dirs(install: &Path) -> Vec<(String, PathBuf)> {
    let mut dirs = Vec::new();
    #[cfg(windows)]
    {
        if let Some(p) = win::known_folder(win::CAPTURES_GUID).or_else(|| win::known_folder("My Video").map(|v| v.join("Captures"))) {
            dirs.push(("gamebar".to_string(), p));
        }
        if let Some(p) =
            win::known_folder(win::SCREENSHOTS_GUID).or_else(|| win::known_folder("My Pictures").map(|v| v.join("Screenshots")))
        {
            dirs.push(("screenshots".to_string(), p));
        }
    }
    #[cfg(target_os = "linux")]
    if let Some(p) = crate::linux::user_dir("PICTURES", "Pictures") {
        dirs.push(("screenshots".to_string(), p.join("Screenshots")));
    }
    if let Some(home) = std::env::var_os("USERPROFILE").map(PathBuf::from) {
        dirs.push(("gamebar".to_string(), home.join("Videos").join("Captures")));
        dirs.push(("screenshots".to_string(), home.join("Pictures").join("Screenshots")));
    }
    dirs.push(("larp".to_string(), capture_dir(install)));
    dirs
}

// ---------------------------------------------------------------- frame lines

/// One of larp's 5-second reports in play.log (any of its parts may be missing).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct FrameRow {
    pub fps: Option<f64>,
    pub ms: Option<f64>,
    pub frames: Option<u64>,
    pub median_ms: Option<f64>,
    pub p99_ms: Option<f64>,
    pub longest_ms: Option<f64>,
    pub vram_mb: Option<u64>,
    pub budget_mb: Option<u64>,
}

/// The session's frame figures summed up.
#[derive(Serialize, Debug, Clone, Default, PartialEq)]
pub struct FrameStats {
    pub reports: usize,
    pub frames: u64,
    pub avg_fps: Option<f64>,
    /// The median of the reports' 99th percentiles of the time between presents.
    pub p99_ms: Option<f64>,
    /// The worst report's 99th percentile.
    pub p99_worst_ms: Option<f64>,
    pub longest_ms: Option<f64>,
    pub vram_peak_mb: Option<u64>,
    pub vram_budget_mb: Option<u64>,
}

/// The number at the start of `s` (digits and one `.`).
fn lead_number(s: &str) -> Option<f64> {
    let end = s.find(|c: char| !(c.is_ascii_digit() || c == '.')).unwrap_or(s.len());
    s[..end].parse().ok()
}

/// The number right after `key` in `line`.
fn number_after(line: &str, key: &str) -> Option<f64> {
    let at = line.find(key)? + key.len();
    lead_number(line[at..].trim_start())
}

/// The number right before `key` in `line`.
fn number_before(line: &str, key: &str) -> Option<f64> {
    let at = line.find(key)?;
    let head = &line[..at];
    let start = head.rfind(|c: char| !(c.is_ascii_digit() || c == '.')).map_or(0, |i| i + 1);
    head[start..].parse().ok()
}

/// larp's frame lines in `log` (release builds write them every 5 seconds): "<fps> fps, <ms>
/// ms/frame", "times between presents over <n> frames: … median <m>, … 99th <p>, longest <l>"
/// and "card memory …: the card's own in use <v> MB of a budget of <b> MB". A part seen again
/// starts the next row.
pub fn parse_frame_rows(log: &str) -> Vec<FrameRow> {
    let mut rows = Vec::new();
    let mut cur = FrameRow::default();
    let push = |cur: &mut FrameRow, rows: &mut Vec<FrameRow>| {
        if *cur != FrameRow::default() {
            rows.push(std::mem::take(cur));
        }
    };
    for line in log.lines() {
        if line.contains(" fps, ") && line.contains(" ms/frame") {
            let fps = number_before(line, " fps, ");
            if fps.is_none() {
                continue;
            }
            if cur.fps.is_some() {
                push(&mut cur, &mut rows);
            }
            cur.fps = fps;
            cur.ms = number_after(line, " fps, ");
        } else if line.contains("times between presents over ") {
            if cur.p99_ms.is_some() || cur.frames.is_some() {
                push(&mut cur, &mut rows);
            }
            cur.frames = number_after(line, "times between presents over ").map(|n| n as u64);
            let rest = line.split_once("frames:").map_or(line, |(_, r)| r);
            cur.median_ms = number_after(rest, "median ");
            cur.p99_ms = number_after(rest, "99th ");
            cur.longest_ms = number_after(rest, "longest ");
        } else if line.contains("the card's own in use ") {
            if cur.vram_mb.is_some() {
                push(&mut cur, &mut rows);
            }
            cur.vram_mb = number_after(line, "the card's own in use ").map(|n| n as u64);
            cur.budget_mb = number_after(line, "of a budget of ").map(|n| n as u64);
        }
    }
    push(&mut cur, &mut rows);
    rows
}

fn median(mut v: Vec<f64>) -> Option<f64> {
    if v.is_empty() {
        return None;
    }
    v.sort_by(f64::total_cmp);
    Some(v[v.len() / 2])
}

/// The rows summed up; None without any frame figure. Reports at 0 fps (loading screens held
/// by the title) leave the average alone.
pub fn frame_stats(rows: &[FrameRow]) -> Option<FrameStats> {
    let fps: Vec<f64> = rows.iter().filter_map(|r| r.fps).filter(|&f| f > 0.0).collect();
    let p99: Vec<f64> = rows.iter().filter_map(|r| r.p99_ms).collect();
    let peak = rows.iter().filter(|r| r.vram_mb.is_some()).max_by_key(|r| r.vram_mb);
    if fps.is_empty() && p99.is_empty() && peak.is_none() {
        return None;
    }
    Some(FrameStats {
        reports: rows.len(),
        frames: rows.iter().filter_map(|r| r.frames).sum(),
        avg_fps: (!fps.is_empty()).then(|| fps.iter().sum::<f64>() / fps.len() as f64),
        p99_worst_ms: p99.iter().copied().max_by(f64::total_cmp),
        p99_ms: median(p99),
        longest_ms: rows.iter().filter_map(|r| r.longest_ms).max_by(f64::total_cmp),
        vram_peak_mb: peak.and_then(|r| r.vram_mb),
        vram_budget_mb: peak.and_then(|r| r.budget_mb),
    })
}

/// The rows as CSV (one line per report).
pub fn frame_csv(rows: &[FrameRow]) -> String {
    fn f(v: Option<f64>) -> String {
        v.map(|x| format!("{x:.1}")).unwrap_or_default()
    }
    fn u(v: Option<u64>) -> String {
        v.map(|x| x.to_string()).unwrap_or_default()
    }
    let mut out = String::from("report,fps,ms_per_frame,frames,median_ms,p99_ms,longest_ms,vram_mb,vram_budget_mb\r\n");
    for (i, r) in rows.iter().enumerate() {
        out.push_str(&format!(
            "{},{},{},{},{},{},{},{},{}\r\n",
            i + 1,
            f(r.fps),
            f(r.ms),
            u(r.frames),
            f(r.median_ms),
            f(r.p99_ms),
            f(r.longest_ms),
            u(r.vram_mb),
            u(r.budget_mb)
        ));
    }
    out
}

/// Resizable BAR as larp's play.log tells it (NVIDIA: "NVAPI CPU-visible vidmem total_mib=…";
/// more than 256 MiB visible to the CPU means ReBAR is on). None when the log does not say.
pub fn rebar_from_log(log: &str) -> Option<String> {
    let line = log.lines().find(|l| l.contains("NVAPI CPU-visible vidmem"))?;
    let mib = number_after(line, "total_mib=")? as u64;
    Some(if mib > 256 { format!("on ({mib} MiB CPU-visible VRAM)") } else { format!("off ({mib} MiB CPU-visible VRAM)") })
}

/// Whether the log reports a device removal (`0x887A0005`/`0x887A0006` or DRED's report).
pub fn device_removed(log: &str) -> bool {
    let l = log.to_ascii_lowercase();
    l.contains("0x887a0005") || l.contains("0x887a0006") || l.contains("device removed") || l.contains("device_removed")
}

// ---------------------------------------------------------------- report.md

/// System facts for the report.
#[derive(Serialize, Debug, Clone, Default, PartialEq)]
pub struct SysInfo {
    pub gpu: String,
    pub driver: String,
    pub vram_gib: f64,
    pub cpu: String,
    pub cores: u32,
    pub ram_gib: f64,
    pub windows: String,
    pub monitor: String,
    pub rebar: String,
}

/// Versions and where larp comes from.
#[derive(Serialize, Debug, Clone, Default, PartialEq)]
pub struct Versions {
    pub launcher: String,
    /// The build pill's text (`source::build_label`).
    pub larp: String,
    /// BUILD-LOCAL.txt's first line or "Release" (`source::current_build`).
    pub build: String,
    /// A release's tag and commit (BUILD.txt).
    pub release: Option<String>,
    pub repo: String,
    /// "release" or "branch <name>".
    pub mode: String,
    pub extras: Vec<String>,
}

/// What `render_report` writes.
#[derive(Debug, Clone, Default)]
pub struct ReportInputs {
    pub sys: SysInfo,
    pub versions: Versions,
    pub console: String,
    pub input: String,
    pub mods: Vec<String>,
    pub session: Option<Session>,
    pub stats: Option<FrameStats>,
    pub device_removed: bool,
    pub screenshots: Vec<String>,
    pub files: Vec<String>,
}

/// `unix` as `YYYY-MM-DD HH:MM UTC`.
pub fn utc(unix: u64) -> String {
    let days = (unix / 86_400) as i64;
    let secs = unix % 86_400;
    // civil from days (Howard Hinnant)
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + i64::from(m <= 2);
    format!("{y:04}-{m:02}-{d:02} {:02}:{:02} UTC", secs / 3600, secs % 3600 / 60)
}

/// `secs` as `1 h 05 min` / `12 min 03 s`.
pub fn duration(secs: u64) -> String {
    if secs >= 3600 {
        format!("{} h {:02} min", secs / 3600, secs % 3600 / 60)
    } else {
        format!("{} min {:02} s", secs / 60, secs % 60)
    }
}

fn or_unknown(s: &str) -> &str {
    if s.trim().is_empty() {
        "unknown"
    } else {
        s.trim()
    }
}

/// The measured-impact sentence, or None without frame lines.
pub fn measured_line(stats: Option<&FrameStats>) -> Option<String> {
    let s = stats?;
    let mut parts = Vec::new();
    if let Some(f) = s.avg_fps {
        parts.push(format!("avg {f:.1} FPS"));
    }
    if let Some(p) = s.p99_ms {
        let worst = s.p99_worst_ms.map(|w| format!(", worst 5-s window {w:.1} ms")).unwrap_or_default();
        parts.push(format!("frame time p99 {p:.1} ms (median of larp's 5-s windows{worst})"));
    }
    if let Some(l) = s.longest_ms {
        parts.push(format!("longest frame {l:.1} ms"));
    }
    if let Some(v) = s.vram_peak_mb {
        let budget = s.vram_budget_mb.map(|b| format!(" of a {b} MB budget")).unwrap_or_default();
        parts.push(format!("VRAM peak {v} MB{budget}"));
    }
    let frames = if s.frames > 0 { format!(" over {} frames", s.frames) } else { String::new() };
    Some(format!("{}{frames} ({} reports in play.log)", parts.join(", "), s.reports))
}

/// `report.md`: the PR template's "Before / After Evidence" and "Tested on hardware" parts,
/// then the session and the package's files. English, as the PR and issue templates are.
pub fn render_report(i: &ReportInputs) -> String {
    use std::fmt::Write as _;
    let mut out = String::new();
    let on = |env: &str| i.session.as_ref().is_some_and(|s| s.has(env));
    let state = |b: bool| if b { "on" } else { "off" };
    let _ = writeln!(out, "# larp debug report\n");
    let _ = writeln!(out, "## Before / After Evidence");
    let measured =
        measured_line(i.stats.as_ref()).unwrap_or_else(|| "no frame lines in play.log (the run ended before the first 5-s report)".into());
    let _ = writeln!(out, "- **Measured impact:** {measured} *(this run; add the run before/after the change to compare)*");
    let removed = if i.device_removed { " – the log reports a device removal" } else { "" };
    let _ = writeln!(
        out,
        "- **Shader / GPU spec check:** D3D12 Debug Layer {}, DRED {}{removed}",
        state(on("LARP_D3D12_DEBUG")),
        state(on("LARP_D3D12_DRED")),
    );
    let _ = writeln!(out);
    let _ = writeln!(out, "## Tested on hardware");
    let driver = if i.sys.driver.trim().is_empty() { String::new() } else { format!(", driver {}", i.sys.driver.trim()) };
    let vram = if i.sys.vram_gib > 0.0 { format!(", {:.0} GB VRAM", i.sys.vram_gib) } else { String::new() };
    let _ = writeln!(out, "- **GPU:** {}{driver}{vram}", or_unknown(&i.sys.gpu));
    let _ = writeln!(out, "- **CPU & RAM:** {} ({} threads), {:.0} GB RAM", or_unknown(&i.sys.cpu), i.sys.cores, i.sys.ram_gib);
    let _ = writeln!(out, "- **OS:** {}", or_unknown(&i.sys.windows));
    let _ = writeln!(out, "- **Monitor:** {}", or_unknown(&i.sys.monitor));
    let _ = writeln!(out, "- **Resizable BAR:** {}", or_unknown(&i.sys.rebar));
    let _ = writeln!(out, "- **Profile:** {} · input {}", or_unknown(&i.console), or_unknown(&i.input));
    let _ = writeln!(out);
    let _ = writeln!(out, "## Versions & source");
    let release = i.versions.release.as_deref().map(|r| format!(" · {r}")).unwrap_or_default();
    let _ = writeln!(out, "- **larp:** {} ({}){release}", or_unknown(&i.versions.larp), or_unknown(&i.versions.build));
    let _ = writeln!(out, "- **Source:** {} · {}", or_unknown(&i.versions.repo), or_unknown(&i.versions.mode));
    if !i.versions.extras.is_empty() {
        let _ = writeln!(out, "- **Extra branches:** {}", i.versions.extras.join(", "));
    }
    let _ = writeln!(out, "- **Launcher:** {}", or_unknown(&i.versions.launcher));
    let mods = if i.mods.is_empty() { "none".to_string() } else { i.mods.join(", ") };
    let _ = writeln!(out, "- **Mods:** {mods}");
    let _ = writeln!(out);
    let _ = writeln!(out, "## Debug session");
    match &i.session {
        Some(s) => {
            let end = match s.ended_unix {
                Some(e) => format!("{} ({})", utc(e), duration(e.saturating_sub(s.started_unix))),
                None => "not ended (still running, or the launcher was closed)".into(),
            };
            let _ = writeln!(out, "- **Start:** {}", utc(s.started_unix));
            let _ = writeln!(out, "- **End:** {end}");
            let env: Vec<String> = s.env.iter().map(|(k, v)| format!("`{k}={v}`")).collect();
            let env = if env.is_empty() { "none".to_string() } else { env.join(", ") };
            let _ = writeln!(out, "- **larp options:** {env}");
        }
        None => {
            let _ = writeln!(out, "- no debug session (the last ordinary run's logs)");
        }
    }
    if !i.screenshots.is_empty() {
        let _ = writeln!(out, "- **Screenshots:** {}", i.screenshots.join(", "));
    }
    if !i.files.is_empty() {
        let _ = writeln!(out, "\n<details><summary>Files in this package</summary>\n");
        for f in &i.files {
            let _ = writeln!(out, "- `{f}`");
        }
        let _ = writeln!(out, "\n</details>");
    }
    out
}

// ---------------------------------------------------------------- the package

/// What an entry of the zip holds.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Content {
    /// A file copied as it is (screenshots).
    Raw(PathBuf),
    /// A text file, masked on the way.
    Text(PathBuf),
    /// Text made here, masked on the way.
    Made(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    pub name: String,
    pub content: Content,
}

/// The `*.log` files directly in `dir` changed within the session, by name.
fn session_logs(dir: &Path, start: u64, end: u64) -> Vec<(String, PathBuf)> {
    let mut out: Vec<(String, PathBuf)> = std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| {
            let p = e.path();
            let name = e.file_name().to_string_lossy().into_owned();
            let meta = e.metadata().ok()?;
            let mtime = meta.modified().map(unix_of).unwrap_or(0);
            (meta.is_file() && name.to_ascii_lowercase().ends_with(".log") && in_window(mtime, start, end)).then_some((name, p))
        })
        .collect();
    out.sort();
    out
}

/// The zip's entries without report.md (it lists them): the session's play.log and larp's other
/// logs of the session (`logs\`, `bin\logs\`), crashes.log, the frame figures as CSV, BUILD
/// files, the settings files, the debug state and the picked screenshots. Missing files are left
/// out. `masked_name` masks a screenshot's file name.
pub fn bundle_entries(
    install: &Path,
    session: &Session,
    end: u64,
    frame_csv: Option<String>,
    shots: &[Shot],
    masked_name: &dyn Fn(&str) -> String,
) -> Vec<Entry> {
    use crate::stores::{store_path, Store};
    let mut out = Vec::new();
    let file = |name: String, p: PathBuf, out: &mut Vec<Entry>| {
        if p.is_file() {
            out.push(Entry { name, content: Content::Text(p) });
        }
    };
    let start = session.started_unix;
    file("logs/play.log".into(), session_play_log(install, session), &mut out);
    for (name, p) in session_logs(&install.join("logs"), start, end) {
        if !name.eq_ignore_ascii_case("play.log") {
            file(format!("logs/{name}"), p, &mut out);
        }
    }
    for (name, p) in session_logs(&install.join("bin").join("logs"), start, end) {
        file(format!("logs/bin/{name}"), p, &mut out);
    }
    file("logs/crashes.log".into(), store_path(install, Store::Settings).with_file_name("crashes.log"), &mut out);
    if let Some(csv) = frame_csv {
        out.push(Entry { name: "frame-stats.csv".into(), content: Content::Made(csv) });
    }
    for b in ["BUILD.txt", "BUILD-LOCAL.txt"] {
        file(format!("version/{b}"), install.join(b), &mut out);
    }
    for s in [Store::Settings, Store::Menu, Store::Controls, Store::Launcher] {
        file(format!("settings/{}", s.file_name()), store_path(install, s), &mut out);
    }
    file(format!("settings/{STATE_FILE}"), state_path(install), &mut out);
    out.extend(shot_entries(shots, masked_name));
    out
}

/// The screenshots as `screenshots/<name>` entries (copied as they are), each name masked by
/// `masked_name`, made a valid file name and unique.
pub fn shot_entries(shots: &[Shot], masked_name: &dyn Fn(&str) -> String) -> Vec<Entry> {
    // a masked name ("<user>") must still be a valid file name once unpacked
    let safe = |name: &str| {
        masked_name(name).chars().map(|c| if "<>:\"/\\|?*".contains(c) || c.is_control() { '_' } else { c }).collect::<String>()
    };
    let mut out = Vec::new();
    let mut used: Vec<String> = Vec::new();
    for s in shots {
        let mut name = safe(&s.name);
        // two folders may hold equal names
        let mut n = 2;
        while used.contains(&name.to_lowercase()) {
            name = format!("{n}-{}", safe(&s.name));
            n += 1;
        }
        used.push(name.to_lowercase());
        out.push(Entry { name: format!("screenshots/{name}"), content: Content::Raw(PathBuf::from(&s.path)) });
    }
    out
}

/// A text file's content, at most its last `TEXT_MAX_BYTES`.
fn read_text(p: &Path) -> std::io::Result<String> {
    use std::io::{Read, Seek, SeekFrom};
    let mut f = std::fs::File::open(p)?;
    let len = f.metadata()?.len();
    if len > TEXT_MAX_BYTES {
        f.seek(SeekFrom::Start(len - TEXT_MAX_BYTES))?;
    }
    let mut bytes = Vec::new();
    f.read_to_end(&mut bytes)?;
    Ok(String::from_utf8_lossy(&bytes).into_owned())
}

/// Writes `entries` (text masked by `mask`) to the zip `path`, through a temporary file renamed
/// at the end. Ok(number of entries written); an entry whose file went missing is skipped.
pub fn write_bundle(path: &Path, entries: &[Entry], mask: &dyn Fn(&str) -> String) -> Result<usize, String> {
    let tmp = path.with_extension("zip.part");
    let result = (|| -> Result<usize, String> {
        let file = std::fs::File::create(&tmp).map_err(|e| e.to_string())?;
        let mut w = zip::ZipWriter::new(std::io::BufWriter::new(file));
        let opt = zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated).large_file(true);
        let mut n = 0;
        for e in entries {
            let bytes = match &e.content {
                Content::Raw(p) => match std::fs::read(p) {
                    Ok(b) => b,
                    Err(_) => continue,
                },
                Content::Text(p) => match read_text(p) {
                    Ok(t) => mask(&t).into_bytes(),
                    Err(_) => continue,
                },
                Content::Made(t) => mask(t).into_bytes(),
            };
            w.start_file(e.name.as_str(), opt).map_err(|e| e.to_string())?;
            w.write_all(&bytes).map_err(|e| e.to_string())?;
            n += 1;
        }
        w.finish().map_err(|e| e.to_string())?;
        Ok(n)
    })();
    match result {
        Ok(n) => {
            std::fs::rename(&tmp, path).map_err(|e| {
                let _ = std::fs::remove_file(&tmp);
                e.to_string()
            })?;
            Ok(n)
        }
        Err(e) => {
            let _ = std::fs::remove_file(&tmp);
            Err(e)
        }
    }
}

// ---------------------------------------------------------------- facts only Windows knows

/// The CPU's name and the main GPU's driver version ("32.0.15.6614 (NVIDIA 566.14)"); empty
/// when unknown.
pub fn cpu_and_driver(gpu_name: &str) -> (String, String) {
    #[cfg(windows)]
    {
        (win::cpu_name().unwrap_or_default(), win::driver_version(gpu_name).unwrap_or_default())
    }
    #[cfg(not(windows))]
    {
        let _ = gpu_name;
        (crate::linux::cpu_name().unwrap_or_default(), crate::linux::main_gpu().map(|g| g.driver).unwrap_or_default())
    }
}

/// The DXGI driver package version as `a.b.c.d`, with NVIDIA's own number for an NVIDIA card
/// (the last five digits of `c.d`: 32.0.15.6614 → 566.14).
pub fn driver_text(raw: u64, nvidia: bool) -> String {
    let p = [(raw >> 48) & 0xffff, (raw >> 32) & 0xffff, (raw >> 16) & 0xffff, raw & 0xffff];
    let dotted = format!("{}.{}.{}.{}", p[0], p[1], p[2], p[3]);
    if nvidia {
        let n = (p[2] % 10) * 10_000 + p[3];
        format!("{dotted} (NVIDIA {}.{:02})", n / 100, n % 100)
    } else {
        dotted
    }
}

#[cfg(windows)]
mod win {
    use std::path::PathBuf;
    use windows::core::{Interface, PCWSTR};
    use windows::Win32::Graphics::Dxgi::{CreateDXGIFactory1, IDXGIDevice, IDXGIFactory1};
    use windows::Win32::System::Registry::{
        RegGetValueW, HKEY, HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, RRF_RT_REG_EXPAND_SZ, RRF_RT_REG_SZ,
    };

    /// FOLDERID_Captures and FOLDERID_Screenshots as "User Shell Folders" names them.
    pub const CAPTURES_GUID: &str = "{EDC0FE71-98D8-4F4A-B920-C8DC133CB165}";
    pub const SCREENSHOTS_GUID: &str = "{B7BEDE81-DF94-4682-A7D8-57A52620B86F}";

    fn wide(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(std::iter::once(0)).collect()
    }

    fn reg_string(root: HKEY, key: &str, value: &str) -> Option<String> {
        let (key, value) = (wide(key), wide(value));
        let mut buf = vec![0u16; 1024];
        let mut size = (buf.len() * 2) as u32;
        // SAFETY: `buf` holds `size` bytes; the strings are NUL-terminated. An expandable string
        // comes back expanded (no RRF_NOEXPAND).
        let err = unsafe {
            RegGetValueW(
                root,
                PCWSTR(key.as_ptr()),
                PCWSTR(value.as_ptr()),
                RRF_RT_REG_SZ | RRF_RT_REG_EXPAND_SZ,
                None,
                Some(buf.as_mut_ptr().cast()),
                Some(&mut size),
            )
        };
        if err.is_err() {
            return None;
        }
        let end = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
        let s = String::from_utf16_lossy(&buf[..end]).trim().to_string();
        (!s.is_empty()).then_some(s)
    }

    /// A folder of the user's from "User Shell Folders" (follows OneDrive and moved folders).
    pub fn known_folder(name: &str) -> Option<PathBuf> {
        reg_string(HKEY_CURRENT_USER, r"Software\Microsoft\Windows\CurrentVersion\Explorer\User Shell Folders", name).map(PathBuf::from)
    }

    pub fn cpu_name() -> Option<String> {
        reg_string(HKEY_LOCAL_MACHINE, r"HARDWARE\DESCRIPTION\System\CentralProcessor\0", "ProcessorNameString")
            .map(|s| s.split_whitespace().collect::<Vec<_>>().join(" "))
    }

    /// The driver version of the adapter named `gpu` (the first adapter when no name matches).
    pub fn driver_version(gpu: &str) -> Option<String> {
        // SAFETY: plain COM calls on interfaces DXGI hands out; failures end the loop.
        unsafe {
            let factory = CreateDXGIFactory1::<IDXGIFactory1>().ok()?;
            let mut first = None;
            let mut i = 0;
            while let Ok(adapter) = factory.EnumAdapters1(i) {
                i += 1;
                let Ok(desc) = adapter.GetDesc1() else { continue };
                let end = desc.Description.iter().position(|&c| c == 0).unwrap_or(desc.Description.len());
                let name = String::from_utf16_lossy(&desc.Description[..end]).trim().to_string();
                let Ok(raw) = adapter.CheckInterfaceSupport(&IDXGIDevice::IID) else { continue };
                let text = super::driver_text(raw as u64, desc.VendorId == 0x10DE);
                if name == gpu.trim() {
                    return Some(text);
                }
                first.get_or_insert(text);
            }
            first
        }
    }
}

#[cfg(test)]
#[path = "debugmode_tests.rs"]
mod tests;
