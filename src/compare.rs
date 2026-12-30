//! The comparison tool for the Blood migration (docs/blood-migration.md): runs one command by its
//! name and JSON arguments on a copy of a folder and reports its answer and every file after it with
//! its SHA-256, so that a ported command can be held against the Rust one. Only in test builds.
//!
//! `cargo test` runs the cases in `compare_tests.rs`; a command in `table::PORTED` is compared with
//! the Rust one, any other with itself, which shows that nothing in the report changes by chance.
//! By hand, see `one_command`.
//!
//! Each run is a process of its own (the launcher keeps state in statics, and the folders come from
//! environment variables), started from the test program, with the clock stopped, a made-up PC and
//! every folder of the launcher below one temporary folder:
//! `Larp` (LARP_LAUNCHER_DIR), `larp-more-better`, `config/larp-launcher/launcher.json`, `local`,
//! `cache`, `home`, `tmp`. `$ROOT` in the arguments and in launcher.json stands for that folder; a
//! path outside of it is refused.

use crate::{hardware, table, Rt};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::fs;
use std::path::{Component, Path, PathBuf, MAIN_SEPARATOR_STR};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};
use tauri::ipc::{CallbackFn, Invoke, InvokeBody, InvokeResponseBody};
use tauri::test::{mock_builder, mock_context, noop_assets, INVOKE_KEY};

/// 2026-01-02 03:04:05, in UTC and as local time.
pub const CLOCK: u64 = 1_767_323_045;
#[cfg(windows)]
pub const CLOCK_LOCAL: [u16; 6] = [2026, 1, 2, 3, 4, 5];
const CLOCK_ENV: &str = "LARP_COMPARE_CLOCK";
const JOB_ENV: &str = "LARP_COMPARE_JOB";
const ROOT: &str = "$ROOT";
const STATE: &str = "config/larp-launcher/launcher.json";
/// The modification time of every file at the start: an hour before `CLOCK`.
const OLD: u64 = CLOCK - 3600;

/// The time in a run of the tool; None anywhere else.
pub fn stopped_clock() -> Option<u64> {
    std::env::var(CLOCK_ENV).ok()?.parse().ok()
}

/// The commands the tool runs: those that only read and write files in the launcher's folders. Not
/// here, so refused: what opens or starts a program, needs the network or an account, changes
/// Windows, only answers for this PC (hardware, screens), or goes on as a job after its answer.
pub const COMMANDS: &[&str] = &[
    // the launcher's state, installations and source
    "get_state",
    "set_lang",
    "set_engine",
    "set_larp_dir",
    "suggest_target",
    "parse_repo",
    "get_source",
    "set_source",
    "list_releases",
    "check_source_updates",
    "list_installations",
    "installation_size",
    "rename_installation",
    "set_default_installation",
    "use_installation",
    "suggest_installation",
    "create_installation",
    "remove_installation",
    "restore_previous",
    "discard_previous",
    "package_check",
    "game_check",
    "set_game_dir",
    "screen_set",
    // settings, recommendations, controls
    "load_settings",
    "save_settings",
    "preview_recommendations",
    "recommended_values",
    "apply_recommendations",
    "adapted_reset",
    "load_controls",
    "save_controls",
    // mods
    "list_mods",
    "mod_releases",
    "get_load_order",
    "move_load_order",
    "get_vise_load_order",
    "move_vise_load_order",
    "list_mods_extra",
    "set_vise_enabled",
    "set_vise_script_enabled",
    "set_custom_plugin_enabled",
    // crash help, logs, reports
    "crash_report",
    "logs_list",
    "logs_read",
    "logs_mask",
    "logs_save",
    "perf_analyze",
    "ai_help_prompt",
    "ai_perf_prompt",
    "ai_instructions",
    "ai_user_instructions_set",
    "ai_parse_answer",
    "ai_agents_set",
    "debug_state",
    "set_debug_mode",
    "debug_report",
    "debug_bundle",
    "issue_draft",
    "diag_default_path",
    "diag_export",
    "presentmon_state",
    "presentmon_disable",
    // backup and cache
    "backup_info",
    "backup_export",
    "backup_preview",
    "backup_import",
    "set_auto_backup",
    "cache_info",
    "cache_sizes",
    "cache_preview",
    "uninstall_inventory",
    "uninstall_size",
    // larp-more-better
    "lmb_info",
    "lmb_set_dir",
    "lmb_set_source",
    "lmb_backup",
    "lmb_load_settings",
    "lmb_save_settings",
    "lmb_load_controls",
    "lmb_save_controls",
    "lmb_mods",
    "lmb_mod_install",
    "lmb_mod_set",
    "lmb_mod_remove",
    "lmb_backups",
    "lmb_restore",
    "lmb_export",
    "lmb_import",
    // what larp and larp-more-better share
    "share_state",
    "share_set",
    "share_sync",
    "share_settings_offer",
    "share_settings_larp",
];

/// Commands that are refused while LARP_LAUNCHER_DIR is set: with one of them the larp folder is
/// launcher.json's (without one there the default, below `home` or `local`).
const SWITCHING: [&str; 3] = ["use_installation", "create_installation", "remove_installation"];

/// How long a run may take.
const LIMIT: Duration = Duration::from_secs(120);

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Side {
    /// Every command in Rust, down to the functions that are ported to Blood (`blood.rs`).
    Rust,
    /// As the launcher runs them: `table::PORTED`, the rest in Rust; with the feature `blood` their
    /// ported functions in Blood.
    Ported,
    /// `tests::STAND_INS`, to test the tool itself.
    StandIns,
}

/// Commands to run one after the other in one process, usually one.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Job {
    pub steps: Vec<(String, Value)>,
    /// The exit code of a failed run of larp just before, for the crash help.
    pub failed_run: Option<i32>,
    pub side: Side,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Answer {
    Ok(Value),
    Err(Value),
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Report {
    /// The answer of each command, in order.
    pub answers: Vec<Answer>,
    /// What the commands did to the files: "new", "changed" or "removed".
    pub changes: BTreeMap<String, &'static str>,
    /// Every file with its SHA-256; a folder ends with `/`.
    pub files: BTreeMap<String, String>,
}

/// Every string in `v` through `f`, also the keys of objects (then with true).
fn map_strings(v: Value, f: &dyn Fn(String, bool) -> Result<String, String>) -> Result<Value, String> {
    Ok(match v {
        Value::String(s) => Value::String(f(s, false)?),
        Value::Array(a) => Value::Array(a.into_iter().map(|v| map_strings(v, f)).collect::<Result<_, _>>()?),
        Value::Object(o) => {
            Value::Object(o.into_iter().map(|(k, v)| Ok((f(k, true)?, map_strings(v, f)?))).collect::<Result<_, String>>()?)
        }
        v => v,
    })
}

/// `v` with `$ROOT` filled in; Err when a string in it is a path outside `root`, so that no real
/// folder is ever read or written.
fn fill_in(v: Value, root: &Path) -> Result<Value, String> {
    map_strings(v, &|s, key| {
        let s = match s.strip_prefix(ROOT) {
            Some(rest) => format!("{}{}", root.display(), rest.replace('/', MAIN_SEPARATOR_STR)),
            None => s,
        };
        let p = Path::new(s.trim().trim_matches('"').trim());
        // the keys of larp folders in launcher.json are in lower case
        let inside = p.to_string_lossy().to_lowercase().starts_with(&*root.to_string_lossy().to_lowercase());
        let outside = p.has_root() && !inside || p.components().any(|c| c == Component::ParentDir);
        if outside {
            return Err(format!("a path outside the temporary folder: {s}"));
        }
        // launcher.json's records of a larp folder
        Ok(if key && inside { crate::source::install_key(p) } else { s })
    })
}

fn io<T>(p: &Path, r: std::io::Result<T>) -> Result<T, String> {
    r.map_err(|e| format!("{}: {e}", p.display()))
}

/// Copies `from`, and gives every file the time `OLD`. A link is refused: it may lead out.
fn copy(from: &Path, to: &Path) -> Result<(), String> {
    io(to, fs::create_dir_all(to))?;
    for e in io(from, fs::read_dir(from))? {
        let e = io(from, e)?;
        let (path, to) = (e.path(), to.join(e.file_name()));
        if crate::common::is_link(&path) {
            return Err(format!("a link: {}", path.display()));
        }
        if path.is_dir() {
            copy(&path, &to)?;
        } else {
            io(&to, fs::write(&to, io(&path, fs::read(&path))?))?;
            let f = io(&to, fs::File::options().write(true).open(&to))?;
            io(&to, f.set_modified(std::time::UNIX_EPOCH + Duration::from_secs(OLD)))?;
        }
    }
    Ok(())
}

/// Every file and folder below `dir`, as in `Report::files`.
fn tree(root: &Path, dir: &Path, out: &mut BTreeMap<String, String>) -> Result<(), String> {
    for e in io(dir, fs::read_dir(dir))? {
        let path = io(dir, e)?.path();
        let name = path.strip_prefix(root).unwrap_or(&path).to_string_lossy().replace('\\', "/");
        if crate::common::is_link(&path) {
            out.insert(name, format!("link to {}", io(&path, fs::read_link(&path))?.display()));
        } else if path.is_dir() {
            out.insert(format!("{name}/"), String::new());
            tree(root, &path, out)?;
        } else {
            out.insert(name, io(&path, crate::mods::sha256_file(&path))?);
        }
    }
    Ok(())
}

fn changes(before: &BTreeMap<String, String>, after: &BTreeMap<String, String>) -> BTreeMap<String, &'static str> {
    let new = after.iter().filter_map(|(k, v)| match before.get(k) {
        None => Some((k.clone(), "new")),
        Some(b) if b != v => Some((k.clone(), "changed")),
        Some(_) => None,
    });
    let removed = before.keys().filter(|k| !after.contains_key(*k)).map(|k| (k.clone(), "removed"));
    new.chain(removed).collect()
}

/// Runs `job` on a copy of `folder` in the new folder `work`, which is deleted at the end. Two runs
/// can be compared when `work` is the same, because answers and files contain it.
pub fn run(folder: &Path, work: &Path, job: &Job) -> Result<Report, String> {
    if let Some((name, _)) = job.steps.iter().find(|(n, _)| !COMMANDS.contains(&n.as_str())) {
        return Err(format!("{name} is not a command this tool runs (compare::COMMANDS)"));
    }
    // it must be new, so that the end deletes nothing else
    io(work, fs::create_dir_all(work.parent().unwrap_or(work)))?;
    io(work, fs::create_dir(work))?;
    let report = run_in(folder, work, job);
    let gone = io(work, fs::remove_dir_all(work));
    report.and_then(|r| gone.map(|()| r))
}

fn run_in(folder: &Path, work: &Path, job: &Job) -> Result<Report, String> {
    let work = &plain(io(work, fs::canonicalize(work))?);
    let root = work.join("root");
    copy(folder, &root)?;
    for d in ["Larp", "config", "local", "cache", "home", "tmp"] {
        io(&root, fs::create_dir_all(root.join(d)))?;
    }
    let state = root.join(STATE);
    if state.is_file() {
        let v = serde_json::from_str(&io(&state, fs::read_to_string(&state))?).map_err(|e| format!("launcher.json: {e}"))?;
        io(&state, fs::write(&state, serde_json::to_vec_pretty(&fill_in(v, &root)?).unwrap_or_default()))?;
    }
    let mut job = job.clone();
    for (_, args) in &mut job.steps {
        *args = fill_in(args.take(), &root)?;
    }
    let mut before = BTreeMap::new();
    tree(&root, &root, &mut before)?;
    let (job_file, answer_file) = (work.join("job.json"), work.join("answers.json"));
    io(&job_file, fs::write(&job_file, serde_json::to_vec(&job).map_err(|e| e.to_string())?))?;

    let mut cmd = Command::new(std::env::current_exe().map_err(|e| e.to_string())?);
    cmd.args(["--exact", "compare::tests::child", "--ignored", "--nocapture"]).current_dir(&root).env_clear();
    // what programs need to run at all
    for name in ["PATH", "LD_LIBRARY_PATH", "SystemRoot", "SystemDrive", "windir", "ComSpec", "PATHEXT", "WINEPREFIX"] {
        cmd.envs(std::env::var_os(name).map(|v| (name, v)));
    }
    if !job.steps.iter().any(|(n, _)| SWITCHING.contains(&n.as_str())) {
        cmd.env(crate::paths::LARP_DIR_ENV, root.join("Larp"));
    }
    cmd.env(JOB_ENV, &job_file).env(CLOCK_ENV, CLOCK.to_string());
    for (dir, names) in [
        ("config", &["APPDATA", "XDG_CONFIG_HOME"][..]),
        ("local", &["LOCALAPPDATA", "XDG_DATA_HOME"]),
        ("cache", &["XDG_CACHE_HOME"]),
        ("home", &["HOME", "USERPROFILE"]),
        ("tmp", &["TMPDIR", "TMP", "TEMP"]),
    ] {
        cmd.envs(names.iter().map(|n| (n, root.join(dir))));
    }
    cmd.envs([("TZ", "UTC0"), ("USER", "compare-user"), ("USERNAME", "compare-user"), ("COMPUTERNAME", "COMPARE-PC")]);
    #[cfg(feature = "blood")]
    {
        let lib = std::env::var(crate::blood::LIB_ENV).ok().filter(|_| job.side == Side::Ported);
        cmd.env(crate::blood::LIB_ENV, lib.unwrap_or("off".into()));
    }
    let log = work.join("log.txt");
    let log_file = io(&log, fs::File::create(&log))?;
    cmd.stdin(Stdio::null()).stderr(io(&log, log_file.try_clone())?).stdout(log_file);
    let mut child = cmd.spawn().map_err(|e| format!("the run did not start: {e}"))?;
    let start = Instant::now();
    while child.try_wait().map_err(|e| e.to_string())?.is_none() {
        if start.elapsed() > LIMIT {
            let _ = child.kill();
            let _ = child.wait();
            return Err(format!("no answer after {} s", LIMIT.as_secs()));
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    let answers = fs::read(&answer_file)
        .ok()
        .and_then(|b| serde_json::from_slice(&b).ok())
        .ok_or_else(|| format!("the run ended without an answer: {}", String::from_utf8_lossy(&fs::read(&log).unwrap_or_default())))?;
    let mut files = BTreeMap::new();
    tree(&root, &root, &mut files)?;
    Ok(Report { answers, changes: changes(&before, &files), files })
}

/// Without the `\\?\` that Windows' `canonicalize` puts in front.
fn plain(p: PathBuf) -> PathBuf {
    match p.to_str().and_then(|s| s.strip_prefix(r"\\?\")) {
        Some(s) if !s.starts_with("UNC") => PathBuf::from(s),
        _ => p,
    }
}

/// What differs between two reports, one line each; empty when they are the same.
pub fn differences(a: &Report, b: &Report) -> Vec<String> {
    let mut out = Vec::new();
    let text = |x: Option<&Answer>| serde_json::to_string(&x).unwrap_or_default();
    for i in 0..a.answers.len().max(b.answers.len()) {
        let (x, y) = (a.answers.get(i), b.answers.get(i));
        if x != y {
            out.push(format!("answer {}: {} | {}", i + 1, text(x), text(y)));
        }
    }
    let names: std::collections::BTreeSet<_> = a.files.keys().chain(b.files.keys()).collect();
    for n in names {
        let (x, y) = (a.files.get(n), b.files.get(n));
        if x != y {
            let shown = |v: Option<&String>| v.map_or("not there".to_string(), |v| format!("\"{v}\""));
            out.push(format!("{n}: {} | {}", shown(x), shown(y)));
        }
    }
    out
}

/// The PC of every run, so that a report does not depend on the real one.
fn made_up_pc() -> (hardware::Hardware, crate::cachebackup::GpuId) {
    let gpu_name = "NVIDIA GeForce RTX 4070";
    let hw = hardware::Hardware {
        gpu_name: gpu_name.into(),
        vendor: hardware::Vendor::Nvidia,
        vram_gib: 12.0,
        gpu_gen: Some(40),
        ram_gib: 32.0,
        cores: 16,
        windows: "Windows 11 Pro 10.0.26100".into(),
        x64: true,
        windows_major: 10,
        monitor: Some(hardware::Monitor { width: 2560, height: 1440, refresh_hz: 144, hdr_on: false }),
    };
    let gpu = crate::cachebackup::GpuId {
        name: gpu_name.into(),
        vendor_id: 0x10DE,
        device_id: 0x2786,
        driver: "576.80".into(),
        driver_raw: "32.0.15.7680".into(),
    };
    (hw, gpu)
}

/// Calls the command `name` the way the UI does, through Tauri with a stand-in window.
pub fn call(handler: fn(Invoke<Rt>) -> bool, steps: &[(String, Value)]) -> Vec<Answer> {
    let app = mock_builder().invoke_handler(handler).build(mock_context(noop_assets())).expect("the stand-in app");
    let window = tauri::WebviewWindowBuilder::new(&app, "main", Default::default()).build().expect("the stand-in window");
    let url: tauri::Url = if cfg!(windows) { "http://tauri.localhost" } else { "tauri://localhost" }.parse().expect("a URL");
    let one = |(name, args): &(String, Value)| {
        let request = tauri::webview::InvokeRequest {
            cmd: name.clone(),
            callback: CallbackFn(0),
            error: CallbackFn(1),
            url: url.clone(),
            body: InvokeBody::Json(args.clone()),
            headers: Default::default(),
            invoke_key: INVOKE_KEY.into(),
        };
        match tauri::test::get_ipc_response(&window, request) {
            Ok(InvokeResponseBody::Json(text)) => Answer::Ok(serde_json::from_str(&text).unwrap_or(Value::String(text))),
            Ok(InvokeResponseBody::Raw(bytes)) => Answer::Ok(json!({ "bytes": bytes })),
            Err(e) => Answer::Err(e),
        }
    };
    steps.iter().map(one).collect()
}

/// A run's own process: does the job in `JOB_ENV` and writes the answers beside it.
fn child(stand_ins: fn(Invoke<Rt>) -> bool) {
    let Some(job_file) = std::env::var_os(JOB_ENV).map(PathBuf::from) else { return };
    let job: Job = serde_json::from_slice(&fs::read(&job_file).expect("the job")).expect("the job");
    let (hw, gpu) = made_up_pc();
    if let Some(code) = job.failed_run {
        let ctx = crate::crash::capture(&crate::current().0, &hw, Some(code), OLD);
        *crate::lock(&crate::LAST_CRASH) = Some((1, ctx));
    }
    let _ = crate::HARDWARE.set(crate::HardwareInfo { vram_tier: hardware::vram_tier(hw.vram_gib), hw });
    let _ = crate::CACHE_GPU.set(gpu);
    let handler: fn(Invoke<Rt>) -> bool = match job.side {
        Side::Rust => |i| table::handle_with(&[], i),
        Side::Ported => table::handle,
        Side::StandIns => stand_ins,
    };
    let answers = call(handler, &job.steps);
    fs::write(job_file.with_file_name("answers.json"), serde_json::to_vec(&answers).expect("the answers")).expect("the answers");
}

#[cfg(test)]
#[path = "compare_tests.rs"]
mod tests;
