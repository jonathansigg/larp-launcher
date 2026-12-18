use super::*;
use std::fs;

fn tmp(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("larp-launcher-aiagents-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&d);
    fs::create_dir_all(&d).unwrap();
    d
}

#[cfg(windows)]
#[test]
fn finds_clis_on_path_and_in_known_places() {
    let d = tmp("find");
    let (path_a, path_b, home, appdata, local) = (d.join("a"), d.join("b"), d.join("home"), d.join("appdata"), d.join("local"));
    for p in [&path_a, &path_b, &home.join(".local\\bin"), &appdata.join("npm"), &local.join("Programs\\codex")] {
        fs::create_dir_all(p).unwrap();
    }
    let path_var = std::env::join_paths([&path_a, &path_b]).unwrap().into_string().unwrap();
    let env = |n: &str| match n {
        "USERPROFILE" => Some(home.display().to_string()),
        "APPDATA" => Some(appdata.display().to_string()),
        "LOCALAPPDATA" => Some(local.display().to_string()),
        _ => None,
    };
    let dirs = |bin: &str| search_dirs(&path_var, &env, bin);
    // nothing installed
    assert_eq!(find_in("claude", &dirs("claude")), None);
    // an npm shim: the .cmd, not the extensionless sh script or the .ps1
    fs::write(appdata.join("npm\\gemini"), "#!/bin/sh").unwrap();
    fs::write(appdata.join("npm\\gemini.ps1"), "").unwrap();
    assert_eq!(find_in("gemini", &dirs("gemini")), None);
    fs::write(appdata.join("npm\\gemini.cmd"), "@echo off").unwrap();
    assert_eq!(find_in("gemini", &dirs("gemini")), Some(appdata.join("npm\\gemini.cmd")));
    // the native installer's folder, and PATH before it
    fs::write(home.join(".local\\bin\\claude.exe"), "").unwrap();
    assert_eq!(find_in("claude", &dirs("claude")), Some(home.join(".local\\bin\\claude.exe")));
    fs::write(path_b.join("claude.cmd"), "").unwrap();
    assert_eq!(find_in("claude", &dirs("claude")), Some(path_b.join("claude.cmd")));
    // .exe first within a folder
    fs::write(path_b.join("claude.exe"), "").unwrap();
    assert_eq!(find_in("claude", &dirs("claude")), Some(path_b.join("claude.exe")));
    // %LOCALAPPDATA%\Programs\<bin>
    fs::write(local.join("Programs\\codex\\codex.exe"), "").unwrap();
    assert_eq!(find_in("codex", &dirs("codex")), Some(local.join("Programs\\codex\\codex.exe")));
    // a folder named like the program is no program
    fs::create_dir_all(path_a.join("codex.exe")).unwrap();
    assert_eq!(find_in("codex", &dirs("codex")), Some(local.join("Programs\\codex\\codex.exe")));
    // each folder once (case, trailing slash)
    let p = format!("{};{}\\;{}", path_a.display(), path_a.display().to_string().to_uppercase(), path_a.display());
    let n = search_dirs(&p, &|_| None, "x").len();
    assert_eq!(n, 1);
    let _ = fs::remove_dir_all(&d);
}

#[test]
fn parses_versions() {
    for (out, v) in [
        ("2.1.339 (Claude Code)\n", Some("2.1.339")),
        ("0.72.0", Some("0.72.0")),
        ("codex-cli 0.46.0\n", Some("0.46.0")),
        ("v1.0.0", Some("1.0.0")),
        ("gemini 0.73.0-nightly.20261201\n", Some("0.73.0-nightly.20261201")),
        ("Loaded cached credentials.\n0.72.0\n", Some("0.72.0")),
        ("version 12", None),
        ("", None),
        ("1. step", None),
    ] {
        assert_eq!(parse_version(out).as_deref(), v, "{out:?}");
    }
}

#[test]
fn flags_are_whole_words() {
    let h = "  --tools <tools...>  x\n  -p, --print  y\n  --output-format <format>";
    assert!(has_flag(h, "--tools") && has_flag(h, "--print") && has_flag(h, "--output-format"));
    assert!(!has_flag("--tools-extra", "--tools"));
    assert!(!has_flag("--no-tools", "--tools"));
    assert!(!has_flag(h, "--verbose"));
}

/// Help texts as the CLIs print them (trimmed to the relevant lines; claude and gemini from the
/// versions on the dev PC, codex from its docs).
const CLAUDE_HELP: &str = r#"
  --allow-dangerously-skip-permissions  Enable bypassing all permission checks
  --dangerously-skip-permissions        Bypass all permission checks.
  --disallowedTools, --disallowed-tools <tools...>
  --include-partial-messages            Include partial message chunks as they
  --no-session-persistence              Don't save sessions to disk; they can't
  --output-format <format>              Output format (only works with --print):
                                        "text" (default), "json" (single
                                        result), or "stream-json" (realtime
  --permission-mode <mode>              Permission mode to use for the session
                                        (choices: "acceptEdits", "auto",
                                        "bypassPermissions", "manual",
                                        "dontAsk", "plan")
  --permission-prompts <target>         Who answers permission prompts with
  -p, --print                           Print response and exit (useful for
  --strict-mcp-config                   Only use MCP servers from --mcp-config,
  --tools <tools...>                    Built-in tools to make available: "" for
  --verbose                             Override the verbose setting
"#;

const GEMINI_HELP: &str = r#"
  -p, --prompt                    Run in non-interactive (headless) mode with the given prompt. Appended to input on stdin (if any).  [string]
      --skip-trust                Trust the current workspace for this session.  [boolean] [default: false]
  -y, --yolo                      Automatically accept all actions (aka YOLO mode)?  [boolean] [default: false]
      --approval-mode             Set the approval mode: default (prompt for approval), auto_edit (auto-approve edit tools), yolo (auto-approve all tools), plan (read-only mode)  [string] [choices: "default", "auto_edit", "yolo", "plan"]
  -o, --output-format             The format of the CLI output.  [string] [choices: "text", "json", "stream-json"]
"#;

const CODEX_HELP: &str = r#"
Run Codex non-interactively
Usage: codex exec [OPTIONS] [PROMPT]
  [PROMPT]  Initial instructions for the agent. If not provided as an argument (or if `-` is used), instructions are read from stdin
  -s, --sandbox <SANDBOX_MODE>  [possible values: read-only, workspace-write, danger-full-access]
      --full-auto  Convenience alias for low-friction sandboxed automatic execution
      --dangerously-bypass-approvals-and-sandbox  Skip all confirmation prompts
      --skip-git-repo-check  Allow running Codex outside a Git repository
      --color <COLOR>  [default: auto] [possible values: always, never, auto]
"#;

fn no_danger(spec: &RunSpec) {
    for a in &spec.args {
        assert!(!FORBIDDEN.contains(&a.as_str()), "forbidden {a} in {:?}", spec.args);
        assert!(!a.contains("dangerous") && !a.contains("bypass") && !a.contains("yolo"), "{a}");
    }
}

#[test]
fn claude_runs_read_only_with_the_prompt_on_stdin() {
    let s = run_spec("claude", CLAUDE_HELP).unwrap();
    no_danger(&s);
    assert!(s.stream_json);
    let a = s.args.join(" ");
    assert!(a.starts_with("--print --permission-mode plan --output-format stream-json --verbose --include-partial-messages"), "{a}");
    let at = s.args.iter().position(|x| x == "--tools").unwrap();
    assert_eq!(s.args[at + 1], "", "no tools at all");
    for f in ["--strict-mcp-config", "--no-session-persistence"] {
        assert!(s.args.iter().any(|x| x == f), "{f}");
    }
    assert!(a.contains("--permission-prompts none"));
    // an older version: tools denied by name, plain text
    let old =
        "  -p, --print\n  --permission-mode <mode> (choices: \"plan\")\n  --disallowedTools <tools...>\n  --output-format <format> text";
    let s = run_spec("claude", old).unwrap();
    no_danger(&s);
    assert!(!s.stream_json);
    assert_eq!(s.args, ["--print", "--permission-mode", "plan", "--output-format", "text", "--disallowedTools", CLAUDE_DENIED]);
    assert!(CLAUDE_DENIED.contains("Bash") && CLAUDE_DENIED.contains("Edit") && CLAUDE_DENIED.contains("Write"));
    // without plan mode, or any way to take the tools away: refused
    assert_eq!(run_spec("claude", "--print --tools"), Err(vec!["--permission-mode"]));
    assert!(run_spec("claude", "--print --permission-mode <mode> (choices: \"default\")").is_err());
    assert_eq!(run_spec("claude", "--print --permission-mode \"plan\""), Err(vec!["--tools"]));
}

#[test]
fn gemini_runs_in_plan_mode_with_the_prompt_on_stdin() {
    let s = run_spec("gemini", GEMINI_HELP).unwrap();
    no_danger(&s);
    assert!(!s.stream_json);
    assert_eq!(s.args, ["--approval-mode", "plan", "--skip-trust", "--output-format", "text", "--prompt", GEMINI_INSTRUCTION]);
    // an older version without plan: headless default (asks for nothing, so runs no tool)
    let s = run_spec("gemini", "-p, --prompt\n--approval-mode [choices: \"default\", \"auto_edit\", \"yolo\"]").unwrap();
    no_danger(&s);
    assert_eq!(s.args, ["--approval-mode", "default", "--prompt", GEMINI_INSTRUCTION]);
    assert_eq!(run_spec("gemini", "--yolo"), Err(vec!["--prompt"]));
}

#[test]
fn codex_runs_in_the_read_only_sandbox() {
    let s = run_spec("codex", CODEX_HELP).unwrap();
    no_danger(&s);
    assert_eq!(s.args, ["exec", "--sandbox", "read-only", "--skip-git-repo-check", "--color", "never", "-"]);
    assert_eq!(help_args("codex"), ["exec", "--help"]);
    assert_eq!(help_args("claude"), ["--help"]);
    // unknown flags: refused, never run without the sandbox
    assert_eq!(run_spec("codex", "Usage: codex exec [PROMPT]"), Err(vec!["--sandbox"]));
    assert!(run_spec("codex", "--sandbox <MODE> [possible values: workspace-write]").is_err());
    assert!(run_spec("nope", CODEX_HELP).is_err());
}

#[test]
fn the_prompt_never_goes_on_the_command_line() {
    let secret = "UNIQUE-PROMPT-MARKER";
    for (id, help) in [("claude", CLAUDE_HELP), ("gemini", GEMINI_HELP), ("codex", CODEX_HELP)] {
        let s = run_spec(id, help).unwrap();
        assert!(s.args.iter().all(|a| !a.contains(secret) && a.len() < 64), "{id}: {:?}", s.args);
    }
    let p = agent_prompt(&format!("Please answer in German.\n{secret} by Jonas"), &|t| t.replace("Jonas", "<user>"));
    assert!(p.starts_with(PREAMBLE), "{p}");
    assert!(p.contains(secret) && p.contains("by <user>") && !p.contains("Jonas"), "{p}");
    let long = agent_prompt(&"ä".repeat(PROMPT_MAX_CHARS * 2), &|t| t.to_string());
    assert!(long.chars().count() < PREAMBLE.len() + PROMPT_MAX_CHARS + 20, "capped");
    assert!(long.trim_end().ends_with("… [cut]"));
}

#[test]
fn reads_claude_stream_json() {
    assert_eq!(claude_event(r#"{"type":"system","subtype":"init","tools":[]}"#), ClaudeEvent::Other(None));
    assert_eq!(
        claude_event(
            r#"{"type":"stream_event","event":{"type":"content_block_delta","index":0,"delta":{"type":"text_delta","text":"Dia ##"}}}"#
        ),
        ClaudeEvent::Delta("Dia ##".into())
    );
    assert_eq!(claude_event(r#"{"type":"stream_event","event":{"type":"message_start"}}"#), ClaudeEvent::Other(None));
    assert_eq!(
        claude_event(r#"{"type":"assistant","message":{"content":[{"type":"text","text":"a\nb"},{"type":"tool_use","name":"Read"}]}}"#),
        ClaudeEvent::Text("a\nb".into())
    );
    assert_eq!(
        claude_event(r#"{"type":"result","subtype":"success","is_error":false,"result":"done"}"#),
        ClaudeEvent::Done { ok: true, text: "done".into() }
    );
    assert_eq!(
        claude_event(r#"{"type":"result","subtype":"success","is_error":true,"result":"Invalid API key · Please run /login"}"#),
        ClaudeEvent::Done { ok: false, text: "Invalid API key · Please run /login".into() }
    );
    assert_eq!(claude_event(r#"{"type":"result","subtype":"error_max_turns"}"#), ClaudeEvent::Done { ok: false, text: String::new() });
    assert_eq!(claude_event("error: unknown option '--x'"), ClaudeEvent::Other(Some("error: unknown option '--x'".into())));
    assert_eq!(claude_event("   "), ClaudeEvent::Other(None));
}

#[test]
fn line_buffer_joins_pieces() {
    let mut b = LineBuf::default();
    assert!(b.push("## Diag").is_empty());
    assert_eq!(b.push("nose\n\n1. ers"), ["## Diagnose", ""]);
    assert_eq!(b.push("ter\r\n"), ["1. erster"]);
    assert_eq!(b.finish(), None);
    b.push("rest");
    assert_eq!(b.finish().as_deref(), Some("rest"));
}

#[test]
fn settings_are_normalized_and_survive_launcher_json() {
    let s = AiSettings {
        enabled: vec!["codex".into(), "x".into(), "claude".into(), "claude".into()],
        default: Some("gemini".into()),
        ..Default::default()
    }
    .normalized();
    assert_eq!(s.enabled, ["claude", "codex"], "known ids once, in order");
    assert_eq!(s.default.as_deref(), Some("claude"), "a default that is not on falls back to the first");
    let s2 =
        AiSettings { enabled: vec!["gemini".into(), "claude".into()], default: Some("gemini".into()), ..Default::default() }.normalized();
    assert_eq!(s2.default.as_deref(), Some("gemini"));
    assert_eq!(AiSettings { enabled: vec![], default: Some("claude".into()), ..Default::default() }.normalized(), AiSettings::default());
    // launcher.json: stored, read back; absent when default; a broken entry costs only itself
    let mut st = crate::paths::LauncherState { ai_agents: s2.clone(), ..Default::default() };
    let json = serde_json::to_string(&st).unwrap();
    assert!(json.contains("\"ai_agents\":{\"enabled\":[\"claude\",\"gemini\"],\"default\":\"gemini\"}"), "{json}");
    let back: crate::paths::LauncherState = serde_json::from_str(&json).unwrap();
    assert_eq!(back.ai_agents, s2);
    st.ai_agents = AiSettings::default();
    assert!(!serde_json::to_string(&st).unwrap().contains("ai_agents"));
    let broken: crate::paths::LauncherState = serde_json::from_str(r#"{"series":"s","ai_agents":{"enabled":7}}"#).unwrap();
    assert_eq!((broken.series.as_str(), broken.ai_agents.clone()), ("s", AiSettings::default()));
    let old: crate::paths::LauncherState = serde_json::from_str(r#"{"series":"x"}"#).unwrap();
    assert!(old.ai_agents.is_default());
}

#[test]
fn views_show_install_hints_and_choice() {
    let mut found = BTreeMap::new();
    found.insert("claude", Some(Found { path: PathBuf::from(r"C:\x\claude.exe"), version: Some("2.1.339".into()) }));
    found.insert("gemini", None);
    let s = AiSettings { enabled: vec!["claude".into()], default: Some("claude".into()), ..Default::default() };
    #[cfg_attr(not(windows), allow(unused_mut))]
    let mut v = views(&found, &s);
    assert_eq!(v.iter().map(|a| a.id).collect::<Vec<_>>(), ["claude", "gemini", "codex"]);
    assert!(v[0].found && v[0].enabled && v[0].is_default && v[0].version.as_deref() == Some("2.1.339"));
    assert!(!v[1].found && !v[1].enabled && v[1].path.is_none());
    assert!(v[0].install.is_empty());
    assert!(!v[1].install.is_empty() && !v[2].install.is_empty());
    #[cfg(windows)]
    {
        assert_eq!(v[1].install, ["npm install -g @google/gemini-cli"]);
        assert_eq!(v[2].install, ["npm install -g @openai/codex"]);
        v[0].install = install_commands(&AGENTS[0]);
        assert_eq!(v[0].install, ["irm https://claude.ai/install.ps1 | iex", "npm install -g @anthropic-ai/claude-code"]);
    }
    assert!(v.iter().all(|a| a.docs.starts_with("https://")));
}

/// The Linux command fits what the PC has.
#[test]
fn linux_install_commands() {
    let all = |have: &[&str], packages: &[&str], image: bool| -> Vec<String> {
        AGENTS.iter().map(|a| install_linux(&a.linux, &|b| have.contains(&b), &|p| packages.contains(&p), image)).collect()
    };
    let claude = "curl -fsSL https://claude.ai/install.sh | bash";
    let codex = "curl -fsSL https://chatgpt.com/codex/install.sh | sh";
    let gemini = "npm install -g --prefix ~/.local @google/gemini-cli";
    // CachyOS has all three, Arch no claude-code
    let arch = ["gemini-cli", "openai-codex"];
    let cachyos = ["claude-code", "gemini-cli", "openai-codex"];
    assert_eq!(
        all(&["pacman", "curl"], &cachyos, false),
        ["sudo pacman -S claude-code", "sudo pacman -S gemini-cli", "sudo pacman -S openai-codex"]
    );
    assert_eq!(all(&["pacman", "curl"], &arch, false), [claude, "sudo pacman -S gemini-cli", "sudo pacman -S openai-codex"]);
    // Ubuntu: no curl; Fedora; a PC that has npm
    assert_eq!(
        all(&["apt", "wget"], &[], false),
        [
            "wget -qO- https://claude.ai/install.sh | bash".to_string(),
            format!("sudo apt install npm && {gemini}"),
            "wget -qO- https://chatgpt.com/codex/install.sh | sh".into()
        ]
    );
    assert_eq!(all(&["dnf", "curl"], &[], false), [claude.to_string(), format!("sudo dnf install npm && {gemini}"), codex.into()]);
    assert_eq!(all(&["dnf", "curl", "npm"], &[], false), [claude, gemini, codex]);
    // SteamOS and Bazzite: nothing goes into the system
    assert_eq!(all(&["pacman", "curl", "npm"], &cachyos, true), [claude, gemini, codex]);
    assert_eq!(all(&["dnf", "curl", "brew"], &[], true), [claude, "brew install gemini-cli", codex]);
    // nothing known
    assert_eq!(all(&[], &[], false), [claude, gemini, codex]);
}

#[test]
fn perf_prompt_has_findings_and_log() {
    let log = (1..=100)
        .map(|n| match n % 25 {
            0 => format!("2026-12-09T10:00:{n:02}Z ERROR larp::gpu: device lost {n}"),
            5 => format!("2026-12-09T10:00:{n:02}Z  WARN larp::shader: slow compile {n}"),
            _ => format!("2026-12-09T10:00:{n:02}Z  INFO larp: frame {n}"),
        })
        .collect::<Vec<_>>()
        .join("\n");
    let ex = perf_log_excerpt(&log);
    assert_eq!(ex.len(), 8, "{ex:?}");
    assert!(ex.iter().all(|l| l.contains("ERROR") || l.contains("WARN")));
    let plain = perf_log_excerpt(&(1..=60).map(|n| format!("line {n}")).collect::<Vec<_>>().join("\n"));
    assert_eq!(plain.len(), PERF_LOG_LINES);
    assert_eq!(plain.last().unwrap(), "line 60");
    let a = crate::perf::Analysis { lines: 100, summary: None, findings: Vec::new(), has_reports: false };
    let f = PerfFacts { lang: "fr".into(), gpu: "RTX 4070".into(), ..Default::default() };
    let p = perf_prompt(&f, &a, false, &ex);
    assert!(p.starts_with("Please answer in French."), "{p}");
    for part in ["GPU: RTX 4070", "--- Findings (0) ---", "(none)", "(play.log has no frame reports)", "device lost 100", "8 lines"] {
        assert!(p.contains(part), "missing {part}:\n{p}");
    }
}

/// ui/console.js: the line classifier (cargo, git, larp, launcher lines → kinds), ANSI SGR
/// colours → spans with escaped text, the token highlighter and the minimal Markdown renderer
/// (escaped, no raw HTML). Runs the file under node; skipped where node is not installed.
#[test]
fn console_js_classifies_and_escapes() {
    let file = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("ui").join("console.js");
    let script = r###"
const C = require(process.argv[1]);
const out = [];
const k = (l, raw) => C.conKind(l, raw);
out.push(k("   Compiling larp v1.2.3 (C:\\b)", true), k("    Finished `release` profile [optimized] target(s) in 3m 12s", true));
out.push(k("warning: unused variable: `x`", true), k("error[E0308]: mismatched types", true), k("error: could not compile `larp`", true));
out.push(k("  --> src/main.rs:12:5", true), k("fatal: unable to access 'https://github.com/x/'", true), k("remote: Counting objects: 45% (9/20)", true));
out.push(k("From https://github.com/larpcity/larp", true), k(" * [new branch]      main       -> origin/main", true), k("Fast-forward", true));
out.push(k("==> Schritt 2/4: Bauen", false), k("Fehler: Zugriff verweigert", false), k("Fertig: larp v1.2.3 installiert", false), k("Warnung: wenig Speicher", false));
out.push(k("2026-12-09T10:00:01Z ERROR larp::gpu: lost", false), k("2026-12-09T10:00:01Z  WARN larp: slow", false), k("Lade 12 MB herunter …", false));
out.push(k("hint: Use git pull", true), k("Downloaded 3 crates (1.2 MB) in 0.9s", true), k("", false));
console.log(out.join("|"));
const sp = C.conAnsi("\x1b[1;32mOK\x1b[0m <b>&\x1b[31;2mred\x1b[39m dim\x1b[0m\x1b[38;5;214mx\x1b[38;2;1;2;3my\x1b]0;t\x07z");
console.log(JSON.stringify(sp));
console.log(C.conAnsi("plain").length, JSON.stringify(C.conAnsi("\x1b[999mq\x1b[Kw")));
const tk = C.conTokens("[10:00:01] lade https://x.y/a?b=1 nach C:\\Users\\<user>\\larp 45% 12.5 MB v1.2.3 'quoted'");
console.log(JSON.stringify(tk.filter((t) => t.cls).map((t) => t.cls + "=" + t.text)));
console.log(tk.map((t) => t.text).join("") === "[10:00:01] lade https://x.y/a?b=1 nach C:\\Users\\<user>\\larp 45% 12.5 MB v1.2.3 'quoted'");
const md = C.conMarkdown("## Diagnose <img src=x onerror=alert(1)>\n\n**Ursache**: `bin\\x.dll` fehlt & mehr\n\n1. Erst\n2. Dann *so*\n- a\n```\n<script>x</script>\n```\n> zitat\n[link](javascript:alert(1))");
console.log(md);
console.log(C.conEscape("<a href=\"x\">&'</a>"));
"###;
    let Ok(res) = std::process::Command::new("node").arg("-e").arg(script).arg(&file).output() else {
        eprintln!("node not found: console.js test skipped");
        return;
    };
    assert!(res.status.success(), "{}", String::from_utf8_lossy(&res.stderr));
    let out = String::from_utf8_lossy(&res.stdout).replace("\r\n", "\n");
    let lines: Vec<&str> = out.lines().collect();
    assert_eq!(
        lines[0],
        concat!("cargo|ok|warn|err|err|path|err|progress|info|git|ok|", "step|err|ok|warn|err|warn|progress|dim|info|plain")
    );
    // spans: classes per SGR state, the text as it is (escaping is the DOM's / conEscape's job)
    assert_eq!(
        lines[1],
        r#"[{"text":"OK","cls":"a-bold a-fg2"},{"text":" <b>&","cls":""},{"text":"red","cls":"a-dim a-fg1"},{"text":" dim","cls":"a-dim"},{"text":"x","cls":"a-fg3"},{"text":"y","cls":""},{"text":"z","cls":""}]"#
    );
    assert_eq!(lines[2], r#"1 [{"text":"q","cls":""},{"text":"w","cls":""}]"#);
    assert_eq!(
        lines[3],
        r#"["c-ts=[10:00:01]","c-url=https://x.y/a?b=1","c-path=C:\\Users\\<user>\\larp","c-num=45%","c-num=12.5 MB","c-num=v1.2.3","c-str='quoted'"]"#
    );
    assert_eq!(lines[4], "true", "tokens keep every character");
    let md = lines[5..lines.len() - 1].join("\n");
    assert!(md.contains("<h3>Diagnose &lt;img src=x onerror=alert(1)&gt;</h3>"), "{md}");
    assert!(md.contains("<strong>Ursache</strong>: <code>bin\\x.dll</code> fehlt &amp; mehr"), "{md}");
    assert!(md.contains("<ol><li>Erst</li><li>Dann <em>so</em></li></ol>"), "{md}");
    assert!(md.contains("<ul><li>a</li></ul>"), "{md}");
    assert!(md.contains("<pre><code>&lt;script&gt;x&lt;/script&gt;</code></pre>"), "{md}");
    assert!(md.contains("<blockquote>zitat</blockquote>"), "{md}");
    assert!(!md.contains("<script") && !md.contains("<img") && !md.contains("href"), "{md}");
    assert_eq!(lines[lines.len() - 1], "&lt;a href=&quot;x&quot;&gt;&amp;&#39;&lt;/a&gt;");
}

/// The UI's texts of the assistants exist in all six languages (ui/i18n.js, one block each).
#[test]
fn ui_texts_in_every_language() {
    let text =
        fs::read_to_string(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("ui").join("i18n.js")).unwrap().replace("\r\n", "\n"); // a Windows checkout has CRLF
    let keys = [
        "aia.heading",
        "aia.intro",
        "aia.privacy",
        "aia.found",
        "aia.missing",
        "aia.use",
        "aia.default",
        "aia.refresh",
        "aia.docs",
        "aia.copy",
        "aia.install_hint",
        "aia.install_hint_linux",
        "aia.loading",
        "aia.run",
        "aia.deepen",
        "aia.cancel",
        "aia.header",
        "aia.running",
        "aia.done",
        "aia.via",
        "aia.copied",
        "aia.answer_copy",
        "aia.no_version",
        "aia.failed",
        "aia.choose",
    ];
    let mut blocks = 0;
    for lang in ["de", "\"de-CH\"", "en", "es", "fr", "\"pt-BR\""] {
        let head = format!("\n  {lang}: {{\n");
        let start = text.find(&head).unwrap_or_else(|| panic!("{lang} block"));
        let end = start + text[start..].find("\n  },").unwrap();
        let block = &text[start..end];
        for k in keys {
            assert_eq!(block.matches(&format!("\n    \"{k}\": \"")).count(), 1, "{lang}: {k}");
        }
        blocks += 1;
    }
    assert_eq!(blocks, 6);
    // backend texts
    for k in
        ["ai.none_enabled", "ai.not_found", "ai.flags_unknown", "ai.cancelled", "ai.timeout", "ai.exit_code", "ai.no_answer", "ai.busy"]
    {
        for lang in crate::i18n::LANGS {
            assert_ne!(crate::i18n::tr(lang, k), k, "{lang}: {k}");
        }
    }
}

/// On a dev PC: the installed CLIs, their versions and the arguments their real `--help` gives
/// (only `--version` and `--help` run). `cargo test local_clis -- --ignored --nocapture`
#[test]
#[ignore]
fn local_clis() {
    for (id, f) in detect(true) {
        let Some(f) = f else {
            println!("{id}: not installed");
            continue;
        };
        let a = agent(id).unwrap();
        let help = help_text(a, &f.path, f.version.as_deref()).unwrap_or_default();
        let spec = run_spec(id, &help);
        println!("{id}: {} {:?} -> {spec:?}", f.path.display(), f.version);
        if let Ok(s) = spec {
            no_danger(&s);
        }
    }
}
