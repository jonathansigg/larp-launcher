//! The Logs page: the log files of the current larp folder (play.log, larp's own logs, crash
//! logs, dumps listed only, VISE's log), read from their end in pieces, followed live (polled
//! every 500 ms, truncation and replacement noticed), copied or saved with the user's names
//! masked (`aihelp::redact`), and play.log's performance analysis (`perf`).
//!
//! Where larp writes (larp main): `logs\play.log` (the launcher, `launch.rs`: larp's stdout and
//! stderr), `logs\*.log` and `bin\logs\*.log` (what `larp ziplogs` collects),
//! `data\<title>\crashes.log` (`apps/larp/src/run.rs`), `data\<title>\temp\*.crash.log` and
//! `*.dmp` (the title's crash handler), `data\stalls.log` (`larp-gpu stall.rs`, in
//! `LARP_DATA_DIR`) and `bin\vise.log` (VISE).

use crate::{perf, settings, stores};
use serde::Serialize;
use std::fs::{self, File};
use std::io::{self, Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;
use tauri::{AppHandle, Emitter};

/// What a viewer loads at once, from the end ("Ältere laden" loads the piece before).
pub const CHUNK_BYTES: u64 = 2 * 1024 * 1024;
/// The most a live poll reads; the rest comes with the next polls.
const POLL_BYTES: u64 = 4 * 1024 * 1024;
/// A line longer than this without its end is passed on in parts.
const LINE_MAX: usize = 1024 * 1024;
/// How often a followed file is looked at.
const POLL_EVERY: Duration = Duration::from_millis(500);
/// The bytes at a file's start that tell one file from the next (a play.log written anew).
const HEAD_BYTES: usize = 64;
/// The most of play.log the analysis reads (its end).
const ANALYZE_BYTES: u64 = 64 * 1024 * 1024;

/// `s` without ANSI escape sequences (larp's tracing lines are coloured: `ESC[2m` … `ESC[0m`).
pub fn strip_ansi(s: &str) -> String {
    if !s.contains('\u{1b}') {
        return s.to_string();
    }
    let mut out = String::with_capacity(s.len());
    let mut it = s.chars().peekable();
    while let Some(c) = it.next() {
        if c != '\u{1b}' {
            out.push(c);
            continue;
        }
        match it.peek() {
            // CSI: parameters up to a final byte in @..~
            Some('[') => {
                it.next();
                for n in it.by_ref() {
                    if ('@'..='~').contains(&n) {
                        break;
                    }
                }
            }
            // OSC: up to BEL or ESC \
            Some(']') => {
                it.next();
                while let Some(n) = it.next() {
                    if n == '\u{7}' {
                        break;
                    }
                    if n == '\u{1b}' {
                        it.next();
                        break;
                    }
                }
            }
            Some(_) => {
                it.next();
            }
            None => {}
        }
    }
    out
}

/// A log file the page lists.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct LogEntry {
    /// The path below the larp folder, with `/` (what the commands take).
    pub id: String,
    /// play, larp, crashes, crash, stalls, vise or dump.
    pub kind: &'static str,
    pub name: String,
    pub path: String,
    pub folder: String,
    pub size: u64,
    /// Last written, seconds since 1970 (0 when missing).
    pub modified: u64,
    pub exists: bool,
    /// Text the viewer shows (a dump is listed only).
    pub readable: bool,
    /// Can be followed live (play.log).
    pub live: bool,
}

fn entry(install: &Path, path: &Path, kind: &'static str) -> LogEntry {
    let meta = fs::metadata(path).ok().filter(|m| m.is_file());
    // the data folder may lie elsewhere (Linux); its files keep their `data/…` id
    let rel = match path.strip_prefix(crate::paths::data_dir(install)) {
        Ok(r) => Path::new("data").join(r),
        Err(_) => path.strip_prefix(install).unwrap_or(path).to_path_buf(),
    };
    let id = rel
        .components()
        .map(|c| c.as_os_str().to_string_lossy().into_owned())
        .collect::<Vec<_>>()
        .join("/");
    LogEntry {
        id,
        kind,
        name: path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default(),
        path: path.to_string_lossy().into_owned(),
        folder: path.parent().map(|p| p.to_string_lossy().into_owned()).unwrap_or_default(),
        size: meta.as_ref().map_or(0, |m| m.len()),
        modified: meta
            .as_ref()
            .and_then(|m| m.modified().ok())
            .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
            .map_or(0, |d| d.as_secs()),
        exists: meta.is_some(),
        readable: kind != "dump",
        live: kind == "play",
    }
}

/// The files in `dir` whose name ends with one of `ends` (ignoring case), newest first.
fn files_in(dir: &Path, ends: &[&str]) -> Vec<PathBuf> {
    let mut found: Vec<(u64, PathBuf)> = fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .filter(|e| e.file_type().is_ok_and(|t| t.is_file()))
        .filter(|e| {
            let n = e.file_name().to_string_lossy().to_ascii_lowercase();
            ends.iter().any(|end| n.ends_with(end))
        })
        .map(|e| {
            let m = e.metadata().ok().and_then(|m| m.modified().ok()).and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok());
            (m.map_or(0, |d| d.as_secs()), e.path())
        })
        .collect();
    found.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.cmp(&b.1)));
    found.into_iter().map(|(_, p)| p).collect()
}

/// Every log file of `install`: play.log first (also before it exists), then larp's other logs,
/// stalls.log, each title's crashes.log, its crash logs and dumps, and VISE's log.
pub fn list(install: &Path) -> Vec<LogEntry> {
    let logs = install.join("logs");
    let play = logs.join("play.log");
    let mut out = vec![entry(install, &play, "play")];
    for p in files_in(&logs, &[".log", ".txt"]).into_iter().filter(|p| *p != play) {
        out.push(entry(install, &p, "larp"));
    }
    for p in files_in(&install.join("bin").join("logs"), &[".log"]) {
        out.push(entry(install, &p, "larp"));
    }
    let data = crate::paths::data_dir(install);
    let stalls = data.join("stalls.log");
    if stalls.is_file() {
        out.push(entry(install, &stalls, "stalls"));
    }
    let mut titles: Vec<PathBuf> = fs::read_dir(&data)
        .into_iter()
        .flatten()
        .flatten()
        .filter(|e| e.file_type().is_ok_and(|t| t.is_dir()))
        .map(|e| e.path())
        .collect();
    titles.sort();
    for title in titles {
        let crashes = title.join("crashes.log");
        if crashes.is_file() {
            out.push(entry(install, &crashes, "crashes"));
        }
        let temp = title.join("temp");
        for p in files_in(&temp, &[".crash.log"]) {
            out.push(entry(install, &p, "crash"));
        }
        for p in files_in(&temp, &[".dmp"]) {
            out.push(entry(install, &p, "dump"));
        }
    }
    let vise = install.join("bin").join("vise.log");
    if vise.is_file() {
        out.push(entry(install, &vise, "vise"));
    }
    out
}

/// A listed file by its id; None for anything the list does not hold (no other path is read).
pub fn resolve(install: &Path, id: &str) -> Option<LogEntry> {
    list(install).into_iter().find(|e| e.id == id)
}

/// A piece of a file: bytes `start..end` of a file of `size` bytes, as text.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Chunk {
    pub text: String,
    pub start: u64,
    pub end: u64,
    pub size: u64,
}

/// Bytes as text: lossy UTF-8, ANSI sequences and CRs removed.
fn to_text(bytes: &[u8]) -> String {
    strip_ansi(&String::from_utf8_lossy(bytes)).replace('\r', "")
}

/// The piece of `path` that ends at `end` (the file's end when None) and is at most `max`
/// bytes, starting at a line start (a cut first line is left for the piece before). `live`:
/// the file is being written, so a last line without its end is left out too (a follower
/// starting at `end` brings it whole).
pub fn read_tail(path: &Path, end: Option<u64>, max: u64, live: bool) -> io::Result<Chunk> {
    let mut f = File::open(path)?;
    let size = f.metadata()?.len();
    let end = end.unwrap_or(size).min(size);
    let mut start = end.saturating_sub(max);
    f.seek(SeekFrom::Start(start))?;
    let mut buf = vec![0u8; (end - start) as usize];
    f.read_exact(&mut buf)?;
    let mut from = 0;
    if start > 0 {
        // the byte before tells whether the piece begins at a line start
        let mut before = [0u8; 1];
        f.seek(SeekFrom::Start(start - 1))?;
        f.read_exact(&mut before)?;
        if before[0] != b'\n' {
            if let Some(nl) = buf.iter().position(|&b| b == b'\n') {
                from = nl + 1;
            }
        }
    }
    let mut to = buf.len();
    if live && end == size && buf.last().is_some_and(|&b| b != b'\n') {
        if let Some(nl) = buf[from..].iter().rposition(|&b| b == b'\n') {
            to = from + nl + 1;
        }
    }
    start += from as u64;
    Ok(Chunk { text: to_text(&buf[from..to]), start, end: start + (to - from) as u64, size })
}

/// What a poll found: `reset` when the file was written anew (truncated or replaced: the
/// viewer starts over with `lines`).
#[derive(Debug, Clone, PartialEq, Default, Serialize)]
pub struct Poll {
    pub reset: bool,
    pub lines: Vec<String>,
}

/// Follows a growing file from an offset, as `tail -f`.
#[derive(Debug, Default)]
pub struct Follower {
    offset: u64,
    pending: Vec<u8>,
    head: Vec<u8>,
}

fn read_head(path: &Path, upto: u64) -> Vec<u8> {
    let mut head = Vec::new();
    if let Ok(f) = File::open(path) {
        let _ = f.take(upto.min(HEAD_BYTES as u64)).read_to_end(&mut head);
    }
    head
}

impl Follower {
    /// Follows `path` from byte `offset` (the end of what the viewer has).
    pub fn start(path: &Path, offset: u64) -> Self {
        Follower { offset, pending: Vec::new(), head: read_head(path, offset) }
    }

    /// The whole lines written since the last poll. A file shorter than what was read, or
    /// whose first bytes changed, was written anew: `reset`, and it is read from its start.
    pub fn poll(&mut self, path: &Path) -> io::Result<Poll> {
        let mut f = File::open(path)?;
        let size = f.metadata()?.len();
        let mut out = Poll::default();
        let replaced = size < self.offset || {
            let mut now = vec![0u8; self.head.len()];
            f.read_exact(&mut now).is_err() || now != self.head
        };
        if replaced {
            out.reset = true;
            self.offset = 0;
            self.pending.clear();
            self.head.clear();
        }
        if size > self.offset {
            let take = (size - self.offset).min(POLL_BYTES);
            f.seek(SeekFrom::Start(self.offset))?;
            let mut buf = vec![0u8; take as usize];
            f.read_exact(&mut buf)?;
            self.offset += take;
            if self.head.len() < HEAD_BYTES {
                self.head = read_head(path, self.offset);
            }
            self.pending.extend_from_slice(&buf);
            let mut rest = &self.pending[..];
            while let Some(nl) = rest.iter().position(|&b| b == b'\n') {
                out.lines.push(to_text(&rest[..nl]));
                rest = &rest[nl + 1..];
            }
            if rest.len() > LINE_MAX {
                out.lines.push(to_text(rest));
                rest = &[];
            }
            self.pending = rest.to_vec();
        }
        Ok(out)
    }
}

/// `text` with the Windows user and computer names and the profile folder masked.
pub fn mask(text: &str) -> String {
    crate::aihelp::redact(text, &crate::paths::user_name(), &crate::paths::pc_name(), &crate::paths::profile_dir())
}

fn masked(text: String, on: bool) -> String {
    if on {
        mask(&text)
    } else {
        text
    }
}

fn unknown(lang: &str, id: &str) -> String {
    stores::file_err(lang, "err.read_file", id, io::Error::from(io::ErrorKind::NotFound))
}

/// The readable file `id` of `install`.
fn readable(lang: &str, install: &Path, id: &str) -> Result<LogEntry, String> {
    resolve(install, id).filter(|e| e.readable).ok_or_else(|| unknown(lang, id))
}

/// The analysis' inputs besides the log: the installed RAM and the current settings.
fn context(lang: &str, install: &Path) -> perf::Context {
    let all = settings::load_all(lang, install).ok();
    perf::Context {
        ram_gib: Some(crate::hardware_cached().hw.ram_gib).filter(|r| *r > 0.0),
        game: all.as_ref().map(|a| a.game.clone()).unwrap_or_default(),
        start: all.map(|a| a.start).unwrap_or_default(),
    }
}

/// play.log's analysis for `install`; None while there is no play.log.
pub fn analyze(lang: &str, install: &Path, mask_names: bool) -> Option<PerfReport> {
    let e = resolve(install, "logs/play.log").filter(|e| e.exists)?;
    let chunk = read_tail(Path::new(&e.path), None, ANALYZE_BYTES, false).ok()?;
    let mut analysis = perf::analyze(&chunk.text, &context(lang, install));
    if mask_names {
        for f in &mut analysis.findings {
            for ev in &mut f.evidence {
                ev.text = mask(&ev.text);
            }
        }
    }
    let frametimes = crate::diag::load_last_run(install)
        .filter(|r| r.started_unix > 0 && e.modified + 2 >= r.started_unix)
        .and_then(|r| r.frametimes)
        .and_then(|name| crate::presentmon::read_csv(&crate::presentmon::frametimes_dir(install).join(name)));
    Some(PerfReport { analysis, modified: e.modified, partial: chunk.start > 0, frametimes })
}

#[derive(Debug, Clone, Serialize)]
pub struct PerfReport {
    #[serde(flatten)]
    pub analysis: perf::Analysis,
    /// play.log's time (seconds since 1970).
    pub modified: u64,
    /// Only play.log's end was read (it is larger than `ANALYZE_BYTES`).
    pub partial: bool,
    /// The PresentMon recording of the run play.log is from, when there is one.
    pub frametimes: Option<crate::presentmon::FrameTimes>,
}

/// After a run of larp (main.rs `play`'s end callback): the analysis, and an event for the UI
/// when it has findings ("Optimierungsvorschläge verfügbar").
pub fn after_run(app: &AppHandle, install: &Path) {
    let lang = crate::lang();
    let Some(r) = analyze(&lang, install, true) else { return };
    crate::adapted::record_analysis(install, &r.analysis);
    if r.analysis.findings.is_empty() {
        return;
    }
    let worst = r.analysis.findings.iter().map(|f| f.severity).min();
    let _ = app.emit("perf-analysis", PerfEvent { findings: r.analysis.findings.len(), worst });
}

#[derive(Clone, Serialize)]
struct PerfEvent {
    findings: usize,
    worst: Option<perf::Severity>,
}

// ---------------------------------------------------------------- commands

#[derive(Serialize)]
pub struct LogsInfo {
    install: String,
    logs_dir: String,
    entries: Vec<LogEntry>,
}

/// The log files of the current larp folder.
#[tauri::command]
pub async fn logs_list() -> Result<LogsInfo, String> {
    crate::blocking(|| {
        let (dir, _) = crate::current();
        LogsInfo {
            install: dir.to_string_lossy().into_owned(),
            logs_dir: dir.join("logs").to_string_lossy().into_owned(),
            entries: list(&dir),
        }
    })
    .await
}

/// The piece of log `id` before byte `end` (the end when None); `live`: see `read_tail`.
#[tauri::command]
pub async fn logs_read(id: String, end: Option<u64>, live: bool, mask: bool) -> Result<Chunk, String> {
    crate::blocking(move || {
        let (dir, lang) = crate::current();
        let e = readable(&lang, &dir, &id)?;
        let mut c = read_tail(Path::new(&e.path), end, CHUNK_BYTES, live).map_err(|err| stores::file_err(&lang, "err.read_file", &e.name, err))?;
        c.text = masked(c.text, mask);
        Ok(c)
    })
    .await?
}

/// `text` with the user's names masked (copying from the viewer).
#[tauri::command]
pub fn logs_mask(text: String) -> String {
    mask(&text)
}

/// Writes log `id` whole (ANSI codes removed), or `text` (the job log), to `path`.
#[tauri::command]
pub async fn logs_save(path: String, id: Option<String>, text: Option<String>, mask: bool) -> Result<(), String> {
    crate::blocking(move || {
        let (dir, lang) = crate::current();
        let body = match (id, text) {
            (Some(id), _) => {
                let e = readable(&lang, &dir, &id)?;
                let bytes = fs::read(&e.path).map_err(|err| stores::file_err(&lang, "err.read_file", &e.name, err))?;
                to_text(&bytes)
            }
            (None, Some(t)) => t,
            (None, None) => String::new(),
        };
        let name = Path::new(&path).file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| path.clone());
        fs::write(&path, masked(body, mask)).map_err(|err| stores::file_err(&lang, "err.write_file", &name, err))
    })
    .await?
}

/// Opens the folder of log `id` (larp's logs folder when None or missing).
#[tauri::command]
pub async fn logs_open_folder(id: Option<String>) -> Result<(), String> {
    crate::blocking(move || {
        let (dir, lang) = crate::current();
        let folder = id
            .and_then(|id| resolve(&dir, &id))
            .map(|e| PathBuf::from(e.folder))
            .filter(|p| p.is_dir())
            .unwrap_or_else(|| dir.join("logs"));
        if !folder.is_dir() {
            return Err(crate::i18n::trf(&lang, "err.dir_not_found", &[("p", &folder.display().to_string())]));
        }
        crate::crash::open_url(&folder.to_string_lossy()).map_err(|e| crate::i18n::trf(&lang, "err.open_folder", &[("e", &e)]))
    })
    .await?
}

/// The follow under way; a new one (or `logs_unfollow`) ends the one before.
static FOLLOWING: AtomicU64 = AtomicU64::new(0);

#[derive(Clone, Serialize)]
struct LiveLines {
    follow: u64,
    reset: bool,
    lines: Vec<String>,
}

/// Follows log `id` from byte `from`: "log-lines" events with the new lines every 500 ms
/// (`Follower`). Returns the follow's number, which the events carry.
#[tauri::command]
pub async fn logs_follow(app: AppHandle, id: String, from: u64, mask: bool) -> Result<u64, String> {
    crate::blocking(move || {
        let (dir, lang) = crate::current();
        let e = resolve(&dir, &id).filter(|e| e.live).ok_or_else(|| unknown(&lang, &id))?;
        let path = PathBuf::from(e.path);
        let me = FOLLOWING.fetch_add(1, Ordering::SeqCst) + 1;
        std::thread::spawn(move || {
            let mut f = Follower::start(&path, from);
            while FOLLOWING.load(Ordering::SeqCst) == me {
                std::thread::sleep(POLL_EVERY);
                // a missing file (between larp's runs) is looked for again
                let Ok(p) = f.poll(&path) else { continue };
                if FOLLOWING.load(Ordering::SeqCst) != me {
                    break;
                }
                if p.reset || !p.lines.is_empty() {
                    let lines = if mask { p.lines.iter().map(|l| self::mask(l)).collect() } else { p.lines };
                    let _ = app.emit("log-lines", LiveLines { follow: me, reset: p.reset, lines });
                }
            }
        });
        Ok(me)
    })
    .await?
}

/// Ends the live follow.
#[tauri::command]
pub fn logs_unfollow() {
    FOLLOWING.fetch_add(1, Ordering::SeqCst);
}

/// play.log's performance analysis, on demand; None without a play.log.
#[tauri::command]
pub async fn perf_analyze(mask: bool) -> Result<Option<PerfReport>, String> {
    crate::blocking(move || {
        let (dir, lang) = crate::current();
        let r = analyze(&lang, &dir, mask);
        if let Some(r) = &r {
            crate::adapted::record_analysis(&dir, &r.analysis);
        }
        r
    })
    .await
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    fn temp(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("larp-launcher-logs-{}-{}", name, std::process::id()));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(&d).unwrap();
        d
    }

    fn append(p: &Path, s: &str) {
        let mut f = fs::OpenOptions::new().create(true).append(true).open(p).unwrap();
        f.write_all(s.as_bytes()).unwrap();
    }

    #[test]
    fn strips_ansi() {
        let s = "\u{1b}[2m2026-12-09T10:21:00.211960Z\u{1b}[0m \u{1b}[32m INFO\u{1b}[0m \u{1b}[2mlarp::mods\u{1b}[0m\u{1b}[2m:\u{1b}[0m x \u{1b}[3mpath\u{1b}[0m\u{1b}[2m=\u{1b}[0mC:\\a";
        assert_eq!(strip_ansi(s), "2026-12-09T10:21:00.211960Z  INFO larp::mods: x path=C:\\a");
        assert_eq!(strip_ansi("plain ü"), "plain ü");
        assert_eq!(strip_ansi("a\u{1b}]0;title\u{7}b\u{1b}"), "ab");
    }

    #[test]
    fn lists_the_known_logs_only() {
        let d = temp("list");
        fs::create_dir_all(d.join("logs")).unwrap();
        fs::create_dir_all(d.join("bin")).unwrap();
        fs::create_dir_all(d.join("data").join("7952987A").join("temp")).unwrap();
        // before larp's first run: play.log listed as missing
        let l = list(&d);
        assert_eq!(l.len(), 1);
        assert_eq!((l[0].id.as_str(), l[0].exists, l[0].live), ("logs/play.log", false, true));
        fs::write(d.join("logs").join("play.log"), "a\n").unwrap();
        fs::write(d.join("logs").join("larp-logs-1.zip"), "zip").unwrap();
        fs::write(d.join("logs").join("other.log"), "o\n").unwrap();
        fs::write(d.join("data").join("stalls.log"), "s\n").unwrap();
        fs::write(d.join("data").join("7952987A").join("crashes.log"), "c\n").unwrap();
        fs::write(d.join("data").join("7952987A").join("settings.ini"), "x").unwrap();
        fs::write(d.join("data").join("7952987A").join("temp").join("game-1.crash.log"), "c\n").unwrap();
        fs::write(d.join("data").join("7952987A").join("temp").join("0000.dmp"), "MDMP").unwrap();
        fs::write(d.join("data").join("7952987A").join("temp").join("telemetrycache.dat"), "x").unwrap();
        fs::write(d.join("bin").join("vise.log"), "v\n").unwrap();
        let l = list(&d);
        let got: Vec<(&str, &str, bool)> = l.iter().map(|e| (e.id.as_str(), e.kind, e.readable)).collect();
        assert_eq!(
            got,
            [
                ("logs/play.log", "play", true),
                ("logs/other.log", "larp", true),
                ("data/stalls.log", "stalls", true),
                ("data/7952987A/crashes.log", "crashes", true),
                ("data/7952987A/temp/game-1.crash.log", "crash", true),
                ("data/7952987A/temp/0000.dmp", "dump", false),
                ("bin/vise.log", "vise", true),
            ]
        );
        assert_eq!(l[0].size, 2);
        assert!(l[0].modified > 0 && l[0].folder.ends_with("logs"));
        // only listed files resolve; a path of one's own does not
        assert!(resolve(&d, "logs/play.log").is_some());
        for bad in ["data/7952987A/settings.ini", "../x.log", "C:/Windows/win.ini", "logs/larp-logs-1.zip"] {
            assert!(resolve(&d, bad).is_none(), "{bad}");
        }
        assert!(readable("en", &d, "data/7952987A/temp/0000.dmp").is_err(), "a dump is not read");
        let _ = fs::remove_dir_all(&d);
    }

    #[test]
    fn tail_reads_whole_lines_and_pieces_before() {
        let d = temp("tail");
        let p = d.join("play.log");
        let text: String = (1..=100).map(|i| format!("line {i:03}\r\n")).collect();
        fs::write(&p, &text).unwrap();
        // 10 bytes per line; 55 bytes from the end cut line 095: it is left out
        let c = read_tail(&p, None, 55, false).unwrap();
        assert_eq!(c.text, "line 096\nline 097\nline 098\nline 099\nline 100\n");
        assert_eq!((c.start, c.end, c.size), (950, 1000, 1000));
        // the piece before ends where this one began
        let b = read_tail(&p, Some(c.start), 30, false).unwrap();
        assert_eq!(b.text, "line 093\nline 094\nline 095\n");
        assert_eq!(b.end, 950);
        // exactly at a line start: nothing dropped
        let e = read_tail(&p, Some(950), 50, false).unwrap();
        assert_eq!(e.text.lines().next(), Some("line 091"));
        // from the start
        let all = read_tail(&p, None, CHUNK_BYTES, false).unwrap();
        assert_eq!((all.start, all.text.lines().count()), (0, 100));
        let _ = fs::remove_dir_all(&d);
    }

    #[test]
    fn tail_of_a_live_file_leaves_the_partial_line() {
        let d = temp("tail-live");
        let p = d.join("play.log");
        fs::write(&p, "one\ntwo\nthr").unwrap();
        let c = read_tail(&p, None, CHUNK_BYTES, true).unwrap();
        assert_eq!((c.text.as_str(), c.end), ("one\ntwo\n", 8));
        // not live: a file that ends without a newline shows its last line
        assert_eq!(read_tail(&p, None, CHUNK_BYTES, false).unwrap().text, "one\ntwo\nthr");
        // the follower from there brings the line once it is whole
        let mut f = Follower::start(&p, c.end);
        assert_eq!(f.poll(&p).unwrap(), Poll::default());
        append(&p, "ee\nfou");
        assert_eq!(f.poll(&p).unwrap().lines, ["three"]);
        append(&p, "r\r\n");
        assert_eq!(f.poll(&p).unwrap().lines, ["four"]);
        let _ = fs::remove_dir_all(&d);
    }

    #[test]
    fn follow_notices_truncation_and_replacement() {
        let d = temp("follow");
        let p = d.join("play.log");
        fs::write(&p, "first run line 1\nfirst run line 2\n").unwrap();
        let mut f = Follower::start(&p, 0);
        let got = f.poll(&p).unwrap();
        assert!(!got.reset);
        assert_eq!(got.lines, ["first run line 1", "first run line 2"]);
        // larp started again: play.log written anew (File::create), shorter than before
        fs::write(&p, "second\n").unwrap();
        let got = f.poll(&p).unwrap();
        assert!(got.reset);
        assert_eq!(got.lines, ["second"]);
        // written anew and already longer than what was read: the first bytes differ
        fs::write(&p, "third run, a much longer first line than before\nmore\n").unwrap();
        let got = f.poll(&p).unwrap();
        assert!(got.reset);
        assert_eq!(got.lines.len(), 2);
        // a missing file is an error (the caller polls again), then it is followed anew
        fs::remove_file(&p).unwrap();
        assert!(f.poll(&p).is_err());
        fs::write(&p, "fourth\n").unwrap();
        let got = f.poll(&p).unwrap();
        assert!(got.reset);
        assert_eq!(got.lines, ["fourth"]);
        // coloured lines come without their codes
        append(&p, "\u{1b}[33m WARN\u{1b}[0m x\n");
        assert_eq!(f.poll(&p).unwrap().lines, [" WARN x"]);
        let _ = fs::remove_dir_all(&d);
    }

    #[test]
    fn mask_hides_user_and_profile() {
        let user = std::env::var("USERNAME").unwrap_or_default();
        let profile = std::env::var("USERPROFILE").unwrap_or_default();
        if user.is_empty() || profile.is_empty() {
            return;
        }
        let line = format!("title 7952987A, storage {profile}\\AppData\\Local\\Larp\\data and C:\\Users\\SomeoneElse\\x by {user}");
        let m = mask(&line);
        assert!(m.contains("%USERPROFILE%\\AppData\\Local\\Larp\\data"), "{m}");
        assert!(m.contains("C:\\Users\\<user>\\x"), "{m}");
        assert!(!m.to_lowercase().contains(&user.to_lowercase()), "{m}");
    }
}
