use super::*;
use crate::repo::public_ip;

const LAB: &str = include_str!("../tests/fixtures/releases-worldsmith-gitlab.json");

// ---------------------------------------------------------------- addresses

#[test]
fn addresses_become_keys() {
    for (input, want) in [
        ("https://github.com/someone/cool-mod.git/", "someone/cool-mod"),
        ("github.com/someone/cool-mod", "someone/cool-mod"),
        ("someone/cool-mod", "someone/cool-mod"),
        ("https://gitlab.com/group/project", "gitlab.com/group/project"),
        (" https://GitLab.com/Group/sub_1/sub.2/Project.git/ ", "gitlab.com/Group/sub_1/sub.2/Project"),
        ("https://gitlab.com/group/project/-/releases/v1.0", "gitlab.com/group/project"),
        ("gitlab.com/group/project", "gitlab.com/group/project"),
        ("https://codefloe.com/someone/cool-mod", "codefloe.com/someone/cool-mod"),
        ("git@gitlab.com:group/project.git", "gitlab.com/group/project"),
        ("ssh://git@github.com/someone/cool-mod.git", "someone/cool-mod"),
        ("https://git.example.org/mod.git", "git.example.org/mod"),
        ("git.example.org/mod", "git.example.org/mod"),
        ("https://git.example.org/~someone/mod", "git.example.org/~someone/mod"),
        ("https://git.example.org:443/someone/cool-mod.git", "git.example.org/someone/cool-mod"),
    ] {
        let key = parse_input("en", input).unwrap();
        assert_eq!(key, want, "{input}");
        // a key is itself a valid address (the UI sends it back)
        assert_eq!(parse_input("en", &key).unwrap(), key);
    }
}

#[test]
fn unsafe_and_odd_addresses_are_refused() {
    for bad in [
        // not a public name
        "https://localhost/a/b",
        "https://intranet/a/b",
        "https://nas.local/a/b",
        "https://git.internal/a/b",
        "https://git.home.arpa/a/b",
        "https://git.lan/a/b",
        "https://127.0.0.1/a/b",
        "https://192.168.0.1/a/b",
        "https://93.184.216.34/a/b",
        "https://0x7f.0.0.0x1/a/b",
        "https://2130706433/a/b",
        "https://[::1]/a/b",
        "https://git.example.org./a/b",
        "https://-git.example.org/a/b",
        // port, credentials
        "https://git.example.org:8443/a/b",
        "https://gitlab.com:80/a/b",
        "https://user:pw@gitlab.com/a/b",
        "https://gitlab.com@evil.com/a/b",
        // path
        "https://gitlab.com/a",
        "gitlab.com/a",
        "https://gitlab.com/a/../b",
        "https://gitlab.com/a/-b",
        "https://gitlab.com/a/b%2Fc",
        "https://gitlab.com/a/b?x=1",
        "https://gitlab.com/a/b#x",
        "https://gitlab.com/a b/c",
        "https://gitlab.com/-/project/1",
        "https://github.com/a/b/c",
        "a/b/c",
        "",
    ] {
        assert!(parse_input("en", bad).is_err(), "{bad}");
    }
    for scheme in ["http://gitlab.com/a/b", "ssh://x@gitlab.com/a/b", "file:///a/b"] {
        assert_eq!(parse_input("en", scheme).unwrap_err(), tr("en", "err.repo_scheme"), "{scheme}");
    }
    assert_eq!(parse_input("en", "https://localhost/a/b").unwrap_err(), tr("en", "err.mod_repo"));
}

#[test]
fn keys_name_the_host_and_the_page() {
    let lab = Repo::from_key("gitlab.com/Group/sub/Project");
    assert_eq!((lab.host.as_str(), lab.path.as_str(), lab.label()), ("gitlab.com", "Group/sub/Project", "GitLab"));
    assert_eq!((lab.key(), lab.url()), ("gitlab.com/Group/sub/Project".to_string(), "https://gitlab.com/Group/sub/Project".to_string()));
    // as launchers before wrote it: GitHub
    let hub = Repo::from_key("someone/cool-mod");
    assert_eq!((hub.host.as_str(), hub.key().as_str(), hub.label()), (GITHUB, "someone/cool-mod", "GitHub"));
    assert_eq!(hub.url(), "https://github.com/someone/cool-mod");
    // an unknown site shows its address
    assert_eq!(Repo::from_key("codefloe.com/a/b").label(), "codefloe.com");
    assert_eq!(
        api_url(&lab, Forge::GitLab).as_deref(),
        Some("https://gitlab.com/api/v4/projects/Group%2Fsub%2FProject/releases?per_page=50")
    );
    assert_eq!(
        api_url(&Repo::from_key("codefloe.com/a/b"), Forge::Gitea).as_deref(),
        Some("https://codefloe.com/api/v1/repos/a/b/releases?limit=50")
    );
}

#[test]
fn the_same_name_on_two_hosts_stays_apart() {
    let keys = ["a/b", "gitlab.com/a/b", "codeberg.org/a/b"];
    let ids: std::collections::BTreeSet<String> = keys.iter().map(|k| crate::custom_mods::custom_id(k)).collect();
    assert_eq!(ids.len(), keys.len());
    let install = std::path::Path::new("larp");
    let mut st = crate::paths::LauncherState::default();
    for k in keys {
        let rec = crate::custom_mods::CustomMod {
            repo: k.into(),
            asset: "x.dll".into(),
            tag: None,
            files: Vec::new(),
            kind: Default::default(),
            forge: None,
        };
        crate::custom_mods::set_custom(&mut st, install, k, Some(rec));
    }
    assert_eq!(crate::custom_mods::customs_of(&st, install).len(), keys.len());
    assert_eq!(crate::custom_mods::custom_of(&st, install, "GitLab.com/A/B").unwrap().repo, "gitlab.com/a/b");
    // nor do their cached lists, also with names that look alike
    let names: std::collections::BTreeSet<String> =
        ["gitlab.com/a/b--c", "gitlab.com/a--b/c", "gitlab.com/a/b/c", "gitlab.com/a/b_c", "codeberg.org/a/b_c"]
            .iter()
            .map(|k| cache_name(&Repo::from_key(k)))
            .collect();
    assert_eq!(names.len(), 5, "{names:?}");
    assert!(names.iter().all(|n| crate::common::safe_rel(n)));
}

#[test]
fn the_kind_of_site_is_kept_in_launcher_json() {
    let old: crate::custom_mods::CustomMod = serde_json::from_str(r#"{"repo":"a/b","asset":"x.dll"}"#).unwrap();
    assert_eq!(old.forge, None);
    assert!(!serde_json::to_string(&old).unwrap().contains("forge"), "a GitHub mod is written as before");
    let new = crate::custom_mods::CustomMod { repo: "codefloe.com/a/b".into(), forge: Some(Forge::Gitea), ..old };
    let text = serde_json::to_string(&new).unwrap();
    assert!(text.contains(r#""forge":"gitea""#));
    assert_eq!(serde_json::from_str::<crate::custom_mods::CustomMod>(&text).unwrap(), new);
}

#[test]
fn a_hand_edited_key_is_never_requested() {
    for key in
        ["gitlab.com/a", "gitlab.com/a/../b", "gitlab.com/a/b?x", "gitlab.com/", "127.0.0.1/a/b", "nas.local/a/b", "gitlab.com:22/a/b"]
    {
        assert_eq!(releases("en", key, Some(Forge::GitLab), false).unwrap_err(), tr("en", "err.mod_repo"), "{key}");
        assert_eq!(detect("en", key).unwrap_err(), tr("en", "err.mod_repo"), "{key}");
    }
}

// ---------------------------------------------------------------- safe connections

#[test]
fn only_public_addresses_are_connected_to() {
    for good in ["140.82.121.3", "172.65.251.78", "8.8.8.8", "2606:4700:90:0:f22e:fbec:5bed:a9b9", "2a01:4f8::1", "64:ff9b::8c52:7903"] {
        assert!(public_ip(good.parse().unwrap()), "{good}");
    }
    for bad in [
        "127.0.0.1",
        "10.0.0.1",
        "172.16.0.1",
        "172.31.255.255",
        "192.168.1.1",
        "169.254.169.254",
        "0.0.0.0",
        "100.64.0.1",
        "198.18.0.1",
        "192.0.0.8",
        "192.0.2.1",
        "224.0.0.1",
        "240.0.0.1",
        "255.255.255.255",
        "::1",
        "::",
        "fe80::1",
        "fc00::1",
        "fd12::1",
        "ff02::1",
        "::ffff:127.0.0.1",
        "::ffff:8.8.8.8",
        "::127.0.0.1",
        "2001:db8::1",
        "2001::1",
        "2002:7f00:1::",
        "64:ff9b::7f00:1",
        "64:ff9b::a9fe:a9fe",
    ] {
        assert!(!public_ip(bad.parse().unwrap()), "{bad}");
    }
    // the resolver every connection goes through (no request leaves the PC)
    assert!(resolve_public("localhost:443").is_err());
    assert!(resolve_public("127.0.0.1:443").is_err());
    assert!(resolve_public("[::1]:443").is_err());
    let e = ask("nas.example.org", "https://127.0.0.1/api/v1/version").err().unwrap();
    assert!(e.contains("not on the public internet"), "{e}");
    let e = ask("nas.example.org", "http://127.0.0.1/api/v1/version").err().unwrap();
    assert!(!e.is_empty());
}

#[test]
fn downloads_stay_on_the_projects_host() {
    assert_eq!(download_hosts("codefloe.com"), ["codefloe.com"]);
    assert!(download_hosts(GITHUB).contains(&"release-assets.githubusercontent.com"));
    // the file server of one mirror is its own rule, for files with a known sha256
    assert_eq!(download_hosts("git.gtahub.st"), ["git.gtahub.st"]);
    assert_eq!(storage_host("git.gtahub.st"), Some("lucia.st"));
    for h in [GITHUB, "gitlab.com", "git.larpcity.xyz", "lucia.st", "x.git.gtahub.st"] {
        assert_eq!(storage_host(h), None, "{h}");
    }
}

// ---------------------------------------------------------------- what a site runs

fn answer(status: u16, content_type: &str, body: &str) -> Result<Answer, String> {
    Ok(Answer { status, content_type: content_type.into(), body: body.into() })
}

#[test]
fn a_sites_software_is_found_by_its_api() {
    let json = "application/json";
    let repo = Repo::from_key("git.example.org/Some/Mod");
    let found = |repo: &Repo, site: &dyn Fn(&str) -> Result<Answer, String>| detect_with(repo, site);

    let tea = |u: &str| {
        if u == "https://git.example.org/api/v1/repos/Some/Mod" {
            answer(200, json, r#"{"full_name":"some/mod"}"#)
        } else {
            answer(404, json, "{}")
        }
    };
    assert_eq!(found(&repo, &tea), Ok(Found::Forge(Forge::Gitea)));
    let lab = |u: &str| {
        if u == "https://git.example.org/api/v4/projects/Some%2FMod" {
            answer(200, json, r#"{"path_with_namespace":"Some/Mod"}"#)
        } else {
            answer(404, json, "{}")
        }
    };
    assert_eq!(found(&repo, &lab), Ok(Found::Forge(Forge::GitLab)));
    // a path with a subgroup is never asked of Gitea
    let deep = Repo::from_key("git.example.org/g/s/p");
    let asked = std::cell::RefCell::new(Vec::new());
    let none = |u: &str| {
        asked.borrow_mut().push(u.to_string());
        answer(404, "text/html", "")
    };
    assert_eq!(found(&deep, &none), Ok(Found::Nothing));
    assert!(asked.borrow().iter().all(|u| u.starts_with("https://git.example.org/") && !u.contains("/api/v1/")));
    // a page that answers everything with 200 is neither; an API that names another project too
    assert_eq!(found(&repo, &|_| answer(200, "text/html", "<html>")), Ok(Found::Nothing));
    assert_eq!(found(&repo, &|_| answer(200, json, r#"{"full_name":"other/mod","path_with_namespace":"x/y"}"#)), Ok(Found::Nothing));
    // a redirect is no answer
    assert_eq!(found(&repo, &|_| answer(302, json, r#"{"full_name":"some/mod"}"#)), Ok(Found::Nothing));
    // a plain Git repository
    let git = |u: &str| {
        if u.ends_with("Mod.git/info/refs?service=git-upload-pack") {
            answer(200, "application/x-git-upload-pack-advertisement", "")
        } else {
            answer(404, "text/html", "")
        }
    };
    assert_eq!(found(&repo, &git), Ok(Found::GitOnly));
    // no answer at all is not "no repository"
    assert_eq!(found(&repo, &|_| Err("timed out".into())), Err("timed out".into()));
    // known by name: nothing is asked
    assert_eq!(detect("en", "gitlab.com/a/b"), Ok(Some(Forge::GitLab)));
    assert_eq!(detect("en", "codeberg.org/a/b"), Ok(Some(Forge::Gitea)));
    assert_eq!(detect("en", "a/b"), Ok(None));
}

// ---------------------------------------------------------------- release lists

#[test]
fn a_gitlab_release_list_is_read_like_githubs() {
    let json = github_shape(Forge::GitLab, "gitlab.com", LAB).unwrap();
    let own = crate::custom_mods::newest("en", "gitlab.com/g/p", &json).unwrap();
    assert_eq!((own.tag.as_str(), own.published.as_str()), ("v2026.12.10.3", "2026-12-10T13:05:45.548Z"));
    // the links that are mod files; not the scripts, not the source archives
    assert_eq!(own.assets.iter().map(|a| a.name.as_str()).collect::<Vec<_>>(), ["worldsmith.dll", "worldsmith-2026-12-10-fac95df.zip"]);
    let dll = &own.assets[0];
    assert_eq!(dll.url, "https://gitlab.com/-/project/90143174/uploads/499a302f956afab34970677d2caab6a8/worldsmith.dll");
    assert_eq!(dll.size, 0, "GitLab names no size");
    assert_eq!(dll.sha256.as_deref(), Some("dcd66d6e644023beee303610eb5ed4cc6d1c9e128e950b3e1ced7465ff53aa55"));
    // the notes give the zip's sum without its name: not guessed
    assert_eq!(own.assets[1].sha256, None);
}

#[test]
fn a_gitea_release_list_is_read_like_githubs() {
    let hash = "c".repeat(64);
    let asset = |name: &str, host: &str| {
        format!(
            r#"{{"id":1,"name":"{name}","size":7,"download_count":0,"type":"attachment","browser_download_url":"https://{host}/a/b/releases/download/v/{name}"}}"#
        )
    };
    let rel = |tag: &str, date: &str, draft: bool, pre: bool| {
        format!(
            r#"{{"id":1,"tag_name":"{tag}","body":"sha256 of cool.dll: {hash}","draft":{draft},"prerelease":{pre},"published_at":"{date}","assets":[{},{},{}]}}"#,
            asset("cool.dll", "codefloe.com"),
            asset("other.zip", "codefloe.com"),
            asset("away.dll", "evil.com")
        )
    };
    let json = format!(
        "[{},{},{}]",
        rel("v3", "2026-12-03T00:00:00Z", true, false),
        rel("v2", "2026-12-02T00:00:00Z", false, true),
        rel("v1", "2026-12-01T00:00:00+01:00", false, false)
    );
    let rs = crate::custom_mods::parse_releases(&github_shape(Forge::Gitea, "codefloe.com", &json).unwrap());
    assert_eq!(rs.iter().map(|r| r.tag.as_str()).collect::<Vec<_>>(), ["v1"]);
    let files: Vec<_> = rs[0].assets.iter().map(|a| (a.name.as_str(), a.size, a.sha256.as_deref())).collect();
    assert_eq!(files, [("cool.dll", 7, Some(hash.as_str())), ("other.zip", 7, None)]);
    // no releases
    let none = github_shape(Forge::Gitea, "codefloe.com", "[]").unwrap();
    assert_eq!(
        crate::custom_mods::newest("en", "codefloe.com/a/b", &none).unwrap_err(),
        trf("en", "err.mod_custom_no_release", &[("repo", "codefloe.com/a/b")])
    );
    assert!(github_shape(Forge::Gitea, "codefloe.com", r#"{"message":"not found"}"#).is_err());
}

#[test]
fn links_elsewhere_and_upcoming_releases_are_left_out() {
    let link = |name: &str, url: &str| format!(r#"{{"name":"{name}","url":"{url}"}}"#);
    let links = [
        link("evil.dll", "https://evil.com/evil.dll"),
        link("plain.dll", "http://gitlab.com/a/b/plain.dll"),
        link("at.dll", "https://gitlab.com@evil.com/at.dll"),
        link("sub.dll", "https://gitlab.com.evil.com/sub.dll"),
        link("The mod", "https://gitlab.com/api/v4/projects/1/packages/generic/m/1/mod.asi"),
        link("SHA256SUMS", "https://gitlab.com/-/project/1/uploads/x/SHA256SUMS"),
    ]
    .join(",");
    let rel = |tag: &str, up: bool| {
        format!(r#"{{"tag_name":"{tag}","released_at":"2026-01-01T00:00:00Z","upcoming_release":{up},"assets":{{"links":[{links}]}}}}"#)
    };
    let json = github_shape(Forge::GitLab, "gitlab.com", &format!("[{},{}]", rel("v2", true), rel("v1", false))).unwrap();
    let rs = crate::custom_mods::parse_releases(&json);
    assert_eq!(rs.iter().map(|r| r.tag.as_str()).collect::<Vec<_>>(), ["v1"]);
    assert_eq!(rs[0].assets.iter().map(|a| a.name.as_str()).collect::<Vec<_>>(), ["mod.asi"]);
    assert!(rs[0].sums.is_some());
    assert!(github_shape(Forge::GitLab, "gitlab.com", r#"[{"tag_name":"v1","description":null,"released_at":null}]"#).is_ok());
    assert!(github_shape(Forge::GitLab, "gitlab.com", r#"{"message":"404 Project Not Found"}"#).is_err());
}

#[test]
fn checksums_in_release_notes() {
    let (a, b) = ("a".repeat(64), "B".repeat(64));
    let get = |notes: &str, name: &str| notes_sums(notes).get(name).cloned();
    // after the name, in prose or a table
    assert_eq!(get(&format!("sha256 of `Cool.dll`:\r\n\r\n  `{a}`."), "cool.dll"), Some(a.clone()));
    assert_eq!(get(&format!("| cool.dll | {b} |"), "cool.dll"), Some(b.to_lowercase()));
    // a SHA256SUMS list: the sum leads
    let list = format!("{a}  one.dll\n{b} *two.zip\n- `{a}` three.asi");
    let sums = notes_sums(&list);
    assert_eq!((sums.get("one.dll"), sums.get("two.zip"), sums.get("three.asi")), (Some(&a), Some(&b.to_lowercase()), Some(&a)));
    // no name, a name too far away, or one already used: no sum
    assert!(notes_sums(&format!("the file is {a}")).is_empty());
    assert!(notes_sums(&format!("cool.dll {} {a}", "word ".repeat(60))).is_empty());
    assert_eq!(notes_sums(&format!("cool.dll {a} or {b}")).len(), 1);
    // two different sums for one file: neither
    assert!(notes_sums(&format!("cool.dll {a}\ncool.dll {b}")).is_empty());
    // not 64 hex digits; other scripts in the text
    assert!(notes_sums(&format!("cool.dll {}", "g".repeat(64))).is_empty());
    assert_eq!(get(&format!("Größe – «cool.dll» … {a} ✓"), "cool.dll"), Some(a));
}

#[test]
fn texts_used_here_exist() {
    for key in ["err.mod_repo", "err.mod_not_git", "msg.mod_sum_from_notes"] {
        for lang in crate::i18n::LANGS {
            assert_ne!(tr(lang, key), key, "{lang}: {key}");
        }
    }
}

// ---------------------------------------------------------------- live

/// The real sites: what they run, their release lists, and the download path with a text file
/// into a temp folder. Network: run with `--ignored`.
#[test]
#[ignore]
fn live_sites() {
    for (key, want) in [("gitlab.gnome.org/GNOME/gimp", Forge::GitLab), ("code.forgejo.org/forgejo/runner", Forge::Gitea)] {
        assert_eq!(detect("en", key), Ok(Some(want)), "{key}");
        println!("{key}: {:?}", crate::custom_mods::newest("en", key, &releases("en", key, Some(want), true).unwrap()));
    }
    println!("{:?}", detect("en", "git.kernel.org/pub/scm/git/git"));
    println!("{:?}", detect("en", "example.com/a/b"));
    let m = crate::mods::find("worldsmith").unwrap();
    let rs = crate::mods::parse_releases(m, &releases("en", m.repo, None, true).unwrap());
    println!("{:?}", rs.first().expect("a release"));
    let d = std::env::temp_dir().join(format!("larp-launcher-modhost-{}", std::process::id()));
    let readme =
        crate::releases::Asset { name: "README.md".into(), url: format!("{}/-/raw/main/README.md", m.url()), size: 0, sha256: None };
    let dest = d.join("README.md");
    let got = crate::install::download_from("gitlab.com", "en", &readme, &dest, &|_, _| {}, &std::sync::atomic::AtomicBool::new(false));
    println!("download: {got:?}");
    let _ = std::fs::remove_dir_all(&d);
}

// ---------------------------------------------------------------- larp sources

const LARP: &str = r#"[
 {"tag_name":"v1.3.0","name":"LarpCity v1.3.0","body":"Shader cache impact: NONE\n### Checksums (SHA-256)\n```\nHASH  larp-v1.3.0-windows-FULL.zip\n```","prerelease":false,"draft":false,"published_at":"2026-12-07T10:00:00Z",
  "assets":[{"name":"SHA256SUMS.txt","size":1,"browser_download_url":"https://git.larpcity.xyz/x/SHA256SUMS.txt"},
            {"name":"larp-v1.3.0-windows-FULL.zip","size":9,"browser_download_url":"https://git.larpcity.xyz/larpcity/larp/releases/download/v1.3.0/larp-v1.3.0-windows-FULL.zip"}]}]"#;

fn larp_repo(host: &str) -> Repo {
    Repo { host: host.into(), path: "larpcity/larp".into() }
}

fn json_answer(body: &str) -> Answer {
    Answer { status: 200, content_type: "application/json".into(), body: body.into() }
}

#[test]
fn larps_own_server_gives_its_releases() {
    let json = source_list("en", &larp_repo("git.larpcity.xyz"), &|url| {
        // known by name: no request to find out what it runs
        assert_eq!(url, "https://git.larpcity.xyz/api/v1/repos/larpcity/larp/releases?limit=50");
        Ok(json_answer(&LARP.replace("HASH", &"A".repeat(64))))
    })
    .unwrap();
    let rs = crate::releases::parse_releases(&json);
    let (r, full) = (&rs[0], rs[0].full.as_ref().unwrap());
    assert_eq!((r.tag.as_str(), r.name.as_str()), ("v1.3.0", "LarpCity v1.3.0"));
    assert_eq!(r.cache_impact, Some(crate::releases::CacheImpact::None));
    assert_eq!((full.size, full.sha256.clone()), (9, Some("a".repeat(64))));
}

#[test]
fn a_source_on_an_unknown_site() {
    let repo = larp_repo("git.example.org");
    let gitea = |url: &str| {
        Ok(match url {
            "https://git.example.org/api/v1/repos/larpcity/larp" => json_answer(r#"{"full_name":"larpcity/larp"}"#),
            "https://git.example.org/api/v1/repos/larpcity/larp/releases?limit=50" => {
                json_answer(&LARP.replace("git.larpcity.xyz", "git.example.org"))
            }
            other => panic!("{other}"),
        })
    };
    assert_eq!(crate::releases::parse_releases(&source_list("en", &repo, &gitea).unwrap()).len(), 1);
    // a Git repository without releases
    let git = |url: &str| {
        let hit = url.contains("/info/refs");
        Ok(Answer {
            status: if hit { 200 } else { 404 },
            content_type: if hit { "application/x-git-upload-pack-advertisement".into() } else { String::new() },
            body: String::new(),
        })
    };
    assert_eq!(source_list("en", &repo, &git).unwrap(), "[]");
    // nothing there, no answer
    let none = |_: &str| Ok(Answer { status: 404, content_type: String::new(), body: String::new() });
    assert!(source_list("en", &repo, &none).is_err());
    assert_eq!(source_list("en", &repo, &|_| Err("offline".into())).unwrap_err(), "offline");
}

#[test]
fn a_fork_without_releases_shows_larps() {
    use crate::source::{DEFAULT_REPO, OLD_REPO};
    let fork = "https://github.com/x/larp";
    let seen = std::cell::RefCell::new(Vec::new());
    let get = |url: &str| {
        seen.borrow_mut().push(url.to_string());
        Ok(if url == DEFAULT_REPO { "[1]" } else { "[\n\n]\n" }.to_string())
    };
    assert_eq!(with_fallback(fork, &get), Ok(("[1]".into(), true)));
    // larp's old address is asked for at the new one
    assert_eq!(with_fallback(OLD_REPO, &get), Ok(("[1]".into(), false)));
    assert_eq!(*seen.borrow(), [fork, DEFAULT_REPO, DEFAULT_REPO]);
    // its own list never falls back, and an error stays one
    assert_eq!(with_fallback(DEFAULT_REPO, &|_| Ok("[]".into())), Ok(("[]".into(), false)));
    assert_eq!(with_fallback(fork, &|_| Err("HTTP 404".into())), Err("HTTP 404".into()));
}

/// larp's real list, by both addresses:
/// `cargo test -- --ignored larps_releases_for_real`
#[test]
#[ignore = "network"]
fn larps_releases_for_real() {
    for url in crate::source::OFFICIAL_REPOS {
        let (json, fallback) = source_releases("en", url, true).unwrap();
        println!("{url} (fallback: {fallback})");
        let rs = crate::releases::parse_releases(&json);
        for line in [crate::source::Line::Nvidia, crate::source::Line::Amd, crate::source::Line::Linux] {
            let v = crate::releases::visible(&rs, line, false);
            let first = v.first().unwrap();
            println!("  {line:?}: {} {} of {}", first.tag, first.full.as_ref().unwrap().name, v.len());
        }
    }
}
