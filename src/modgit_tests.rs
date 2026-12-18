use super::*;

const ID: &str = "0123456789abcdef0123456789abcdef01234567";

#[test]
fn the_files_of_a_commit_are_its_release() {
    let line = |mode: &str, kind: &str, path: &str| format!("{mode} {kind} {ID}\t{path}\0");
    let tree = [
        line("100644", "blob", "README.md"),
        line("100644", "blob", "build/old/Cool.dll"),
        line("100755", "blob", "dist/cool.dll"),
        line("100644", "blob", "pack.zip"),
        line("120000", "blob", "link.dll"),
        line("160000", "commit", "sub.dll"),
        line("100644", "blob", "dist/..\\evil.dll"),
    ]
    .concat();
    let json = shape("2026-12-10 1234567\n", &tree).unwrap();
    let r = crate::custom_mods::newest("en", "git.example.org/a", &json).unwrap();
    assert_eq!(r.tag, "2026-12-10-1234567");
    assert_eq!(r.assets.iter().map(|a| a.name.as_str()).collect::<Vec<_>>(), ["pack.zip", "cool.dll"]);
    assert!(r.assets.iter().all(|a| is_blob(&a.url) && a.sha256.is_none()));
    assert!(r.sums.is_none());
    assert_eq!(shape("2026-12-10 1234567\n", &line("100644", "blob", "main.cpp")), None);
}

#[test]
fn of_several_versions_only_the_newest_is_offered() {
    let tree: String = ["Lab-v0.9.zip", "Lab-v0.10.zip", "Lab-v0.10.1.zip", "mod-x64.dll", "mod-x86.dll"]
        .iter()
        .map(|n| format!("100644 blob {ID}\t{n}\0"))
        .collect();
    let json = shape("2026-12-10 1234567\n", &tree).unwrap();
    let r = crate::custom_mods::newest("en", "a", &json).unwrap();
    assert_eq!(r.assets.iter().map(|a| a.name.as_str()).collect::<Vec<_>>(), ["Lab-v0.10.1.zip", "mod-x64.dll", "mod-x86.dll"]);
}

#[test]
fn any_other_commit_is_an_update() {
    use crate::custom_mods::is_newer;
    assert!(is_newer("2026-12-11-1234567", "2026-12-10-7654321"));
    assert!(is_newer("2026-12-10-1234567", "2026-12-10-abcdef0"));
    assert!(!is_newer("2026-12-10-1234567", "2026-12-10-1234567"));
}

#[test]
fn only_a_blob_id_is_taken() {
    assert!(is_blob(&format!("git-blob:{ID}")));
    for bad in ["git-blob:--help", "git-blob:", "https://example.org/a.dll", "git-blob:HEAD"] {
        assert!(!is_blob(bad), "{bad}");
    }
}

#[test]
fn a_private_host_is_never_asked() {
    for host in ["localhost", "127.0.0.1", "nas.local"] {
        let repo = Repo { host: host.into(), path: "a/b".into() };
        assert!(files("en", &repo).is_err(), "{host}");
    }
}

#[test]
fn git_may_only_use_https() {
    let s = settings("git.example.org", &["192.0.2.1".into()], Path::new("x"));
    let get = |k: &str| s.iter().find(|(n, _)| n == k).map(|(_, v)| v.as_str());
    assert_eq!(get("protocol.allow"), Some("never"));
    assert_eq!(get("protocol.https.allow"), Some("always"));
    assert_eq!(get("http.followRedirects"), Some("false"));
    assert_eq!(get("credential.helper"), Some(""));
    assert_eq!(get("http.curloptResolve"), Some("git.example.org:443:192.0.2.1"));
}

#[test]
fn texts_exist() {
    for key in ["err.mod_git_missing", "err.mod_git_read", "err.mod_git_no_files", "err.mod_git_bad_file"] {
        for lang in crate::i18n::LANGS {
            assert_ne!(tr(lang, key), key, "{lang}: {key}");
        }
    }
}

/// Real sites, also ones without an API. Network: run with `--ignored`.
#[test]
#[ignore]
fn live_repositories() {
    for key in [
        "git.kernel.org/pub/scm/utils/dash/dash",
        "git.zx2c4.com/cgit",
        "git.sr.ht/~sircmpwn/scdoc",
        "bitbucket.org/snakeyaml/snakeyaml",
        "codefloe.com/eswrg1243124srg/DriveLab",
    ] {
        let start = Instant::now();
        println!("{key}: {:?} / {:?} ({:?})", crate::modhost::detect("en", key), files("en", &Repo::from_key(key)), start.elapsed());
    }
    // a file out of a repository, into a temp folder
    let repo = Repo::from_key("codefloe.com/eswrg1243124srg/DriveLab");
    let r = crate::custom_mods::newest("en", "x", &files("en", &repo).unwrap()).unwrap();
    let dest = std::env::temp_dir().join(format!("larp-launcher-modgit-{}", std::process::id()));
    let got = fetch("en", &repo, &r.assets[0], &dest, &AtomicBool::new(false));
    println!("{} {:?}: {got:?}, {:?} bytes", r.tag, r.assets, fs::metadata(&dest).map(|m| m.len()));
    let names = zip::ZipArchive::new(File::open(&dest).unwrap()).map(|z| z.file_names().map(str::to_string).collect::<Vec<_>>());
    println!("{names:?}");
    let _ = fs::remove_file(&dest);
}
