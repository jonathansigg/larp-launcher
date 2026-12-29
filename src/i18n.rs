//! Backend texts in the launcher's six languages, kept in `texts.json`. The UI's own texts live
//! in ui/i18n.js.
//!
//! In two range errors, `{words}` is the words a key also accepts: in `err.invalid_int_range`
//! (settings.ini) each is followed by ", " (or there are none).

use std::collections::HashMap;
use std::sync::OnceLock;

/// The supported language codes.
pub const LANGS: [&str; 6] = ["de", "en", "es", "fr", "pt-BR", "de-CH"];

/// Language used for an unknown or unset code and for an empty text.
pub const FALLBACK: &str = "en";

/// Per key, the text per language code. `{name}` is a placeholder.
type Texts = HashMap<String, HashMap<String, String>>;

/// The data file: plain JSON, so that code in another language can read it too.
const JSON: &str = include_str!("texts.json");

fn texts() -> &'static Texts {
    static TEXTS: OnceLock<Texts> = OnceLock::new();
    TEXTS.get_or_init(|| serde_json::from_str(JSON).expect("texts.json is checked by the tests"))
}

/// The code itself if it is a supported language, else None.
pub fn supported(lang: &str) -> Option<&'static str> {
    LANGS.iter().copied().find(|l| *l == lang)
}

/// The text of `key` in `lang`; an unknown language or an empty text gives the English
/// text, an unknown key the key itself.
pub fn tr<'a>(lang: &str, key: &'a str) -> &'a str {
    let Some(row) = texts().get(key) else {
        return key;
    };
    let text = |l: &str| row.get(l).map(String::as_str).filter(|t| !t.is_empty());
    text(lang).or_else(|| text(FALLBACK)).unwrap_or(key)
}

/// `tr` with every `{name}` of `args` replaced by its value (in one pass, so a value that
/// itself contains braces stays as it is). Unknown placeholders are kept.
pub fn trf(lang: &str, key: &str, args: &[(&str, &str)]) -> String {
    let text = tr(lang, key);
    let mut out = String::with_capacity(text.len() + 16);
    let mut rest = text;
    while let Some(open) = rest.find('{') {
        out.push_str(&rest[..open]);
        let after = &rest[open + 1..];
        match after.find('}') {
            Some(close) => {
                let name = &after[..close];
                match args.iter().find(|(n, _)| *n == name) {
                    Some((_, v)) => out.push_str(v),
                    None => {
                        out.push('{');
                        out.push_str(name);
                        out.push('}');
                    }
                }
                rest = &after[close + 1..];
            }
            None => {
                out.push_str(&rest[open..]);
                rest = "";
            }
        }
    }
    out.push_str(rest);
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::{BTreeMap, BTreeSet};

    fn placeholders(text: &str) -> BTreeSet<String> {
        let mut out = BTreeSet::new();
        let mut rest = text;
        while let Some(open) = rest.find('{') {
            let after = &rest[open + 1..];
            let Some(close) = after.find('}') else { break };
            out.insert(after[..close].to_string());
            rest = &after[close + 1..];
        }
        out
    }

    #[test]
    fn every_key_in_all_languages_with_same_placeholders() {
        for (key, row) in texts() {
            assert_eq!(row.len(), LANGS.len(), "{key}: languages");
            let first = placeholders(&row["de"]);
            for lang in LANGS {
                let t = row.get(lang).unwrap_or_else(|| panic!("{key} missing in {lang}"));
                assert!(!t.trim().is_empty(), "{key} empty in {lang}");
                assert_eq!(placeholders(t), first, "{key} placeholders in {lang}");
            }
        }
        // a JSON parser keeps only the last of two equal names, so count the lines: one
        // `  "key": {` per key and one `    "lang": "text"` per language
        let lines = |indent: &str| JSON.lines().filter(|l| l.strip_prefix(indent).is_some_and(|r| r.starts_with('"'))).count();
        assert_eq!(lines("  "), texts().len(), "duplicate key in texts.json");
        assert_eq!(lines("    "), texts().len() * LANGS.len(), "duplicate language in texts.json");
    }

    #[test]
    fn english_differs_from_german() {
        assert_eq!(tr("de", "err.running"), "Spiel läuft – erst beenden");
        assert_eq!(tr("en", "err.running"), "Game is running – close it first");
        let differing = texts().values().filter(|t| t["de"] != t["en"]).count();
        assert_eq!(differing, texts().len(), "every text is translated");
    }

    #[test]
    fn fallbacks() {
        assert_eq!(tr("xx", "err.nothing_to_restore"), "There is no previous version to restore");
        assert_eq!(tr("", "err.nothing_to_restore"), tr("en", "err.nothing_to_restore"));
        assert_eq!(tr("de", "no.such.key"), "no.such.key");
        assert_eq!(supported("pt-BR"), Some("pt-BR"));
        assert_eq!(supported("de-CH"), Some("de-CH"));
        assert_eq!(supported("pt"), None);
    }

    #[test]
    fn trf_replaces_placeholders_once() {
        assert_eq!(trf("de", "err.game_exit_code", &[("code", "3")]), "Spiel beendet mit Code 3");
        assert_eq!(trf("en", "err.dir_not_found", &[("p", "C:\\{p}")]), "Folder not found: C:\\{p}");
        assert_eq!(trf("fr", "err.dir_not_found", &[]), "Dossier introuvable : {p}");
    }

    /// Every `"err.…"` / `"msg.…"` literal in the backend sources is a known key.
    #[test]
    fn keys_used_in_sources_exist() {
        let keys: BTreeSet<_> = texts().keys().map(String::as_str).collect();
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
        let mut used = 0;
        for entry in std::fs::read_dir(dir).unwrap() {
            let path = entry.unwrap().path();
            if path.extension().and_then(|e| e.to_str()) != Some("rs") {
                continue;
            }
            let src = std::fs::read_to_string(&path).unwrap();
            for prefix in ["\"err.", "\"msg."] {
                for (pos, _) in src.match_indices(prefix) {
                    let rest = &src[pos + 1..];
                    let end = rest.find('"').unwrap();
                    let key = &rest[..end];
                    let keyish = key.bytes().all(|b| b.is_ascii_lowercase() || b == b'.' || b == b'_');
                    if !keyish || key.ends_with('.') {
                        continue; // not a key, e.g. this test's doc comment
                    }
                    assert!(keys.contains(key), "{}: unknown key {key}", path.display());
                    used += 1;
                }
            }
        }
        assert!(used > 20, "only {used} keys found");
    }

    // ---- ui/i18n.js ----

    /// Keys per language of ui/i18n.js. The file's layout: `  <lang>: {` (lang optionally
    /// quoted), one `    "key": "text",` per line, closed by `  },`.
    fn ui_keys() -> BTreeMap<String, Vec<String>> {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("ui").join("i18n.js");
        let text = std::fs::read_to_string(path).unwrap();
        let mut out: BTreeMap<String, Vec<String>> = BTreeMap::new();
        let mut current: Option<String> = None;
        for line in text.lines() {
            if let Some(cur) = &current {
                let t = line.trim();
                if t == "}," || t == "}" {
                    current = None;
                } else if let Some(rest) = line.strip_prefix("    \"") {
                    let key = &rest[..rest.find('"').unwrap()];
                    out.get_mut(cur).unwrap().push(key.to_string());
                }
            } else if let Some(head) = line.strip_prefix("  ").and_then(|l| l.strip_suffix(": {")) {
                let lang = head.trim_matches('"');
                if LANGS.contains(&lang) {
                    out.insert(lang.to_string(), Vec::new());
                    current = Some(lang.to_string());
                }
            }
        }
        out
    }

    #[test]
    fn ui_languages_have_identical_keys() {
        let ui = ui_keys();
        assert_eq!(ui.keys().map(String::as_str).collect::<BTreeSet<_>>(), LANGS.into_iter().collect());
        let de: BTreeSet<_> = ui["de"].iter().collect();
        assert!(de.len() > 50, "only {} keys parsed", de.len());
        for lang in LANGS {
            let keys = &ui[lang];
            let set: BTreeSet<_> = keys.iter().collect();
            assert_eq!(set.len(), keys.len(), "duplicate key in {lang}");
            assert_eq!(set, de, "keys of {lang} differ from de");
        }
    }

    /// The `{name}` placeholders of every UI text, per language.
    fn ui_placeholders() -> BTreeMap<String, BTreeMap<String, BTreeSet<String>>> {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("ui").join("i18n.js");
        let text = std::fs::read_to_string(path).unwrap();
        let mut out: BTreeMap<String, BTreeMap<String, BTreeSet<String>>> = BTreeMap::new();
        let mut current: Option<String> = None;
        for line in text.lines() {
            if let Some(cur) = &current {
                let t = line.trim();
                if t == "}," || t == "}" {
                    current = None;
                } else if let Some(rest) = line.strip_prefix("    \"") {
                    let end = rest.find('"').unwrap();
                    let (key, value) = (&rest[..end], &rest[end + 1..]);
                    let mut names = BTreeSet::new();
                    let mut v = value;
                    while let Some(open) = v.find('{') {
                        let tail = &v[open + 1..];
                        match tail.find('}') {
                            Some(close) if tail[..close].bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_') => {
                                names.insert(tail[..close].to_string());
                                v = &tail[close + 1..];
                            }
                            _ => v = tail,
                        }
                    }
                    out.get_mut(cur).unwrap().insert(key.to_string(), names);
                }
            } else if let Some(head) = line.strip_prefix("  ").and_then(|l| l.strip_suffix(": {")) {
                let lang = head.trim_matches('"');
                if LANGS.contains(&lang) {
                    out.insert(lang.to_string(), BTreeMap::new());
                    current = Some(lang.to_string());
                }
            }
        }
        out
    }

    #[test]
    fn ui_placeholders_match_across_languages() {
        let all = ui_placeholders();
        let de = &all["de"];
        assert!(de.values().filter(|p| !p.is_empty()).count() > 5, "too few placeholders parsed");
        for lang in LANGS {
            for (key, names) in de {
                assert_eq!(all[lang].get(key), Some(names), "{lang}: placeholders of {key}");
            }
        }
    }

    /// The controls editor's labels: one per action and group, translated (not English copies,
    /// except where the word is the same, as key names are).
    #[test]
    fn ui_covers_controls_labels() {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("ui").join("i18n.js");
        let text = std::fs::read_to_string(path).unwrap();
        let ui = ui_keys();
        let wanted: Vec<String> = crate::controls::ACTIONS
            .iter()
            .map(|a| format!("ctl.action.{}", a.key))
            .chain(crate::controls::GROUPS.iter().map(|g| format!("ctl.group.{g}")))
            .collect();
        for key in &wanted {
            for lang in LANGS {
                assert!(ui[lang].contains(key), "{lang}: {key}");
            }
        }
        // the German labels differ from the English ones for most keys
        let line = |lang_start: &str, key: &str| {
            let block = &text[text.find(lang_start).unwrap()..];
            let l = block.lines().find(|l| l.trim_start().starts_with(&format!("\"{key}\":"))).unwrap();
            l.trim().to_string()
        };
        let same = wanted.iter().filter(|k| line("  de: {", k) == line("  en: {", k)).count();
        assert!(same * 10 < wanted.len(), "{same} German labels equal the English ones");
    }

    #[test]
    fn ui_covers_start_options_and_used_keys() {
        let ui = ui_keys();
        let en: BTreeSet<_> = ui["en"].iter().map(String::as_str).collect();
        for key in crate::stores::START_OPTIONS.iter().map(|o| o.key) {
            assert!(en.contains(format!("opt.{key}").as_str()), "opt.{key}");
            assert!(en.contains(format!("opt.{key}.help").as_str()), "opt.{key}.help");
        }
        for (key, label) in crate::recommend::LABELS {
            assert!(en.contains(label), "label of recommendation {key}: {label}");
        }
        // literals in every UI script and page (besides i18n.js) that look like keys of a
        // known group
        let groups: BTreeSet<_> = en.iter().map(|k| k.split('.').next().unwrap()).collect();
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("ui");
        let mut files: Vec<String> = std::fs::read_dir(&root)
            .unwrap()
            .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
            // larp-settings-i18n.js is generated data (larp's texts), no launcher code
            .filter(|f| (f.ends_with(".js") || f.ends_with(".html")) && f != "i18n.js" && f != LARP_TEXTS_FILE)
            .collect();
        files.sort();
        assert!(files.len() >= 2 && files.contains(&"app.js".to_string()), "{files:?}");
        for file in &files {
            let src = std::fs::read_to_string(root.join(file)).unwrap();
            for (pos, _) in src.match_indices('"') {
                let rest = &src[pos + 1..];
                let Some(end) = rest.find('"') else { continue };
                let lit = &rest[..end];
                let Some((group, tail)) = lit.split_once('.') else { continue };
                let keyish = !tail.is_empty() && lit.bytes().all(|b| b.is_ascii_lowercase() || b == b'.' || b == b'_');
                // a script's own name (index.html loads crash.js) is no key
                if keyish && groups.contains(group) && !files.iter().any(|f| f == lit) {
                    assert!(en.contains(lit), "{file}: unknown key {lit}");
                }
            }
        }
    }

    /// The Source card, the banner and the job panel (ui/source.js): every key the script
    /// names exists in all six languages (the scan above checks English only), and no key is
    /// built from a template string, which no scan could see.
    #[test]
    fn ui_source_keys_exist() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("ui");
        let src = std::fs::read_to_string(root.join("source.js")).unwrap();
        let ui = ui_keys();
        let mut used = BTreeSet::new();
        for (pos, _) in src.match_indices('"') {
            let rest = &src[pos + 1..];
            let Some(end) = rest.find('"') else { continue };
            let lit = &rest[..end];
            let keyish = ["src.", "job.", "banner.", "update."].iter().any(|p| lit.starts_with(p) && lit.len() > p.len())
                && lit.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'.' || b == b'_');
            if keyish {
                for lang in LANGS {
                    assert!(ui[lang].contains(&lit.to_string()), "{lang}: source.js uses unknown key {lit}");
                }
                used.insert(lit);
            }
        }
        assert!(used.len() > 40, "only {} keys found in source.js", used.len());
        for (i, _) in src.match_indices("t(`").chain(src.match_indices("setI18n(")) {
            let call = &src[i..src[i..].find(')').map_or(src.len(), |e| i + e)];
            assert!(!call.contains('`'), "source.js builds a key from a template: {call}");
        }
    }

    /// The Mods card (ui/mods.js) and its start-card switch: every key the script and the page
    /// name exists in all six languages, and no key is built from a template string.
    #[test]
    fn ui_mods_keys_exist() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("ui");
        let ui = ui_keys();
        let mut used = BTreeSet::new();
        for file in ["mods.js", "index.html"] {
            let src = std::fs::read_to_string(root.join(file)).unwrap();
            for (pos, _) in src.match_indices('"') {
                let rest = &src[pos + 1..];
                let Some(end) = rest.find('"') else { continue };
                let lit = &rest[..end];
                // a script's own name (index.html loads mods.js) is no key
                let keyish = ["mods.", "job.mod_", "play.no_mods"].iter().any(|p| lit.starts_with(p))
                    && lit != "mods.js"
                    && lit.bytes().all(|b| b.is_ascii_lowercase() || b == b'.' || b == b'_');
                if keyish {
                    for lang in LANGS {
                        assert!(ui[lang].contains(&lit.to_string()), "{lang}: {file} uses unknown key {lit}");
                    }
                    used.insert(lit.to_string());
                }
            }
            if file == "mods.js" {
                for (i, _) in src.match_indices("t(`").chain(src.match_indices("setI18n(")) {
                    let call = &src[i..src[i..].find(')').map_or(src.len(), |e| i + e)];
                    assert!(!call.contains('`'), "mods.js builds a key from a template: {call}");
                }
            }
        }
        assert!(used.len() > 30, "only {} keys found", used.len());
        for key in ["mods.warning", "play.no_mods", "mods.badge_experimental", "mods.badge_nvidia", "mods.status_manual"] {
            assert!(used.contains(key), "{key} not used");
        }
        // the description keys come from the catalog (mods::CATALOG)
        for m in crate::mods::CATALOG {
            for lang in LANGS {
                assert!(ui[lang].contains(&m.desc_key.to_string()), "{lang}: {}", m.desc_key);
            }
        }
        // mods.js is loaded after source.js (its job panel) and before app.js
        let html = ui_file("index.html");
        let at = |s: &str| html.find(&format!("<script src=\"{s}\"></script>")).unwrap_or_else(|| panic!("{s} not loaded"));
        assert!(at("source.js") < at("mods.js") && at("mods.js") < at("app.js"));
    }

    /// The installations list, its dialogs and the Start page's selector (ui/installs.js,
    /// index.html): every `inst.` key they use exists in all six languages, no key is built
    /// from a template, and installs.js loads after source.js and before app.js.
    #[test]
    fn ui_installs_keys_exist() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("ui");
        let ui = ui_keys();
        let mut used = BTreeSet::new();
        for file in ["installs.js", "index.html"] {
            let src = std::fs::read_to_string(root.join(file)).unwrap();
            for (pos, _) in src.match_indices('"') {
                let rest = &src[pos + 1..];
                let Some(end) = rest.find('"') else { continue };
                let lit = &rest[..end];
                if lit.starts_with("inst.") && lit.len() > 5 && lit.bytes().all(|b| b.is_ascii_lowercase() || b == b'.' || b == b'_') {
                    used.insert(lit.to_string());
                }
            }
            if file == "installs.js" {
                for (i, _) in src.match_indices("t(`").chain(src.match_indices("setI18n(")) {
                    let call = &src[i..src[i..].find(')').map_or(src.len(), |e| i + e)];
                    assert!(!call.contains('`'), "installs.js builds a key from a template: {call}");
                }
            }
        }
        assert!(used.len() > 40, "only {} keys found", used.len());
        for key in &used {
            for lang in LANGS {
                assert!(ui[lang].contains(key), "{lang}: unknown key {key}");
            }
        }
        let html = ui_file("index.html");
        let at = |s: &str| html.find(&format!("<script src=\"{s}\"></script>")).unwrap_or_else(|| panic!("{s} not loaded"));
        assert!(at("source.js") < at("installs.js") && at("installs.js") < at("app.js"));
    }

    /// The backup card and its import dialog (ui/backup.js, index.html): every `backup.` key
    /// they use exists in all six languages, also the ones built from a save's status.
    #[test]
    fn ui_backup_keys_exist() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("ui");
        let ui = ui_keys();
        let mut used = BTreeSet::new();
        for file in ["backup.js", "index.html"] {
            let src = std::fs::read_to_string(root.join(file)).unwrap();
            for (pos, _) in src.match_indices('"') {
                let rest = &src[pos + 1..];
                let Some(end) = rest.find('"') else { continue };
                let lit = &rest[..end];
                let keyish = lit.starts_with("backup.")
                    && lit != "backup.js"
                    && lit.bytes().all(|b| b.is_ascii_lowercase() || b == b'.' || b == b'_');
                if keyish {
                    used.insert(lit.to_string());
                }
            }
        }
        // `backup.unit_${status}`: backup.rs UnitStatus
        for s in ["added", "replaced", "same"] {
            used.insert(format!("backup.unit_{s}"));
        }
        assert!(used.len() > 30, "only {} keys found", used.len());
        for key in &used {
            for lang in LANGS {
                assert!(ui[lang].contains(key), "{lang}: unknown key {key}");
            }
        }
        // backup.js is loaded before app.js, which calls its init
        let html = ui_file("index.html");
        let at = |s: &str| html.find(&format!("<script src=\"{s}\"></script>")).unwrap_or_else(|| panic!("{s} not loaded"));
        assert!(at("backup.js") < at("app.js"));
    }

    /// The backup status (ui/backup.js `bkAge`, `bkStale`, `bkStatus`, `bkNewest`): the age in
    /// minutes, hours and days; green until a week, then amber; without a backup the text says
    /// whether Google Drive is not connected yet; a Drive backup newer than the remembered one
    /// wins. Runs under node; skipped where node is not installed.
    #[test]
    fn backup_status_by_age() {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("ui");
        let script = r#"
const { bkAge, bkStale, bkStatus, bkNewest, BK_STALE_SEC } = require(process.argv[1]);
const out = [];
out.push([5, 59, 60, 3599, 3600, 7200, 86399, 86400, 9 * 86400, -3].map((s) => bkAge(s).join("")).join(","));
const now = 1000000000;
const at = (ago, kind = "file") => ({ at: now - ago, kind });
out.push([bkStale(null, now), bkStale(at(BK_STALE_SEC), now), bkStale(at(BK_STALE_SEC + 1), now)].join(","));
const s = (n, d) => { const r = bkStatus(n, now, d); return `${r.level}:${r.key}:${r.age ? r.age.join("") : "-"}:${r.kind || "-"}`; };
out.push(s(at(7200, "drive"), null));
out.push(s(at(8 * 86400, "folder"), { available: true, connected: false }));
out.push(s(null, { available: true, connected: false }));
out.push(s(null, { available: true, connected: true }));
out.push(s(null, { available: false, connected: false }));
const iso = (t) => new Date(t * 1000).toISOString();
const n1 = bkNewest({ at: now - 100, kind: "folder" }, [{ name: "x.zip", createdTime: iso(now - 50) }, { name: "y.zip", createdTime: iso(now - 500) }]);
const n2 = bkNewest({ at: now - 10, kind: "file" }, [{ name: "x.zip", createdTime: iso(now - 50) }]);
const n3 = bkNewest(null, [{ name: "bad.zip" }]);
const n4 = bkNewest({ at: 0, kind: "file" }, []);
out.push(`${n1.kind}${now - n1.at},${n2.kind}${now - n2.at},${n3},${n4}`);
console.log(out.join("\n"));
"#;
        let Ok(res) = std::process::Command::new("node").arg("-e").arg(script).arg(dir.join("backup.js")).output() else {
            eprintln!("node not found: backup_status test skipped");
            return;
        };
        assert!(res.status.success(), "{}", String::from_utf8_lossy(&res.stderr));
        let got = String::from_utf8_lossy(&res.stdout).replace("\r\n", "\n");
        assert_eq!(
            got.trim(),
            "0now,0now,1minute,59minute,1hour,2hour,23hour,1day,9day,0now\n\
             true,false,true\n\
             ok:backup.chip_ok:2hour:drive\n\
             warn:backup.chip_old:8day:folder\n\
             warn:backup.chip_no_drive:-:-\n\
             warn:backup.chip_none:-:-\n\
             warn:backup.chip_none:-:-\n\
             drive50,file10,null,null"
        );
    }

    /// "☕ Unterstützen" in the sidebar and the line on the Backup page: their texts exist in all
    /// six languages and both open the fixed page through `open_support_link` (no URL in the UI).
    #[test]
    fn ui_support_link() {
        let ui = ui_keys();
        for key in ["support.button", "support.title", "support.line", "support.coffee"] {
            for lang in LANGS {
                assert!(ui[lang].contains(&key.to_string()), "{lang}: {key}");
            }
        }
        let html = ui_file("index.html");
        let side = &html[html.find("<aside class=\"sidebar\">").unwrap()..html.find("</aside>").unwrap()];
        assert!(side.contains("id=\"side-support\"") && side.contains("data-i18n=\"support.button\""));
        let page = &html[html.find("<div id=\"page-backup\"").unwrap()..html.find("<div id=\"page-system\"").unwrap()];
        assert!(page.contains("id=\"bk-support\"") && page.contains("data-i18n=\"support.line\""));
        let js = ui_file("backup.js");
        assert!(js.contains("invoke(\"open_support_link\")"));
        for f in ["index.html", "backup.js", "app.js", "nav.js"] {
            assert!(!ui_file(f).contains("buymeacoffee"), "{f}: the URL stays in the backend");
        }
    }

    /// The sidebar menu (ui/nav.js): one page container per menu id, every menu button opens a
    /// page that exists, the pages hold the cards they are meant to, and the menu's and pages'
    /// texts exist in all six languages.
    #[test]
    fn ui_menu_pages_exist() {
        const PAGES: [&str; 8] = ["start", "source", "mods", "settings", "controls", "backup", "system", "logs"];
        let html = ui_file("index.html");
        let nav = ui_file("nav.js");
        let ui = ui_keys();
        // the containers, in menu order
        let page_at = |id: &str| {
            let tag = format!(
                "data-page=\"{id}\">
      <header class=\"page-head\">"
            );
            assert_eq!(html.matches(&tag).count(), 1, "page container {id}");
            html.find(&format!("<div id=\"page-{id}\" class=\"page")).unwrap_or_else(|| panic!("page-{id}"))
        };
        let starts: Vec<usize> = PAGES.iter().map(|id| page_at(id)).collect();
        assert!(starts.windows(2).all(|w| w[0] < w[1]), "pages out of order");
        for id in PAGES {
            assert!(html.contains(&format!("<h1 id=\"page-{id}-title\" tabindex=\"-1\" data-i18n=\"page.{id}.title\">")), "title of {id}");
            assert!(html.contains(&format!("data-i18n=\"page.{id}.sub\"")), "subtitle of {id}");
        }
        // every menu button targets an existing page, and every page has one button
        let menu = &html[html.find("<nav id=\"side-nav\"").expect("menu")..html.find("</nav>").unwrap()];
        let targets: Vec<&str> = menu
            .match_indices("class=\"nav-item\" data-page=\"")
            .map(|(i, m)| {
                let rest = &menu[i + m.len()..];
                &rest[..rest.find('"').unwrap()]
            })
            .collect();
        assert_eq!(targets, PAGES, "menu buttons");
        for id in PAGES {
            assert!(menu.contains(&format!("data-i18n=\"nav.{id}\"")), "label of {id}");
            assert!(nav.contains(&format!("\"{id}\"")), "nav.js knows {id}");
        }
        // the cards are on their pages; the banner stays above all pages
        let page_of = |card: &str| {
            let at = html.find(card).unwrap_or_else(|| panic!("{card}"));
            PAGES.iter().zip(&starts).filter(|(_, s)| **s < at).map(|(id, _)| *id).next_back()
        };
        assert_eq!(page_of("<section id=\"banner\""), None);
        for (card, page) in [
            ("<section id=\"game-card\"", "start"),
            ("<section id=\"crash-panel\"", "start"),
            ("<section class=\"card hero\">", "start"),
            ("<button id=\"crash-link\"", "start"),
            ("<section id=\"source-card\"", "source"),
            ("<section id=\"mods-card\"", "mods"),
            ("<section id=\"controls-card\"", "controls"),
            ("<p id=\"controls-none\"", "controls"),
            ("<button id=\"rec-btn\"", "settings"),
            ("<div id=\"display-grid\"", "settings"),
            ("<input id=\"search\"", "settings"),
            ("<section id=\"syscheck\"", "system"),
            ("<div id=\"backup\"", "backup"),
            ("<section id=\"gdrive\"", "backup"),
            ("<section id=\"cache-bk\"", "backup"),
            ("<button id=\"bk-chip\"", "start"),
        ] {
            assert_eq!(page_of(card), Some(page), "{card}");
        }
        assert!(html.find("</main>").unwrap() < html.find("<div id=\"savebar\"").unwrap(), "save bar outside the pages");
        // a skip link before the menu leads to the content
        assert!(html.find("id=\"skip-link\"").unwrap() < html.find("<aside class=\"sidebar\">").unwrap(), "skip link first");
        // the header bar is gone: the language picker is in the sidebar
        assert!(!html.contains("class=\"top\""));
        let side = &html[html.find("<aside class=\"sidebar\">").unwrap()..html.find("</aside>").unwrap()];
        for id in ["lang-picker", "build", "launcher-version"] {
            assert!(side.contains(&format!("id=\"{id}\"")), "{id} in the sidebar");
        }
        // the texts, in every language
        let mut keys: Vec<String> = ["nav.label", "nav.needs_install", "nav.badge_update", "nav.skip"].map(String::from).to_vec();
        for id in PAGES {
            keys.extend([format!("nav.{id}"), format!("page.{id}.title"), format!("page.{id}.sub")]);
        }
        for key in &keys {
            for lang in LANGS {
                assert!(ui[lang].contains(key), "{lang}: {key}");
            }
        }
        // nav.js is loaded before app.js, whose init() starts the menu
        let at = |s: &str| html.find(&format!("<script src=\"{s}\"></script>")).unwrap_or_else(|| panic!("{s} not loaded"));
        assert!(at("source.js") < at("nav.js") && at("nav.js") < at("app.js"));
    }

    // ---- ui/larp-settings-i18n.js (generated by tools/import-larp-locales.py) ----

    const LARP_TEXTS_FILE: &str = "larp-settings-i18n.js";

    fn ui_file(name: &str) -> String {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("ui").join(name);
        // CRLF from a Windows checkout (core.autocrlf) must not change what the tests see.
        std::fs::read_to_string(path).unwrap().replace("\r\n", "\n")
    }

    /// The JSON value assigned to `window.<name>` in the generated file.
    /// The language of larp's own texts for a UI language: larp has no regional locale, so Swiss
    /// German reads the German ones (as `larpLang` in app.js does).
    fn larp_lang(lang: &str) -> &str {
        if lang == "de-CH" {
            "de"
        } else {
            lang
        }
    }

    #[test]
    fn swiss_german_reads_larps_german_texts() {
        assert_eq!(larp_lang("de-CH"), "de");
        assert_eq!(larp_lang("pt-BR"), "pt-BR");
        assert!(larp_value("LARP_SETTING_TEXT").get("de-CH").is_none(), "larp has de-CH now: drop larp_lang");
        assert!(ui_file("app.js").contains("const larpLang = "));
    }

    fn larp_value(name: &str) -> serde_json::Value {
        let text = ui_file(LARP_TEXTS_FILE);
        let start = format!("window.{name} = ");
        let at = text.find(&start).unwrap_or_else(|| panic!("{name} missing")) + start.len();
        serde_json::Deserializer::from_str(&text[at..]).into_iter::<serde_json::Value>().next().unwrap().unwrap()
    }

    /// Every key of larp v1.2.3's default settings.ini that larp translates (by its current or
    /// its renamed key) has a label and a line in all six languages; at most 5 keys lack a
    /// translation altogether.
    #[test]
    fn larp_setting_texts_cover_fixture() {
        let ini = include_str!("../tests/fixtures/settings-v1.2.3-default.ini");
        let parsed = crate::ini::parse(ini);
        let keys: Vec<&str> = parsed.iter().map(|s| s.key.as_str()).collect();
        assert!(keys.len() > 100, "only {} keys parsed", keys.len());
        let texts = larp_value("LARP_SETTING_TEXT");
        let renamed = larp_value("LARP_RENAMED_KEYS");
        let current = |k: &str| renamed.get(k).and_then(|v| v.as_str()).unwrap_or(k).to_string();
        let mut missing = Vec::new();
        for key in &keys {
            let k = current(key);
            if texts["en"].get(&k).is_none() {
                missing.push(key.to_string());
                continue;
            }
            for lang in LANGS {
                let e = &texts[larp_lang(lang)][&k];
                for part in ["label", "about"] {
                    let t = e[part].as_str().unwrap_or("");
                    assert!(!t.trim().is_empty(), "{lang}: {key} has no {part}");
                }
            }
        }
        assert!(missing.len() <= 5, "keys without larp translation: {missing:?}");
        // German is German
        assert_ne!(texts["de"]["reflex"]["about"], texts["en"]["reflex"]["about"]);
    }

    /// Every key of the default settings.ini has a label and a line in every UI language, from
    /// larp's table (by its current or renamed key) or from the launcher's supplement
    /// (ui/setting-texts-extra.js); larp's own text is never the one missing.
    #[test]
    fn every_setting_has_text_in_every_language() {
        let ini = include_str!("../tests/fixtures/settings-v1.2.3-default.ini");
        let parsed = crate::ini::parse(ini);
        let texts = larp_value("LARP_SETTING_TEXT");
        let renamed = larp_value("LARP_RENAMED_KEYS");
        let extra_src = ui_file("setting-texts-extra.js");
        let start = "window.LARP_EXTRA_TEXT = ";
        let at = extra_src.find(start).expect("LARP_EXTRA_TEXT") + start.len();
        let extra: serde_json::Value = serde_json::Deserializer::from_str(&extra_src[at..]).into_iter().next().unwrap().unwrap();
        let text = |v: &serde_json::Value, part: &str| v[part].as_str().unwrap_or("").trim().to_string();
        let mut seen = std::collections::BTreeSet::new();
        for s in &parsed {
            if !seen.insert(s.key.clone()) {
                continue;
            }
            let k = renamed.get(&s.key).and_then(|v| v.as_str()).unwrap_or(&s.key).to_string();
            for lang in LANGS {
                for part in ["label", "about"] {
                    let larp = text(&texts[larp_lang(lang)][&k], part);
                    let own = text(&extra[lang][&s.key], part);
                    assert!(!larp.is_empty() || !own.is_empty(), "{lang}: {} has no {part}", s.key);
                }
            }
        }
        // the supplement fills gaps only: no key of it is one larp already has
        for key in extra["en"].as_object().unwrap().keys() {
            let k = renamed.get(key).and_then(|v| v.as_str()).unwrap_or(key);
            assert!(texts["en"].get(k).is_none(), "{key} is in larp's table, drop it from the supplement");
        }
        // German supplement is German
        assert_ne!(extra["de"]["pipeline_cache_dir"]["about"], extra["en"]["pipeline_cache_dir"]["about"]);
    }

    #[test]
    fn larp_setting_texts_header_names_commit() {
        let text = ui_file(LARP_TEXTS_FILE);
        let head: String = text.lines().take(12).collect::<Vec<_>>().join("\n");
        assert!(head.contains("GENERATED by tools/import-larp-locales.py"), "{head}");
        let at = head.find("// larp commit: ").expect("commit line") + "// larp commit: ".len();
        let commit: String = head[at..].chars().take_while(|c| !c.is_whitespace()).collect();
        assert!(commit.len() >= 7 && commit.bytes().all(|b| b.is_ascii_hexdigit()), "commit {commit:?}");
        // no date: a rerun against the same larp gives the same file
        assert!(!head.contains("imported"), "{head}");
        // what larp does with its own options at default: present, game fields as null
        let d = larp_value("LARP_SETTING_DEFAULTS");
        assert_eq!(d["reflex"], "on");
        assert_eq!(d["upscaler_mode"], "performance");
        assert!(d["resolution"].is_null() && d["water_lighting_quality"].is_null());
    }

    /// The upscaler mode's render-size hint texts exist in every language and keep their
    /// placeholders.
    #[test]
    fn render_size_keys_exist() {
        let ui = ui_keys();
        for key in ["render.hint", "render.hint_off", "render.monitor", "render.no_fill", "render.no_fill_near"] {
            for lang in LANGS {
                assert!(ui[lang].iter().any(|k| k == key), "{lang}: {key}");
            }
        }
        let text = ui_file("i18n.js");
        let lines = |key: &str| -> Vec<&str> { text.lines().filter(|l| l.trim_start().starts_with(&format!("\"{key}\":"))).collect() };
        assert_eq!(lines("render.hint").len(), LANGS.len());
        assert!(lines("render.hint").iter().all(|l| l.contains("{size}") && l.contains("{out}")));
        assert!(lines("render.hint_off").iter().all(|l| l.contains("{size}")));
    }

    /// `renderSize` of ui/rendersize.js (each side to the nearest multiple of 16) gives larp's
    /// sizes. Runs the file under node; skipped where node is not installed.
    #[test]
    fn render_size_matches_larp() {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("ui");
        let script = r#"
const { UPSCALER_SCALE: S, OWN_UPSCALER_SCALE, renderSize, parseResolution } = require(process.argv[1]);
const out = [];
const sz = (w, h, m) => renderSize(w, h, S[m]).join("x");
out.push(sz(5120, 1440, "quality"), sz(5120, 1440, "balanced"), sz(5120, 1440, "performance"));
out.push(sz(5120, 1440, "ultra performance"), sz(5120, 1440, "native"), sz(3840, 2160, "quality"));
out.push(renderSize(5120, 1440, OWN_UPSCALER_SCALE).join("x"));
out.push(String(parseResolution("default")), String(parseResolution("5120x1440")), String(parseResolution("")));
console.log(out.join(" "));
"#;
        let Ok(res) = std::process::Command::new("node").arg("-e").arg(script).arg(dir.join("rendersize.js")).output() else {
            eprintln!("node not found: render_size test skipped");
            return;
        };
        assert!(res.status.success(), "{}", String::from_utf8_lossy(&res.stderr));
        assert_eq!(
            String::from_utf8_lossy(&res.stdout).trim(),
            "3408x960 2976x832 2560x720 1712x480 5120x1440 2560x1440 3408x960 null 5120,1440 null"
        );
    }

    /// `screenFit` of ui/rendersize.js: which screens get a note about black bars. Runs under node.
    #[test]
    fn screen_fit_notes_the_screens_without_a_size() {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("ui");
        let script = r#"
const { screenFit } = require(process.argv[1]);
const c = ["default", "5120x1440", "3440x1440", "3840x2160", "2560x1440", "1920x1080"];
const f = (w, h, picked = "default", choices = c) => {
  const r = screenFit(w, h, choices, picked);
  return r ? String(r.near) : "fits";
};
console.log([f(2560, 1440), f(1366, 768), f(3440, 1440), f(2560, 1080), f(3840, 1600), f(3840, 1600, "3440x1440"),
  f(3840, 1080), f(1920, 1200), f(1280, 1024), f(1280, 1024, "default", ["default"])].join(" "));
"#;
        let Ok(res) = std::process::Command::new("node").arg("-e").arg(script).arg(dir.join("rendersize.js")).output() else {
            eprintln!("node not found: screen_fit test skipped");
            return;
        };
        assert!(res.status.success(), "{}", String::from_utf8_lossy(&res.stderr));
        assert_eq!(String::from_utf8_lossy(&res.stdout).trim(), "fits fits fits 3440x1440 3440x1440 fits 5120x1440 null null fits");
    }

    /// `aspectLabel` of ui/rendersize.js names the ratio of a resolution. Runs under node.
    #[test]
    fn aspect_label_names_ratios() {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("ui");
        let script = r#"
const { aspectLabel } = require(process.argv[1]);
const sizes = [[1920,1080],[1280,720],[3840,2160],[2560,1080],[3440,1440],[3840,1600],[5120,1440],[3840,1080],[1920,1200],[1280,1024],[1024,768],[1366,768],[1360,768],[1500,1000],[2560,1081],[1000,425],[2350,999],[0,5]];
console.log(sizes.map(([w,h]) => aspectLabel(w,h)).join(" "));
"#;
        let Ok(res) = std::process::Command::new("node").arg("-e").arg(script).arg(dir.join("rendersize.js")).output() else {
            eprintln!("node not found: aspect_label test skipped");
            return;
        };
        assert!(res.status.success(), "{}", String::from_utf8_lossy(&res.stderr));
        assert_eq!(
            String::from_utf8_lossy(&res.stdout).trim(),
            "16:9 16:9 16:9 21:9 21:9 21:9 32:9 32:9 16:10 5:4 4:3 16:9 16:9 3:2 2.37:1 40:17 2.35:1"
        );
    }

    /// A long game value in the "Spiel" pill ("Game: 3840x2160 …") wraps inside the pill instead
    /// of being cut off with an ellipsis, and its tooltip says it whole.
    #[test]
    fn long_game_values_are_never_cut_off() {
        let css = ui_file("style.css");
        let rule = |sel: &str| -> String {
            let at = css.find(&format!("\n{sel} {{")).unwrap_or_else(|| panic!("{sel}"));
            css[at..at + css[at..].find('}').unwrap()].to_string()
        };
        let text = rule(".game-pill-text");
        assert!(!text.contains("ellipsis") && !text.contains("overflow: hidden") && text.contains("white-space: normal"), "{text}");
        let pill = rule(".game-pill");
        assert!(pill.contains("min-height: 22px") && !pill.contains("text-overflow"), "{pill}");
        let app = ui_file("app.js");
        let f = &app[app.find("function renderGameBadge(").unwrap()..];
        let f = &f[..f.find("\n}\n").unwrap()];
        assert!(f.contains("b.title = "), "the pill's tooltip names the whole value");
    }

    /// English choice words start with a capital, like most of the launcher's own choices
    /// ("Default", "Borderless", "Off", "Automatic"); larp's lower-case menu words get one in
    /// choiceText (the generated file stays as larp has it).
    #[test]
    fn english_choice_words_start_with_a_capital() {
        let text = ui_file("i18n.js");
        let en = &text[text.find("\n  en: {").unwrap()..text.find("\n  es: {").unwrap()];
        let value = |key: &str| -> String {
            let line = en.lines().find(|l| l.trim_start().starts_with(&format!("\"{key}\":"))).unwrap_or_else(|| panic!("{key}"));
            line.split_once(": \"").unwrap().1.to_string()
        };
        let keys = [
            "val.default",
            "val.off",
            "val.on",
            "val.auto",
            "val.borderless",
            "val.windowed",
            "val.centered",
            "val.screen_edges",
            "val.pad",
            "val.mnk",
            "val.keys",
            "ctl.center.on",
            "ctl.center.auto",
            "ctl.center.off",
            "input.auto",
            "src.line_auto",
            "backup.gdrive_keep_all",
        ];
        for key in keys {
            assert!(value(key).starts_with(|c: char| c.is_ascii_uppercase()), "{key}: {}", value(key));
        }
        let app = ui_file("app.js");
        let f = &app[app.find("function choiceText(").unwrap()..];
        let f = &f[..f.find("\n}\n").unwrap()];
        assert!(f.contains("currentLang === \"en\"") && f.contains("toUpperCase()"), "{f}");
    }

    /// The texts of the title's own values (the "Spiel" pill) exist in every language: the note
    /// follows the pill ("Spiel = Wert des Spiels, …"), the "Standard (Wert des Spiels)" note
    /// names the pill's word, the out-of-list texts take the value, and the old ◆ mark is gone.
    #[test]
    fn title_value_keys_exist() {
        let ui = ui_keys();
        let keys = [
            "field.title_value_help",
            "field.game_value_note",
            "field.game_mark",
            "field.game_mark_is",
            "val.game_unlisted",
            "val.game_above",
        ];
        for key in keys {
            for lang in LANGS {
                assert!(ui[lang].iter().any(|k| k == key), "{lang}: {key}");
            }
        }
        let text = ui_file("i18n.js");
        let lines = |key: &str| -> Vec<&str> { text.lines().filter(|l| l.trim_start().starts_with(&format!("\"{key}\":"))).collect() };
        let value = |line: &str| -> String {
            let v = line.split_once(": \"").expect("a string value").1.trim_end();
            v.trim_end_matches(',').trim_end_matches('"').to_string()
        };
        for key in keys.iter().chain(&["field.game_default_note"]) {
            assert_eq!(lines(key).len(), LANGS.len(), "{key}");
        }
        assert!(lines("field.game_value_note").iter().all(|l| value(l).starts_with("= ")));
        for (mark, note) in lines("field.game_mark").iter().zip(lines("field.game_default_note")) {
            assert!(value(note).contains(&value(mark)), "{note}");
        }
        for key in ["field.game_mark_is", "val.game_unlisted", "val.game_above"] {
            assert!(lines(key).iter().all(|l| l.contains("{value}")), "{key}");
        }
        assert!(lines("val.game_above").iter().all(|l| l.contains("{max}")));
        for file in ["i18n.js", "app.js", "titlevalue.js", "index.html", "style.css"] {
            assert!(!ui_file(file).contains('◆'), "{file}");
        }
        assert!(!ui_file("app.js").contains("GAME_MARK"));
        let html = ui_file("index.html");
        let tv = html.find("<script src=\"titlevalue.js\"></script>").expect("titlevalue.js loaded");
        assert!(tv < html.find("<script src=\"app.js\"></script>").unwrap());
    }

    /// ui/titlevalue.js: which choice a game field at default shows (the title's own value, marked
    /// by the "Spiel" pill), what the selection writes, when the value goes into the default
    /// choice's text instead and when that text can say "above ultra". Runs the file under node; skipped where node is not installed.
    #[test]
    fn title_value_logic() {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("ui");
        let script = r#"
const T = require(process.argv[1]);
const q = ["default", "low", "medium", "high", "ultra"];
const out = [];
const tc = T.titleChoice(q, "high");
out.push(tc, T.titleChoice(q, "HIGH"), T.titleChoice(q, "16"), T.titleChoice(q, null), T.titleChoice(q, "default"));
// no "default" choice: nothing stands for it
out.push(T.titleChoice(["low", "high"], "high"));
out.push(T.offeredChoices(q, tc).join("/"), T.offeredChoices(q, null).join("/"));
// at default the game's value is selected and gets the pill; picking it again keeps default
out.push(T.selectValue("default", tc), T.showsGameValue("default", q, "high"), T.pendingValue("high", tc));
// another choice is written as it is, and is not the game's value
out.push(T.pendingValue("ultra", tc), T.showsGameValue("ultra", q, "high"), T.selectValue("ultra", tc));
// without a title value everything is as before
out.push(T.selectValue("default", null), T.pendingValue("default", null), T.showsGameValue("default", q, null));
// the pill also marks a value that is no choice, and a free-text field's value; not "default"
out.push(T.showsGameValue("default", q, "4"), T.showsGameValue("default", [], "16"), T.showsGameValue("default", q, "Default"));
// a value that is no choice goes into the default text; a choice does not
out.push(T.titleInDefault(["default", "0", "1", "2"], "1"), T.titleInDefault(q, "16"), T.titleInDefault([], " 0.5 "), T.titleInDefault(q, null));
out.push(T.titleChoice(["default", "off", "quality", "ultra performance"], "ultra performance"));
// a whole number past larp's quality scale is "above ultra"; anything else is just not listed
out.push(T.aboveChoice(q, "4"), T.aboveChoice(q, "3"), T.aboveChoice(["default", "LOW", "Medium", "high", "Ultra"], "7"));
out.push(T.aboveChoice(["default", "off", "on"], "4"), T.aboveChoice(q, "4.5"), T.aboveChoice(q, null), T.aboveChoice(["low", "high"], "9"));
console.log(out.map(String).join("|"));
"#;
        let Ok(res) = std::process::Command::new("node").arg("-e").arg(script).arg(dir.join("titlevalue.js")).output() else {
            eprintln!("node not found: title_value test skipped");
            return;
        };
        assert!(res.status.success(), "{}", String::from_utf8_lossy(&res.stderr));
        assert_eq!(
            String::from_utf8_lossy(&res.stdout).trim(),
            concat!(
                "high|high|null|null|null|null|low/medium/high/ultra|default/low/medium/high/ultra|high|true|default|ultra|false|ultra|",
                "default|default|false|true|true|false|null|16|0.5|null|ultra performance|ultra|null|Ultra|null|null|null|null"
            )
        );
    }

    /// The reset, "all to default", "Standard (…)" and log-note keys exist in every language,
    /// and every default text of larp's own options that is a word has a translation in app.js.
    #[test]
    fn reset_and_default_keys_exist() {
        let ui = ui_keys();
        for key in [
            "field.reset",
            "field.game_default_help",
            "val.default_is",
            "val.default_game",
            "settings.reset_all",
            "settings.reset_all_title",
            "settings.reset_all_one",
            "settings.reset_all_many",
            "settings.reset_all_ok",
            "settings.reset_all_none",
            "def.dlss_or_fsr",
            "def.display_peak",
            "field.reset_named",
            "settings.reset_all_named",
            "field.game_default_note",
            "job.raw_note",
        ] {
            for lang in LANGS {
                assert!(ui[lang].iter().any(|k| k == key), "{lang}: {key}");
            }
        }
        let app = ui_file("app.js");
        let choices = larp_value("LARP_CHOICE_TEXT");
        let d = larp_value("LARP_SETTING_DEFAULTS");
        for (key, v) in d.as_object().unwrap() {
            let Some(v) = v.as_str() else { continue };
            // numbers and units ("0.0 EV", "100%") only get the decimal separator
            if !v.bytes().any(|b| b.is_ascii_lowercase()) {
                continue;
            }
            let quoted = format!("\"{v}\": \"");
            let bare = format!("  {v}: \"");
            let larp = LANGS.iter().all(|l| choices[larp_lang(l)].get(v).and_then(|t| t.as_str()).is_some_and(|t| !t.is_empty()));
            assert!(
                app.contains(&quoted) || app.contains(&bare) || larp,
                "default of {key} ({v}) has no text in app.js or larp's choice texts"
            );
        }
    }

    /// Every choice word of the v1.2.3 settings.ini that larp translates (`menu.choice.*`) has a
    /// text in all six languages, and the common quality words are among them, in German too.
    #[test]
    fn larp_choice_texts_cover_fixture_choices() {
        let ini = include_str!("../tests/fixtures/settings-v1.2.3-default.ini");
        let parsed = crate::ini::parse(ini);
        let choices = larp_value("LARP_CHOICE_TEXT");
        let words: BTreeSet<&str> = parsed.iter().flat_map(|s| s.choices.iter().map(String::as_str)).filter(|w| *w != "default").collect();
        let mut translated = 0;
        for w in &words {
            if choices["en"].get(*w).is_none() {
                continue; // a number, a size, a name: shown as it is
            }
            translated += 1;
            for lang in LANGS {
                let t = choices[larp_lang(lang)].get(*w).and_then(|v| v.as_str()).unwrap_or("");
                assert!(!t.trim().is_empty(), "{lang}: no text for choice {w:?}");
            }
        }
        for w in ["low", "medium", "high", "ultra", "performance", "ultra performance", "boost", "full"] {
            assert!(words.contains(w), "fixture lacks {w}");
            assert!(choices["de"].get(w).is_some(), "de: {w}");
        }
        assert!(translated >= 15, "only {translated} choice words translated");
        assert_ne!(choices["de"]["low"], choices["en"]["low"]);
    }

    /// The game-default sentence is said once (a note per section and the default choice's
    /// tooltip), not appended to every field's help line, so it is neither cut off nor searched.
    #[test]
    fn game_default_sentence_not_in_help_lines() {
        let app = ui_file("app.js");
        let start = app.find("function fieldText(id)").expect("fieldText");
        let body = &app[start..start + app[start..].find("\n}\n").unwrap()];
        assert!(!body.contains("game_default"), "fieldText appends the game sentence:\n{body}");
        assert!(app.contains("\"field.game_default_note\""), "section note");
        assert!(ui_file("index.html").contains("data-i18n=\"field.game_default_note\""), "display card note");
    }

    /// The start options sit under the Play button as switches, and the ones that are on show
    /// on the button: every key exists in all six languages, and app.js keeps them in sync.
    #[test]
    fn play_start_options_keys_exist() {
        let ui = ui_keys();
        let html = ui_file("index.html");
        for key in ["play.opts_label", "play.sub_no_mods", "play.sub_intro", "play.no_mods", "opt.intro"] {
            for lang in LANGS {
                assert!(ui[lang].contains(&key.to_string()), "{lang}: {key}");
            }
            assert!(html.contains(&format!("data-i18n=\"{key}\"")), "index.html: {key}");
        }
        let play = html.find("<button id=\"play\"").expect("play button");
        let opts = html.find("class=\"start-opts\"").expect("start options");
        assert!(play < opts && opts < html.find("id=\"run-status\"").unwrap(), "options right under Play");
        for id in ["intro", "no-mods"] {
            assert!(html.contains(&format!("<input id=\"{id}\" type=\"checkbox\" role=\"switch\">")), "{id} switch");
        }
        let app = ui_file("app.js");
        assert!(app.contains("setI18n($(\"play-label\")"), "the label span keeps the subtitle");
        assert!(app.matches("renderPlaySub()").count() >= 3, "subtitle follows the switches");
    }

    /// index.html loads larp's texts before app.js, which reads them.
    #[test]
    fn index_loads_larp_texts_before_app() {
        let html = ui_file("index.html");
        let larp = html.find(&format!("<script src=\"{LARP_TEXTS_FILE}\"></script>")).expect("larp texts loaded");
        let app = html.find("<script src=\"app.js\"></script>").expect("app.js loaded");
        assert!(larp < app);
    }

    /// The custom dropdown (cselect.js) loads after i18n.js and before app.js, which enhances
    /// the settings selects with it; the recommended mark is an orange sparkle there, so no
    /// option text carries the "✦" text mark any more.
    #[test]
    fn custom_select_loaded_and_no_text_sparkle() {
        let html = ui_file("index.html");
        let at = |s: &str| html.find(&format!("<script src=\"{s}\"></script>")).unwrap_or_else(|| panic!("{s} loaded"));
        assert!(at("i18n.js") < at("cselect.js") && at("cselect.js") < at("app.js"), "cselect.js between i18n.js and app.js");
        assert!(ui_file("app.js").matches("cselect(sel)").count() >= 2, "settings selects enhanced");
        assert!(ui_file("recommend.js").contains("o.dataset.rec = \"1\""), "recommended choice marked by data-rec");
        for file in ["recommend.js", "app.js", "index.html", "cselect.js", "controls.js"] {
            assert!(!ui_file(file).contains('✦'), "{file}: no ✦ text mark in option texts");
        }
        let ui = ui_keys();
        for lang in LANGS {
            for key in ["cselect.search", "cselect.no_match"] {
                assert!(ui[lang].contains(&key.to_string()), "{lang}: {key}");
            }
        }
    }

    /// All UI scripts share one global scope (plain <script> tags): a top-level name declared
    /// in two files makes the second file fail to load as a whole.
    #[test]
    fn ui_scripts_declare_each_global_once() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("ui");
        let mut seen: std::collections::BTreeMap<String, String> = Default::default();
        let mut files: Vec<_> = std::fs::read_dir(&root)
            .unwrap()
            .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
            .filter(|f| f.ends_with(".js"))
            .collect();
        files.sort();
        for file in files {
            let src = std::fs::read_to_string(root.join(&file)).unwrap();
            for line in src.lines() {
                let l = line.strip_prefix("async ").unwrap_or(line);
                let Some(rest) = ["const ", "let ", "var ", "function ", "class "].iter().find_map(|k| l.strip_prefix(k)) else { continue };
                let name: String = rest.chars().take_while(|c| c.is_alphanumeric() || *c == '_' || *c == '$').collect();
                if name.is_empty() {
                    continue;
                }
                if let Some(first) = seen.insert(name.clone(), file.clone()) {
                    panic!("global `{name}` declared in {first} and {file}");
                }
            }
        }
    }
}
