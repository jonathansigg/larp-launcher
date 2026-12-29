//! Tests of larp-more-better built from a branch: real git against repositories in a temp folder,
//! never cargo and never the network.

use super::*;
use crate::source::SystemGit;

fn tmp(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("larp-launcher-lmb-build-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&d);
    fs::create_dir_all(&d).unwrap();
    d
}

fn put(p: &Path, text: &str) {
    fs::create_dir_all(p.parent().unwrap()).unwrap();
    fs::write(p, text).unwrap();
}

/// git with an identity that also takes submodules from this disk.
struct DiskGit;

impl Git for DiskGit {
    fn run(&self, dir: &Path, args: &[&str]) -> Result<String, String> {
        let config = ["protocol.file.allow=always", "user.name=test", "user.email=test@localhost", "commit.gpgsign=false"];
        let mut all: Vec<&str> = config.iter().flat_map(|c| ["-c", c]).collect();
        all.extend(["-c", "init.defaultBranch=main", "-c", "core.autocrlf=false"]);
        all.extend(args);
        SystemGit.run(dir, &all)
    }
}

fn sh(dir: &Path, args: &[&str]) -> String {
    DiskGit.run(dir, args).unwrap_or_else(|e| panic!("git {args:?}: {e}"))
}

fn commit(dir: &Path, name: &str, text: &str) -> String {
    put(&dir.join(name), text);
    sh(dir, &["add", "."]);
    sh(dir, &["commit", "-qm", text]);
    sh(dir, &["rev-parse", "HEAD"])
}

#[test]
fn the_source_follows_what_was_typed() {
    let start = default_source();
    assert_eq!((start.repo.as_str(), start.branch.as_str(), start.mode), (REPO, "main", Mode::Release));
    let branch = change("en", start, Some(Mode::Branch), None, Some(" dev ")).unwrap();
    assert_eq!((branch.branch.as_str(), branch.mode), ("dev", Mode::Branch));
    // the same address keeps the branch, another one starts anew
    let same = change("en", branch.clone(), None, Some("larp-more-better/larp-more-better"), None).unwrap();
    assert_eq!(same, branch);
    let fork = change("en", branch.clone(), None, Some("someone/larp-more-better"), None).unwrap();
    assert_eq!((fork.repo.as_str(), fork.branch.as_str()), ("https://github.com/someone/larp-more-better", "main"));
    let page = change("en", fork, None, Some("https://github.com/someone/x/tree/feat/y"), None).unwrap();
    assert_eq!((page.repo.as_str(), page.branch.as_str()), ("https://github.com/someone/x", "feat/y"));
    assert_eq!(change("en", page.clone(), None, Some(""), None).unwrap().repo, REPO);
    assert!(change("en", page.clone(), None, None, Some("--upload-pack=x")).is_err());
    assert!(change("en", page, None, Some("file:///etc"), None).is_err());
}

#[test]
fn a_build_is_offered_the_next_release_only() {
    let v = version("0.9.1", "8e9044a");
    assert_eq!(v, "0.9.1+git.8e9044a");
    assert!(!crate::lmb::newer("0.9.1", &v));
    assert!(crate::lmb::newer("0.9.2", &v));
}

#[test]
fn the_submodule_follows_the_branch_also_after_a_stopped_run() {
    let t = tmp("submodule");
    let (lib, up, clone) = (t.join("lib"), t.join("up"), t.join("clone"));
    for d in [&lib, &up] {
        fs::create_dir_all(d).unwrap();
        sh(d, &["init", "-q"]);
    }
    let old = commit(&lib, "lib.c", "old");
    sh(&up, &["submodule", "--quiet", "add", "--", &lib.to_string_lossy(), LIBDEFLATE]);
    commit(&up, "a.txt", "one");
    let plan =
        BuildPlan { dir: clone.clone(), managed: true, repo: up.to_string_lossy().into_owned(), branch: "main".into(), extras: Vec::new() };
    let never = AtomicBool::new(false);
    crate::build::hooks::LOCAL_REPOS.with(|c| c.set(true));
    let get = || prepare("en", &DiskGit, &plan, None, &|_| {}, &never);
    let in_clone = || fs::read_to_string(clone.join(LIBDEFLATE).join("lib.c")).unwrap();
    get().unwrap();
    assert_eq!(in_clone(), "old");

    commit(&lib, "lib.c", "new");
    sh(&up.join(LIBDEFLATE), &["pull", "-q"]);
    let tip = commit(&up, "a.txt", "two");
    assert_eq!(get().unwrap().commit, Some(tip));
    assert_eq!(in_clone(), "new");
    // stopped before the submodule followed
    sh(&clone.join(LIBDEFLATE), &["checkout", "-q", &old]);
    get().unwrap();
    assert_eq!(in_clone(), "new");

    // what belongs to larp_hal.dll, against the release's tag
    sh(&up, &["tag", "v1"]);
    let changed = || hal_changed(&DiskGit, &clone, &plan.repo, "v1", &never);
    assert_eq!(changed(), Some(false));
    commit(&up, "tools/larp-hal/src/lib.rs", "x");
    get().unwrap();
    assert_eq!(changed(), Some(true));
    assert_eq!(hal_changed(&DiskGit, &clone, &plan.repo, "v2", &never), None);

    never.store(true, Ordering::SeqCst);
    assert_eq!(get().unwrap_err(), tr("en", "err.build_cancelled"));
    let _ = fs::remove_dir_all(&t);
}

#[test]
fn cargo_gets_the_releases_flags_and_none_of_the_users() {
    let clone = Path::new("clone");
    let cmd = command(&PARTS[0], clone, |_| vec!["-C".into(), "link-arg=a b".into()]);
    let args: Vec<_> = cmd.get_args().map(|a| a.to_string_lossy().into_owned()).collect();
    assert_eq!(args[..8].join(" "), format!("build --release --locked --target {TARGET} -p larp --lib"));
    let env = |name: &str| cmd.get_envs().find(|(k, _)| *k == name).map(|(_, v)| v.map(|v| v.to_string_lossy().into_owned()));
    assert_eq!(env("CARGO_ENCODED_RUSTFLAGS"), Some(Some("-C\x1ftarget-cpu=x86-64-v3\x1f-C\x1flink-arg=a b".into())));
    // no two parts share a target folder
    let targets: std::collections::BTreeSet<_> = PARTS.iter().map(|p| p.target(clone)).collect();
    assert_eq!(targets.len(), PARTS.len());
}

/// A release zip with every file a build replaces, plus `more`.
fn release(dir: &Path, more: &[&str]) -> PathBuf {
    let path = dir.join("release.zip");
    let mut z = zip::ZipWriter::new(fs::File::create(&path).unwrap());
    let options = zip::write::SimpleFileOptions::default();
    let names: Vec<&str> = PARTS.iter().map(|p| p.to).chain(more.iter().copied()).collect();
    let files: serde_json::Map<String, Value> = names.iter().map(|n| (n.to_string(), json!({ "sha256": "old", "size": 7 }))).collect();
    let manifest = json!({ "package_format": "moonshot-v1", "version": "0.9.1", "shader_cache_epoch": "e1", "files": files }).to_string();
    for (name, text) in names.iter().map(|n| (*n, "release")).chain([(MANIFEST, manifest.as_str())]) {
        z.start_file(format!("LarpMoreBetter-0.9.1/{name}"), options).unwrap();
        io::Write::write_all(&mut z, text.as_bytes()).unwrap();
    }
    z.finish().unwrap();
    path
}

#[test]
fn a_build_replaces_only_its_own_files_and_a_release_replaces_it() {
    let t = tmp("package");
    let (clone, dir) = (t.join("clone"), t.join("install"));
    let base = release(&t, &["sdk.dll", "tools/larp_hal.dll", "tools/larp_runtime_znver5.dll"]);
    fs::create_dir_all(&dir).unwrap();
    crate::lmb::install_zip("en", &dir, &base).unwrap();
    put(&dir.join("data/T/saves/1"), "save");
    put(&dir.join("lmb.toml"), "mine");
    let read = |rel: &str| fs::read_to_string(dir.join(rel)).unwrap_or_default();
    assert_eq!(installed(&dir), None);

    let local = LocalBuild {
        short: "abc1234".into(),
        commit: Some("abc1234f".into()),
        repo: Some(REPO.into()),
        branch: Some("dev".into()),
        ..LocalBuild::default()
    };
    // a part that cargo did not make
    assert!(package("en", &base, &clone, &local).unwrap_err().contains("larp_runtime.dll"));
    for p in &PARTS {
        put(&p.output(&clone), "built");
    }
    let zip = package("en", &base, &clone, &local).unwrap();
    assert_eq!(crate::lmb::install_zip("en", &dir, &zip).unwrap(), "0.9.1+git.abc1234");
    for p in &PARTS {
        assert_eq!(read(p.to), "built", "{}", p.to);
    }
    assert_eq!((read("sdk.dll").as_str(), read("tools/larp_hal.dll").as_str()), ("release", "release"));
    assert!(!dir.join("tools/larp_runtime_znver5.dll").exists());
    assert_eq!((read("data/T/saves/1").as_str(), read("lmb.toml").as_str()), ("save", "mine"));
    let built = installed(&dir).unwrap();
    assert_eq!((built.branch.as_str(), built.commit.as_str()), ("dev", "abc1234f"));
    let manifest: Value = serde_json::from_str(&read(MANIFEST)).unwrap();
    assert_eq!(manifest["shader_cache_epoch"], "e1");
    let entry = &manifest["files"]["tools/larp_runtime.dll"];
    assert_eq!((entry["sha256"].as_str().unwrap(), entry["size"].as_u64()), (crate::mods::sha256_hex(b"built").as_str(), Some(5)));

    // back to the release
    crate::lmb::install_zip("en", &dir, &base).unwrap();
    assert_eq!((read("tools/larp_runtime.dll").as_str(), read("lmb.toml").as_str()), ("release", "mine"));
    assert!(dir.join("tools/larp_runtime_znver5.dll").is_file());
    assert_eq!(installed(&dir), None);
    let _ = fs::remove_dir_all(&t);
}

#[test]
fn a_release_laid_out_in_another_way_is_refused() {
    let t = tmp("layout");
    let clone = t.join("clone");
    for p in &PARTS {
        put(&p.output(&clone), "built");
    }
    let base = t.join("other.zip");
    let mut z = zip::ZipWriter::new(fs::File::create(&base).unwrap());
    z.start_file(MANIFEST, zip::write::SimpleFileOptions::default()).unwrap();
    io::Write::write_all(&mut z, br#"{"package_format":"moonshot-v1","version":"2","files":{"larp-launcher.exe":{}}}"#).unwrap();
    z.finish().unwrap();
    assert_eq!(package("en", &base, &clone, &LocalBuild::default()).unwrap_err(), tr("en", "err.zip_layout"));
    let _ = fs::remove_dir_all(&t);
}

/// The real build, long and with network: `LMB_SOURCE` is a clone of larp-more-better with its
/// submodule, in which `target` is made. What is built is only looked at, never started.
#[test]
#[ignore]
fn build_for_real() {
    let clone = PathBuf::from(std::env::var("LMB_SOURCE").expect("LMB_SOURCE"));
    compile("en", &clone, &|l| println!("{l}"), &AtomicBool::new(false)).unwrap();
    for p in &PARTS {
        let exe = fs::read(p.output(&clone)).unwrap();
        assert!(exe.starts_with(b"MZ"), "{}", p.file);
        // no DLL that is not on every PC
        for dll in [&b"libstdc++"[..], b"libgcc_s", b"libwinpthread"] {
            let named = exe.windows(dll.len() + 6).any(|w| w.starts_with(dll) && w[dll.len()..].starts_with(b"-") && w.ends_with(b".dll"));
            assert!(!named, "{} needs {}", p.file, String::from_utf8_lossy(dll));
        }
    }
}
