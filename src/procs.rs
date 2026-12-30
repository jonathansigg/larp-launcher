use crate::i18n::{tr, trf};
use crate::stuck::{Presence, Stop};
use std::io::{self, BufRead, BufReader, Read};
use std::process::Command;
use std::process::Stdio;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{mpsc, Mutex};
use std::time::{Duration, Instant};

#[cfg(windows)]
use std::os::windows::process::CommandExt;

/// CREATE_NO_WINDOW
#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

/// A command whose child gets no console window.
pub(crate) fn command(program: &str) -> Command {
    #[allow(unused_mut)]
    let mut cmd = Command::new(program);
    #[cfg(windows)]
    cmd.creation_flags(CREATE_NO_WINDOW);
    cmd
}

/// Kills `child` and everything it started (on Linux it leads a process group of its own).
pub(crate) fn kill_descendants(child: &std::process::Child) {
    #[cfg(not(windows))]
    crate::linux::kill_group(child.id());
    #[cfg(windows)]
    let _ = command("taskkill")
        .args(["/PID", &child.id().to_string(), "/T", "/F"])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status();
}

/// Marks a line of a tool's own output (git, cargo) among the launcher's job lines. Both go
/// through the same `on_line` callbacks; `emit_line` (main.rs) splits the mark off and sends
/// `job-line` as `{ text, raw }`, so the UI shows raw lines dimmed and as the program wrote them.
const RAW_MARK: char = '\u{1}';

/// `line` marked as raw tool output.
pub fn raw_line(line: &str) -> String {
    format!("{RAW_MARK}{line}")
}

/// (is raw tool output, text without the mark).
pub fn split_raw(line: &str) -> (bool, &str) {
    match line.strip_prefix(RAW_MARK) {
        Some(rest) => (true, rest),
        None => (false, line),
    }
}

/// Image names that count as "larp runs" (the update script checks both).
const LARP_IMAGES: [&str; 2] = ["larp.exe", "larp-probe.exe"];

/// Parses `tasklist /FI "IMAGENAME eq larp*" /NH` output: true if a line's image name is
/// `larp.exe` or `larp-probe.exe`. "INFO: No tasks are running ..." (or its localized
/// variant) yields false.
pub fn tasklist_has(out: &str) -> bool {
    out.lines().any(|l| l.split_whitespace().next().is_some_and(|name| LARP_IMAGES.iter().any(|i| name.eq_ignore_ascii_case(i))))
}

/// The pids of the `tasklist_has` lines; 0 where none can be read.
#[cfg_attr(not(windows), allow(dead_code))]
fn tasklist_pids(out: &str) -> Vec<u32> {
    out.lines().filter(|l| tasklist_has(l)).map(|l| l.split_whitespace().nth(1).and_then(|p| p.parse().ok()).unwrap_or(0)).collect()
}

/// What the last check of larp's processes found, for `running_text`.
static LAST: Mutex<Presence> = Mutex::new(Presence::None);

/// Whether larp runs, for the UI's poll: a failed tasklist counts as not running. A stuck one
/// (`larp_stuck`) counts as running, as its files may still be in use.
pub fn larp_running() -> bool {
    check(false) != Presence::None
}

/// Whether larp runs, for the write guards (migration, save): a failed tasklist counts as
/// running, so nothing is written when it cannot be checked. True for a stuck one, too.
pub fn larp_running_strict() -> bool {
    check(true) != Presence::None
}

/// Whether the last check found only larp processes that ended but do not go away, so that
/// Windows must be restarted (`stuck`). Never on Linux.
pub fn larp_stuck() -> bool {
    *LAST.lock().unwrap_or_else(|e| e.into_inner()) == Presence::Stuck
}

/// Why nothing may be written after a running check said yes: larp runs, or it is stuck.
pub fn running_text(lang: &str) -> &'static str {
    tr(lang, if larp_stuck() { "err.larp_stuck" } else { "err.running" })
}

fn check(on_error: bool) -> Presence {
    // A run of the comparison tool has a made-up PC: the stand-ins for larp that other tests
    // start meanwhile are not its larp.
    #[cfg(test)]
    if crate::compare::stopped_clock().is_some() {
        return Presence::None;
    }
    #[cfg(target_os = "linux")]
    let found = running_or_none(crate::linux::larp_running(&LARP_IMAGES).unwrap_or(on_error));
    #[cfg(not(target_os = "linux"))]
    let found = presence_of(tasklist(), on_error);
    *LAST.lock().unwrap_or_else(|e| e.into_inner()) = found;
    found
}

fn running_or_none(running: bool) -> Presence {
    if running {
        Presence::Running
    } else {
        Presence::None
    }
}

#[cfg(windows)]
static TRACKER: Mutex<crate::stuck::Tracker> = Mutex::new(crate::stuck::Tracker::new());

#[cfg(windows)]
fn tracker() -> std::sync::MutexGuard<'static, crate::stuck::Tracker> {
    TRACKER.lock().unwrap_or_else(|e| e.into_inner())
}

/// Seconds since the first call.
#[cfg(windows)]
fn clock_s() -> u64 {
    static START: std::sync::OnceLock<std::time::Instant> = std::sync::OnceLock::new();
    START.get_or_init(std::time::Instant::now).elapsed().as_secs()
}

#[cfg(windows)]
fn presence_of(out: io::Result<std::process::Output>, on_error: bool) -> Presence {
    let Some(text) = tasklist_text(out) else { return running_or_none(on_error) };
    let seen: Vec<_> = tasklist_pids(&text)
        .into_iter()
        .map(|pid| if pid == 0 { crate::stuck::Seen { id: (0, 0), ending: false } } else { crate::stuck::win::look(pid) })
        .collect();
    tracker().look(clock_s(), &seen)
}

/// Whether the process `pid`, which `launch::start` started, has ended but does not go away.
pub fn is_stuck(pid: u32) -> bool {
    #[cfg(windows)]
    {
        // tasklist decides; it is asked only when there is something to it
        let ending = crate::stuck::win::look(pid).ending || tracker().is_ending_pid(pid);
        ending && {
            check(true);
            tracker().is_stuck_pid(pid)
        }
    }
    #[cfg(not(windows))]
    {
        let _ = pid;
        false
    }
}

/// Ends the larp that `launch::start` started as `pid`. On Windows it waits some seconds for the
/// process to go; `Stop::Pending` and `Stop::Refused` say that it is still there.
#[must_use]
pub fn stop_larp(pid: u32) -> Stop {
    #[cfg(target_os = "linux")]
    {
        if !crate::linux::kill_larp(pid, &LARP_IMAGES) {
            crate::linux::kill_group(pid);
        }
        Stop::Done
    }
    #[cfg(not(target_os = "linux"))]
    {
        let taskkill = || {
            // its exit code says too little; `win::stop` looks at the process itself
            let _ = command("taskkill")
                .args(["/PID", &pid.to_string(), "/T", "/F"])
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .status();
        };
        let listed = || tasklist_text(tasklist()).is_none_or(|t| tasklist_pids(&t).contains(&pid));
        crate::stuck::win::stop(pid, taskkill, listed, |id| tracker().killed(clock_s(), id))
    }
}

#[cfg(windows)]
fn tasklist() -> io::Result<std::process::Output> {
    command("tasklist").args(["/FI", "IMAGENAME eq larp*", "/NH"]).stdin(Stdio::null()).stderr(Stdio::null()).output()
}

/// tasklist's output; None when it failed to run or exited non-zero.
#[cfg_attr(not(windows), allow(dead_code))]
fn tasklist_text(out: io::Result<std::process::Output>) -> Option<String> {
    out.ok().filter(|o| o.status.success()).map(|o| String::from_utf8_lossy(&o.stdout).into_owned())
}

/// Most stderr lines of larp kept for a failure message.
pub const PLAY_TAIL_LINES: usize = 20;

/// Reads `reader` to its end, handing every non-empty line (lossy decoded, CR/LF trimmed) to
/// `sink`, and returns the last `cap` of them (none for a `cap` of 0).
pub fn tail_lines<R: Read>(reader: R, cap: usize, sink: &(dyn Fn(&str) + Send + Sync)) -> Vec<String> {
    let lines = std::sync::Mutex::new(std::collections::VecDeque::with_capacity(cap));
    pump_lines(reader, &|line| {
        sink(&line);
        if cap == 0 {
            return;
        }
        let mut l = lines.lock().unwrap();
        if l.len() == cap {
            l.pop_front();
        }
        l.push_back(line);
    });
    lines.into_inner().unwrap().into()
}

/// Text in `lang` for a non-zero exit of larp: with stderr lines larp failed (they are the
/// message); without, the game ended with that code.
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

/// How a streamed child process ended, when not with success.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum RunEnd {
    Spawn(String),
    Code(Option<i32>),
    Cancelled,
}

/// Kills `child` and its descendants (cargo leaves rustc running otherwise).
fn kill_tree(child: &mut std::process::Child) {
    kill_descendants(child);
    let _ = child.kill();
    let _ = child.wait();
}

/// Runs `cmd`, passing its stdout and stderr lines to `on_line` on this thread, until it exits
/// or `cancel` is set. The readers are detached threads, so a grandchild that keeps a pipe
/// open cannot hold this up for more than a moment after the exit.
pub(crate) fn run_streamed(mut cmd: Command, on_line: &dyn Fn(&str), cancel: &AtomicBool) -> Result<(), RunEnd> {
    // a group of its own, so `kill_tree` reaches its children
    #[cfg(not(windows))]
    std::os::unix::process::CommandExt::process_group(&mut cmd, 0);
    let mut child =
        cmd.stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().map_err(|e| RunEnd::Spawn(e.to_string()))?;
    let (tx, rx) = mpsc::channel::<String>();
    let pipes: Vec<Box<dyn Read + Send>> = [
        child.stdout.take().map(|p| Box::new(p) as Box<dyn Read + Send>),
        child.stderr.take().map(|p| Box::new(p) as Box<dyn Read + Send>),
    ]
    .into_iter()
    .flatten()
    .collect();
    for pipe in pipes {
        let tx = tx.clone();
        std::thread::spawn(move || {
            tail_lines(pipe, 0, &move |l: &str| {
                let _ = tx.send(l.to_string());
            });
        });
    }
    drop(tx);
    let mut exited: Option<(std::process::ExitStatus, Instant)> = None;
    loop {
        match rx.recv_timeout(Duration::from_millis(50)) {
            Ok(line) => on_line(&line),
            Err(mpsc::RecvTimeoutError::Disconnected) => {
                if exited.is_some() {
                    break;
                }
                std::thread::sleep(Duration::from_millis(50));
            }
            Err(mpsc::RecvTimeoutError::Timeout) => {}
        }
        match exited {
            None => {
                if cancel.load(Ordering::SeqCst) {
                    kill_tree(&mut child);
                    return Err(RunEnd::Cancelled);
                }
                match child.try_wait() {
                    Ok(Some(st)) => exited = Some((st, Instant::now())),
                    Ok(None) => {}
                    Err(e) => {
                        kill_tree(&mut child);
                        return Err(RunEnd::Spawn(e.to_string()));
                    }
                }
            }
            Some((_, at)) if at.elapsed() > Duration::from_secs(2) => break,
            Some(_) => {}
        }
    }
    let (status, _) = exited.expect("loop ends only after the exit");
    if status.success() {
        Ok(())
    } else {
        Err(RunEnd::Code(status.code()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn raw_lines_are_marked_and_split() {
        assert_eq!(split_raw(&raw_line("Compiling larp")), (true, "Compiling larp"));
        assert_eq!(split_raw("Baue main …"), (false, "Baue main …"));
        assert_eq!(split_raw(&raw_line("")), (true, ""));
    }

    #[test]
    fn a_failed_tasklist_is_no_answer() {
        #[cfg(unix)]
        use std::os::unix::process::ExitStatusExt;
        #[cfg(windows)]
        use std::os::windows::process::ExitStatusExt;
        use std::process::{ExitStatus, Output};
        let out = |code: u8, stdout: &str| -> io::Result<Output> {
            // a wait status on Unix: the exit code is its second byte
            #[cfg(unix)]
            let status = ExitStatus::from_raw(i32::from(code) << 8);
            #[cfg(windows)]
            let status = ExitStatus::from_raw(u32::from(code));
            Ok(Output { status, stdout: stdout.into(), stderr: Vec::new() })
        };
        let failed = || -> io::Result<Output> { Err(io::Error::other("no tasklist")) };
        let none = "INFO: No tasks are running which match the specified criteria.\r\n";
        let one = "larp.exe                     33536 Console                    1    512.000 K\r\n";
        assert_eq!(tasklist_text(failed()), None);
        assert_eq!(tasklist_text(out(1, "")), None);
        assert!(tasklist_pids(&tasklist_text(out(0, none)).unwrap()).is_empty());
        assert_eq!(tasklist_pids(&tasklist_text(out(0, one)).unwrap()), [33536]);
        // the poll takes a failure as not running, the write guards as running
        #[cfg(windows)]
        for (strict, found) in [(false, Presence::None), (true, Presence::Running)] {
            assert_eq!(presence_of(failed(), strict), found);
            assert_eq!(presence_of(out(1, ""), strict), found);
        }
    }

    #[test]
    fn tasklist_pids_of_larp_lines_only() {
        let out = "\r\nlarp.exe      12345 Console   1   210.000 K\r\nLARP-PROBE.EXE 7 Console 1 1 K\r\nnotlarp.exe 9 Console 1 1 K\r\nlarp.exe ? x\r\n";
        assert_eq!(tasklist_pids(out), [12345, 7, 0]);
        assert!(tasklist_pids("").is_empty());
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
        let t = tail_lines(input.as_bytes(), 20, &|_| {});
        assert_eq!(t.len(), 20);
        assert_eq!(t.first().unwrap(), "line 11");
        assert_eq!(t.last().unwrap(), "line 30");
        assert!(tail_lines(&b""[..], 20, &|_| {}).is_empty());
        // cap 0 keeps nothing, the sink still sees every line
        let seen = std::sync::Mutex::new(Vec::new());
        let none = tail_lines(
            &b"a

b
"[..],
            0,
            &|l| seen.lock().unwrap().push(l.to_string()),
        );
        assert!(none.is_empty());
        assert_eq!(*seen.lock().unwrap(), ["a", "b"]);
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
        assert_eq!(play_failure_message("es", Some(1), &lines[..1]), "Error al iniciar: no game-dir.txt: run configure.cmd first");
    }

    #[test]
    fn tasklist_other_process_is_false() {
        assert!(!tasklist_has("notlarp.exe 1 Console 1 1 K\r\n"));
    }
}
