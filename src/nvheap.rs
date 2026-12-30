//! NVIDIA's shader heap in the crash help: what larp said about it at the start of the failed
//! run, and the command that fits.
//!
//! larp prints the driver profile that applies to its exe near the top of play.log
//! (`apps/larp/src/nvprofile.rs`, `report_heap`; English in every language):
//! `nvidia         effective application: profile "X", matched application "larp.exe"
//! (lookup "…"), shader heap 2048 MiB (0x80000000), …` or `…: in no profile, shader heap not
//! set (the driver's 512 MiB), …`. `nv-profile --mb` refuses to write to a profile that is not
//! larp's own unless `--allow-existing-profile` is given. An older larp has no such line; the
//! known cause's general text stays then.

use std::io::Read;
use std::path::Path;

/// larp's own driver profile (`PROFILE` in its nvprofile.rs).
const OWN_PROFILE: &str = "Larp (shader heap)";

/// How much of play.log's start is searched; larp prints the line before the game loads.
const HEAD_BYTES: u64 = 256 * 1024;

/// The driver's default heap, MiB.
const DEFAULT_MB: u32 = 512;

/// The driver profile of larp.exe as the log tells it.
#[derive(Debug, Clone, PartialEq)]
struct HeapState {
    mb: u32,
    /// Another program's profile that larp.exe belongs to.
    foreign: Option<String>,
    /// The profile matched by the full path only, which `nv-profile` does not write.
    by_path: bool,
}

/// The texts of `HeapAdvice`.
#[cfg(feature = "blood")]
pub const FIX_KEYS: [&str; 4] = ["crash.heap_enough.fix", "crash.heap_by_path.fix", "crash.heap_foreign.fix", "crash.heap_small.fix"];

/// What to tell instead of the known cause's general fix.
#[derive(Debug, Clone, PartialEq)]
pub struct HeapAdvice {
    pub fix_key: &'static str,
    /// The heap of the failed run, MiB.
    pub mb: u32,
    /// The other program's profile, or empty.
    pub profile: String,
    /// For an administrator PowerShell; None when no command helps.
    pub command: Option<String>,
}

fn parse(log: &str) -> Option<HeapState> {
    let ours = |l: &&str| l.starts_with("nvidia ") && l.contains(" effective application: ");
    let line = log.lines().find(ours)?;
    let state = line.split_once(" effective application: ")?.1;
    // the profile's name comes first and may hold anything, so search from the end
    let heap = &state[state.rfind("shader heap ")? + "shader heap ".len()..];
    let mb = if heap.starts_with("not set") { DEFAULT_MB } else { heap.split_once(" MiB")?.0.parse::<f64>().ok()?.round() as u32 };
    let foreign = match state.strip_prefix("profile \"") {
        Some(rest) => Some(rest[..rest.rfind("\", matched application")?].to_string()),
        None => None,
    };
    Some(HeapState {
        mb,
        foreign: foreign.filter(|n| n != OWN_PROFILE),
        by_path: log.contains("effective application: the basename lookup did not identify the same profile"),
    })
}

/// The heap larp's documentation advises: 1024 MiB for cards with 8 to 10 GB, else 2048.
fn wanted_mb(vram_gib: f64) -> u32 {
    if vram_gib > 0.0 && vram_gib < 11.0 {
        1024
    } else {
        2048
    }
}

/// `path` as a PowerShell literal; it also ends a string at the typographic single quotes.
fn ps_quote(path: &str) -> String {
    let mut out = String::from("'");
    for c in path.chars() {
        if matches!(c, '\'' | '\u{2018}'..='\u{201B}') {
            out.push(c);
        }
        out.push(c);
    }
    out + "'"
}

fn advise(state: HeapState, exe: &str, vram_gib: f64) -> HeapAdvice {
    let wanted = wanted_mb(vram_gib);
    let command = |extra: &str| Some(format!("& {} nv-profile --mb {wanted}{extra}", ps_quote(exe)));
    let (fix_key, command) = match &state {
        s if s.mb >= wanted => ("crash.heap_enough.fix", None),
        s if s.by_path => ("crash.heap_by_path.fix", None),
        s if s.foreign.is_some() => ("crash.heap_foreign.fix", command(" --allow-existing-profile")),
        _ => ("crash.heap_small.fix", command("")),
    };
    HeapAdvice { fix_key, mb: state.mb, profile: state.foreign.unwrap_or_default(), command }
}

/// The advice for a run of `install` whose exit code `code` says that the graphics card was
/// removed or hung; None for other ends and when its play.log does not tell the heap.
pub fn advice(install: &Path, code: i32, vram_gib: f64) -> Option<HeapAdvice> {
    #[cfg(feature = "blood")]
    if let Some(r) = crate::blood::nvheap_advice(install, code, vram_gib) {
        return r;
    }
    // DXGI_ERROR_DEVICE_REMOVED and DXGI_ERROR_DEVICE_HUNG
    if !matches!(code as u32, 0x887A_0005 | 0x887A_0006) {
        return None;
    }
    let mut head = Vec::new();
    let log = std::fs::File::open(install.join("logs").join("play.log")).ok()?;
    log.take(HEAD_BYTES).read_to_end(&mut head).ok()?;
    let state = parse(&String::from_utf8_lossy(&head))?;
    Some(advise(state, &install.join("bin").join("larp.exe").to_string_lossy(), vram_gib))
}

#[cfg(test)]
mod tests {
    use super::*;

    const EXE: &str = r"C:\Games\larp\bin\larp.exe";
    const REST: &str = "dxcache dir not set (driver default), dxcache cap not set (inherits global/driver default)";

    fn log(state: &str) -> String {
        format!("larp 1.3\r\nnvidia         effective application: {state}, {REST}\r\nnvidia         shader heap: x\r\n")
    }

    fn in_profile(name: &str, heap: &str) -> String {
        log(&format!("profile \"{name}\", matched application \"larp.exe\" (lookup \"{EXE}\"), shader heap {heap}"))
    }

    fn advised(log: &str, vram: f64) -> HeapAdvice {
        advise(parse(log).unwrap(), EXE, vram)
    }

    #[test]
    fn another_programs_profile_needs_the_opt_in() {
        let a = advised(&in_profile("Some, \"Game\"", "not set (the driver's 512 MiB)"), 15.6);
        assert_eq!((a.fix_key, a.mb, a.profile.as_str()), ("crash.heap_foreign.fix", 512, "Some, \"Game\""));
        assert_eq!(a.command.unwrap(), format!("& '{EXE}' nv-profile --mb 2048 --allow-existing-profile"));
    }

    #[test]
    fn no_profile_or_larps_own_gets_the_plain_command() {
        let none = log("in no profile, shader heap not set (the driver's 512 MiB)");
        for (log, vram, mb) in [
            (none.clone(), 11.99, 2048),
            (none.clone(), 0.0, 2048),
            (none, 8.0, 1024),
            (in_profile(OWN_PROFILE, "1024 MiB (0x40000000)"), 15.6, 2048),
        ] {
            let a = advised(&log, vram);
            assert_eq!((a.fix_key, a.profile.as_str()), ("crash.heap_small.fix", ""));
            assert_eq!(a.command.unwrap(), format!("& '{EXE}' nv-profile --mb {mb}"));
        }
    }

    #[test]
    fn a_large_heap_or_an_unreachable_profile_gets_no_command() {
        let a = advised(&in_profile("larp", "2048 MiB (0x80000000)"), 15.6);
        assert_eq!((a.fix_key, a.mb, a.command), ("crash.heap_enough.fix", 2048, None));
        let a = advised(&in_profile(OWN_PROFILE, "1024 MiB (0x40000000)"), 8.0);
        assert_eq!((a.fix_key, a.command), ("crash.heap_enough.fix", None));
        let by_path = in_profile("X", "1.75 MiB (0x001C0000)")
            + "nvidia         effective application: the basename lookup did not identify the same profile. `nv-profile --mb` uses basenames\n";
        let a = advised(&by_path, 15.6);
        assert_eq!((a.fix_key, a.mb, a.command), ("crash.heap_by_path.fix", 2, None));
    }

    #[test]
    fn other_logs_say_nothing() {
        for l in
            ["", "nvidia         shader heap: 512 MiB, the driver's default\n", "nvidia         effective application: could not be read\n"]
        {
            assert_eq!(parse(l), None, "{l}");
        }
    }

    #[test]
    fn quotes_for_powershell() {
        assert_eq!(ps_quote(r"D:\My Games\O'Neil\x’s"), r"'D:\My Games\O''Neil\x’’s'");
    }

    #[test]
    fn reads_the_start_of_play_log_for_a_lost_card_only() {
        let d = std::env::temp_dir().join(format!("larp-launcher-nvheap-{}", std::process::id()));
        std::fs::create_dir_all(d.join("logs")).unwrap();
        let text = in_profile("larp", "not set (the driver's 512 MiB)") + &"later line\n".repeat(50_000);
        std::fs::write(d.join("logs").join("play.log"), text).unwrap();
        for code in [-2005270523, -2005270522] {
            let command = advice(&d, code, 15.6).unwrap().command.unwrap();
            assert!(command.contains(&d.to_string_lossy().to_string()), "{command}");
        }
        assert_eq!(advice(&d, -1073740791, 15.6), None);
        std::fs::remove_dir_all(&d).unwrap();
        assert_eq!(advice(&d, -2005270523, 15.6), None);
    }
}
