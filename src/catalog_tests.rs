use super::*;

const JSON: &str = r#"{"mods":[
  {"name":"Zed  Menu\n","repoUrl":"https://github.com/someone/zed","id":"zed","category":"menus","status":"listed","summary":"A menu.\nWith lines.","bannerUrl":"http://i.imgur.com/a.png","iconUrl":"https://192.168.0.1/a.png","gallery":["https://i.imgur.com/b.png"]},
  {"name":"Cool Coop","repoUrl":"https://gitlab.com/group/coop","category":"multiplayer","status":"listed","summary":null},
  {"name":"Again","repoUrl":"https://github.com/Someone/ZED.git","category":"fun","status":"listed"},
  {"name":"New Kind","repoUrl":"https://codefloe.com/a/b","category":"surprise","status":"listed"},
  {"name":"Hidden","repoUrl":"https://github.com/a/hidden","category":"fun","status":"rejected"},
  {"name":"Local","repoUrl":"https://192.168.0.1/a/b","category":"fun","status":"listed"},
  {"name":"Script","repoUrl":"javascript:alert(1)","category":"fun","status":"listed"},
  {"name":"","repoUrl":"https://github.com/a/noname","category":"fun"},
  {"name":"Other Launcher","repoUrl":"https://github.com/a/launcher","category":"launchers","status":"listed"},
  {"broken":true},
  {"name":"VISE","repoUrl":"https://github.com/VISE_REPO","category":"hooks"}
]}"#;

fn entries() -> Vec<Entry> {
    parse(
        &JSON.replace("VISE_REPO", crate::bundle::VISE_REPO),
        &page_images(
            r#"{"mods":[{"id":"zed","gh":{"image":"https://raw.githubusercontent.com/someone/zed/main/x.png"}},{"id":"a","gh":null}]}"#,
        ),
    )
    .unwrap()
}

#[test]
fn only_usable_entries_are_listed_once() {
    let names: Vec<String> = entries().into_iter().map(|e| e.name).collect();
    assert_eq!(names, ["Zed Menu", "VISE", "Cool Coop", "New Kind"]);
}

#[test]
fn an_entry_says_what_can_be_done_with_it() {
    let all = entries();
    let get = |n: &str| all.iter().find(|e| e.name == n).unwrap();
    let zed = get("Zed Menu");
    assert_eq!(
        (zed.repo.as_str(), zed.url.as_str(), zed.summary.as_str()),
        ("someone/zed", "https://github.com/someone/zed", "A menu. With lines.")
    );
    assert!(zed.installable && !zed.curated);
    assert!(!get("Cool Coop").installable);
    assert_eq!(get("New Kind").category, "other");
    assert!(get("VISE").curated);
    // pictures only over https from known hosts, the best first
    assert_eq!(
        zed.images,
        [
            "https://raw.githubusercontent.com/someone/zed/main/x.png",
            "https://i.imgur.com/b.png",
            "https://opengraph.githubassets.com/1/someone/zed"
        ]
    );
    assert!(get("Cool Coop").images.is_empty());
}

#[test]
fn long_texts_are_cut() {
    assert_eq!(plain("abcdef", 4), "abc…");
    assert_eq!(plain("äöü", 3), "äöü");
}

#[test]
fn a_page_is_no_list() {
    assert!(parse("<html>", &BTreeMap::new()).is_err());
    assert!(parse("[]", &BTreeMap::new()).is_err());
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
    let l = parse(&download(LIST_URL).unwrap(), &page_images(&download(PAGES_URL).unwrap())).unwrap();
    println!("{} entries, {} installable", l.len(), l.iter().filter(|e| e.installable && !e.curated).count());
    println!("{} with a picture", l.iter().filter(|e| !e.images.is_empty()).count());
    assert!(!l.is_empty());
}
