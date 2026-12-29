//! "Mit KI um Hilfe fragen" after a failed launcher action (an install, build, restore or mod
//! job that ended with an error, a failed mod action): a ready-to-paste prompt for a chat
//! assistant. Like the crash help (`crash.rs`), nothing is sent anywhere: the UI shows the
//! prompt, copies it and opens the chosen chat site (`crash::open_chat`).
//!
//! The prompt is English (a stable layout for the assistant), with a first line asking for an
//! answer in the UI language. The Windows user name, the computer name and the user profile
//! folder are redacted (`%USERPROFILE%`, then `crash::redact`), and the whole is capped at
//! `PROMPT_MAX_CHARS`, the log's oldest lines going first.

use crate::crash;

/// The prompt's size limit in characters.
pub const PROMPT_MAX_CHARS: usize = 8000;

/// Lines of the action's job log the prompt takes (the newest).
pub const LOG_LINES: usize = 40;

/// What the launcher is, for an assistant that has never heard of it.
pub const LAUNCHER_CONTEXT: &str = "larp Launcher: a Windows app that installs larp, a community project that runs a console game on PC, and manages its settings and mods; mods go to <larp>\\mods (.dll/.asi), VISE plugins to <larp>\\bin\\plugins.";

/// Everything the prompt tells, gathered by the caller (`main.rs` `ai_help_prompt`).
#[derive(Debug, Clone, Default)]
pub struct HelpInputs {
    /// The UI language (`de`, `en`, `es`, `fr`, `pt-BR`).
    pub lang: String,
    /// What the user tried, in English, e.g. "install the own mod owner/repo".
    pub action: String,
    /// The error message as the user saw it.
    pub error: String,
    /// The action's job log (any length; the newest `LOG_LINES` are used).
    pub log: Vec<String>,
    pub launcher_version: String,
    /// The Build pill's text (`source::build_label`).
    pub build: String,
    pub larp_dir: String,
    pub windows: String,
    pub gpu: String,
    /// None: unknown (no larp folder yet).
    pub vise_installed: Option<bool>,
    /// The installed mods' names; None: unknown (no larp folder yet).
    pub mods: Option<Vec<String>>,
    /// Redacted: `USERNAME`, `COMPUTERNAME`, `USERPROFILE`.
    pub user: String,
    pub pc: String,
    pub profile: String,
}

/// The English name of the UI language `lang`, for "Please answer in …".
pub fn language_name(lang: &str) -> &'static str {
    match lang {
        "de" => "German",
        "de-CH" => "Swiss German (Zurich dialect)",
        "es" => "Spanish",
        "fr" => "French",
        "pt-BR" => "Brazilian Portuguese",
        _ => "English",
    }
}

/// `text` with the profile folder `profile` (either slash, ignoring case, not as the start of a
/// longer folder name) replaced by `%USERPROFILE%`, then the user and computer names and other
/// profile folders by `crash::redact`.
pub fn redact(text: &str, user: &str, pc: &str, profile: &str) -> String {
    let profile = profile.trim().trim_end_matches(['\\', '/']);
    let mut out = text.to_string();
    if !profile.is_empty() {
        for p in [profile.replace('/', "\\"), profile.replace('\\', "/")] {
            out = replace_folder(&out, &p, "%USERPROFILE%");
        }
    }
    crash::redact(&out, user, pc)
}

/// Every `folder` in `text` (ignoring case) that is not followed by more of a name replaced by
/// `with`.
fn replace_folder(text: &str, folder: &str, with: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(c) = rest.chars().next() {
        match crash::starts_with_ci(rest, folder) {
            Some(len) if !rest[len..].starts_with(|n: char| n.is_alphanumeric() || "._- ".contains(n)) => {
                out.push_str(with);
                rest = &rest[len..];
            }
            _ => {
                out.push(c);
                rest = &rest[c.len_utf8()..];
            }
        }
    }
    out
}

fn or_unknown(s: &str) -> &str {
    if s.trim().is_empty() {
        "unknown"
    } else {
        s.trim()
    }
}

/// The first `max` characters of `s`, the cut marked.
fn cut_chars(s: &str, max: usize) -> String {
    const MARK: &str = " … [cut]";
    if s.chars().count() <= max {
        return s.to_string();
    }
    let keep = max.saturating_sub(MARK.chars().count());
    let end = s.char_indices().nth(keep).map_or(s.len(), |(i, _)| i);
    format!("{}{MARK}", &s[..end])
}

/// The prompt for a chat assistant (see the module doc), at most `PROMPT_MAX_CHARS` characters.
pub fn build_prompt(i: &HelpInputs) -> String {
    use std::fmt::Write;
    let red = |s: &str| redact(s, &i.user, &i.pc, &i.profile);
    let mut head = String::new();
    let _ = writeln!(head, "Please answer in {}.", language_name(&i.lang));
    let _ = writeln!(head);
    let _ = writeln!(
        head,
        "An action in the larp Launcher failed. Please explain what most likely went wrong and how I can fix it, step by step."
    );
    let _ = writeln!(head, "\n--- Context ---\n{LAUNCHER_CONTEXT}");
    let _ = writeln!(head, "\n--- System ---");
    let _ = writeln!(head, "Launcher version: {}", or_unknown(&i.launcher_version));
    let _ = writeln!(head, "larp build: {}", or_unknown(&i.build));
    let _ = writeln!(head, "larp folder: {}", or_unknown(&i.larp_dir));
    let _ = writeln!(head, "Windows: {}", or_unknown(&i.windows));
    let _ = writeln!(head, "GPU: {}", or_unknown(&i.gpu));
    let vise = match i.vise_installed {
        Some(true) => "yes",
        Some(false) => "no",
        None => "unknown",
    };
    let _ = writeln!(head, "VISE installed: {vise}");
    let mods = match &i.mods {
        None => "unknown".to_string(),
        Some(m) if m.is_empty() => "(none)".to_string(),
        Some(m) => m.join(", "),
    };
    let _ = writeln!(head, "Installed mods: {mods}");
    let _ = writeln!(head, "\n--- What I tried ---\n{}", or_unknown(&i.action));
    let head: String = red(&head).lines().map(|l| crash::cap_line(l) + "\n").collect();
    let error = red(i.error.trim());
    let error = if error.is_empty() { "(no message)".to_string() } else { error };
    // the log's newest lines, each redacted and capped
    let tail = &i.log[i.log.len().saturating_sub(LOG_LINES)..];
    let tail: Vec<String> = tail.iter().map(|l| crash::cap_line(&red(l.trim_end())) + "\n").collect();
    let log_title = |n: usize| format!("\n--- Launcher log of this action (last {n} lines) ---\n");
    let error_title = "\n--- Error message ---\n";
    let len = |s: &str| s.chars().count();
    // the error first: cut only when the facts and the error alone are too long
    let fixed = len(&head) + len(error_title) + len(&log_title(LOG_LINES)) + len("(none)\n") + 1;
    let error = cut_chars(&error, PROMPT_MAX_CHARS.saturating_sub(fixed).max(200));
    let mut p = format!("{head}{error_title}{error}\n");
    let room = PROMPT_MAX_CHARS.saturating_sub(len(&p) + len(&log_title(LOG_LINES)));
    let mut used = 0;
    let kept = tail
        .iter()
        .rev()
        .take_while(|l| {
            used += len(l);
            used <= room
        })
        .count();
    p.push_str(&log_title(kept));
    if kept == 0 {
        p.push_str("(none)\n");
    }
    p.extend(tail[tail.len() - kept..].iter().cloned());
    cut_chars(&p, PROMPT_MAX_CHARS)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn inputs() -> HelpInputs {
        HelpInputs {
            lang: "de".into(),
            action: "install the own mod Modmee/modmee-character-editor, release asset ModmeeCharacterEditor-0.22.8.zip".into(),
            error: r"Cannot write C:\Users\Jonas\AppData\Local\larp\mods\x.dll: access denied (JONAS-PC)".into(),
            log: (1..=60).map(|i| format!("line-{i:03}")).collect(),
            launcher_version: "0.3.1".into(),
            build: "abc1234 · main".into(),
            larp_dir: r"C:\Users\Jonas\AppData\Local\CNF-Larp".into(),
            windows: "Windows 11 Pro 24H2".into(),
            gpu: "NVIDIA GeForce RTX 4070".into(),
            vise_installed: Some(true),
            mods: Some(vec!["Ultra+".into(), "Modmee/modmee-character-editor v0.22.8".into()]),
            user: "Jonas".into(),
            pc: "JONAS-PC".into(),
            profile: r"C:\Users\Jonas".into(),
        }
    }

    #[test]
    fn prompt_has_the_facts() {
        let p = build_prompt(&inputs());
        assert!(p.starts_with("Please answer in German.\n"), "{p}");
        for part in [
            "install the own mod Modmee/modmee-character-editor, release asset ModmeeCharacterEditor-0.22.8.zip",
            r"Cannot write %USERPROFILE%\AppData\Local\larp\mods\x.dll: access denied (<pc>)",
            "Launcher version: 0.3.1",
            "larp build: abc1234 · main",
            r"larp folder: %USERPROFILE%\AppData\Local\CNF-Larp",
            "Windows: Windows 11 Pro 24H2",
            "GPU: NVIDIA GeForce RTX 4070",
            "VISE installed: yes",
            "Installed mods: Ultra+, Modmee/modmee-character-editor v0.22.8",
            LAUNCHER_CONTEXT,
            "last 40 lines",
        ] {
            assert!(p.contains(part), "missing {part}:\n{p}");
        }
        // the newest 40 log lines
        assert!(p.contains("line-021\n") && p.contains("line-060\n"), "{p}");
        assert!(!p.contains("line-020"), "{p}");
        // unknown and empty parts say so
        let p = build_prompt(&HelpInputs::default());
        assert!(p.starts_with("Please answer in English.\n"));
        for part in ["VISE installed: unknown", "Installed mods: unknown", "(no message)", "(last 0 lines)", "Windows: unknown"] {
            assert!(p.contains(part), "missing {part}:\n{p}");
        }
        let p = build_prompt(&HelpInputs { mods: Some(Vec::new()), vise_installed: Some(false), ..HelpInputs::default() });
        assert!(p.contains("Installed mods: (none)") && p.contains("VISE installed: no"), "{p}");
    }

    #[test]
    fn language_line_follows_the_ui() {
        for (lang, name) in [
            ("de", "German"),
            ("en", "English"),
            ("es", "Spanish"),
            ("fr", "French"),
            ("pt-BR", "Brazilian Portuguese"),
            ("de-CH", "Swiss German (Zurich dialect)"),
            ("xx", "English"),
        ] {
            let p = build_prompt(&HelpInputs { lang: lang.into(), ..inputs() });
            assert_eq!(p.lines().next().unwrap(), format!("Please answer in {name}."));
        }
        // the rest is English whatever the UI language
        let de = build_prompt(&inputs());
        let fr = build_prompt(&HelpInputs { lang: "fr".into(), ..inputs() });
        assert_eq!(de.split_once('\n').unwrap().1, fr.split_once('\n').unwrap().1);
    }

    #[test]
    fn redacts_user_pc_and_profile() {
        let mut i = inputs();
        i.log = vec![
            r"writing c:\users\jonas\AppData\Local\larp\mods\a.dll".into(),
            "C:/Users/Jonas/Downloads/x.zip on jonas-pc".into(),
            r"D:\Users\Other.Name\x by jonas".into(),
            r"C:\Users\Jonas2\x".into(),
        ];
        let p = build_prompt(&i);
        let low = p.to_lowercase();
        assert!(!low.contains("jonas"), "{p}");
        assert!(p.contains(r"writing %USERPROFILE%\AppData\Local\larp\mods\a.dll"), "{p}");
        assert!(p.contains("%USERPROFILE%/Downloads/x.zip on <pc>"), "{p}");
        assert!(p.contains(r"D:\Users\<user>\x by <user>"), "{p}");
        // a longer folder name is no profile path, but still a user folder
        assert!(p.contains(r"C:\Users\<user>\x"), "{p}");
        assert_eq!(redact(r"C:\Users\Jonas", "Jonas", "", r"C:\Users\Jonas\"), "%USERPROFILE%");
        assert_eq!(redact("nothing here", "", "", ""), "nothing here");
    }

    #[test]
    fn prompt_has_no_raw_username() {
        let (user, pc, profile) = (crate::paths::user_name(), crate::paths::pc_name(), crate::paths::profile_dir());
        assert!(!user.is_empty() && !pc.is_empty() && !profile.is_empty(), "the test needs USERNAME, COMPUTERNAME, USERPROFILE");
        let i = HelpInputs {
            error: format!(r"{profile}\AppData\x failed on {pc} for {user}"),
            log: vec![profile.to_uppercase()],
            user: user.clone(),
            pc: pc.clone(),
            profile: profile.clone(),
            ..inputs()
        };
        let p = build_prompt(&i).to_lowercase();
        assert!(!p.contains(&user.to_lowercase()) && !p.contains(&pc.to_lowercase()), "{p}");
        assert!(p.contains(r"%userprofile%\appdata\x failed on <pc> for <user>"), "{p}");
    }

    #[test]
    fn caps_the_length_log_first() {
        let mut i = inputs();
        i.log = (1..=40).map(|n| format!("{n:03}{}", "z".repeat(400))).collect();
        let p = build_prompt(&i);
        assert!(p.chars().count() <= PROMPT_MAX_CHARS, "{}", p.chars().count());
        assert!(p.contains("\n040zzz"), "newest line kept");
        assert!(!p.contains("\n001zzz"), "oldest line cut");
        let kept = p.matches("zzzz\n").count();
        assert!(kept > 5 && kept < 40, "{kept}");
        assert!(p.contains(&format!("(last {kept} lines)")), "the header says how many");
        assert!(p.contains("access denied") && p.contains("GPU: NVIDIA"), "the facts and the error stay");
        // a huge error is cut, the facts stay
        i.error = "e".repeat(20_000);
        let p = build_prompt(&i);
        assert!(p.chars().count() <= PROMPT_MAX_CHARS, "{}", p.chars().count());
        assert!(p.contains("GPU: NVIDIA") && p.contains("eeee … [cut]"), "{p}");
        // multibyte text is cut on a character boundary
        i.error = "ä".repeat(20_000);
        assert!(build_prompt(&i).chars().count() <= PROMPT_MAX_CHARS);
    }
}
