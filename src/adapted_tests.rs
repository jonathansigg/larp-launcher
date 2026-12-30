use super::*;
use crate::aifix::tests::{all, hw};
use crate::perf::{Evidence, Finding, SetValue, Suggestion, Summary};
use crate::recommend::{merge_adapted, Rec};
use crate::stores::Store;

fn basis(driver: &str, larp: &str) -> Basis {
    Basis { driver: driver.into(), larp: larp.into() }
}

fn entry(store: Store, section: &str, value: &str, source: Source, date: &str) -> Adapted {
    Adapted {
        store,
        section: section.into(),
        value: value.into(),
        source,
        agent: if source == Source::Ai { "Claude Code".into() } else { String::new() },
        finding: if source == Source::Log { "low_fps_gpu".into() } else { String::new() },
        reason: String::new(),
        date: date.into(),
        basis: basis("566.14", "abc123"),
    }
}

fn analysis(windows: usize, findings: Vec<Finding>) -> Analysis {
    Analysis {
        lines: 1000,
        summary: Some(Summary {
            windows,
            avg_fps: 40.0,
            low1_fps: 20.0,
            median_ms: 25.0,
            hitches: 0,
            target_fps: Some(60.0),
            series: Vec::new(),
        }),
        findings,
        has_reports: true,
    }
}

fn finding(id: &'static str, severity: Severity, evidence: usize, key: &str, value: &str) -> Finding {
    Finding {
        id,
        severity,
        params: Default::default(),
        evidence: (0..evidence).map(|n| Evidence { line: n + 1, time: None, text: "x".into() }).collect(),
        suggestions: vec![
            Suggestion { id: "tip", params: Default::default(), set: None, jump: None },
            Suggestion {
                id: "set",
                params: Default::default(),
                set: Some(SetValue {
                    store: Store::Settings,
                    section: "picture".into(),
                    key: key.into(),
                    value: value.into(),
                    current: "quality".into(),
                }),
                jump: Some(format!("g|picture|{key}")),
            },
        ],
    }
}

#[test]
fn dates() {
    assert_eq!(date_of(0), "1970-01-01");
    assert_eq!(date_of(951_782_400), "2000-02-29");
    assert_eq!(date_of(1_796_774_400), "2026-12-09");
}

#[test]
fn adapted_overrides_the_hardware_value() {
    let mut m = AdaptedMap::new();
    m.insert("upscaler_mode".into(), entry(Store::Settings, "picture", "performance", Source::Log, "2026-12-09"));
    m.insert("stream_budget".into(), entry(Store::Menu, "", "2500", Source::Ai, "2026-12-09"));
    // the same key in another section is not this one
    m.insert("frame_rate".into(), entry(Store::Settings, "layer", "60", Source::Log, "2026-12-09"));
    let recs = vec![
        Rec { store: Store::Settings, section: "picture".into(), key: "upscaler_mode".into(), value: "balanced".into() },
        Rec { store: Store::Settings, section: "picture".into(), key: "frame_rate".into(), value: "120".into() },
        Rec { store: Store::Menu, section: String::new(), key: "console".into(), value: "series-s".into() },
    ];
    let out = merge_adapted(recs, &m);
    let get = |k: &str, sec: &str| out.iter().find(|r| r.rec.key == k && r.rec.section == sec).unwrap();
    let up = get("upscaler_mode", "picture");
    assert_eq!((up.rec.value.as_str(), up.hardware.as_deref()), ("performance", Some("balanced")));
    assert_eq!(up.adapted.as_ref().unwrap().source, Source::Log);
    let fr = get("frame_rate", "picture");
    assert_eq!((fr.rec.value.as_str(), fr.hardware.as_deref(), fr.adapted.is_none()), ("120", None, true));
    assert!(get("console", "").adapted.is_none());
    // keys without a hardware value are added
    let sb = get("stream_budget", "");
    assert_eq!((sb.rec.value.as_str(), sb.hardware.as_deref()), ("2500", None));
    assert_eq!(get("frame_rate", "layer").rec.value, "60");
    assert_eq!(out.len(), 5);
    // serialized for the UI: the Rec's fields flat, plus hardware and adapted
    let v = serde_json::to_value(up).unwrap();
    assert_eq!(v["key"], "upscaler_mode");
    assert_eq!(v["value"], "performance");
    assert_eq!(v["hardware"], "balanced");
    assert_eq!(v["adapted"]["source"], "log");
    assert!(serde_json::to_value(get("console", "")).unwrap().get("adapted").is_none());
}

#[test]
fn dropped_when_driver_or_larp_changes() {
    let refs = crate::aifix::refs(&all(), &hw(), &AdaptedMap::new());
    let mut m = AdaptedMap::new();
    m.insert("upscaler_mode".into(), entry(Store::Settings, "picture", "performance", Source::Log, "2026-12-09"));
    assert!(prune(&mut m, &refs, &basis("566.14", "abc123")).is_empty());
    // an unknown side is no change
    assert!(prune(&mut m, &refs, &basis("", "abc123")).is_empty());
    assert_eq!(prune(&mut m, &refs, &basis("572.16", "abc123")), vec!["upscaler_mode".to_string()]);
    assert!(m.is_empty());
    m.insert("upscaler_mode".into(), entry(Store::Settings, "picture", "performance", Source::Log, "2026-12-09"));
    assert_eq!(prune(&mut m, &refs, &basis("566.14", "def456")).len(), 1);
}

#[test]
fn dropped_when_the_schema_no_longer_takes_it() {
    let refs = crate::aifix::refs(&all(), &hw(), &AdaptedMap::new());
    let now = basis("566.14", "abc123");
    let mut m = AdaptedMap::new();
    m.insert("upscaler_mode".into(), entry(Store::Settings, "picture", "ultra", Source::Ai, "2026-12-09")); // not a value
    m.insert("gone_key".into(), entry(Store::Settings, "picture", "on", Source::Log, "2026-12-09")); // not in the schema
    m.insert("mod_folder".into(), entry(Store::Settings, "untested", "D:\\y", Source::Ai, "2026-12-09")); // a path
    m.insert("frame_rate".into(), entry(Store::Settings, "picture", "90", Source::Log, "2026-12-09")); // in range: kept
    m.insert("stream_budget".into(), entry(Store::Launcher, "", "2500", Source::Log, "2026-12-09")); // wrong store
    let mut gone = prune(&mut m, &refs, &now);
    gone.sort();
    assert_eq!(gone, vec!["gone_key", "mod_folder", "stream_budget", "upscaler_mode"]);
    assert_eq!(m.keys().collect::<Vec<_>>(), vec!["frame_rate"]);
}

#[test]
fn newer_findings_win_and_clean_sessions_keep() {
    let b = basis("566.14", "abc123");
    let mut m = AdaptedMap::new();
    // only solid findings: warn/error, with evidence, from a long enough session, not "building"
    let a = analysis(
        MIN_WINDOWS,
        vec![
            finding("low_fps_gpu", Severity::Warn, 2, "upscaler_mode", "balanced"),
            finding("info_one", Severity::Info, 3, "frame_rate", "60"),
            finding("no_evidence", Severity::Error, 0, "frame_rate", "30"),
            finding("building", Severity::Warn, 2, "frame_rate", "30"),
            finding("path_one", Severity::Warn, 2, "mod_folder", "D:\\y"),
        ],
    );
    let new = from_analysis(&a, "2026-12-01", &b);
    assert_eq!(new.len(), 1, "{new:?}");
    assert!(upsert(&mut m, new));
    assert_eq!(m["upscaler_mode"].value, "balanced");
    assert_eq!(m["upscaler_mode"].finding, "low_fps_gpu");
    // a short session counts for nothing
    assert!(from_analysis(
        &analysis(MIN_WINDOWS - 1, vec![finding("low_fps_gpu", Severity::Warn, 2, "upscaler_mode", "performance")]),
        "2026-12-02",
        &b
    )
    .is_empty());
    // a clean session (no finding for the key) keeps it
    assert!(!upsert(&mut m, from_analysis(&analysis(40, Vec::new()), "2026-12-05", &b)));
    assert_eq!(m["upscaler_mode"].value, "balanced");
    // a newer finding with another value replaces it
    let newer =
        from_analysis(&analysis(40, vec![finding("low_fps_gpu", Severity::Error, 1, "upscaler_mode", "performance")]), "2026-12-09", &b);
    assert!(upsert(&mut m, newer));
    assert_eq!((m["upscaler_mode"].value.as_str(), m["upscaler_mode"].date.as_str()), ("performance", "2026-12-09"));
    // and an AI answer after that replaces it too
    let refs = crate::aifix::refs(&all(), &hw(), &AdaptedMap::new());
    let p = crate::aifix::parse_answer(
        "en",
        &refs,
        "```larp-changes\n[{\"key\":\"upscaler_mode\",\"value\":\"balanced\",\"why\":\"Mehr Schärfe\"}]\n```",
    );
    assert!(upsert(&mut m, from_ai(&p.changes, "Gemini CLI", "2026-12-10", &b)));
    let e = &m["upscaler_mode"];
    assert_eq!((e.source, e.value.as_str(), e.agent.as_str(), e.reason.as_str()), (Source::Ai, "balanced", "Gemini CLI", "Mehr Schärfe"));
}

#[test]
fn reset_one_or_all() {
    let mut m = AdaptedMap::new();
    m.insert("upscaler_mode".into(), entry(Store::Settings, "picture", "performance", Source::Log, "2026-12-09"));
    m.insert("frame_rate".into(), entry(Store::Settings, "picture", "60", Source::Ai, "2026-12-09"));
    assert_eq!(reset(&mut m, Some("nope")), 0);
    assert_eq!(reset(&mut m, Some("frame_rate")), 1);
    assert_eq!(m.len(), 1);
    assert_eq!(reset(&mut m, None), 1);
    assert!(m.is_empty());
}

/// launcher.json keeps the map per larp folder; a broken entry costs only itself, an empty map
/// is not written.
#[test]
fn persists_in_launcher_json() {
    let dir = std::env::temp_dir().join(format!("larp-launcher-adapted-{}", std::process::id()));
    let key = crate::source::install_key(&dir);
    let mut st = crate::paths::LauncherState::default();
    assert!(!serde_json::to_string(&st).unwrap().contains("adapted_recs"));
    let mut m = AdaptedMap::new();
    m.insert("upscaler_mode".into(), entry(Store::Settings, "picture", "performance", Source::Ai, "2026-12-09"));
    st.adapted_recs.insert(key.clone(), m.clone());
    let json = serde_json::to_string_pretty(&st).unwrap();
    assert!(
        json.contains("\"adapted_recs\"") && json.contains("\"source\": \"ai\"") && json.contains("\"agent\": \"Claude Code\""),
        "{json}"
    );
    let back = serde_json::from_str::<crate::paths::LauncherState>(&json).unwrap();
    assert_eq!(back.adapted_recs.get(&key), Some(&m));
    // a broken entry for another folder does not lose this one
    let broken = json.replacen("\"adapted_recs\": {", "\"adapted_recs\": {\n    \"X:\\\\other\": 42,", 1);
    let back = serde_json::from_str::<crate::paths::LauncherState>(&broken).unwrap();
    assert_eq!(back.adapted_recs.get(&key), Some(&m), "{broken}");
    assert!(!back.adapted_recs.contains_key("X:\\other"));
}
