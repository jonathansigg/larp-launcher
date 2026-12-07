use crate::i18n::{tr, trf};
use std::io::{self, BufRead, BufReader, Read};
use std::path::Path;
use std::process::{Command, Stdio};
use std::sync::Arc;
use std::thread;

#[cfg(windows)]
use std::os::windows::process::CommandExt;

/// CREATE_NO_WINDOW
#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

/// A command whose child gets no console window.
fn command(program: &str) -> Command {
    #[allow(unused_mut)]
    let mut cmd = Command::new(program);
    #[cfg(windows)]
    cmd.creation_flags(CREATE_NO_WINDOW);
    cmd
}

/// Image names that count as "larp runs" (the update script checks both).
const LARP_IMAGES: [&str; 2] = ["larp.exe", "larp-probe.exe"];

/// Parses `tasklist /FI "IMAGENAME eq larp*" /NH` output: true if a line's image name is
/// `larp.exe` or `larp-probe.exe`. "INFO: No tasks are running ..." (or its localized
/// variant) yields false.
pub fn tasklist_has(out: &str) -> bool {
    out.lines().any(|l| {
        l.split_whitespace()
            .next()
            .is_some_and(|name| LARP_IMAGES.iter().any(|i| name.eq_ignore_ascii_case(i)))
    })
}

/// Whether larp runs, for the UI's poll: a failed tasklist counts as not running.
pub fn larp_running() -> bool {
    running_of(tasklist(), false)
}

/// Whether larp runs, for the write guards (migration, save): a failed tasklist counts as
/// running, so nothing is written when it cannot be checked.
pub fn larp_running_strict() -> bool {
    running_of(tasklist(), true)
}

fn tasklist() -> io::Result<std::process::Output> {
    command("tasklist")
        .args(["/FI", "IMAGENAME eq larp*", "/NH"])
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output()
}

/// tasklist's result read: larp listed, or `on_error` when tasklist failed to run or exited
/// non-zero.
fn running_of(out: io::Result<std::process::Output>, on_error: bool) -> bool {
    match out {
        Ok(o) if o.status.success() => tasklist_has(&String::from_utf8_lossy(&o.stdout)),
        _ => on_error,
    }
}

/// Lines of `git log HEAD..origin/main` output; empty lines dropped.
fn parse_log(out: &str) -> Vec<String> {
    out.lines()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .map(String::from)
        .collect()
}

/// Fetches origin in `src` and lists the commits (`<hash> <subject>`) not yet in HEAD.
/// Err carries a short message in `lang` (git missing, no network, ...).
pub fn check_updates(lang: &str, src: &str) -> Result<Vec<String>, String> {
    let fetch = command("git")
        .args(["-C", src, "fetch", "--quiet", "origin"])
        .env("GIT_TERMINAL_PROMPT", "0")
        .stdin(Stdio::null())
        .output()
        .map_err(|e| {
            if e.kind() == io::ErrorKind::NotFound {
                tr(lang, "err.git_missing").to_string()
            } else {
                trf(lang, "err.git_start", &[("e", &e.to_string())])
            }
        })?;
    if !fetch.status.success() {
        return Err(tr(lang, "err.fetch_failed").into());
    }
    let log = command("git")
        .args(["-C", src, "log", "--format=%h %s", "HEAD..origin/main"])
        .env("GIT_TERMINAL_PROMPT", "0")
        .stdin(Stdio::null())
        .output()
        .map_err(|e| trf(lang, "err.git_start", &[("e", &e.to_string())]))?;
    if !log.status.success() {
        return Err(tr(lang, "err.log_failed").into());
    }
    Ok(parse_log(&String::from_utf8_lossy(&log.stdout)))
}

/// First line of `<larp_dir>/BUILD-LOCAL.txt` after the "Gebaut aus git: " prefix, else "Release".
pub fn current_build(larp_dir: &Path) -> String {
    let Ok(bytes) = std::fs::read(larp_dir.join("BUILD-LOCAL.txt")) else {
        return "Release".into();
    };
    let text = String::from_utf8_lossy(&bytes);
    let first = text.trim_start_matches('\u{feff}').lines().next().unwrap_or("").trim();
    let build = first.strip_prefix("Gebaut aus git: ").unwrap_or(first).trim();
    if build.is_empty() {
        "Release".into()
    } else {
        build.to_string()
    }
}

/// powershell running `bin/<script>` with larp_dir as the working directory.
fn powershell_script(larp_dir: &Path, script: &str) -> Command {
    let mut cmd = command("powershell");
    cmd.args(["-NoProfile", "-ExecutionPolicy", "Bypass", "-File"])
        .arg(larp_dir.join("bin").join(script))
        .current_dir(larp_dir)
        .stdin(Stdio::null());
    cmd
}

/// Most stderr lines of launch.ps1 kept for a failure message.
pub const PLAY_TAIL_LINES: usize = 20;

/// Starts `bin/launch.ps1` (with `-SeriesS` for series S) without waiting for it. A thread
/// waits for the script (which lasts the whole game session) and, on a non-zero exit, calls
/// `on_failure` with `play_failure_message`'s text in `lang`.
pub fn launch<F>(lang: &str, larp_dir: &Path, series_s: bool, on_failure: F) -> io::Result<()>
where
    F: FnOnce(String) + Send + 'static,
{
    let mut cmd = powershell_script(larp_dir, "launch.ps1");
    if series_s {
        cmd.arg("-SeriesS");
    }
    let mut child = cmd.stdout(Stdio::null()).stderr(Stdio::piped()).spawn()?;
    let stderr = child.stderr.take();
    let lang = lang.to_string();
    thread::spawn(move || {
        let tail = stderr.map(|e| tail_lines(e, PLAY_TAIL_LINES)).unwrap_or_default();
        match child.wait() {
            Ok(status) if status.success() => {}
            Ok(status) => on_failure(play_failure_message(&lang, status.code(), &tail)),
            Err(e) => on_failure(trf(&lang, "err.wait_game", &[("e", &e.to_string())])),
        }
    });
    Ok(())
}

/// The last `cap` non-empty lines of `reader` (lossy decoded, CR/LF trimmed).
pub fn tail_lines<R: Read>(reader: R, cap: usize) -> Vec<String> {
    let lines = std::sync::Mutex::new(std::collections::VecDeque::with_capacity(cap));
    pump_lines(reader, &|line| {
        let mut l = lines.lock().unwrap();
        if l.len() == cap {
            l.pop_front();
        }
        l.push_back(line);
    });
    lines.into_inner().unwrap().into()
}

/// Text in `lang` for a non-zero exit of launch.ps1: with stderr lines the script failed before
/// the game ran (it throws, e.g. no game-dir.txt); without, the game itself ended with that
/// code (launch.ps1 sends the game's own stderr to logs\play.log).
pub fn play_failure_message(lang: &str, code: Option<i32>, stderr_tail: &[String]) -> String {
    if !stderr_tail.is_empty() {
        trf(lang, "err.start_failed", &[("e", &stderr_tail.join("\n"))])
    } else {
        match code {
            Some(c) => trf(lang, "err.game_exit_code", &[("code", &c.to_string())]),
            None => tr(lang, "err.game_aborted").into(),
        }
    }
}

/// Sends every non-empty line of `reader` (lossy decoded, trailing CR/LF trimmed) to `on_line`.
fn pump_lines<R: Read>(reader: R, on_line: &(dyn Fn(String) + Send + Sync)) {
    let mut reader = BufReader::new(reader);
    let mut buf = Vec::new();
    loop {
        buf.clear();
        match reader.read_until(b'\n', &mut buf) {
            Ok(0) | Err(_) => break,
            Ok(_) => {
                let line = String::from_utf8_lossy(&buf);
                let line = line.trim_end_matches(['\r', '\n']);
                if !line.trim().is_empty() {
                    on_line(line.to_string());
                }
            }
        }
    }
}

/// Runs `bin/update-from-git.ps1`, calling `on_line` for every non-empty stdout/stderr line
/// (from two reader threads, hence `Fn + Send + Sync + 'static`; a Tauri `AppHandle` that emits
/// events can be moved straight into the closure). Blocks until the script exits, so call it
/// from `spawn_blocking`. Err (in `lang`) if it cannot start or exits with a non-zero code.
pub fn run_update<F>(lang: &str, larp_dir: &Path, on_line: F) -> Result<(), String>
where
    F: Fn(String) + Send + Sync + 'static,
{
    let mut child = powershell_script(larp_dir, "update-from-git.ps1")
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| trf(lang, "err.powershell_start", &[("e", &e.to_string())]))?;
    let on_line = Arc::new(on_line);
    let mut readers = Vec::new();
    if let Some(out) = child.stdout.take() {
        let cb = Arc::clone(&on_line);
        readers.push(thread::spawn(move || pump_lines(out, &*cb)));
    }
    if let Some(err) = child.stderr.take() {
        let cb = Arc::clone(&on_line);
        readers.push(thread::spawn(move || pump_lines(err, &*cb)));
    }
    let status = child
        .wait()
        .map_err(|e| trf(lang, "err.wait_update", &[("e", &e.to_string())]))?;
    for r in readers {
        let _ = r.join();
    }
    if status.success() {
        Ok(())
    } else {
        match status.code() {
            Some(code) => Err(trf(lang, "err.update_exit_code", &[("code", &code.to_string())])),
            None => Err(tr(lang, "err.update_aborted").into()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::path::PathBuf;

    #[test]
    fn running_of_strict_treats_failure_as_running() {
        use std::os::windows::process::ExitStatusExt;
        use std::process::{ExitStatus, Output};
        let out = |code: u32, stdout: &str| -> io::Result<Output> {
            Ok(Output { status: ExitStatus::from_raw(code), stdout: stdout.into(), stderr: Vec::new() })
        };
        let failed = || -> io::Result<Output> { Err(io::Error::other("no tasklist")) };
        let none = "INFO: No tasks are running which match the specified criteria.\r\n";
        let one = "larp.exe                     33536 Console                    1    512.000 K\r\n";
        // the poll: a failure counts as not running
        assert!(!running_of(failed(), false));
        assert!(!running_of(out(1, ""), false));
        // the write guards: a failure counts as running
        assert!(running_of(failed(), true));
        assert!(running_of(out(1, ""), true));
        for strict in [false, true] {
            assert!(!running_of(out(0, none), strict));
            assert!(running_of(out(0, one), strict));
        }
    }

    fn temp_dir(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("larp-launcher-test-{}-{}", name, std::process::id()));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn tasklist_no_tasks_is_false() {
        assert!(!tasklist_has("INFO: No tasks are running which match the specified criteria.\r\n"));
        assert!(!tasklist_has(""));
    }

    #[test]
    fn tasklist_larp_line_is_true() {
        let out = "larp.exe                     12345 Console                    1    210.000 K\r\n";
        assert!(tasklist_has(out));
        assert!(tasklist_has("\r\nLARP.EXE 1 Console 1 1 K\r\n"));
    }

    #[test]
    fn tasklist_probe_line_is_true() {
        assert!(tasklist_has("larp-probe.exe               4242 Console    1     10.000 K\r\n"));
        assert!(tasklist_has("LARP-PROBE.EXE 1 Console 1 1 K\r\n"));
        assert!(!tasklist_has("larp-probe.exe.bak 1 Console 1 1 K\r\n"));
    }

    #[test]
    fn tail_keeps_last_lines() {
        let input: String = (1..=30).map(|i| format!("line {i}\r\n\r\n")).collect();
        let t = tail_lines(input.as_bytes(), 20);
        assert_eq!(t.len(), 20);
        assert_eq!(t.first().unwrap(), "line 11");
        assert_eq!(t.last().unwrap(), "line 30");
        assert!(tail_lines(&b""[..], 20).is_empty());
    }

    #[cfg(windows)]
    #[test]
    fn launch_reports_script_failure() {
        let d = temp_dir("launch-fail");
        fs::create_dir_all(d.join("bin")).unwrap();
        fs::write(
            d.join("bin").join("launch.ps1"),
            "$ErrorActionPreference = 'Stop'\r\nthrow 'no game-dir.txt: run configure.cmd first'\r\n",
        )
        .unwrap();
        let (tx, rx) = std::sync::mpsc::channel();
        launch("de", &d, false, move |msg| tx.send(msg).unwrap()).unwrap();
        let msg = rx.recv_timeout(std::time::Duration::from_secs(30)).unwrap();
        println!("{msg}");
        assert!(msg.starts_with("Start fehlgeschlagen: "), "{msg}");
        assert!(msg.contains("no game-dir.txt"), "{msg}");
        assert!(msg.lines().count() <= PLAY_TAIL_LINES);
        let _ = fs::remove_dir_all(&d);
    }

    #[cfg(windows)]
    #[test]
    fn launch_reports_game_exit_code() {
        let d = temp_dir("launch-code");
        fs::create_dir_all(d.join("bin")).unwrap();
        fs::write(d.join("bin").join("launch.ps1"), "Write-Host 'game'\r\nexit 3\r\n").unwrap();
        let (tx, rx) = std::sync::mpsc::channel();
        launch("de", &d, true, move |msg| tx.send(msg).unwrap()).unwrap();
        let msg = rx.recv_timeout(std::time::Duration::from_secs(30)).unwrap();
        assert_eq!(msg, "Spiel beendet mit Code 3");
        let _ = fs::remove_dir_all(&d);
    }

    #[test]
    fn play_failure_wording() {
        let lines = vec!["no game-dir.txt: run configure.cmd first".to_string(), "At line:1".to_string()];
        assert_eq!(
            play_failure_message("de", Some(1), &lines),
            "Start fehlgeschlagen: no game-dir.txt: run configure.cmd first\nAt line:1"
        );
        assert_eq!(play_failure_message("de", Some(3), &[]), "Spiel beendet mit Code 3");
        assert_eq!(play_failure_message("de", None, &[]), "Spiel beendet (abgebrochen)");
        assert_eq!(play_failure_message("en", Some(3), &[]), "Game exited with code 3");
        assert_eq!(
            play_failure_message("es", Some(1), &lines[..1]),
            "Error al iniciar: no game-dir.txt: run configure.cmd first"
        );
    }

    #[test]
    fn tasklist_other_process_is_false() {
        assert!(!tasklist_has("notlarp.exe 1 Console 1 1 K\r\n"));
    }

    #[test]
    fn parse_log_drops_empty_lines() {
        assert_eq!(
            parse_log("abc123 fix a\r\n\r\ndef456 add b\n"),
            vec!["abc123 fix a".to_string(), "def456 add b".to_string()]
        );
        assert!(parse_log("").is_empty());
    }

    #[test]
    fn current_build_reads_prefix_line() {
        let d = temp_dir("build-present");
        fs::write(
            d.join("BUILD-LOCAL.txt"),
            "Gebaut aus git: abc1234 fix stuff\r\nAm: 2026-12-07 10:00\r\n",
        )
        .unwrap();
        assert_eq!(current_build(&d), "abc1234 fix stuff");
        let _ = fs::remove_dir_all(&d);
    }

    #[test]
    fn current_build_without_prefix_uses_first_line() {
        let d = temp_dir("build-noprefix");
        fs::write(d.join("BUILD-LOCAL.txt"), "something else\nmore\n").unwrap();
        assert_eq!(current_build(&d), "something else");
        let _ = fs::remove_dir_all(&d);
    }

    #[test]
    fn current_build_absent_is_release() {
        let d = temp_dir("build-absent");
        assert_eq!(current_build(&d), "Release");
        let _ = fs::remove_dir_all(&d);
    }
}
