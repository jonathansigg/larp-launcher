//! Performance analysis of larp's play.log: frame times, hitches, pipeline waits, memory
//! pressure, each finding with its evidence (line numbers, times) and suggestions tied to the
//! launcher's settings. Pure: the caller reads the file and the settings (`logs::analyze`).
//!
//! Only what larp logs at its default level is read (larp main, `crates/larp-gpu`):
//! - `host.rs` `Meter::intervals_line`, every ~5 s: "times between presents over N frames:
//!   shortest … ms, median …, 95th percentile …, 99th …, longest …; change from one to the next:
//!   median … ms, 95th percentile …, largest …"
//! - `host.rs` the frame line after it: "F fps, M ms/frame (P ms preparing: …; G ms on the GPU;
//!   …), D draws/frame; dropped per frame: N without a host pipeline (K being made), …; the card
//!   about X% busy" and `card_memory_line`: "card memory, the system's count: the card's own in
//!   use A MB of a budget of B MB, the PC's shared with the card in use C MB of D MB"
//! - `pipeline/make.rs`: "pipeline: a draw or dispatch waited for its pipeline in play" (ms=,
//!   waits of 250 ms and more once the title has its input), "… is still waiting for it" (60 s),
//!   "pipelines: every queued one is made, the title gets its input", the residency line
//!   (keep_graphics_pipelines=), the commit headroom warnings, "pipelines: draws and dispatches
//!   wait for every pipeline being made" (on=)
//! - `stall.rs`: "stall: no frame begun for N s"
//! - `pager.rs` `refusals_line`: "streamed memory: N refusals of X MB in all for the title's
//!   budget … (in use U MB of a B MB budget, <from>)"
//! - `host.rs`: "host submission: slow, over 250 ms" (ms=), "card wait: not ended after 10 s",
//!   "card memory the CPU maps" (supported=, NVAPI CVV), `frame.rs` "frame interval: asked by the
//!   title interval=16.667ms"
//!
//! DStorage, pager and CPU/GPU split details are debug-level in larp and not looked for.

use crate::ini::Setting;
use crate::stores::{StartSetting, Store};
use serde::Serialize;
use std::collections::BTreeMap;

/// How bad a finding is; the order sorts the worst first.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Severity {
    Error,
    Warn,
    Info,
}

/// A line of the log a finding rests on.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Evidence {
    /// 1-based line number in the analysed text.
    pub line: usize,
    /// The line's time of day ("10:21:10"), when it has a timestamp.
    pub time: Option<String>,
    /// The line, ANSI colours removed, cut to `EVIDENCE_CHARS`.
    pub text: String,
}

/// A settings value a suggestion writes (the shape of `settings::Change`).
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct SetValue {
    pub store: Store,
    pub section: String,
    pub key: String,
    pub value: String,
    /// The value it replaces.
    pub current: String,
}

/// What to do about a finding: text only, a value to write ("Anwenden") or a field to show
/// ("Zur Einstellung", the settings page's `data-id`).
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Suggestion {
    pub id: &'static str,
    pub params: BTreeMap<String, String>,
    pub set: Option<SetValue>,
    pub jump: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Finding {
    pub id: &'static str,
    pub severity: Severity,
    pub params: BTreeMap<String, String>,
    pub evidence: Vec<Evidence>,
    pub suggestions: Vec<Suggestion>,
}

/// The frame-time summary of the windows in play.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Summary {
    /// Report windows (about 5 s each) looked at.
    pub windows: usize,
    pub avg_fps: f64,
    /// About the 1% low: 1000 / the frame-weighted mean of the windows' 99th percentiles.
    pub low1_fps: f64,
    pub median_ms: f64,
    /// Windows with a hitch (`is_hitch`).
    pub hitches: usize,
    /// The frame rate the title asks for ("frame interval: asked by the title").
    pub target_fps: Option<f64>,
    /// Frames per second of each window, oldest first (the sparkline).
    pub series: Vec<f64>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Analysis {
    pub lines: usize,
    pub summary: Option<Summary>,
    pub findings: Vec<Finding>,
    /// The log holds larp's report lines at all (a larp too old, or a run too short, has none).
    pub has_reports: bool,
}

/// What the suggestions depend on besides the log: the installed RAM and the current settings
/// (`settings::load_all`).
#[derive(Debug, Clone, Default)]
pub struct Context {
    pub ram_gib: Option<f64>,
    pub game: Vec<Setting>,
    pub start: Vec<StartSetting>,
}

/// Longest evidence line kept.
pub const EVIDENCE_CHARS: usize = 320;
/// Evidence lines per finding.
const EVIDENCE_MAX: usize = 4;

/// One report window: the presents line and the frame line after it.
#[derive(Debug, Clone, Default, PartialEq)]
struct Window {
    line: usize,
    frames: f64,
    median: f64,
    p99: f64,
    longest: f64,
    step_p95: f64,
    fps: Option<f64>,
    ms: Option<f64>,
    dropped: f64,
    making: f64,
    busy: Option<f64>,
    frame_line: usize,
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct CardMem {
    line: usize,
    own_used: f64,
    own_budget: f64,
}

/// A line split into its parts: tracing's `<time>  LEVEL target: message`, or larp's plain
/// `<word>   message` lines (no time, no level).
struct Parsed<'a> {
    time: Option<&'a str>,
    text: &'a str,
}

fn parse_line(line: &str) -> Parsed<'_> {
    let b = line.as_bytes();
    if b.len() > 20 && b[4] == b'-' && b[10] == b'T' && b[..4].iter().all(u8::is_ascii_digit) {
        if let Some(z) = line[..line.len().min(40)].find('Z') {
            return Parsed { time: Some(&line[11..19.min(z)]), text: line[z + 1..].trim_start() };
        }
    }
    Parsed { time: None, text: line }
}

/// Days from 1970-01-01 to the civil date (Howard Hinnant's `days_from_civil`).
fn days_from_civil(y: i64, m: i64, d: i64) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let doy = (153 * (m + if m > 2 { -3 } else { 9 }) + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

/// A tracing line's timestamp (`2026-12-09T10:21:00.211960Z …`) as seconds since 1970.
fn line_unix(line: &str) -> Option<u64> {
    let b = line.as_bytes();
    if b.len() < 20 || b[4] != b'-' || b[7] != b'-' || b[10] != b'T' || b[13] != b':' || b[16] != b':' {
        return None;
    }
    let num = |r: std::ops::Range<usize>| line.get(r)?.parse::<i64>().ok();
    let days = days_from_civil(num(0..4)?, num(5..7)?, num(8..10)?);
    let secs = days * 86_400 + num(11..13)? * 3600 + num(14..16)? * 60 + num(17..19)?;
    u64::try_from(secs).ok()
}

/// The number at the start of `s` (digits, one dot, a leading minus).
fn lead_num(s: &str) -> Option<(f64, &str)> {
    let end = s.char_indices().find(|&(i, c)| !(c.is_ascii_digit() || c == '.' || (i == 0 && c == '-'))).map_or(s.len(), |(i, _)| i);
    let n = s[..end].trim_end_matches('.');
    Some((n.parse().ok()?, &s[end..]))
}

/// The number right after `key` in `s`, and the rest after it.
fn num_after<'a>(s: &'a str, key: &str) -> Option<(f64, &'a str)> {
    let at = s.find(key)? + key.len();
    lead_num(&s[at..])
}

/// The number right before `key` in `s`.
fn num_before(s: &str, key: &str) -> Option<f64> {
    let at = s.find(key)?;
    let head = &s[..at];
    let start = head.char_indices().rev().find(|&(_, c)| !(c.is_ascii_digit() || c == '.')).map_or(0, |(i, c)| i + c.len_utf8());
    head[start..].parse().ok()
}

/// A tracing field `name=value` (the word after it).
fn field<'a>(s: &'a str, name: &str) -> Option<&'a str> {
    let key = format!(" {name}=");
    let at = s.find(&key)? + key.len();
    let rest = &s[at..];
    Some(rest.split(' ').next().unwrap_or("").trim_matches('"'))
}

fn field_num(s: &str, name: &str) -> Option<f64> {
    field(s, name).and_then(|v| lead_num(v).map(|(n, _)| n))
}

fn parse_presents(text: &str) -> Option<Window> {
    let (frames, rest) = num_after(text, "times between presents over ")?;
    let (_, rest) = num_after(rest, "shortest ")?;
    let (median, rest) = num_after(rest, "median ")?;
    let (_, rest) = num_after(rest, "95th percentile ")?;
    let (p99, rest) = num_after(rest, "99th ")?;
    let (longest, rest) = num_after(rest, "longest ")?;
    let (step_p95, _) =
        num_after(rest, "change from one to the next: median ").and_then(|(_, r)| num_after(r, "95th percentile ")).unwrap_or((0.0, ""));
    Some(Window { frames, median, p99, longest, step_p95, ..Window::default() })
}

/// The frame line: (fps, ms/frame, dropped per frame, being made, busy %).
fn parse_frame(text: &str) -> Option<(f64, f64, f64, f64, Option<f64>)> {
    if !text.contains(" ms/frame (") {
        return None;
    }
    let fps = num_before(text, " fps, ")?;
    let (ms, _) = num_after(text, " fps, ")?;
    let dropped = num_after(text, "dropped per frame: ").map_or(0.0, |(n, _)| n);
    let making = num_after(text, "without a host pipeline (").map_or(0.0, |(n, _)| n);
    let busy = num_after(text, "the card about ").map(|(n, _)| n);
    Some((fps, ms, dropped, making, busy))
}

fn parse_card_mem(text: &str) -> Option<(f64, f64)> {
    let rest = &text[text.find("card memory, the system's count:")?..];
    let (used, rest) = num_after(rest, "the card's own in use ")?;
    let (budget, _) = num_after(rest, "of a budget of ")?;
    Some((used, budget))
}

/// The options larp says it read from settings.ini ("… options set: key=value, …").
fn parse_settings_line(text: &str) -> Option<BTreeMap<String, String>> {
    let at = text.find(" options set: ")? + " options set: ".len();
    Some(text[at..].split(", ").filter_map(|kv| kv.split_once('=')).map(|(k, v)| (k.trim().to_string(), v.trim().to_string())).collect())
}

/// A hitch: the window's longest time between presents is at least twice its median and 25 ms
/// more than it.
fn is_hitch(w: &Window) -> bool {
    w.longest >= (2.0 * w.median).max(w.median + 25.0)
}

/// Uneven pacing: the 95th percentile of the change from one present time to the next is at
/// least 4 ms and a quarter of the median.
fn is_uneven(w: &Window) -> bool {
    w.step_p95 >= (0.25 * w.median).max(4.0)
}

fn evidence(lines: &[&str], n: usize) -> Evidence {
    let raw = lines.get(n.wrapping_sub(1)).copied().unwrap_or("");
    let p = parse_line(raw);
    let text: String = if raw.chars().count() > EVIDENCE_CHARS {
        raw.chars().take(EVIDENCE_CHARS - 1).chain(std::iter::once('…')).collect()
    } else {
        raw.to_string()
    };
    Evidence { line: n, time: p.time.map(str::to_string), text }
}

fn params(pairs: &[(&str, String)]) -> BTreeMap<String, String> {
    pairs.iter().map(|(k, v)| (k.to_string(), v.clone())).collect()
}

fn f0(x: f64) -> String {
    format!("{x:.0}")
}

fn f1(x: f64) -> String {
    format!("{x:.1}")
}

/// Everything read from the log, line by line.
#[derive(Default)]
struct Scan {
    windows: Vec<Window>,
    mems: Vec<CardMem>,
    input_line: Option<usize>,
    pipeline_waits: Vec<(usize, f64)>,
    still_waiting: Vec<(usize, f64)>,
    stalls: Vec<(usize, f64)>,
    refusals: Vec<(usize, f64, f64, f64, f64, String)>,
    commit_low: Vec<(usize, bool)>,
    slow_gpu: Vec<(usize, f64)>,
    card_waits: Vec<usize>,
    cpu_maps_off: Option<(usize, bool)>,
    keep_pipelines: Option<bool>,
    waits_for_all: Option<bool>,
    interval_ms: Option<f64>,
    log_settings: BTreeMap<String, String>,
    nvidia: bool,
    ram_gib: Option<f64>,
    fg_available: bool,
    /// larp_gpu::shadow "memory: process N MB private and resident": (line, MB).
    proc_mem: Vec<(usize, f64)>,
    /// The first and the last timestamp, seconds since 1970 (UTC, as tracing writes them).
    first_unix: Option<u64>,
    last_unix: Option<u64>,
    /// larp's plain `build` line ("Xbox Series master (<hash>)").
    build: Option<String>,
    /// larp_gpu::host "larp build dev build=…": the build= field.
    larp_build: Option<String>,
    /// "host ray tracing: on" / "… off".
    ray_tracing: Option<bool>,
    /// "host device: selected … adapter=<name> vendor=…".
    adapter: Option<String>,
}

fn scan(lines: &[&str]) -> Scan {
    let mut s = Scan::default();
    let mut pending: Option<Window> = None;
    for (i, raw) in lines.iter().enumerate() {
        let n = i + 1;
        let text = parse_line(raw).text;
        if let Some(t) = line_unix(raw) {
            s.first_unix.get_or_insert(t);
            s.last_unix = Some(t);
        }
        if let Some(mut w) = parse_presents(text) {
            w.line = n;
            if let Some(p) = pending.take() {
                s.windows.push(p);
            }
            pending = Some(w);
        } else if let Some((fps, ms, dropped, making, busy)) = parse_frame(text) {
            let mut w = pending.take().unwrap_or(Window { line: n, ..Window::default() });
            w.fps = Some(fps);
            w.ms = Some(ms);
            w.dropped = dropped;
            w.making = making;
            w.busy = busy;
            w.frame_line = n;
            if w.frames == 0.0 {
                // a frame line without its presents line: an average only
                w.median = ms;
                w.p99 = ms;
                w.longest = ms;
                w.frames = (fps * 5.0).round();
            }
            s.windows.push(w);
        } else if let Some((own_used, own_budget)) = parse_card_mem(text) {
            s.mems.push(CardMem { line: n, own_used, own_budget });
        } else if text.contains("pipeline: a draw or dispatch waited for its pipeline in play") {
            s.pipeline_waits.push((n, field_num(text, "ms").unwrap_or(0.0)));
        } else if text.contains("pipeline: a draw or dispatch is still waiting for it") {
            s.still_waiting.push((n, field_num(text, "s").unwrap_or(60.0)));
        } else if text.contains("the title gets its input") {
            s.input_line.get_or_insert(n);
        } else if let Some((secs, _)) = num_after(text, "stall: no frame begun for ") {
            s.stalls.push((n, secs));
        } else if text.contains("streamed memory: ") && text.contains("for the title's budget") {
            let refused = num_after(text, "streamed memory: ").map_or(0.0, |(v, _)| v);
            let mb = num_after(text, " of ").map_or(0.0, |(v, _)| v);
            let used = num_after(text, "(in use ").map_or(0.0, |(v, _)| v);
            let budget = num_after(text, " MB of a ").map_or(0.0, |(v, _)| v);
            let from = text
                .find(" MB budget, ")
                .map(|at| &text[at + " MB budget, ".len()..])
                .and_then(|r| r.split(')').next())
                .unwrap_or("")
                .to_string();
            if refused > 0.0 {
                s.refusals.push((n, refused, mb, used, budget, from));
            }
        } else if text.contains("Windows commit headroom is low") {
            s.commit_low.push((n, false));
        } else if text.contains("Windows commit headroom fell below") {
            s.commit_low.push((n, true));
        } else if text.contains("host submission: slow") {
            s.slow_gpu.push((n, field_num(text, "ms").unwrap_or(250.0)));
        } else if text.contains("card wait: not ended after") {
            s.card_waits.push(n);
        } else if text.contains("card memory the CPU maps") {
            let off = field(text, "supported") == Some("false");
            s.cpu_maps_off = off.then_some((n, text.contains("NVAPI CVV is not larger than 256 MiB")));
        } else if text.contains("pipelines: graphics pipeline residency") {
            s.keep_pipelines = field(text, "keep_graphics_pipelines").map(|v| v == "true");
        } else if text.contains("draws and dispatches wait for every pipeline being made") {
            s.waits_for_all = field(text, "on").map(|v| v == "true");
        } else if text.contains("frame interval: asked by the title") {
            if let Some(v) = field_num(text, "interval").filter(|v| *v > 0.0) {
                s.interval_ms = Some(v);
            }
        } else if let Some(m) = parse_settings_line(text) {
            s.log_settings = m;
        } else if text.contains("host device: selected") {
            s.nvidia = field(text, "vendor") == Some("0x10de");
            s.adapter = text
                .find(" adapter=")
                .map(|at| &text[at + " adapter=".len()..])
                .map(|r| r.find(" vendor=").map_or(r, |e| &r[..e]).trim().to_string())
                .filter(|a| !a.is_empty());
        } else if let Some(mb) =
            text.find("memory: process ").and_then(|at| lead_num(&text[at + "memory: process ".len()..]).map(|(n, _)| n))
        {
            s.proc_mem.push((n, mb));
        } else if text.contains("host ray tracing: on") {
            s.ray_tracing = Some(true);
        } else if text.contains("host ray tracing: off") {
            s.ray_tracing = Some(false);
        } else if text.contains(": larp build ") && text.contains(" build=") {
            s.larp_build = field(text, "build").map(str::to_string).filter(|b| !b.is_empty());
        } else if let Some(rest) = text.strip_prefix("build ").filter(|_| parse_line(raw).time.is_none()) {
            s.build = Some(rest.trim().to_string()).filter(|b| !b.is_empty());
        } else if text.contains("host pipeline workers: started") {
            s.ram_gib =
                field(text, "ram_gib").and_then(|v| v.strip_prefix("Some(").map(|v| v.trim_end_matches(')'))).and_then(|v| v.parse().ok());
        } else if text.contains("frame generation by DLSS available") || text.contains("frame generation by FSR available") {
            s.fg_available = true;
        }
    }
    if let Some(p) = pending {
        s.windows.push(p);
    }
    s
}

/// The setting `key` of the context: the Settings store first, then the start options.
struct Found<'a> {
    store: Store,
    section: &'a str,
    value: &'a str,
    choices: &'a [String],
    range: Option<(f64, f64)>,
}

fn find<'a>(ctx: &'a Context, key: &str) -> Option<Found<'a>> {
    if let Some(s) = ctx.game.iter().rev().find(|s| s.key == key) {
        return Some(Found { store: Store::Settings, section: &s.section, value: &s.value, choices: &s.choices, range: s.range });
    }
    ctx.start.iter().find(|s| s.setting.key == key).map(|s| Found {
        store: s.store,
        section: "",
        value: &s.setting.value,
        choices: &s.setting.choices,
        range: s.setting.range,
    })
}

/// The settings page's id of a field (`app.js` startId / gameId).
fn field_id(f: &Found, key: &str) -> String {
    match f.store {
        Store::Settings => format!("g|{}|{key}", f.section),
        store => format!("s|{}|{key}", serde_json::to_value(store).ok().and_then(|v| v.as_str().map(str::to_string)).unwrap_or_default()),
    }
}

/// "Anwenden": `key` to `value`, when the setting exists, takes the value and does not have it.
fn set(ctx: &Context, id: &'static str, key: &str, value: &str, p: &[(&str, String)]) -> Option<Suggestion> {
    let f = find(ctx, key)?;
    if f.value.eq_ignore_ascii_case(value) {
        return None;
    }
    let ok = f.choices.iter().any(|c| c.eq_ignore_ascii_case(value))
        || (f.choices.is_empty() && f.range.is_none())
        || f.range.is_some_and(|(lo, hi)| value.parse::<f64>().is_ok_and(|v| v >= lo && v <= hi));
    if !ok {
        return None;
    }
    let mut params = params(p);
    params.insert("value".into(), value.into());
    params.insert("current".into(), f.value.into());
    Some(Suggestion {
        id,
        params,
        set: Some(SetValue {
            store: f.store,
            section: f.section.to_string(),
            key: key.to_string(),
            value: value.to_string(),
            current: f.value.to_string(),
        }),
        jump: Some(field_id(&f, key)),
    })
}

/// "Zur Einstellung" only.
fn jump(ctx: &Context, id: &'static str, key: &str) -> Option<Suggestion> {
    let f = find(ctx, key)?;
    Some(Suggestion { id, params: params(&[("current", f.value.to_string())]), set: None, jump: Some(field_id(&f, key)) })
}

fn tip(id: &'static str) -> Suggestion {
    Suggestion { id, params: BTreeMap::new(), set: None, jump: None }
}

/// The value of `key` now: the settings file's, else what larp logged at the start.
fn value_of<'a>(ctx: &'a Context, s: &'a Scan, key: &str) -> Option<&'a str> {
    find(ctx, key).map(|f| f.value).filter(|v| !v.eq_ignore_ascii_case("default")).or_else(|| s.log_settings.get(key).map(String::as_str))
}

/// The upscaler mode one step smaller than `current` (larp's order); a wide output (5120 px and
/// more) goes straight to performance.
fn smaller_mode(current: Option<&str>, wide: bool) -> Option<&'static str> {
    const ORDER: [&str; 6] = ["native", "ultra quality", "quality", "balanced", "performance", "ultra performance"];
    let at = current.and_then(|c| ORDER.iter().position(|m| m.eq_ignore_ascii_case(c)));
    let next = match at {
        Some(i) if i >= 4 => return None,
        Some(i) => ORDER[(i + 1).max(if wide { 4 } else { 0 })],
        None => {
            if wide {
                "performance"
            } else {
                "balanced"
            }
        }
    };
    Some(next)
}

/// The windows in play: after the title got its input, else those not building pipelines
/// (fewer than 500 pipelines being made).
fn in_play_windows(s: &Scan) -> Vec<&Window> {
    match s.input_line {
        Some(at) => s.windows.iter().filter(|w| w.line > at).collect(),
        None => s.windows.iter().filter(|w| w.making <= 500.0).collect(),
    }
}

/// A window's frames per second: its frame line's, else 1000 / its median.
fn window_fps(w: &Window) -> f64 {
    w.fps.unwrap_or(if w.median > 0.0 { 1000.0 / w.median } else { 0.0 })
}

/// The frame-time summary of `in_play`; None without windows.
fn summarize(in_play: &[&Window], target: Option<f64>) -> Option<Summary> {
    if in_play.is_empty() {
        return None;
    }
    let frames: f64 = in_play.iter().map(|w| w.frames.max(1.0)).sum();
    let secs: f64 = in_play.iter().map(|w| w.frames.max(1.0) * w.ms.unwrap_or(w.median) / 1000.0).sum();
    let p99: f64 = in_play.iter().map(|w| w.frames.max(1.0) * w.p99).sum::<f64>() / frames;
    let mut medians: Vec<f64> = in_play.iter().map(|w| w.median).collect();
    medians.sort_by(f64::total_cmp);
    Some(Summary {
        windows: in_play.len(),
        avg_fps: if secs > 0.0 { frames / secs } else { 0.0 },
        low1_fps: if p99 > 0.0 { 1000.0 / p99 } else { 0.0 },
        median_ms: medians[medians.len() / 2],
        hitches: in_play.iter().filter(|w| is_hitch(w)).count(),
        target_fps: target,
        series: in_play.iter().map(|w| window_fps(w)).collect(),
    })
}

/// What a test report asks for, read from play.log (`figures`). Every frame figure comes from
/// larp's 5-second report windows in play (`in_play_windows`), never from single frames.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct Figures {
    /// Report windows in play.
    pub windows: usize,
    /// Frame-weighted average of the windows in play.
    pub avg_fps: Option<f64>,
    /// The slowest window's frames per second.
    pub low_window_fps: Option<f64>,
    /// About the 1% low (`Summary::low1_fps`).
    pub low1_fps: Option<f64>,
    /// The fastest window's frames per second.
    pub high_window_fps: Option<f64>,
    /// Windows with a hitch.
    pub hitches: usize,
    pub target_fps: Option<f64>,
    /// The highest "the card's own in use" of the whole log, and its budget then (MB).
    pub vram_peak_mb: Option<f64>,
    pub vram_budget_mb: Option<f64>,
    /// A card-memory line with at least `NEAR_BUDGET` of the budget in use.
    pub vram_near_budget: bool,
    /// Refusals of streamed memory for the title's budget.
    pub stream_refusals: usize,
    /// The highest "memory: process N MB private and resident" (MB).
    pub process_ram_peak_mb: Option<f64>,
    /// Windows' commit memory ran short ("Windows commit headroom is low / fell below").
    pub commit_low: bool,
    /// At least one report of presents: the game showed frames.
    pub first_frame: bool,
    /// larp logged that the title gets its input.
    pub input_reached: bool,
    /// Seconds from the log's first to its last timestamp.
    pub log_seconds: Option<u64>,
    pub log_first_unix: Option<u64>,
    pub log_last_unix: Option<u64>,
    /// larp's build line and the build= of its version line.
    pub build: Option<String>,
    pub larp_build: Option<String>,
    /// The options larp read from settings.ini ("… options set: …").
    pub settings: BTreeMap<String, String>,
    /// "host ray tracing: on/off".
    pub ray_tracing: Option<bool>,
    /// The adapter larp picked.
    pub adapter: Option<String>,
}

/// The share of the card's budget in use that counts as "near the budget".
pub const NEAR_BUDGET: f64 = 0.9;

/// The figures of play.log's text `text` (ANSI codes allowed).
pub fn figures(text: &str) -> Figures {
    let clean: Vec<String> = text.lines().map(crate::common::strip_ansi).collect();
    let lines: Vec<&str> = clean.iter().map(String::as_str).collect();
    let s = scan(&lines);
    let in_play = in_play_windows(&s);
    let target = s.interval_ms.map(|ms| 1000.0 / ms);
    let sum = summarize(&in_play, target);
    let fps: Vec<f64> = in_play.iter().map(|w| window_fps(w)).filter(|f| *f > 0.0).collect();
    let peak = s.mems.iter().max_by(|a, b| a.own_used.total_cmp(&b.own_used));
    Figures {
        windows: in_play.len(),
        avg_fps: sum.as_ref().map(|x| x.avg_fps),
        low_window_fps: fps.iter().copied().reduce(f64::min),
        low1_fps: sum.as_ref().map(|x| x.low1_fps).filter(|v| *v > 0.0),
        high_window_fps: fps.iter().copied().reduce(f64::max),
        hitches: sum.as_ref().map_or(0, |x| x.hitches),
        target_fps: target,
        vram_peak_mb: peak.map(|m| m.own_used),
        vram_budget_mb: peak.map(|m| m.own_budget).filter(|b| *b > 0.0),
        vram_near_budget: s.mems.iter().any(|m| m.own_budget > 0.0 && m.own_used >= NEAR_BUDGET * m.own_budget),
        stream_refusals: s.refusals.len(),
        process_ram_peak_mb: s.proc_mem.iter().map(|x| x.1).reduce(f64::max),
        commit_low: !s.commit_low.is_empty(),
        first_frame: !s.windows.is_empty(),
        input_reached: s.input_line.is_some(),
        log_seconds: s.first_unix.zip(s.last_unix).map(|(a, b)| b.saturating_sub(a)),
        log_first_unix: s.first_unix,
        log_last_unix: s.last_unix,
        build: s.build,
        larp_build: s.larp_build,
        settings: s.log_settings,
        ray_tracing: s.ray_tracing,
        adapter: s.adapter,
    }
}

/// Analyses play.log's text with the settings in `ctx`.
pub fn analyze(text: &str, ctx: &Context) -> Analysis {
    let clean: Vec<String> = text.lines().map(crate::common::strip_ansi).collect();
    let lines: Vec<&str> = clean.iter().map(String::as_str).collect();
    let s = scan(&lines);
    let ev = |n: usize| evidence(&lines, n);
    let mut out = Vec::new();
    let ram = ctx.ram_gib.or(s.ram_gib);
    let has_reports = !s.windows.is_empty();

    let in_play = in_play_windows(&s);
    let building: Vec<&Window> = s.windows.iter().filter(|w| w.making > 500.0 && s.input_line.is_none_or(|at| w.line < at)).collect();
    if in_play.is_empty() && building.len() >= 2 {
        let first = building[0];
        let last = building[building.len() - 1];
        out.push(Finding {
            id: "building",
            severity: Severity::Info,
            params: params(&[("left", f0(last.making)), ("from", f0(first.making))]),
            evidence: vec![ev(first.frame_line.max(first.line)), ev(last.frame_line.max(last.line))],
            suggestions: vec![tip("let_build")],
        });
    }

    let target = s.interval_ms.map(|ms| 1000.0 / ms);
    let summary = summarize(&in_play, target);

    let width = value_of(ctx, &s, "resolution").and_then(|r| r.split('x').next()).and_then(|w| w.parse::<u32>().ok());
    let wide = width.is_some_and(|w| w >= 5120);
    let fg_off = value_of(ctx, &s, "frame_generation").is_some_and(|v| v.eq_ignore_ascii_case("off"));

    // too few frames per second for what the title asks for
    if let (Some(sum), Some(target)) = (&summary, target) {
        if sum.windows >= 2 && sum.avg_fps < 0.9 * target {
            let busy: Vec<f64> = in_play.iter().filter_map(|w| w.busy).collect();
            let mean_busy = (!busy.is_empty()).then(|| busy.iter().sum::<f64>() / busy.len() as f64);
            let (id, mut sug) = match mean_busy {
                Some(b) if b >= 90.0 => ("low_fps_gpu", Vec::new()),
                Some(b) if b <= 60.0 => ("low_fps_cpu", Vec::new()),
                _ => ("low_fps", Vec::new()),
            };
            if id != "low_fps_cpu" {
                if let Some(m) = smaller_mode(value_of(ctx, &s, "upscaler_mode"), wide) {
                    let id = if wide && m == "performance" { "upscaler_mode_wide" } else { "upscaler_mode" };
                    sug.extend(set(ctx, id, "upscaler_mode", m, &[]));
                }
                if fg_off && s.fg_available {
                    sug.extend(set(ctx, "frame_gen", "frame_generation", "2x", &[]));
                }
            }
            // a cap the PC holds: the highest of larp's values under the average
            let cap = [60.0, 40.0, 30.0].into_iter().find(|c| *c <= sum.avg_fps * 1.02 && *c < target - 0.5);
            if let Some(cap) = cap {
                sug.extend(set(ctx, "frame_rate", "frame_rate", &f0(cap), &[]));
            }
            if id == "low_fps_cpu" {
                sug.push(tip("close_apps"));
            }
            let worst = in_play.iter().min_by(|a, b| a.fps.unwrap_or(0.0).total_cmp(&b.fps.unwrap_or(0.0))).copied();
            out.push(Finding {
                id,
                severity: Severity::Warn,
                params: params(&[("avg", f0(sum.avg_fps)), ("target", f0(target)), ("busy", mean_busy.map(f0).unwrap_or_default())]),
                evidence: worst.map(|w| vec![ev(w.frame_line.max(w.line))]).unwrap_or_default(),
                suggestions: sug,
            });
        }
    }

    // pipelines made while playing
    if !s.pipeline_waits.is_empty() || !s.still_waiting.is_empty() {
        let max =
            s.pipeline_waits.iter().map(|w| w.1).fold(0.0, f64::max).max(s.still_waiting.iter().map(|w| w.1 * 1000.0).fold(0.0, f64::max));
        let n = s.pipeline_waits.len() + s.still_waiting.len();
        let mut sug = Vec::new();
        if ram.is_some_and(|r| r >= 63.5) && s.keep_pipelines != Some(true) {
            sug.extend(set(ctx, "keep_pipelines_on", "keep_graphics_pipelines", "on", &[("ram", f0(ram.unwrap_or(0.0)))]));
        }
        sug.push(tip("let_build"));
        let mut evs: Vec<usize> = s.pipeline_waits.iter().chain(&s.still_waiting).map(|w| w.0).collect();
        evs.sort_unstable();
        out.push(Finding {
            id: "pipeline_waits",
            severity: if n >= 3 || max >= 500.0 { Severity::Warn } else { Severity::Info },
            params: params(&[("n", n.to_string()), ("max", f0(max))]),
            evidence: evs.into_iter().take(EVIDENCE_MAX).map(ev).collect(),
            suggestions: sug,
        });
    }

    // hitches between presents
    let hitches: Vec<&&Window> = in_play.iter().filter(|w| is_hitch(w)).collect();
    if hitches.len() >= 2 || (hitches.len() == 1 && in_play.len() <= 10) {
        let worst = hitches.iter().map(|w| w.longest).fold(0.0, f64::max);
        let mut sug = Vec::new();
        if s.pipeline_waits.is_empty() && ram.is_some_and(|r| r >= 63.5) && s.keep_pipelines != Some(true) {
            sug.extend(set(ctx, "keep_pipelines_on", "keep_graphics_pipelines", "on", &[("ram", f0(ram.unwrap_or(0.0)))]));
        }
        sug.push(tip("close_overlays"));
        out.push(Finding {
            id: "hitches",
            severity: if hitches.len() * 10 >= in_play.len() { Severity::Warn } else { Severity::Info },
            params: params(&[("n", hitches.len().to_string()), ("of", in_play.len().to_string()), ("max", f0(worst))]),
            evidence: hitches.iter().take(EVIDENCE_MAX).map(|w| ev(w.line)).collect(),
            suggestions: sug,
        });
    }

    // uneven frame pacing
    let uneven: Vec<&&Window> = in_play.iter().filter(|w| is_uneven(w) && !is_hitch(w)).collect();
    if in_play.len() >= 2 && uneven.len() * 4 >= in_play.len() && !uneven.is_empty() {
        let step = uneven.iter().map(|w| w.step_p95).fold(0.0, f64::max);
        let mut sug = Vec::new();
        if let (Some(sum), Some(target)) = (&summary, target) {
            let cap = [60.0, 40.0, 30.0].into_iter().find(|c| *c <= sum.low1_fps.max(sum.avg_fps * 0.85) && *c < target - 0.5);
            if let Some(cap) = cap {
                sug.extend(set(ctx, "frame_rate_stable", "frame_rate", &f0(cap), &[]));
            }
        }
        sug.push(tip("close_overlays"));
        out.push(Finding {
            id: "pacing",
            severity: Severity::Info,
            params: params(&[("n", uneven.len().to_string()), ("of", in_play.len().to_string()), ("step", f1(step))]),
            evidence: uneven.iter().take(EVIDENCE_MAX).map(|w| ev(w.line)).collect(),
            suggestions: sug,
        });
    }

    // draws dropped for want of a pipeline
    let dropping: Vec<&&Window> = in_play.iter().filter(|w| w.dropped >= 1.0).collect();
    if !dropping.is_empty() {
        let max = dropping.iter().map(|w| w.dropped).fold(0.0, f64::max);
        let mut sug = Vec::new();
        if s.waits_for_all != Some(true) {
            sug.extend(set(ctx, "pipeline_wait", "pipeline_wait", "8", &[]));
        }
        sug.push(tip("let_build"));
        out.push(Finding {
            id: "dropped_draws",
            severity: Severity::Info,
            params: params(&[("max", f0(max)), ("n", dropping.len().to_string())]),
            evidence: dropping.iter().take(EVIDENCE_MAX).map(|w| ev(w.frame_line.max(w.line))).collect(),
            suggestions: sug,
        });
    }

    // the game stopped
    if !s.stalls.is_empty() {
        let max = s.stalls.iter().map(|x| x.1).fold(0.0, f64::max);
        out.push(Finding {
            id: "stalls",
            severity: Severity::Error,
            params: params(&[("n", s.stalls.len().to_string()), ("s", f0(max))]),
            evidence: s.stalls.iter().take(EVIDENCE_MAX).map(|x| ev(x.0)).collect(),
            suggestions: vec![tip("close_overlays"), tip("report")],
        });
    }

    // the card's memory full
    let mems: Vec<&CardMem> = s.mems.iter().filter(|m| m.own_budget > 0.0 && m.own_used >= 0.95 * m.own_budget).collect();
    if !mems.is_empty() {
        let m = mems.iter().max_by(|a, b| (a.own_used / a.own_budget).total_cmp(&(b.own_used / b.own_budget))).copied().unwrap_or(mems[0]);
        let mut sug = Vec::new();
        let budget = (((m.own_budget / 4.0) / 500.0).floor() * 500.0).clamp(1500.0, 6000.0);
        let current_budget = value_of(ctx, &s, "stream_budget").and_then(|v| v.parse::<f64>().ok());
        if current_budget.is_none_or(|c| c > budget) {
            sug.extend(set(ctx, "stream_budget", "stream_budget", &f0(budget), &[]));
        }
        if value_of(ctx, &s, "texture_detail").is_none_or(|v| v.eq_ignore_ascii_case("full")) {
            sug.extend(set(ctx, "texture_down", "texture_detail", "1 level down", &[]));
        }
        if let Some(mode) = smaller_mode(value_of(ctx, &s, "upscaler_mode"), wide) {
            sug.extend(set(ctx, "upscaler_mode", "upscaler_mode", mode, &[]));
        }
        out.push(Finding {
            id: "vram",
            severity: Severity::Warn,
            params: params(&[("used", f0(m.own_used)), ("budget", f0(m.own_budget)), ("n", mems.len().to_string())]),
            evidence: mems.iter().take(EVIDENCE_MAX).map(|m| ev(m.line)).collect(),
            suggestions: sug,
        });
    }

    // the streaming pool at its budget
    if let Some(last) = s.refusals.last() {
        let total: f64 = s.refusals.iter().map(|r| r.1).sum();
        let (_, _, _, used, budget, from) = last;
        let card_free = s.mems.last().is_none_or(|m| m.own_budget > 0.0 && m.own_used < 0.8 * m.own_budget);
        let mut sug = Vec::new();
        if from.starts_with("asked for at launch") && card_free {
            sug.extend(set(ctx, "stream_budget_default", "stream_budget", "default", &[]));
        }
        if value_of(ctx, &s, "texture_detail").is_none_or(|v| v.eq_ignore_ascii_case("full")) {
            sug.extend(set(ctx, "texture_down", "texture_detail", "1 level down", &[]));
        }
        out.push(Finding {
            id: "stream_refusals",
            severity: Severity::Warn,
            params: params(&[("n", f0(total)), ("used", f0(*used)), ("budget", f0(*budget))]),
            evidence: s.refusals.iter().take(EVIDENCE_MAX).map(|r| ev(r.0)).collect(),
            suggestions: sug,
        });
    }

    // Windows' commit memory short with resident pipelines
    if !s.commit_low.is_empty() {
        let paused = s.commit_low.iter().any(|c| c.1);
        // "Zur Empfehlung": the page file card of the System page (ui/pagefile.js)
        let page_file = Suggestion { jump: Some("#pagefile".into()), ..tip("page_file") };
        let mut sug = vec![tip("close_apps"), page_file];
        if paused || s.keep_pipelines == Some(true) {
            sug.extend(set(ctx, "keep_pipelines_off", "keep_graphics_pipelines", "off", &[]));
        }
        let headroom = lines.get(s.commit_low[0].0 - 1).and_then(|l| field_num(l, "headroom_mib")).map(f0).unwrap_or_default();
        out.push(Finding {
            id: "commit_low",
            severity: if paused { Severity::Warn } else { Severity::Info },
            params: params(&[("headroom", headroom)]),
            evidence: s.commit_low.iter().take(EVIDENCE_MAX).map(|c| ev(c.0)).collect(),
            suggestions: sug,
        });
    }

    // the card took very long for a submission
    if !s.slow_gpu.is_empty() || !s.card_waits.is_empty() {
        let max = s.slow_gpu.iter().map(|x| x.1).fold(0.0, f64::max);
        let mut sug = Vec::new();
        if let Some(mode) = smaller_mode(value_of(ctx, &s, "upscaler_mode"), wide) {
            sug.extend(set(ctx, "upscaler_mode", "upscaler_mode", mode, &[]));
        }
        sug.push(tip("driver"));
        let mut evs: Vec<usize> = s.slow_gpu.iter().map(|x| x.0).chain(s.card_waits.iter().copied()).collect();
        evs.sort_unstable();
        out.push(Finding {
            id: "slow_gpu",
            severity: if s.card_waits.is_empty() { Severity::Warn } else { Severity::Error },
            params: params(&[("n", (s.slow_gpu.len() + s.card_waits.len()).to_string()), ("max", f0(max))]),
            evidence: evs.into_iter().take(EVIDENCE_MAX).map(ev).collect(),
            suggestions: sug,
        });
    }

    // no memory on the card the CPU maps (Resizable BAR off on NVIDIA)
    if let Some((n, small_bar)) = s.cpu_maps_off {
        if s.nvidia {
            let mut sug = vec![tip("bios_rebar")];
            if small_bar {
                sug.extend(jump(ctx, "cvv", "nvapi_cvv"));
            }
            out.push(Finding {
                id: "rebar_off",
                severity: Severity::Info,
                params: BTreeMap::new(),
                evidence: vec![ev(n)],
                suggestions: sug,
            });
        }
    }

    out.sort_by_key(|f| f.severity);
    Analysis { lines: lines.len(), summary, findings: out, has_reports }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Lines of a real play.log (larp dev build, RTX 5080, 5120x1440), user names masked.
    const REAL: &str = include_str!("../tests/fixtures/play-perf-sample.log");

    fn setting(section: &str, key: &str, value: &str, choices: &[&str]) -> Setting {
        Setting {
            section: section.into(),
            key: key.into(),
            value: value.into(),
            title: String::new(),
            help: String::new(),
            choices: choices.iter().map(|c| c.to_string()).collect(),
            range: None,
        }
    }

    fn ctx(ram: f64) -> Context {
        Context {
            ram_gib: Some(ram),
            game: vec![
                setting("picture", "frame_rate", "60", &["default", "30", "40", "60"]),
                setting("picture", "resolution", "5120x1440", &[]),
                setting(
                    "picture",
                    "upscaler_mode",
                    "quality",
                    &["default", "native", "ultra quality", "quality", "balanced", "performance", "ultra performance"],
                ),
                setting("picture", "frame_generation", "off", &["default", "off", "2x", "3x"]),
                setting("picture", "texture_detail", "default", &["default", "full", "1 level down", "2 levels down"]),
                setting("", "keep_graphics_pipelines", "off", &["default", "off", "on"]),
                setting("untested", "nvapi_cvv", "default", &["default", "off", "on"]),
            ],
            start: vec![
                StartSetting {
                    store: Store::Menu,
                    default: "default".into(),
                    setting: Setting { range: Some((1.0, 1_048_576.0)), ..setting("", "stream_budget", "default", &["default"]) },
                },
                StartSetting {
                    store: Store::Launcher,
                    default: "off".into(),
                    setting: Setting { range: Some((1.0, 99.0)), ..setting("", "pipeline_wait", "off", &["off"]) },
                },
            ],
        }
    }

    fn presents(median: f64, p99: f64, longest: f64, step: f64) -> String {
        format!(
            "2026-12-09T10:21:15.259732Z  INFO larp_gpu::host: times between presents over 300 frames: shortest 15.0 ms, median {median:.1}, 95th percentile {median:.1}, 99th {p99:.1}, longest {longest:.1}; change from one to the next: median 0.1 ms, 95th percentile {step:.1}, largest 1.0"
        )
    }

    fn frame(fps: f64, dropped: u32, making: u32, busy: u32) -> String {
        format!(
            "2026-12-09T10:21:15.259780Z  INFO larp_gpu::host: {fps:.1} fps, {:.1} ms/frame (0.2 ms preparing: copies 0.0 ms 0.0 MB; 0.0 ms on the GPU; 0.0 ms copying back 0.0 MB), 900 draws/frame; dropped per frame: {dropped} without a host pipeline ({making} being made), 0 indirect executions; the card about {busy}% busy",
            1000.0 / fps
        )
    }

    const HEAD: &str = "2026-12-09T10:21:04.363714Z  INFO larp_gpu::frame: frame interval: asked by the title interval=16.667ms\n\
2026-12-09T10:21:30.000000Z  INFO larp_gpu::pipeline::make: pipelines: every queued one is made, the title gets its input made=900\n";

    fn log(windows: &[(String, String)]) -> String {
        let mut s = HEAD.to_string();
        for (p, f) in windows {
            s.push_str(p);
            s.push('\n');
            s.push_str(f);
            s.push('\n');
        }
        s
    }

    fn ids(a: &Analysis) -> Vec<&'static str> {
        a.findings.iter().map(|f| f.id).collect()
    }

    #[test]
    fn parses_the_real_report_lines() {
        let p = parse_line("\u{1b}[2m2026-12-09T10:21:10.192844Z\u{1b}[0m x");
        assert!(p.time.is_none(), "ANSI codes are removed before parsing");
        let line = crate::common::strip_ansi(REAL.lines().find(|l| l.contains("times between presents")).unwrap());
        let p = parse_line(&line);
        assert_eq!(p.time, Some("10:21:10"));
        let w = parse_presents(p.text).unwrap();
        assert_eq!((w.frames, w.median, w.p99, w.longest, w.step_p95), (70.0, 21.0, 1132.9, 2799.7, 62.4));
        let line = crate::common::strip_ansi(REAL.lines().find(|l| l.contains(" ms/frame (")).unwrap());
        assert_eq!(parse_frame(parse_line(&line).text), Some((12.7, 78.9, 0.0, 88877.0, Some(1.0))));
        let line = crate::common::strip_ansi(REAL.lines().find(|l| l.contains("card memory, the system")).unwrap());
        assert_eq!(parse_card_mem(&line), Some((1333.0, 15209.0)));
        assert_eq!(field_num("x interval=16.667ms", "interval"), Some(16.667));
        assert_eq!(field("a keep_graphics_pipelines=true b", "keep_graphics_pipelines"), Some("true"));
    }

    #[test]
    fn real_log_is_still_building_pipelines() {
        let a = analyze(REAL, &ctx(61.0));
        assert!(a.has_reports);
        // the title is held while 88 000 pipelines are made: no frame-rate verdict on that
        assert!(a.summary.is_none(), "{:?}", a.summary);
        assert_eq!(ids(&a), ["building", "commit_low"]);
        let b = &a.findings[0];
        assert_eq!(b.params["left"], "88278");
        assert!(b.evidence.iter().all(|e| e.time.is_some()));
        // the startup warning is larp's own: info, not "pausing retention"
        assert_eq!(a.findings[1].severity, Severity::Info);
        assert_eq!(a.findings[1].params["headroom"], "57816");
        assert!(a.findings[1].suggestions.iter().all(|s| s.set.is_none()), "keep_graphics_pipelines is off already");
        // the real settings line is read
        let s = scan(&REAL.lines().map(crate::common::strip_ansi).collect::<Vec<_>>().iter().map(String::as_str).collect::<Vec<_>>());
        assert_eq!(s.log_settings.get("upscaler_mode").map(String::as_str), Some("balanced"));
        assert_eq!(s.ram_gib, Some(61.0));
        assert!(s.nvidia && s.fg_available);
        assert_eq!(s.keep_pipelines, Some(true));
        assert_eq!(s.interval_ms, Some(16.667));
    }

    #[test]
    fn smooth_play_has_no_findings() {
        let w: Vec<_> = (0..6).map(|_| (presents(16.7, 17.5, 18.0, 0.4), frame(60.0, 0, 0, 70))).collect();
        let a = analyze(&log(&w), &ctx(32.0));
        assert!(a.findings.is_empty(), "{:?}", ids(&a));
        let s = a.summary.unwrap();
        assert_eq!(s.windows, 6);
        assert!((s.avg_fps - 59.9).abs() < 0.5, "{}", s.avg_fps);
        assert!((s.low1_fps - 57.1).abs() < 0.5, "{}", s.low1_fps);
        assert_eq!(s.hitches, 0);
        assert_eq!(s.target_fps.map(|t| t.round()), Some(60.0));
        assert_eq!(s.series.len(), 6);
    }

    #[test]
    fn gpu_bound_low_fps_suggests_dlss_performance_at_5120() {
        let w: Vec<_> = (0..4).map(|_| (presents(22.0, 25.0, 26.0, 0.5), frame(45.0, 0, 0, 98))).collect();
        let text = format!(
            "{}dlss           frame generation by DLSS available: at most 5 generated to each frame of the title (6x)
",
            log(&w)
        );
        let a = analyze(&text, &ctx(32.0));
        assert_eq!(ids(&a), ["low_fps_gpu"]);
        let f = &a.findings[0];
        assert_eq!(f.params["avg"], "45");
        assert_eq!(f.params["target"], "60");
        let ids: Vec<_> = f.suggestions.iter().map(|s| s.id).collect();
        assert_eq!(ids, ["upscaler_mode_wide", "frame_gen", "frame_rate"]);
        let up = f.suggestions[0].set.as_ref().unwrap();
        assert_eq!(
            (up.store, up.section.as_str(), up.key.as_str(), up.value.as_str(), up.current.as_str()),
            (Store::Settings, "picture", "upscaler_mode", "performance", "quality")
        );
        assert_eq!(f.suggestions[0].jump.as_deref(), Some("g|picture|upscaler_mode"));
        assert_eq!(f.suggestions[2].set.as_ref().unwrap().value, "40");
    }

    #[test]
    fn cpu_bound_low_fps_caps_the_frame_rate() {
        let w: Vec<_> = (0..4).map(|_| (presents(24.0, 27.0, 28.0, 0.5), frame(41.0, 0, 0, 40))).collect();
        let a = analyze(&log(&w), &ctx(16.0));
        assert_eq!(ids(&a), ["low_fps_cpu"]);
        let ids: Vec<_> = a.findings[0].suggestions.iter().map(|s| s.id).collect();
        assert_eq!(ids, ["frame_rate", "close_apps"]);
    }

    #[test]
    fn hitches_and_pipeline_waits() {
        let mut w: Vec<_> = (0..8).map(|_| (presents(16.7, 17.5, 18.0, 0.4), frame(60.0, 0, 0, 70))).collect();
        w[2].0 = presents(16.7, 120.0, 412.0, 3.0);
        w[5].0 = presents(16.7, 80.0, 95.0, 3.0);
        let mut text = log(&w);
        text.push_str("2026-12-09T10:22:01.000000Z  INFO larp_gpu::pipeline::make: pipeline: a draw or dispatch waited for its pipeline in play ms=412 made_by_this_thread=true compute=false\n");
        let a = analyze(&text, &ctx(64.0));
        assert_eq!(ids(&a), ["hitches", "pipeline_waits"], "the worse first");
        let p = &a.findings[1];
        assert_eq!((p.params["n"].as_str(), p.params["max"].as_str()), ("1", "412"));
        assert_eq!(p.severity, Severity::Info);
        assert_eq!(p.suggestions[0].id, "keep_pipelines_on");
        assert_eq!(p.suggestions[0].set.as_ref().unwrap().section, "");
        assert_eq!(p.suggestions[0].jump.as_deref(), Some("g||keep_graphics_pipelines"));
        let h = &a.findings[0];
        assert_eq!((h.params["n"].as_str(), h.params["of"].as_str(), h.params["max"].as_str()), ("2", "8", "412"));
        assert_eq!(h.evidence.len(), 2);
        assert_eq!(h.evidence[0].line, 7, "the presents line of the third window");
        assert_eq!(h.severity, Severity::Warn);
        // under 64 GB no resident pipelines are proposed (larp's own advice)
        let a = analyze(&text, &ctx(32.0));
        assert!(a.findings.iter().flat_map(|f| &f.suggestions).all(|s| s.id != "keep_pipelines_on"));
    }

    #[test]
    fn uneven_pacing_and_dropped_draws() {
        let w: Vec<_> = (0..4).map(|_| (presents(16.7, 22.0, 23.0, 7.5), frame(59.5, 3, 40, 70))).collect();
        let a = analyze(&log(&w), &ctx(32.0));
        assert_eq!(ids(&a), ["pacing", "dropped_draws"]);
        assert_eq!(a.findings[0].params["step"], "7.5");
        let d = &a.findings[1];
        assert_eq!(d.suggestions[0].id, "pipeline_wait");
        let set = d.suggestions[0].set.as_ref().unwrap();
        assert_eq!((set.store, set.key.as_str(), set.value.as_str()), (Store::Launcher, "pipeline_wait", "8"));
        assert_eq!(d.suggestions[0].jump.as_deref(), Some("s|launcher|pipeline_wait"));
        // with larp waiting for every pipeline the budget does nothing: not proposed
        let text = format!("{}2026-12-09T10:21:04.862663Z  INFO larp_gpu::pipeline::make: pipelines: draws and dispatches wait for every pipeline being made, however long (where the title's watchdog is fed) on=true\n", log(&w));
        let a = analyze(&text, &ctx(32.0));
        assert!(a.findings[1].suggestions.iter().all(|s| s.id != "pipeline_wait"));
    }

    #[test]
    fn stalls_vram_refusals_slow_gpu_rebar() {
        let w: Vec<_> = (0..3).map(|_| (presents(16.7, 17.5, 18.0, 0.4), frame(60.0, 0, 0, 70))).collect();
        let mut text = log(&w);
        text.push_str("2026-12-09T10:23:00.000000Z  INFO larp_gpu::host:   card memory, the system's count: the card's own in use 7900 MB of a budget of 8100 MB, the PC's shared with the card in use 2100 MB of 16000 MB\n");
        text.push_str("2026-12-09T10:23:01.000000Z  WARN larp_gpu::stall: stall: no frame begun for 20 s (frame 9000); 3 threads of ours noted a wait\n");
        text.push_str("2026-12-09T10:23:02.000000Z  INFO larp_gpu::pager: streamed memory: 12 refusals of 48.0 MB in all for the title's budget and 3 of 1.2 MB for room in the arena in the last 30 s (in use 1998.0 MB of a 2000.0 MB budget, asked for at launch); while refused, the title may show lower-detail or missing streamed models and textures\n");
        text.push_str("2026-12-09T10:23:03.000000Z  WARN larp_gpu::host: host submission: slow, over 250 ms ms=612 lists=3\n");
        text.push_str("2026-12-09T10:21:04.885961Z  INFO larp_gpu::host: host device: selected high-performance adapter adapter=NVIDIA GeForce RTX 3070 vendor=0x10de vram_mb=8192\n");
        text.push_str("2026-12-09T10:21:04.885962Z  INFO larp_gpu::host: card memory the CPU maps (NVAPI CVV is not larger than 256 MiB) supported=false cvv_mib=256\n");
        let a = analyze(&text, &ctx(32.0));
        assert_eq!(ids(&a), ["stalls", "vram", "stream_refusals", "slow_gpu", "rebar_off"]);
        assert_eq!(a.findings[0].params["s"], "20");
        let v = &a.findings[1];
        assert_eq!(v.params["used"], "7900");
        let vs: Vec<_> = v.suggestions.iter().map(|s| (s.id, s.set.as_ref().map(|x| x.value.clone()))).collect();
        assert_eq!(
            vs,
            [
                ("stream_budget", Some("2000".into())),
                ("texture_down", Some("1 level down".into())),
                ("upscaler_mode", Some("performance".into()))
            ]
        );
        let r = &a.findings[2];
        assert_eq!(r.params["n"], "12");
        // the card is full: the title's larger budget is not proposed, lower textures are
        assert!(r.suggestions.iter().all(|s| s.id != "stream_budget_default"));
        assert_eq!(a.findings[3].params["max"], "612");
        let rb = &a.findings[4];
        assert_eq!(rb.suggestions.iter().map(|s| s.id).collect::<Vec<_>>(), ["bios_rebar", "cvv"]);
        assert_eq!(rb.suggestions[1].jump.as_deref(), Some("g|untested|nvapi_cvv"));
    }

    #[test]
    fn refusals_with_card_memory_free_restore_the_titles_budget() {
        let mut text = log(&[(presents(16.7, 17.5, 18.0, 0.4), frame(60.0, 0, 0, 70))]);
        text.push_str("2026-12-09T10:23:00.000000Z  INFO larp_gpu::host:   card memory, the system's count: the card's own in use 6000 MB of a budget of 15209 MB, the PC's shared with the card in use 200 MB of 46002 MB\n");
        text.push_str("2026-12-09T10:23:02.000000Z  INFO larp_gpu::pager: streamed memory: 1 refusal of 4.0 MB in all for the title's budget and 0 of 0.0 MB for room in the arena since the start (in use 1999.0 MB of a 2000.0 MB budget, asked for at launch); while refused, x\n");
        let mut c = ctx(32.0);
        c.start[0].setting.value = "2000".into();
        let a = analyze(&text, &c);
        let r = a.findings.iter().find(|f| f.id == "stream_refusals").unwrap();
        let s = &r.suggestions[0];
        assert_eq!(s.id, "stream_budget_default");
        let set = s.set.as_ref().unwrap();
        assert_eq!((set.store, set.value.as_str(), set.current.as_str()), (Store::Menu, "default", "2000"));
        assert_eq!(s.jump.as_deref(), Some("s|menu|stream_budget"));
    }

    #[test]
    fn suggestions_only_take_valid_values() {
        let c = ctx(64.0);
        assert!(set(&c, "x", "frame_rate", "45", &[]).is_none(), "not one of the choices");
        assert!(set(&c, "x", "frame_rate", "60", &[]).is_none(), "already set");
        assert!(set(&c, "x", "no_such_key", "1", &[]).is_none());
        assert!(set(&c, "x", "stream_budget", "2500", &[]).is_some(), "in the range");
        assert!(set(&c, "x", "pipeline_wait", "100", &[]).is_none(), "outside the range");
        assert_eq!(smaller_mode(Some("quality"), false), Some("balanced"));
        assert_eq!(smaller_mode(Some("quality"), true), Some("performance"));
        assert_eq!(smaller_mode(Some("performance"), true), None);
        assert_eq!(smaller_mode(None, false), Some("balanced"));
    }

    #[test]
    fn empty_or_foreign_text() {
        let a = analyze("", &Context::default());
        assert!(!a.has_reports && a.findings.is_empty() && a.summary.is_none());
        let a = analyze("crash at 0x1234\nhello 12 fps, nothing\n", &Context::default());
        assert!(!a.has_reports && a.findings.is_empty());
    }

    #[test]
    fn evidence_is_cut() {
        let long = format!("2026-12-09T10:23:01.000000Z  WARN larp_gpu::stall: stall: no frame begun for 60 s {}", "x".repeat(900));
        let a = analyze(&long, &Context::default());
        let e = &a.findings[0].evidence[0];
        assert_eq!(e.text.chars().count(), EVIDENCE_CHARS);
        assert!(e.text.ends_with('…'));
        assert_eq!((e.line, e.time.as_deref()), (1, Some("10:23:01")));
    }
}
