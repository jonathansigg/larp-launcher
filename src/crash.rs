//! Crash help ("Mit KI beheben"): the known cause of a failed run and a ready-to-paste prompt
//! for a chat assistant. Nothing is sent anywhere: the UI copies the prompt, and `open_chat`
//! only opens the chosen chat site in the default browser.
//!
//! The known causes (`known_crashes.json`, embedded) come from larp main (larp-daily commit
//! ffc3e9c): `docs/troubleshooting-and-crashes.md` (exit code table, sections 2 and 3) and
//! README.md "Fast Self-Diagnosis". Their texts are i18n keys (`crash.*` in `texts.json`).
//!
//! crashes.log is `<install>\data\7952987A\crashes.log`: `apps/larp/src/run.rs` logs crashes
//! beside the title's `temp` folder in the data folder (`LARP_DATA_DIR`, which the launcher
//! sets to `<install>\data`); `crates/larp-loader/src/crash.rs` starts each entry with a
//! `unix time <secs>, process <pid>` line.

use crate::hardware::{Hardware, Vendor};
use crate::i18n::{self, tr, trf};
use crate::ini;
use crate::nvheap::{self, HeapAdvice};
use crate::procs;
use crate::stores::{self, Store};
use serde::{Deserialize, Serialize};
use std::path::Path;
use std::sync::OnceLock;

/// Lines of play.log the prompt takes.
pub const PLAY_LOG_LINES: usize = 150;

/// The longest line of the prompt (log and crash lines), in characters.
const LINE_MAX_CHARS: usize = 500;

/// The prompt's size limit; play.log's oldest lines go first to keep it.
pub const PROMPT_MAX_BYTES: usize = 64 * 1024;

/// A documented cause: it matches when the exit code, the crash offset in the newest
/// crashes.log entry and the GPU vendor match (a missing one matches anything).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct KnownCause {
    pub code: Option<i64>,
    /// e.g. "0x3e42541", as `+0x3e42541` in crashes.log
    pub offset: Option<String>,
    /// "nvidia", "amd", "intel"
    pub vendor: Option<String>,
    /// Text play.log's tail must contain (case-insensitive), e.g. "WaterTarget".
    #[serde(default)]
    pub log_text: Option<String>,
    /// Text the newest crashes.log entry must contain (case-insensitive), e.g. "amdxc64.dll".
    #[serde(default)]
    pub crash_text: Option<String>,
    pub title_key: String,
    pub fix_key: String,
}

/// What the prompt tells about a failed run, taken when it ends.
#[derive(Debug, Clone, Default)]
pub struct CrashContext {
    pub build: String,
    /// menu_style.ini `console`
    pub console: String,
    /// menu_style.ini `controls`
    pub input: String,
    pub hardware: Hardware,
    /// Start options (menu_style.ini, launcher-options.ini) that are not at their default.
    pub options: Vec<(String, String)>,
    /// settings.ini values other than `default`: section, key, value.
    pub settings: Vec<(String, String, String)>,
    pub exit_code: Option<i32>,
    /// play.log's last lines.
    pub play_log: Vec<String>,
    /// The crashes.log entry of this run, if any.
    pub crashes_entry: Option<String>,
    pub cause: Option<KnownCause>,
    /// A lost NVIDIA card: what the failed run's log says about the shader heap.
    pub heap: Option<HeapAdvice>,
}

impl CrashContext {
    /// The known cause's fix in `lang`: the advice that fits this PC's shader heap if known.
    pub fn fix(&self, lang: &str) -> Option<String> {
        let cause = self.cause.as_ref()?;
        Some(match &self.heap {
            Some(h) => trf(lang, h.fix_key, &[("mb", &h.mb.to_string()), ("profile", &h.profile)]),
            None => tr(lang, &cause.fix_key).to_string(),
        })
    }

    /// The command that goes with `fix`.
    pub fn command(&self) -> Option<&str> {
        self.cause.as_ref().and(self.heap.as_ref())?.command.as_deref()
    }
}

/// The table, parsed once (an unreadable table, which a test rules out, gives no causes).
pub fn known_causes() -> &'static [KnownCause] {
    static TABLE: OnceLock<Vec<KnownCause>> = OnceLock::new();
    TABLE.get_or_init(|| serde_json::from_str(include_str!("known_crashes.json")).unwrap_or_default())
}

/// The vendor as the table names it.
pub fn vendor_name(v: Vendor) -> &'static str {
    match v {
        Vendor::Nvidia => "nvidia",
        Vendor::Amd => "amd",
        Vendor::Intel => "intel",
        Vendor::Other => "other",
    }
}

const ENTRY_HEAD: &str = "unix time ";

/// The newest entry of crashes.log (from its last `unix time` line to the end, trailing
/// blanks trimmed), or the whole text when it has no such line. None for an empty log, or
/// when the entry is older than `since_unix` (a previous run's).
pub fn newest_entry(crashes_log: &str, since_unix: Option<u64>) -> Option<String> {
    let mut start = None;
    let mut pos = 0;
    for line in crashes_log.split_inclusive('\n') {
        if line.starts_with(ENTRY_HEAD) {
            start = Some(pos);
        }
        pos += line.len();
    }
    let entry = crashes_log[start.unwrap_or(0)..].trim_end();
    if entry.trim().is_empty() {
        return None;
    }
    if let (Some(_), Some(since)) = (start, since_unix) {
        let secs = entry[ENTRY_HEAD.len()..].split(|c: char| !c.is_ascii_digit()).next().and_then(|s| s.parse::<u64>().ok());
        if secs.is_none_or(|s| s < since) {
            return None;
        }
    }
    Some(entry.to_string())
}

/// Whether `entry` names the crash offset `offset` (`+0x…`, case-insensitive, not the start
/// of a longer number).
fn has_offset(entry: &str, offset: &str) -> bool {
    let hay = entry.to_ascii_lowercase();
    let needle = format!("+{}", offset.to_ascii_lowercase());
    hay.match_indices(&needle).any(|(i, _)| !hay[i + needle.len()..].starts_with(|c: char| c.is_ascii_hexdigit()))
}

fn contains_ci(hay: &str, needle: &str) -> bool {
    hay.to_ascii_lowercase().contains(&needle.to_ascii_lowercase())
}

/// The first known cause for exit code `code`, the newest entry of `crashes_log`, play.log's
/// tail `play_log` and the GPU vendor; None when no entry fits.
pub fn match_cause(code: i64, crashes_log: &str, play_log: &str, vendor: Vendor) -> Option<&'static KnownCause> {
    let entry = newest_entry(crashes_log, None).unwrap_or_default();
    known_causes().iter().find(|c| {
        c.code.is_none_or(|x| x == code)
            && c.offset.as_deref().is_none_or(|o| has_offset(&entry, o))
            && c.vendor.as_deref().is_none_or(|v| v == vendor_name(vendor))
            && c.log_text.as_deref().is_none_or(|t| contains_ci(play_log, t))
            && c.crash_text.as_deref().is_none_or(|t| contains_ci(&entry, t))
    })
}

/// The byte length of the start of `hay` that equals `needle` ignoring case, if it does.
pub(crate) fn starts_with_ci(hay: &str, needle: &str) -> Option<usize> {
    let mut h = hay.char_indices();
    for n in needle.chars() {
        let (_, c) = h.next()?;
        if !c.to_lowercase().eq(n.to_lowercase()) {
            return None;
        }
    }
    Some(h.next().map_or(hay.len(), |(i, _)| i))
}

/// `text` with every occurrence of `needle` (ignoring case) replaced by `with`.
fn replace_ci(text: &str, needle: &str, with: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(c) = rest.chars().next() {
        if let Some(len) = starts_with_ci(rest, needle) {
            out.push_str(with);
            rest = &rest[len..];
        } else {
            out.push(c);
            rest = &rest[c.len_utf8()..];
        }
    }
    out
}

// Markers while redacting: no letters, so that no name can match inside them.
const USER_MARK: &str = "\u{0}\u{1}\u{0}";
const PC_MARK: &str = "\u{0}\u{2}\u{0}";

/// `text` with the user name and the computer name (ignoring case) replaced by `<user>` and
/// `<pc>`, and the folder after any `\Users\` or `/users/` replaced by `<user>` (another
/// profile folder name gives the person away too).
pub fn redact(text: &str, user: &str, pc: &str) -> String {
    let mut names = vec![(user.trim(), USER_MARK), (pc.trim(), PC_MARK)];
    names.retain(|(n, _)| !n.is_empty());
    names.sort_by_key(|(n, _)| std::cmp::Reverse(n.chars().count()));
    let mut out = text.to_string();
    for (name, mark) in names {
        out = replace_ci(&out, name, mark);
    }
    let mut paths = String::with_capacity(out.len());
    let mut rest = out.as_str();
    while let Some(c) = rest.chars().next() {
        let head = starts_with_ci(rest, "\\users\\").or_else(|| starts_with_ci(rest, "/users/"));
        match head {
            Some(len) => {
                paths.push_str(&rest[..len]);
                rest = &rest[len..];
                // the whole folder name, also when a name in it is already marked
                // ("Jonas.Admin"); a marked name with spaces is one marker by now
                let end = rest.find(|c: char| c.is_whitespace() || "\\/\"';,:|<>()[]".contains(c)).unwrap_or(rest.len());
                if end > 0 {
                    paths.push_str(USER_MARK);
                    rest = &rest[end..];
                }
            }
            None => {
                paths.push(c);
                rest = &rest[c.len_utf8()..];
            }
        }
    }
    paths.replace(USER_MARK, "<user>").replace(PC_MARK, "<pc>")
}

fn or_unknown(s: &str) -> &str {
    if s.trim().is_empty() {
        "unknown"
    } else {
        s
    }
}

/// The prompt for a chat assistant: one sentence in `lang`, then the facts in English (a
/// stable layout), with the Windows user and computer names (`USERNAME`, `COMPUTERNAME`)
/// redacted.
pub fn build_prompt(lang: &str, ctx: &CrashContext) -> String {
    use std::fmt::Write;
    let hw = &ctx.hardware;
    let mut p = String::new();
    let _ = writeln!(p, "{}", tr(lang, "msg.crash_prompt_intro"));
    let _ = writeln!(p);
    let _ = writeln!(p, "=== larp crash report ===");
    let _ = writeln!(p, "Build: {}", or_unknown(&ctx.build));
    let _ = writeln!(p, "Console: {}", or_unknown(&ctx.console));
    let _ = writeln!(p, "Input mode: {}", or_unknown(&ctx.input));
    let _ = writeln!(p, "GPU: {} ({})", or_unknown(&hw.gpu_name), vendor_name(hw.vendor));
    let _ = writeln!(p, "VRAM: {:.1} GB", hw.vram_gib);
    let _ = writeln!(p, "RAM: {:.0} GB, {} logical processors", hw.ram_gib, hw.cores);
    let _ = writeln!(p, "Windows: {} ({})", or_unknown(&hw.windows), if hw.x64 { "64-bit" } else { "not 64-bit" });
    match &hw.monitor {
        Some(m) => {
            let hdr = if m.hdr_on { "on" } else { "off" };
            let _ = writeln!(p, "Monitor: {}x{} @ {} Hz, HDR {hdr}", m.width, m.height, m.refresh_hz);
        }
        None => {
            let _ = writeln!(p, "Monitor: unknown");
        }
    }
    match ctx.exit_code {
        Some(c) => {
            let _ = writeln!(p, "Exit code: {c} (0x{:08X})", c as u32);
        }
        None => {
            let _ = writeln!(p, "Exit code: unknown");
        }
    }
    let section = |p: &mut String, title: &str, lines: Vec<String>| {
        let _ = writeln!(p, "\n--- {title} ---");
        if lines.is_empty() {
            let _ = writeln!(p, "(none)");
        }
        for l in lines {
            let _ = writeln!(p, "{l}");
        }
    };
    let cause = ctx
        .cause
        .iter()
        .map(|c| format!("{}: {}", tr("en", &c.title_key), ctx.fix("en").unwrap_or_default()))
        .chain(ctx.command().map(|c| format!("Command: {c}")))
        .collect();
    section(&mut p, "Known cause (larp troubleshooting docs)", cause);
    section(&mut p, "Non-default start and launcher options", ctx.options.iter().map(|(k, v)| format!("{k} = {v}")).collect());
    section(
        &mut p,
        "Changed settings.ini values",
        ctx.settings.iter().map(|(s, k, v)| if s.is_empty() { format!("{k} = {v}") } else { format!("[{s}] {k} = {v}") }).collect(),
    );
    section(
        &mut p,
        "crashes.log (newest entry of this run)",
        ctx.crashes_entry.iter().flat_map(|e| e.lines().map(str::to_string)).collect(),
    );
    // redacted line by line (names and folders never span lines), then capped
    let (user, pc) = (crate::paths::user_name(), crate::paths::pc_name());
    let mut head: String = redact(&p, &user, &pc)
        .lines()
        .map(|l| {
            cap_line(l)
                + "
"
        })
        .collect();
    let tail = &ctx.play_log[ctx.play_log.len().saturating_sub(PLAY_LOG_LINES)..];
    let tail: Vec<String> = tail
        .iter()
        .map(|l| {
            cap_line(&redact(l, &user, &pc))
                + "
"
        })
        .collect();
    // the newest lines that fit, with room for the section header
    let room = PROMPT_MAX_BYTES.saturating_sub(head.len() + 64);
    let mut used = 0;
    let kept = tail
        .iter()
        .rev()
        .take_while(|l| {
            used += l.len();
            used <= room
        })
        .count();
    let _ = writeln!(
        head,
        "
--- play.log (last {kept} lines) ---"
    );
    if kept == 0 {
        let _ = writeln!(head, "(none)");
    }
    head.extend(tail[tail.len() - kept..].iter().cloned());
    if head.len() > PROMPT_MAX_BYTES {
        // only when the facts alone are too long (a huge crashes.log entry)
        let mut end = PROMPT_MAX_BYTES;
        while !head.is_char_boundary(end) {
            end -= 1;
        }
        head.truncate(end);
    }
    head
}

/// `line` cut to `LINE_MAX_CHARS` characters, the cut marked with " …".
pub(crate) fn cap_line(line: &str) -> String {
    match line.char_indices().nth(LINE_MAX_CHARS) {
        Some((i, _)) => format!("{} …", &line[..i]),
        None => line.to_string(),
    }
}

/// The last `n` lines of a text file (lossy decoded); none when it cannot be read.
fn last_lines(path: &Path, n: usize) -> Vec<String> {
    let bytes = std::fs::read(path).unwrap_or_default();
    let text = String::from_utf8_lossy(&bytes);
    let lines: Vec<&str> = text.lines().collect();
    lines[lines.len().saturating_sub(n)..].iter().map(|l| l.to_string()).collect()
}

/// The context of a run of `install` that ended with `code`, read right after it ended:
/// start options, settings.ini, play.log's last lines, and crashes.log's entry if it was
/// written since `started_unix`. Missing or unreadable files give empty parts.
pub fn capture(install: &Path, hw: &Hardware, code: Option<i32>, started_unix: u64) -> CrashContext {
    let start = stores::load_start(i18n::FALLBACK, install).unwrap_or_default();
    let value = |key: &str| start.iter().find(|s| s.setting.key == key).map(|s| s.setting.value.clone()).unwrap_or_default();
    let options = start
        .iter()
        .filter(|s| stores::start_option(&s.setting.key).is_some_and(|o| o.default != s.setting.value))
        .map(|s| (s.setting.key.clone(), s.setting.value.clone()))
        .collect();
    let settings_text = stores::read_or_empty(&stores::store_path(install, Store::Settings)).unwrap_or_default();
    let settings = ini::parse(&settings_text)
        .into_iter()
        .filter(|s| !s.value.is_empty() && !s.value.eq_ignore_ascii_case("default"))
        .map(|s| (s.section, s.key, s.value))
        .collect();
    let title = stores::store_path(install, Store::Settings).with_file_name("crashes.log");
    let crashes = stores::read_or_empty(&title).unwrap_or_default();
    let crashes_entry = newest_entry(&crashes, Some(started_unix));
    let play_log = last_lines(&install.join("logs").join("play.log"), PLAY_LOG_LINES);
    let cause = code
        .and_then(|c| {
            match_cause(
                i64::from(c),
                crashes_entry.as_deref().unwrap_or(""),
                &play_log.join(
                    "
",
                ),
                hw.vendor,
            )
        })
        .cloned();
    let heap = code.filter(|_| hw.vendor == Vendor::Nvidia).and_then(|c| nvheap::advice(install, c, hw.vram_gib));
    CrashContext {
        build: procs::current_build(install),
        console: value("console"),
        input: value("controls"),
        hardware: hw.clone(),
        options,
        settings,
        exit_code: code,
        play_log,
        crashes_entry,
        cause,
        heap,
    }
}

/// The start page of a chat site the user can pick: claude, chatgpt or gemini.
pub fn chat_url(site: &str) -> Option<&'static str> {
    match site {
        "claude" => Some("https://claude.ai/new"),
        "chatgpt" => Some("https://chatgpt.com/"),
        "gemini" => Some("https://gemini.google.com/app"),
        _ => None,
    }
}

/// Opens the chat site `site` (see `chat_url`) in the default browser. Err in `lang`.
pub fn open_chat(lang: &str, site: &str) -> Result<(), String> {
    let url = chat_url(site).ok_or_else(|| trf(lang, "err.unknown_chat_site", &[("site", site)]))?;
    open_url(url).map_err(|e| trf(lang, "err.open_chat", &[("e", &e)]))
}

/// Opens `url` (or a folder path, which opens Explorer) with the shell's default handler.
#[cfg(windows)]
pub(crate) fn open_url(url: &str) -> Result<(), String> {
    use windows::core::{w, HSTRING, PCWSTR};
    use windows::Win32::UI::Shell::ShellExecuteW;
    use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
    // SAFETY: plain call with valid, NUL-terminated strings that outlive it.
    let r = unsafe { ShellExecuteW(None, w!("open"), &HSTRING::from(url), PCWSTR::null(), PCWSTR::null(), SW_SHOWNORMAL) };
    // a value above 32 is success (ShellExecute's documented convention)
    if r.0 as usize > 32 {
        Ok(())
    } else {
        Err(format!("ShellExecute {}", r.0 as usize))
    }
}

#[cfg(not(windows))]
pub(crate) fn open_url(url: &str) -> Result<(), String> {
    use std::process::{Command, Stdio};
    let mut child = Command::new("xdg-open")
        .arg(url)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|e| format!("xdg-open: {e}"))?;
    // it may stay for as long as the program it opened
    std::thread::spawn(move || child.wait());
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::i18n::LANGS;

    const LOG_TTDB: &str = "unix time 100, process 7\n\
        larp: unhandled exception 0xC0000005 at larp-image-b99f876b74d4a77f.dll+0x247af2d\n\
        unix time 200, process 8\n\
        larp: unhandled exception 0x80000003 at larp-image-b99f876b74d4a77f.dll+0x3e42541\n  title said: hi\n";

    #[test]
    fn table_loads_and_texts_exist() {
        let all = known_causes();
        assert!(all.len() >= 15, "{}", all.len());
        for c in all {
            for key in [&c.title_key, &c.fix_key] {
                for lang in LANGS {
                    assert_ne!(tr(lang, key), key.as_str(), "{lang}: {key}");
                }
            }
            if let Some(o) = &c.offset {
                assert!(o.starts_with("0x") && o.len() > 2, "{o}");
            }
        }
        for (code, vendor) in [(-1073740791, None), (-2005270523, None), (-1073741819, Some("amd"))] {
            assert!(all.iter().any(|c| c.code == Some(code) && c.vendor.as_deref() == vendor), "{code}");
        }
    }

    const WATER_LOG: &str = "frame 12\nWaterTarget: no host copy of the texture; stopping\n";
    const AMD_ENTRY: &str = "unix time 5, process 1\nlarp: unhandled exception 0xC0000005 at amdxc64.dll+0x1a2b3\n";

    #[test]
    fn matches_water_target() {
        let c = match_cause(-1073740791, "", WATER_LOG, Vendor::Nvidia).unwrap();
        assert_eq!(c.title_key, "crash.water_target.title");
        // device removed: NVIDIA gets the shader heap fix, others the generic one
        assert_eq!(match_cause(-2005270523, "", "", Vendor::Nvidia).unwrap().fix_key, "crash.device_removed_nvidia.fix");
        assert_eq!(match_cause(-2005270523, "", "", Vendor::Amd).unwrap().fix_key, "crash.device_removed.fix");
        // the access violation is documented for AMD only, in amdxc64.dll
        assert_eq!(match_cause(-1073741819, AMD_ENTRY, "", Vendor::Amd).unwrap().title_key, "crash.amd_shader.title");
        assert!(match_cause(-1073741819, AMD_ENTRY, "", Vendor::Nvidia).is_none());
    }

    #[test]
    fn needs_the_documented_text() {
        // 0xC0000409 without WaterTarget in play.log is some other abort
        assert!(match_cause(-1073740791, "", "", Vendor::Nvidia).is_none());
        assert!(match_cause(-1073740791, "", "frame 12\nstack buffer overrun\n", Vendor::Nvidia).is_none());
        // the text must be in play.log, not only in crashes.log
        assert!(match_cause(-1073740791, "unix time 1, process 1\nWaterTarget\n", "", Vendor::Nvidia).is_none());
        // an AMD access violation outside amdxc64.dll is not the shader compiler crash
        assert!(match_cause(-1073741819, "", "", Vendor::Amd).is_none());
        let other = "unix time 5, process 1\nlarp: unhandled exception 0xC0000005 at larp-image.dll+0x1a2b3\n";
        assert!(match_cause(-1073741819, other, "amdxc64.dll", Vendor::Amd).is_none());
        // an older entry naming amdxc64.dll does not count
        let old = format!("{AMD_ENTRY}{other}");
        assert!(match_cause(-1073741819, &old, "", Vendor::Amd).is_none());
    }

    const D3D12_LOG: &str = "host device: skipping adapter (D3D12CreateDevice failed) adapter=NVIDIA GeForce RTX 4070 Laptop GPU vendor=0x10de\nhost device: no usable D3D12 device (Call failed. (0x80004005)), so larp stops here instead of starting the title\n";

    #[test]
    fn exit_78_d3d12_device_is_not_no_raytracing() {
        // exit 78 whose log says the D3D12 device could not be created is that
        // failure, not "GPU without ray tracing" (issue #8: an RTX 4070 has ray
        // tracing, yet the panel told the user to start with LARP_ALLOW_NO_RT=1)
        let c = match_cause(78, "", D3D12_LOG, Vendor::Nvidia).unwrap();
        assert_eq!(c.title_key, "crash.d3d12_device.title");
        assert_eq!(c.fix_key, "crash.d3d12_device.fix");
        // a plain exit 78 keeps the ray-tracing cause
        assert_eq!(match_cause(78, "", "", Vendor::Nvidia).unwrap().title_key, "crash.no_raytracing.title");
        assert_eq!(match_cause(78, "", "frame 12\nstack buffer overrun\n", Vendor::Other).unwrap().title_key, "crash.no_raytracing.title");
    }

    #[test]
    fn matches_offset_variant() {
        // the newest entry's offset counts, not an older one's
        let c = match_cause(-2147483645, LOG_TTDB, "", Vendor::Nvidia).unwrap();
        assert_eq!(c.title_key, "crash.ttdb.title");
        let log = "unix time 5, process 1\nlarp: unhandled exception 0x80000003 at x.dll+0x247AF2D\n";
        assert_eq!(match_cause(-2147483645, log, "", Vendor::Other).unwrap().title_key, "crash.resolution.title");
        // an unknown offset, or a longer number, gives the general assertion entry
        let log = "unix time 5, process 1\nlarp: unhandled exception 0x80000003 at x.dll+0x3e425410\n";
        assert_eq!(match_cause(-2147483645, log, "", Vendor::Other).unwrap().title_key, "crash.assert.title");
        assert_eq!(match_cause(-2147483645, "", "", Vendor::Other).unwrap().title_key, "crash.assert.title");
    }

    #[test]
    fn no_match_returns_none() {
        assert!(match_cause(1, "", WATER_LOG, Vendor::Nvidia).is_none());
        assert!(match_cause(0, LOG_TTDB, WATER_LOG, Vendor::Amd).is_none());
        assert!(match_cause(-1073741819, LOG_TTDB, "", Vendor::Other).is_none());
    }

    #[test]
    fn newest_entry_of_this_run() {
        assert_eq!(
            newest_entry(LOG_TTDB, None).unwrap(),
            "unix time 200, process 8\nlarp: unhandled exception 0x80000003 at larp-image-b99f876b74d4a77f.dll+0x3e42541\n  title said: hi"
        );
        assert!(newest_entry(LOG_TTDB, Some(150)).is_some());
        // an entry older than the run's start is a previous run's
        assert!(newest_entry(LOG_TTDB, Some(201)).is_none());
        assert!(newest_entry("", None).is_none());
        assert!(newest_entry("  \r\n", None).is_none());
        assert_eq!(newest_entry("no header\r\nline 2\r\n", None).unwrap(), "no header\r\nline 2");
    }

    #[test]
    fn redact_user_and_pc() {
        let text = r"C:\Users\Jonas.Admin\AppData\Local\larp; JONAS on DESKTOP-ab12 / desktop-AB12; c:/users/max/x; jonas";
        let out = redact(text, "jonas", "Desktop-AB12");
        assert_eq!(out, r"C:\Users\<user>\AppData\Local\larp; <user> on <pc> / <pc>; c:/users/<user>/x; <user>");
        // a name inside the other, or a name like the marker, does not break the markers
        assert_eq!(redact("PC-USER and user", "user", "PC-USER"), "<pc> and <user>");
        assert_eq!(redact("Jörg JÖRG", "jörg", ""), "<user> <user>");
        assert_eq!(redact("nothing", "", ""), "nothing");
        // a user name with a space, in a path and alone
        assert_eq!(redact(r"C:\Users\John Smith\x john smith", "John Smith", "PC1"), r"C:\Users\<user>\x <user>");
    }

    fn ctx() -> CrashContext {
        CrashContext {
            build: "abc1234".into(),
            console: "series-s".into(),
            input: "mnk".into(),
            hardware: Hardware {
                gpu_name: "NVIDIA GeForce RTX 4070".into(),
                vendor: Vendor::Nvidia,
                vram_gib: 11.99,
                ram_gib: 32.0,
                ..Hardware::default()
            },
            options: vec![("console".into(), "series-s".into()), ("hdr".into(), "on".into())],
            settings: vec![("picture".into(), "frame_rate".into(), "60".into())],
            exit_code: Some(-1073740791),
            play_log: (1..=200).map(|i| format!("log-{i:04}")).collect(),
            crashes_entry: Some("unix time 5, process 1\nlarp: unhandled exception".into()),
            cause: match_cause(-1073740791, "", WATER_LOG, Vendor::Nvidia).cloned(),
            heap: None,
        }
    }

    #[test]
    fn the_heap_advice_replaces_the_general_fix() {
        let mut c = ctx();
        c.cause = match_cause(-2005270523, "", "", Vendor::Nvidia).cloned();
        assert_eq!(c.fix("de").unwrap(), tr("de", "crash.device_removed_nvidia.fix"));
        assert_eq!(c.command(), None);
        let advice = |fix_key, command: Option<&str>| {
            Some(HeapAdvice { fix_key, mb: 512, profile: "Some Game".into(), command: command.map(str::to_string) })
        };
        for lang in LANGS {
            for key in ["crash.heap_small.fix", "crash.heap_foreign.fix", "crash.heap_by_path.fix", "crash.heap_enough.fix"] {
                c.heap = advice(key, None);
                let fix = c.fix(lang).unwrap();
                assert!(fix != key && fix.contains("512") && !fix.contains('{'), "{lang}: {fix}");
                assert_eq!(fix.contains("Some Game"), key == "crash.heap_foreign.fix", "{lang}: {fix}");
            }
        }
        c.heap = advice("crash.heap_foreign.fix", Some("& 'x' nv-profile --mb 2048"));
        let p = build_prompt("de", &c);
        assert!(p.contains(&c.fix("en").unwrap()) && p.contains("\nCommand: & 'x' nv-profile --mb 2048\n"), "{p}");
    }

    #[test]
    fn prompt_contains_sections_and_tail_150() {
        let p = build_prompt("de", &ctx());
        assert!(p.starts_with(tr("de", "msg.crash_prompt_intro")), "{p}");
        for part in [
            "Build: abc1234",
            "Console: series-s",
            "Input mode: mnk",
            "NVIDIA GeForce RTX 4070",
            "VRAM: 12.0 GB",
            "RAM: 32 GB",
            "Exit code: -1073740791 (0xC0000409)",
            "console = series-s",
            "hdr = on",
            "[picture] frame_rate = 60",
            "larp: unhandled exception",
            tr("en", "crash.water_target.title"),
            tr("en", "crash.water_target.fix"),
        ] {
            assert!(p.contains(part), "missing {part}:\n{p}");
        }
        // the data block is English whatever the UI language
        assert_eq!(build_prompt("fr", &ctx()).split_once('\n').unwrap().1, p.split_once('\n').unwrap().1);
        assert!(p.contains("log-0051\n") && p.contains("log-0200"));
        assert!(!p.contains("log-0050"));
        assert_eq!(p.matches("log-").count(), PLAY_LOG_LINES);
        // empty parts say so
        let p = build_prompt("en", &CrashContext::default());
        assert!(p.contains("Exit code: unknown") && p.contains("(none)"), "{p}");
    }

    #[test]
    fn prompt_caps_lines_and_size() {
        let long = "x".repeat(600);
        let mut c = ctx();
        c.play_log = vec![long.clone(), "short".into()];
        c.crashes_entry = Some(format!("unix time 5, process 1\n{}", "y".repeat(700)));
        let p = build_prompt("en", &c);
        assert!(p.contains(&format!("\n{} …\n", "x".repeat(500))), "{p}");
        assert!(!p.contains(&"x".repeat(501)));
        assert!(p.contains(&format!("\n{} …\n", "y".repeat(500))));
        assert!(p.contains("\nshort\n"));
        // 150 lines of 500 characters do not fit in 64 KB: the oldest go first
        c.play_log = (1..=150).map(|i| format!("{i:04}{}", "z".repeat(700))).collect();
        let p = build_prompt("en", &c);
        assert!(p.len() <= PROMPT_MAX_BYTES, "{}", p.len());
        assert!(p.contains("\n0150zzz"), "newest line kept");
        assert!(!p.contains("\n0001zzz"), "oldest line cut");
        assert!(p.contains("Exit code: -1073740791"), "the facts stay");
        let kept = p.matches("zzz …").count();
        assert!(kept > 50 && kept < 150, "{kept}");
        assert!(p.contains(&format!("play.log (last {kept} lines)")), "the header says how many");
    }

    #[test]
    fn prompt_has_no_raw_username() {
        let (user, pc) = (crate::paths::user_name(), crate::paths::pc_name());
        assert!(!user.is_empty() && !pc.is_empty(), "the test needs USERNAME and COMPUTERNAME");
        let mut c = ctx();
        c.play_log =
            vec![format!(r"opening C:\Users\{user}\AppData\Local\larp\cache"), format!("{} on {}", user.to_uppercase(), pc.to_lowercase())];
        c.crashes_entry = Some(format!(r"at c:\users\{}\x.dll", user.to_lowercase()));
        c.settings.push(("".into(), "note".into(), format!("{pc}-{user}")));
        let p = build_prompt("en", &c).to_lowercase();
        assert!(!p.contains(&user.to_lowercase()), "{p}");
        assert!(!p.contains(&pc.to_lowercase()), "{p}");
        assert!(p.contains(r"c:\users\<user>\appdata") && p.contains("<pc>"), "{p}");
    }

    #[test]
    fn capture_reads_the_files() {
        let d = std::env::temp_dir().join(format!("larp-launcher-crash-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        let title = d.join("data").join("7952987A");
        std::fs::create_dir_all(&title).unwrap();
        std::fs::create_dir_all(d.join("logs")).unwrap();
        let log: String = (1..=400).map(|i| format!("line {i}\r\n")).collect();
        std::fs::write(d.join("logs").join("play.log"), log).unwrap();
        std::fs::write(title.join("crashes.log"), LOG_TTDB).unwrap();
        std::fs::write(title.join("settings.ini"), "a = default\n[picture]\nframe_rate = 60\nhud = default\n").unwrap();
        std::fs::write(title.join("menu_style.ini"), "console = series-s\nstream_budget = default\n").unwrap();
        std::fs::write(d.join("launcher-options.ini"), "hdr = on\nintro = off\n").unwrap();
        let hw = Hardware { vendor: Vendor::Nvidia, ..Hardware::default() };
        let c = capture(&d, &hw, Some(-2147483645), 150);
        assert_eq!(c.console, "series-s");
        assert_eq!(c.input, "auto");
        assert_eq!(c.options, vec![("console".to_string(), "series-s".to_string()), ("hdr".to_string(), "on".to_string())]);
        assert_eq!(c.settings, vec![("picture".to_string(), "frame_rate".to_string(), "60".to_string())]);
        assert_eq!(c.play_log.len(), PLAY_LOG_LINES);
        assert_eq!(c.play_log.first().unwrap(), "line 251");
        assert_eq!(c.play_log.last().unwrap(), "line 400");
        assert!(c.crashes_entry.as_deref().unwrap().contains("+0x3e42541"));
        assert_eq!(c.cause.unwrap().title_key, "crash.ttdb.title");
        assert_eq!(c.exit_code, Some(-2147483645));
        // a crashes.log entry from before the run is left out, and so is its offset
        let c = capture(&d, &hw, Some(-2147483645), 300);
        assert!(c.crashes_entry.is_none());
        assert_eq!(c.cause.unwrap().title_key, "crash.assert.title");
        // nothing there: defaults, no panic
        let c = capture(&d.join("nope"), &hw, None, 0);
        assert!(c.play_log.is_empty() && c.crashes_entry.is_none() && c.cause.is_none());
        assert_eq!(c.console, "series-x");
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn chat_sites() {
        assert_eq!(chat_url("claude"), Some("https://claude.ai/new"));
        assert_eq!(chat_url("chatgpt"), Some("https://chatgpt.com/"));
        assert_eq!(chat_url("gemini"), Some("https://gemini.google.com/app"));
        assert_eq!(chat_url("https://evil.example"), None);
        assert_eq!(chat_url(""), None);
    }
}
