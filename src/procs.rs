use crate::i18n::{tr, trf};
use crate::stuck::{Presence, Stop};
use std::io::{self, BufRead, BufReader, Read};
use std::path::Path;
use std::process::Command;
#[cfg(windows)]
use std::process::Stdio;
use std::sync::Mutex;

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

/// Whether a program from the folder `dir` runs, whatever its name; true when Windows does not
/// say which programs run.
#[cfg(windows)]
pub fn running_in(dir: &Path) -> bool {
    use windows::core::PWSTR;
    use windows::Win32::Foundation::CloseHandle;
    use windows::Win32::System::ProcessStatus::EnumProcesses;
    use windows::Win32::System::Threading::{
        OpenProcess, QueryFullProcessImageNameW, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION,
    };
    let mut pids = vec![0u32; 1024];
    let count = loop {
        let size = (pids.len() * 4) as u32;
        let mut used = 0;
        // SAFETY: `size` is the buffer's size in bytes
        if unsafe { EnumProcesses(pids.as_mut_ptr(), size, &mut used) }.is_err() {
            return true;
        }
        if used < size {
            break used as usize / 4;
        }
        pids.resize(pids.len() * 2, 0);
    };
    let image = |pid: u32| -> Option<String> {
        let mut buf = vec![0u16; 32 * 1024];
        let mut len = buf.len() as u32;
        // SAFETY: the handle is closed right after, `len` is the buffer's length
        unsafe {
            let process = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
            let r = QueryFullProcessImageNameW(process, PROCESS_NAME_WIN32, PWSTR(buf.as_mut_ptr()), &mut len);
            let _ = CloseHandle(process);
            r.ok()?;
        }
        Some(String::from_utf16_lossy(&buf[..len as usize]))
    };
    let dir = crate::source::install_key(dir);
    pids[..count].iter().filter_map(|p| image(*p)).any(|p| Path::new(&crate::source::install_key(Path::new(&p))).starts_with(&dir))
}

/// Whether larp-more-better works in the folder `dir`: a program from it, the game or a setup tool
/// runs, or Proton is about to start one.
#[cfg(target_os = "linux")]
pub fn running_in(dir: &Path) -> bool {
    crate::lmb_tools::started() || crate::lmb_linux::running_in(Path::new("/proc"), dir)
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

/// The short text of the sidebar's build pill: `<short commit> · <branch>`, plus ` (+N ext)` when
/// N extra branches are merged in. A build file in the old format (no Branch line) gives the
/// short commit alone, anything unreadable `current_build`'s text. The pill's tooltip keeps the
/// full `current_build` line.
pub fn build_label(larp_dir: &Path) -> String {
    let Ok(bytes) = std::fs::read(larp_dir.join("BUILD-LOCAL.txt")) else {
        return current_build(larp_dir);
    };
    match crate::source::parse_build_local(&String::from_utf8_lossy(&bytes)) {
        Some(b) if !b.short.is_empty() => {
            let mut out = b.short.clone();
            if let Some(branch) = b.branch.as_deref().filter(|b| !b.is_empty()) {
                out.push_str(" · ");
                out.push_str(branch);
            }
            if !b.extras.is_empty() {
                out.push_str(&format!(" (+{} ext)", b.extras.len()));
            }
            out
        }
        _ => current_build(larp_dir),
    }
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

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::path::PathBuf;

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

    fn temp_dir(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("larp-launcher-test-{}-{}", name, std::process::id()));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(&d).unwrap();
        d
    }

    #[cfg(windows)]
    #[test]
    fn a_running_program_is_found_by_its_folder() {
        let exe = std::env::current_exe().unwrap();
        assert!(running_in(exe.parent().unwrap()));
        let d = temp_dir("running-in");
        assert!(!running_in(&d));
        let _ = fs::remove_dir_all(&d);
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

    #[test]
    fn current_build_reads_prefix_line() {
        let d = temp_dir("build-present");
        fs::write(d.join("BUILD-LOCAL.txt"), "Gebaut aus git: abc1234 fix stuff\r\nAm: 2026-12-07 10:00\r\n").unwrap();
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
    fn build_label_is_short_commit_branch_and_extras() {
        let d = temp_dir("build-label");
        let file = d.join("BUILD-LOCAL.txt");
        let full = "\u{feff}Gebaut aus git: abc1234 Merge x\r\nCommit: abc1234def\r\nBranch: local/daily\r\nExtra: o/r fix/a 1111111\r\nExtra: o/r fix/b 2222222\r\nAm: 2026-12-09 10:00\r\n";
        fs::write(&file, full).unwrap();
        assert_eq!(build_label(&d), "abc1234 · local/daily (+2 ext)");
        // the tooltip keeps the whole line
        assert_eq!(current_build(&d), "abc1234 Merge x");
        fs::write(&file, full.replace("Extra: o/r fix/a 1111111\r\nExtra: o/r fix/b 2222222\r\n", "")).unwrap();
        assert_eq!(build_label(&d), "abc1234 · local/daily");
        // the old script's file: no branch
        fs::write(&file, "\u{feff}Gebaut aus git: 122f313 Merge branch 'x'\r\nAm: 2026-12-07 22:34\r\n").unwrap();
        assert_eq!(build_label(&d), "122f313");
        // not a build file of ours: the first line, as the tooltip has it
        fs::write(&file, "something else\nmore\n").unwrap();
        assert_eq!(build_label(&d), "something else");
        fs::remove_file(&file).unwrap();
        assert_eq!(build_label(&d), "Release");
        let _ = fs::remove_dir_all(&d);
    }

    #[test]
    fn current_build_absent_is_release() {
        let d = temp_dir("build-absent");
        assert_eq!(current_build(&d), "Release");
        let _ = fs::remove_dir_all(&d);
    }
}
