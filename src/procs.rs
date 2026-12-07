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

/// Parses `tasklist /FI "IMAGENAME eq larp.exe" /NH` output: true if a line starts with `larp.exe`.
/// "INFO: No tasks are running ..." (or its localized variant) yields false.
pub fn tasklist_has(out: &str) -> bool {
    out.lines().any(|l| {
        let l = l.trim_start();
        l.len() >= 8 && l.is_char_boundary(8) && l[..8].eq_ignore_ascii_case("larp.exe")
    })
}

pub fn larp_running() -> bool {
    command("tasklist")
        .args(["/FI", "IMAGENAME eq larp.exe", "/NH"])
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output()
        .map(|o| tasklist_has(&String::from_utf8_lossy(&o.stdout)))
        .unwrap_or(false)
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
/// Err carries a short German message (git missing, no network, ...).
pub fn check_updates(src: &str) -> Result<Vec<String>, String> {
    let fetch = command("git")
        .args(["-C", src, "fetch", "--quiet", "origin"])
        .stdin(Stdio::null())
        .output()
        .map_err(|e| {
            if e.kind() == io::ErrorKind::NotFound {
                "git wurde nicht gefunden".to_string()
            } else {
                format!("git konnte nicht gestartet werden: {e}")
            }
        })?;
    if !fetch.status.success() {
        return Err("Abruf fehlgeschlagen (keine Verbindung?)".into());
    }
    let log = command("git")
        .args(["-C", src, "log", "--format=%h %s", "HEAD..origin/main"])
        .stdin(Stdio::null())
        .output()
        .map_err(|e| format!("git konnte nicht gestartet werden: {e}"))?;
    if !log.status.success() {
        return Err("Änderungen konnten nicht gelesen werden".into());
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

/// Starts `bin/launch.ps1` (with `-SeriesS` for series S) without waiting for it.
pub fn launch(larp_dir: &Path, series_s: bool) -> io::Result<()> {
    let mut cmd = powershell_script(larp_dir, "launch.ps1");
    if series_s {
        cmd.arg("-SeriesS");
    }
    cmd.stdout(Stdio::null()).stderr(Stdio::null()).spawn()?;
    Ok(())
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
/// from `spawn_blocking`. Err if it cannot start or exits with a non-zero code.
pub fn run_update<F>(larp_dir: &Path, on_line: F) -> Result<(), String>
where
    F: Fn(String) + Send + Sync + 'static,
{
    let mut child = powershell_script(larp_dir, "update-from-git.ps1")
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| format!("PowerShell konnte nicht gestartet werden: {e}"))?;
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
        .map_err(|e| format!("Warten auf das Update-Skript fehlgeschlagen: {e}"))?;
    for r in readers {
        let _ = r.join();
    }
    if status.success() {
        Ok(())
    } else {
        match status.code() {
            Some(code) => Err(format!("Update fehlgeschlagen (Exit-Code {code})")),
            None => Err("Update fehlgeschlagen (abgebrochen)".into()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::path::PathBuf;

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
