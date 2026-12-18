//! "Export diagnostics" (Logs page): a zip for community test reports that compare builds.
//! The launcher submits nothing; the user fills in the site's form from the "Report values"
//! card and attaches what the zip holds.
//!
//! The zip: `summary.md` and `summary.json` (versions, PC, the settings that matter, the last
//! session's figures, each with how it was measured), the session's `play.log`, the screenshots
//! taken during the session (`debugmode::find_screenshots`) and the PresentMon frame-time CSV
//! when one was recorded for it (`presentmon`). Text is masked like the debug package
//! (`aihelp::redact`: user name, computer name, profile folder).
//!
//! Every frame figure comes from larp's own 5-second frame statistics in play.log
//! (`perf::figures`, in-world windows only), memory from larp's card-memory and process-memory
//! lines; none is a per-frame measurement. Only the PresentMon CSV has one row per frame.
//!
//! The session: `<larp>\logs\launcher-last-run.json`, written at each start and end of larp
//! (`launch::start`); without it (larp started before 0.3.4, or by hand) play.log's own
//! timestamps.

use crate::debugmode::{Content, Entry, Shot, SysInfo, Versions};
use crate::perf::Figures;
use crate::presentmon::FrameTimes;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

/// The run record, in `<larp>\logs`.
pub const LAST_RUN_FILE: &str = "launcher-last-run.json";

/// The last start of larp from this folder.
#[derive(Serialize, Deserialize, Debug, Clone, Default, PartialEq, Eq)]
#[serde(default)]
pub struct LastRun {
    pub started_unix: u64,
    /// None while it runs (or when the launcher was closed before it ended).
    pub ended_unix: Option<u64>,
    pub exit_code: Option<i32>,
    /// The PresentMon CSV of the run (its file name in `logs\frametimes`).
    pub frametimes: Option<String>,
}

pub fn last_run_path(install: &Path) -> PathBuf {
    install.join("logs").join(LAST_RUN_FILE)
}

pub fn load_last_run(install: &Path) -> Option<LastRun> {
    serde_json::from_slice(&std::fs::read(last_run_path(install)).ok()?).ok()
}

fn save_last_run(install: &Path, r: &LastRun) {
    let path = last_run_path(install);
    let text = serde_json::to_vec_pretty(r).unwrap_or_default();
    if let Err(e) = crate::durable::write_atomic(&path, &text) {
        eprintln!("run record not written: {e}");
    }
}

/// At a start of larp (after the spawn).
pub fn note_start(install: &Path, started_unix: u64, frametimes: Option<String>) {
    save_last_run(install, &LastRun { started_unix, ended_unix: None, exit_code: None, frametimes });
}

/// At the end of a run: its end and exit code (None when unknown).
pub fn note_end(install: &Path, exit_code: Option<i32>, now: u64) {
    let Some(mut r) = load_last_run(install).filter(|r| r.ended_unix.is_none()) else { return };
    r.ended_unix = Some(now);
    r.exit_code = exit_code;
    save_last_run(install, &r);
}

/// The session the export describes.
#[derive(Serialize, Debug, Clone, PartialEq)]
pub struct Session {
    pub start_unix: u64,
    pub end_unix: u64,
    /// Minutes larp ran (start to end, loading included).
    pub minutes: Option<f64>,
    /// "launcher" (the run record) or "log" (play.log's first to last timestamp).
    pub minutes_source: &'static str,
    /// Still running when exported (or the launcher was closed before the end).
    pub open: bool,
    pub exit_code: Option<i32>,
    pub frametimes: Option<String>,
}

/// File times may be rounded to 2 s (FAT, network drives).
const SLACK: u64 = 2;

/// The session of play.log (changed at `log_mtime`): the run record when play.log belongs to it
/// (play.log is written anew at each start), else play.log's timestamps. None without either.
pub fn session(last: Option<&LastRun>, fig: &Figures, log_mtime: u64, now: u64) -> Option<Session> {
    if let Some(r) = last.filter(|r| r.started_unix > 0 && log_mtime + SLACK >= r.started_unix) {
        let end = r.ended_unix.unwrap_or_else(|| log_mtime.max(r.started_unix)).min(now.max(r.started_unix));
        return Some(Session {
            start_unix: r.started_unix,
            end_unix: end,
            minutes: Some(end.saturating_sub(r.started_unix) as f64 / 60.0),
            minutes_source: "launcher",
            open: r.ended_unix.is_none(),
            exit_code: r.exit_code,
            frametimes: r.frametimes.clone(),
        });
    }
    let (first, last_t) = (fig.log_first_unix?, fig.log_last_unix?);
    Some(Session {
        start_unix: first,
        end_unix: last_t.max(log_mtime.min(now)),
        minutes: fig.log_seconds.map(|s| s as f64 / 60.0),
        minutes_source: "log",
        open: false,
        exit_code: None,
        frametimes: None,
    })
}

/// crashes.log entries (`unix time <secs>, …` lines) from `start` to `end`.
pub fn crashes_in(crashes_log: &str, start: u64, end: u64) -> usize {
    crashes_log
        .lines()
        .filter_map(|l| l.strip_prefix("unix time "))
        .filter_map(|r| r.split(|c: char| !c.is_ascii_digit()).next().and_then(|s| s.parse::<u64>().ok()))
        .filter(|t| t + SLACK >= start && *t <= end + SLACK)
        .count()
}

/// The crash count: crashes.log's entries of the session, at least one for a non-zero exit.
pub fn crash_count(entries: usize, exit_code: Option<i32>) -> usize {
    if exit_code.is_some_and(|c| c != 0) {
        entries.max(1)
    } else {
        entries
    }
}

/// The settings a report asks for.
#[derive(Serialize, Debug, Clone, Default, PartialEq)]
pub struct ReportSettings {
    pub resolution: Option<String>,
    pub upscaler: Option<String>,
    pub upscaler_mode: Option<String>,
    pub frame_generation: Option<String>,
    pub frame_generator: Option<String>,
    pub frame_rate: Option<String>,
    pub ray_tracing: Option<bool>,
    /// "play.log" (what larp read at the session's start) or "settings.ini" (now).
    pub source: &'static str,
}

/// The keys `ReportSettings` takes from larp's settings.
pub const SETTING_KEYS: [&str; 6] = ["resolution", "upscaler", "upscaler_mode", "frame_generation", "frame_generator", "frame_rate"];

/// The settings: what larp logged it read (a key it did not list is at its default), else the
/// current settings.ini values. Ray tracing: larp's "host ray tracing: on/off" line, else a
/// `ray_tracing` option.
pub fn report_settings(fig: &Figures, current: &BTreeMap<String, String>) -> ReportSettings {
    let from_log = !fig.settings.is_empty();
    let src = if from_log { &fig.settings } else { current };
    let get = |k: &str| match src.get(k) {
        Some(v) if !v.trim().is_empty() => Some(v.trim().to_string()),
        _ if from_log => Some("default".to_string()),
        _ => None,
    };
    let rt_option = src.get("ray_tracing").map(|v| matches!(v.trim().to_ascii_lowercase().as_str(), "on" | "true" | "1" | "yes"));
    ReportSettings {
        resolution: get("resolution"),
        upscaler: get("upscaler"),
        upscaler_mode: get("upscaler_mode"),
        frame_generation: get("frame_generation"),
        frame_generator: get("frame_generator"),
        frame_rate: get("frame_rate"),
        ray_tracing: fig.ray_tracing.or(rt_option),
        source: if from_log { "play.log" } else { "settings.ini" },
    }
}

/// One value of the "Report values" card, in the order test-report forms ask.
#[derive(Serialize, Debug, Clone, PartialEq)]
pub struct ReportValue {
    /// The row (`diag.v.<id>` in the UI).
    pub id: &'static str,
    /// The value as text (names, numbers with a `.`).
    pub value: Option<String>,
    /// A yes/no value.
    pub flag: Option<bool>,
    /// A word the UI translates (`diag.w.<word>`).
    pub word: Option<&'static str>,
    /// How it was measured (`diag.n.<note>` in the UI).
    pub note: Option<&'static str>,
}

fn text(id: &'static str, value: Option<String>, note: Option<&'static str>) -> ReportValue {
    ReportValue { id, value, flag: None, word: None, note }
}

fn f1(v: f64) -> String {
    format!("{v:.1}")
}

/// MB (larp's MiB) as GB with one decimal (1 GB = 1024 MB, as Windows' Task Manager counts).
pub fn gb(mb: f64) -> f64 {
    (mb / 1024.0 * 10.0).round() / 10.0
}

/// Everything the summary and the values are made of.
#[derive(Debug, Clone, Default)]
pub struct Inputs {
    pub versions: Versions,
    pub sys: SysInfo,
    pub figures: Figures,
    pub settings: ReportSettings,
    pub session: Option<Session>,
    pub crash_entries: usize,
    pub frametimes: Option<FrameTimes>,
    pub screenshots: Vec<String>,
    pub files: Vec<String>,
}

/// The larp build as the report names it: the build pill, BUILD-LOCAL / Release, the release's
/// tag and commit.
fn build_text(v: &Versions) -> Option<String> {
    let label = v.larp.trim();
    if label.is_empty() {
        return None;
    }
    let mut s = label.to_string();
    if !v.build.trim().is_empty() && v.build.trim() != label {
        s.push_str(&format!(" ({})", v.build.trim()));
    }
    if let Some(r) = v.release.as_deref().filter(|r| !r.trim().is_empty() && !s.contains(r.trim())) {
        s.push_str(&format!(" · {}", r.trim()));
    }
    Some(s)
}

fn pc_text(sys: &SysInfo) -> Option<String> {
    let mut parts = Vec::new();
    if !sys.gpu.trim().is_empty() {
        let driver = if sys.driver.trim().is_empty() { String::new() } else { format!(" (driver {})", sys.driver.trim()) };
        parts.push(format!("{}{driver}", sys.gpu.trim()));
    }
    if !sys.cpu.trim().is_empty() {
        parts.push(sys.cpu.trim().to_string());
    }
    if sys.ram_gib > 0.0 {
        parts.push(format!("{:.0} GB RAM", sys.ram_gib));
    }
    if !sys.windows.trim().is_empty() {
        parts.push(sys.windows.trim().to_string());
    }
    (!parts.is_empty()).then(|| parts.join(", "))
}

/// The furthest point play.log shows: "none" (no frame), "frames" (frames shown), "input"
/// (larp says the title gets its input: menu or later; the log cannot tell the menu from the
/// world).
pub fn stage(fig: &Figures) -> &'static str {
    if fig.input_reached && fig.first_frame {
        "input"
    } else if fig.first_frame {
        "frames"
    } else {
        "none"
    }
}

/// The "Report values" card's rows, in the order test-report forms ask.
pub fn report_values(i: &Inputs) -> Vec<ReportValue> {
    let f = &i.figures;
    let s = &i.settings;
    let upscaler = match (&s.upscaler, &s.upscaler_mode) {
        (Some(u), Some(m)) => Some(format!("{u} · {m}")),
        (Some(u), None) => Some(u.clone()),
        (None, Some(m)) => Some(m.clone()),
        (None, None) => None,
    };
    let fg = match (&s.frame_generation, &s.frame_generator) {
        (Some(g), Some(by)) if !g.eq_ignore_ascii_case("off") && by != "default" => Some(format!("{g} ({by})")),
        (Some(g), _) => Some(g.clone()),
        _ => None,
    };
    let settings_note = Some(if s.source == "play.log" { "settings_log" } else { "settings_ini" });
    let fps_note = Some("fps_windows");
    let mut out = vec![
        text("build", build_text(&i.versions), None),
        text("launcher", Some(i.versions.launcher.clone()).filter(|v| !v.is_empty()), None),
        text("pc", pc_text(&i.sys), None),
        text("resolution", s.resolution.clone(), settings_note),
        text("upscaler", upscaler, settings_note),
        text("frame_generation", fg, settings_note),
        text("frame_rate", s.frame_rate.clone(), settings_note),
        ReportValue { id: "ray_tracing", value: None, flag: s.ray_tracing, word: None, note: Some("ray_tracing") },
        ReportValue { id: "stage", value: None, flag: None, word: Some(stage(f)), note: Some("stage") },
    ];
    let session = i.session.as_ref();
    out.push(text(
        "minutes",
        session.and_then(|x| x.minutes).map(|m| format!("{:.0}", m.round())),
        session.map(|x| if x.minutes_source == "launcher" { "minutes_launcher" } else { "minutes_log" }),
    ));
    let exit = session.and_then(|x| x.exit_code);
    out.push(text("crashes", session.map(|_| crash_count(i.crash_entries, exit).to_string()), Some("crashes")));
    out.push(text("exit_code", exit.map(|c| c.to_string()), None));
    out.push(text("fps_avg", f.avg_fps.map(f1), fps_note));
    out.push(text("fps_low", f.low_window_fps.map(f1), Some("fps_low")));
    out.push(text("fps_low1", f.low1_fps.map(f1), Some("fps_low1")));
    out.push(text("fps_high", f.high_window_fps.map(f1), Some("fps_high")));
    out.push(text("vram", f.vram_peak_mb.map(|m| f1(gb(m))), Some("vram")));
    out.push(text("ram", f.process_ram_peak_mb.map(|m| f1(gb(m))), Some("ram")));
    let vram_known = f.vram_peak_mb.is_some();
    out.push(ReportValue {
        id: "vram_full",
        value: None,
        flag: vram_known.then_some(f.vram_near_budget || f.stream_refusals > 0),
        word: None,
        note: Some("vram_full"),
    });
    out.push(ReportValue { id: "ram_full", value: None, flag: f.first_frame.then_some(f.commit_low), word: None, note: Some("ram_full") });
    out.push(text("hitches", (f.windows > 0).then(|| format!("{} / {}", f.hitches, f.windows)), Some("hitches")));
    match &i.frametimes {
        Some(ft) => out.push(text("frametimes", Some(format!("frametimes/{}", ft.file)), Some("frametimes"))),
        None => out.push(ReportValue { id: "frametimes", value: None, flag: None, word: Some("not_recorded"), note: None }),
    }
    out.push(text("screenshots", Some(i.screenshots.len().to_string()), Some("screenshots")));
    out
}

// ---------------------------------------------------------------- summary.json / summary.md

/// How each figure was measured (English, in summary.json and summary.md).
pub const METHOD_FPS: &str = "From larp's own 5-second frame statistics in play.log (\"times between presents …\" and \"N fps, …\" lines), in-world windows only (after larp logs that the title gets its input; without that line, windows not building pipelines). Average: frames of those windows / their time. Lowest and highest: the slowest and the fastest 5-second window. About 1% low: 1000 / the frame-weighted mean of the windows' 99th-percentile frame times. None of these is a per-frame measurement.";
pub const METHOD_VRAM: &str = "Peak of larp's card-memory lines (\"the card's own in use X MB of a budget of Y MB\", the system's count, every 5 s) over the whole log. Near the budget: a line at 90% of the budget or more, or larp refused streamed memory for the title's budget.";
pub const METHOD_RAM: &str = "Peak of larp's \"memory: process X MB private and resident\" lines (every 5 s) over the whole log. RAM full: larp warned that Windows' commit headroom is low.";
pub const METHOD_HITCHES: &str =
    "In-world 5-second windows whose longest time between presents is at least twice their median and 25 ms more than it.";
pub const METHOD_FRAMETIMES: &str = "PresentMon CSV, one row per frame of larp.exe: average = frames / the sum of their times; 1% low = 1000 / the 99th-percentile frame time. The CSV is in the zip for sites that check every frame.";
pub const METHOD_MINUTES_LAUNCHER: &str = "From the launcher's start to larp's exit (loading included).";
pub const METHOD_MINUTES_LOG: &str = "From play.log's first to its last timestamp.";
pub const METHOD_CRASHES: &str = "crashes.log entries during the session; a non-zero exit code counts as at least one.";

#[derive(Serialize, Debug, Clone)]
struct Measured<T: Serialize> {
    #[serde(flatten)]
    data: T,
    method: &'static str,
}

#[derive(Serialize, Debug, Clone)]
struct FpsJson {
    windows: usize,
    average: Option<f64>,
    lowest_5s_window: Option<f64>,
    about_1_percent_low: Option<f64>,
    highest_5s_window: Option<f64>,
    target: Option<f64>,
}

#[derive(Serialize, Debug, Clone)]
struct MemJson {
    vram_peak_gb: Option<f64>,
    vram_budget_gb: Option<f64>,
    vram_near_budget: Option<bool>,
    stream_refusals: usize,
    process_ram_peak_gb: Option<f64>,
    commit_headroom_low: bool,
}

#[derive(Serialize, Debug, Clone)]
struct SessionJson {
    started_utc: Option<String>,
    ended_utc: Option<String>,
    still_running: bool,
    minutes_played: Option<f64>,
    minutes_method: Option<&'static str>,
    exit_code: Option<i32>,
    crashes: Option<usize>,
    crashes_method: &'static str,
    furthest_point_in_log: &'static str,
}

#[derive(Serialize, Debug, Clone)]
struct LarpJson {
    build: Option<String>,
    label: String,
    local_build: String,
    release: Option<String>,
    source: String,
    log_build_line: Option<String>,
    log_version_build: Option<String>,
}

#[derive(Serialize, Debug, Clone)]
struct SummaryJson<'a> {
    format: u32,
    note: &'static str,
    launcher: &'a str,
    larp: LarpJson,
    pc: &'a SysInfo,
    settings: &'a ReportSettings,
    session: SessionJson,
    fps: Measured<FpsJson>,
    memory: Measured<MemJson>,
    hitches: Measured<BTreeMap<&'static str, usize>>,
    frametimes: Option<Measured<&'a FrameTimes>>,
    screenshots: &'a [String],
    files: &'a [String],
    report_values: Vec<ReportValue>,
}

const NOTE: &str = "Made by the larp Launcher's \"Export diagnostics\". Nothing was sent anywhere; user and computer names are masked.";

fn round1(v: Option<f64>) -> Option<f64> {
    v.map(|x| (x * 10.0).round() / 10.0)
}

/// summary.json.
pub fn summary_json(i: &Inputs) -> String {
    let f = &i.figures;
    let sess = i.session.as_ref();
    let exit = sess.and_then(|s| s.exit_code);
    let j = SummaryJson {
        format: 1,
        note: NOTE,
        launcher: &i.versions.launcher,
        larp: LarpJson {
            build: build_text(&i.versions),
            label: i.versions.larp.clone(),
            local_build: i.versions.build.clone(),
            release: i.versions.release.clone(),
            source: format!("{} · {}", i.versions.repo, i.versions.mode),
            log_build_line: f.build.clone(),
            log_version_build: f.larp_build.clone(),
        },
        pc: &i.sys,
        settings: &i.settings,
        session: SessionJson {
            started_utc: sess.map(|s| crate::debugmode::utc(s.start_unix)),
            ended_utc: sess.filter(|s| !s.open).map(|s| crate::debugmode::utc(s.end_unix)),
            still_running: sess.is_some_and(|s| s.open),
            minutes_played: round1(sess.and_then(|s| s.minutes)),
            minutes_method: sess.map(|s| if s.minutes_source == "launcher" { METHOD_MINUTES_LAUNCHER } else { METHOD_MINUTES_LOG }),
            exit_code: exit,
            crashes: sess.map(|_| crash_count(i.crash_entries, exit)),
            crashes_method: METHOD_CRASHES,
            furthest_point_in_log: match stage(f) {
                "input" => "the title got its input (main menu or later; the log cannot tell the menu from the world)",
                "frames" => "frames shown (first frame reached)",
                _ => "no frame in the log",
            },
        },
        fps: Measured {
            data: FpsJson {
                windows: f.windows,
                average: round1(f.avg_fps),
                lowest_5s_window: round1(f.low_window_fps),
                about_1_percent_low: round1(f.low1_fps),
                highest_5s_window: round1(f.high_window_fps),
                target: round1(f.target_fps),
            },
            method: METHOD_FPS,
        },
        memory: Measured {
            data: MemJson {
                vram_peak_gb: f.vram_peak_mb.map(gb),
                vram_budget_gb: f.vram_budget_mb.map(gb),
                vram_near_budget: f.vram_peak_mb.map(|_| f.vram_near_budget || f.stream_refusals > 0),
                stream_refusals: f.stream_refusals,
                process_ram_peak_gb: f.process_ram_peak_mb.map(gb),
                commit_headroom_low: f.commit_low,
            },
            method: METHOD_VRAM,
        },
        hitches: Measured { data: [("count", f.hitches), ("of_windows", f.windows)].into_iter().collect(), method: METHOD_HITCHES },
        frametimes: i.frametimes.as_ref().map(|ft| Measured { data: ft, method: METHOD_FRAMETIMES }),
        screenshots: &i.screenshots,
        files: &i.files,
        report_values: report_values(i),
    };
    serde_json::to_string_pretty(&j).unwrap_or_default()
}

fn or_unknown(v: Option<String>) -> String {
    v.filter(|s| !s.trim().is_empty()).unwrap_or_else(|| "unknown".into())
}

fn opt1(v: Option<f64>, unit: &str) -> String {
    v.map(|x| format!("{x:.1}{unit}")).unwrap_or_else(|| "unknown".into())
}

fn yes_no(v: Option<bool>) -> &'static str {
    match v {
        Some(true) => "yes",
        Some(false) => "no",
        None => "unknown",
    }
}

/// summary.md: the same facts as summary.json, readable and ready to paste.
pub fn summary_md(i: &Inputs) -> String {
    use std::fmt::Write as _;
    let f = &i.figures;
    let s = &i.settings;
    let sess = i.session.as_ref();
    let mut o = String::new();
    let _ = writeln!(o, "# larp diagnostics\n");
    let _ = writeln!(o, "_{NOTE}_\n");
    let _ = writeln!(o, "## Versions");
    let _ = writeln!(o, "- **larp build:** {}", or_unknown(build_text(&i.versions)));
    if let Some(b) = &f.build {
        let _ = writeln!(o, "- **larp's build line (play.log):** {b}");
    }
    if let Some(b) = &f.larp_build {
        let _ = writeln!(o, "- **larp's version line (play.log):** build {b}");
    }
    let _ = writeln!(o, "- **Source:** {} · {}", or_unknown(Some(i.versions.repo.clone())), or_unknown(Some(i.versions.mode.clone())));
    let _ = writeln!(o, "- **Launcher:** {}\n", or_unknown(Some(i.versions.launcher.clone())));
    let _ = writeln!(o, "## PC");
    let driver = if i.sys.driver.trim().is_empty() { String::new() } else { format!(", driver {}", i.sys.driver.trim()) };
    let vram = if i.sys.vram_gib > 0.0 { format!(", {:.0} GB VRAM", i.sys.vram_gib) } else { String::new() };
    let _ = writeln!(o, "- **GPU:** {}{driver}{vram}", or_unknown(Some(i.sys.gpu.clone())));
    let _ = writeln!(o, "- **CPU:** {} ({} threads)", or_unknown(Some(i.sys.cpu.clone())), i.sys.cores);
    let _ = writeln!(o, "- **RAM:** {:.0} GB", i.sys.ram_gib);
    let _ = writeln!(o, "- **Windows:** {}\n", or_unknown(Some(i.sys.windows.clone())));
    let _ = writeln!(o, "## Settings (from {})", s.source);
    let _ = writeln!(o, "- **Resolution:** {}", or_unknown(s.resolution.clone()));
    let _ = writeln!(o, "- **Upscaler:** {} · mode {}", or_unknown(s.upscaler.clone()), or_unknown(s.upscaler_mode.clone()));
    let _ =
        writeln!(o, "- **Frame generation:** {} (by {})", or_unknown(s.frame_generation.clone()), or_unknown(s.frame_generator.clone()));
    let _ = writeln!(o, "- **Frame rate cap:** {}", or_unknown(s.frame_rate.clone()));
    let _ = writeln!(o, "- **Ray tracing:** {}\n", yes_no(s.ray_tracing));
    let _ = writeln!(o, "## Session");
    match sess {
        Some(x) => {
            let end = if x.open {
                "not ended (still running, or the launcher was closed)".to_string()
            } else {
                crate::debugmode::utc(x.end_unix)
            };
            let _ = writeln!(o, "- **Start:** {}", crate::debugmode::utc(x.start_unix));
            let _ = writeln!(o, "- **End:** {end}");
            let method = if x.minutes_source == "launcher" { METHOD_MINUTES_LAUNCHER } else { METHOD_MINUTES_LOG };
            let _ = writeln!(o, "- **Minutes played:** {} _({method})_", opt1(x.minutes, ""));
            let exit = x.exit_code.map(|c| c.to_string()).unwrap_or_else(|| "unknown".into());
            let _ =
                writeln!(o, "- **Crashes:** {} _({METHOD_CRASHES})_ · last exit code {exit}", crash_count(i.crash_entries, x.exit_code));
        }
        None => {
            let _ = writeln!(o, "- no session found (no play.log timestamps, no run record)");
        }
    }
    let point = match stage(f) {
        "input" => "the title got its input (main menu or later; the log cannot tell the menu from the world)",
        "frames" => "frames shown (first frame reached)",
        _ => "no frame in the log",
    };
    let _ = writeln!(o, "- **Furthest point in the log:** {point}\n");
    let _ = writeln!(o, "## Frame rate (larp's 5-second statistics, in-world windows only)");
    let _ = writeln!(o, "- **Average:** {} FPS over {} windows", opt1(f.avg_fps, ""), f.windows);
    let _ = writeln!(o, "- **Lowest 5-s window:** {} FPS", opt1(f.low_window_fps, ""));
    let _ = writeln!(o, "- **About 1% low:** {} FPS", opt1(f.low1_fps, ""));
    let _ = writeln!(o, "- **Highest 5-s window:** {} FPS", opt1(f.high_window_fps, ""));
    let _ = writeln!(o, "- **Hitches:** {} of {} windows _({METHOD_HITCHES})_", f.hitches, f.windows);
    let _ = writeln!(o, "\n_{METHOD_FPS}_\n");
    let _ = writeln!(o, "## Memory");
    let budget = f.vram_budget_mb.map(|b| format!(" of a {:.1} GB budget", gb(b))).unwrap_or_default();
    let _ = writeln!(o, "- **VRAM peak:** {}{budget}", opt1(f.vram_peak_mb.map(gb), " GB"));
    let near = f.vram_peak_mb.map(|_| f.vram_near_budget || f.stream_refusals > 0);
    let _ = writeln!(o, "- **VRAM near the budget / out of VRAM:** {}", yes_no(near));
    let _ = writeln!(o, "- **RAM used by the game process (peak):** {}", opt1(f.process_ram_peak_mb.map(gb), " GB"));
    let _ = writeln!(o, "- **RAM full (commit headroom low):** {}", yes_no(f.first_frame.then_some(f.commit_low)));
    let _ = writeln!(o, "\n_{METHOD_VRAM} {METHOD_RAM} 1 GB = 1024 MB._\n");
    let _ = writeln!(o, "## Frame-time recording (PresentMon)");
    match &i.frametimes {
        Some(ft) => {
            let _ = writeln!(o, "- **File:** `frametimes/{}` ({} frames, {:.0} s, column {})", ft.file, ft.frames, ft.seconds, ft.column);
            let _ = writeln!(
                o,
                "- **Average:** {:.1} FPS · **1% low:** {:.1} FPS · longest frame {:.1} ms",
                ft.avg_fps, ft.low1_fps, ft.max_ms
            );
            let _ = writeln!(o, "\n_{METHOD_FRAMETIMES}_");
        }
        None => {
            let _ = writeln!(o, "- not recorded for this session (Start page: \"Record frame times with PresentMon\")");
        }
    }
    if !i.screenshots.is_empty() {
        let _ = writeln!(o, "\n## Screenshots\n- {}", i.screenshots.join(", "));
    }
    if !i.files.is_empty() {
        let _ = writeln!(o, "\n<details><summary>Files in this zip</summary>\n");
        for name in &i.files {
            let _ = writeln!(o, "- `{name}`");
        }
        let _ = writeln!(o, "\n</details>");
    }
    o
}

// ---------------------------------------------------------------- the zip

/// The zip's entries besides summary.md and summary.json: the session's play.log (masked), the
/// screenshots (`debugmode::shot_entries`, names masked) and the frame-time CSV (as it is: it
/// holds only exe names and numbers). Missing files are left out.
pub fn entries(play_log: &Path, shots: &[Shot], csv: Option<&Path>, masked_name: &dyn Fn(&str) -> String) -> Vec<Entry> {
    let mut out = Vec::new();
    if play_log.is_file() {
        out.push(Entry { name: "logs/play.log".into(), content: Content::Text(play_log.to_path_buf()) });
    }
    out.extend(crate::debugmode::shot_entries(shots, masked_name));
    if let Some(p) = csv.filter(|p| p.is_file()) {
        let name = p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| "frametimes.csv".into());
        out.push(Entry { name: format!("frametimes/{name}"), content: Content::Raw(p.to_path_buf()) });
    }
    out
}

/// All entries in zip order: summary.md, summary.json, then `rest`. `inputs.files` and
/// `inputs.screenshots` are filled from them first.
pub fn all_entries(inputs: &mut Inputs, rest: Vec<Entry>) -> Vec<Entry> {
    inputs.screenshots = rest.iter().filter_map(|e| e.name.strip_prefix("screenshots/")).map(str::to_string).collect();
    inputs.files = ["summary.md".to_string(), "summary.json".to_string()].into_iter().chain(rest.iter().map(|e| e.name.clone())).collect();
    let mut all = vec![
        Entry { name: "summary.md".into(), content: Content::Made(summary_md(inputs)) },
        Entry { name: "summary.json".into(), content: Content::Made(summary_json(inputs)) },
    ];
    all.extend(rest);
    all
}

/// The save dialog's default file name.
pub fn default_name(date: &str) -> String {
    format!("larp-diagnostics-{date}.zip")
}

#[cfg(test)]
#[path = "diag_tests.rs"]
mod tests;
