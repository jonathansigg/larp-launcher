//! Preparing the shaders without playing ("Prepare shaders" in PLAY's menu): larp's own preload
//! run (`LARP_PRELOAD=1`, larp's `docs/environment-variables.md`). larp starts the title, makes
//! every pipeline that is queued, writes them to its cache and ends by itself before the title
//! gets any input. Here: how far such a run is, read from the `play.log` it writes, and the note
//! that this larp has its shaders ready.

use crate::common::strip_ansi;
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};

/// The variable of larp's preload run.
pub const ENV: &str = "LARP_PRELOAD";

#[derive(Serialize, Debug, Clone, Copy, PartialEq, Eq, Default)]
#[serde(rename_all = "lowercase")]
pub enum Phase {
    /// Nothing counted yet: larp (on Linux Proton first) is starting.
    #[default]
    Starting,
    Making,
    /// All made, larp writes the rest to disk.
    Saving,
}

/// How far a run is.
#[derive(Serialize, Debug, Clone, PartialEq, Default)]
pub struct Progress {
    pub phase: Phase,
    pub done: u64,
    /// The most that were waiting at once; larp still adds some at the beginning.
    pub total: u64,
    /// 0 to 100; 100 only when larp says that all are made.
    pub percent: u32,
    /// Seconds left at the speed of the last half minute; None while that says nothing: at the
    /// beginning larp translates the shaders, which takes most of the time and finishes few.
    pub eta_s: Option<u64>,
    /// larp itself runs (its log has begun), so it can be stopped without harm. Before that,
    /// Proton's folder may be in the making.
    pub can_cancel: bool,
}

/// The second of the day of a log line's timestamp (`2026-12-11T06:28:38.98Z`).
fn second_of(line: &str) -> Option<u64> {
    let t = line.trim_start().get(11..19)?;
    let mut p = t.split(':').map(|n| n.parse::<u64>().ok());
    Some(p.next()?? * 3600 + p.next()?? * 60 + p.next()??)
}

fn number_before(line: &str, after: &str) -> Option<u64> {
    let head = &line[..line.find(after)?];
    head.rsplit(|c: char| !c.is_ascii_digit()).next()?.parse().ok()
}

fn field(line: &str, name: &str) -> Option<u64> {
    let rest = &line[line.find(name)? + name.len()..];
    rest.split(|c: char| !c.is_ascii_digit()).next()?.parse().ok()
}

/// larp's line when the queue is empty for the first time; the title would get its input then.
const ALL_MADE: &str = "pipelines: every queued one is made";

/// Reads a run's `play.log`. larp reports every 5 s how many pipelines are `being made`.
pub fn progress(log: &str) -> Progress {
    const WINDOW_S: u64 = 30;
    const DAY_S: u64 = 86_400;
    let mut samples: Vec<(u64, u64)> = Vec::new();
    let mut total = 0;
    let mut finished = false;
    for raw in log.lines() {
        if !raw.contains("being made)") && !raw.contains("pipelines: ") {
            continue;
        }
        let line = strip_ansi(raw);
        if line.contains(ALL_MADE) {
            finished = true;
        } else if line.contains("in earlier runs are queued") {
            total = total.max(field(&line, " queued=").unwrap_or(0));
        } else if let (Some(left), Some(at)) = (number_before(&line, " being made)"), second_of(&line)) {
            total = total.max(left);
            samples.push((at, left));
        }
    }
    let can_cancel = !log.trim().is_empty();
    if finished {
        return Progress { phase: Phase::Saving, done: total, total, percent: 100, eta_s: None, can_cancel };
    }
    let Some(&(now, left)) = samples.last().filter(|_| total > 0) else {
        return Progress { total, can_cancel, ..Progress::default() };
    };
    let done = total - left;
    // the oldest sample of the window; the clock may have passed midnight
    let age = |at: u64| (now + DAY_S - at) % DAY_S;
    let first = samples.iter().find(|(at, _)| age(*at) <= WINDOW_S).copied().unwrap_or((now, left));
    let (span, made) = (age(first.0), first.1.saturating_sub(left));
    let eta_s = (done * 10 >= total && span >= 10 && made > 0).then(|| (left * span).div_ceil(made)).filter(|s| *s < 2 * 3600);
    Progress { phase: Phase::Making, done, total, percent: ((done * 100 / total) as u32).min(99), eta_s, can_cancel }
}

/// larp's last line of a preload run: the list and the pipelines are on disk.
const LEAVING: &str = "pipelines: preload done, leaving";

/// Whether a preload run is through. Under Wine larp can hang after that: its main thread has
/// ended, a pipeline worker still waits, and the window stays open for minutes or longer.
pub fn left(log: &str) -> bool {
    log.lines().any(|l| l.contains("pipelines: ") && strip_ansi(l).contains(LEAVING))
}

/// The exit code a preload run counts with on Windows: 0 for one that was through (`log`) when
/// the launcher ended it, which leaves code 1. A crash's own code stays.
#[cfg_attr(not(windows), allow(dead_code))]
pub fn exit_code(code: Option<i32>, log: impl FnOnce() -> String) -> Option<i32> {
    if code == Some(1) && left(&log()) {
        Some(0)
    } else {
        code
    }
}

/// Whether a run's `play.log` says that every queued pipeline was made.
pub fn all_made(log: &str) -> bool {
    log.lines().any(|l| l.contains("pipelines: ") && strip_ansi(l).contains(ALL_MADE))
}

// ---------------------------------------------------------------- the note of a finished run

/// `logs\launcher-shaders.json`: the larp build whose shaders are ready.
#[derive(Serialize, Deserialize, Debug, PartialEq)]
struct Ready {
    /// `build_of`
    build: String,
    prepared_unix: u64,
}

/// The installed larp: the first lines of BUILD.txt (the release's version) and BUILD-LOCAL.txt
/// (the commit of a local build).
pub fn build_of(install: &Path) -> String {
    let line = |f: &str| {
        let bytes = fs::read(install.join(f)).ok()?;
        let text = String::from_utf8_lossy(&bytes).trim_start_matches('\u{feff}').lines().next()?.trim().to_string();
        (!text.is_empty()).then_some(text)
    };
    ["BUILD.txt", "BUILD-LOCAL.txt"].into_iter().filter_map(line).collect::<Vec<_>>().join(" / ")
}

fn note_path(install: &Path) -> PathBuf {
    install.join("logs").join("launcher-shaders.json")
}

/// After a run (a preparation or a game) that made every queued pipeline.
pub fn note_ready(install: &Path, build: &str, now: u64) {
    let text = serde_json::to_string_pretty(&Ready { build: build.into(), prepared_unix: now }).unwrap_or_default();
    if let Err(e) = fs::write(note_path(install), text) {
        eprintln!("shader note not written: {e}");
    }
}

/// Whether the shaders of `build` were made once and larp's cache still has some. A new graphics
/// driver makes larp build them again; the launcher does not see that.
pub fn is_ready(install: &Path, cache: &Path, build: &str) -> bool {
    let noted = fs::read_to_string(note_path(install)).ok().and_then(|t| serde_json::from_str::<Ready>(&t).ok());
    noted.is_some_and(|r| r.build == build) && fs::read_dir(cache.join("pipelines")).is_ok_and(|mut d| d.next().is_some())
}

/// The file by which larp (since v1.4) knows that a run was killed; its next start would then be
/// in Safe Mode.
const KILLED_MARKER: &str = "safe-mode.marker";

/// Whether larp's next start would be in Safe Mode (windowed, no mods, no frame generation), as
/// far as the launcher can tell: larp also compares the marker with the game's exe. Says nothing
/// while larp runs, which keeps the marker for the whole run.
pub fn was_killed(cache: &Path) -> bool {
    cache.join(KILLED_MARKER).is_file()
}

/// The user wants a normal start all the same: takes the marker away.
pub fn skip_safe_mode(cache: &Path) {
    let _ = fs::remove_file(cache.join(KILLED_MARKER));
}

/// After a preparation the user stopped: takes away the marker that run left, as it did not
/// crash. One from before the run is larp's to judge (larp reads and removes it at its start).
pub fn forget_kill(cache: &Path, started_unix: u64) {
    let p = cache.join(KILLED_MARKER);
    let since = std::time::UNIX_EPOCH + std::time::Duration::from_secs(started_unix);
    if fs::metadata(&p).and_then(|m| m.modified()).is_ok_and(|t| t >= since) {
        let _ = fs::remove_file(&p);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fps(at: &str, left: u64) -> String {
        format!("\u{1b}[2m2026-12-11T{at}.986301Z\u{1b}[0m \u{1b}[32m INFO\u{1b}[0m larp_gpu::host: 60.0 fps; dropped per frame: 0 without a host pipeline ({left} being made), 0 indirect executions; the card about 3% busy\n")
    }
    const QUEUED: &str = "2026-12-11T06:28:33.936419Z  INFO larp_gpu::pipeline::make: pipelines: those of the title's creations in earlier runs are queued \u{1b}[3mlisted\u{1b}[0m=900 \u{1b}[3mqueued\u{1b}[0m=800 quad_mask_variants=0\n";
    const DONE: &str = "2026-12-11T06:32:56.351633Z  INFO larp_gpu::pipeline::make: pipelines: every queued one is made, startup warmup complete made=60621\n";

    #[test]
    fn starting_then_making_then_saving() {
        assert_eq!(progress(""), Progress::default());
        let p = progress("larp v1.3.1\n");
        assert_eq!((p.phase, p.can_cancel, p.percent), (Phase::Starting, true, 0));
        // the slow beginning: no time left is claimed
        let mut log = fps("06:28:38", 59371) + &fps("06:28:59", 58868);
        let p = progress(&log);
        assert_eq!((p.phase, p.done, p.total, p.percent, p.eta_s), (Phase::Making, 503, 59371, 0, None));
        // then fast: 13151 in 5 s of a 12 s window
        log += &(fps("06:32:04", 48543) + &fps("06:32:11", 28621) + &fps("06:32:16", 15470));
        let p = progress(&log);
        assert_eq!((p.percent, p.eta_s), (73, Some(6)));
        log += &fps("06:32:52", 0);
        assert_eq!((progress(&log).percent, progress(&log).phase), (99, Phase::Making));
        assert!(!all_made(&log));
        log += DONE;
        assert_eq!((progress(&log).percent, progress(&log).phase), (100, Phase::Saving));
        assert!(all_made(&log) && !left(&log));
        log += "\u{1b}[2m2026-12-15T07:29:20.663776Z\u{1b}[0m \u{1b}[32m INFO\u{1b}[0m larp_gpu::pipeline::make: pipelines: preload done, leaving made=89081\n";
        assert!(left(&log));
    }

    #[test]
    fn a_run_ended_when_it_was_through_did_not_fail() {
        let through =
            || "2026-12-15T07:29:20.663776Z  INFO larp_gpu::pipeline::make: pipelines: preload done, leaving made=89081\n".to_string();
        assert_eq!(exit_code(Some(1), through), Some(0));
        assert_eq!(exit_code(Some(1), || DONE.to_string()), Some(1));
        let crash = 0xC000_0005_u32 as i32;
        assert_eq!(exit_code(Some(crash), through), Some(crash));
        assert_eq!(exit_code(Some(0), || unreachable!()), Some(0));
        assert_eq!(exit_code(None, through), None);
    }

    #[test]
    fn the_queue_of_earlier_runs_counts_and_midnight_passes() {
        let p = progress(&(QUEUED.to_string() + &fps("23:59:50", 400) + &fps("00:00:10", 200)));
        assert_eq!((p.total, p.done, p.percent, p.eta_s), (800, 600, 75, Some(20)));
    }

    #[test]
    fn a_note_holds_for_its_build_and_cache() {
        let d = std::env::temp_dir().join(format!("larp-launcher-prepare-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        let cache = d.join("cache");
        fs::create_dir_all(d.join("logs")).unwrap();
        assert!(!is_ready(&d, &cache, "v1"));
        note_ready(&d, "v1", 5);
        assert!(!is_ready(&d, &cache, "v1"), "no cache");
        fs::create_dir_all(cache.join("pipelines").join("blobs-1")).unwrap();
        assert!(is_ready(&d, &cache, "v1"));
        assert!(!is_ready(&d, &cache, "v2"));
        // another version is another build
        fs::write(d.join("BUILD.txt"), "LarpCity v1.3.0 (FULL)\r\nBranch: x\r\n").unwrap();
        assert_eq!(build_of(&d), "LarpCity v1.3.0 (FULL)");
        fs::write(d.join("BUILD-LOCAL.txt"), "abc1234 main\n").unwrap();
        assert_eq!(build_of(&d), "LarpCity v1.3.0 (FULL) / abc1234 main");
        // the marker of this run goes, an older one stays
        let marker = cache.join(KILLED_MARKER);
        fs::write(&marker, "x").unwrap();
        forget_kill(&cache, crate::common::unix_now() + 100);
        assert!(marker.exists());
        forget_kill(&cache, crate::common::unix_now() - 100);
        assert!(!marker.exists());
        // a normal start in spite of it
        assert!(!was_killed(&cache));
        fs::write(&marker, "x").unwrap();
        assert!(was_killed(&cache));
        skip_safe_mode(&cache);
        assert!(!was_killed(&cache));
        let _ = fs::remove_dir_all(&d);
    }
}
