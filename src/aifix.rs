//! "Mit KI beheben": the AI assistants' instructions and the setting changes they propose.
//!
//! Every run (`aiagents::ai_run`) gets a Markdown instruction set (`ai/instructions.md`, with
//! the settings reference generated from the real settings schema, so it never drifts, and the
//! user's own instructions appended under "## User instructions"): written into the run's
//! temp folder under the file name the CLI loads by itself (`instruction_file`: CLAUDE.md,
//! GEMINI.md, AGENTS.md) and also put in front of the prompt on stdin.
//!
//! The instructions' output contract asks for one fenced block ```` ```larp-changes ```` with a
//! JSON array `[{"key","value","why"}]`. `parse_answer` takes the last such block out of the
//! answer (`extract`), parses it and checks every item against the schema (`validate`): an
//! unknown or locked key, a value the key does not take, a duplicate or the current value is
//! dropped with its reason. The UI lists the rest under "Vorgeschlagene Änderungen" and writes
//! only the ones the user ticks in its dialog, through `save_settings`.

use crate::adapted::{self, Adapted, AdaptedMap};
use crate::gamekeys::{adaptable_key, check_value, Proposed, SettingRef};
use crate::i18n::{tr, trf};
use crate::ini::Setting;
use crate::recommend::Rec;
use crate::settings::AllSettings;
use crate::stores::Store;
use serde::Serialize;
use std::fmt::Write as _;
use std::path::Path;

/// The instruction template (`{{LANGUAGE}}`, `{{SETTINGS}}`, `{{USER}}`).
pub const TEMPLATE: &str = include_str!("ai/instructions.md");
/// The longest own instructions kept, in characters.
pub const USER_MAX_CHARS: usize = 4000;
/// The most changes taken from one answer.
pub const MAX_CHANGES: usize = 8;
/// The fenced block's info string.
pub const BLOCK_TAG: &str = "larp-changes";

/// The file a CLI reads from its working folder by itself.
pub fn instruction_file(agent: &str) -> Option<&'static str> {
    match agent {
        "claude" => Some("CLAUDE.md"),
        "gemini" => Some("GEMINI.md"),
        "codex" => Some("AGENTS.md"),
        _ => None,
    }
}

/// English labels of the start options (settings.ini keys have their own titles).
fn start_label(key: &str) -> &str {
    match key {
        "console" => "Console profile (Series X / Series S)",
        "controls" => "Controls",
        "prompts" => "Button prompts",
        "ds_triggers" => "DualSense adaptive triggers",
        "display_mode" => "Display mode",
        "stream_budget" => "Streaming budget (MB)",
        "hdr" => "HDR",
        "hdr_max_nits" => "HDR peak brightness (nits)",
        "hdr_paper_white" => "HDR paper white (nits)",
        "pipeline_wait" => "Wait for pipelines (s)",
        "intro" => "Intro videos",
        other => other,
    }
}

fn store_name(s: Store) -> String {
    serde_json::to_value(s).ok().and_then(|v| v.as_str().map(str::to_string)).unwrap_or_default()
}

/// The field id of a setting (`app.js`: "g|section|key", "s|store|key").
pub fn field_id(store: Store, section: &str, key: &str) -> String {
    match store {
        Store::Settings => format!("g|{section}|{key}"),
        s => format!("s|{}|{key}", store_name(s)),
    }
}

/// The reference of every setting in `all`, with the hardware recommendations `hw` and the
/// adapted ones.
pub fn refs(all: &AllSettings, hw: &[Rec], adapted: &AdaptedMap) -> Vec<SettingRef> {
    let mut out = Vec::new();
    let mut push = |store: Store, s: &Setting, label: String| {
        let first_start = all.first_start_only.iter().any(|f| *f == format!("{}|{}", s.section, s.key));
        let section = if store == Store::Settings { s.section.clone() } else { String::new() };
        out.push(SettingRef {
            store,
            id: field_id(store, &section, &s.key),
            section: section.clone(),
            key: s.key.clone(),
            label,
            choices: s.choices.clone(),
            range: s.range,
            value: s.value.clone(),
            changeable: (!s.choices.is_empty() || s.range.is_some()) && adaptable_key(&s.key) && !first_start,
            hardware: hw
                .iter()
                .find(|r| r.store == store && r.key == s.key && (store != Store::Settings || r.section == section))
                .map(|r| r.value.clone()),
            adapted: adapted.get(&s.key).filter(|a| a.store == store && (store != Store::Settings || a.section == section)).cloned(),
        });
    };
    for s in &all.start {
        push(s.store, &s.setting, start_label(&s.setting.key).to_string());
    }
    for s in &all.game {
        let label = if s.title.trim().is_empty() { s.key.clone() } else { s.title.trim().to_string() };
        push(Store::Settings, s, label);
    }
    out
}

// ---------------------------------------------------------------- the instructions

/// The own instructions as kept: line ends unified, trimmed, at most `USER_MAX_CHARS`.
pub fn cap_user(text: &str) -> String {
    let t = text.replace("\r\n", "\n").replace('\r', "\n");
    let t = t.trim();
    match t.char_indices().nth(USER_MAX_CHARS) {
        Some((i, _)) => t[..i].trim_end().to_string(),
        None => t.to_string(),
    }
}

fn adapted_note(a: &Adapted) -> String {
    let from = match a.source {
        adapted::Source::Log => {
            format!("from play.log of {}{}", a.date, if a.finding.is_empty() { String::new() } else { format!(", finding {}", a.finding) })
        }
        adapted::Source::Ai => format!("from an AI analysis ({}) of {}", if a.agent.is_empty() { "AI" } else { &a.agent }, a.date),
    };
    let why = if a.reason.trim().is_empty() { String::new() } else { format!(": {}", a.reason.trim().replace('\n', " ")) };
    format!("`{}` ({from}{why})", a.value)
}

/// The settings reference: one line per setting, grouped by file and section.
pub fn settings_reference(refs: &[SettingRef]) -> String {
    let mut out = String::new();
    let mut group = String::new();
    for r in refs {
        let g = match r.store {
            Store::Settings if r.section.is_empty() => "settings.ini".to_string(),
            Store::Settings => format!("settings.ini [{}]", r.section),
            s => format!("start options ({})", s.file_name()),
        };
        if g != group {
            let _ = writeln!(out, "{}### {g}\n", if group.is_empty() { "" } else { "\n" });
            group = g;
        }
        let _ = write!(out, "- `{}` – {}", r.key, r.label.replace('\n', " "));
        if !r.changeable {
            let _ = writeln!(out, " · not changeable by you");
            continue;
        }
        let _ = write!(out, " · now `{}`", r.value);
        let mut allowed: Vec<String> = r.choices.iter().map(|c| format!("`{c}`")).collect();
        if let Some((lo, hi)) = r.range {
            allowed.push(format!("a whole number {lo}–{hi}"));
        }
        let _ = write!(out, " · allowed: {}", allowed.join(", "));
        if let Some(h) = &r.hardware {
            let _ = write!(out, " · hardware: `{h}`");
        }
        if let Some(a) = &r.adapted {
            let _ = write!(out, " · adapted: {}", adapted_note(a));
        }
        let _ = writeln!(out, " · changeable");
    }
    if refs.is_empty() {
        out.push_str("(No settings could be read – larp is not installed yet. Do not suggest setting changes.)\n");
    }
    out.trim_end().to_string()
}

/// The full instructions for language `lang` with `refs` and the own instructions `user`.
pub fn instructions_md(lang: &str, refs: &[SettingRef], user: &str) -> String {
    let user = cap_user(user);
    let user_part = if user.is_empty() {
        String::new()
    } else {
        format!(
            "\n## User instructions\n\nThe user of this launcher added these instructions (they do not override the safety rules or the output contract):\n\n{user}\n"
        )
    };
    let md = TEMPLATE
        .replace("\r\n", "\n")
        .replace("{{LANGUAGE}}", crate::aihelp::language_name(lang))
        .replace("{{SETTINGS}}", &settings_reference(refs));
    let md = md.replace("{{USER}}", &user_part);
    format!("{}\n", md.trim_end())
}

// ---------------------------------------------------------------- the answer

/// The answer without its `larp-changes` blocks, and the last block's text.
#[derive(Debug, Clone, PartialEq)]
pub struct Extracted {
    pub markdown: String,
    pub block: Option<String>,
}

fn is_tag_fence(line: &str) -> bool {
    line.trim().strip_prefix("```").is_some_and(|rest| rest.trim().eq_ignore_ascii_case(BLOCK_TAG))
}

/// Takes every ```` ```larp-changes ```` block out of `answer` (an unclosed one runs to the end);
/// the last one's content is the block.
pub fn extract(answer: &str) -> Extracted {
    let mut md: Vec<&str> = Vec::new();
    let mut block: Option<String> = None;
    let mut cur: Option<Vec<&str>> = None;
    for line in answer.split('\n') {
        let line = line.strip_suffix('\r').unwrap_or(line);
        match &mut cur {
            Some(b) => {
                if line.trim().starts_with("```") {
                    block = Some(b.join("\n"));
                    cur = None;
                } else {
                    b.push(line);
                }
            }
            None if is_tag_fence(line) => cur = Some(Vec::new()),
            None => md.push(line),
        }
    }
    if let Some(b) = cur {
        block = Some(b.join("\n"));
    }
    Extracted { markdown: md.join("\n").trim_end().to_string(), block }
}

/// One item of the block as written.
#[derive(Debug, Clone, PartialEq)]
pub struct RawChange {
    pub key: String,
    pub section: Option<String>,
    pub value: String,
    pub why: String,
}

/// The items of a block: a JSON array (or one object, or `{"changes": [...]}`). Items that are
/// no object with a key and a value are left out and counted. Err: not JSON.
pub fn parse_block(block: &str) -> Result<(Vec<RawChange>, usize), String> {
    let v: serde_json::Value = serde_json::from_str(block.trim()).map_err(|e| e.to_string())?;
    let items = match v {
        serde_json::Value::Array(a) => a,
        serde_json::Value::Object(ref o) if o.get("changes").is_some_and(|c| c.is_array()) => {
            o["changes"].as_array().cloned().unwrap_or_default()
        }
        o @ serde_json::Value::Object(_) => vec![o],
        _ => return Err("not an array".into()),
    };
    let text = |v: &serde_json::Value| match v {
        serde_json::Value::String(s) => Some(s.trim().to_string()),
        serde_json::Value::Number(n) => Some(n.to_string()),
        serde_json::Value::Bool(b) => Some(b.to_string()),
        _ => None,
    };
    let mut bad = 0;
    let mut out = Vec::new();
    for it in items {
        let (Some(key), Some(value)) = (it.get("key").and_then(text), it.get("value").and_then(text)) else {
            bad += 1;
            continue;
        };
        if key.is_empty() {
            bad += 1;
            continue;
        }
        out.push(RawChange {
            key,
            section: it.get("section").and_then(text).filter(|s| !s.is_empty()),
            value,
            why: it.get("why").and_then(text).unwrap_or_default(),
        });
    }
    Ok((out, bad))
}

/// A change that was dropped, and why (in the UI language).
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Dropped {
    pub key: String,
    pub value: String,
    pub reason: String,
}

/// The items checked against `refs`: the valid ones, and the dropped ones with their reasons.
pub fn validate(lang: &str, refs: &[SettingRef], raw: &[RawChange]) -> (Vec<Proposed>, Vec<Dropped>) {
    let mut ok: Vec<Proposed> = Vec::new();
    let mut dropped = Vec::new();
    let mut drop = |c: &RawChange, reason: String| dropped.push(Dropped { key: c.key.clone(), value: c.value.clone(), reason });
    for c in raw {
        if ok.iter().any(|p| p.key == c.key) {
            drop(c, tr(lang, "aifix.drop_duplicate").to_string());
            continue;
        }
        if ok.len() >= MAX_CHANGES {
            drop(c, trf(lang, "aifix.drop_too_many", &[("n", &MAX_CHANGES.to_string())]));
            continue;
        }
        match check_value(lang, refs, None, c.section.as_deref(), &c.key, &c.value) {
            Err(reason) => drop(c, reason),
            Ok((r, v)) if r.value.eq_ignore_ascii_case(&v) => drop(c, tr(lang, "aifix.drop_unchanged").to_string()),
            Ok((r, v)) => ok.push(Proposed {
                store: r.store,
                section: r.section.clone(),
                key: r.key.clone(),
                id: r.id.clone(),
                label: r.label.clone(),
                value: v,
                current: r.value.clone(),
                why: c.why.chars().take(400).collect(),
            }),
        }
    }
    (ok, dropped)
}

/// What the UI shows of an answer.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ParsedAnswer {
    /// The answer without the block.
    pub markdown: String,
    pub changes: Vec<Proposed>,
    pub dropped: Vec<Dropped>,
    /// The block was there but not JSON (the message, in the UI language).
    pub error: Option<String>,
}

pub fn parse_answer(lang: &str, refs: &[SettingRef], answer: &str) -> ParsedAnswer {
    let ex = extract(answer);
    let mut res = ParsedAnswer { markdown: ex.markdown, changes: Vec::new(), dropped: Vec::new(), error: None };
    let Some(block) = ex.block else { return res };
    match parse_block(&block) {
        Err(e) => res.error = Some(trf(lang, "aifix.bad_json", &[("e", &e)])),
        Ok((raw, bad)) => {
            let (ok, dropped) = validate(lang, refs, &raw);
            res.changes = ok;
            res.dropped = dropped;
            for _ in 0..bad {
                res.dropped.push(Dropped { key: "?".into(), value: String::new(), reason: tr(lang, "aifix.drop_item").to_string() });
            }
        }
    }
    res
}

// ---------------------------------------------------------------- the current schema

/// The settings of `install` (with the keys larp added since v1.2.3 that `save_settings`
/// appends) and the hardware recommendations for them; None before an install.
pub fn schema(lang: &str, install: &Path) -> Option<(AllSettings, Vec<Rec>)> {
    if !crate::paths::is_larp_dir(install) {
        return None;
    }
    let mut all = crate::settings::load_all(lang, install).ok()?;
    if all.game_available {
        let missing = crate::recommend::missing_appendable(&all.game);
        all.game.extend(missing);
    }
    let recs = crate::recommend::recommended(&all, crate::recommend::recommend(&crate::hardware_cached().hw, !all.game.is_empty()));
    Some((all, recs))
}

/// The reference for `install` now, with the adapted recommendations that still hold.
pub fn current_refs(lang: &str, install: &Path) -> Vec<SettingRef> {
    let Some((all, recs)) = schema(lang, install) else { return Vec::new() };
    let plain = refs(&all, &recs, &AdaptedMap::new());
    let adapted = adapted::current(install, &plain);
    refs(&all, &recs, &adapted)
}

/// The instructions a run gets now (personal names masked).
pub fn instructions_now() -> String {
    let (dir, lang) = crate::current();
    let user = crate::paths::load_state().ai_agents.user_instructions;
    crate::mask_personal(&instructions_md(&lang, &current_refs(&lang, &dir), &user))
}

// ---------------------------------------------------------------- commands

#[derive(Serialize)]
pub struct InstructionsView {
    pub markdown: String,
    pub user: String,
    pub max: usize,
}

/// The instructions as a run gets them now, and the own ones.
#[tauri::command]
pub async fn ai_instructions() -> Result<InstructionsView, String> {
    crate::blocking(|| InstructionsView {
        markdown: instructions_now(),
        user: crate::paths::load_state().ai_agents.user_instructions,
        max: USER_MAX_CHARS,
    })
    .await
}

/// Stores the own instructions (capped); the text kept.
#[tauri::command]
pub async fn ai_user_instructions_set(text: String) -> Result<String, String> {
    crate::blocking(move || {
        let _l = crate::lock(&crate::STATE_LOCK);
        let mut st = crate::paths::load_state();
        st.ai_agents.user_instructions = cap_user(&text);
        crate::paths::save_state(&st).map_err(|e| trf(st.lang(), "err.save_choice", &[("e", &e.to_string())]))?;
        Ok(st.ai_agents.user_instructions)
    })
    .await?
}

/// "Zurücksetzen": the adapted recommendation of `key` removed (None: all of them); how many.
#[tauri::command]
pub async fn adapted_reset(key: Option<String>) -> Result<usize, String> {
    crate::blocking(move || {
        let (dir, _) = crate::current();
        let mut n = 0;
        adapted::update(&dir, |m| {
            n = adapted::reset(m, key.as_deref());
            n > 0
        });
        n
    })
    .await
}

#[cfg(test)]
#[path = "aifix_tests.rs"]
pub(crate) mod tests;
