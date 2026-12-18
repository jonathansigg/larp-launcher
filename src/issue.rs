//! "Problem melden": a prefilled "new issue" page of the official larp repo, opened in the
//! browser. Nothing is posted: the user reads, edits and submits it there (an account on larp's
//! server is needed; without a sign-in the server may forget a long prefilled text).
//!
//! The repo's bug template is an issue form (`.github/ISSUE_TEMPLATE/bug_report.yml`), so the
//! text goes into its fields as query parameters `field:<id>` (how Forgejo and Gitea prefill a
//! form; a `body` parameter is ignored for forms). The dropdowns (channel, console profile) and
//! the checklist are left to the user. Only offered when the larp folder's source repo is the
//! official one (`source::OFFICIAL_REPOS`): reports about a fork's build belong to that fork.

use crate::source;

/// The new-issue page of the official repo.
pub const NEW_ISSUE_URL: &str = "https://git.larpcity.xyz/larpcity/larp/issues/new";

/// The bug template of the official repo (an issue form), by its path as the server names it.
pub const BUG_TEMPLATE: &str = ".github/ISSUE_TEMPLATE/bug_report.yml";

/// The whole URL stays below this many characters (browsers and the server accept far longer ones,
/// but some shells and proxies cut at 8 KB).
pub const URL_MAX: usize = 7500;

/// Log lines the issue takes at most (`relevant_log_lines`).
pub const LOG_LINES: usize = 50;

/// The note behind a log that was cut to fit the URL (English, as the issue is).
pub const LOG_CUT_NOTE: &str = "[log cut to fit the link – the full log is in the debug package (larp-debug-*.zip), please attach it]";

/// Whether `repo` (a source repo URL) is the official larp repo
/// (`source::OFFICIAL_REPOS`), ignoring case, `.git` and a trailing `/`.
pub fn is_official_repo(repo: &str) -> bool {
    source::split_https(repo).is_ok_and(|(host, path)| {
        let url = format!("https://{host}/{path}");
        source::OFFICIAL_REPOS.iter().any(|o| url.eq_ignore_ascii_case(o))
    })
}

/// The issue as the preview dialog shows it: one text per form field (ids of `bug_report.yml`).
#[derive(serde::Serialize, serde::Deserialize, Debug, Clone, PartialEq, Eq, Default)]
#[serde(default)]
pub struct IssueFields {
    pub title: String,
    /// `version`: "Larp Version & Build Commit"
    pub version: String,
    /// `hardware`: "Hardware, Driver & OS"
    pub hardware: String,
    /// `summary`: "What Happened & Steps to Reproduce"
    pub summary: String,
    /// `settings`: "Active Settings, Env Vars & Mods"
    pub settings: String,
    /// `logs`: the log field (a text area; files are dropped onto it there)
    pub logs: String,
}

/// `s` percent-encoded for a query value: everything but the unreserved characters
/// (RFC 3986: letters, digits, `-._~`) as UTF-8 bytes in `%XX`.
pub fn encode(s: &str) -> String {
    let mut out = String::with_capacity(s.len() * 3);
    for b in s.bytes() {
        if b.is_ascii_alphanumeric() || b"-._~".contains(&b) {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

/// The URL for `f`, without any cut.
fn url_of(f: &IssueFields) -> String {
    let mut url = format!("{NEW_ISSUE_URL}?template={}", encode(BUG_TEMPLATE));
    for (key, value) in [
        ("title", &f.title),
        ("field:version", &f.version),
        ("field:hardware", &f.hardware),
        ("field:summary", &f.summary),
        ("field:settings", &f.settings),
        ("field:logs", &f.logs),
    ] {
        if !value.trim().is_empty() {
            url.push('&');
            url.push_str(key);
            url.push('=');
            url.push_str(&encode(value));
        }
    }
    url
}

/// The first `n` characters of `s`.
fn first_chars(s: &str, n: usize) -> String {
    s.chars().take(n).collect()
}

/// The new-issue URL for `f`, at most `max` characters, and whether something was cut. The log
/// loses its oldest lines first (then `LOG_CUT_NOTE` is put above it); if that is not enough the
/// settings, the summary and the hardware text are shortened, in that order.
pub fn issue_url(f: &IssueFields, max: usize) -> (String, bool) {
    let url = url_of(f);
    if url.len() <= max {
        return (url, false);
    }
    let original = f;
    let mut f = f.clone();
    // the log: drop the oldest lines while it is too long
    let lines: Vec<&str> = original.logs.lines().collect();
    let mut keep = lines.len();
    loop {
        let tail = &lines[lines.len() - keep..];
        f.logs = if tail.is_empty() { LOG_CUT_NOTE.to_string() } else { format!("{LOG_CUT_NOTE}\n{}", tail.join("\n")) };
        if url_of(&f).len() <= max || keep == 0 {
            break;
        }
        keep -= 1;
    }
    // then the other long fields, by characters
    let mut shrink = |field: fn(&mut IssueFields) -> &mut String| {
        while url_of(&f).len() > max {
            let s = field(&mut f);
            let n = s.chars().count();
            if n == 0 {
                break;
            }
            *s = first_chars(s, n.saturating_sub((n / 8).max(16)));
        }
    };
    shrink(|f| &mut f.settings);
    shrink(|f| &mut f.summary);
    shrink(|f| &mut f.hardware);
    shrink(|f| &mut f.version);
    shrink(|f| &mut f.title);
    let url = url_of(&f);
    // the parameters alone (with empty fields left out) always fit a sane `max`
    (url, true)
}

/// The issue's fields from the report's facts (`debugmode::render_report` takes the same),
/// `log` (already masked, newest last) and the exit code of a crashed run. English, as the
/// template is; the steps are left for the user to write.
pub fn draft(i: &crate::debugmode::ReportInputs, log: &[String], exit_code: Option<i32>) -> IssueFields {
    use std::fmt::Write as _;
    let unknown = |s: &str| if s.trim().is_empty() { "unknown".to_string() } else { s.trim().to_string() };
    let title = match exit_code {
        Some(c) => format!("[Bug]: larp exited with code {c} (0x{:08X})", c as u32),
        None => "[Bug]: ".to_string(),
    };
    let v = &i.versions;
    let mut version = format!("{} ({})", unknown(&v.larp), unknown(&v.build));
    if let Some(r) = &v.release {
        let _ = write!(version, " · {r}");
    }
    let _ = write!(version, "\nSource: {} · {}", unknown(&v.repo), unknown(&v.mode));
    if !v.extras.is_empty() {
        let _ = write!(version, " + {}", v.extras.join(", "));
    }
    let _ = write!(version, "\nlarp Launcher {}", unknown(&v.launcher));
    let s = &i.sys;
    let driver = if s.driver.trim().is_empty() { "unknown".to_string() } else { s.driver.trim().to_string() };
    let vram = if s.vram_gib > 0.0 { format!(" {:.0} GB", s.vram_gib) } else { String::new() };
    let hardware = format!(
        "- GPU: {}{vram}\n- Driver: {driver}\n- CPU & RAM: {} ({} threads), {:.0} GB\n- OS: {}\n- Monitor: {}\n- Resizable BAR: {}",
        unknown(&s.gpu),
        unknown(&s.cpu),
        s.cores,
        s.ram_gib,
        unknown(&s.windows),
        unknown(&s.monitor),
        unknown(&s.rebar),
    );
    let mut summary = String::from("<!-- What broke, when (startup, shader compile, world entry, after X minutes), every run? -->\n\nSteps to reproduce:\n1. \n2. \n3. \n");
    if let Some(c) = exit_code {
        let _ = write!(summary, "\nlarp exited with code {c} (0x{:08X}).", c as u32);
    }
    if let Some(m) = crate::debugmode::measured_line(i.stats.as_ref()) {
        let _ = write!(summary, "\nMeasured in this run: {m}.");
    }
    if i.device_removed {
        summary.push_str("\nThe log reports a device removal.");
    }
    summary.push_str("\n\nReported with the larp Launcher; screenshots and the full logs are in the attached debug package.");
    let mut settings = format!("Console: {} · input: {}", unknown(&i.console), unknown(&i.input));
    let env: Vec<String> = i.session.iter().flat_map(|s| s.env.iter()).map(|(k, v)| format!("{k}={v}")).collect();
    let _ = write!(settings, "\nLARP_* (debug mode): {}", if env.is_empty() { "none".to_string() } else { env.join(", ") });
    let _ = write!(settings, "\nMods: {}", if i.mods.is_empty() { "stock / no mods".to_string() } else { i.mods.join(", ") });
    IssueFields { title, version, hardware, summary, settings, logs: log.join("\n") }
}

/// Whether a play.log line is worth showing in an issue: warnings, errors, panics, device
/// removals and HRESULTs.
fn relevant(line: &str) -> bool {
    let l = line.to_ascii_lowercase();
    ["error", "warn", "panic", "fail", "removed", "dred", "0x887a", "crash", "exception", "fatal"].iter().any(|w| l.contains(w))
}

/// The last `n` relevant lines of `log` (`relevant`); when it has none, its last `n` non-empty
/// lines. Each line is capped as the crash prompt caps them.
pub fn relevant_log_lines(log: &str, n: usize) -> Vec<String> {
    let lines: Vec<&str> = log.lines().map(str::trim_end).filter(|l| !l.trim().is_empty()).collect();
    let picked: Vec<&str> = lines.iter().copied().filter(|l| relevant(l)).collect();
    let from = if picked.is_empty() { lines } else { picked };
    let start = from.len().saturating_sub(n);
    from[start..].iter().map(|l| crate::crash::cap_line(l)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fields() -> IssueFields {
        IssueFields {
            title: "[Bug]: crash at world entry".into(),
            version: "a1b2c3d · main".into(),
            hardware: "- GPU: RTX 4070".into(),
            summary: "Steps:\n1. start".into(),
            settings: "LARP_PERF_OVERLAY=1".into(),
            logs: String::new(),
        }
    }

    #[test]
    fn official_repo_only() {
        assert!(is_official_repo("https://github.com/larpcity/larp"));
        assert!(is_official_repo("https://github.com/LarpCity/Larp.git"));
        assert!(is_official_repo("https://github.com/larpcity/larp/"));
        assert!(is_official_repo("https://git.larpcity.xyz/larpcity/larp.git"));
        assert!(!is_official_repo("https://git.larpcity.xyz/someone/larp"));
        assert!(!is_official_repo("https://github.com/jonathansigg/larp"));
        assert!(!is_official_repo("https://github.com/larpcity/larp-fork"));
        assert!(!is_official_repo("https://gitlab.com/larpcity/larp"));
        assert!(!is_official_repo("http://github.com/larpcity/larp"));
        assert!(!is_official_repo(""));
    }

    #[test]
    fn encodes_everything_but_unreserved() {
        assert_eq!(encode("a-Z_0.~"), "a-Z_0.~");
        assert_eq!(encode("a b&c=d?e#f/g+h"), "a%20b%26c%3Dd%3Fe%23f%2Fg%2Bh");
        assert_eq!(encode("ä\n"), "%C3%A4%0A");
        assert_eq!(encode("[Bug]: x"), "%5BBug%5D%3A%20x");
    }

    #[test]
    fn url_names_template_and_fields() {
        let (url, cut) = issue_url(&fields(), URL_MAX);
        assert!(!cut);
        assert!(
            url.starts_with(
                "https://git.larpcity.xyz/larpcity/larp/issues/new?template=.github%2FISSUE_TEMPLATE%2Fbug_report.yml&title=%5BBug%5D"
            ),
            "{url}"
        );
        assert!(url.contains("&field:version=a1b2c3d%20%C2%B7%20main"));
        assert!(url.contains("&field:summary=Steps%3A%0A1.%20start"));
        assert!(url.contains("&field:settings=LARP_PERF_OVERLAY%3D1"));
        // an empty field is left out
        assert!(!url.contains("&field:logs="));
        // no raw character that would end or split a parameter
        let query = url.split_once('?').unwrap().1;
        assert!(!query.contains(' ') && !query.contains('#') && !query.contains('\n'));
    }

    #[test]
    fn long_log_is_cut_from_the_top_with_a_note() {
        let mut f = fields();
        f.logs = (0..2000).map(|i| format!("WARN line number {i} with some text")).collect::<Vec<_>>().join("\n");
        let (url, cut) = issue_url(&f, URL_MAX);
        assert!(cut);
        assert!(url.len() <= URL_MAX, "{}", url.len());
        assert!(url.contains(&encode(LOG_CUT_NOTE)));
        // the newest line stays, the oldest is gone
        assert!(url.contains(&encode("line number 1999 ")));
        assert!(!url.contains(&encode("line number 0 ")));
        // the other fields are whole
        assert!(url.contains("&field:settings=LARP_PERF_OVERLAY%3D1"));
    }

    #[test]
    fn other_fields_shrink_when_the_log_is_not_enough() {
        let mut f = fields();
        f.settings = "ü".repeat(5000); // 6 bytes each once encoded
        f.logs = "ERROR one".into();
        let (url, cut) = issue_url(&f, URL_MAX);
        assert!(cut);
        assert!(url.len() <= URL_MAX, "{}", url.len());
        assert!(url.contains("&title=") && url.contains("&field:version="));
        // still valid UTF-8 percent sequences: no half character
        assert!(!url.contains("%C3&") && !url.ends_with("%C3"));
    }

    #[test]
    fn draft_fills_the_template_fields() {
        let i = crate::debugmode::ReportInputs {
            sys: crate::debugmode::SysInfo { gpu: "RTX 4070".into(), vram_gib: 12.0, ram_gib: 32.0, cores: 16, ..Default::default() },
            versions: crate::debugmode::Versions {
                launcher: "0.3.2".into(),
                larp: "a1b2c3d · main".into(),
                build: "Release".into(),
                repo: "https://github.com/larpcity/larp".into(),
                mode: "release".into(),
                ..Default::default()
            },
            console: "series-x".into(),
            session: Some(crate::debugmode::Session { env: vec![("LARP_D3D12_DRED".into(), "1".into())], ..Default::default() }),
            ..Default::default()
        };
        let f = draft(&i, &["WARN x".into(), "ERROR y".into()], Some(-1073741819));
        assert_eq!(f.title, "[Bug]: larp exited with code -1073741819 (0xC0000005)");
        assert!(
            f.version.starts_with("a1b2c3d · main (Release)\nSource: https://github.com/larpcity/larp · release\nlarp Launcher 0.3.2"),
            "{}",
            f.version
        );
        assert!(f.hardware.contains("- GPU: RTX 4070 12 GB\n- Driver: unknown"));
        assert!(f.summary.contains("Steps to reproduce:\n1. ") && f.summary.contains("code -1073741819 (0xC0000005)"));
        assert!(f.settings.contains("LARP_* (debug mode): LARP_D3D12_DRED=1") && f.settings.contains("Mods: stock / no mods"));
        assert_eq!(f.logs, "WARN x\nERROR y");
        assert_eq!(draft(&i, &[], None).title, "[Bug]: ");
        // and it fits
        let (url, _) = issue_url(&f, URL_MAX);
        assert!(url.len() <= URL_MAX);
    }

    #[test]
    fn relevant_lines_prefer_warnings_and_errors() {
        let log = "info a\nWARN b\ninfo c\nERROR d\n\ninfo e\n";
        assert_eq!(relevant_log_lines(log, 50), vec!["WARN b", "ERROR d"]);
        assert_eq!(relevant_log_lines(log, 1), vec!["ERROR d"]);
        // nothing relevant: the tail
        assert_eq!(relevant_log_lines("a\nb\nc\n", 2), vec!["b", "c"]);
        assert!(relevant_log_lines("", 5).is_empty());
    }
}
