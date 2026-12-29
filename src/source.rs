//! The install source of a larp folder: where larp comes from (a GitHub release or a git
//! branch built on this PC), how that choice is stored, the BUILD files that record what is
//! installed, and the one-time migration from the old `update-from-git.ps1`.

use crate::hardware::Vendor;
use crate::i18n::tr;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::atomic::{AtomicBool, Ordering};

/// The repo larp comes from unless the user picks another: GTA HUB's read-only copy of
/// `HOME_REPO`, kept in step by its operators. Its downloads need a known sha256
/// (`modhost::storage_host`).
pub const DEFAULT_REPO: &str = "https://git.gtahub.st/github/git.larpcity.xyz--larpcity--larp";

/// larp's own Git server, where it is developed and problems are reported.
pub const HOME_REPO: &str = "https://git.larpcity.xyz/larpcity/larp";

/// larp's address until its GitHub account disappeared on 2026-12-15. Whatever still names it
/// (a stored source, a typed address, BUILD-LOCAL.txt) is read as `DEFAULT_REPO` (`moved`).
pub const OLD_REPO: &str = "https://github.com/larpcity/larp";

/// The addresses of larpcity/larp itself, its copy at GTA HUB included (the same commits and files).
pub const OFFICIAL_REPOS: [&str; 3] = [DEFAULT_REPO, HOME_REPO, OLD_REPO];

/// `repo`, or `DEFAULT_REPO` when it is larp's old address on GitHub.
pub fn moved(repo: String) -> String {
    let old = split_https(&repo).is_ok_and(|(host, path)| format!("https://{host}/{path}").eq_ignore_ascii_case(OLD_REPO));
    if old {
        DEFAULT_REPO.to_string()
    } else {
        repo
    }
}

fn moved_repo<'de, D: serde::Deserializer<'de>>(d: D) -> Result<String, D::Error> {
    String::deserialize(d).map(moved)
}

#[derive(Serialize, Deserialize, Debug, Clone, Copy, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Mode {
    Release,
    Branch,
}

/// Which release line to follow.
#[derive(Serialize, Deserialize, Debug, Clone, Copy, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Line {
    Nvidia,
    Amd,
    /// larp's Linux/Proton builds: the only line on Linux, never offered on Windows.
    Linux,
}

/// An extra branch merged into the built branch.
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Eq)]
pub struct Extra {
    #[serde(deserialize_with = "moved_repo")]
    pub repo: String,
    pub branch: String,
}

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Eq)]
#[serde(default)]
pub struct Source {
    #[serde(deserialize_with = "moved_repo")]
    pub repo: String,
    pub mode: Mode,
    pub release_tag: Option<String>,
    pub show_test: bool,
    /// None: automatic, chosen from the GPU vendor.
    pub line: Option<Line>,
    pub branch: String,
    pub extras: Vec<Extra>,
    /// None: the launcher-managed clone (`managed_build_dir`).
    pub build_dir: Option<String>,
}

impl Source {
    /// The source of a folder that has none yet: the default repo as a release. The line stays
    /// automatic, so the GPU vendor decides later.
    pub fn default_for(_vendor: Vendor) -> Source {
        Source {
            repo: DEFAULT_REPO.into(),
            mode: Mode::Release,
            release_tag: None,
            show_test: false,
            line: None,
            branch: "main".into(),
            extras: Vec::new(),
            build_dir: None,
        }
    }
}

impl Default for Source {
    fn default() -> Self {
        Source::default_for(Vendor::Other)
    }
}

/// The key of a larp folder in `LauncherState::sources`: its canonical path, lowercased.
pub fn install_key(install: &Path) -> String {
    // Canonicalize the deepest ancestor that exists and append the rest lexically, so the key
    // does not change once a missing folder is created.
    let abs = std::path::absolute(install).unwrap_or_else(|_| install.to_path_buf());
    // Windows' `absolute` resolves `..`, the others' does not
    #[cfg(not(windows))]
    let abs = abs.components().fold(PathBuf::new(), |mut p, c| {
        if c == std::path::Component::ParentDir {
            p.pop();
        } else {
            p.push(c);
        }
        p
    });
    let mut head = abs.to_string_lossy().into_owned();
    if cfg!(windows) {
        head = head.replace('/', "\\");
    }
    let mut rest: Vec<String> = Vec::new();
    let mut real = None;
    loop {
        if let Ok(c) = std::fs::canonicalize(&head) {
            real = Some(c.to_string_lossy().into_owned());
            break;
        }
        let p = PathBuf::from(&head);
        let (Some(name), Some(parent)) = (p.file_name(), p.parent()) else { break };
        rest.push(name.to_string_lossy().into_owned());
        head = parent.to_string_lossy().into_owned();
    }
    let s = real.unwrap_or(head);
    // canonicalize returns the `\\?\\` form on Windows
    let mut s = match s.strip_prefix(r"\\?\UNC\") {
        Some(unc) => format!(r"\\{unc}"),
        None => s.strip_prefix(r"\\?\").unwrap_or(&s).to_string(),
    };
    let sep = std::path::MAIN_SEPARATOR;
    let mut parts: Vec<String> = Vec::new();
    for seg in rest.into_iter().rev() {
        match seg.as_str() {
            "." => {}
            ".." => {
                parts.pop();
            }
            _ => parts.push(seg),
        }
    }
    for seg in parts {
        s = format!("{}{sep}{seg}", s.trim_end_matches(sep));
    }
    s.trim_end_matches(sep).to_lowercase()
}

/// `(host lowercased, path without a trailing `/` or `.git`)` of an `https://` URL, or the
/// error key of why it is not one.
pub(crate) fn split_https(url: &str) -> Result<(String, String), &'static str> {
    let url = url.trim();
    let scheme = "https://";
    if url.len() < scheme.len() || !url[..scheme.len()].eq_ignore_ascii_case(scheme) {
        return Err("err.repo_scheme");
    }
    let rest = &url[scheme.len()..];
    // no credentials, query, fragment, backslashes or spaces in a repo URL
    if rest.chars().any(|c| c.is_whitespace() || c.is_control() || "@?#\\".contains(c)) {
        return Err("err.repo_invalid");
    }
    let (host, path) = rest.split_once('/').ok_or("err.repo_invalid")?;
    if host.is_empty() || !host.chars().all(|c| c.is_ascii_alphanumeric() || ".-:".contains(c)) {
        return Err("err.repo_invalid");
    }
    let path = path.trim_end_matches('/');
    let path = path.strip_suffix(".git").unwrap_or(path).trim_end_matches('/');
    if path.is_empty() || path.split('/').any(|seg| seg.is_empty() || seg == "." || seg == "..") {
        return Err("err.repo_invalid");
    }
    Ok((host.to_lowercase(), path.to_string()))
}

/// Checks a repo URL for `mode` and returns it normalized (host lowercased, no `.git`, no
/// trailing `/`). Only `https://` is accepted; Release needs a project on a public site
/// (`modhost::Repo::ok`; on GitHub exactly `<owner>/<repo>`).
pub fn validate_repo(lang: &str, url: &str, mode: Mode) -> Result<String, String> {
    let (host, path) = split_https(url).map_err(|k| tr(lang, k).to_string())?;
    if mode == Mode::Release && !(crate::modhost::Repo { host: host.clone(), path: path.clone() }).ok() {
        return Err(tr(lang, "err.repo_github").to_string());
    }
    Ok(format!("https://{host}/{path}"))
}

/// A repo as the user typed it, normalized: the repo URL and the branch a GitHub
/// `/tree/<branch>` URL names.
#[derive(Serialize, Debug, Clone, PartialEq, Eq)]
pub struct RepoInput {
    pub repo: String,
    pub branch: Option<String>,
}

/// Parses a GitHub repo as typed: `owner/repo`, `github.com/owner/repo` or
/// `https://github.com/owner/repo`, each with an optional `.git`, trailing `/` or
/// `/tree/<branch>` (the branch may contain `/`). Returns `https://github.com/owner/repo`, or
/// the error key: `err.repo_github` for another host, `err.repo_scheme` for another scheme,
/// `err.repo_invalid` otherwise. The branch is not checked here (`build::branch_ok`).
pub fn parse_github_input(input: &str) -> Result<RepoInput, &'static str> {
    let input = input.trim();
    if input.is_empty() || input.chars().any(|c| c.is_whitespace() || c.is_control() || "?#\\".contains(c)) {
        return Err("err.repo_invalid");
    }
    let lower = input.to_ascii_lowercase();
    // the git forms GitHub shows (SSH, `git@github.com:owner/repo.git`) and http:// are read as
    // the https:// repo; only `git@` may carry an `@`
    let (has_scheme, rest): (bool, String) = if lower.starts_with("git@github.com:") {
        (true, input["git@".len()..].replacen(':', "/", 1))
    } else if let Some(i) = lower.find("://") {
        let scheme = &lower[..i];
        let after = &input[i + 3..];
        let after = if scheme == "ssh" && after.to_ascii_lowercase().starts_with("git@") { &after[4..] } else { after };
        let host = after.split('/').next().unwrap_or("").to_ascii_lowercase();
        let github = host == "github.com" || host == "www.github.com";
        if !github && scheme != "https" {
            return Err("err.repo_scheme");
        }
        if github && !["https", "http", "ssh", "git"].contains(&scheme) {
            return Err("err.repo_scheme");
        }
        (true, after.to_string())
    } else {
        (false, input.to_string())
    };
    if rest.contains('@') {
        return Err("err.repo_invalid");
    }
    let rest = rest.trim_end_matches('/');
    let first = rest.split('/').next().unwrap_or("");
    let first_lc = first.to_ascii_lowercase();
    // `owner/repo` has no host; a first part with a dot or a port is one
    let path = if has_scheme || first.contains('.') || first.contains(':') {
        if first_lc != "github.com" && first_lc != "www.github.com" {
            return Err("err.repo_github");
        }
        rest[first.len()..].trim_start_matches('/')
    } else {
        rest
    };
    let segs: Vec<&str> = path.split('/').collect();
    if segs.len() < 2 || segs.iter().any(|s| s.is_empty()) {
        return Err("err.repo_invalid");
    }
    let owner = segs[0];
    let repo = segs[1].strip_suffix(".git").unwrap_or(segs[1]);
    let owner_ok = owner.chars().all(|c| c.is_ascii_alphanumeric() || c == '-');
    let repo_ok = !repo.is_empty() && repo != "." && repo != ".." && repo.chars().all(|c| c.is_ascii_alphanumeric() || "-._".contains(c));
    if !owner_ok || !repo_ok {
        return Err("err.repo_invalid");
    }
    let branch = match &segs[2..] {
        [] => None,
        ["tree", b @ ..] if !b.is_empty() => Some(b.join("/")),
        _ => return Err("err.repo_invalid"),
    };
    Ok(RepoInput { repo: format!("https://github.com/{owner}/{repo}"), branch })
}

/// A repo field's text for `mode`: a GitHub repo in any form `parse_github_input` reads, or
/// the address of a project on another site as `validate_repo` takes it: also without `https://`,
/// in the form for SSH (`git@host:path`), and the page of a branch there (Gitea's
/// `/src/branch/<branch>`, GitLab's `/-/tree/<branch>`). larp's old address becomes its new one.
pub fn normalize_repo(lang: &str, input: &str, mode: Mode) -> Result<RepoInput, String> {
    match parse_github_input(input) {
        Ok(r) => Ok(RepoInput { repo: moved(r.repo), ..r }),
        Err("err.repo_github" | "err.repo_scheme" | "err.repo_invalid") if !names_github(input) => {
            let (url, branch) = other_host_url(input);
            validate_repo(lang, &url, mode).map(|repo| RepoInput { repo, branch })
        }
        Err("err.repo_github") => Err(tr(lang, "err.repo_invalid").to_string()),
        Err(k) => Err(tr(lang, k).to_string()),
    }
}

/// Whether the host a typed address names is GitHub's.
fn names_github(input: &str) -> bool {
    let rest = input.trim().to_ascii_lowercase();
    let rest = rest.split_once("://").map_or(rest.as_str(), |(_, r)| r);
    let host = rest.split(['/', ':']).next().unwrap_or("");
    let host = host.rsplit('@').next().unwrap_or("");
    matches!(host, "github.com" | "www.github.com")
}

/// The `https://` address of a project on a site other than GitHub, and the branch whose page it
/// is. What is no such address comes back as it was (`validate_repo` refuses it).
fn other_host_url(input: &str) -> (String, Option<String>) {
    let input = input.trim();
    let ssh = input
        .strip_prefix("git@")
        .and_then(|r| r.split_once(':'))
        .or_else(|| input.strip_prefix("ssh://git@").and_then(|r| r.split_once('/')));
    let url = match ssh {
        Some((host, path)) => format!("https://{host}/{path}"),
        // a first part with a dot is a host
        None if !input.contains("://") && input.split_once('/').is_some_and(|(h, _)| h.contains('.') && !h.contains(':')) => {
            format!("https://{input}")
        }
        None => input.to_string(),
    };
    for page in ["/src/branch/", "/-/tree/"] {
        if let Some((repo, branch)) = url.split_once(page) {
            let branch = branch.trim_end_matches('/');
            return (repo.to_string(), (!branch.is_empty()).then(|| branch.to_string()));
        }
    }
    (url, None)
}

/// `extras` without repeats: an extra with the same repo (case ignored, as GitHub does) and
/// branch as an earlier one is dropped, so adding a listed branch again changes nothing.
pub fn dedup_extras(extras: Vec<Extra>) -> Vec<Extra> {
    let mut out: Vec<Extra> = Vec::with_capacity(extras.len());
    for x in extras {
        if !out.iter().any(|y| y.repo.eq_ignore_ascii_case(&x.repo) && y.branch == x.branch) {
            out.push(x);
        }
    }
    out
}

/// The repo is larpcity/larp, the project the launcher is built for, on its own server, on
/// GitHub or as GTA HUB's copy (any form `normalize_repo` reads, case ignored). Another repo (a fork) may not fit the launcher's mods and settings, so
/// the Source card asks before it is changed and marks it while it is in use.
pub fn is_official_repo(repo: &str) -> bool {
    normalize_repo("en", repo, Mode::Branch).is_ok_and(|r| OFFICIAL_REPOS.iter().any(|o| r.repo.eq_ignore_ascii_case(o)))
}

/// The page of `branch` in a `repo` on GitHub (`/tree/<branch>`) or on larp's own server
/// or GTA HUB (`/src/branch/<branch>`); None for another host or an empty branch. `%` and `#` in the name
/// are escaped.
pub fn branch_url(repo: &str, branch: &str) -> Option<String> {
    let (host, path) = split_https(repo).ok()?;
    let page = match host.as_str() {
        "github.com" => "tree",
        "git.larpcity.xyz" | "git.gtahub.st" => "src/branch",
        _ => return None,
    };
    if branch.is_empty() || path.split('/').count() != 2 {
        return None;
    }
    let branch = branch.replace('%', "%25").replace('#', "%23");
    Some(format!("https://{host}/{path}/{page}/{branch}"))
}

/// The stored branch source differs from what the installed local build was built from (repo,
/// branch, or the extra branches asked for), so a new build is needed for it to take effect.
/// False in Release mode, without a local build, and for parts an older BUILD-LOCAL.txt does
/// not record.
pub fn needs_rebuild(src: &Source, local: Option<&LocalBuild>) -> bool {
    let Some(local) = local else { return false };
    if src.mode != Mode::Branch {
        return false;
    }
    let same_repo = |a: &str, b: &str| {
        let n = |u: &str| normalize_repo("en", u, Mode::Branch).map(|r| r.repo).unwrap_or_else(|_| u.trim().to_string());
        n(a).eq_ignore_ascii_case(&n(b))
    };
    if local.repo.as_deref().is_some_and(|r| !same_repo(r, &src.repo)) {
        return true;
    }
    if local.branch.as_deref().is_some_and(|b| b != src.branch) {
        return true;
    }
    let Some(wanted) = &local.wanted else { return false };
    let covers =
        |a: &[(String, String)], b: &[(String, String)]| a.iter().all(|(r, br)| b.iter().any(|(r2, br2)| br == br2 && same_repo(r, r2)));
    let now: Vec<(String, String)> = src.extras.iter().map(|x| (x.repo.clone(), x.branch.clone())).collect();
    !(covers(&now, wanted) && covers(wanted, &now))
}

/// `<base>\<first 12 hex of sha256(normalized repo url, lowercased)>`.
pub fn managed_build_dir_in(base: &Path, repo: &str) -> PathBuf {
    let normalized = match split_https(repo) {
        Ok((host, path)) => format!("https://{host}/{path}"),
        Err(_) => repo.trim().trim_end_matches('/').to_string(),
    };
    let digest = Sha256::digest(normalized.to_lowercase().as_bytes());
    let hex: String = digest.iter().map(|b| format!("{b:02x}")).collect();
    base.join(&hex[..12])
}

/// The folder in `base` for `repo`. A clone made from another address of larp stays in use: it has
/// the same commits, and a new one costs a long download and a full build.
fn managed_build_dir_at(base: &Path, repo: &str) -> PathBuf {
    let dir = managed_build_dir_in(base, repo);
    if !dir.exists() && is_official_repo(repo) {
        if let Some(other) = OFFICIAL_REPOS.iter().map(|r| managed_build_dir_in(base, r)).find(|d| d.is_dir()) {
            return other;
        }
    }
    dir
}

/// The launcher-managed clone of `repo`: `%LOCALAPPDATA%\larp-launcher\build\<hash>`.
pub fn managed_build_dir(repo: &str) -> PathBuf {
    let local = std::env::var_os("LOCALAPPDATA").filter(|v| !v.is_empty()).map(PathBuf::from).unwrap_or_else(std::env::temp_dir);
    managed_build_dir_at(&local.join("larp-launcher").join("build"), repo)
}

fn strip_bom(text: &str) -> &str {
    text.trim_start_matches('\u{feff}')
}

/// The value of `<key><value>` on any line.
fn line_value<'a>(text: &'a str, key: &str) -> Option<&'a str> {
    text.lines().find_map(|l| l.strip_prefix(key)).map(str::trim).filter(|v| !v.is_empty())
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReleaseBuild {
    /// e.g. "v1.2.3"
    pub tag: String,
    pub commit: Option<String>,
}

/// Reads `BUILD.txt` of a release: the tag from the first line (`LARP v1.2.3 (...)`) and the
/// `Commit:` line.
pub fn parse_build_txt(text: &str) -> Option<ReleaseBuild> {
    let text = strip_bom(text);
    let first = text.lines().find(|l| !l.trim().is_empty())?;
    let tag = first.split_whitespace().take(3).find(|t| {
        let mut c = t.chars();
        c.next() == Some('v')
            && c.next().is_some_and(|d| d.is_ascii_digit())
            && t.chars().all(|c| c.is_ascii_alphanumeric() || ".-+".contains(c))
    })?;
    let commit = line_value(text, "Commit:").filter(|c| c.len() >= 7 && c.chars().all(|c| c.is_ascii_hexdigit())).map(str::to_string);
    Some(ReleaseBuild { tag: tag.to_string(), commit })
}

#[derive(Serialize, Debug, Clone, PartialEq, Eq, Default)]
pub struct LocalBuild {
    pub short: String,
    pub subject: String,
    pub commit: Option<String>,
    pub repo: Option<String>,
    pub branch: Option<String>,
    /// Full tip of the built branch that was merged into.
    pub base: Option<String>,
    /// (repo, branch, tip) of every extra branch actually merged.
    pub extras: Vec<(String, String, String)>,
    /// (repo, branch) of every extra branch the build was asked to merge (also those already
    /// in the branch or skipped); None in a BUILD-LOCAL.txt from before it was recorded.
    pub wanted: Option<Vec<(String, String)>>,
    /// Extra branches `prepare` built without because their fetch or merge failed. Only a
    /// result of the build at hand: never written to BUILD-LOCAL.txt or sent to the UI.
    #[serde(skip)]
    pub skipped: Vec<String>,
}

/// Reads `BUILD-LOCAL.txt`, in the new format or the old script's (first line only).
pub fn parse_build_local(text: &str) -> Option<LocalBuild> {
    let text = strip_bom(text);
    let first = text.lines().next()?.strip_prefix(FIRST_LINE.trim_end())?.trim();
    let (short, subject) = match first.split_once(char::is_whitespace) {
        Some((s, rest)) => (s, rest.trim()),
        None => (first, ""),
    };
    let value = |key| line_value(text, key).map(str::to_string);
    let extras = text
        .lines()
        .filter_map(|l| l.strip_prefix("Extra:"))
        .filter_map(|l| {
            let mut p = l.split_whitespace();
            Some((moved(p.next()?.to_string()), p.next()?.to_string(), p.next()?.to_string()))
        })
        .collect();
    let wanted_lines: Vec<&str> = text.lines().filter_map(|l| l.strip_prefix("Wanted:")).map(str::trim).collect();
    let wanted = (!wanted_lines.is_empty()).then(|| {
        wanted_lines
            .iter()
            .filter_map(|l| {
                let mut p = l.split_whitespace();
                Some((moved(p.next()?.to_string()), p.next()?.to_string()))
            })
            .collect()
    });
    Some(LocalBuild {
        short: short.to_string(),
        subject: subject.to_string(),
        commit: value("Commit:"),
        repo: value("Repo:").map(moved),
        branch: value("Branch:"),
        base: value("Base:"),
        extras,
        wanted,
        skipped: Vec::new(),
    })
}

/// The first line of BUILD-LOCAL.txt, which the build pill reads.
const FIRST_LINE: &str = "Gebaut aus git: ";

/// The text of `BUILD-LOCAL.txt`: UTF-8 BOM, CRLF line ends, as the old script wrote it.
pub fn format_build_local(b: &LocalBuild, built_at: &str) -> String {
    let mut lines = vec![format!("{FIRST_LINE}{} {}", b.short, b.subject).trim_end().to_string()];
    for (key, v) in [("Commit", &b.commit), ("Repo", &b.repo), ("Branch", &b.branch), ("Base", &b.base)] {
        if let Some(v) = v {
            lines.push(format!("{key}: {v}"));
        }
    }
    for (repo, branch, tip) in &b.extras {
        lines.push(format!("Extra: {repo} {branch} {tip}"));
    }
    if let Some(wanted) = &b.wanted {
        // `Wanted: -` records that no extra branch was asked for
        if wanted.is_empty() {
            lines.push("Wanted: -".to_string());
        }
        for (repo, branch) in wanted {
            lines.push(format!("Wanted: {repo} {branch}"));
        }
    }
    lines.push(format!("Am: {built_at}"));
    let mut out = String::from('\u{feff}');
    for l in lines {
        out.push_str(&l);
        out.push_str("\r\n");
    }
    out
}

/// How the launcher talks to git. Task 4 (the build) reuses this.
pub trait Git {
    /// Runs `git <args>` in `dir`; the trimmed stdout, or the error text.
    fn run(&self, dir: &Path, args: &[&str]) -> Result<String, String>;

    /// Like `run`, and on success also hands git's stderr lines (its messages, such as
    /// warnings about commits left behind) to `on_line`.
    fn run_logged(&self, dir: &Path, args: &[&str], on_line: &dyn Fn(&str)) -> Result<String, String> {
        let _ = on_line;
        self.run(dir, args)
    }

    /// A network command (`clone`, `fetch`) of a build: it ends early, as an Err, when `cancel`
    /// is set. The real git also kills a transfer that stalls (see `git_command`). The default,
    /// for test doubles, checks `cancel` once and runs `run`.
    fn run_net(&self, dir: &Path, args: &[&str], cancel: &AtomicBool) -> Result<String, String> {
        if cancel.load(Ordering::SeqCst) {
            return Err(NET_CANCELLED.to_string());
        }
        self.run(dir, args)
    }

    /// Like `run`, but git's messages are in the C locale (English): for a call whose error
    /// text is read (`build::broken_managed`). Every other parse uses a plumbing or porcelain
    /// format, which no locale changes.
    fn run_c(&self, dir: &Path, args: &[&str]) -> Result<String, String> {
        self.run(dir, args)
    }
}

/// The locale git's messages follow for a UI language (Git for Windows translates them when its
/// translations are installed).
pub fn git_locale(lang: &str) -> &'static str {
    match lang {
        "de" => "de_DE.UTF-8",
        "de-CH" => "de_CH.UTF-8",
        "fr" => "fr_FR.UTF-8",
        "es" => "es_ES.UTF-8",
        "pt-BR" => "pt_BR.UTF-8",
        _ => "en_US.UTF-8",
    }
}

/// The locale-neutral locale: git's messages in English.
const C_LOCALE: &str = "C";

/// The error text of a network command that `cancel` stopped (`Git::run_net`).
pub const NET_CANCELLED: &str = "cancelled";

/// The git child process for `args` in `dir`, with `LANG`, `LC_ALL` and `LANGUAGE` set to
/// `locale`. A transfer slower than 1000 bytes/s for 60 s is aborted by git itself, so a
/// stalled network cannot hold a clone, fetch or ls-remote forever.
fn git_command(dir: &Path, args: &[&str], locale: &str) -> std::process::Command {
    let mut cmd = crate::procs::command("git");
    cmd.args(["-c", "core.quotepath=off", "-c", "http.lowSpeedLimit=1000", "-c", "http.lowSpeedTime=60"])
        .args(args)
        .current_dir(dir)
        .env("GIT_TERMINAL_PROMPT", "0")
        .env("LANG", locale)
        .env("LC_ALL", locale)
        .env("LANGUAGE", locale)
        .stdin(Stdio::null());
    cmd
}

#[cfg(test)]
pub(crate) fn git_command_for_test(dir: &Path, args: &[&str], locale: &str) -> std::process::Command {
    git_command(dir, args, locale)
}

/// git in the C locale (tests, and where no UI language is at hand).
pub struct SystemGit;

/// git with its messages in the UI language (`lang`); `run_c` stays in the C locale.
pub struct UiGit<'a>(pub &'a str);

impl Git for UiGit<'_> {
    fn run(&self, dir: &Path, args: &[&str]) -> Result<String, String> {
        SystemGit::output(dir, args, git_locale(self.0)).map(|(out, _)| out)
    }

    fn run_logged(&self, dir: &Path, args: &[&str], on_line: &dyn Fn(&str)) -> Result<String, String> {
        SystemGit::logged(dir, args, git_locale(self.0), on_line)
    }

    fn run_c(&self, dir: &Path, args: &[&str]) -> Result<String, String> {
        SystemGit.run(dir, args)
    }

    fn run_net(&self, dir: &Path, args: &[&str], cancel: &AtomicBool) -> Result<String, String> {
        SystemGit::net(dir, args, git_locale(self.0), cancel)
    }
}

impl SystemGit {
    /// `args` as a streamed child process that `cancel` kills (with its children); git's output
    /// lines are kept for the error text (and are the Ok text).
    fn net(dir: &Path, args: &[&str], locale: &str, cancel: &AtomicBool) -> Result<String, String> {
        let lines = std::cell::RefCell::new(Vec::<String>::new());
        let r = crate::procs::run_streamed(git_command(dir, args, locale), &|l| lines.borrow_mut().push(l.to_string()), cancel);
        let text = lines
            .into_inner()
            .join(
                "
",
            )
            .trim()
            .to_string();
        match r {
            Ok(()) => Ok(text),
            Err(crate::procs::RunEnd::Cancelled) => Err(NET_CANCELLED.to_string()),
            Err(crate::procs::RunEnd::Spawn(e)) => Err(e),
            Err(crate::procs::RunEnd::Code(c)) if text.is_empty() => {
                Err(format!("git exited with {}", c.map_or("?".to_string(), |c| c.to_string())))
            }
            Err(crate::procs::RunEnd::Code(_)) => Err(text),
        }
    }

    /// (stdout, stderr), both trimmed, or the error text.
    fn output(dir: &Path, args: &[&str], locale: &str) -> Result<(String, String), String> {
        let out = git_command(dir, args, locale).output().map_err(|e| e.to_string())?;
        let stdout = String::from_utf8_lossy(&out.stdout).trim().to_string();
        let stderr = String::from_utf8_lossy(&out.stderr).trim().to_string();
        if out.status.success() {
            return Ok((stdout, stderr));
        }
        Err(if !stderr.is_empty() {
            stderr
        } else if !stdout.is_empty() {
            stdout
        } else {
            format!("git exited with {}", out.status)
        })
    }

    /// `output`, handing git's stderr lines to `on_line` on success.
    fn logged(dir: &Path, args: &[&str], locale: &str, on_line: &dyn Fn(&str)) -> Result<String, String> {
        let (out, err) = SystemGit::output(dir, args, locale)?;
        for line in err.lines().map(str::trim_end).filter(|l| !l.trim().is_empty()) {
            on_line(line);
        }
        Ok(out)
    }
}

impl Git for SystemGit {
    fn run(&self, dir: &Path, args: &[&str]) -> Result<String, String> {
        SystemGit::output(dir, args, C_LOCALE).map(|(out, _)| out)
    }

    fn run_logged(&self, dir: &Path, args: &[&str], on_line: &dyn Fn(&str)) -> Result<String, String> {
        SystemGit::logged(dir, args, C_LOCALE, on_line)
    }

    fn run_net(&self, dir: &Path, args: &[&str], cancel: &AtomicBool) -> Result<String, String> {
        SystemGit::net(dir, args, C_LOCALE, cancel)
    }
}

/// The source for an install that has none yet. See the spec's migration rule.
pub fn migrate(lang: &str, install: &Path, git: &dyn Git, vendor: Vendor) -> Source {
    let base = Source::default_for(vendor);
    match migrate_branch(lang, install, git) {
        Some(branch) => Source { mode: Mode::Branch, ..branch },
        None => {
            let tag =
                std::fs::read(install.join("BUILD.txt")).ok().and_then(|b| parse_build_txt(&String::from_utf8_lossy(&b))).map(|b| b.tag);
            Source { release_tag: tag, ..base }
        }
    }
}

/// The value of a `$name = '...'` line of the old script.
fn script_var(script: &str, name: &str) -> Option<String> {
    script.lines().find_map(|line| {
        let rest = line.trim().strip_prefix(name)?.trim_start().strip_prefix('=')?;
        let rest = rest.trim_start().strip_prefix('\'')?;
        Some(rest[..rest.find('\'')?].to_string())
    })
}

/// A remote URL as an `https://` repo URL: `https://` as is, GitHub's `git@github.com:o/r` and
/// `ssh://git@github.com/o/r` forms converted. None for anything else.
fn remote_to_https(lang: &str, url: &str) -> Option<String> {
    let url = url.trim();
    let converted = url
        .strip_prefix("git@github.com:")
        .or_else(|| url.strip_prefix("ssh://git@github.com/"))
        .map(|p| format!("https://github.com/{p}"));
    validate_repo(lang, converted.as_deref().unwrap_or(url), Mode::Branch).ok()
}

/// The Branch source of an install that the old script built, if it is one.
fn migrate_branch(lang: &str, install: &Path, git: &dyn Git) -> Option<Source> {
    let script = std::fs::read(install.join("bin").join("update-from-git.ps1")).ok()?;
    let script = String::from_utf8_lossy(&script);
    let src = build_src(strip_bom(&script)).filter(|s| !s.trim().is_empty())?;
    let dir = Path::new(&src);
    if !dir.is_dir() || !install.join("BUILD-LOCAL.txt").is_file() {
        return None;
    }
    if git.run(dir, &["rev-parse", "--is-inside-work-tree"]).ok()?.trim() != "true" {
        return None;
    }
    let repo = remote_to_https(lang, &git.run(dir, &["remote", "get-url", "origin"]).ok()?)?;
    let extras = script_var(strip_bom(&script), "$fix")
        .filter(|f| !f.starts_with('-'))
        .and_then(|fix| {
            // the remote the branch tracks; its name may itself contain a `/`
            let remote = git.run(dir, &["config", &format!("branch.{fix}.remote")]).ok()?;
            let remote = remote.trim();
            if remote.is_empty() || remote == "." || remote.starts_with('-') {
                return None;
            }
            let url = remote_to_https(lang, &git.run(dir, &["remote", "get-url", remote]).ok()?)?;
            Some(Extra { repo: url, branch: fix })
        })
        .into_iter()
        .collect();
    Some(Source { repo, branch: "main".into(), extras, build_dir: Some(src), ..Source::default() })
}

/// `(base, extra tips)` from the parents of the merge commit `short`.
pub fn tips_from_merge(git: &dyn Git, build_dir: &Path, short: &str) -> Option<(String, Vec<String>)> {
    if short.is_empty() || short.starts_with('-') {
        return None;
    }
    let out = git.run(build_dir, &["rev-list", "--parents", "-n1", short]).ok()?;
    let mut parts = out.split_whitespace().skip(1).map(str::to_string);
    let base = parts.next()?;
    let extras: Vec<String> = parts.collect();
    (!extras.is_empty()).then_some((base, extras))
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
    match parse_build_local(&String::from_utf8_lossy(&bytes)) {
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

/// Reads the `$src = '...'` line of update-from-git.ps1.
pub fn build_src(update_script: &str) -> Option<String> {
    update_script.lines().find_map(|line| {
        let rest = line.trim().strip_prefix("$src")?.trim_start();
        let rest = rest.strip_prefix('=')?.trim_start();
        let rest = rest.strip_prefix('\'')?;
        let end = rest.find('\'')?;
        Some(rest[..end].to_string())
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::paths::{set_source, source_for, LauncherState};
    use std::cell::RefCell;
    use std::collections::HashMap;
    use std::fs;

    const BUILD_TXT: &str = include_str!("../tests/fixtures/BUILD.txt");
    const BUILD_LOCAL_OLD: &str = include_str!("../tests/fixtures/BUILD-LOCAL-old.txt");
    const SCRIPT: &str = include_str!("../tests/fixtures/update-from-git.ps1");

    const FIX: &str = "fix/ultrawide-cinematic-bars";

    /// Canned git answers by the joined arguments; unknown commands fail. Records the calls.
    struct FakeGit {
        answers: HashMap<String, Result<String, String>>,
        calls: RefCell<Vec<String>>,
    }

    impl FakeGit {
        fn new(answers: &[(&str, Result<&str, &str>)]) -> FakeGit {
            FakeGit {
                answers: answers.iter().map(|(k, v)| (k.to_string(), v.map(str::to_string).map_err(str::to_string))).collect(),
                calls: RefCell::new(Vec::new()),
            }
        }
    }

    impl Git for FakeGit {
        fn run(&self, _dir: &Path, args: &[&str]) -> Result<String, String> {
            let key = args.join(" ");
            self.calls.borrow_mut().push(key.clone());
            self.answers.get(&key).cloned().unwrap_or_else(|| Err(format!("fatal: unexpected {key}")))
        }
    }

    fn daily_git() -> FakeGit {
        FakeGit::new(&[
            ("rev-parse --is-inside-work-tree", Ok("true")),
            ("remote get-url origin", Ok("https://github.com/larpcity/larp.git")),
            (&format!("config branch.{FIX}.remote"), Ok("fork")),
            ("remote get-url fork", Ok("https://github.com/jonathansigg/larp.git")),
        ])
    }

    fn temp(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("larp-launcher-source-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    /// An install with the old script and BUILD-LOCAL.txt; its `$src` points at a real folder.
    fn migrated_install(name: &str) -> (PathBuf, PathBuf) {
        let root = temp(name);
        let install = root.join("install");
        let build = root.join("larp-daily");
        std::fs::create_dir_all(install.join("bin")).unwrap();
        std::fs::create_dir_all(&build).unwrap();
        let script = SCRIPT.replace(r"C:\Users\example\source\larp-daily", &build.to_string_lossy());
        std::fs::write(install.join("bin").join("update-from-git.ps1"), script).unwrap();
        std::fs::write(install.join("BUILD-LOCAL.txt"), BUILD_LOCAL_OLD).unwrap();
        (install, build)
    }

    #[test]
    fn validate_repo_rules() {
        assert_eq!(
            validate_repo("en", "https://github.com/larpcity/larp.git/", Mode::Release).unwrap(),
            "https://github.com/larpcity/larp"
        );
        assert_eq!(validate_repo("en", "  https://github.com/larpcity/larp  ", Mode::Branch).unwrap(), "https://github.com/larpcity/larp");
        for bad in [
            "http://github.com/larpcity/larp",
            "git@github.com:larpcity/larp.git",
            "file:///C:/repo",
            "ssh://git@github.com/larpcity/larp",
            "https://user:pw@github.com/larpcity/larp",
            "https://github.com/larpcity/larp?x=1",
            "",
        ] {
            for mode in [Mode::Release, Mode::Branch] {
                assert!(validate_repo("en", bad, mode).is_err(), "{bad} {mode:?}");
            }
        }
        assert_eq!(validate_repo("en", "https://gitlab.com/a/b", Mode::Branch).unwrap(), "https://gitlab.com/a/b");
        assert_eq!(
            validate_repo("en", "https://git.larpcity.xyz/larpcity/larp.git", Mode::Release).unwrap(),
            "https://git.larpcity.xyz/larpcity/larp"
        );
        // releases are read from public sites only
        for bad in ["https://192.168.1.2/a/b", "https://localhost/a/b", "https://nas.local/a/b", "https://gitlab.com:8443/a/b"] {
            assert!(validate_repo("en", bad, Mode::Release).is_err(), "{bad}");
        }
        // a GitHub URL for Release needs exactly owner/repo
        assert!(validate_repo("en", "https://github.com/larpcity", Mode::Release).is_err());
        assert!(validate_repo("en", "https://github.com/a/b/tree/main", Mode::Release).is_err());
        // the error is translated
        assert_ne!(
            validate_repo("de", "http://x/y", Mode::Branch).unwrap_err(),
            validate_repo("en", "http://x/y", Mode::Branch).unwrap_err()
        );
    }

    #[test]
    fn github_input_forms() {
        let ok = |s: &str| parse_github_input(s).unwrap();
        let plain = RepoInput { repo: "https://github.com/larpcity/larp".into(), branch: None };
        for s in [
            "larpcity/larp",
            " larpcity/larp/ ",
            "larpcity/larp.git",
            "github.com/larpcity/larp",
            "www.GitHub.com/larpcity/larp",
            "https://github.com/larpcity/larp",
            "HTTPS://github.com/larpcity/larp/",
            "https://github.com/larpcity/larp.git",
            "https://github.com/larpcity/larp.git/",
            "http://github.com/larpcity/larp",
            "http://www.github.com/larpcity/larp.git",
            "git@github.com:larpcity/larp.git",
            "GIT@GitHub.com:larpcity/larp",
            "ssh://git@github.com/larpcity/larp.git",
            "git://github.com/larpcity/larp",
        ] {
            assert_eq!(ok(s), plain, "{s}");
        }
        let tree = |b: &str| RepoInput { repo: "https://github.com/a-b/my.repo_1".into(), branch: Some(b.into()) };
        assert_eq!(ok("https://github.com/a-b/my.repo_1/tree/main"), tree("main"));
        assert_eq!(ok("https://github.com/a-b/my.repo_1/tree/feat/x/y/"), tree("feat/x/y"));
        assert_eq!(ok("github.com/a-b/my.repo_1.git/tree/fix-1.2"), tree("fix-1.2"));
        assert_eq!(ok("a-b/my.repo_1/tree/feat/z"), tree("feat/z"));
        // other hosts, schemes and shapes
        for (bad, key) in [
            ("https://gitlab.com/a/b", "err.repo_github"),
            ("gitlab.com/a/b", "err.repo_github"),
            ("https://github.com.evil.com/a/b", "err.repo_github"),
            ("https://github.com:8443/a/b", "err.repo_github"),
            ("http://gitlab.com/a/b", "err.repo_scheme"),
            ("ssh://git@gitlab.com/a/b", "err.repo_scheme"),
            ("ftp://github.com/a/b", "err.repo_scheme"),
            ("file:///C:/repo", "err.repo_scheme"),
            ("git@gitlab.com:a/b.git", "err.repo_invalid"),
            ("me@github.com:a/b.git", "err.repo_invalid"),
            ("https://user:pw@github.com/a/b", "err.repo_invalid"),
            ("https://github.com/a/b?tab=x", "err.repo_invalid"),
            ("https://github.com/a/b#readme", "err.repo_invalid"),
            ("https://github.com/a", "err.repo_invalid"),
            ("https://github.com/a/b/tree", "err.repo_invalid"),
            ("https://github.com/a/b/tree/", "err.repo_invalid"),
            ("https://github.com/a/b/commits/main", "err.repo_invalid"),
            ("https://github.com/a//b", "err.repo_invalid"),
            ("a/..", "err.repo_invalid"),
            ("a_b/c", "err.repo_invalid"),
            ("a/b c", "err.repo_invalid"),
            ("larp", "err.repo_invalid"),
            ("", "err.repo_invalid"),
        ] {
            assert_eq!(parse_github_input(bad), Err(key), "{bad}");
        }
    }

    #[test]
    fn normalize_repo_per_mode() {
        let n = |s: &str, m| normalize_repo("en", s, m);
        assert_eq!(n("larpcity/larp", Mode::Release).unwrap().repo, DEFAULT_REPO);
        let t = n("https://github.com/a/b/tree/x/y", Mode::Branch).unwrap();
        assert_eq!((t.repo.as_str(), t.branch.as_deref()), ("https://github.com/a/b", Some("x/y")));
        // other sites: for a branch and for releases
        assert_eq!(n("https://GitLab.com/a/b.git", Mode::Branch).unwrap().repo, "https://gitlab.com/a/b");
        for s in [
            "https://git.larpcity.xyz/larpcity/larp.git",
            "git.larpcity.xyz/larpcity/larp",
            "git@git.larpcity.xyz:larpcity/larp.git",
            "ssh://git@git.larpcity.xyz/larpcity/larp.git",
            " https://git.larpcity.xyz/larpcity/larp/ ",
        ] {
            for m in [Mode::Branch, Mode::Release] {
                assert_eq!(n(s, m).unwrap(), RepoInput { repo: "https://git.larpcity.xyz/larpcity/larp".into(), branch: None }, "{s}");
            }
        }
        let t = n("https://git.larpcity.xyz/larpcity/larp/src/branch/fix/x", Mode::Branch).unwrap();
        assert_eq!((t.repo.as_str(), t.branch.as_deref()), ("https://git.larpcity.xyz/larpcity/larp", Some("fix/x")));
        let t = n("https://gitlab.com/a/b/-/tree/fix/x", Mode::Branch).unwrap();
        assert_eq!((t.repo.as_str(), t.branch.as_deref()), ("https://gitlab.com/a/b", Some("fix/x")));
        for bad in [
            "https://user:pw@git.larpcity.xyz/a/b",
            "https://github.com/a/b/commits/main",
            "https://github.com/a",
            "git.larpcity.xyz",
            "ftp://git.larpcity.xyz/a/b",
        ] {
            for m in [Mode::Branch, Mode::Release] {
                assert!(n(bad, m).is_err(), "{bad}");
            }
        }
        assert!(n("http://gitlab.com/a/b", Mode::Branch).is_err());
        assert_eq!(n("git@github.com:a/b.git", Mode::Release).unwrap().repo, "https://github.com/a/b");
        assert_ne!(n("larp", Mode::Branch).unwrap_err(), normalize_repo("de", "larp", Mode::Branch).unwrap_err());
    }

    #[test]
    fn extras_added_twice_are_kept_once() {
        let x = |r: &str, b: &str| Extra { repo: r.into(), branch: b.into() };
        let listed = vec![x("https://github.com/a/b", "one"), x("https://github.com/a/b", "two")];
        // adding a listed branch again, also spelled with other case in the repo, and the same
        // new branch twice in one go
        let mut added = listed.clone();
        added.extend([
            x("https://github.com/a/b", "one"),
            x("https://github.com/A/B", "two"),
            x("https://github.com/a/b", "three"),
            x("https://github.com/a/b", "three"),
            x("https://github.com/c/d", "one"),
            x("https://github.com/a/b", "One"),
        ]);
        assert_eq!(
            dedup_extras(added),
            vec![
                x("https://github.com/a/b", "one"),
                x("https://github.com/a/b", "two"),
                x("https://github.com/a/b", "three"),
                x("https://github.com/c/d", "one"),
                x("https://github.com/a/b", "One"),
            ]
        );
        assert_eq!(dedup_extras(listed.clone()), listed);
    }

    #[test]
    fn larps_old_address_is_read_as_the_new_one() {
        for r in [OLD_REPO, "https://github.com/LarpCity/Larp.git", "https://github.com/larpcity/larp/"] {
            assert_eq!(moved(r.into()), DEFAULT_REPO, "{r}");
        }
        // who chose larp's own server keeps it
        for r in [DEFAULT_REPO, HOME_REPO, "https://github.com/jonathansigg/larp", "https://github.com/larpcity/larp-fork", "", "larp"] {
            assert_eq!(moved(r.into()), r);
        }
        // a source stored by an older launcher, with an extra branch of larp and one of a fork
        let stored = format!(
            r#"{{"repo":"{OLD_REPO}","mode":"branch","branch":"main","extras":[{{"repo":"{OLD_REPO}","branch":"a"}},{{"repo":"https://github.com/x/larp","branch":"b"}}]}}"#
        );
        let s: Source = serde_json::from_str(&stored).unwrap();
        assert_eq!(
            (s.repo.as_str(), s.extras[0].repo.as_str(), s.extras[1].repo.as_str()),
            (DEFAULT_REPO, DEFAULT_REPO, "https://github.com/x/larp")
        );
        // a stored source without a repo keeps the default
        assert_eq!(serde_json::from_str::<Source>("{}").unwrap().repo, DEFAULT_REPO);
        // a build made from the old address is still that build
        let built = parse_build_local(&format!("Gebaut aus git: a1b2c3d x\r\nRepo: {OLD_REPO}\r\nBranch: main\r\nExtra: {OLD_REPO} a 1234567\r\nWanted: {OLD_REPO} a\r\nWanted: https://github.com/x/larp b\r\n")).unwrap();
        assert_eq!((built.repo.as_deref(), built.extras[0].0.as_str()), (Some(DEFAULT_REPO), DEFAULT_REPO));
        assert!(!needs_rebuild(&s, Some(&built)));
    }

    #[test]
    fn a_clone_from_the_old_address_stays_in_use() {
        let base = std::env::temp_dir().join(format!("larp-launcher-oldclone-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        let (new, old) = (managed_build_dir_in(&base, DEFAULT_REPO), managed_build_dir_in(&base, OLD_REPO));
        assert_eq!(managed_build_dir_at(&base, DEFAULT_REPO), new);
        std::fs::create_dir_all(&old).unwrap();
        assert_eq!(managed_build_dir_at(&base, DEFAULT_REPO), old);
        let home = managed_build_dir_in(&base, HOME_REPO);
        std::fs::create_dir_all(&home).unwrap();
        assert_eq!(managed_build_dir_at(&base, DEFAULT_REPO), home);
        assert_eq!(managed_build_dir_at(&base, HOME_REPO), home);
        let fork = "https://github.com/x/larp";
        assert_eq!(managed_build_dir_at(&base, fork), managed_build_dir_in(&base, fork));
        std::fs::create_dir_all(&new).unwrap();
        assert_eq!(managed_build_dir_at(&base, DEFAULT_REPO), new);
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn official_repo_in_any_form() {
        for r in [
            DEFAULT_REPO,
            "https://git.gtahub.st/github/git.larpcity.xyz--larpcity--larp.git",
            "larpcity/larp",
            "https://github.com/LarpCity/Larp.git",
            "github.com/larpcity/larp/tree/main",
            "git@github.com:larpcity/larp.git",
            "https://git.larpcity.xyz/larpcity/larp.git",
            "git.larpcity.xyz/LarpCity/larp",
        ] {
            assert!(is_official_repo(r), "{r}");
        }
        for r in [
            "jonathansigg/larp",
            "https://github.com/larpcity/larp-fork",
            "https://gitlab.com/larpcity/larp",
            "https://git.gtahub.st/someone/larp",
            "",
            "larp",
        ] {
            assert!(!is_official_repo(r), "{r}");
        }
        assert!(is_official_repo(&Source::default().repo));
    }

    #[test]
    fn branch_page() {
        assert_eq!(
            branch_url("https://github.com/jonathansigg/larp", FIX).as_deref(),
            Some("https://github.com/jonathansigg/larp/tree/fix/ultrawide-cinematic-bars")
        );
        assert_eq!(branch_url(HOME_REPO, "fix/x").as_deref(), Some("https://git.larpcity.xyz/larpcity/larp/src/branch/fix/x"));
        assert_eq!(branch_url(DEFAULT_REPO, "main").unwrap(), format!("{DEFAULT_REPO}/src/branch/main"));
        assert_eq!(branch_url("https://github.com/a/b.git", "x#1%").as_deref(), Some("https://github.com/a/b/tree/x%231%25"));
        assert_eq!(branch_url("https://gitlab.com/a/b", "main"), None);
        assert_eq!(branch_url("https://github.com/a/b", ""), None);
    }

    #[test]
    fn needs_rebuild_compares_with_the_installed_build() {
        let x = |r: &str, b: &str| Extra { repo: r.into(), branch: b.into() };
        let pair = |r: &str, b: &str| (r.to_string(), b.to_string());
        let src = Source {
            mode: Mode::Branch,
            repo: "https://github.com/larpcity/larp".into(),
            branch: "main".into(),
            extras: vec![x("https://github.com/a/b", "fix"), x("https://github.com/c/d", "feat/x")],
            ..Source::default()
        };
        let built = LocalBuild {
            short: "abc1234".into(),
            repo: Some("https://github.com/larpcity/larp".into()),
            branch: Some("main".into()),
            // the other order, another spelling of the repo
            wanted: Some(vec![pair("https://github.com/C/D.git", "feat/x"), pair("https://github.com/a/b", "fix")]),
            ..LocalBuild::default()
        };
        assert!(!needs_rebuild(&src, Some(&built)));
        // nothing installed from a build, or a release source: no rebuild note
        assert!(!needs_rebuild(&src, None));
        assert!(!needs_rebuild(&Source { mode: Mode::Release, branch: "dev".into(), ..src.clone() }, Some(&built)));
        // an extra added, removed or changed
        let mut more = src.clone();
        more.extras.push(x("https://github.com/a/b", "other"));
        assert!(needs_rebuild(&more, Some(&built)));
        let mut fewer = src.clone();
        fewer.extras.pop();
        assert!(needs_rebuild(&fewer, Some(&built)));
        let mut none = src.clone();
        none.extras.clear();
        assert!(needs_rebuild(&none, Some(&built)));
        // main branch or repo changed
        assert!(needs_rebuild(&Source { branch: "dev".into(), ..src.clone() }, Some(&built)));
        assert!(needs_rebuild(&Source { repo: "https://github.com/me/larp".into(), ..src.clone() }, Some(&built)));
        // a build that asked for no extra branches
        let plain = LocalBuild { wanted: Some(Vec::new()), ..built.clone() };
        assert!(!needs_rebuild(&none, Some(&plain)));
        assert!(needs_rebuild(&src, Some(&plain)));
        // the record round-trips through BUILD-LOCAL.txt, also with no extras asked for
        for b in [&built, &plain] {
            assert_eq!(parse_build_local(&format_build_local(b, "now")).unwrap().wanted, b.wanted);
        }
        // an older record without the asked-for extras or branch only compares what it has
        let old = LocalBuild { wanted: None, branch: None, repo: None, ..built.clone() };
        assert!(!needs_rebuild(&more, Some(&old)));
        assert!(!needs_rebuild(&Source { branch: "dev".into(), ..src.clone() }, Some(&old)));
    }

    #[test]
    fn managed_build_dir_hashes_the_normalized_url() {
        let base = Path::new(r"C:\base");
        let a = managed_build_dir_in(base, "https://github.com/larpcity/larp");
        assert_eq!(a, managed_build_dir_in(base, "https://GitHub.com/LarpCity/larp.git/"));
        assert_ne!(a, managed_build_dir_in(base, "https://github.com/jonathansigg/larp"));
        let name = a.file_name().unwrap().to_string_lossy().into_owned();
        assert_eq!(name.len(), 12);
        assert!(name.chars().all(|c| c.is_ascii_hexdigit() && !c.is_ascii_uppercase()));
        assert_eq!(a.parent().unwrap(), base);
        assert!(managed_build_dir("https://github.com/larpcity/larp").ends_with(Path::new("larp-launcher").join("build").join(&name)));
    }

    #[test]
    fn build_txt_parses_real_file() {
        let b = parse_build_txt(BUILD_TXT).unwrap();
        assert_eq!(b.tag, "v1.2.3");
        assert_eq!(b.commit.as_deref(), Some("eb85fe362f24b4c7379e20e68ad657e33910d0b6"));
        let b = parse_build_txt("LarpCity v1.2.4 (FULL - Windows NVIDIA (main))\n").unwrap();
        assert_eq!((b.tag.as_str(), b.commit), ("v1.2.4", None));
        // a BOM and CRLF are fine
        let b = parse_build_txt("\u{feff}LARP v1.3.0 (UPDATE)\r\nCommit: abc1234\r\n").unwrap();
        assert_eq!((b.tag.as_str(), b.commit.as_deref()), ("v1.3.0", Some("abc1234")));
        assert_eq!(parse_build_txt(""), None);
        assert_eq!(parse_build_txt("something else\n"), None);
    }

    #[test]
    fn build_local_roundtrip_and_old_format() {
        let old = parse_build_local(BUILD_LOCAL_OLD).unwrap();
        assert_eq!(old.short, "122f313");
        assert_eq!(old.subject, "Merge branch 'fix/ultrawide-cinematic-bars' into local/daily");
        assert_eq!(old.base, None);
        assert!(old.extras.is_empty());
        assert_eq!((old.commit, old.repo, old.branch), (None, None, None));

        let full = LocalBuild {
            short: "abc1234".into(),
            subject: "Merge branch 'x' into y".into(),
            commit: Some("abc1234def".repeat(4)[..40].into()),
            repo: Some(DEFAULT_REPO.into()),
            branch: Some("main".into()),
            base: Some("b".repeat(40)),
            extras: vec![
                ("https://github.com/jonathansigg/larp".into(), FIX.into(), "e".repeat(40)),
                ("https://gitlab.com/a/b".into(), "feat/x".into(), "f".repeat(40)),
            ],
            wanted: Some(vec![("https://github.com/jonathansigg/larp".into(), FIX.into())]),
            skipped: Vec::new(),
        };
        let text = format_build_local(&full, "2026-12-08 10:00");
        assert!(text.starts_with("\u{feff}Gebaut aus git: abc1234 Merge branch 'x' into y\r\n"));
        assert!(text.ends_with("Am: 2026-12-08 10:00\r\n"));
        assert!(!text.replace("\r\n", "").contains('\n'), "CRLF only");
        assert_eq!(text.matches("Extra: ").count(), 2);
        assert_eq!(parse_build_local(&text).unwrap(), full);

        // optional parts left out
        let min = LocalBuild { short: "abc1234".into(), subject: String::new(), ..Default::default() };
        let text = format_build_local(&min, "now");
        assert_eq!(text, "\u{feff}Gebaut aus git: abc1234\r\nAm: now\r\n");
        assert_eq!(parse_build_local(&text).unwrap(), min);

        // an empty short still round-trips (the formatter writes no dangling space)
        let e = LocalBuild::default();
        assert_eq!(parse_build_local(&format_build_local(&e, "now")).unwrap(), e);
        assert_eq!(parse_build_local(""), None);
        assert_eq!(parse_build_local("Release\n"), None);
    }

    #[test]
    fn migrate_from_script_and_merge_parents() {
        let (install, build) = migrated_install("migrate");
        let git = daily_git();
        let s = migrate("en", &install, &git, Vendor::Nvidia);
        assert_eq!(s.mode, Mode::Branch);
        assert_eq!(s.branch, "main");
        assert_eq!(s.repo, "https://github.com/larpcity/larp");
        assert_eq!(s.build_dir.as_deref(), Some(build.to_string_lossy().as_ref()));
        assert_eq!(s.extras, vec![Extra { repo: "https://github.com/jonathansigg/larp".into(), branch: FIX.into() }]);

        // a canned rev-list line "M P1 P2"
        let git = FakeGit::new(&[("rev-list --parents -n1 122f313", Ok("M111 P111 P222"))]);
        assert_eq!(tips_from_merge(&git, &build, "122f313"), Some(("P111".to_string(), vec!["P222".to_string()])));
        let git = FakeGit::new(&[("rev-list --parents -n1 abc", Ok("M P1 P2 P3"))]);
        assert_eq!(tips_from_merge(&git, &build, "abc"), Some(("P1".to_string(), vec!["P2".to_string(), "P3".to_string()])));
        // not a merge, or unknown
        let git = FakeGit::new(&[("rev-list --parents -n1 abc", Ok("M P1"))]);
        assert_eq!(tips_from_merge(&git, &build, "abc"), None);
        assert_eq!(tips_from_merge(&FakeGit::new(&[]), &build, "abc"), None);
        let _ = std::fs::remove_dir_all(install.parent().unwrap());
    }

    #[test]
    fn migrate_skips_extra_without_upstream() {
        let (install, _) = migrated_install("noupstream");
        let git = FakeGit::new(&[
            ("rev-parse --is-inside-work-tree", Ok("true")),
            ("remote get-url origin", Ok("git@github.com:larpcity/larp.git")),
        ]);
        let s = migrate("en", &install, &git, Vendor::Nvidia);
        assert_eq!(s.mode, Mode::Branch);
        assert_eq!(s.repo, "https://github.com/larpcity/larp", "scp-style GitHub URL becomes https");
        assert!(s.extras.is_empty());
        let _ = std::fs::remove_dir_all(install.parent().unwrap());
    }

    #[test]
    fn migrate_follows_remote_names_with_a_slash() {
        let (install, _) = migrated_install("slashremote");
        let git = FakeGit::new(&[
            ("rev-parse --is-inside-work-tree", Ok("true")),
            ("remote get-url origin", Ok("https://github.com/larpcity/larp.git")),
            (&format!("config branch.{FIX}.remote"), Ok("my/fork")),
            ("remote get-url my/fork", Ok("https://github.com/jonathansigg/larp.git")),
        ]);
        let s = migrate("en", &install, &git, Vendor::Nvidia);
        assert_eq!(s.extras, vec![Extra { repo: "https://github.com/jonathansigg/larp".into(), branch: FIX.into() }]);
        let _ = std::fs::remove_dir_all(install.parent().unwrap());
    }

    #[test]
    fn install_key_is_stable_while_the_folder_is_created() {
        let root = temp("keystable");
        let child = root.join("new").join("larp");
        let slashed = PathBuf::from(format!("{}/new/./x/../larp", root.to_string_lossy().replace('\\', "/")));
        let before = install_key(&slashed);
        assert_eq!(before, install_key(&child));
        std::fs::create_dir_all(&child).unwrap();
        assert_eq!(install_key(&slashed), before);
        assert_eq!(install_key(&child), before);
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn migrate_without_script_is_release() {
        let root = temp("release");
        std::fs::create_dir_all(root.join("bin")).unwrap();
        std::fs::write(root.join("BUILD.txt"), BUILD_TXT).unwrap();
        let git = FakeGit::new(&[]);
        let s = migrate("en", &root, &git, Vendor::Nvidia);
        assert_eq!(s.mode, Mode::Release);
        assert_eq!(s.release_tag.as_deref(), Some("v1.2.3"));
        assert_eq!(s.repo, DEFAULT_REPO);
        assert!(git.calls.borrow().is_empty(), "no git without a script");

        // a script but no BUILD-LOCAL.txt, or a build folder that is not a work tree
        std::fs::write(root.join("bin").join("update-from-git.ps1"), SCRIPT).unwrap();
        assert_eq!(migrate("en", &root, &git, Vendor::Amd).mode, Mode::Release);
        let (install, _) = migrated_install("notree");
        let git = FakeGit::new(&[("rev-parse --is-inside-work-tree", Err("fatal: not a git repository"))]);
        let s = migrate("en", &install, &git, Vendor::Nvidia);
        assert_eq!(s.mode, Mode::Release);
        assert_eq!(s.release_tag, None, "no BUILD.txt, no tag");
        let _ = std::fs::remove_dir_all(&root);
        let _ = std::fs::remove_dir_all(install.parent().unwrap());
    }

    #[test]
    fn sources_keyed_per_install() {
        let a = temp("key-a");
        let b = temp("key-b");
        let mut st = LauncherState::default();
        assert_eq!(source_for(&st, &a), None);
        let sa = Source { mode: Mode::Branch, branch: "dev".into(), ..Default::default() };
        set_source(&mut st, &a, sa.clone());
        assert_eq!(source_for(&st, &a), Some(sa.clone()));
        assert_eq!(source_for(&st, &b), None);
        set_source(&mut st, &b, Source::default());
        assert_eq!(source_for(&st, &a), Some(sa.clone()));
        assert_eq!(source_for(&st, &b), Some(Source::default()));
        // the key is the canonical path, lowercased, so spelling does not matter
        let upper = PathBuf::from(a.to_string_lossy().to_uppercase());
        assert_eq!(install_key(&a), install_key(&upper));
        assert_eq!(install_key(&a), install_key(&a.join("bin").join("..")));
        assert_eq!(st.sources.len(), 2);
        // survives JSON
        let back: LauncherState = serde_json::from_str(&serde_json::to_string(&st).unwrap()).unwrap();
        assert_eq!(back, st);
        // an old launcher.json without `sources` still loads
        let old: LauncherState = serde_json::from_str(r#"{"larp_dir":"D:\\x","series":"s","lang":"fr"}"#).unwrap();
        assert!(old.sources.is_empty());
        assert_eq!(old.series, "s");
        // missing fields of a stored source take their defaults
        let s: Source = serde_json::from_str(r#"{"mode":"branch"}"#).unwrap();
        assert_eq!((s.mode, s.repo.as_str(), s.branch.as_str()), (Mode::Branch, DEFAULT_REPO, "main"));
        assert_eq!(serde_json::to_string(&Line::Amd).unwrap(), "\"amd\"");
        let _ = std::fs::remove_dir_all(&a);
        let _ = std::fs::remove_dir_all(&b);
    }

    #[test]
    fn build_src_reads_line() {
        let script = "# comment\n$src = 'C:\\Users\\example\\source\\larp-daily'\n$x = 1\n";
        assert_eq!(build_src(script).as_deref(), Some(r"C:\Users\example\source\larp-daily"));
    }

    #[test]
    fn build_src_reads_crlf() {
        let script = "$src = 'C:\\a b'\r\nfoo\r\n";
        assert_eq!(build_src(script).as_deref(), Some(r"C:\a b"));
    }

    #[test]
    fn build_src_none() {
        assert_eq!(build_src("# $src mentioned in comment\n$x = 1\n"), None);
        assert_eq!(build_src(""), None);
    }

    #[test]
    fn current_build_reads_prefix_line() {
        let d = temp("build-present");
        fs::write(d.join("BUILD-LOCAL.txt"), "Gebaut aus git: abc1234 fix stuff\r\nAm: 2026-12-07 10:00\r\n").unwrap();
        assert_eq!(current_build(&d), "abc1234 fix stuff");
        let _ = fs::remove_dir_all(&d);
    }

    #[test]
    fn current_build_without_prefix_uses_first_line() {
        let d = temp("build-noprefix");
        fs::write(d.join("BUILD-LOCAL.txt"), "something else\nmore\n").unwrap();
        assert_eq!(current_build(&d), "something else");
        let _ = fs::remove_dir_all(&d);
    }

    #[test]
    fn build_label_is_short_commit_branch_and_extras() {
        let d = temp("build-label");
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
        let d = temp("build-absent");
        assert_eq!(current_build(&d), "Release");
        let _ = fs::remove_dir_all(&d);
    }
}
