//! Optional frame-time recording with Intel's PresentMon (GameTechDev/PresentMon, MIT license).
//! PresentMon is not bundled: when the user switches "Record frame times with PresentMon" on,
//! the launcher downloads the pinned console build (`URL`) once into
//! `%APPDATA%\larp-launcher\tools\presentmon\`, checks its SHA-256 (`SHA256`) and refuses the
//! file on a mismatch. The launcher never runs a file whose hash it has not checked.
//!
//! At PLAY (switch on): PresentMon is started elevated (a UAC prompt; it reads the ETW frame
//! events of the system, which needs administrator rights or the "Performance Log Users" group)
//! right before larp, so the prompt comes before the game's window. It records the frames of
//! `larp.exe` only, into `<larp>\logs\frametimes\<session>.csv`, and ends by itself when larp has
//! exited (`args`). Declined or failed: larp starts all the same, without a recording.
//!
//! Command line (README-ConsoleApplication.md and PresentMon/CommandLine.cpp of v2.6.1):
//! `--process_name larp.exe` (PresentMon compares lower-cased names without ".exe" and counts a
//! target only once it has seen it, so started before larp it waits for it),
//! `--output_file <csv>`, `--terminate_on_proc_exit` (quits when the last target process has
//! exited), `--no_console_stats`, `--session_name larp-launcher-frametimes` with
//! `--stop_existing_session` (a session of ours left over from a crash is replaced).
//!
//! The CSV is read back here too (`parse_csv`): PresentMon 1.x and 2.4+ name the time from one
//! present to the next `MsBetweenPresents`, 2.0–2.3 (and `--v2_metrics`) `FrameTime`.
//! Nothing is sent anywhere.

use serde::Serialize;
use sha2::{Digest, Sha256};
use std::path::{Path, PathBuf};

pub const VERSION: &str = "2.6.1";
/// The release asset of `VERSION` (console application, x64).
pub const ASSET: &str = "PresentMon-2.6.1-x64.exe";
pub const URL: &str = "https://github.com/GameTechDev/PresentMon/releases/download/v2.6.1/PresentMon-2.6.1-x64.exe";
/// SHA-256 of `ASSET`, lower-case hex (the file downloaded into an empty folder and hashed;
/// GitHub's release page lists the same digest).
pub const SHA256: &str = "809c339627136cb618b1c702a330045614d90bed42a9a4c74f0d817d8142845a";
/// The asset's size in bytes.
pub const SIZE: u64 = 980_320;
pub const LICENSE: &str = "MIT";
pub const PROJECT: &str = "https://github.com/GameTechDev/PresentMon";
/// The most a download may bring (the asset is about 1 MB).
const DOWNLOAD_MAX: u64 = 8 * 1024 * 1024;
/// PresentMon's ETW session name for our recordings.
pub const SESSION_NAME: &str = "larp-launcher-frametimes";
/// The process whose frames are recorded.
pub const TARGET: &str = "larp.exe";
/// The recordings of a larp folder, in `<larp>\logs`.
pub const FRAMETIMES_DIR: &str = "frametimes";
/// Recordings kept per larp folder (the newest).
pub const KEEP: usize = 10;

/// `%APPDATA%\larp-launcher\tools\presentmon\`, None without %APPDATA%.
pub fn tools_dir() -> Option<PathBuf> {
    let appdata = std::env::var_os("APPDATA").filter(|v| !v.is_empty())?;
    Some(tools_dir_in(Path::new(&appdata)))
}

pub fn tools_dir_in(appdata: &Path) -> PathBuf {
    appdata.join("larp-launcher").join("tools").join("presentmon")
}

pub fn exe_in(dir: &Path) -> PathBuf {
    dir.join(ASSET)
}

pub fn sha256_hex(bytes: &[u8]) -> String {
    Sha256::digest(bytes).iter().map(|b| format!("{b:02x}")).collect()
}

/// The bytes are the pinned asset.
pub fn verify(bytes: &[u8]) -> bool {
    sha256_hex(bytes) == SHA256
}

/// The checked exe in `dir`, None when it is missing or its hash is not `SHA256`.
pub fn checked_exe(dir: &Path) -> Option<PathBuf> {
    let exe = exe_in(dir);
    let bytes = std::fs::read(&exe).ok()?;
    verify(&bytes).then_some(exe)
}

/// Writes `bytes` as the exe in `dir` after checking them (through a `.part` file renamed at
/// the end). Err("hash") on a mismatch: nothing is written then.
pub fn store(dir: &Path, bytes: &[u8]) -> Result<PathBuf, String> {
    if !verify(bytes) {
        return Err("hash".into());
    }
    std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    let exe = exe_in(dir);
    let part = exe.with_extension("exe.part");
    std::fs::write(&part, bytes).map_err(|e| e.to_string())?;
    std::fs::rename(&part, &exe).map_err(|e| {
        let _ = std::fs::remove_file(&part);
        e.to_string()
    })?;
    Ok(exe)
}

/// Why getting PresentMon failed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GetError {
    /// The download did not match `SHA256`: refused.
    Hash,
    Download(String),
    Write(String),
}

/// Downloads `URL` and stores it in `dir` (`store`). Already there and checked: nothing is
/// downloaded.
pub fn download(dir: &Path) -> Result<PathBuf, GetError> {
    use std::io::Read;
    if let Some(exe) = checked_exe(dir) {
        return Ok(exe);
    }
    let agent = ureq::AgentBuilder::new()
        .https_only(true)
        .timeout_connect(std::time::Duration::from_secs(30))
        .timeout_read(std::time::Duration::from_secs(60))
        .user_agent(concat!("larp-launcher/", env!("CARGO_PKG_VERSION")))
        .build();
    let resp = agent.get(URL).call().map_err(|e| GetError::Download(e.to_string()))?;
    let mut bytes = Vec::new();
    resp.into_reader().take(DOWNLOAD_MAX + 1).read_to_end(&mut bytes).map_err(|e| GetError::Download(e.to_string()))?;
    if bytes.len() as u64 > DOWNLOAD_MAX {
        return Err(GetError::Hash);
    }
    store(dir, &bytes).map_err(|e| if e == "hash" { GetError::Hash } else { GetError::Write(e) })
}

/// PresentMon's arguments for a recording into `csv`.
pub fn args(csv: &Path) -> Vec<String> {
    vec![
        "--process_name".into(),
        TARGET.into(),
        "--output_file".into(),
        csv.to_string_lossy().into_owned(),
        "--terminate_on_proc_exit".into(),
        "--no_console_stats".into(),
        "--session_name".into(),
        SESSION_NAME.into(),
        "--stop_existing_session".into(),
    ]
}

/// One argument quoted for a Windows command line (CommandLineToArgvW's rules).
pub fn quote_arg(a: &str) -> String {
    if !a.is_empty() && !a.contains([' ', '\t', '"']) {
        return a.to_string();
    }
    let mut out = String::from("\"");
    let mut backslashes = 0;
    for c in a.chars() {
        match c {
            '\\' => backslashes += 1,
            '"' => {
                out.push_str(&"\\".repeat(backslashes * 2 + 1));
                out.push('"');
                backslashes = 0;
            }
            _ => {
                out.push_str(&"\\".repeat(backslashes));
                out.push(c);
                backslashes = 0;
            }
        }
    }
    out.push_str(&"\\".repeat(backslashes * 2));
    out.push('"');
    out
}

pub fn command_line(args: &[String]) -> String {
    args.iter().map(|a| quote_arg(a)).collect::<Vec<_>>().join(" ")
}

// ---------------------------------------------------------------- the recordings

pub fn frametimes_dir(install: &Path) -> PathBuf {
    install.join("logs").join(FRAMETIMES_DIR)
}

/// The recording's file name for the session starting at `stamp` (`backup::now_stamps`' second
/// part, `2026-12-09_102100`).
pub fn csv_name(stamp: &str) -> String {
    format!("{stamp}.csv")
}

/// The CSV files in `dir`, newest first (by name: the names are start times).
pub fn recordings(dir: &Path) -> Vec<PathBuf> {
    let mut v: Vec<PathBuf> = std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.is_file() && p.extension().is_some_and(|x| x.eq_ignore_ascii_case("csv")))
        .collect();
    v.sort();
    v.reverse();
    v
}

/// Deletes all but the newest `keep` recordings in `dir`; the number deleted.
pub fn prune(dir: &Path, keep: usize) -> usize {
    recordings(dir).into_iter().skip(keep).filter(|p| std::fs::remove_file(p).is_ok()).count()
}

/// A recording summed up.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct FrameTimes {
    /// Frames with a time (rows with a positive value in `column`).
    pub frames: usize,
    /// The column read: "MsBetweenPresents" or "FrameTime".
    pub column: String,
    /// Seconds the frames cover (the sum of their times).
    pub seconds: f64,
    /// frames / seconds.
    pub avg_fps: f64,
    /// 1000 / the 99th percentile of the frame times.
    pub low1_fps: f64,
    pub p99_ms: f64,
    pub max_ms: f64,
    /// The CSV's file name (set by the caller).
    pub file: String,
}

/// The frame-time column's names, in the order they are looked for.
pub const COLUMNS: [&str; 2] = ["MsBetweenPresents", "FrameTime"];

/// Splits a CSV line (PresentMon quotes nothing, CapFrameX and OCAT may quote fields).
fn split_csv(line: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    let mut quoted = false;
    let mut it = line.chars().peekable();
    while let Some(c) = it.next() {
        match c {
            '"' if quoted && it.peek() == Some(&'"') => {
                cur.push('"');
                it.next();
            }
            '"' => quoted = !quoted,
            ',' if !quoted => out.push(std::mem::take(&mut cur)),
            _ => cur.push(c),
        }
    }
    out.push(cur);
    out
}

/// The frame times of a PresentMon (1.x or 2.x), CapFrameX or OCAT CSV; None without a known
/// column or without frames.
pub fn parse_csv(text: &str) -> Option<FrameTimes> {
    let mut lines = text.lines().map(|l| l.trim_start_matches('\u{feff}')).filter(|l| !l.trim().is_empty() && !l.starts_with("//"));
    let header = split_csv(lines.next()?);
    let (col, name) = COLUMNS
        .iter()
        .find_map(|want| header.iter().position(|h| h.trim().eq_ignore_ascii_case(want)).map(|i| (i, *want)))?;
    let mut times: Vec<f64> = lines
        .filter_map(|l| split_csv(l).get(col).and_then(|v| v.trim().parse::<f64>().ok()))
        .filter(|v| v.is_finite() && *v > 0.0)
        .collect();
    if times.is_empty() {
        return None;
    }
    let seconds = times.iter().sum::<f64>() / 1000.0;
    let max_ms = times.iter().copied().fold(0.0, f64::max);
    times.sort_by(f64::total_cmp);
    // nearest rank
    let rank = ((0.99 * times.len() as f64).ceil() as usize).clamp(1, times.len());
    let p99_ms = times[rank - 1];
    Some(FrameTimes {
        frames: times.len(),
        column: name.to_string(),
        seconds,
        avg_fps: times.len() as f64 / seconds,
        low1_fps: 1000.0 / p99_ms,
        p99_ms,
        max_ms,
        file: String::new(),
    })
}

/// `parse_csv` of the file `p`, with its name.
pub fn read_csv(p: &Path) -> Option<FrameTimes> {
    let bytes = std::fs::read(p).ok()?;
    let mut f = parse_csv(&String::from_utf8_lossy(&bytes))?;
    f.file = p.file_name()?.to_string_lossy().into_owned();
    Some(f)
}

// ---------------------------------------------------------------- the start

/// How starting a recording went.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase", tag = "state", content = "detail")]
pub enum Start {
    /// The switch is off.
    Off,
    /// PresentMon runs and writes the CSV (its file name).
    Recording(String),
    /// The UAC prompt was declined.
    Declined,
    /// It did not start or ended at once (the reason, English).
    Failed(String),
}

/// A started PresentMon, to stop it when larp could not be started after all.
pub struct Running {
    #[cfg(windows)]
    handle: isize,
}

impl Running {
    /// Ends PresentMon (best effort: an elevated process may refuse).
    pub fn stop(&self) {
        #[cfg(windows)]
        win::terminate(self.handle);
    }
}

impl Drop for Running {
    fn drop(&mut self) {
        #[cfg(windows)]
        win::close(self.handle);
    }
}

/// Starts PresentMon elevated with `args` and waits `settle` for it to fail at once.
pub fn start_elevated(exe: &Path, args: &[String], settle: std::time::Duration) -> (Start, Option<Running>) {
    #[cfg(windows)]
    {
        win::start_elevated(exe, &command_line(args), settle)
    }
    #[cfg(not(windows))]
    {
        let _ = (exe, args, settle);
        (Start::Failed("not supported here".into()), None)
    }
}

#[cfg(windows)]
mod win {
    use super::{Running, Start};
    use std::os::windows::ffi::OsStrExt;
    use std::path::Path;
    use windows::core::PCWSTR;
    use windows::Win32::Foundation::{CloseHandle, ERROR_CANCELLED, HANDLE, WAIT_OBJECT_0};
    use windows::Win32::System::Threading::{GetExitCodeProcess, TerminateProcess, WaitForSingleObject};
    use windows::Win32::UI::Shell::{ShellExecuteExW, SEE_MASK_FLAG_NO_UI, SEE_MASK_NOASYNC, SEE_MASK_NOCLOSEPROCESS, SHELLEXECUTEINFOW};
    use windows::Win32::UI::WindowsAndMessaging::SW_HIDE;

    fn wide(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(std::iter::once(0)).collect()
    }

    fn handle(h: isize) -> HANDLE {
        HANDLE(h as *mut core::ffi::c_void)
    }

    pub fn start_elevated(exe: &Path, params: &str, settle: std::time::Duration) -> (Start, Option<Running>) {
        let file: Vec<u16> = exe.as_os_str().encode_wide().chain(std::iter::once(0)).collect();
        let params = wide(params);
        let verb = wide("runas");
        let mut info = SHELLEXECUTEINFOW {
            cbSize: std::mem::size_of::<SHELLEXECUTEINFOW>() as u32,
            fMask: SEE_MASK_NOCLOSEPROCESS | SEE_MASK_NOASYNC | SEE_MASK_FLAG_NO_UI,
            lpVerb: PCWSTR(verb.as_ptr()),
            lpFile: PCWSTR(file.as_ptr()),
            lpParameters: PCWSTR(params.as_ptr()),
            nShow: SW_HIDE.0,
            ..Default::default()
        };
        // SAFETY: `info` is sized and its strings are NUL-terminated and outlive the call.
        if let Err(e) = unsafe { ShellExecuteExW(&mut info) } {
            if e.code() == ERROR_CANCELLED.to_hresult() {
                return (Start::Declined, None);
            }
            return (Start::Failed(e.message()), None);
        }
        if info.hProcess.is_invalid() {
            return (Start::Failed("no process".into()), None);
        }
        let running = Running { handle: info.hProcess.0 as isize };
        // SAFETY: a process handle of ShellExecuteExW (SEE_MASK_NOCLOSEPROCESS), open until
        // `running` is dropped.
        let ended = unsafe { WaitForSingleObject(info.hProcess, settle.as_millis() as u32) == WAIT_OBJECT_0 };
        if ended {
            let mut code = 0u32;
            // SAFETY: as above.
            let _ = unsafe { GetExitCodeProcess(info.hProcess, &mut code) };
            return (Start::Failed(format!("PresentMon ended at once (exit code {code})")), None);
        }
        (Start::Recording(String::new()), Some(running))
    }

    pub fn terminate(h: isize) {
        // SAFETY: a process handle owned by `Running`; a refusal is ignored.
        let _ = unsafe { TerminateProcess(handle(h), 1) };
    }

    pub fn close(h: isize) {
        // SAFETY: closes the handle `Running` owns, once (from Drop).
        let _ = unsafe { CloseHandle(handle(h)) };
    }
}

#[cfg(test)]
#[path = "presentmon_tests.rs"]
mod tests;
