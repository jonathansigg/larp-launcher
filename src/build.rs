//! Branch mode: builds larp from a git branch on this PC. Fetches the branch onto a detached
//! HEAD (the user's branches are never moved), merges the extra branches that apply cleanly,
//! runs `cargo build --release -p larp` and copies the result into the larp folder with a
//! backup in `bin\previous\`.

use crate::i18n::{tr, trf};
use crate::install;
use crate::source::{format_build_local, managed_build_dir, validate_repo, Extra, Git, LocalBuild, Mode, Source};
use serde::Serialize;
use std::collections::HashSet;
use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{mpsc, Mutex, OnceLock};
use std::time::{Duration, Instant};

#[cfg(test)]
pub(crate) mod hooks {
    use std::cell::Cell;
    thread_local! {
        /// Accept absolute local paths as repos (tests use a bare repo on disk).
        pub static LOCAL_REPOS: Cell<bool> = const { Cell::new(false) };
        /// Fail the copy step after the shaders were mirrored, before BUILD-LOCAL.txt.
        pub static FAIL_COPY: Cell<bool> = const { Cell::new(false) };
    }
}

// ---------------------------------------------------------------- prerequisites

/// Whether the tools a branch build needs are installed, with what the Source card shows of
/// them: the versions of git and cargo, the Build Tools' product name, and whether winget is
/// there (for the "install with winget" button).
#[derive(Serialize, Debug, Clone, PartialEq, Eq)]
pub struct Prereqs {
    pub git: bool,
    pub cargo: bool,
    pub msvc: bool,
    pub git_version: Option<String>,
    pub cargo_version: Option<String>,
    /// vswhere's displayName of the installation with the C++ tools.
    pub msvc_name: Option<String>,
    pub winget: bool,
}

#[cfg(test)]
impl Prereqs {
    /// All three tools there (no versions, no winget).
    pub fn all() -> Prereqs {
        Prereqs { git: true, cargo: true, msvc: true, git_version: None, cargo_version: None, msvc_name: None, winget: false }
    }
}

/// The fixed download page of a prerequisite the Source card links to: git, rust (rustup), msvc
/// (the Build Tools) or winget (the App Installer in the Microsoft Store). Nothing else can be
/// opened through it.
pub fn prereq_url(name: &str) -> Option<&'static str> {
    match name {
        "git" => Some("https://git-scm.com/download/win"),
        "rust" => Some("https://rustup.rs/"),
        "msvc" => Some("https://visualstudio.microsoft.com/visual-cpp-build-tools/"),
        "winget" => Some("https://apps.microsoft.com/detail/9NBLGGH4NNS1"),
        _ => None,
    }
}

/// The fixed winget command that installs a prerequisite (same ids as `prereq_url`). Only these
/// three can run through `install_prereq_with_winget`; the UI passes the id, never a command.
pub fn winget_command(name: &str) -> Option<&'static str> {
    match name {
        "git" => Some("winget install --id Git.Git -e --source winget"),
        "rust" => Some("winget install --id Rustlang.Rustup -e --source winget"),
        "msvc" => Some(
            "winget install --id Microsoft.VisualStudio.2022.BuildTools -e --source winget --override \
             \"--quiet --wait --add Microsoft.VisualStudio.Workload.VCTools --includeRecommended\"",
        ),
        _ => None,
    }
}

/// CREATE_NEW_CONSOLE: the installer gets its own visible window.
#[cfg(windows)]
const CREATE_NEW_CONSOLE: u32 = 0x0000_0010;

/// A new visible PowerShell window that runs the winget command of `name` and stays open
/// (progress, UAC prompts and the result stay readable). None for an unknown id.
pub fn winget_console(name: &str) -> Option<Command> {
    let cmd = winget_command(name)?;
    let mut c = Command::new("powershell.exe");
    c.args(["-NoLogo", "-NoProfile", "-NoExit", "-Command", cmd]);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        c.creation_flags(CREATE_NEW_CONSOLE);
    }
    Some(c)
}

static PREREQS: OnceLock<Mutex<Option<Prereqs>>> = OnceLock::new();

/// Checks git, cargo, the MSVC C++ tools and winget once per process; `refresh` checks again.
/// A check also looks in the user and machine PATH of the registry (a tool installed after the
/// launcher started) and in the default install folders; a tool found only there has its
/// folder added to this process's PATH, so the build finds it without a restart.
pub fn check_prereqs(refresh: bool) -> Prereqs {
    let cell = PREREQS.get_or_init(|| Mutex::new(None));
    let mut cached = cell.lock().unwrap_or_else(|e| e.into_inner());
    if refresh {
        *cached = None;
    }
    cached.get_or_insert_with(detect_prereqs).clone()
}

fn detect_prereqs() -> Prereqs {
    let process_path = std::env::var("PATH").unwrap_or_default();
    let dirs = search_dirs(&process_path);
    let (git, git_version) = tool_version("git", &find_tool(&dirs, "git.exe"), &process_path);
    let (cargo, cargo_version) = tool_version("cargo", &find_tool(&dirs, "cargo.exe"), &process_path);
    let msvc_name = msvc_installation();
    let local = std::env::var_os("LOCALAPPDATA").filter(|v| !v.is_empty()).map(PathBuf::from);
    Prereqs {
        git,
        cargo,
        msvc: msvc_name.is_some(),
        git_version,
        cargo_version,
        msvc_name,
        winget: winget_in(&dirs, local.as_deref()),
    }
}

/// Runs `<tool> --version` (the file found, else the bare name): (runs, parsed version). A
/// tool whose folder is not on this process's PATH yet gets it appended.
fn tool_version(program: &str, found: &Option<PathBuf>, process_path: &str) -> (bool, Option<String>) {
    let exe = found.as_ref().map(|p| p.to_string_lossy().into_owned()).unwrap_or_else(|| program.to_string());
    let out = crate::procs::command(&exe)
        .arg("--version")
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output();
    let Some(out) = out.ok().filter(|o| o.status.success()) else { return (false, None) };
    if let Some(dir) = found.as_ref().and_then(|p| p.parent()) {
        if !split_path(process_path).iter().any(|d| same_path_dir(d, dir)) {
            let joined = if process_path.trim().is_empty() {
                dir.display().to_string()
            } else {
                format!("{};{}", process_path.trim_end_matches(';'), dir.display())
            };
            std::env::set_var("PATH", joined);
        }
    }
    (true, parse_tool_version(&String::from_utf8_lossy(&out.stdout)))
}

/// The version in `git --version` / `cargo --version` output: `git version 2.47.1.windows.1`
/// gives `2.47.1`, `cargo 1.92.0 (ded4fd5f1 2025-11-08)` gives `1.92.0`. The first word that
/// starts with a digit, without git's `.windows.N` suffix.
pub fn parse_tool_version(out: &str) -> Option<String> {
    let word = out.split_whitespace().find(|w| w.starts_with(|c: char| c.is_ascii_digit()))?;
    let v = match word.find(".windows") {
        Some(i) => &word[..i],
        None => word,
    };
    Some(v.to_string())
}

/// The folders of a PATH value: split at `;`, quotes and blanks trimmed, empty ones dropped.
pub fn split_path(value: &str) -> Vec<PathBuf> {
    value
        .split(';')
        .map(|p| p.trim().trim_matches('"').trim())
        .filter(|p| !p.is_empty())
        .map(PathBuf::from)
        .collect()
}

/// Two PATH folders the same (case-insensitive, a trailing separator ignored).
fn same_path_dir(a: &Path, b: &Path) -> bool {
    let norm = |p: &Path| p.to_string_lossy().trim_end_matches(['\\', '/']).to_lowercase();
    norm(a) == norm(b)
}

/// The folders of several PATH values in order, each once.
pub fn merge_paths(values: &[&str]) -> Vec<PathBuf> {
    let mut out: Vec<PathBuf> = Vec::new();
    for dir in values.iter().flat_map(|v| split_path(v)) {
        if !out.iter().any(|d| same_path_dir(d, &dir)) {
            out.push(dir);
        }
    }
    out
}

/// Whether something exists at `p` (also an app execution alias such as WindowsApps\winget.exe,
/// a reparse point that cannot be followed).
fn exists(p: &Path) -> bool {
    fs::symlink_metadata(p).is_ok()
}

/// The first `dirs` entry that holds `exe`.
pub fn find_tool(dirs: &[PathBuf], exe: &str) -> Option<PathBuf> {
    dirs.iter().map(|d| d.join(exe)).find(|p| exists(p))
}

/// Where the tools are looked for: this process's PATH, the user and machine PATH in the
/// registry (changed by an installer since the launcher started), then the default folders of
/// rustup (`%USERPROFILE%\.cargo\bin`) and Git for Windows (`C:\Program Files\Git\cmd`).
fn search_dirs(process_path: &str) -> Vec<PathBuf> {
    let user = registry_path(false).unwrap_or_default();
    let machine = registry_path(true).unwrap_or_default();
    let mut defaults = Vec::new();
    if let Some(home) = std::env::var_os("USERPROFILE").filter(|v| !v.is_empty()) {
        defaults.push(PathBuf::from(home).join(".cargo").join("bin").display().to_string());
    }
    let pf = std::env::var("ProgramFiles").ok().filter(|v| !v.is_empty()).unwrap_or_else(|| r"C:\Program Files".into());
    defaults.push(Path::new(&pf).join("Git").join("cmd").display().to_string());
    let defaults = defaults.join(";");
    merge_paths(&[process_path, &user, &machine, &defaults])
}

/// The PATH value of the registry, expanded: `HKCU\Environment` or (machine)
/// `HKLM\SYSTEM\CurrentControlSet\Control\Session Manager\Environment`.
#[cfg(windows)]
fn registry_path(machine: bool) -> Option<String> {
    use windows::core::PCWSTR;
    use windows::Win32::System::Registry::{RegGetValueW, HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, RRF_RT_REG_SZ};
    let wide = |s: &str| s.encode_utf16().chain(std::iter::once(0)).collect::<Vec<u16>>();
    let (root, key) = if machine {
        (HKEY_LOCAL_MACHINE, wide(r"SYSTEM\CurrentControlSet\Control\Session Manager\Environment"))
    } else {
        (HKEY_CURRENT_USER, wide("Environment"))
    };
    let value = wide("Path");
    let mut buf = vec![0u16; 8192];
    for _ in 0..3 {
        let mut size = (buf.len() * 2) as u32;
        // SAFETY: `buf` holds `size` bytes; the strings are NUL-terminated and outlive the call.
        // RRF_RT_REG_SZ also reads REG_EXPAND_SZ, expanded.
        let err = unsafe {
            RegGetValueW(
                root,
                PCWSTR(key.as_ptr()),
                PCWSTR(value.as_ptr()),
                RRF_RT_REG_SZ,
                None,
                Some(buf.as_mut_ptr().cast()),
                Some(&mut size),
            )
        };
        if err.is_ok() {
            let len = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
            return Some(String::from_utf16_lossy(&buf[..len]));
        }
        // ERROR_MORE_DATA: `size` is what it needs (with room for the expansion)
        if err.0 != 234 {
            return None;
        }
        buf = vec![0u16; (size as usize / 2).max(buf.len()) * 2];
    }
    None
}

#[cfg(not(windows))]
fn registry_path(_machine: bool) -> Option<String> {
    None
}

/// Whether winget is there: `winget.exe` in one of `dirs`, or the App Installer's execution
/// alias `%LOCALAPPDATA%\Microsoft\WindowsApps\winget.exe`.
pub fn winget_in(dirs: &[PathBuf], local_app_data: Option<&Path>) -> bool {
    find_tool(dirs, "winget.exe").is_some()
        || local_app_data.is_some_and(|l| exists(&l.join("Microsoft").join("WindowsApps").join("winget.exe")))
}

/// The displayName of the installation with the x86/x64 C++ tools vswhere names, or None.
fn msvc_installation() -> Option<String> {
    let pf = std::env::var_os("ProgramFiles(x86)").filter(|v| !v.is_empty())?;
    let vswhere = PathBuf::from(pf).join("Microsoft Visual Studio").join("Installer").join("vswhere.exe");
    crate::procs::command(&vswhere.to_string_lossy())
        .args([
            "-latest",
            "-products",
            "*",
            "-requires",
            "Microsoft.VisualStudio.Component.VC.Tools.x86.x64",
            "-property",
            "displayName",
            "-utf8",
        ])
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output()
        .ok()
        .filter(|o| o.status.success())
        .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
        .filter(|n| !n.is_empty())
}

// ---------------------------------------------------------------- checks

/// The repo URL as git gets it: validated for Branch mode and normalized.
pub(crate) fn checked_repo(lang: &str, url: &str) -> Result<String, String> {
    #[cfg(test)]
    if hooks::LOCAL_REPOS.with(|c| c.get()) && Path::new(url.trim()).is_absolute() {
        return Ok(url.trim().to_string());
    }
    validate_repo(lang, url, Mode::Branch)
}

/// A branch name git can only read as a branch (after `git check-ref-format`): not empty, no
/// leading `-` or `/`, no whitespace, control characters, `..`, `//`, `@{`, or any of
/// `: ~ ^ \ ? * [`, and no trailing `/`, `.` or `.lock`.
pub fn branch_ok(name: &str) -> bool {
    !name.is_empty()
        && !name.starts_with('-')
        && !name.starts_with('/')
        && !name.ends_with('/')
        && !name.ends_with('.')
        && !name.ends_with(".lock")
        && name != "@"
        && !name.contains("..")
        && !name.contains("//")
        && !name.contains("@{")
        && !name.chars().any(|c| c.is_whitespace() || c.is_control() || ":~^\\?*[".contains(c))
        && name.split('/').all(|p| !p.starts_with('.'))
}

fn checked_branch(lang: &str, name: &str) -> Result<(), String> {
    if branch_ok(name) {
        Ok(())
    } else {
        Err(trf(lang, "err.branch_invalid", &[("branch", name)]))
    }
}

/// A full commit id (SHA-1 or SHA-256).
fn is_sha(s: &str) -> bool {
    (s.len() == 40 || s.len() == 64) && s.chars().all(|c| c.is_ascii_hexdigit())
}

// ---------------------------------------------------------------- remote branches

/// `(branch, sha)` of every `refs/heads/` line of `git ls-remote` output.
pub fn parse_ls_remote(out: &str) -> Vec<(String, String)> {
    out.lines()
        .filter_map(|l| {
            let (sha, name) = l.trim().split_once(char::is_whitespace)?;
            let branch = name.trim().strip_prefix("refs/heads/")?;
            (!branch.is_empty() && !branch.ends_with("^{}") && is_sha(sha))
                .then(|| (branch.to_string(), sha.to_string()))
        })
        .collect()
}

/// The branches of `repo`, `main` first, then by name.
pub fn list_branches(lang: &str, git: &dyn Git, repo: &str) -> Result<Vec<String>, String> {
    let repo = checked_repo(lang, repo)?;
    let out = git
        .run(&std::env::temp_dir(), &["ls-remote", "--heads", "--", &repo])
        .map_err(|e| git_err(lang, "ls-remote", &e))?;
    let mut names: Vec<String> = parse_ls_remote(&out).into_iter().map(|(b, _)| b).collect();
    names.sort_by_key(|b| (b != "main", b.to_lowercase(), b.clone()));
    names.dedup();
    Ok(names)
}

/// The tip of `branch` in `repo`, or None when the branch does not exist.
pub fn remote_tip(lang: &str, git: &dyn Git, repo: &str, branch: &str) -> Result<Option<String>, String> {
    let repo = checked_repo(lang, repo)?;
    checked_branch(lang, branch)?;
    let out = git
        .run(&std::env::temp_dir(), &["ls-remote", "--heads", "--", &repo, &format!("refs/heads/{branch}")])
        .map_err(|e| git_err(lang, "ls-remote", &e))?;
    Ok(parse_ls_remote(&out).into_iter().find(|(b, _)| b == branch).map(|(_, sha)| sha))
}

fn git_err(lang: &str, step: &str, e: &str) -> String {
    trf(lang, "err.build_git", &[("step", step), ("e", e)])
}

// ---------------------------------------------------------------- prepare

/// What to build and where.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BuildPlan {
    pub dir: PathBuf,
    /// The launcher-managed clone, which `prepare` creates when it is missing.
    pub managed: bool,
    pub repo: String,
    pub branch: String,
    pub extras: Vec<Extra>,
}

pub fn plan(src: &Source) -> BuildPlan {
    let (dir, managed) = match src.build_dir.as_deref().map(str::trim).filter(|d| !d.is_empty()) {
        Some(d) => (PathBuf::from(d), false),
        None => (managed_build_dir(&src.repo), true),
    };
    BuildPlan { dir, managed, repo: src.repo.clone(), branch: src.branch.clone(), extras: src.extras.clone() }
}

fn is_empty_dir(dir: &Path) -> bool {
    fs::read_dir(dir).is_ok_and(|mut d| d.next().is_none())
}

fn same_dir(a: &Path, b: &Path) -> bool {
    match (fs::canonicalize(a), fs::canonicalize(b)) {
        (Ok(a), Ok(b)) => a.to_string_lossy().to_lowercase() == b.to_string_lossy().to_lowercase(),
        _ => false,
    }
}

/// `<dir><suffix>` next to `dir`.
fn sibling(dir: &Path, suffix: &str) -> PathBuf {
    let mut s = dir.as_os_str().to_os_string();
    s.push(suffix);
    PathBuf::from(s)
}

/// The commit the install's BUILD-LOCAL.txt records: the full `Commit:` line, or the short hash
/// of the first line in the old script's format.
pub fn recorded_commit(install: &Path) -> Option<String> {
    let text = fs::read(install.join("BUILD-LOCAL.txt")).ok()?;
    let b = crate::source::parse_build_local(&String::from_utf8_lossy(&text))?;
    b.commit.or_else(|| (!b.short.is_empty()).then_some(b.short))
}

/// Whether the full commit id `head` is `recorded` (full or abbreviated to at least 7 hex).
fn is_commit(head: &str, recorded: &str) -> bool {
    let r = recorded.trim().to_ascii_lowercase();
    r.len() >= 7 && r.chars().all(|c| c.is_ascii_hexdigit()) && head.to_ascii_lowercase().starts_with(&r)
}

/// Where prepare notes the commit it left the folder on (in the work tree's git dir, not a ref),
/// so a retry after a failed cargo run knows that commit as the launcher's own.
const LAST_BUILD: &str = "larp-launcher-last-build";

fn git_path(git: &dyn Git, dir: &Path, name: &str) -> Result<PathBuf, String> {
    let p = git.run(dir, &["rev-parse", "--git-path", name])?;
    Ok(dir.join(p.trim()))
}

/// `prepare_cancellable` that is never cancelled.
#[cfg(test)]
pub fn prepare(
    lang: &str,
    git: &dyn Git,
    plan: &BuildPlan,
    recorded: Option<&str>,
    on_line: &dyn Fn(&str),
) -> Result<LocalBuild, String> {
    prepare_cancellable(lang, git, plan, recorded, on_line, &AtomicBool::new(false))
}

/// Gets the build folder to the commit to build, without touching any branch:
/// 1. checks every repo URL and branch name before git sees them;
/// 2. clones the managed folder when it is missing, or moves a broken one aside and clones it
///    again; a picked folder must be the top of a work tree;
/// 3. refuses a folder with changes or untracked files, or with a merge, rebase, cherry-pick or
///    bisect in progress, or with commits on a detached HEAD that no ref holds, before any
///    command that changes files or HEAD. The one exception: a Cargo.lock that cargo rewrote
///    on the launcher's own last build is reset first;
/// 4. fetches the branch to FETCH_HEAD and checks its tip out on a detached HEAD;
/// 5. merges each extra branch that is not included yet; a merge that fails is aborted with a
///    warning and the build goes on without it.
///
/// `recorded`: the commit in the install's BUILD-LOCAL.txt (`recorded_commit`), the launcher's
/// last installed build. The LocalBuild names the commit, the base tip and the extras merged.
///
/// `cancel`: the clone and the fetches stop when it is set (`Git::run_net`), and prepare checks
/// it between its steps; then Err is `cancelled_text`.
pub fn prepare_cancellable(
    lang: &str,
    git: &dyn Git,
    plan: &BuildPlan,
    recorded: Option<&str>,
    on_line: &dyn Fn(&str),
    cancel: &AtomicBool,
) -> Result<LocalBuild, String> {
    let repo = checked_repo(lang, &plan.repo)?;
    checked_branch(lang, &plan.branch)?;
    let mut extras = Vec::new();
    for x in &plan.extras {
        let r = checked_repo(lang, &x.repo)?;
        checked_branch(lang, &x.branch)?;
        extras.push((r, x.branch.clone()));
    }
    let dir = plan.dir.as_path();
    let shown = dir.display().to_string();
    let run = |step: &str, args: &[&str]| git.run(dir, args).map_err(|e| git_err(lang, step, &e));
    let cancelled = || cancel.load(Ordering::SeqCst);
    let cancelled_err = || cancelled_text(lang);
    // a network step that failed because of a cancel reports the cancel
    let net_err = |step: &str, e: &str| if cancelled() { cancelled_err() } else { git_err(lang, step, e) };

    if plan.managed {
        prepare_managed(lang, git, &repo, dir, on_line, cancel)?;
    }
    if cancelled() {
        return Err(cancelled_err());
    }
    let not_repo = || trf(lang, "err.build_not_repo", &[("dir", &shown)]);
    if !dir.is_dir() || git.run(dir, &["rev-parse", "--is-inside-work-tree"]).ok().as_deref() != Some("true") {
        return Err(not_repo());
    }
    let top = git.run(dir, &["rev-parse", "--show-toplevel"]).map_err(|_| not_repo())?;
    if !same_dir(Path::new(&top), dir) {
        return Err(not_repo());
    }
    let head = run("rev-parse", &["rev-parse", "--verify", "HEAD"])?;
    let last_build = git_path(git, dir, LAST_BUILD).map_err(|e| git_err(lang, "rev-parse", &e))?;
    let noted = fs::read_to_string(&last_build).unwrap_or_default();
    let launcher_head = recorded.is_some_and(|r| is_commit(&head, r)) || is_commit(&head, &noted);

    // every check is read-only and runs before the one write allowed here (the Cargo.lock reset)
    let busy = git
        .run(dir, &[
            "rev-parse",
            "--git-path", "rebase-merge",
            "--git-path", "rebase-apply",
            "--git-path", "MERGE_HEAD",
            "--git-path", "CHERRY_PICK_HEAD",
            "--git-path", "REVERT_HEAD",
            "--git-path", "BISECT_LOG",
        ])
        .map_err(|e| git_err(lang, "rev-parse", &e))?;
    if busy.lines().map(str::trim).filter(|l| !l.is_empty()).any(|l| dir.join(l).exists()) {
        return Err(trf(lang, "err.build_busy", &[("dir", &shown)]));
    }
    let st = run("status", &status_args())?;
    let mut reset_lock = false;
    if !st.trim().is_empty() {
        let paths: Vec<(&str, &str)> = st
            .lines()
            .filter(|l| !l.trim().is_empty())
            // `XY path`; the output is trimmed, so the first line may have lost its leading space
            .map(|l| l.trim_start().split_once(' ').map_or(("", ""), |(code, path)| (code, path.trim())))
            .collect();
        let has_lock = paths.iter().any(|(_, p)| *p == "Cargo.lock");
        // a plain modification only (`M`), never an untracked, added or conflicted lock
        let only_lock = paths.len() == 1 && has_lock && paths[0].0.chars().all(|c| c == 'M');
        if only_lock && launcher_head {
            reset_lock = true;
        } else {
            let key = if has_lock { "err.build_dirty_lock" } else { "err.build_dirty" };
            return Err(trf(lang, key, &[("dir", &shown), ("files", &first_lines(&st))]));
        }
    }
    // a detached HEAD that no ref holds and that the launcher did not make: the user's commits
    let detached = git.run(dir, &["symbolic-ref", "-q", "HEAD"]).is_err();
    if detached && !launcher_head {
        let holders = run("for-each-ref", &["for-each-ref", "--contains", "HEAD", "--format=%(refname)"])?;
        if holders.trim().is_empty() {
            return Err(trf(lang, "err.build_orphans", &[("dir", &shown)]));
        }
    }
    if reset_lock {
        on_line(tr(lang, "msg.build_lock_reset"));
        run("checkout", &["checkout", "HEAD", "--", "Cargo.lock"])?;
        ensure_clean(lang, git, dir)?;
    }

    // from here on files and HEAD change
    on_line(&trf(lang, "msg.build_fetch", &[("branch", &plan.branch)]));
    let base = fetch_tip(git, dir, &repo, &plan.branch, cancel).map_err(|e| net_err("fetch", &e))?;
    git.run_logged(dir, &["checkout", "--detach", &base, "--"], &|l| on_line(&crate::procs::raw_line(l)))
        .map_err(|e| git_err(lang, "checkout", &e))?;
    // noted at once, so a prepare that stops later (a failed merge abort) leaves a HEAD the next
    // run still knows as the launcher's own
    let _ = fs::write(&last_build, &base);

    let mut merged = Vec::new();
    let mut skipped = Vec::new();
    let wanted = extras.clone();
    for (xrepo, xbranch) in extras {
        if cancelled() {
            return Err(cancelled_err());
        }
        let tip = match fetch_tip(git, dir, &xrepo, &xbranch, cancel) {
            Ok(t) => t,
            Err(_) if cancelled() => return Err(cancelled_err()),
            Err(e) => {
                on_line(&trf(lang, "msg.build_extra_fetch_failed", &[("branch", &xbranch), ("e", &e)]));
                skipped.push(xbranch);
                continue;
            }
        };
        if git.run(dir, &["merge-base", "--is-ancestor", &tip, "HEAD"]).is_ok() {
            on_line(&trf(lang, "msg.build_extra_included", &[("branch", &xbranch)]));
            continue;
        }
        let before = run("rev-parse", &["rev-parse", "--verify", "HEAD"])?;
        let msg = format!("Merge branch '{xbranch}' of {xrepo}");
        let r = git.run(dir, &[
            "-c", "user.name=larp-launcher",
            "-c", "user.email=larp-launcher@localhost",
            "-c", "commit.gpgsign=false",
            "merge", "--no-edit", "--quiet", "--ff", "-m", &msg, "--", &tip,
        ]);
        match r {
            Ok(_) => {
                on_line(&trf(lang, "msg.build_extra_merged", &[("branch", &xbranch)]));
                if let Ok(h) = git.run(dir, &["rev-parse", "--verify", "HEAD"]) {
                    let _ = fs::write(&last_build, h);
                }
                merged.push((xrepo, xbranch, tip));
            }
            Err(_) => {
                let _ = git.run(dir, &["merge", "--abort"]);
                let head = git.run(dir, &["rev-parse", "--verify", "HEAD"]).unwrap_or_default();
                let status = git.run(dir, &status_args());
                match status {
                    Ok(s) if s.is_empty() && head == before => {}
                    Ok(s) => return Err(trf(lang, "err.merge_abort", &[("branch", &xbranch), ("e", &first_lines(&s))])),
                    Err(e) => return Err(trf(lang, "err.merge_abort", &[("branch", &xbranch), ("e", &e)])),
                }
                on_line(&trf(lang, "msg.build_extra_conflict", &[("branch", &xbranch)]));
                skipped.push(xbranch);
            }
        }
    }

    let commit = run("rev-parse", &["rev-parse", "--verify", "HEAD"])?;
    let short = run("rev-parse", &["rev-parse", "--short", "HEAD"])?;
    let subject = run("log", &["log", "-1", "--format=%s", "HEAD"])?;
    // a retry after a failed cargo run starts from this commit; it is the launcher's own
    let _ = fs::write(&last_build, &commit);
    on_line(&trf(lang, "msg.build_head", &[("commit", format!("{short} {subject}").trim())]));
    Ok(LocalBuild {
        short,
        subject,
        commit: Some(commit),
        repo: Some(repo),
        branch: Some(plan.branch.clone()),
        base: Some(base),
        extras: merged,
        wanted: Some(wanted),
        skipped,
    })
}

fn status_args() -> [&'static str; 4] {
    ["--no-optional-locks", "status", "--porcelain", "--untracked-files=normal"]
}

fn first_lines(s: &str) -> String {
    let lines: Vec<&str> = s.lines().map(str::trim).filter(|l| !l.is_empty()).collect();
    let mut out = lines.iter().take(5).copied().collect::<Vec<_>>().join(", ");
    if lines.len() > 5 {
        out.push_str(", …");
    }
    out
}

/// Refuses a work tree with changes, staged files or untracked files.
fn ensure_clean(lang: &str, git: &dyn Git, dir: &Path) -> Result<(), String> {
    let st = git.run(dir, &status_args()).map_err(|e| git_err(lang, "status", &e))?;
    if st.trim().is_empty() {
        Ok(())
    } else {
        Err(trf(lang, "err.build_dirty", &[("dir", &dir.display().to_string()), ("files", &first_lines(&st))]))
    }
}

/// Fetches `refs/heads/<branch>` of `repo` into FETCH_HEAD only and returns its commit. The old
/// FETCH_HEAD is deleted first, so a fetch that writes none (`fetch.writeFetchHEAD=false`)
/// fails instead of giving an older tip.
pub(crate) fn fetch_tip(git: &dyn Git, dir: &Path, repo: &str, branch: &str, cancel: &AtomicBool) -> Result<String, String> {
    let fetch_head = git_path(git, dir, "FETCH_HEAD")?;
    match fs::remove_file(&fetch_head) {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => return Err(format!("{}: {e}", fetch_head.display())),
        _ => {}
    }
    git.run_net(dir, &["fetch", "--quiet", "--no-tags", "--", repo, &format!("refs/heads/{branch}")], cancel)?;
    let tip = git.run(dir, &["rev-parse", "--verify", "FETCH_HEAD^{commit}"])?;
    if is_sha(&tip) {
        Ok(tip)
    } else {
        Err(format!("unexpected commit id {tip}"))
    }
}

/// The managed folder, ready: cloned when missing or empty; when it exists but has no valid HEAD
/// (or is no work tree of its own), it is moved aside to `<dir>.broken-<unix seconds>` and
/// cloned again. Only for the launcher's own folder, never for one the user picked.
fn prepare_managed(
    lang: &str,
    git: &dyn Git,
    repo: &str,
    dir: &Path,
    on_line: &dyn Fn(&str),
    cancel: &AtomicBool,
) -> Result<(), String> {
    if dir.exists() && !is_empty_dir(dir) {
        // broken_managed reads git's error text: asked in the C locale
        match git.run_c(dir, &["rev-parse", "--verify", "HEAD"]) {
            Ok(_) => {
                if git.run(dir, &["rev-parse", "--show-toplevel"]).is_ok_and(|t| same_dir(Path::new(&t), dir)) {
                    return Ok(());
                }
            }
            Err(e) => {
                if !broken_managed(git.run(dir, &["--version"]).is_ok(), &e) {
                    return Err(git_err(lang, "rev-parse", &e));
                }
            }
        }
        let ts = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0);
        let mut aside = sibling(dir, &format!(".broken-{ts}"));
        let mut n = 1;
        while aside.exists() {
            aside = sibling(dir, &format!(".broken-{ts}-{n}"));
            n += 1;
        }
        fs::rename(dir, &aside).map_err(|e| write_err(lang, dir, &e))?;
        on_line(&trf(lang, "msg.build_broken_moved", &[("dir", &aside.display().to_string())]));
    } else if dir.exists() {
        fs::remove_dir(dir).map_err(|e| write_err(lang, dir, &e))?;
    }
    clone_managed(lang, git, repo, dir, on_line, cancel)
}

/// Whether a managed folder whose `rev-parse HEAD` failed with `err` is broken and may be moved
/// aside: only when git itself works (`git_works`) and git did not refuse the folder for its
/// owner (`safe.directory`, "dubious ownership"), where the clone is fine and only git's trust
/// is missing.
fn broken_managed(git_works: bool, err: &str) -> bool {
    let e = err.to_lowercase();
    git_works && !e.contains("safe.directory") && !e.contains("dubious ownership")
}

fn write_err(lang: &str, p: &Path, e: &dyn std::fmt::Display) -> String {
    trf(lang, "err.write_file", &[("file", &p.display().to_string()), ("e", &e.to_string())])
}

/// Clones `repo` into `<dir>.partial`, checks out its default branch there on a detached HEAD
/// and only then renames it to `dir`, so an interrupted clone never leaves a half folder at
/// `dir`. A leftover `.partial` from an earlier attempt is deleted first.
fn clone_managed(
    lang: &str,
    git: &dyn Git,
    repo: &str,
    dir: &Path,
    on_line: &dyn Fn(&str),
    cancel: &AtomicBool,
) -> Result<(), String> {
    let parent = dir.parent().ok_or_else(|| trf(lang, "err.build_not_repo", &[("dir", &dir.display().to_string())]))?;
    fs::create_dir_all(parent).map_err(|e| write_err(lang, parent, &e))?;
    let partial = sibling(dir, ".partial");
    if partial.exists() {
        fs::remove_dir_all(&partial).map_err(|e| write_err(lang, &partial, &e))?;
    }
    on_line(&trf(lang, "msg.build_clone", &[("repo", repo)]));
    let target = partial.to_string_lossy().into_owned();
    let r = git
        .run_net(parent, &["clone", "--quiet", "--no-checkout", "--", repo, &target], cancel)
        .map_err(|e| if cancel.load(Ordering::SeqCst) { cancelled_text(lang) } else { git_err(lang, "clone", &e) })
        .and_then(|_| {
            git.run(&partial, &["checkout", "--quiet", "--detach"]).map(|_| ()).map_err(|e| git_err(lang, "checkout", &e))
        })
        .and_then(|_| fs::rename(&partial, dir).map_err(|e| write_err(lang, dir, &e)));
    if r.is_err() {
        let _ = fs::remove_dir_all(&partial);
    }
    r
}

// ---------------------------------------------------------------- cargo

/// How a streamed child process ended, when not with success.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum RunEnd {
    Spawn(String),
    Code(Option<i32>),
    Cancelled,
}

/// Runs `cargo build --release -p larp` in `dir`, handing every output line to `on_line`.
/// Setting `cancel` kills cargo and everything it started; that run is an error.
pub fn cargo_build(lang: &str, dir: &Path, on_line: &dyn Fn(&str), cancel: &AtomicBool) -> Result<(), String> {
    on_line(tr(lang, "msg.build_cargo"));
    let mut cmd = crate::procs::command("cargo");
    // `--target-dir target`: the copy step reads `<dir>\target`, whatever CARGO_TARGET_DIR or a
    // `.cargo\config.toml` says
    cmd.args(["build", "--release", "-p", "larp", "--target-dir", "target"]).current_dir(dir);
    // cargo's own lines, marked as raw tool output
    run_streamed(cmd, &|l| on_line(&crate::procs::raw_line(l)), cancel).map_err(|end| match end {
        RunEnd::Spawn(e) => trf(lang, "err.cargo_start", &[("e", &e)]),
        RunEnd::Code(c) => {
            with_unchanged(lang, &trf(lang, "err.cargo_failed", &[("code", &c.map_or("?".to_string(), |c| c.to_string()))]))
        }
        RunEnd::Cancelled => cancelled_text(lang),
    })
}

/// `text` with the note that the larp folder was not touched (`err.larp_unchanged`): a build
/// that stops before its copy step.
pub fn with_unchanged(lang: &str, text: &str) -> String {
    format!("{text} {}", tr(lang, "err.larp_unchanged"))
}

/// `text` without the note of `with_unchanged`: for a first install with Branch, whose folder
/// holds the base release by the time the build runs.
pub fn without_unchanged(lang: &str, text: &str) -> String {
    let note = format!(" {}", tr(lang, "err.larp_unchanged"));
    text.strip_suffix(&note).unwrap_or(text).to_string()
}

/// What a cancelled build reports: `err.build_cancelled`, nothing in the larp folder changed.
pub fn cancelled_text(lang: &str) -> String {
    with_unchanged(lang, tr(lang, "err.build_cancelled"))
}

/// Kills `child` and its descendants (cargo leaves rustc running otherwise).
fn kill_tree(child: &mut std::process::Child) {
    crate::procs::kill_descendants(child);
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
    let mut child = cmd
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| RunEnd::Spawn(e.to_string()))?;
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
            crate::procs::tail_lines(pipe, 0, &move |l: &str| {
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

// ---------------------------------------------------------------- copy

/// The files under `root`, relative and with `/`. A missing root has none.
fn files_under(root: &Path) -> std::io::Result<Vec<String>> {
    let mut out = Vec::new();
    if !root.exists() {
        return Ok(out);
    }
    let mut stack = vec![(root.to_path_buf(), String::new())];
    while let Some((dir, prefix)) = stack.pop() {
        for entry in fs::read_dir(&dir)? {
            let entry = entry?;
            let name = entry.file_name().to_string_lossy().into_owned();
            let rel = if prefix.is_empty() { name } else { format!("{prefix}/{name}") };
            let ft = entry.file_type()?;
            if ft.is_symlink() {
                return Err(std::io::Error::other(format!("{rel}: link")));
            } else if ft.is_dir() {
                stack.push((entry.path(), rel));
            } else {
                out.push(rel);
            }
        }
    }
    out.sort();
    Ok(out)
}

fn join_rel(base: &Path, rel: &str) -> PathBuf {
    rel.split('/').fold(base.to_path_buf(), |p, part| p.join(part))
}

/// The local time as `yyyy-MM-dd HH:mm`, as the old script wrote it.
pub(crate) fn local_now() -> String {
    #[cfg(windows)]
    {
        let t = unsafe { windows::Win32::System::SystemInformation::GetLocalTime() };
        format!("{:04}-{:02}-{:02} {:02}:{:02}", t.wYear, t.wMonth, t.wDay, t.wHour, t.wMinute)
    }
    #[cfg(not(windows))]
    {
        let [y, mo, d, h, mi, _] = crate::linux::local_time();
        format!("{y:04}-{mo:02}-{d:02} {h:02}:{mi:02}")
    }
}

const SHADERS: &str = "bin/shader-replace";

/// Copies a finished build from `dir` into the larp folder `install`:
/// - refuses while larp runs (checked again after the backup, before the first write);
/// - backs up `bin\larp.exe`, every file under `bin\shader-replace\` and the BUILD files into
///   `bin\previous\` (files the copy creates are recorded as added);
/// - copies `target\release\larp.exe`, mirrors `target\shader-replace` into
///   `bin\shader-replace` (files not in the build are deleted) and writes BUILD-LOCAL.txt;
/// - on any error after the backup, restores it (the older backup comes back too); the backup
///   is committed only after BUILD-LOCAL.txt is written.
///
/// Ok(Some(warning)): the build is installed, but the older backup could not be set aside
/// (`err.install_commit`); the backup stays pending until the user restores or discards it.
pub fn copy_outputs(lang: &str, install: &Path, dir: &Path, build: &LocalBuild, on_line: &dyn Fn(&str)) -> Result<Option<String>, String> {
    if install::larp_running() {
        return Err(tr(lang, "err.running").to_string());
    }
    if !install.is_dir() {
        return Err(trf(lang, "err.dir_not_found", &[("p", &install.display().to_string())]));
    }
    let exe = dir.join("target").join("release").join("larp.exe");
    let shaders = dir.join("target").join("shader-replace");
    if !exe.is_file() {
        return Err(trf(lang, "err.build_output_missing", &[("file", &exe.display().to_string())]));
    }
    if !shaders.is_dir() {
        return Err(trf(lang, "err.build_output_missing", &[("file", &shaders.display().to_string())]));
    }
    let read_err = |p: &Path, e: std::io::Error| {
        trf(lang, "err.read_file", &[("file", &p.display().to_string()), ("e", &e.to_string())])
    };
    let new_files = files_under(&shaders).map_err(|e| read_err(&shaders, e))?;
    let dst_root = join_rel(install, SHADERS);
    let old_files = files_under(&dst_root).map_err(|e| read_err(&dst_root, e))?;
    let new_keys: HashSet<String> = new_files.iter().map(|f| f.to_lowercase()).collect();
    let old_keys: HashSet<String> = old_files.iter().map(|f| f.to_lowercase()).collect();
    let stale: Vec<&String> = old_files.iter().filter(|f| !new_keys.contains(&f.to_lowercase())).collect();

    let mut rels = vec!["bin/larp.exe".to_string()];
    rels.extend(old_files.iter().map(|f| format!("{SHADERS}/{f}")));
    let added: Vec<String> = new_files
        .iter()
        .filter(|f| !old_keys.contains(&f.to_lowercase()))
        .map(|f| format!("{SHADERS}/{f}"))
        .collect();
    on_line(tr(lang, "msg.install_backup"));
    let rel_refs: Vec<&str> = rels.iter().map(String::as_str).collect();
    let added_refs: Vec<&str> = added.iter().map(String::as_str).collect();
    // staged, as install_zip does: the backup stays pending and the older one is kept in
    // `previous.old` until the copy is complete, so a failure or a crash loses neither
    install::stage_backup(lang, install, &rel_refs, &added_refs)?;
    // the backup took a moment: check again right before the first live file is written
    if install::larp_running() {
        return Err(match install::unstage_backup(lang, install) {
            Ok(()) => tr(lang, "err.running").to_string(),
            Err(re) => trf(lang, "err.install_restore_failed", &[("e", tr(lang, "err.running")), ("restore", &re)]),
        });
    }

    on_line(tr(lang, "msg.build_copy"));
    let copied = (|| -> Result<(), String> {
        let put = |src: &Path, dst: &Path| -> Result<(), String> {
            let w = |e: std::io::Error| trf(lang, "err.write_file", &[("file", &dst.display().to_string()), ("e", &e.to_string())]);
            if let Some(parent) = dst.parent() {
                fs::create_dir_all(parent).map_err(w)?;
            }
            // `<file>.new`, flushed, then renamed over the live file
            crate::durable::replace_with_copy(src, dst).map_err(w)
        };
        put(&exe, &install.join("bin").join("larp.exe"))?;
        for f in &new_files {
            put(&join_rel(&shaders, f), &join_rel(&dst_root, f))?;
        }
        for f in &stale {
            let p = join_rel(&dst_root, f);
            fs::remove_file(&p)
                .map_err(|e| trf(lang, "err.write_file", &[("file", &p.display().to_string()), ("e", &e.to_string())]))?;
            // folders the build no longer has go too, once empty
            let mut d = p.parent().map(Path::to_path_buf);
            while let Some(dir) = d.filter(|d| d.starts_with(&dst_root) && *d != dst_root) {
                if fs::remove_dir(&dir).is_err() {
                    break;
                }
                d = dir.parent().map(Path::to_path_buf);
            }
        }
        #[cfg(test)]
        if hooks::FAIL_COPY.with(|c| c.get()) {
            return Err("injected copy failure".to_string());
        }
        let bl = install.join("BUILD-LOCAL.txt");
        crate::durable::write_atomic(&bl, format_build_local(build, &local_now()).as_bytes())
            .map_err(|e| trf(lang, "err.write_file", &[("file", &bl.display().to_string()), ("e", &e.to_string())]))
    })();
    if let Err(e) = copied {
        on_line(tr(lang, "msg.install_restoring"));
        return Err(match install::restore(lang, install) {
            Ok(()) => trf(lang, "err.install_failed", &[("e", &e)]),
            Err(re) => trf(lang, "err.install_restore_failed", &[("e", &e), ("restore", &re)]),
        });
    }
    // the job's done message names the commit
    Ok(install::commit_backup(install).err().map(|e| trf(lang, "err.install_commit", &[("e", &e)])))
}

#[cfg(test)]
#[path = "build_tests.rs"]
mod tests;
