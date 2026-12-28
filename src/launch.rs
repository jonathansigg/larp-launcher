//! Starts larp.exe itself (replaces the stock launch.ps1): no console window, the larp folder as
//! working directory, only the environment variables the launcher decides on.
//!
//! The console (Series X or S) is not passed: larp reads it from menu_style.ini.
use crate::i18n::{tr, trf};
use crate::procs::{self, PLAY_TAIL_LINES};
use crate::stores::LauncherOptions;
use std::fs::File;
#[cfg(not(target_os = "linux"))]
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
#[cfg(not(target_os = "linux"))]
use std::sync::{Arc, Mutex};
use std::thread;

#[cfg(windows)]
use std::os::windows::process::CommandExt;

/// CREATE_NO_WINDOW
#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

/// The game's exe in the game folder.
pub const GAME_EXE: &str = "game_scarlett_master.exe";

/// The environment larp gets, on top of the launcher's own with every `LARP_*` variable removed.
/// Paths and the trainer switch as the stock script sets them. Not set, so that larp's own files
/// and F10 rows stay in charge: `LARP_FRAME_RATE` (settings.ini), `LARP_PROMPTS`,
/// `LARP_DS_TRIGGERS` (menu_style.ini), `LARP_PRELOAD_THREADS` (RAM-based default).
/// `no_mods` (the start card's one-time "start without mods") adds `LARP_NO_MODS=1`, so larp
/// loads nothing from `mods\`.
pub fn build_env(install: &Path, launcher: &LauncherOptions, no_mods: bool) -> Vec<(String, String)> {
    let path = |p: PathBuf| p.to_string_lossy().into_owned();
    let mut env = vec![
        ("LARP_CACHE_DIR".to_string(), path(install.join("cache"))),
        ("LARP_DATA_DIR".to_string(), path(install.join("data"))),
        ("LARP_DLSS_PATH".to_string(), path(install.join("bin").join("dlss"))),
        ("LARP_FSR_PATH".to_string(), path(install.join("bin").join("fsr"))),
        ("LARP_TRAINER".to_string(), "1".to_string()),
    ];
    if launcher.hdr {
        env.push(("LARP_HDR".into(), "1".into()));
        if launcher.hdr_max_nits != "default" {
            env.push(("LARP_HDR_MAX_NITS".into(), launcher.hdr_max_nits.clone()));
        }
        if launcher.hdr_paper_white != "default" {
            env.push(("LARP_HDR_PAPER_WHITE".into(), launcher.hdr_paper_white.clone()));
        }
    }
    if launcher.pipeline_wait != "off" {
        env.push(("LARP_PIPELINE_WAIT_MS".into(), launcher.pipeline_wait.clone()));
    }
    if no_mods {
        env.push(("LARP_NO_MODS".into(), "1".into()));
    }
    env
}

/// `run <exe> --execute --`, plus `-skipToIIS` unless the intro is wanted. No `--console` and no
/// `--stream-budget`: larp reads both from menu_style.ini.
pub fn build_args(game_exe: &Path, intro: bool) -> Vec<String> {
    let mut args = vec!["run".to_string(), game_exe.to_string_lossy().into_owned(), "--execute".to_string(), "--".to_string()];
    if !intro {
        args.push("-skipToIIS".to_string());
    }
    args
}

/// `game_scarlett_master.exe` in the folder game-dir.txt names (first line; BOM, blanks and
/// quotes stripped). Err in `lang`: no or empty game-dir.txt, or no game in that folder.
pub fn game_exe(lang: &str, install: &Path) -> Result<PathBuf, String> {
    let dir = game_dir_setting(install);
    if dir.is_empty() {
        return Err(tr(lang, "err.no_game_dir").into());
    }
    let exe = Path::new(&dir).join(GAME_EXE);
    if !exe.is_file() {
        return Err(trf(lang, "err.game_missing", &[("p", &exe.to_string_lossy())]));
    }
    Ok(exe)
}

/// The game folder game-dir.txt names: its first line with BOM, blanks and quotes stripped; ""
/// when the file is missing or empty.
pub fn game_dir_setting(install: &Path) -> String {
    let text = std::fs::read(install.join("game-dir.txt")).unwrap_or_default();
    let text = String::from_utf8_lossy(&text);
    let first = text.trim_start_matches('\u{feff}').lines().next().unwrap_or("");
    first.trim().trim_matches('"').trim().to_string()
}

/// A run of larp that did not end well.
#[derive(Debug, Clone, PartialEq)]
pub struct Failure {
    /// `procs::play_failure_message`'s text (or the wait error) in the start's language.
    pub message: String,
    /// larp's exit code; None when it is not known.
    pub code: Option<i32>,
    /// When larp was started (seconds since 1970), to tell this run's crashes.log entry from
    /// older ones.
    pub started_unix: u64,
}

/// What a start brought besides larp running.
#[derive(Debug, Clone, PartialEq)]
pub struct Started {
    pub started_unix: u64,
    /// The frame-time recording (`presentmon`).
    pub frames: crate::presentmon::Start,
    /// larp.exe, on Linux the run.sh that leads its process group (`procs::stop_larp`).
    pub pid: u32,
}

/// How a start differs from a plain one.
#[derive(Debug, Clone, Default)]
pub struct Mode {
    /// The start card's one-time "start without mods".
    pub no_mods: bool,
    /// larp's preload run: make the pipelines and end (`prepare`).
    pub prepare: bool,
    /// The PresentMon recording (`start_recording`).
    pub frames: Option<Result<PathBuf, String>>,
    /// The screen to open the game on (`screen`, Windows only) and the output size picked for
    /// it; None: where Windows opens it.
    pub screen: Option<(crate::screen::Screen, Option<String>)>,
}

/// settings.ini's `resolution`; "" when the file or the key is missing.
pub fn current_resolution(install: &Path) -> String {
    let text = std::fs::read_to_string(crate::stores::store_path(install, crate::stores::Store::Settings)).unwrap_or_default();
    crate::settings::parse_game(&text)
        .into_iter()
        .find(|s| s.section == "picture" && s.key == "resolution")
        .map_or_else(String::new, |s| s.value)
}

/// The output sizes the larp of `install` takes: those its settings.ini lists for
/// `resolution`, else (no file, key or list) `settings::BASE_SIZES`.
pub fn output_sizes(install: &Path) -> Vec<String> {
    let text = std::fs::read_to_string(crate::stores::store_path(install, crate::stores::Store::Settings)).unwrap_or_default();
    crate::settings::parse_game(&text)
        .into_iter()
        .find(|s| s.section == "picture" && s.key == "resolution" && !s.choices.is_empty())
        .map_or_else(|| crate::settings::BASE_SIZES.map(String::from).to_vec(), |s| s.choices)
}

/// What a chosen screen changes for this run only: HDR stays off on a screen that does not show
/// it, and the output size of settings.ini gives way when it does not suit the screen.
#[cfg_attr(target_os = "linux", allow(dead_code))]
fn fit_to_screen(
    install: &Path,
    launcher: &mut LauncherOptions,
    screen: &crate::screen::Screen,
    picked: Option<&str>,
) -> Option<(String, String)> {
    launcher.hdr &= screen.hdr_on;
    let size = crate::screen::resolution_for(screen, picked, &current_resolution(install), &output_sizes(install))?;
    Some(("LARP_RESOLUTION".into(), size))
}

/// Starts the PresentMon recording for a run of `install` (`frames`: None = off, Err = on but
/// PresentMon is not usable). The CSV folder is made by us (so its files stay the user's) and
/// keeps the newest `presentmon::KEEP` recordings, this one included.
fn start_recording(
    install: &Path,
    frames: Option<Result<PathBuf, String>>,
) -> (crate::presentmon::Start, Option<crate::presentmon::Running>) {
    use crate::presentmon::{self as pm, Start};
    let exe = match frames {
        None => return (Start::Off, None),
        Some(Err(why)) => return (Start::Failed(why), None),
        Some(Ok(exe)) => exe,
    };
    let dir = pm::frametimes_dir(install);
    if let Err(e) = std::fs::create_dir_all(&dir) {
        return (Start::Failed(e.to_string()), None);
    }
    pm::prune(&dir, pm::KEEP - 1);
    let (_, stamp, _) = crate::backup::now_stamps();
    let name = pm::csv_name(&stamp);
    match pm::start_elevated(&exe, &pm::args(&dir.join(&name)), std::time::Duration::from_millis(1500)) {
        (Start::Recording(_), r) => (Start::Recording(name), r),
        (other, r) => (other, r),
    }
}

/// Seconds since 1970 (0 if the clock is before it).
pub fn unix_now() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

/// Starts `<install>\bin\larp.exe` without waiting. stdout and stderr go to `logs\play.log`
/// (written anew), both drained on threads; the last 20 stderr lines feed the failure message.
/// A thread waits for the game (the whole session); once play.log is complete it calls `on_end`
/// (every exit, before `on_failure`) and, on a non-zero exit, `on_failure` with
/// `procs::play_failure_message`'s text in `lang`, the exit code and the start time. Err (in
/// `lang`) when the game folder is not set or wrong, or larp cannot start; nothing is spawned
/// then. `mode.frames`: the PresentMon recording (`start_recording`), started right before larp so
/// its UAC prompt comes before the game's window; declined or failed, larp starts all the same.
/// The run is noted in `logs\launcher-last-run.json` (`diag`), its end with the exit code
/// before `on_end`, which gets the exit code too.
#[cfg(not(target_os = "linux"))]
pub fn start<E, F>(lang: &str, install: &Path, mode: Mode, on_end: E, on_failure: F) -> Result<Started, String>
where
    E: FnOnce(Option<i32>) + Send + 'static,
    F: FnOnce(Failure) + Send + 'static,
{
    let exe = game_exe(lang, install)?;
    let mut launcher = crate::stores::load_launcher_options(install);
    // best effort: a menu file that cannot be written is no reason not to play
    let _ = crate::settings::repair_menu_flags(lang, install);
    let start_err = |e: std::io::Error| trf(lang, "err.play_start", &[("e", &e.to_string())]);

    let size = mode.screen.as_ref().and_then(|(s, picked)| fit_to_screen(install, &mut launcher, s, picked.as_deref()));
    let mut env = build_env(install, &launcher, mode.no_mods);
    env.extend(size);
    if mode.prepare {
        env.push((crate::prepare::ENV.into(), "1".into()));
    }
    env.extend(crate::debugmode::begin(install));
    let logs = install.join("logs");
    for dir in [install.join("cache"), install.join("data"), logs.clone()] {
        std::fs::create_dir_all(&dir).map_err(start_err)?;
    }
    let log = Arc::new(Mutex::new(File::create(logs.join("play.log")).map_err(start_err)?));

    let mut cmd = Command::new(install.join("bin").join("larp.exe"));
    for (name, _) in std::env::vars_os() {
        if name.to_string_lossy().to_ascii_uppercase().starts_with("LARP_") {
            cmd.env_remove(name);
        }
    }
    cmd.envs(env)
        .args(build_args(&exe, launcher.intro))
        .current_dir(install)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    #[cfg(windows)]
    cmd.creation_flags(CREATE_NO_WINDOW);
    let (frames, recorder) = start_recording(install, mode.frames);
    let started_unix = unix_now();
    let mut child = match cmd.spawn() {
        Ok(c) => c,
        Err(e) => {
            if let Some(r) = &recorder {
                r.stop();
            }
            return Err(start_err(e));
        }
    };
    drop(recorder);
    let csv = match &frames {
        crate::presentmon::Start::Recording(name) => Some(name.clone()),
        _ => None,
    };
    crate::diag::note_start(install, started_unix, csv);
    let pid = child.id();
    #[cfg(windows)]
    if let Some((s, _)) = mode.screen {
        crate::screen::place(pid, s);
    }

    let to_log = |log: Arc<Mutex<File>>| {
        move |line: &str| {
            let mut f = log.lock().unwrap_or_else(|e| e.into_inner());
            let _ = f.write_all(line.as_bytes());
            let _ = f.write_all(b"\r\n");
        }
    };
    let out = child.stdout.take().map(|o| {
        let sink = to_log(Arc::clone(&log));
        thread::spawn(move || procs::tail_lines(o, 0, &sink))
    });
    let err = child.stderr.take().map(|e| {
        let sink = to_log(Arc::clone(&log));
        thread::spawn(move || procs::tail_lines(e, PLAY_TAIL_LINES, &sink))
    });
    let lang = lang.to_string();
    let ended = install.to_path_buf();
    thread::spawn(move || {
        let status = child.wait();
        // the pipes close with the game; a stray grandchild holding them would delay this
        if let Some(o) = out {
            let _ = o.join();
        }
        let tail = err.and_then(|e| e.join().ok()).unwrap_or_default();
        // every line is in play.log now; its handle goes before the callback reads the file
        drop(log);
        let code = status.as_ref().ok().and_then(|s| s.code());
        crate::diag::note_end(&ended, code, unix_now());
        on_end(code);
        match status {
            Ok(s) if s.success() => {}
            Ok(s) => on_failure(Failure { message: procs::play_failure_message(&lang, s.code(), &tail), code: s.code(), started_unix }),
            Err(e) => on_failure(Failure { message: trf(&lang, "err.wait_game", &[("e", &e.to_string())]), code: None, started_unix }),
        }
    });
    Ok(Started { started_unix, frames, pid })
}

/// run.sh's arguments: the game, then larp's own after run.sh's `--`. run.sh adds `run` and
/// `--execute` itself; the second `--` is larp's, before the game's arguments.
#[cfg(target_os = "linux")]
fn run_sh_args(game_exe: &Path, intro: bool, setup: bool) -> Vec<String> {
    let mut args = vec!["--no-tail".to_string()];
    if setup {
        args.push("--setup".into());
    }
    args.push(game_exe.to_string_lossy().into_owned());
    args.push("--".into());
    args.extend(build_args(game_exe, intro).into_iter().skip_while(|a| a != "--"));
    args
}

/// The exit code run.sh's batch file wrote at the end of play.log. The script's own exit code has
/// eight bits only and would lose a crash code such as 0xC0000005.
#[cfg(target_os = "linux")]
fn logged_exit_code(log: &str) -> Option<i32> {
    let line = log.lines().rev().find_map(|l| l.trim().strip_prefix("[larp exited with code "))?;
    let n: i64 = line.split(']').next()?.trim().parse().ok()?;
    // cmd.exe prints a signed number, a script may print it unsigned
    i32::try_from(n).ok().or_else(|| u32::try_from(n).ok().map(|u| u as i32))
}

/// What to show of a run that failed: larp's own error at the end of play.log, or run.sh's
/// output when larp never ran. Empty when the game ended by itself with an error code.
#[cfg(target_os = "linux")]
fn failure_lines(play_log: &str, script_log: &str, larp_ran: bool) -> Vec<String> {
    let text = if larp_ran { play_log } else { script_log };
    let lines: Vec<String> = text
        .lines()
        .map(|l| crate::logs::strip_ansi(l).trim().to_string())
        .filter(|l| !l.is_empty() && !l.starts_with("[larp exited with code"))
        .collect();
    let error = lines.iter().rposition(|l| l.starts_with("Error:") || l.starts_with("error:"));
    let from = match error {
        Some(i) => i,
        None if larp_ran => return Vec::new(),
        None => lines.len().saturating_sub(PLAY_TAIL_LINES),
    };
    lines[from..].iter().take(PLAY_TAIL_LINES).cloned().collect()
}

/// `start` on Linux: larp's own `linux/run.sh`, which runs larp.exe inside Proton and lets it
/// write `logs/play.log`; the script's own output goes to `logs/start.log`. Both are files, not
/// pipes, so the game goes on when the launcher is closed. No PresentMon there.
#[cfg(target_os = "linux")]
pub fn start<E, F>(lang: &str, install: &Path, mode: Mode, on_end: E, on_failure: F) -> Result<Started, String>
where
    E: FnOnce(Option<i32>) + Send + 'static,
    F: FnOnce(Failure) + Send + 'static,
{
    use crate::linux;
    use std::os::unix::process::CommandExt;
    let exe = game_exe(lang, install)?;
    let launcher = crate::stores::load_launcher_options(install);
    // best effort: a menu file that cannot be written is no reason not to play
    let _ = crate::settings::repair_menu_flags(lang, install);
    let start_err = |e: std::io::Error| trf(lang, "err.play_start", &[("e", &e.to_string())]);
    let script = linux::run_script(install);
    if !script.is_file() {
        // a Windows build of larp
        return Err(trf(lang, "err.no_run_sh", &[("p", &script.display().to_string())]));
    }
    linux::make_scripts_executable(install);

    let logs = install.join("logs");
    std::fs::create_dir_all(&logs).map_err(start_err)?;
    let play_log = logs.join("play.log");
    let script_log = logs.join("start.log");
    // an old log must not give this run's exit code
    File::create(&play_log).map_err(start_err)?;
    let out = File::create(&script_log).map_err(start_err)?;
    let err = out.try_clone().map_err(start_err)?;

    // run.sh sets the folders and DLSS/FSR paths itself
    const FOLDERS: [&str; 4] = ["LARP_CACHE_DIR", "LARP_DATA_DIR", "LARP_DLSS_PATH", "LARP_FSR_PATH"];
    let mut env = build_env(install, &launcher, mode.no_mods);
    if mode.prepare {
        env.push((crate::prepare::ENV.into(), "1".into()));
    }
    env.retain(|(k, _)| !FOLDERS.contains(&k.as_str()));
    let settings = crate::stores::read_or_empty(&crate::stores::store_path(install, crate::stores::Store::Settings)).unwrap_or_default();
    env.extend(linux::chosen_settings(&settings));
    let hdr = env.iter().any(|(k, v)| k == "LARP_HDR" && v == "1") || linux::hdr_chosen(&settings);
    if hdr && !mode.prepare && linux::wayland_for_hdr() {
        env.push((linux::PROTON_WAYLAND.into(), "1".into()));
    }
    env.extend(crate::debugmode::begin(install));
    env.push(("LARP_LINUX_LOG".into(), play_log.to_string_lossy().into_owned()));
    if let Some(v) = linux::dll_overrides(&install.join("bin"), std::env::var("WINEDLLOVERRIDES").ok().as_deref()) {
        env.push(("WINEDLLOVERRIDES".into(), v));
    }
    let mut setup = false;
    if let (Some(data), Some(cache)) = (linux::data_root(), linux::cache_root()) {
        setup = linux::needs_setup(&data);
        env.push(("LARP_LINUX_DATA".into(), data.to_string_lossy().into_owned()));
        env.push(("LARP_LINUX_CACHE".into(), cache.to_string_lossy().into_owned()));
    }
    let dlss = install.join("bin").join("dlss");
    if setup && dlss.is_dir() {
        env.push(("LARP_DLSS_SOURCE_DIR".into(), dlss.to_string_lossy().into_owned()));
    }

    let mut cmd = Command::new("bash");
    for (name, _) in std::env::vars_os() {
        let n = name.to_string_lossy();
        if (n.starts_with("LARP_") && !linux::keep_env(&n)) || n == "WEBKIT_DISABLE_DMABUF_RENDERER" {
            cmd.env_remove(&name);
        }
    }
    let started_unix = unix_now();
    if mode.prepare && linux::can_hide() {
        cmd.args(["-c", linux::HIDDEN_RUN, "larp-hidden"]);
    }
    let prepare = mode.prepare;
    let mut child = cmd
        .arg(&script)
        .args(run_sh_args(&exe, launcher.intro, setup))
        .envs(env)
        .current_dir(install)
        .stdin(Stdio::null())
        .stdout(out)
        .stderr(err)
        // its own group: Ctrl+C in the terminal the launcher runs in does not end the game
        .process_group(0)
        .spawn()
        .map_err(start_err)?;
    crate::diag::note_start(install, started_unix, None);
    let pid = child.id();

    let lang = lang.to_string();
    let ended = install.to_path_buf();
    thread::spawn(move || {
        let status = child.wait();
        let read = |p: &Path| String::from_utf8_lossy(&std::fs::read(p).unwrap_or_default()).into_owned();
        let play = read(&play_log);
        let logged = logged_exit_code(&play);
        let code = match logged {
            // through, and ended by the launcher because it hung (`prepare::left`)
            _ if prepare && crate::prepare::left(&play) => Some(0),
            Some(c) if c != 0 => Some(c),
            _ => status.as_ref().ok().and_then(|s| s.code()),
        };
        crate::diag::note_end(&ended, code, unix_now());
        on_end(code);
        match status {
            Ok(_) if code == Some(0) => {}
            Ok(_) => on_failure(Failure {
                message: procs::play_failure_message(&lang, code, &failure_lines(&play, &read(&script_log), logged.is_some())),
                code,
                started_unix,
            }),
            Err(e) => on_failure(Failure { message: trf(&lang, "err.wait_game", &[("e", &e.to_string())]), code: None, started_unix }),
        }
    });
    Ok(Started { started_unix, frames: crate::presentmon::Start::Off, pid })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    fn opts() -> LauncherOptions {
        LauncherOptions {
            hdr: false,
            hdr_max_nits: "default".into(),
            hdr_paper_white: "default".into(),
            pipeline_wait: "off".into(),
            intro: false,
        }
    }

    fn get<'a>(env: &'a [(String, String)], k: &str) -> Option<&'a str> {
        env.iter().find(|(key, _)| key == k).map(|(_, v)| v.as_str())
    }

    fn temp(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("larp-launcher-launch-{}-{}", name, std::process::id()));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(&d).unwrap();
        d
    }

    #[cfg(windows)]
    #[test]
    fn env_has_paths_and_trainer() {
        let i = Path::new(r"C:\larp");
        let env = build_env(i, &opts(), false);
        assert_eq!(get(&env, "LARP_CACHE_DIR"), Some(r"C:\larp\cache"));
        assert_eq!(get(&env, "LARP_DATA_DIR"), Some(r"C:\larp\data"));
        assert_eq!(get(&env, "LARP_DLSS_PATH"), Some(r"C:\larp\bin\dlss"));
        assert_eq!(get(&env, "LARP_FSR_PATH"), Some(r"C:\larp\bin\fsr"));
        assert_eq!(get(&env, "LARP_TRAINER"), Some("1"));
    }

    #[test]
    fn env_hdr_on_with_nits() {
        let mut o = opts();
        o.hdr = true;
        let env = build_env(Path::new(r"C:\larp"), &o, false);
        assert_eq!(get(&env, "LARP_HDR"), Some("1"));
        assert_eq!(get(&env, "LARP_HDR_MAX_NITS"), None);
        assert_eq!(get(&env, "LARP_HDR_PAPER_WHITE"), None);
        o.hdr_max_nits = "1000".into();
        o.hdr_paper_white = "200".into();
        o.pipeline_wait = "5".into();
        let env = build_env(Path::new(r"C:\larp"), &o, false);
        assert_eq!(get(&env, "LARP_HDR_MAX_NITS"), Some("1000"));
        assert_eq!(get(&env, "LARP_HDR_PAPER_WHITE"), Some("200"));
        assert_eq!(get(&env, "LARP_PIPELINE_WAIT_MS"), Some("5"));
    }

    #[test]
    fn env_hdr_off_sets_nothing() {
        let mut o = opts();
        o.hdr_max_nits = "1000".into(); // ignored while hdr is off
        o.hdr_paper_white = "200".into();
        let env = build_env(Path::new(r"C:\larp"), &o, false);
        for k in ["LARP_HDR", "LARP_HDR_MAX_NITS", "LARP_HDR_PAPER_WHITE", "LARP_PIPELINE_WAIT_MS"] {
            assert_eq!(get(&env, k), None, "{k}");
        }
    }

    #[test]
    fn no_mods_is_set_only_when_asked() {
        let o = opts();
        assert_eq!(get(&build_env(Path::new(r"C:\larp"), &o, false), "LARP_NO_MODS"), None);
        assert_eq!(get(&build_env(Path::new(r"C:\larp"), &o, true), "LARP_NO_MODS"), Some("1"));
    }

    #[test]
    fn env_never_sets_controls_or_prompts() {
        let mut o = opts();
        o.hdr = true;
        o.pipeline_wait = "3".into();
        for no_mods in [false, true] {
            let env = build_env(Path::new(r"C:\larp"), &o, no_mods);
            for k in ["LARP_PROMPTS", "LARP_DS_TRIGGERS", "LARP_FRAME_RATE", "LARP_PRELOAD_THREADS", "LARP_CONSOLE"] {
                assert_eq!(get(&env, k), None, "{k}");
            }
            assert!(env.iter().all(|(k, _)| k.starts_with("LARP_")));
        }
    }

    #[test]
    fn args_skip_intro_default() {
        let a = build_args(Path::new(r"D:\g\game_scarlett_master.exe"), false);
        assert_eq!(a, ["run", r"D:\g\game_scarlett_master.exe", "--execute", "--", "-skipToIIS"]);
        assert!(!a.iter().any(|x| x.starts_with("--console") || x.starts_with("--stream-budget")));
    }

    #[test]
    fn args_intro_on() {
        let a = build_args(Path::new(r"D:\g\game_scarlett_master.exe"), true);
        assert_eq!(a, ["run", r"D:\g\game_scarlett_master.exe", "--execute", "--"]);
    }

    #[test]
    fn game_exe_missing_file_errors() {
        let d = temp("gx-missing");
        let e = game_exe("en", &d).unwrap_err();
        assert!(e.contains("game folder"), "{e}");
        fs::write(d.join("game-dir.txt"), "").unwrap();
        assert!(game_exe("en", &d).is_err());
        fs::write(d.join("game-dir.txt"), d.join("nope").to_string_lossy().as_bytes()).unwrap();
        let e = game_exe("de", &d).unwrap_err();
        assert!(e.contains("game_scarlett_master.exe") && e.contains("nope"), "{e}");
        let _ = fs::remove_dir_all(&d);
    }

    #[test]
    fn game_exe_bom_and_quotes() {
        let d = temp("gx-ok");
        let game = d.join("game");
        fs::create_dir_all(&game).unwrap();
        fs::write(game.join("game_scarlett_master.exe"), b"x").unwrap();
        let want = game.join("game_scarlett_master.exe");
        for text in [
            format!("{}", game.display()),
            format!("\u{feff}\"{}\"\r\nsecond line\r\n", game.display()),
            format!("  \"{}\"  ", game.display()),
        ] {
            fs::write(d.join("game-dir.txt"), text).unwrap();
            assert_eq!(game_exe("en", &d).unwrap(), want);
        }
        let _ = fs::remove_dir_all(&d);
    }

    /// A larp folder whose bin\larp.exe is a copy of powershell.exe (it tries to run a command called `run`: a message on stderr, exit code 1)
    /// and whose game folder holds a dummy game exe.
    fn fake_install(name: &str) -> PathBuf {
        let d = temp(name);
        fs::create_dir_all(d.join("bin")).unwrap();
        fs::copy(r"C:\Windows\System32\WindowsPowerShell\v1.0\powershell.exe", d.join("bin").join("larp.exe")).unwrap();
        let game = d.join("game");
        fs::create_dir_all(&game).unwrap();
        fs::write(game.join("game_scarlett_master.exe"), b"x").unwrap();
        fs::write(d.join("game-dir.txt"), game.to_string_lossy().as_bytes()).unwrap();
        d
    }

    #[cfg(windows)]
    #[test]
    fn start_reports_stderr_failure_and_logs_it() {
        let d = fake_install("start-fail");
        let (tx, rx) = std::sync::mpsc::channel();
        let before = unix_now();
        let (end_tx, end_rx) = std::sync::mpsc::channel();
        let started = start("en", &d, Mode::default(), move |code| end_tx.send(code).unwrap(), move |f| tx.send(f).unwrap()).unwrap();
        assert_eq!(started.frames, crate::presentmon::Start::Off);
        let f = rx.recv_timeout(std::time::Duration::from_secs(30)).unwrap();
        // the end callback came first, also on a failed run
        assert_eq!(end_rx.try_recv().expect("on_end before on_failure"), Some(1));
        // the run is noted with its end and exit code
        let run = crate::diag::load_last_run(&d).expect("run record");
        assert_eq!(run.started_unix, started.started_unix);
        assert_eq!(run.exit_code, Some(1));
        assert!(run.ended_unix.is_some_and(|e| e >= run.started_unix));
        assert_eq!(run.frametimes, None);
        // the exit code and the start time come along for the crash help
        assert_eq!(f.code, Some(1));
        assert!(f.started_unix >= before && f.started_unix <= unix_now());
        let msg = f.message;
        // the error text came on stderr: it is the message, and the log has it too
        println!("{msg}");
        assert!(msg.starts_with("Start failed: "), "{msg}");
        assert!(msg.lines().count() <= PLAY_TAIL_LINES);
        let log = fs::read_to_string(d.join("logs").join("play.log")).unwrap();
        assert!(log.contains("run"), "{log}");
        let first = msg.trim_start_matches("Start failed: ").lines().next().unwrap();
        assert!(log.contains(first), "{log}");
        // started in the larp folder with the cache and data folders made
        assert!(d.join("cache").is_dir() && d.join("data").is_dir());
        let _ = fs::remove_dir_all(&d);
    }

    #[cfg(windows)]
    #[test]
    fn start_without_game_does_not_spawn() {
        let d = fake_install("start-nogame");
        fs::write(d.join("game-dir.txt"), d.join("nope").to_string_lossy().as_bytes()).unwrap();
        let r = start(
            "de",
            &d,
            Mode::default(),
            |_| panic!("no end callback without a spawn"),
            |_| panic!("no failure callback without a spawn"),
        );
        let e = r.unwrap_err();
        assert!(e.contains("game_scarlett_master.exe"), "{e}");
        assert!(!d.join("logs").exists(), "nothing created before the check");
        let _ = fs::remove_dir_all(&d);
    }

    /// A larp folder whose run.sh is `script`; the data and cache folders are never made by it.
    #[cfg(target_os = "linux")]
    fn linux_install(name: &str, script: &str) -> PathBuf {
        let d = temp(name);
        let game = d.join("the game");
        for p in [d.join("linux"), d.join("bin"), game.clone()] {
            fs::create_dir_all(p).unwrap();
        }
        fs::write(game.join(GAME_EXE), b"").unwrap();
        fs::write(d.join("game-dir.txt"), game.to_string_lossy().as_bytes()).unwrap();
        fs::write(d.join("linux").join("run.sh"), script).unwrap();
        d
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn linux_start_runs_run_sh_with_the_game_and_larps_arguments() {
        let d = linux_install(
            "lin-ok",
            "printf '%s\\n' \"$@\" \"log=$LARP_LINUX_LOG\" \"trainer=$LARP_TRAINER\" \"data=${LARP_DATA_DIR:-none}\"\necho '[larp exited with code 0]' > \"$LARP_LINUX_LOG\"\n",
        );
        let (tx, rx) = std::sync::mpsc::channel();
        start("en", &d, Mode::default(), move |c| tx.send(c).unwrap(), |f| panic!("{f:?}")).unwrap();
        assert_eq!(rx.recv_timeout(std::time::Duration::from_secs(30)).unwrap(), Some(0));
        let out = fs::read_to_string(d.join("logs").join("start.log")).unwrap();
        let exe = d.join("the game").join(GAME_EXE);
        assert!(out.contains(&format!("{}\n--\n--\n-skipToIIS\n", exe.display())), "{out}");
        assert!(out.contains(&format!("log={}\n", d.join("logs").join("play.log").display())), "{out}");
        assert!(out.contains("trainer=1\ndata=none\n"), "{out}");
        // nothing that makes run.sh refuse the folder
        assert!(!d.join("data").exists() && !d.join("cache").exists());
        let _ = fs::remove_dir_all(&d);
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn linux_start_reports_failures() {
        let run = |name: &str, script: &str| {
            let d = linux_install(name, script);
            let (tx, rx) = std::sync::mpsc::channel();
            start("en", &d, Mode::default(), |_| {}, move |f| tx.send(f).unwrap()).unwrap();
            let f = rx.recv_timeout(std::time::Duration::from_secs(30)).unwrap();
            let _ = fs::remove_dir_all(&d);
            f
        };
        // run.sh stops before larp: its message
        let f = run("lin-umu", "echo 'error: umu-run is required' >&2\nexit 1\n");
        assert_eq!((f.code, f.message.as_str()), (Some(1), "Start failed: error: umu-run is required"));
        // the game crashed: the whole code, though the script can only pass on eight bits
        let f = run("lin-crash", "echo '[larp exited with code -1073741819]' > \"$LARP_LINUX_LOG\"\nexit 5\n");
        assert_eq!(f.code, Some(0xC0000005u32 as i32));
        assert!(!f.message.starts_with("Start failed"), "{}", f.message);
        // larp's own error at the end of its log
        let f = run("lin-err", "printf 'INFO x\\nError: no GPU\\n[larp exited with code 1]\\n' > \"$LARP_LINUX_LOG\"\nexit 1\n");
        assert_eq!(f.message, "Start failed: Error: no GPU");
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn linux_start_needs_run_sh() {
        let d = linux_install("lin-none", "");
        fs::remove_file(d.join("linux").join("run.sh")).unwrap();
        let e = start("en", &d, Mode::default(), |_| {}, |_| {}).unwrap_err();
        assert!(e.contains("run.sh"), "{e}");
        let _ = fs::remove_dir_all(&d);
    }
}
