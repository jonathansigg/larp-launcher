//! Model of the layer's ini files (settings.ini, options.ini): parsing of
//! documented keys and a line-preserving writer.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Setting {
    pub section: String,
    pub key: String,
    pub value: String,
    pub title: String,
    pub help: String,
    /// Allowed values; empty means free text.
    pub choices: Vec<String>,
    pub range: Option<(f64, f64)>,
}

enum Line<'a> {
    Blank,
    Comment(&'a str),
    Section(&'a str),
    /// key, byte offset just after the `=` in the (eol-stripped) line
    Key(&'a str, usize),
    Other,
}

fn strip_eol(line: &str) -> &str {
    let l = line.strip_suffix('\n').unwrap_or(line);
    l.strip_suffix('\r').unwrap_or(l)
}

fn classify(line: &str) -> Line<'_> {
    let t = line.trim();
    if t.is_empty() {
        Line::Blank
    } else if let Some(c) = t.strip_prefix(';').or_else(|| t.strip_prefix('#')) {
        Line::Comment(c.strip_prefix(' ').unwrap_or(c))
    } else if t.starts_with('[') && t.ends_with(']') {
        Line::Section(t[1..t.len() - 1].trim())
    } else if let Some(eq) = line.find('=') {
        Line::Key(line[..eq].trim(), eq + 1)
    } else {
        Line::Other
    }
}

/// Parses the "Values:" line into (choices, range).
fn parse_values(rest: &str) -> (Vec<String>, Option<(f64, f64)>) {
    let list = match rest.find(". ") {
        Some(i) => &rest[..i],
        None => rest.trim_end().trim_end_matches('.'),
    };
    let mut choices = Vec::new();
    let mut range = None;
    for item in list.split(", ") {
        let item = item.trim();
        if let Some((a, b)) = item.split_once(" to ") {
            if let (Ok(a), Ok(b)) = (a.trim().parse::<f64>(), b.trim().parse::<f64>()) {
                range = Some((a, b));
                continue;
            }
        }
        let item = match item.find(" (") {
            Some(i) if item.ends_with(')') => &item[..i],
            _ => item,
        };
        choices.push(item.to_string());
    }
    (choices, range)
}

/// Splits a comment block into (title, help, choices, range).
fn parse_comment(block: &[&str]) -> (String, String, Vec<String>, Option<(f64, f64)>) {
    let mut choices = Vec::new();
    let mut range = None;
    let mut text: Vec<&str> = Vec::new();
    for l in block {
        if let Some(rest) = l.trim().strip_prefix("Values: ") {
            (choices, range) = parse_values(rest);
        } else {
            text.push(l.trim());
        }
    }
    let first = text.first().copied().unwrap_or("");
    let (title, first_rest) = match first.split_once(". ") {
        Some((t, r)) => (t, r),
        None => (first.trim_end_matches('.'), ""),
    };
    let mut help_parts: Vec<&str> = Vec::new();
    if !first_rest.is_empty() {
        help_parts.push(first_rest);
    }
    help_parts.extend(text.iter().skip(1).copied().filter(|l| !l.is_empty()));
    (title.to_string(), help_parts.join(" "), choices, range)
}

pub fn parse(text: &str) -> Vec<Setting> {
    #[cfg(feature = "blood")]
    if let Some(r) = crate::blood::ini_parse(text) {
        return r;
    }
    let mut out = Vec::new();
    let mut section = String::new();
    let mut block: Vec<&str> = Vec::new();
    for raw in text.split_inclusive('\n') {
        let line = strip_eol(raw);
        match classify(line) {
            Line::Comment(c) => block.push(c),
            Line::Blank | Line::Other => block.clear(),
            Line::Section(name) => {
                section = name.to_string();
                block.clear();
            }
            Line::Key(key, after_eq) => {
                let (title, help, choices, range) = parse_comment(&block);
                block.clear();
                out.push(Setting {
                    section: section.clone(),
                    key: key.to_string(),
                    value: line[after_eq..].trim().to_string(),
                    title,
                    help,
                    choices,
                    range,
                });
            }
        }
    }
    out
}

fn with_eol(mut line: String, eol: &str) -> String {
    if !line.ends_with('\n') {
        line.push_str(eol);
    }
    line
}

/// Position at which a new key of `section` is inserted (after the section's
/// last key, else right after its header), or None when the section is missing.
fn insert_pos(lines: &[String], section: &str) -> Option<usize> {
    let mut cur = String::new();
    let mut found = section.is_empty();
    let mut pos = 0;
    for (i, l) in lines.iter().enumerate() {
        match classify(strip_eol(l)) {
            Line::Section(name) => {
                cur = name.to_string();
                if cur == section {
                    found = true;
                    pos = i + 1;
                }
            }
            Line::Key(..) if cur == section => pos = i + 1,
            _ => {}
        }
    }
    found.then_some(pos)
}

/// Section, key and new value.
pub type Change = (String, String, String);

pub fn set_values(text: &str, changes: &[Change]) -> String {
    #[cfg(feature = "blood")]
    if let Some(r) = crate::blood::ini_set_values(text, changes) {
        return r;
    }
    let eol = if text.contains("\r\n") { "\r\n" } else { "\n" };
    let mut lines: Vec<String> = text.split_inclusive('\n').map(str::to_string).collect();
    let mut applied = vec![false; changes.len()];

    let mut section = String::new();
    for line in lines.iter_mut() {
        match classify(strip_eol(line)) {
            Line::Section(name) => section = name.to_string(),
            Line::Key(key, after_eq) => {
                // later changes win; every matching line is rewritten
                if let Some(idx) = changes.iter().rposition(|(s, k, _)| *s == section && k == key) {
                    let body = strip_eol(line);
                    let ws = body[after_eq..].len() - body[after_eq..].trim_start().len();
                    let ending = &line[body.len()..];
                    let new = format!("{}{}{}", &body[..after_eq + ws], changes[idx].2, ending);
                    for (i, (s, k, _)) in changes.iter().enumerate() {
                        if *s == section && k == key {
                            applied[i] = true;
                        }
                    }
                    *line = new;
                }
            }
            _ => {}
        }
    }

    for (i, (sec, key, _)) in changes.iter().enumerate() {
        if applied[i] {
            continue;
        }
        // a later change to the same target wins; add the key only once
        let Some(win) = changes.iter().rposition(|(s, k, _)| s == sec && k == key) else {
            continue;
        };
        for (j, (s, k, _)) in changes.iter().enumerate() {
            if s == sec && k == key {
                applied[j] = true;
            }
        }
        let new_line = format!("{key} = {}{eol}", changes[win].2);
        match insert_pos(&lines, sec) {
            Some(pos) => {
                if pos > 0 {
                    let prev = std::mem::take(&mut lines[pos - 1]);
                    lines[pos - 1] = with_eol(prev, eol);
                }
                lines.insert(pos, new_line);
            }
            None => {
                if let Some(last) = lines.pop() {
                    lines.push(with_eol(last, eol));
                }
                lines.push(format!("[{sec}]{eol}"));
                lines.push(new_line);
            }
        }
    }
    lines.concat()
}

/// `text` without the lines of `keys` (case-insensitive) in `section`, each with the comment
/// lines right above it. A blank line before such a block goes too when a blank line or the
/// end of the text follows the block, so no double blank lines are left. Every other line
/// stays as it is, line endings included.
pub fn remove_keys(text: &str, section: &str, keys: &[&str]) -> String {
    #[cfg(feature = "blood")]
    if let Some(r) = crate::blood::ini_remove_keys(text, section, keys) {
        return r;
    }
    let lines: Vec<&str> = text.split_inclusive('\n').collect();
    let kind = |i: usize| classify(strip_eol(lines[i]));
    let mut remove = vec![false; lines.len()];
    let mut cur = String::new();
    for i in 0..lines.len() {
        match kind(i) {
            Line::Section(name) => cur = name.to_string(),
            Line::Key(key, _) if cur == section && keys.iter().any(|k| k.eq_ignore_ascii_case(key)) => {
                remove[i] = true;
                let mut j = i;
                while j > 0 && matches!(kind(j - 1), Line::Comment(_)) {
                    j -= 1;
                    remove[j] = true;
                }
            }
            _ => {}
        }
    }
    let blank = |i: usize| matches!(kind(i), Line::Blank);
    let mut i = 0;
    while i < lines.len() {
        if !remove[i] {
            i += 1;
            continue;
        }
        let start = i;
        while i < lines.len() && remove[i] {
            i += 1;
        }
        if start > 0 && !remove[start - 1] && blank(start - 1) && (i == lines.len() || blank(i)) {
            remove[start - 1] = true;
        }
    }
    lines.iter().zip(&remove).filter(|(_, r)| !**r).map(|(l, _)| *l).collect()
}

/// `text` without the key lines for which `drop(section, key)` is true. Unlike `remove_keys`,
/// comments stay (as larp's F10 removes binding lines from controls.ini); every other line
/// stays as it is, line endings included.
pub fn remove_key_lines(text: &str, drop: impl Fn(&str, &str) -> bool) -> String {
    #[cfg(feature = "blood")]
    if let Some(r) = crate::blood::ini_remove_key_lines(text, &drop) {
        return r;
    }
    let mut section = String::new();
    let mut out = String::with_capacity(text.len());
    for raw in text.split_inclusive('\n') {
        match classify(strip_eol(raw)) {
            Line::Section(name) => section = name.to_string(),
            Line::Key(key, _) if drop(&section, key) => continue,
            _ => {}
        }
        out.push_str(raw);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &str = "\
; The compatibility layer's settings for this title.
;
; `default` leaves the title's own value.

; Keep warmed graphics pipelines resident in system RAM. Enable only on PCs with 64 GB
; or more of installed system RAM.
; Values: default (off), off, on. Takes effect at the next start. LARP_KEEP wins.
keep_graphics_pipelines = on

; Settings whose effect was read in the title's code.
[picture]

; Frame generation. Pictures generated between the title's frames: one, two or three to each (2x to 4x; FSR makes one). Needs DLSS or FSR upscaling.
; Values: default, off, 2x, 3x, 4x. Takes effect at once. LARP_FRAME_GENERATION wins over it.
frame_generation = 2x

; Gamma. The picture's gamma, 2.4 at the title's default of 15 (gamma x 0.0533 + 1.6).
; Values: default, 0 to 30. Takes effect at once.
gamma = default

; Untested: settings the title reads whose effect on this host is not known. Quality levels:
; low, medium, high, ultra.
resolution = default
language = de
first_person = off
[untested]

; Nvapi. Something.
; Values: default, off, on. Takes effect at once.
nvapi_cvv = on
";

    fn find<'a>(s: &'a [Setting], key: &str) -> &'a Setting {
        s.iter().find(|x| x.key == key).unwrap()
    }

    #[test]
    fn parse_values_and_title() {
        let s = parse(SAMPLE);
        let fg = find(&s, "frame_generation");
        assert_eq!(fg.title, "Frame generation");
        assert_eq!(fg.choices, ["default", "off", "2x", "3x", "4x"]);
        assert_eq!(fg.value, "2x");
        assert_eq!(fg.section, "picture");
        assert!(fg.help.starts_with("Pictures generated between"));
        assert!(!fg.help.contains("Values:"));
        assert_eq!(fg.range, None);
    }

    #[test]
    fn multi_line_help_and_detached_header() {
        let s = parse(SAMPLE);
        let k = find(&s, "keep_graphics_pipelines");
        assert_eq!(k.section, "");
        assert_eq!(k.title, "Keep warmed graphics pipelines resident in system RAM");
        assert_eq!(k.help, "Enable only on PCs with 64 GB or more of installed system RAM.");
    }

    #[test]
    fn parse_range() {
        let s = parse(SAMPLE);
        assert_eq!(find(&s, "gamma").range, Some((0.0, 30.0)));
        assert_eq!(find(&s, "gamma").choices, ["default"]);
    }

    #[test]
    fn parse_default_paren() {
        let s = parse(SAMPLE);
        assert_eq!(find(&s, "keep_graphics_pipelines").choices, ["default", "off", "on"]);
    }

    #[test]
    fn key_without_comment_is_free_text() {
        let s = parse(SAMPLE);
        let l = find(&s, "language");
        assert_eq!(l.value, "de");
        assert!(l.choices.is_empty());
        assert!(l.title.is_empty() && l.help.is_empty());
        assert_eq!(l.range, None);
        // a comment block does not leak to the key after it
        assert!(find(&s, "first_person").title.is_empty());
    }

    #[test]
    fn sections() {
        let s = parse(SAMPLE);
        assert_eq!(find(&s, "nvapi_cvv").section, "untested");
        assert_eq!(find(&s, "resolution").section, "picture");
        assert_eq!(find(&s, "resolution").title, "Untested: settings the title reads whose effect on this host is not known");
    }

    #[test]
    fn set_values_keeps_everything_else() {
        for eol in ["\n", "\r\n"] {
            let input = SAMPLE.replace('\n', eol);
            let out = set_values(&input, &[("picture".into(), "frame_generation".into(), "4x".into())]);
            assert_eq!(out, input.replace("frame_generation = 2x", "frame_generation = 4x"));
        }
    }

    #[test]
    fn set_values_targets_section() {
        let input = "a = 1\n[x]\na = 2\n";
        let out = set_values(input, &[("x".into(), "a".into(), "9".into())]);
        assert_eq!(out, "a = 1\n[x]\na = 9\n");
    }

    #[test]
    fn set_values_appends_missing() {
        let out = set_values("a = 1\r\nb = 2", &[("".into(), "c".into(), "3".into())]);
        assert_eq!(out, "a = 1\r\nb = 2\r\nc = 3\r\n");
        let out = set_values("a = 1\n", &[("".into(), "c".into(), "3".into())]);
        assert_eq!(out, "a = 1\nc = 3\n");
        let out = set_values("", &[("".into(), "c".into(), "3".into())]);
        assert_eq!(out, "c = 3\n");
    }

    #[test]
    fn set_values_appends_into_existing_section() {
        let input = "a = 1\n[x]\nb = 2\n\n[y]\nc = 3\n";
        let out = set_values(input, &[("x".into(), "n".into(), "7".into())]);
        assert_eq!(out, "a = 1\n[x]\nb = 2\nn = 7\n\n[y]\nc = 3\n");
        let out = set_values(input, &[("z".into(), "n".into(), "7".into())]);
        assert_eq!(out, "a = 1\n[x]\nb = 2\n\n[y]\nc = 3\n[z]\nn = 7\n");
    }

    #[test]
    fn remove_keys_takes_comment_block_and_blank() {
        let input = "; head\r\n\r\n; a's help\r\na = 1\r\n\r\n; b's help\r\n; more\r\nB = 2\r\n\r\n; c\r\nc = 3\r\nd = 4\r\n";
        let out = remove_keys(input, "", &["b"]);
        assert_eq!(out, "; head\r\n\r\n; a's help\r\na = 1\r\n\r\n; c\r\nc = 3\r\nd = 4\r\n");
        // a key without its own comment (d follows c directly) goes alone
        let out = remove_keys(input, "", &["d"]);
        assert_eq!(out, input.replace("d = 4\r\n", ""));
        // the last block and the blank before it
        let out = remove_keys(input, "", &["c", "d"]);
        assert_eq!(out, "; head\r\n\r\n; a's help\r\na = 1\r\n\r\n; b's help\r\n; more\r\nB = 2\r\n");
    }

    #[test]
    fn remove_keys_only_in_section_and_unchanged_without_match() {
        let input = "a = 1\n[x]\na = 2\n";
        assert_eq!(remove_keys(input, "x", &["a"]), "a = 1\n[x]\n");
        assert_eq!(remove_keys(input, "", &["zz"]), input);
        assert_eq!(remove_keys("", "", &["a"]), "");
    }

    #[test]
    fn remove_key_lines_keeps_comments() {
        let input = "; Movement\r\nmove_up = W\r\n; note\r\nJump = SPACE\r\n[s]\r\nmove_up = X\r\nsensitivity = 1\r\n";
        let out = remove_key_lines(input, |_, k| k.eq_ignore_ascii_case("move_up") || k.eq_ignore_ascii_case("jump"));
        assert_eq!(out, "; Movement\r\n; note\r\n[s]\r\nsensitivity = 1\r\n");
        // the section is passed along
        let out = remove_key_lines(input, |s, k| s == "s" && k == "move_up");
        assert_eq!(out, input.replace("[s]\r\nmove_up = X\r\n", "[s]\r\n"));
        assert_eq!(remove_key_lines(input, |_, _| false), input);
        assert_eq!(remove_key_lines("a = 1", |_, _| true), "");
    }
}
