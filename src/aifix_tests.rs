use super::*;
use crate::adapted::{Basis, Source};
use crate::stores::StartSetting;

pub(crate) fn setting(section: &str, key: &str, value: &str, choices: &[&str], range: Option<(f64, f64)>) -> Setting {
    Setting {
        section: section.into(),
        key: key.into(),
        value: value.into(),
        title: format!("Title of {key}"),
        help: String::new(),
        choices: choices.iter().map(|c| c.to_string()).collect(),
        range,
    }
}

pub(crate) fn all() -> AllSettings {
    let start = |store: Store, key: &str, value: &str, choices: &[&str], range| StartSetting {
        store,
        default: String::new(),
        setting: setting("", key, value, choices, range),
    };
    AllSettings {
        start: vec![
            start(Store::Menu, "console", "series-x", &["series-x", "series-s"], None),
            start(Store::Menu, "stream_budget", "default", &["default"], Some((1.0, 8192.0))),
            start(Store::Launcher, "pipeline_wait", "off", &["off"], Some((1.0, 99.0))),
        ],
        game: vec![
            setting("picture", "upscaler_mode", "quality", &["default", "quality", "balanced", "performance"], None),
            setting("picture", "frame_rate", "default", &["default", "30", "60", "120"], Some((20.0, 240.0))),
            setting("picture", "hdr_lut", "", &[], None),
            setting("untested", "mod_folder", "C:\\x", &["C:\\x", "D:\\y"], None),
            setting("layer", "keep_graphics_pipelines", "off", &["off", "on"], None),
            setting("picture", "first_only", "a", &["a", "b"], None),
        ],
        game_available: true,
        game_defaults: false,
        first_start_only: vec!["picture|first_only".into()],
        migrated: Vec::new(),
        migration_error: None,
        title_values: Default::default(),
        sizes: Vec::new(),
    }
}

pub(crate) fn hw() -> Vec<Rec> {
    vec![Rec { store: Store::Settings, section: "picture".into(), key: "upscaler_mode".into(), value: "balanced".into() }]
}

fn adapted_map() -> AdaptedMap {
    let mut m = AdaptedMap::new();
    m.insert(
        "upscaler_mode".into(),
        Adapted {
            store: Store::Settings,
            section: "picture".into(),
            value: "performance".into(),
            source: Source::Log,
            agent: String::new(),
            finding: "low_fps_gpu".into(),
            reason: String::new(),
            date: "2026-12-09".into(),
            basis: Basis::default(),
        },
    );
    m
}

#[test]
fn reference_lists_the_real_keys_and_the_contract() {
    let refs = refs(&all(), &hw(), &adapted_map());
    let md = instructions_md("de", &refs, "");
    for part in [
        "Answer in **German**",
        "### start options (menu_style.ini)",
        "- `console` – Console profile (Series X / Series S) · now `series-x` · allowed: `series-x`, `series-s` · changeable",
        "### settings.ini [picture]",
        "- `upscaler_mode` – Title of upscaler_mode · now `quality` · allowed: `default`, `quality`, `balanced`, `performance` · hardware: `balanced` · adapted: `performance` (from play.log of 2026-12-09, finding low_fps_gpu) · changeable",
        "`frame_rate`",
        "a whole number 20–240",
        "- `hdr_lut` – Title of hdr_lut · not changeable by you",
        "- `mod_folder` – Title of mod_folder · not changeable by you",
        "- `first_only` – Title of first_only · not changeable by you",
        "## OUTPUT CONTRACT",
        "```larp-changes",
        "\"key\":\"upscaler_mode\"",
        "## Safety rules",
    ] {
        assert!(md.contains(part), "missing {part:?}:\n{md}");
    }
    assert!(!md.contains("{{"), "placeholders left:\n{md}");
    assert!(!md.contains("## User instructions"));
    // free-text values (paths) are not listed
    assert!(!md.contains("C:\\x`"), "{md}");
    // no settings: no changes
    assert!(instructions_md("en", &[], "").contains("Do not suggest setting changes"));
}

/// The real settings.ini keys of larp v1.2.3's default file show up in the reference.
#[test]
fn reference_from_the_real_default_file() {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests").join("fixtures");
    let Some(file) = std::fs::read_dir(&dir).ok().and_then(|d| {
        d.filter_map(|e| e.ok())
            .map(|e| e.path())
            .find(|p| p.file_name().is_some_and(|n| n.to_string_lossy().contains("settings") && n.to_string_lossy().ends_with(".ini")))
    }) else {
        return;
    };
    let mut a = all();
    a.game = crate::settings::parse_game(&std::fs::read_to_string(file).unwrap());
    let md = instructions_md("en", &refs(&a, &[], &AdaptedMap::new()), "");
    for g in &a.game {
        assert!(md.contains(&format!("- `{}` – ", g.key)), "{} missing", g.key);
    }
}

#[test]
fn each_cli_gets_its_own_file() {
    assert_eq!(instruction_file("claude"), Some("CLAUDE.md"));
    assert_eq!(instruction_file("gemini"), Some("GEMINI.md"));
    assert_eq!(instruction_file("codex"), Some("AGENTS.md"));
    assert_eq!(instruction_file("other"), None);
    for a in crate::aiagents::AGENTS {
        assert!(instruction_file(a.id).is_some(), "{}", a.id);
    }
    // and the same text goes in front of the prompt on stdin
    let p = crate::aiagents::run_prompt("# Instr\n", "PROMPT");
    assert!(p.starts_with("# Instr") && p.ends_with("PROMPT") && p.contains("\n---\n"), "{p}");
}

#[test]
fn user_instructions_appended_and_capped() {
    let refs = refs(&all(), &hw(), &AdaptedMap::new());
    let md = instructions_md("en", &refs, "  Antworte immer mit **Du**.\r\nKurz bitte.  ");
    let at = md.find("## User instructions").expect("user section");
    assert!(at > md.find("## OUTPUT CONTRACT").unwrap(), "after the contract");
    assert!(md.ends_with("Antworte immer mit **Du**.\nKurz bitte.\n"), "{md}");
    let long = "ä".repeat(USER_MAX_CHARS + 50);
    assert_eq!(cap_user(&long).chars().count(), USER_MAX_CHARS);
    assert_eq!(cap_user("   \n "), "");
    let md = instructions_md("en", &refs, &long);
    assert!(!md.contains(&"ä".repeat(USER_MAX_CHARS + 1)));
}

#[test]
fn extracts_the_last_block_and_strips_all() {
    let a = "## Diagnose\nzu langsam\n\n```larp-changes\n[{\"key\":\"console\",\"value\":\"series-s\"}]\n```\nMehr Text\n``` Larp-Changes \n[{\"key\":\"upscaler_mode\",\"value\":\"performance\",\"why\":\"GPU\"}]\n```\n";
    let ex = extract(a);
    assert_eq!(ex.markdown, "## Diagnose\nzu langsam\n\nMehr Text");
    assert_eq!(ex.block.as_deref(), Some("[{\"key\":\"upscaler_mode\",\"value\":\"performance\",\"why\":\"GPU\"}]"));
    // other code blocks stay
    let ex = extract("x\n```json\n[1]\n```\n");
    assert_eq!(ex.block, None);
    assert!(ex.markdown.contains("```json"));
    // an unclosed block (a cut answer) runs to the end
    let ex = extract("Text\r\n```larp-changes\r\n[{\"key\":\"a\",\"value\":\"b\"}]");
    assert_eq!(ex.markdown, "Text");
    assert_eq!(ex.block.as_deref(), Some("[{\"key\":\"a\",\"value\":\"b\"}]"));
}

#[test]
fn parses_items_leniently() {
    let (items, bad) = parse_block("[{\"key\":\"frame_rate\",\"value\":60,\"why\":\"x\"},{\"value\":\"a\"},\"text\",{\"key\":\"hdr\",\"value\":true,\"section\":\"\"}]").unwrap();
    assert_eq!(bad, 2);
    assert_eq!(items[0], RawChange { key: "frame_rate".into(), section: None, value: "60".into(), why: "x".into() });
    assert_eq!(items[1].value, "true");
    assert_eq!(parse_block("{\"changes\":[{\"key\":\"a\",\"value\":\"b\"}]}").unwrap().0.len(), 1);
    assert_eq!(parse_block("{\"key\":\"a\",\"value\":\"b\"}").unwrap().0.len(), 1);
    assert!(parse_block("[{\"key\": \"a\", ").is_err());
    assert!(parse_block("42").is_err());
}

#[test]
fn validates_against_the_schema() {
    let refs = refs(&all(), &hw(), &AdaptedMap::new());
    let raw = |k: &str, v: &str| RawChange { key: k.into(), section: None, value: v.into(), why: format!("why {k}") };
    let (ok, dropped) = validate(
        "en",
        &refs,
        &[
            raw("upscaler_mode", "Performance"), // case: the schema's spelling
            raw("frame_rate", "90"),             // in range
            raw("nope", "1"),                    // unknown
            raw("console", "series-z"),          // not allowed
            raw("stream_budget", "2000000"),     // out of range
            raw("pipeline_wait", "off"),         // unchanged
            raw("upscaler_mode", "balanced"),    // duplicate
            raw("hdr_lut", "x"),                 // free text
            raw("mod_folder", "D:\\y"),          // a path
            raw("first_only", "b"),              // waits for the first start
            raw("frame_rate", "60"),             // duplicate again
        ],
    );
    assert_eq!(ok.len(), 2, "{ok:?}");
    assert_eq!(
        (ok[0].key.as_str(), ok[0].value.as_str(), ok[0].current.as_str(), ok[0].id.as_str()),
        ("upscaler_mode", "performance", "quality", "g|picture|upscaler_mode")
    );
    assert_eq!(ok[0].why, "why upscaler_mode");
    assert_eq!((ok[1].key.as_str(), ok[1].value.as_str()), ("frame_rate", "90"));
    let reasons: Vec<(&str, &str)> = dropped.iter().map(|d| (d.key.as_str(), d.reason.as_str())).collect();
    assert_eq!(reasons[0], ("nope", "unknown setting"));
    assert!(reasons[1].1.contains("series-z"), "{reasons:?}");
    assert!(reasons[2].1.contains("2000000"), "{reasons:?}");
    assert_eq!(reasons[3], ("pipeline_wait", "already has this value"));
    assert_eq!(reasons[4], ("upscaler_mode", "proposed twice"));
    for (i, k) in [(5, "hdr_lut"), (6, "mod_folder"), (7, "first_only")] {
        assert_eq!(reasons[i].0, k);
        assert!(reasons[i].1.starts_with("may not be changed"), "{reasons:?}");
    }
    assert_eq!(reasons[8], ("frame_rate", "proposed twice"));
    // German reasons
    let (_, d) = validate("de", &refs, &[raw("nope", "1")]);
    assert_eq!(d[0].reason, "unbekannte Einstellung");
    // store and section narrow the key
    assert_eq!(check_value("en", &refs, Some(Store::Menu), None, "stream_budget", "2500").unwrap().1, "2500");
    assert!(check_value("en", &refs, Some(Store::Launcher), None, "stream_budget", "2500").is_err(), "wrong store");
    assert!(check_value("en", &refs, None, Some("layer"), "upscaler_mode", "performance").is_err(), "wrong section");
}

#[test]
fn caps_the_number_of_changes() {
    let mut a = all();
    for n in 0..MAX_CHANGES + 2 {
        a.game.push(setting("extra", &format!("k{n}"), "a", &["a", "b"], None));
    }
    let refs = refs(&a, &[], &AdaptedMap::new());
    let raw: Vec<RawChange> =
        (0..MAX_CHANGES + 2).map(|n| RawChange { key: format!("k{n}"), section: None, value: "b".into(), why: String::new() }).collect();
    let (ok, dropped) = validate("en", &refs, &raw);
    assert_eq!(ok.len(), MAX_CHANGES);
    assert_eq!(dropped.len(), 2);
    assert_eq!(dropped[0].reason, format!("more than {MAX_CHANGES} changes"));
}

#[test]
fn parses_a_whole_answer() {
    let refs = refs(&all(), &hw(), &AdaptedMap::new());
    let p = parse_answer("en", &refs, "Text `upscaler_mode`\n\n```larp-changes\n[{\"key\":\"upscaler_mode\",\"value\":\"balanced\",\"why\":\"w\"},{\"key\":\"x\",\"value\":\"y\"},{}]\n```");
    assert_eq!(p.markdown, "Text `upscaler_mode`");
    assert_eq!(p.changes.len(), 1);
    assert_eq!(p.dropped.len(), 2);
    assert_eq!(p.dropped[1].reason, "entry without a key or value");
    assert_eq!(p.error, None);
    let p = parse_answer("en", &refs, "Text\n```larp-changes\n[{\"key\":\n```\nafter");
    assert_eq!(p.markdown, "Text\nafter");
    assert!(p.changes.is_empty());
    assert!(p.error.as_deref().is_some_and(|e| e.starts_with("The block of proposed changes is not valid JSON")), "{:?}", p.error);
    let p = parse_answer("en", &refs, "Nothing to change.");
    assert_eq!((p.markdown.as_str(), p.changes.len(), p.error.is_none()), ("Nothing to change.", 0, true));
}

#[test]
fn locked_keys() {
    for k in ["mod_folder", "install_path", "repo_url", "log_dir", "api_token", "exe_name"] {
        assert!(!adaptable_key(k), "{k}");
    }
    for k in ["upscaler_mode", "frame_rate", "stream_budget", "hdr", "keep_graphics_pipelines"] {
        assert!(adaptable_key(k), "{k}");
    }
}

/// The backend texts of this feature exist in all six languages.
#[test]
fn backend_texts_in_every_language() {
    for k in [
        "aifix.drop_unknown",
        "aifix.drop_locked",
        "aifix.drop_unchanged",
        "aifix.drop_duplicate",
        "aifix.drop_too_many",
        "aifix.drop_item",
        "aifix.bad_json",
    ] {
        let texts: std::collections::BTreeSet<&str> = crate::i18n::LANGS.iter().map(|l| crate::i18n::tr(l, k)).collect();
        assert_eq!(texts.len(), crate::i18n::LANGS.len(), "{k}: one text per language");
        assert!(!texts.contains(k), "{k}");
    }
}

/// ui/aifix.js and ui/console.js: the answer's key mentions become "Zur Einstellung" links,
/// escaped (no HTML from the answer, the labels or the ids), the streamed block hidden. Runs
/// under node; skipped where node is not installed.
#[test]
fn aifix_js_links_and_escapes() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("ui");
    let script = r###"
const C = require(process.argv[1]);
const F = require(process.argv[2]);
const links = F.afxLinks([
  { key: "upscaler_mode", id: "g|picture|upscaler_mode", label: "Upscaler-Modus" },
  { key: "evil", id: "g|x|\"><img src=x onerror=alert(1)>", label: "<img src=y>" },
  { key: "hdr", id: "s|launcher|hdr", label: "HDR" },
], "→ Zur Einstellung");
const md = C.conMarkdown("Stell `upscaler_mode` auf **performance**; der Upscaler-Modus hilft. Noch einmal `upscaler_mode`.\n- `evil` und <img src=y> und `hdr` und HDR\n```\n`upscaler_mode`\n```", links);
console.log(md);
console.log("---");
console.log(JSON.stringify(F.afxHideBlock("Antwort\n```larp-changes\n[{\"key\":")));
console.log(JSON.stringify(F.afxHideBlock("A\n```larp-changes\n[]\n```\nB")));
console.log(JSON.stringify(F.afxHideBlock("A\n```json\n[]\n```")));
"###;
    let Ok(res) = std::process::Command::new("node").arg("-e").arg(script).arg(root.join("console.js")).arg(root.join("aifix.js")).output()
    else {
        eprintln!("node not found: aifix.js test skipped");
        return;
    };
    assert!(res.status.success(), "{}", String::from_utf8_lossy(&res.stderr));
    let out = String::from_utf8_lossy(&res.stdout).replace("\r\n", "\n");
    let (md, rest) = out.split_once("\n---\n").unwrap();
    // every mention is a link; the first backticked one per key also says "→ Zur Einstellung"
    assert_eq!(md.matches("data-jump=\"g|picture|upscaler_mode\"").count(), 3, "{md}");
    assert_eq!(md.matches("→ Zur Einstellung</span>").count(), 3, "first mention per key only:\n{md}");
    assert!(md.contains("<button type=\"button\" class=\"ai-key\" data-jump=\"g|picture|upscaler_mode\""), "{md}");
    assert!(md.contains("<code>upscaler_mode</code>"), "{md}");
    assert!(md.contains("Upscaler-Modus</button>"), "label linked:\n{md}");
    // no HTML from the answer, a label or an id
    assert!(!md.contains("<img"), "{md}");
    assert!(md.contains("data-jump=\"g|x|&quot;&gt;&lt;img src=x onerror=alert(1)&gt;\""), "{md}");
    assert!(md.contains("&lt;img src=y&gt;"), "{md}");
    // short labels (HDR) are not matched in text, the backticked key is
    assert_eq!(md.matches("data-jump=\"s|launcher|hdr\"").count(), 1, "{md}");
    // code blocks stay code
    assert!(md.contains("<pre><code>`upscaler_mode`</code></pre>"), "{md}");
    let lines: Vec<&str> = rest.lines().collect();
    assert_eq!(lines[0], "\"Antwort\"");
    assert_eq!(lines[1], "\"A\\nB\"");
    assert_eq!(lines[2], "\"A\\n```json\\n[]\\n```\"");
}

/// The UI texts of "Mit KI beheben" and the adapted recommendations exist once in each of the
/// six language blocks of ui/i18n.js, and every key aifix.js / recommend.js use is one of them.
#[test]
fn ui_texts_in_every_language() {
    let ui = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("ui");
    let read = |f: &str| std::fs::read_to_string(ui.join(f)).unwrap().replace("\r\n", "\n"); // a Windows checkout has CRLF
    let text = read("i18n.js");
    let mut used: std::collections::BTreeSet<String> = Default::default();
    for file in ["aifix.js", "recommend.js", "index.html"] {
        let src = read(file);
        for part in src.split('"').skip(1).step_by(2) {
            if part.ends_with(".js") || part.ends_with(".rs") || part.contains(' ') {
                continue;
            }
            if part.starts_with("aifix.") || part.starts_with("rec.adapted") || part.starts_with("rec.mark_adapted") {
                used.insert(part.to_string());
            }
        }
    }
    assert!(used.len() >= 30, "{used:?}");
    for lang in ["de", "\"de-CH\"", "en", "es", "fr", "\"pt-BR\""] {
        let head = format!("\n  {lang}: {{\n");
        let start = text.find(&head).unwrap_or_else(|| panic!("{lang} block"));
        let end = start + text[start..].find("\n  },").unwrap();
        let block = &text[start..end];
        for k in &used {
            assert_eq!(block.matches(&format!("\n    \"{k}\": \"")).count(), 1, "{lang}: {k}");
        }
    }
}
