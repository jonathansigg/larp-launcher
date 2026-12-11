use super::*;

const JSON: &str = r#"{"mods":[
  {"name":"Zed  Menu\n","repoUrl":"https://github.com/someone/zed","category":"menus","status":"listed","summary":"A menu.\nWith lines."},
  {"name":"Cool Launcher","repoUrl":"https://gitlab.com/group/launcher","category":"launchers","status":"listed","summary":null},
  {"name":"Again","repoUrl":"https://github.com/Someone/ZED.git","category":"fun","status":"listed"},
  {"name":"New Kind","repoUrl":"https://codefloe.com/a/b","category":"surprise","status":"listed"},
  {"name":"Hidden","repoUrl":"https://github.com/a/hidden","category":"fun","status":"rejected"},
  {"name":"Local","repoUrl":"https://192.168.0.1/a/b","category":"fun","status":"listed"},
  {"name":"Script","repoUrl":"javascript:alert(1)","category":"fun","status":"listed"},
  {"name":"","repoUrl":"https://github.com/a/noname","category":"fun"},
  {"broken":true},
  {"name":"VISE","repoUrl":"https://github.com/VISE_REPO","category":"hooks"}
]}"#;

fn entries() -> Vec<Entry> {
    parse(&JSON.replace("VISE_REPO", crate::bundle::VISE_REPO)).unwrap()
}

#[test]
fn only_usable_entries_are_listed_once() {
    let names: Vec<String> = entries().into_iter().map(|e| e.name).collect();
    assert_eq!(names, ["Zed Menu", "VISE", "Cool Launcher", "New Kind"]);
}

#[test]
fn an_entry_says_what_can_be_done_with_it() {
    let all = entries();
    let get = |n: &str| all.iter().find(|e| e.name == n).unwrap();
    let zed = get("Zed Menu");
    assert_eq!((zed.repo.as_str(), zed.url.as_str(), zed.summary.as_str()), ("someone/zed", "https://github.com/someone/zed", "A menu. With lines."));
    assert!(zed.installable && !zed.curated);
    assert!(!get("Cool Launcher").installable);
    assert_eq!(get("New Kind").category, "other");
    assert!(get("VISE").curated);
}

#[test]
fn long_texts_are_cut() {
    assert_eq!(plain("abcdef", 4), "abc…");
    assert_eq!(plain("äöü", 3), "äöü");
}

#[test]
fn a_page_is_no_list() {
    assert!(parse("<html>").is_err());
    assert!(parse("[]").is_err());
}

#[test]
fn texts_exist() {
    for lang in crate::i18n::LANGS {
        assert_ne!(crate::i18n::tr(lang, "err.catalog"), "err.catalog", "{lang}");
    }
}

/// The real directory. Network: run with `--ignored`.
#[test]
#[ignore]
fn live_catalog() {
    let l = parse(&download().unwrap()).unwrap();
    println!("{} entries, {} installable", l.len(), l.iter().filter(|e| e.installable && !e.curated).count());
    assert!(!l.is_empty());
}
