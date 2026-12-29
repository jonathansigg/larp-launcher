//! Local AI assistants (System page, "KI-Assistenten"): the user's own agent CLIs – Claude Code
//! (`claude`), Gemini CLI (`gemini`) and the OpenAI Codex CLI (`codex`) – found on this PC and,
//! when the user switched one on, run for a deeper analysis of a failed job ("Mit KI um Hilfe
//! fragen"), a crash or the Logs page's performance analysis.
//!
//! Nothing is installed and nothing is sent unless the user clicks: the prompt (already
//! redacted by `aihelp`/`crash`, masked once more here) goes on stdin to the CLI, which talks to
//! its provider with the user's own login; costs and limits are the user's plan. Every run is
//! one-shot and non-interactive, in a fresh empty folder under `%TEMP%` (so the agent cannot see
//! or touch the larp folder or any repo), read-only where the CLI supports it, never with a
//! permission-bypass flag. The flags are checked against the CLI's own `--help` first.
//!
//! The answer streams to the UI as `ai-line` events (`{ run, text, kind }`, kind `text` for the
//! answer, `info` for the CLI's own notes) and ends with `ai-done` (`{ run, ok, msg }`).

use crate::i18n::{tr, trf};
pub use crate::records::AiSettings;
use crate::{adapted, aifix};
use serde::Serialize;
use std::collections::BTreeMap;
use std::io::{BufRead, BufReader, Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{mpsc, Arc, Mutex};
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter};

/// A supported agent CLI.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Agent {
    pub id: &'static str,
    pub name: &'static str,
    /// The provider the prompt goes to.
    pub provider: &'static str,
    /// The program's name (without extension).
    pub bin: &'static str,
    /// The official install commands on Windows (shown with a copy button; never run by the
    /// launcher).
    pub install: &'static [&'static str],
    /// The same on Linux: `install_linux` picks one of these for this PC.
    pub linux: LinuxInstall,
    /// The official docs page.
    pub docs: &'static str,
}

/// The ways to get an agent on Linux.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LinuxInstall {
    /// The package in pacman's repositories, where they have it.
    pacman: &'static str,
    /// The vendor's own installer: the script's address and the shell it is for.
    script: Option<(&'static str, &'static str)>,
    /// The formula in Homebrew, for an agent without an installer.
    brew: &'static str,
    /// The npm package.
    npm: &'static str,
}

pub const AGENTS: [Agent; 3] = [
    Agent {
        id: "claude",
        name: "Claude Code",
        provider: "Anthropic",
        bin: "claude",
        install: &["irm https://claude.ai/install.ps1 | iex", "npm install -g @anthropic-ai/claude-code"],
        linux: LinuxInstall {
            pacman: "claude-code",
            script: Some(("https://claude.ai/install.sh", "bash")),
            brew: "claude-code",
            npm: "@anthropic-ai/claude-code",
        },
        docs: "https://docs.anthropic.com/en/docs/claude-code/setup",
    },
    Agent {
        id: "gemini",
        name: "Gemini CLI",
        provider: "Google",
        bin: "gemini",
        install: &["npm install -g @google/gemini-cli"],
        linux: LinuxInstall { pacman: "gemini-cli", script: None, brew: "gemini-cli", npm: "@google/gemini-cli" },
        docs: "https://github.com/google-gemini/gemini-cli",
    },
    Agent {
        id: "codex",
        name: "Codex CLI",
        provider: "OpenAI",
        bin: "codex",
        install: &["npm install -g @openai/codex"],
        linux: LinuxInstall {
            pacman: "openai-codex",
            script: Some(("https://chatgpt.com/codex/install.sh", "sh")),
            brew: "codex",
            npm: "@openai/codex",
        },
        docs: "https://developers.openai.com/codex/cli",
    },
];

/// The one command that installs an agent on a Linux PC, by what that PC has: `has` tells
/// whether a program is there, `in_pacman` whether pacman's repositories hold a package,
/// `image` whether the system is an image without a package manager (Bazzite, Silverblue).
/// The distribution's own package comes first (it is updated with the system), then the
/// vendor's installer, then npm into `~/.local`, which needs no root.
pub fn install_linux(l: &LinuxInstall, has: &dyn Fn(&str) -> bool, in_pacman: &dyn Fn(&str) -> bool, image: bool) -> String {
    if has("pacman") && !image && in_pacman(l.pacman) {
        return format!("sudo pacman -S {}", l.pacman);
    }
    if let Some((url, shell)) = l.script {
        // Ubuntu comes without curl
        let get = if has("curl") || !has("wget") { "curl -fsSL" } else { "wget -qO-" };
        return format!("{get} {url} | {shell}");
    }
    if !has("npm") && has("brew") {
        return format!("brew install {}", l.brew);
    }
    let npm = format!("npm install -g --prefix ~/.local {}", l.npm);
    const NPM: [(&str, &str); 5] = [
        ("pacman", "sudo pacman -S npm"),
        ("apt", "sudo apt install npm"),
        ("dnf", "sudo dnf install npm"),
        ("zypper", "sudo zypper install npm"),
        ("apk", "sudo apk add npm"),
    ];
    match NPM.iter().find(|(manager, _)| has(manager)) {
        Some((_, first)) if !has("npm") && !image => format!("{first} && {npm}"),
        _ => npm,
    }
}

/// The install commands to show for `a` on this PC.
fn install_commands(a: &Agent) -> Vec<String> {
    if !cfg!(target_os = "linux") {
        return a.install.iter().map(|c| c.to_string()).collect();
    }
    let path = std::env::var("PATH").unwrap_or_default();
    let has = |bin: &str| find_in(bin, &search_dirs(&path, &env_var, bin)).is_some();
    let in_pacman = |pkg: &str| {
        Command::new("pacman")
            .args(["-Si", pkg])
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .is_ok_and(|s| s.success())
    };
    // SteamOS has pacman, on a system it keeps read-only
    let image = Path::new("/run/ostree-booted").exists()
        || std::fs::read_to_string("/etc/os-release").is_ok_and(|t| t.lines().any(|l| l == "ID=steamos"));
    vec![install_linux(&a.linux, &has, &in_pacman, image)]
}

pub fn agent(id: &str) -> Option<&'static Agent> {
    AGENTS.iter().find(|a| a.id == id)
}

/// The longest a run may take before it is stopped.
pub const RUN_TIMEOUT: Duration = Duration::from_secs(5 * 60);
/// `--version` and `--help` must answer within this.
const PROBE_TIMEOUT: Duration = Duration::from_secs(20);
/// The prompt's size limit in characters (after the preamble).
pub const PROMPT_MAX_CHARS: usize = 14_000;

// ---------------------------------------------------------------- settings (launcher.json)

impl AiSettings {
    /// Known ids only, each once, in `AGENTS` order; the default one of them (else the first).
    pub fn normalized(mut self) -> Self {
        self.enabled = AGENTS.iter().filter(|a| self.enabled.iter().any(|e| e == a.id)).map(|a| a.id.to_string()).collect();
        if !self.default.as_ref().is_some_and(|d| self.enabled.contains(d)) {
            self.default = self.enabled.first().cloned();
        }
        self
    }
}

// ---------------------------------------------------------------- detection

/// Where an agent CLI may be: every PATH folder, then the usual install places (the native
/// Claude installer's `%USERPROFILE%\.local\bin`, npm's `%APPDATA%\npm`, winget's links, pnpm,
/// bun, scoop, volta, `%LOCALAPPDATA%\Programs\<bin>`, Node's own folder). Each folder once.
pub fn search_dirs(path_var: &str, env: &dyn Fn(&str) -> Option<String>, bin: &str) -> Vec<PathBuf> {
    let mut v: Vec<PathBuf> = std::env::split_paths(path_var).filter(|p| !p.as_os_str().is_empty()).collect();
    let var = |n: &str| env(n).filter(|s| !s.trim().is_empty()).map(PathBuf::from);
    if cfg!(not(windows)) {
        if let Some(home) = var("HOME") {
            for sub in [".local/bin", ".claude/local", ".bun/bin", ".volta/bin", ".npm-global/bin", ".local/share/pnpm"] {
                v.push(home.join(sub));
            }
        }
        v.extend(["/usr/local/bin", "/usr/bin"].map(PathBuf::from));
    }
    if let Some(home) = var("USERPROFILE") {
        for sub in [".local\\bin", ".bun\\bin", "scoop\\shims", ".volta\\bin"] {
            v.push(home.join(sub));
        }
    }
    if let Some(appdata) = var("APPDATA") {
        v.push(appdata.join("npm"));
    }
    if let Some(local) = var("LOCALAPPDATA") {
        v.push(local.join("Microsoft\\WinGet\\Links"));
        v.push(local.join("pnpm"));
        v.push(local.join("Volta\\bin"));
        v.push(local.join("Programs").join(bin));
        v.push(local.join("Programs").join(bin).join("bin"));
    }
    if let Some(pf) = var("ProgramFiles") {
        v.push(pf.join("nodejs"));
    }
    let mut seen = std::collections::BTreeSet::new();
    v.retain(|p| seen.insert(p.to_string_lossy().trim_end_matches(['\\', '/']).to_lowercase()));
    v
}

/// The first `<bin>.exe`, `<bin>.cmd` or `<bin>.bat` in `dirs` (an extensionless shell script
/// or a .ps1 shim cannot be started directly).
pub fn find_in(bin: &str, dirs: &[PathBuf]) -> Option<PathBuf> {
    #[cfg(not(windows))]
    {
        use std::os::unix::fs::PermissionsExt;
        let runs = |p: &PathBuf| std::fs::metadata(p).is_ok_and(|m| m.is_file() && m.permissions().mode() & 0o111 != 0);
        dirs.iter().map(|d| d.join(bin)).find(runs)
    }
    #[cfg(windows)]
    dirs.iter().find_map(|d| ["exe", "cmd", "bat"].iter().map(|ext| d.join(format!("{bin}.{ext}"))).find(|p| p.is_file()))
}

/// The version in a `--version` output: the first word that looks like `1.2` or `1.2.3`
/// (with an optional `-beta.1` style suffix), e.g. "2.1.339 (Claude Code)", "0.72.0",
/// "codex-cli 0.46.0", "v1.0.0".
pub fn parse_version(out: &str) -> Option<String> {
    out.split(|c: char| c.is_whitespace() || c == '(' || c == ')' || c == ',').find_map(|w| {
        let w = w.trim_start_matches('v');
        let core_end = w.find(|c: char| !(c.is_ascii_digit() || c == '.')).unwrap_or(w.len());
        let core = w[..core_end].trim_end_matches('.');
        let parts: Vec<&str> = core.split('.').collect();
        if parts.len() < 2 || parts.iter().any(|p| p.is_empty()) {
            return None;
        }
        let rest = &w[core_end..];
        let suffix = rest
            .strip_prefix('-')
            .filter(|s| !s.is_empty() && s.chars().all(|c| c.is_ascii_alphanumeric() || c == '.'))
            .map(|s| format!("-{s}"))
            .unwrap_or_default();
        Some(format!("{core}{suffix}"))
    })
}

/// What the KI-Assistenten card shows of one agent.
#[derive(Debug, Clone, Serialize)]
pub struct AgentView {
    pub id: &'static str,
    pub name: &'static str,
    pub provider: &'static str,
    pub found: bool,
    pub path: Option<String>,
    /// None when found but `--version` gave nothing usable.
    pub version: Option<String>,
    /// Empty once it is found.
    pub install: Vec<String>,
    /// Where they are typed: "powershell" or "terminal".
    pub shell: &'static str,
    pub docs: &'static str,
    pub enabled: bool,
    pub is_default: bool,
}

#[derive(Debug, Clone)]
struct Found {
    path: PathBuf,
    version: Option<String>,
}

/// The last detection (refreshed on demand).
static DETECTED: Mutex<Option<BTreeMap<&'static str, Option<Found>>>> = Mutex::new(None);

fn env_var(n: &str) -> Option<String> {
    std::env::var(n).ok()
}

/// A command for `path` without a console window; a .cmd/.bat shim runs through cmd.exe
/// (Rust quotes its arguments for it).
fn command_for(path: &Path) -> Command {
    let mut c = crate::procs::command(&path.to_string_lossy());
    c.env("NO_COLOR", "1");
    // a group of its own, so `kill_tree` reaches its children
    #[cfg(not(windows))]
    std::os::unix::process::CommandExt::process_group(&mut c, 0);
    c
}

/// Kills `child` and everything it started (a .cmd shim's node, the agent's own children).
fn kill_tree(child: &mut std::process::Child) {
    crate::procs::kill_descendants(child);
    let _ = child.kill();
    let _ = child.wait();
}

/// stdout and stderr of `path args` run in `cwd`, or None when it does not start, fails or
/// takes longer than `PROBE_TIMEOUT`.
fn probe(path: &Path, args: &[&str], cwd: &Path) -> Option<String> {
    let mut child =
        command_for(path).args(args).current_dir(cwd).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().ok()?;
    let read = |p: Option<Box<dyn Read + Send>>| {
        std::thread::spawn(move || {
            let mut s = Vec::new();
            if let Some(mut p) = p {
                let _ = p.read_to_end(&mut s);
            }
            s
        })
    };
    let out = read(child.stdout.take().map(|p| Box::new(p) as Box<dyn Read + Send>));
    let err = read(child.stderr.take().map(|p| Box::new(p) as Box<dyn Read + Send>));
    let start = Instant::now();
    let status = loop {
        match child.try_wait() {
            Ok(Some(s)) => break s,
            Ok(None) if start.elapsed() < PROBE_TIMEOUT => std::thread::sleep(Duration::from_millis(40)),
            _ => {
                kill_tree(&mut child);
                return None;
            }
        }
    };
    let mut text = String::from_utf8_lossy(&out.join().unwrap_or_default()).into_owned();
    text.push('\n');
    text.push_str(&String::from_utf8_lossy(&err.join().unwrap_or_default()));
    status.success().then_some(text)
}

fn detect_one(a: &Agent) -> Option<Found> {
    let path_var = std::env::var("PATH").unwrap_or_default();
    let path = find_in(a.bin, &search_dirs(&path_var, &env_var, a.bin))?;
    let version = probe(&path, &["--version"], &std::env::temp_dir()).and_then(|o| parse_version(&o));
    Some(Found { path, version })
}

/// Every agent looked for (in parallel; `--version` of a node CLI takes a moment).
fn detect(refresh: bool) -> BTreeMap<&'static str, Option<Found>> {
    if !refresh {
        if let Some(d) = crate::lock(&DETECTED).clone() {
            return d;
        }
    }
    let handles: Vec<_> = AGENTS.iter().map(|a| (a.id, std::thread::spawn(move || detect_one(a)))).collect();
    let d: BTreeMap<_, _> = handles.into_iter().map(|(id, h)| (id, h.join().ok().flatten())).collect();
    *crate::lock(&DETECTED) = Some(d.clone());
    d
}

fn views(found: &BTreeMap<&'static str, Option<Found>>, s: &AiSettings) -> Vec<AgentView> {
    AGENTS
        .iter()
        .map(|a| {
            let f = found.get(a.id).cloned().flatten();
            AgentView {
                id: a.id,
                name: a.name,
                provider: a.provider,
                found: f.is_some(),
                path: f.as_ref().map(|f| f.path.display().to_string()),
                version: f.and_then(|f| f.version),
                install: if found.get(a.id).is_some_and(|f| f.is_some()) { Vec::new() } else { install_commands(a) },
                shell: if cfg!(windows) { "powershell" } else { "terminal" },
                docs: a.docs,
                enabled: s.enabled.iter().any(|e| e == a.id),
                is_default: s.default.as_deref() == Some(a.id),
            }
        })
        .collect()
}

// ---------------------------------------------------------------- the run's arguments

/// Whether `help` lists `flag` as a whole word (`--tools` is not `--tools-x`).
pub fn has_flag(help: &str, flag: &str) -> bool {
    help.match_indices(flag).any(|(i, _)| {
        let before = help[..i].chars().next_back();
        let after = help[i + flag.len()..].chars().next();
        !before.is_some_and(|c| c.is_alphanumeric() || c == '-') && !after.is_some_and(|c| c.is_alphanumeric() || c == '-' || c == '_')
    })
}

/// Arguments no run may ever have: permission bypasses, auto-approval, write access.
pub const FORBIDDEN: [&str; 12] = [
    "--dangerously-skip-permissions",
    "--allow-dangerously-skip-permissions",
    "bypassPermissions",
    "acceptEdits",
    "--yolo",
    "-y",
    "yolo",
    "auto_edit",
    "--full-auto",
    "--dangerously-bypass-approvals-and-sandbox",
    "danger-full-access",
    "workspace-write",
];

/// How one run is started.
#[derive(Debug, Clone, PartialEq)]
pub struct RunSpec {
    pub args: Vec<String>,
    /// Claude's `--output-format stream-json` (JSON events, see `claude_event`); else plain text.
    pub stream_json: bool,
}

/// The arguments for `codex`'s help: its `exec` subcommand has the flags.
pub fn help_args(id: &str) -> &'static [&'static str] {
    if id == "codex" {
        &["exec", "--help"]
    } else {
        &["--help"]
    }
}

/// Gemini's `-p` text, appended to the prompt it reads on stdin (the prompt itself never goes
/// on the command line).
pub const GEMINI_INSTRUCTION: &str = "Answer the request above.";

/// Claude's tools denied when `--tools ""` is unknown to an older version.
const CLAUDE_DENIED: &str = "Bash,PowerShell,Edit,Write,MultiEdit,NotebookEdit,WebFetch,WebSearch,Task,Agent";

/// The one-shot, read-only arguments for agent `id` from its `--help` text (`help_args`); the
/// prompt goes on stdin. Err: the flags this version lacks, so the run is refused instead of
/// started without its safety flags.
pub fn run_spec(id: &str, help: &str) -> Result<RunSpec, Vec<&'static str>> {
    let s = |v: &[&str]| v.iter().map(|a| a.to_string()).collect::<Vec<_>>();
    let need = |flags: &[&'static str]| -> Result<(), Vec<&'static str>> {
        let missing: Vec<_> = flags.iter().copied().filter(|f| !has_flag(help, f)).collect();
        if missing.is_empty() {
            Ok(())
        } else {
            Err(missing)
        }
    };
    let spec = match id {
        "claude" => {
            need(&["--print", "--permission-mode"])?;
            if !help.contains("\"plan\"") && !help.contains(" plan") {
                return Err(vec!["--permission-mode plan"]);
            }
            let mut a = s(&["--print", "--permission-mode", "plan"]);
            let stream_json = help.contains("stream-json") && has_flag(help, "--output-format") && has_flag(help, "--verbose");
            if stream_json {
                a.extend(s(&["--output-format", "stream-json", "--verbose"]));
                if has_flag(help, "--include-partial-messages") {
                    a.push("--include-partial-messages".into());
                }
            } else if has_flag(help, "--output-format") {
                a.extend(s(&["--output-format", "text"]));
            }
            if has_flag(help, "--tools") {
                a.extend(s(&["--tools", ""]));
            } else if has_flag(help, "--disallowedTools") {
                a.extend(s(&["--disallowedTools", CLAUDE_DENIED]));
            } else {
                return Err(vec!["--tools"]);
            }
            for f in ["--strict-mcp-config", "--no-session-persistence"] {
                if has_flag(help, f) {
                    a.push(f.into());
                }
            }
            if has_flag(help, "--permission-prompts") {
                a.extend(s(&["--permission-prompts", "none"]));
            }
            RunSpec { args: a, stream_json }
        }
        "gemini" => {
            need(&["--prompt"])?;
            let mut a = Vec::new();
            // plan: read-only; without it, headless "default" leaves out every tool that would
            // ask (shell, edits)
            if has_flag(help, "--approval-mode") {
                let mode = if help.contains("\"plan\"") { "plan" } else { "default" };
                a.extend(s(&["--approval-mode", mode]));
            }
            // headless refuses an untrusted folder; ours is a fresh empty one
            if has_flag(help, "--skip-trust") {
                a.push("--skip-trust".into());
            }
            if has_flag(help, "--output-format") {
                a.extend(s(&["--output-format", "text"]));
            }
            a.extend(s(&["--prompt", GEMINI_INSTRUCTION]));
            RunSpec { args: a, stream_json: false }
        }
        "codex" => {
            need(&["--sandbox"])?;
            if !help.contains("read-only") {
                return Err(vec!["--sandbox read-only"]);
            }
            let mut a = s(&["exec", "--sandbox", "read-only"]);
            if has_flag(help, "--skip-git-repo-check") {
                a.push("--skip-git-repo-check".into());
            }
            if has_flag(help, "--color") {
                a.extend(s(&["--color", "never"]));
            }
            if has_flag(help, "--ephemeral") {
                a.push("--ephemeral".into());
            }
            // "-": the prompt from stdin
            if help.contains("stdin") {
                a.push("-".into());
            }
            RunSpec { args: a, stream_json: false }
        }
        _ => return Err(vec!["?"]),
    };
    debug_assert!(spec.args.iter().all(|a| !FORBIDDEN.contains(&a.as_str())));
    Ok(spec)
}

// ---------------------------------------------------------------- the prompt

/// What every run is told before the task: how it runs and how to answer.
pub const PREAMBLE: &str = "You are run once, non-interactively, by the larp Launcher (a Windows desktop app) to help its user. \
You are in an empty temporary folder: do not use tools, do not read, search or change files and do not run commands; \
answer only from the information below. Reply in Markdown: first a short diagnosis (most likely cause), then numbered, \
concrete steps the user can take. Keep it under about 400 words, and say so when something is uncertain. \
Names like <user>, <pc> and %USERPROFILE% are redactions.";

/// The text sent: the preamble, then `task` with the personal names masked by `mask`, capped at
/// `PROMPT_MAX_CHARS` characters.
pub fn agent_prompt(task: &str, mask: &dyn Fn(&str) -> String) -> String {
    let task = mask(task.trim());
    let task = if task.chars().count() > PROMPT_MAX_CHARS {
        let end = task.char_indices().nth(PROMPT_MAX_CHARS).map_or(task.len(), |(i, _)| i);
        format!("{} … [cut]", &task[..end])
    } else {
        task
    };
    format!("{PREAMBLE}\n\n{task}\n")
}

/// What goes on stdin: the instructions (`aifix`), then the prompt (`agent_prompt`).
pub fn run_prompt(instructions: &str, prompt: &str) -> String {
    format!(
        "{}

---

{prompt}",
        instructions.trim_end()
    )
}

/// Facts about the PC for the performance prompt.
#[derive(Debug, Clone, Default)]
pub struct PerfFacts {
    pub lang: String,
    pub launcher_version: String,
    pub build: String,
    pub windows: String,
    pub gpu: String,
    pub vram_gib: f64,
    pub ram_gib: f64,
    pub cores: u32,
}

/// Lines of play.log the performance prompt takes at most.
pub const PERF_LOG_LINES: usize = 40;

/// The newest error and warning lines of `log` (larp's tracing levels), else its last lines;
/// at most `PERF_LOG_LINES`, each capped.
pub fn perf_log_excerpt(log: &str) -> Vec<String> {
    let all: Vec<&str> = log.lines().filter(|l| !l.trim().is_empty()).collect();
    let marked: Vec<&str> = all
        .iter()
        .copied()
        .filter(|l| {
            let u = l.get(..80.min(l.len())).unwrap_or(l);
            u.contains(" ERROR ") || u.contains(" WARN ") || u.contains("ERROR:") || u.contains("WARN:")
        })
        .collect();
    let pick = if marked.is_empty() { &all } else { &marked };
    pick[pick.len().saturating_sub(PERF_LOG_LINES)..].iter().map(|l| crate::crash::cap_line(l)).collect()
}

/// The performance prompt: the findings of the Logs page's analysis and an excerpt of play.log.
pub fn perf_prompt(f: &PerfFacts, a: &crate::perf::Analysis, partial: bool, log: &[String]) -> String {
    use std::fmt::Write as _;
    let mut p = String::new();
    let _ = writeln!(p, "Please answer in {}.\n", crate::aihelp::language_name(&f.lang));
    let _ = writeln!(
        p,
        "The larp Launcher analysed play.log after a game session (larp runs a console game on PC). Please explain the performance findings below in plain words, what most likely limits the frame rate or causes hitches on this PC, and which settings or steps would help most, in order of impact."
    );
    let _ = writeln!(p, "\n--- Context ---\n{}", crate::aihelp::LAUNCHER_CONTEXT);
    let _ = writeln!(p, "\n--- System ---");
    let _ = writeln!(p, "Launcher version: {}", f.launcher_version);
    let _ = writeln!(p, "larp build: {}", f.build);
    let _ = writeln!(p, "Windows: {}", f.windows);
    let _ = writeln!(p, "GPU: {} ({:.0} GB VRAM)", f.gpu, f.vram_gib);
    let _ = writeln!(p, "RAM: {:.0} GB, logical processors: {}", f.ram_gib, f.cores);
    let _ = writeln!(p, "\n--- Frame times{} ---", if partial { " (end of a large play.log)" } else { "" });
    match &a.summary {
        Some(s) => {
            let _ = writeln!(
                p,
                "avg {:.1} fps, 1% low {:.1} fps, median frame {:.1} ms, {} of {} windows (~5 s each) with hitches{}",
                s.avg_fps,
                s.low1_fps,
                s.median_ms,
                s.hitches,
                s.windows,
                s.target_fps.map(|t| format!(", title's target {t:.0} fps")).unwrap_or_default()
            );
        }
        None => {
            let _ = writeln!(p, "{}", if a.has_reports { "(no summary)" } else { "(play.log has no frame reports)" });
        }
    }
    let _ = writeln!(p, "\n--- Findings ({}) ---", a.findings.len());
    if a.findings.is_empty() {
        let _ = writeln!(p, "(none)");
    }
    for (n, fd) in a.findings.iter().enumerate() {
        let sev = serde_json::to_value(fd.severity).ok().and_then(|v| v.as_str().map(str::to_string)).unwrap_or_default();
        let params: Vec<String> = fd.params.iter().map(|(k, v)| format!("{k}={v}")).collect();
        let _ = writeln!(p, "{}. [{sev}] {} {}", n + 1, fd.id, params.join(", "));
        for ev in fd.evidence.iter().take(3) {
            let _ = writeln!(p, "   log line {}: {}", ev.line, crate::crash::cap_line(ev.text.trim()));
        }
        for sg in &fd.suggestions {
            let set =
                sg.set.as_ref().map(|s| format!(" (set {}.{} = {}, now {})", s.section, s.key, s.value, s.current)).unwrap_or_default();
            let params: Vec<String> = sg.params.iter().map(|(k, v)| format!("{k}={v}")).collect();
            let _ = writeln!(p, "   suggestion: {} {}{set}", sg.id, params.join(", "));
        }
    }
    let _ = writeln!(p, "\n--- play.log excerpt (errors and warnings, else the end; {} lines) ---", log.len());
    for l in log {
        let _ = writeln!(p, "{l}");
    }
    p
}

// ---------------------------------------------------------------- Claude's stream-json

/// One line of `claude -p --output-format stream-json`.
#[derive(Debug, Clone, PartialEq)]
pub enum ClaudeEvent {
    /// A piece of the answer as it is written (`--include-partial-messages`).
    Delta(String),
    /// A whole assistant message's text.
    Text(String),
    /// The end: success and the result text (the error for a failed run).
    Done { ok: bool, text: String },
    /// Anything else (init, tool events, a non-JSON line's text as `Other(Some)`).
    Other(Option<String>),
}

pub fn claude_event(line: &str) -> ClaudeEvent {
    let Ok(v) = serde_json::from_str::<serde_json::Value>(line) else {
        let t = line.trim();
        return ClaudeEvent::Other((!t.is_empty()).then(|| t.to_string()));
    };
    let s = |v: &serde_json::Value| v.as_str().unwrap_or_default().to_string();
    match v["type"].as_str() {
        Some("stream_event") => {
            let e = &v["event"];
            if e["type"] == "content_block_delta" && e["delta"]["type"] == "text_delta" {
                ClaudeEvent::Delta(s(&e["delta"]["text"]))
            } else {
                ClaudeEvent::Other(None)
            }
        }
        Some("assistant") => {
            let text: String = v["message"]["content"]
                .as_array()
                .map(|c| c.iter().filter(|b| b["type"] == "text").map(|b| s(&b["text"])).collect())
                .unwrap_or_default();
            if text.is_empty() {
                ClaudeEvent::Other(None)
            } else {
                ClaudeEvent::Text(text)
            }
        }
        Some("result") => {
            ClaudeEvent::Done { ok: v["is_error"] != true && v["subtype"].as_str().is_none_or(|t| t == "success"), text: s(&v["result"]) }
        }
        _ => ClaudeEvent::Other(None),
    }
}

/// Pieces of text in, whole lines out (the last line when `finish` is called).
#[derive(Debug, Default)]
pub struct LineBuf {
    buf: String,
}

impl LineBuf {
    pub fn push(&mut self, piece: &str) -> Vec<String> {
        self.buf.push_str(piece);
        let mut out = Vec::new();
        while let Some(i) = self.buf.find('\n') {
            out.push(self.buf[..i].trim_end_matches('\r').to_string());
            self.buf.drain(..=i);
        }
        out
    }

    pub fn finish(&mut self) -> Option<String> {
        let rest = std::mem::take(&mut self.buf);
        (!rest.is_empty()).then_some(rest)
    }
}

// ---------------------------------------------------------------- running

#[derive(Clone, Serialize)]
struct AiLine<'a> {
    run: u64,
    text: &'a str,
    kind: &'a str,
}

#[derive(Clone, Serialize)]
struct AiDone {
    run: u64,
    ok: bool,
    msg: String,
}

/// The running analysis' cancel flag (one at a time).
static RUNNING: Mutex<Option<Arc<AtomicBool>>> = Mutex::new(None);
static RUN_SEQ: AtomicU64 = AtomicU64::new(0);
/// `--help` texts per program path and version.
static HELP: Mutex<BTreeMap<String, String>> = Mutex::new(BTreeMap::new());

fn help_text(a: &Agent, path: &Path, version: Option<&str>) -> Option<String> {
    let key = format!("{}|{}", path.display(), version.unwrap_or(""));
    if let Some(h) = crate::lock(&HELP).get(&key) {
        return Some(h.clone());
    }
    let h = probe(path, help_args(a.id), &std::env::temp_dir())?;
    crate::lock(&HELP).insert(key, h.clone());
    Some(h)
}

/// A fresh, empty folder for one run.
fn run_dir() -> std::io::Result<PathBuf> {
    let d = std::env::temp_dir().join("larp-launcher-ai").join(format!(
        "run-{}-{}",
        std::process::id(),
        RUN_SEQ.fetch_add(1, Ordering::SeqCst)
    ));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d)?;
    Ok(d)
}

enum Out {
    Stdout(String),
    Stderr(String),
}

/// Every line of `r` (empty ones too: they are paragraphs in the answer), lossy decoded.
fn pump(r: impl Read, tx: mpsc::Sender<Out>, wrap: fn(String) -> Out) {
    let mut r = BufReader::new(r);
    let mut buf = Vec::new();
    loop {
        buf.clear();
        match r.read_until(b'\n', &mut buf) {
            Ok(0) | Err(_) => break,
            Ok(_) => {
                let l = String::from_utf8_lossy(&buf).trim_end_matches(['\r', '\n']).to_string();
                if tx.send(wrap(l)).is_err() {
                    break;
                }
            }
        }
    }
}

/// Runs agent `a` at `path` with `prompt` on stdin, `files` (name, text) written into its fresh
/// folder first (the instruction file it loads by itself); every answer line goes to
/// `emit(text, kind)`. Ok(true) when the run ended well, Err its message in `lang`.
#[allow(clippy::too_many_arguments)]
fn run_agent(
    lang: &str,
    a: &Agent,
    path: &Path,
    spec: &RunSpec,
    prompt: &str,
    files: &[(&str, &str)],
    cancel: &AtomicBool,
    emit: &dyn Fn(&str, &str),
) -> Result<(), String> {
    let dir = run_dir().map_err(|e| trf(lang, "ai.spawn_failed", &[("e", &e.to_string())]))?;
    let res = (|| {
        for (name, text) in files {
            std::fs::write(dir.join(name), text).map_err(|e| trf(lang, "ai.spawn_failed", &[("e", &e.to_string())]))?;
        }
        let mut child = command_for(path)
            .args(&spec.args)
            .current_dir(&dir)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .map_err(|e| trf(lang, "ai.spawn_failed", &[("e", &e.to_string())]))?;
        if let Some(mut stdin) = child.stdin.take() {
            let p = prompt.to_string();
            std::thread::spawn(move || {
                let _ = stdin.write_all(p.as_bytes());
                // dropped: closed, the CLI sees the prompt's end
            });
        }
        let (tx, rx) = mpsc::channel::<Out>();
        if let Some(o) = child.stdout.take() {
            let tx = tx.clone();
            std::thread::spawn(move || pump(o, tx, Out::Stdout));
        }
        if let Some(e) = child.stderr.take() {
            let tx = tx.clone();
            std::thread::spawn(move || pump(e, tx, Out::Stderr));
        }
        drop(tx);
        let start = Instant::now();
        let mut lines = LineBuf::default();
        let mut saw_delta = false;
        let mut answered = false;
        let mut failure: Option<String> = None;
        let mut exited: Option<(std::process::ExitStatus, Instant)> = None;
        let text = |t: &str, answered: &mut bool| {
            *answered = true;
            emit(t, "text");
        };
        loop {
            match rx.recv_timeout(Duration::from_millis(50)) {
                Ok(Out::Stderr(l)) => {
                    if !l.trim().is_empty() {
                        emit(&l, "info");
                    }
                }
                Ok(Out::Stdout(l)) if !spec.stream_json => text(&l, &mut answered),
                Ok(Out::Stdout(l)) => match claude_event(&l) {
                    ClaudeEvent::Delta(d) => {
                        saw_delta = true;
                        for l in lines.push(&d) {
                            text(&l, &mut answered);
                        }
                    }
                    ClaudeEvent::Text(t) => {
                        if saw_delta {
                            // the message is complete: its last line, and a gap before the next
                            if let Some(rest) = lines.finish() {
                                text(&rest, &mut answered);
                            }
                        } else {
                            for l in t.lines() {
                                text(l, &mut answered);
                            }
                        }
                    }
                    ClaudeEvent::Done { ok, text: t } => {
                        if let Some(rest) = lines.finish() {
                            text(&rest, &mut answered);
                        }
                        if !ok {
                            failure = Some(if t.trim().is_empty() { tr(lang, "ai.failed").to_string() } else { t });
                        } else if !answered && !t.trim().is_empty() {
                            for l in t.lines() {
                                text(l, &mut answered);
                            }
                        }
                    }
                    ClaudeEvent::Other(Some(t)) => emit(&t, "info"),
                    ClaudeEvent::Other(None) => {}
                },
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
                        return Err(tr(lang, "ai.cancelled").to_string());
                    }
                    if start.elapsed() > RUN_TIMEOUT {
                        kill_tree(&mut child);
                        return Err(trf(lang, "ai.timeout", &[("min", &(RUN_TIMEOUT.as_secs() / 60).to_string())]));
                    }
                    match child.try_wait() {
                        Ok(Some(st)) => exited = Some((st, Instant::now())),
                        Ok(None) => {}
                        Err(e) => {
                            kill_tree(&mut child);
                            return Err(trf(lang, "ai.spawn_failed", &[("e", &e.to_string())]));
                        }
                    }
                }
                Some((_, at)) if at.elapsed() > Duration::from_secs(2) => break,
                Some(_) => {}
            }
        }
        if let Some(rest) = lines.finish() {
            text(&rest, &mut answered);
        }
        let (status, _) = exited.expect("the loop ends after the exit");
        if let Some(f) = failure {
            return Err(f);
        }
        if !status.success() {
            let code = status.code().map_or("?".to_string(), |c| c.to_string());
            return Err(trf(lang, "ai.exit_code", &[("name", a.name), ("code", &code)]));
        }
        if !answered {
            return Err(tr(lang, "ai.no_answer").to_string());
        }
        Ok(())
    })();
    let _ = std::fs::remove_dir_all(&dir);
    res
}

/// The settings with the stored choice.
fn settings() -> AiSettings {
    crate::paths::load_state().ai_agents.normalized()
}

// ---------------------------------------------------------------- commands

/// The agents and whether each is installed (detected once per session, again with `refresh`).
#[tauri::command]
pub async fn ai_agents_list(refresh: bool) -> Result<Vec<AgentView>, String> {
    crate::blocking(move || {
        let found = detect(refresh);
        views(&found, &settings())
    })
    .await
}

/// Stores which agents are switched on and the default one.
#[tauri::command]
pub async fn ai_agents_set(enabled: Vec<String>, default: Option<String>) -> Result<AiSettings, String> {
    crate::blocking(move || {
        let _l = crate::lock(&crate::STATE_LOCK);
        let mut st = crate::paths::load_state();
        let user_instructions = std::mem::take(&mut st.ai_agents.user_instructions);
        st.ai_agents = AiSettings { enabled, default, user_instructions }.normalized();
        crate::paths::save_state(&st).map_err(|e| trf(st.lang(), "err.save_choice", &[("e", &e.to_string())]))?;
        Ok(st.ai_agents)
    })
    .await?
}

/// The performance prompt from the current play.log's analysis (names masked).
#[tauri::command]
pub async fn ai_perf_prompt() -> Result<String, String> {
    crate::blocking(|| {
        let (dir, lang) = crate::current();
        let r = crate::logs::analyze(&lang, &dir, true).ok_or_else(|| tr(&lang, "ai.no_play_log").to_string())?;
        let log = crate::logs::resolve(&dir, "logs/play.log")
            .and_then(|e| crate::logs::read_tail(Path::new(&e.path), None, 512 * 1024, false).ok())
            .map(|c| perf_log_excerpt(&c.text))
            .unwrap_or_default();
        let log: Vec<String> = log.iter().map(|l| crate::logs::mask(l)).collect();
        let hw = &crate::hardware_cached().hw;
        let installed = crate::paths::is_larp_dir(&dir);
        let facts = PerfFacts {
            lang: lang.clone(),
            launcher_version: env!("CARGO_PKG_VERSION").to_string(),
            build: if installed { crate::source::build_label(&dir) } else { "not installed".into() },
            windows: format!("{} ({})", hw.windows, if hw.x64 { "64-bit" } else { "not 64-bit" }),
            gpu: hw.gpu_name.clone(),
            vram_gib: hw.vram_gib,
            ram_gib: hw.ram_gib,
            cores: hw.cores,
        };
        Ok(crate::logs::mask(&perf_prompt(&facts, &r.analysis, r.partial, &log)))
    })
    .await?
}

/// Runs agent `agent` (None: the default one) with `prompt` as run `run`: the answer comes as
/// `ai-line` events, the end as `ai-done`. Err when it cannot start (not switched on, not
/// installed, flags unknown, another run going).
#[tauri::command]
pub async fn ai_run(app: AppHandle, run: u64, agent: Option<String>, prompt: String) -> Result<String, String> {
    crate::blocking(move || {
        let lang = crate::lang();
        let s = settings();
        let id = agent.or(s.default.clone()).ok_or_else(|| tr(&lang, "ai.none_enabled").to_string())?;
        let a = self::agent(&id).filter(|_| s.enabled.contains(&id)).ok_or_else(|| tr(&lang, "ai.none_enabled").to_string())?;
        let found = detect(false).get(a.id).cloned().flatten().or_else(|| detect(true).get(a.id).cloned().flatten());
        let f = found.ok_or_else(|| trf(&lang, "ai.not_found", &[("name", a.name)]))?;
        let help = help_text(a, &f.path, f.version.as_deref()).ok_or_else(|| trf(&lang, "ai.help_failed", &[("name", a.name)]))?;
        let spec = run_spec(a.id, &help).map_err(|m| trf(&lang, "ai.flags_unknown", &[("name", a.name), ("flags", &m.join(", "))]))?;
        let cancel = {
            let mut r = crate::lock(&RUNNING);
            if r.is_some() {
                return Err(tr(&lang, "ai.busy").to_string());
            }
            let c = Arc::new(AtomicBool::new(false));
            *r = Some(c.clone());
            c
        };
        // the instructions: the file the CLI loads by itself, and in front of the prompt
        let instructions = crate::aifix::instructions_now();
        let prompt = run_prompt(&instructions, &agent_prompt(&prompt, &|t| crate::mask_personal(t)));
        let file = crate::aifix::instruction_file(a.id).unwrap_or("INSTRUCTIONS.md");
        let name = a.name.to_string();
        std::thread::spawn(move || {
            let emit = |text: &str, kind: &str| {
                let _ = app.emit("ai-line", AiLine { run, text, kind });
            };
            let res = run_agent(&lang, a, &f.path, &spec, &prompt, &[(file, &instructions)], &cancel, &emit);
            *crate::lock(&RUNNING) = None;
            let done = match res {
                Ok(()) => AiDone { run, ok: true, msg: String::new() },
                Err(msg) => AiDone { run, ok: false, msg },
            };
            let _ = app.emit("ai-done", done);
        });
        Ok(name)
    })
    .await?
}

/// Opens the official docs page of agent `id` (a fixed URL of `AGENTS`).
#[tauri::command]
pub async fn ai_open_docs(id: String) -> Result<(), String> {
    crate::blocking(move || {
        let lang = crate::lang();
        let a = agent(&id).ok_or_else(|| trf(&lang, "ai.not_found", &[("name", &id)]))?;
        crate::crash::open_url(a.docs).map_err(|e| trf(&lang, "err.open_chat", &[("e", &e)]))
    })
    .await?
}

/// Stops the running analysis (its whole process tree).
#[tauri::command]
pub fn ai_cancel() {
    if let Some(c) = crate::lock(&RUNNING).as_ref() {
        c.store(true, Ordering::SeqCst);
    }
}

/// An answer's text split into what is shown and the checked changes. The valid changes become
/// adapted recommendations (source `ai`) now that the user sees them; nothing is applied.
#[tauri::command]
pub async fn ai_parse_answer(text: String, agent: Option<String>) -> Result<aifix::ParsedAnswer, String> {
    crate::blocking(move || {
        let (dir, lang) = crate::current();
        let refs = aifix::current_refs(&lang, &dir);
        let p = aifix::parse_answer(&lang, &refs, &text);
        if !p.changes.is_empty() {
            let name = agent.as_deref().and_then(self::agent).map_or("AI", |a| a.name);
            let new = adapted::from_ai(&p.changes, name, &adapted::today(), &adapted::basis_now(&dir));
            adapted::update(&dir, |m| adapted::upsert(m, new));
        }
        p
    })
    .await
}

#[cfg(test)]
#[path = "aiagents_tests.rs"]
mod tests;
