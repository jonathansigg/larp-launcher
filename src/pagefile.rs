//! The page file ("Auslagerungsdatei") card of the System page: RAM, Windows' commit limit (RAM
//! plus page file) and its use, the page file setting and what is allocated now, the free space
//! of the system drive, and a pure `assess` that recommends a larger manual page file when the
//! commit limit is too small for larp's resident pipelines (larp warns "Windows commit headroom
//! is low" in play.log, perf.rs `commit_low`).
//!
//! Reading needs no admin: the setting is Windows' own registry value behind WMI's
//! Win32_PageFileSetting / AutomaticManagedPagefile (`Memory Management\PagingFiles`), the
//! allocated files `ExistingPageFiles` with their sizes from the directory listing, the commit
//! figures `GetPerformanceInfo`. Changing it runs a FIXED PowerShell script elevated (UAC):
//! only a validated drive letter and two validated integers go into it (`build_script`).
//! The UI texts are `pagefile.*` keys of ui/i18n.js.

use serde::Serialize;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};

const MIB: u64 = 1024 * 1024;
/// Page file sizes Windows accepts here (MB, as WMI's InitialSize / MaximumSize).
pub const MIN_MIB: u32 = 1024;
pub const MAX_MIB: u32 = 1_048_576;
/// The recommended sizes are multiples of this (4 GB).
const STEP_MIB: u64 = 4096;
/// The smallest recommended page file (16 GB).
const FLOOR_MIB: u64 = 16_384;
/// What larp's pipelines want on top of RAM at least (32 GB).
const EXTRA_MIB: u64 = 32_768;
/// Free space kept on the drive: 20 GB plus 10 % of the drive.
const KEEP_FREE_MIB: u64 = 20_480;

/// One entry of the page file setting.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct FileSetting {
    /// Upper-case drive letter.
    pub drive: char,
    /// Both 0: the size is managed by Windows on this drive ("Größe wird vom System verwaltet").
    pub initial_mib: u32,
    pub max_mib: u32,
}

impl FileSetting {
    pub fn system_managed(&self) -> bool {
        self.initial_mib == 0
    }
}

/// The page file setting (WMI: Win32_ComputerSystem.AutomaticManagedPagefile and
/// Win32_PageFileSetting).
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", content = "files", rename_all = "lowercase")]
pub enum Setting {
    /// "Auslagerungsdateigröße für alle Laufwerke automatisch verwalten".
    Automatic,
    /// No page file at all.
    None,
    /// Per-drive entries (manual sizes or system-managed on that drive).
    Files(Vec<FileSetting>),
}

impl Setting {
    /// Any entry with a manual size (then "Zurück auf automatisch" is offered).
    pub fn manual(&self) -> bool {
        matches!(self, Setting::Files(f) if f.iter().any(|f| !f.system_managed()))
    }
}

/// A page file Windows uses now (WMI: Win32_PageFileUsage.AllocatedBaseSize).
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Allocated {
    pub drive: char,
    pub mib: u64,
}

/// The drive letter of a `X:\…` path (upper case), None for anything else ("?:\" too).
fn drive_of(path: &str) -> Option<char> {
    let mut c = path.chars();
    let d = c.next()?;
    (d.is_ascii_alphabetic() && c.next() == Some(':')).then(|| d.to_ascii_uppercase())
}

/// `PagingFiles` (REG_MULTI_SZ) as Windows writes it: "?:\pagefile.sys" = automatic for all
/// drives; "C:\pagefile.sys 32768 65536" = manual; "C:\pagefile.sys" or "… 0 0" = managed by
/// Windows on that drive; no entry = no page file.
pub fn parse_paging_files(entries: &[String]) -> Setting {
    let mut files = Vec::new();
    for e in entries {
        let mut words = e.split_whitespace();
        let Some(path) = words.next() else { continue };
        if path.starts_with("?:") {
            return Setting::Automatic;
        }
        let Some(drive) = drive_of(path) else { continue };
        let initial: u32 = words.next().and_then(|w| w.parse().ok()).unwrap_or(0);
        let max: u32 = words.next().and_then(|w| w.parse().ok()).unwrap_or(0);
        let (initial, max) = if initial == 0 { (0, 0) } else { (initial, max.max(initial)) };
        files.push(FileSetting { drive, initial_mib: initial, max_mib: max });
    }
    if files.is_empty() {
        Setting::None
    } else {
        Setting::Files(files)
    }
}

/// The drives of `ExistingPageFiles` ("\??\C:\pagefile.sys"), without duplicates.
pub fn parse_existing(entries: &[String]) -> Vec<char> {
    let mut out = Vec::new();
    for e in entries {
        let p = e.trim().trim_start_matches(r"\??\");
        if let Some(d) = drive_of(p) {
            if !out.contains(&d) {
                out.push(d);
            }
        }
    }
    out
}

/// What `detect` read on this PC.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Detected {
    /// The RAM Windows can use (MB).
    pub ram_mib: u64,
    /// Windows' commit limit: RAM plus the page files now (MB).
    pub commit_limit_mib: u64,
    pub commit_now_mib: u64,
    /// The highest commit since Windows started.
    pub commit_peak_mib: u64,
    /// None when the registry could not be read.
    pub setting: Option<Setting>,
    pub allocated: Vec<Allocated>,
    /// The drive Windows is on (where the recommendation goes).
    pub system_drive: char,
    pub drive_free_mib: Option<u64>,
    pub drive_total_mib: Option<u64>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum State {
    /// The commit limit (with the setting, after a restart if one is pending) is large enough.
    Ok,
    Recommend,
    /// The system drive has too little free space for the recommended page file.
    NoSpace,
    Unknown,
}

/// The verdict and the recommended sizes.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Assessment {
    pub state: State,
    /// The commit limit larp's pipeline cache wants: max(RAM × 1.5, RAM + 32 GB).
    pub target_commit_mib: u64,
    /// The page file size that counts now: manual initial sizes, else what is allocated.
    pub effective_mib: u64,
    /// The setting differs from what Windows uses now: it takes effect after a restart.
    pub pending_restart: bool,
    /// The recommendation on `drive` (None while unknown or without space).
    pub recommended: Option<FileSetting>,
    /// The recommendation without the space limit (what `NoSpace` could not fit).
    pub wanted: Option<FileSetting>,
    /// What the drive could take for a page file (free + its page file − the reserve).
    pub room_mib: Option<u64>,
}

fn round_up(v: u64, step: u64) -> u64 {
    v.div_ceil(step) * step
}

/// The commit limit larp's resident pipelines want for `ram_mib` of RAM.
pub fn target_commit_mib(ram_mib: u64) -> u64 {
    (ram_mib * 3 / 2).max(ram_mib + EXTRA_MIB)
}

/// The page file on `drive` for `ram_mib`: initial = max(16 GB, target − RAM) rounded up to
/// 4 GB, maximum = 2 × initial capped by `room_mib` (None: not capped). None when the room
/// does not even hold the initial size.
pub fn recommend(ram_mib: u64, drive: char, room_mib: Option<u64>) -> Option<FileSetting> {
    let need = target_commit_mib(ram_mib) - ram_mib;
    let initial = round_up(need.max(FLOOR_MIB), STEP_MIB).min(MAX_MIB as u64);
    let mut max = (initial * 2).min(MAX_MIB as u64);
    if let Some(room) = room_mib {
        if room < initial {
            return None;
        }
        max = max.min(room);
    }
    Some(FileSetting { drive, initial_mib: initial as u32, max_mib: max.max(initial) as u32 })
}

/// The pure verdict for what `detect` read.
pub fn assess(d: &Detected) -> Assessment {
    let target = target_commit_mib(d.ram_mib);
    let alloc_on = |drive: char| d.allocated.iter().filter(|a| a.drive == drive).map(|a| a.mib).sum::<u64>();
    let alloc_all: u64 = d.allocated.iter().map(|a| a.mib).sum();
    let (effective, pending) = match &d.setting {
        None => (alloc_all, false),
        Some(Setting::Automatic) => (alloc_all, d.allocated.is_empty()),
        Some(Setting::None) => (0, !d.allocated.is_empty()),
        Some(Setting::Files(files)) => {
            let mut eff = 0;
            let mut pending = false;
            for f in files {
                let now = alloc_on(f.drive);
                if f.system_managed() {
                    eff += now;
                    pending |= now == 0;
                } else {
                    eff += f.initial_mib as u64;
                    pending |= now < f.initial_mib as u64 || now > f.max_mib as u64;
                }
            }
            // a page file still in use on a drive that no longer has an entry
            pending |= d.allocated.iter().any(|a| !files.iter().any(|f| f.drive == a.drive));
            (eff, pending)
        }
    };
    let room = match (d.drive_free_mib, d.drive_total_mib) {
        (Some(free), Some(total)) => Some((free + alloc_on(d.system_drive)).saturating_sub(KEEP_FREE_MIB + total / 10)),
        _ => None,
    };
    let unknown = d.ram_mib == 0 || d.setting.is_none();
    let recommended = if unknown { None } else { recommend(d.ram_mib, d.system_drive, room) };
    let wanted = if unknown { None } else { recommend(d.ram_mib, d.system_drive, None) };
    let need = target.saturating_sub(d.ram_mib);
    // 3 % slack: "64 GB" of modules is a little less usable RAM, the sizes are rounded
    let state = if unknown {
        State::Unknown
    } else if effective + need / 32 >= need {
        State::Ok
    } else if recommended.is_none() {
        State::NoSpace
    } else {
        State::Recommend
    };
    Assessment { state, target_commit_mib: target, effective_mib: effective, pending_restart: pending, recommended, wanted, room_mib: room }
}

// ---------------------------------------------------------------- the change (elevated)

/// What the elevated script does.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Op {
    /// AutomaticManagedPagefile off, then `<drive>:\pagefile.sys` with these sizes.
    Manual { drive: char, initial_mib: u32, max_mib: u32 },
    /// AutomaticManagedPagefile on.
    Automatic,
}

/// The result path as a PowerShell single-quoted literal, or None when it holds anything but
/// plain path characters (then the script reports by its exit code only).
fn ps_path_literal(p: &Path) -> Option<String> {
    let s = p.to_str()?;
    let plain = s.chars().all(|c| c.is_ascii_alphanumeric() || " :\\._-()~".contains(c));
    let absolute = drive_of(s).is_some() && s[2..].starts_with('\\');
    (plain && absolute && s.ends_with(".json") && !s.contains("..")).then(|| format!("'{s}'"))
}

/// The fixed script for `op`. Refuses a drive that is no letter and sizes outside
/// 1024..=1048576 MB or with maximum < initial. Nothing else is put into it but the result
/// path, and only when `ps_path_literal` accepts it.
pub fn build_script(op: &Op, result: Option<&Path>) -> Result<String, String> {
    let body = match *op {
        Op::Manual { drive, initial_mib, max_mib } => {
            if !drive.is_ascii_alphabetic() {
                return Err(format!("drive {drive:?}"));
            }
            if !(MIN_MIB..=MAX_MIB).contains(&initial_mib) || !(initial_mib..=MAX_MIB).contains(&max_mib) {
                return Err(format!("sizes {initial_mib}/{max_mib}"));
            }
            let d = drive.to_ascii_uppercase();
            format!(
                "$cs = Get-CimInstance -ClassName Win32_ComputerSystem\n\
                 if ($cs.AutomaticManagedPagefile) {{ Set-CimInstance -InputObject $cs -Property @{{ AutomaticManagedPagefile = $false }} }}\n\
                 $name = '{d}:\\pagefile.sys'\n\
                 $pf = Get-CimInstance -ClassName Win32_PageFileSetting | Where-Object {{ $_.Name -ieq $name }}\n\
                 $size = @{{ InitialSize = [uint32]{initial_mib}; MaximumSize = [uint32]{max_mib} }}\n\
                 if ($pf) {{ Set-CimInstance -InputObject $pf -Property $size }}\n\
                 else {{ $size.Name = $name; New-CimInstance -ClassName Win32_PageFileSetting -Property $size | Out-Null }}\n"
            )
        }
        Op::Automatic => "$cs = Get-CimInstance -ClassName Win32_ComputerSystem\n\
             Set-CimInstance -InputObject $cs -Property @{ AutomaticManagedPagefile = $true }\n"
            .to_string(),
    };
    let result = result.and_then(ps_path_literal).unwrap_or_else(|| "$null".into());
    Ok(format!(
        "$ErrorActionPreference = 'Stop'\n\
         $result = {result}\n\
         function Write-Result($ok, $msg) {{ if ($result) {{ try {{ ConvertTo-Json -Compress @{{ ok = $ok; error = [string]$msg }} | Set-Content -LiteralPath $result -Encoding UTF8 }} catch {{ }} }} }}\n\
         try {{\n{body}Write-Result $true ''\nexit 0\n}} catch {{ Write-Result $false $_.Exception.Message; exit 1 }}\n"
    ))
}

/// The script's result file: `{"ok":true,"error":""}` (PowerShell 5.1 writes a BOM). Err with
/// the script's message when it failed; None when it is no such file.
pub fn parse_result(text: &str) -> Option<Result<(), String>> {
    let v: serde_json::Value = serde_json::from_str(text.trim_start_matches('\u{feff}').trim()).ok()?;
    match v.get("ok")?.as_bool()? {
        true => Some(Ok(())),
        false => Some(Err(v.get("error").and_then(|e| e.as_str()).unwrap_or("").trim().to_string())),
    }
}

/// Standard base64 (PowerShell's -EncodedCommand wants it, padded).
fn base64(bytes: &[u8]) -> String {
    const A: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for c in bytes.chunks(3) {
        let n = (c[0] as u32) << 16 | (*c.get(1).unwrap_or(&0) as u32) << 8 | *c.get(2).unwrap_or(&0) as u32;
        for i in 0..4 {
            if i <= c.len() {
                out.push(A[(n >> (18 - 6 * i) & 63) as usize] as char);
            } else {
                out.push('=');
            }
        }
    }
    out
}

/// PowerShell's -EncodedCommand of `script` (UTF-16LE, base64).
pub fn encoded_command(script: &str) -> String {
    let bytes: Vec<u8> = script.encode_utf16().flat_map(u16::to_le_bytes).collect();
    base64(&bytes)
}

/// How the elevated run ended.
#[derive(Debug, PartialEq, Eq)]
pub enum RunEnd {
    Done,
    /// UAC was declined.
    Cancelled,
    TimedOut,
    Failed(String),
}

// ---------------------------------------------------------------- the report and commands

/// The "commit headroom low" warning of the last play.log analysis.
#[derive(Clone, Debug, Serialize)]
pub struct LogWarning {
    pub headroom: String,
    /// larp paused keeping pipelines ("fell below").
    pub paused: bool,
    pub time: Option<String>,
    pub text: String,
    /// play.log's time (seconds since 1970).
    pub modified: u64,
}

#[derive(Clone, Debug, Serialize)]
pub struct Report {
    pub detected: Detected,
    pub assessment: Assessment,
    pub manual: bool,
    pub warning: Option<LogWarning>,
}

/// Set after a successful change: it waits for a restart even if the figures cannot tell.
static CHANGED: AtomicBool = AtomicBool::new(false);

pub fn detect() -> Detected {
    #[cfg_attr(not(windows), allow(unused_mut))]
    let mut d = Detected {
        ram_mib: 0,
        commit_limit_mib: 0,
        commit_now_mib: 0,
        commit_peak_mib: 0,
        setting: None,
        allocated: Vec::new(),
        system_drive: 'C',
        drive_free_mib: None,
        drive_total_mib: None,
    };
    #[cfg(windows)]
    win::fill(&mut d);
    d
}

fn warning(lang: &str, install: &Path) -> Option<LogWarning> {
    if !crate::paths::is_larp_dir(install) {
        return None;
    }
    let r = crate::logs::analyze(lang, install, true)?;
    let f = r.analysis.findings.iter().find(|f| f.id == "commit_low")?;
    let ev = f.evidence.first()?;
    Some(LogWarning {
        headroom: f.params.get("headroom").cloned().unwrap_or_default(),
        paused: f.severity == crate::perf::Severity::Warn,
        time: ev.time.clone(),
        text: ev.text.clone(),
        modified: r.modified,
    })
}

fn report(lang: &str, install: &Path) -> Report {
    let detected = detect();
    let mut assessment = assess(&detected);
    assessment.pending_restart |= CHANGED.load(Ordering::SeqCst);
    let manual = detected.setting.as_ref().is_some_and(Setting::manual);
    Report { detected, assessment, manual, warning: warning(lang, install) }
}

/// The card's figures, the verdict and larp's last warning. Read-only, no admin.
#[tauri::command]
pub async fn pagefile_check() -> Result<Report, String> {
    crate::blocking(|| {
        let (dir, lang) = crate::current();
        report(&lang, &dir)
    })
    .await
}

#[derive(Serialize)]
pub struct ApplyOutcome {
    /// "saved" or "cancelled" (UAC declined: nothing changed).
    pub outcome: &'static str,
    pub report: Report,
}

/// "Empfehlung anwenden" (`action` "recommend", with the sizes the dialog showed, checked
/// against a fresh recommendation) or "Zurück auf automatisch" (`action` "automatic").
/// Asks for admin rights (UAC) and runs the fixed script.
#[tauri::command]
pub async fn pagefile_apply(action: String, initial_mib: Option<u32>, max_mib: Option<u32>) -> Result<ApplyOutcome, String> {
    crate::blocking(move || {
        let (dir, lang) = crate::current();
        let op = match action.as_str() {
            "automatic" => Op::Automatic,
            "recommend" => {
                let d = detect();
                let rec = assess(&d).recommended.ok_or_else(|| crate::i18n::tr(&lang, "err.pagefile_changed").to_string())?;
                if Some(rec.initial_mib) != initial_mib || Some(rec.max_mib) != max_mib {
                    return Err(crate::i18n::tr(&lang, "err.pagefile_changed").to_string());
                }
                Op::Manual { drive: rec.drive, initial_mib: rec.initial_mib, max_mib: rec.max_mib }
            }
            _ => return Err(crate::i18n::trf(&lang, "err.pagefile_failed", &[("e", &action)])),
        };
        let nonce = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|t| t.as_nanos()).unwrap_or(0);
        let result = std::env::temp_dir().join(format!("larp-launcher-pagefile-{}-{nonce}.json", std::process::id()));
        let script = build_script(&op, Some(&result)).map_err(|e| crate::i18n::trf(&lang, "err.pagefile_failed", &[("e", &e)]))?;
        let end = run_elevated(&script);
        let file = std::fs::read_to_string(&result).ok();
        let _ = std::fs::remove_file(&result);
        let fail = |e: &str| crate::i18n::trf(&lang, "err.pagefile_failed", &[("e", e)]);
        let outcome = match end {
            RunEnd::Cancelled => "cancelled",
            RunEnd::TimedOut => return Err(crate::i18n::tr(&lang, "err.pagefile_timeout").to_string()),
            RunEnd::Failed(e) => return Err(fail(&file.as_deref().and_then(parse_result).and_then(Result::err).unwrap_or(e))),
            RunEnd::Done => {
                if let Some(Err(e)) = file.as_deref().and_then(parse_result) {
                    return Err(fail(&e));
                }
                CHANGED.store(true, Ordering::SeqCst);
                "saved"
            }
        };
        Ok(ApplyOutcome { outcome, report: report(&lang, &dir) })
    })
    .await?
}

/// "Jetzt neu starten" (after the UI's confirmation): `shutdown.exe /r /t 5`.
#[tauri::command]
pub async fn pagefile_restart() -> Result<(), String> {
    crate::blocking(|| {
        let lang = crate::lang();
        restart().map_err(|e| crate::i18n::trf(&lang, "err.pagefile_restart", &[("e", &e)]))
    })
    .await?
}

fn system32(exe: &str) -> std::path::PathBuf {
    std::env::var_os("SystemRoot")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|| std::path::PathBuf::from(r"C:\Windows"))
        .join("System32")
        .join(exe)
}

#[cfg(windows)]
fn restart() -> Result<(), String> {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    let status = std::process::Command::new(system32("shutdown.exe"))
        .args(["/r", "/t", "5"])
        .creation_flags(CREATE_NO_WINDOW)
        .status()
        .map_err(|e| e.to_string())?;
    if status.success() {
        Ok(())
    } else {
        Err(format!("exit {}", status.code().unwrap_or(-1)))
    }
}

#[cfg(not(windows))]
fn restart() -> Result<(), String> {
    Err("not supported here".into())
}

#[cfg(windows)]
fn run_elevated(script: &str) -> RunEnd {
    win::run_elevated(&system32("WindowsPowerShell\\v1.0\\powershell.exe"), script)
}

#[cfg(not(windows))]
fn run_elevated(_script: &str) -> RunEnd {
    RunEnd::Failed("not supported here".into())
}

#[cfg(windows)]
mod win {
    use super::*;
    use std::os::windows::ffi::OsStrExt;
    use windows::core::PCWSTR;
    use windows::Win32::Foundation::{CloseHandle, ERROR_CANCELLED, WAIT_OBJECT_0};
    use windows::Win32::Storage::FileSystem::GetDiskFreeSpaceExW;
    use windows::Win32::System::ProcessStatus::{GetPerformanceInfo, PERFORMANCE_INFORMATION};
    use windows::Win32::System::Registry::{RegGetValueW, HKEY_LOCAL_MACHINE, RRF_RT_REG_MULTI_SZ};
    use windows::Win32::System::Threading::{GetExitCodeProcess, WaitForSingleObject};
    use windows::Win32::UI::Shell::{ShellExecuteExW, SEE_MASK_FLAG_NO_UI, SEE_MASK_NOASYNC, SEE_MASK_NOCLOSEPROCESS, SHELLEXECUTEINFOW};
    use windows::Win32::UI::WindowsAndMessaging::SW_HIDE;

    const MM: &str = "SYSTEM\\CurrentControlSet\\Control\\Session Manager\\Memory Management";

    fn wide(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(std::iter::once(0)).collect()
    }

    pub fn fill(d: &mut Detected) {
        let mut p = PERFORMANCE_INFORMATION { cb: std::mem::size_of::<PERFORMANCE_INFORMATION>() as u32, ..Default::default() };
        // SAFETY: `p` is a PERFORMANCE_INFORMATION of the given size.
        if unsafe { GetPerformanceInfo(&mut p, p.cb) }.is_ok() {
            let page = p.PageSize as u64;
            let mib = |pages: usize| pages as u64 * page / MIB;
            d.ram_mib = mib(p.PhysicalTotal);
            d.commit_limit_mib = mib(p.CommitLimit);
            d.commit_now_mib = mib(p.CommitTotal);
            d.commit_peak_mib = mib(p.CommitPeak);
        }
        d.setting = reg_multi_sz(MM, "PagingFiles").map(|e| parse_paging_files(&e));
        let existing = reg_multi_sz(MM, "ExistingPageFiles").map(|e| parse_existing(&e)).unwrap_or_default();
        d.allocated = existing
            .into_iter()
            .map(|drive| {
                // the page file is locked; std falls back to the directory entry for its size
                let mib = std::fs::metadata(format!("{drive}:\\pagefile.sys")).map(|m| m.len() / MIB).unwrap_or(0);
                Allocated { drive, mib }
            })
            .collect();
        if let Some(c) = std::env::var("SystemDrive").ok().and_then(|s| drive_of(&s)) {
            d.system_drive = c;
        }
        let root = wide(&format!("{}:\\", d.system_drive));
        let (mut free, mut total) = (0u64, 0u64);
        // SAFETY: `root` is NUL-terminated; the out pointers are valid u64s.
        if unsafe { GetDiskFreeSpaceExW(PCWSTR(root.as_ptr()), Some(&mut free), Some(&mut total), None) }.is_ok() {
            d.drive_free_mib = Some(free / MIB);
            d.drive_total_mib = Some(total / MIB);
        }
    }

    fn reg_multi_sz(key: &str, value: &str) -> Option<Vec<String>> {
        let (key, value) = (wide(key), wide(value));
        let mut buf = vec![0u16; 4096];
        let mut size = (buf.len() * 2) as u32;
        // SAFETY: `buf` holds `size` bytes; the strings are NUL-terminated.
        let err = unsafe {
            RegGetValueW(
                HKEY_LOCAL_MACHINE,
                PCWSTR(key.as_ptr()),
                PCWSTR(value.as_ptr()),
                RRF_RT_REG_MULTI_SZ,
                None,
                Some(buf.as_mut_ptr().cast()),
                Some(&mut size),
            )
        };
        if err.is_err() {
            return None;
        }
        buf.truncate(size as usize / 2);
        Some(buf.split(|&c| c == 0).filter(|s| !s.is_empty()).map(String::from_utf16_lossy).collect())
    }

    pub fn run_elevated(ps: &Path, script: &str) -> RunEnd {
        let file: Vec<u16> = ps.as_os_str().encode_wide().chain(std::iter::once(0)).collect();
        let params = wide(&format!(
            "-NoProfile -NonInteractive -ExecutionPolicy Bypass -WindowStyle Hidden -EncodedCommand {}",
            encoded_command(script)
        ));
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
                return RunEnd::Cancelled;
            }
            return RunEnd::Failed(e.message());
        }
        if info.hProcess.is_invalid() {
            return RunEnd::Failed("no process".into());
        }
        // SAFETY: a process handle of ShellExecuteExW (SEE_MASK_NOCLOSEPROCESS), closed below.
        let end = unsafe {
            if WaitForSingleObject(info.hProcess, 120_000) != WAIT_OBJECT_0 {
                RunEnd::TimedOut
            } else {
                let mut code = 1u32;
                match GetExitCodeProcess(info.hProcess, &mut code) {
                    Ok(()) if code == 0 => RunEnd::Done,
                    Ok(()) => RunEnd::Failed(format!("exit {code}")),
                    Err(e) => RunEnd::Failed(e.message()),
                }
            }
        };
        // SAFETY: closes the handle opened above once.
        let _ = unsafe { CloseHandle(info.hProcess) };
        end
    }
}

#[cfg(test)]
#[path = "pagefile_tests.rs"]
mod tests;
