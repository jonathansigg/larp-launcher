// Tests of build.rs. They use real git in temp folders against a bare repo on disk; they never
// run cargo and never use the network. Included from build.rs as `mod tests`.
use super::*;
use crate::source::SystemGit;
use std::cell::RefCell;
use std::collections::BTreeMap;

fn tmp(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("larp-launcher-build-{}-{}", name, std::process::id()));
    let _ = fs::remove_dir_all(&d);
    fs::create_dir_all(&d).unwrap();
    d
}

/// git for the test setup, with an identity, failing the test on an error.
fn sh(dir: &Path, args: &[&str]) -> String {
    let mut all = vec![
        "-c", "user.name=test", "-c", "user.email=test@localhost",
        "-c", "commit.gpgsign=false", "-c", "init.defaultBranch=main", "-c", "core.autocrlf=false",
    ];
    all.extend_from_slice(args);
    SystemGit.run(dir, &all).unwrap_or_else(|e| panic!("git {args:?}: {e}"))
}

fn write(dir: &Path, rel: &str, text: &str) {
    let p = join_rel(dir, rel);
    fs::create_dir_all(p.parent().unwrap()).unwrap();
    fs::write(p, text).unwrap();
}

/// A bare remote with `main`, `fix` (adds fix.txt, forked before main's last commit), `bad` (conflicts with main on a.txt) and
/// `old` (an ancestor of main). Returns (root, remote path).
fn remote(name: &str) -> (PathBuf, PathBuf) {
    let root = tmp(name);
    let remote = root.join("remote.git");
    let seed = root.join("seed");
    sh(&root, &["init", "-q", "--bare", &remote.to_string_lossy()]);
    sh(&root, &["init", "-q", &seed.to_string_lossy()]);
    write(&seed, "a.txt", "one\n");
    write(&seed, "Cargo.toml", "[workspace]\n");
    sh(&seed, &["add", "."]);
    sh(&seed, &["commit", "-qm", "one"]);
    sh(&seed, &["branch", "old"]);
    sh(&seed, &["checkout", "-qb", "bad"]);
    write(&seed, "a.txt", "bad\n");
    sh(&seed, &["commit", "-qam", "bad"]);
    sh(&seed, &["checkout", "-q", "main"]);
    write(&seed, "a.txt", "two\n");
    sh(&seed, &["commit", "-qam", "two"]);
    sh(&seed, &["checkout", "-qb", "fix"]);
    write(&seed, "fix.txt", "fix\n");
    sh(&seed, &["add", "."]);
    sh(&seed, &["commit", "-qm", "the fix"]);
    sh(&seed, &["checkout", "-q", "main"]);
    // main moves on, so fix needs a real merge
    write(&seed, "b.txt", "three\n");
    sh(&seed, &["add", "."]);
    sh(&seed, &["commit", "-qm", "three"]);
    sh(&seed, &["push", "-q", &remote.to_string_lossy(), "main", "fix", "bad", "old"]);
    (root, remote)
}

/// A clone of the remote on `main` (origin = the remote), with an extra local branch `keep`.
fn work(root: &Path, remote: &Path) -> PathBuf {
    let w = root.join("work");
    sh(root, &["clone", "-q", &remote.to_string_lossy(), &w.to_string_lossy()]);
    sh(&w, &["branch", "keep", "HEAD~1"]);
    w
}

fn tip(remote: &Path, branch: &str) -> String {
    sh(remote, &["rev-parse", branch])
}

fn plan_for(dir: &Path, remote: &Path, extras: &[&str]) -> BuildPlan {
    let repo = remote.to_string_lossy().into_owned();
    BuildPlan {
        dir: dir.to_path_buf(),
        managed: false,
        repo: repo.clone(),
        branch: "main".into(),
        extras: extras.iter().map(|b| Extra { repo: repo.clone(), branch: b.to_string() }).collect(),
    }
}

fn local_repos() {
    hooks::LOCAL_REPOS.with(|c| c.set(true));
}

/// Real git that records every command.
struct Recording {
    calls: RefCell<Vec<String>>,
}

impl Recording {
    fn new() -> Recording {
        Recording { calls: RefCell::new(Vec::new()) }
    }
}

impl Git for Recording {
    fn run(&self, dir: &Path, args: &[&str]) -> Result<String, String> {
        self.calls.borrow_mut().push(args.join(" "));
        SystemGit.run(dir, args)
    }
}


fn refs(dir: &Path) -> String {
    sh(dir, &["for-each-ref", "--format=%(refname) %(objectname)"])
}

#[test]
fn parse_ls_remote_heads_only() {
    let a = "a".repeat(40);
    let b = "b".repeat(40);
    let out = format!(
        "{a}\tHEAD\n{a}\trefs/heads/main\n{b}\trefs/heads/fix/ultrawide-cinematic-bars\n{b}\trefs/tags/v1.2.3\n{b}\trefs/tags/v1.2.3^{{}}\n{a}\trefs/pull/1/head\nnot a line\n"
    );
    assert_eq!(
        parse_ls_remote(&out),
        vec![("main".to_string(), a.clone()), ("fix/ultrawide-cinematic-bars".to_string(), b.clone())]
    );
    assert!(parse_ls_remote("").is_empty());
}

#[test]
fn branch_names_checked() {
    for good in ["main", "fix/ultrawide-cinematic-bars", "feat/x-1.2", "release_v2"] {
        assert!(branch_ok(good), "{good}");
    }
    for bad in [
        "", "-x", "--upload-pack=evil", "a b", "a\tb", "a..b", "a:b", "a~1", "a^", "a\\b", "a?", "a*", "a[",
        "/a", "a/", "a//b", "a.", "a.lock", "@", "a@{1}", ".hidden", "a/.b", "a\u{7}b",
    ] {
        assert!(!branch_ok(bad), "{bad:?}");
    }
}

#[test]
fn bad_repo_or_branch_refused_before_git() {
    let root = tmp("refuse");
    let git = Recording::new();
    let lines = RefCell::new(Vec::<String>::new());
    let on = |s: &str| lines.borrow_mut().push(s.to_string());
    // without the test hook a local path is no https repo
    let p = plan_for(&root, Path::new(r"C:\some\repo.git"), &[]);
    assert!(prepare("en", &git, &p, &on).is_err());
    // a bad extra repo or branch name also stops it before git runs
    let mut p = plan_for(&root, Path::new("https://github.com/larpcity/larp"), &[]);
    p.extras = vec![Extra { repo: "file:///C:/x".into(), branch: "fix".into() }];
    assert!(prepare("en", &git, &p, &on).is_err());
    p.extras = vec![Extra { repo: "https://github.com/a/b".into(), branch: "--upload-pack=x".into() }];
    let e = prepare("en", &git, &p, &on).unwrap_err();
    assert!(e.contains("--upload-pack=x"), "{e}");
    p.extras.clear();
    p.branch = "-q".into();
    assert!(prepare("en", &git, &p, &on).is_err());
    assert!(list_branches("en", &git, "ssh://x/y").is_err());
    assert!(remote_tip("en", &git, "https://github.com/a/b", "a b").is_err());
    assert!(git.calls.borrow().is_empty(), "{:?}", git.calls.borrow());
    assert!(lines.borrow().is_empty());
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn dirty_worktree_refused() {
    local_repos();
    let (root, remote) = remote("dirty");
    let w = work(&root, &remote);
    let head = sh(&w, &["rev-parse", "HEAD"]);
    let before = refs(&w);
    let lines = RefCell::new(Vec::<String>::new());
    let on = |s: &str| lines.borrow_mut().push(s.to_string());
    // an untracked file alone blocks
    write(&w, "notes.txt", "mine\n");
    let git = Recording::new();
    let e = prepare("en", &git, &plan_for(&w, &remote, &["fix"]), &on).unwrap_err();
    assert!(e.contains(&w.display().to_string()), "{e}");
    assert!(e.contains("notes.txt"), "{e}");
    // only read-only commands ran
    for c in git.calls.borrow().iter() {
        assert!(c.starts_with("rev-parse") || c.contains("status"), "{c}");
    }
    // an uncommitted change too
    write(&w, "a.txt", "edited\n");
    let e = prepare("de", &SystemGit, &plan_for(&w, &remote, &[]), &on).unwrap_err();
    assert!(e.contains("a.txt"), "{e}");
    assert_eq!(sh(&w, &["rev-parse", "HEAD"]), head);
    assert_eq!(sh(&w, &["symbolic-ref", "HEAD"]), "refs/heads/main");
    assert_eq!(fs::read_to_string(w.join("notes.txt")).unwrap(), "mine\n");
    assert_eq!(fs::read_to_string(w.join("a.txt")).unwrap(), "edited\n");
    assert!(!w.join(".git").join("FETCH_HEAD").exists(), "nothing fetched");
    assert_eq!(refs(&w), before);
    assert!(lines.borrow().is_empty());
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn merge_in_progress_refused() {
    local_repos();
    let (root, remote) = remote("busy");
    let w = work(&root, &remote);
    // a merge stopped by a conflict, with the conflict resolved and committed nothing yet:
    // the tree is clean only after `git add`, so simulate the leftover MERGE_HEAD directly
    fs::write(w.join(".git").join("MERGE_HEAD"), format!("{}\n", tip(&remote, "fix"))).unwrap();
    let e = prepare("en", &SystemGit, &plan_for(&w, &remote, &[]), &|_| {}).unwrap_err();
    assert!(e.contains(&w.display().to_string()), "{e}");
    assert_eq!(sh(&w, &["symbolic-ref", "HEAD"]), "refs/heads/main");
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn prepare_merges_extras_and_skips_included() {
    local_repos();
    let (root, remote) = remote("merge");
    let w = work(&root, &remote);
    let lines = RefCell::new(Vec::<String>::new());
    let on = |s: &str| lines.borrow_mut().push(s.to_string());
    let b = prepare("en", &SystemGit, &plan_for(&w, &remote, &["fix", "old", "bad"]), &on).unwrap();
    let repo = remote.to_string_lossy().into_owned();
    assert_eq!(b.base.as_deref(), Some(tip(&remote, "main").as_str()));
    assert_eq!(b.extras, vec![(repo.clone(), "fix".to_string(), tip(&remote, "fix"))]);
    assert_eq!(b.repo.as_deref(), Some(repo.as_str()));
    assert_eq!(b.branch.as_deref(), Some("main"));
    let head = sh(&w, &["rev-parse", "HEAD"]);
    assert_eq!(b.commit.as_deref(), Some(head.as_str()));
    assert!(head.starts_with(&b.short));
    assert_eq!(b.subject, format!("Merge branch 'fix' of {repo}"));
    // a merge commit of main's tip and fix's tip, on a detached HEAD
    let parents: Vec<String> = sh(&w, &["rev-list", "--parents", "-n1", "HEAD"]).split_whitespace().skip(1).map(String::from).collect();
    assert_eq!(parents, vec![tip(&remote, "main"), tip(&remote, "fix")]);
    assert!(SystemGit.run(&w, &["symbolic-ref", "-q", "HEAD"]).is_err(), "HEAD is detached");
    assert!(w.join("fix.txt").is_file());
    assert_eq!(fs::read_to_string(w.join("a.txt")).unwrap().trim_end(), "two", "main's side, no conflict markers");
    // with the user's own git config, as prepare saw it (sh() turns autocrlf off)
    assert_eq!(SystemGit.run(&w, &["status", "--porcelain", "--untracked-files=normal"]).unwrap(), "", "clean afterwards");
    let lines = lines.borrow();
    assert!(lines.contains(&trf("en", "msg.build_extra_merged", &[("branch", "fix")])), "{lines:?}");
    assert!(lines.contains(&trf("en", "msg.build_extra_included", &[("branch", "old")])), "{lines:?}");
    assert!(lines.contains(&trf("en", "msg.build_extra_conflict", &[("branch", "bad")])), "{lines:?}");

    // a second run from the detached HEAD works and gives the same tree
    let b2 = prepare("en", &SystemGit, &plan_for(&w, &remote, &["fix", "bad"]), &|_| {}).unwrap();
    assert_eq!(b2.extras, b.extras);
    // a missing extra branch is skipped with a warning
    let lines = RefCell::new(Vec::<String>::new());
    let on = |s: &str| lines.borrow_mut().push(s.to_string());
    let b3 = prepare("en", &SystemGit, &plan_for(&w, &remote, &["gone"]), &on).unwrap();
    assert!(b3.extras.is_empty());
    assert_eq!(b3.commit, b3.base, "main alone");
    assert!(lines.borrow().iter().any(|l| l.starts_with("Warning") && l.contains("gone")), "{:?}", lines.borrow());
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn prepare_never_moves_branches() {
    local_repos();
    let (root, remote) = remote("branches");
    let w = work(&root, &remote);
    let before = refs(&w);
    assert!(before.contains("refs/heads/keep") && before.contains("refs/remotes/origin/main"));
    prepare("en", &SystemGit, &plan_for(&w, &remote, &["fix", "bad", "old"]), &|_| {}).unwrap();
    assert_eq!(refs(&w), before);
    // the remote is untouched as well
    assert_eq!(sh(&remote, &["for-each-ref", "--format=%(refname)"]).lines().count(), 4);
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn managed_dir_is_cloned_once() {
    local_repos();
    let (root, remote) = remote("managed");
    let dir = root.join("build").join("abc123");
    let mut p = plan_for(&dir, &remote, &["fix"]);
    p.managed = true;
    let lines = RefCell::new(Vec::<String>::new());
    let on = |s: &str| lines.borrow_mut().push(s.to_string());
    let b = prepare("en", &SystemGit, &p, &on).unwrap();
    assert_eq!(b.extras.len(), 1);
    assert!(dir.join("a.txt").is_file() && dir.join("fix.txt").is_file());
    assert_eq!(lines.borrow().iter().filter(|l| **l == trf("en", "msg.build_clone", &[("repo", &p.repo)])).count(), 1);
    // the second run reuses the clone
    let lines = RefCell::new(Vec::<String>::new());
    let on = |s: &str| lines.borrow_mut().push(s.to_string());
    prepare("en", &SystemGit, &p, &on).unwrap();
    assert!(!lines.borrow().iter().any(|l| l.contains("Cloning")));
    // a failed clone leaves no folder behind
    let mut bad = p.clone();
    bad.dir = root.join("build").join("def456");
    bad.repo = root.join("missing.git").to_string_lossy().into_owned();
    bad.extras.clear();
    assert!(prepare("en", &SystemGit, &bad, &|_| {}).is_err());
    assert!(!bad.dir.exists());
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn picked_dir_must_be_top_of_a_work_tree() {
    local_repos();
    let (root, remote) = remote("picked");
    let plain = root.join("plain");
    fs::create_dir_all(&plain).unwrap();
    let e = prepare("en", &SystemGit, &plan_for(&plain, &remote, &[]), &|_| {}).unwrap_err();
    assert!(e.contains(&plain.display().to_string()), "{e}");
    // a picked folder is never cloned into, even when missing
    assert!(prepare("en", &SystemGit, &plan_for(&root.join("nope"), &remote, &[]), &|_| {}).is_err());
    assert!(!root.join("nope").exists());
    // a subfolder of a work tree is refused
    let w = work(&root, &remote);
    fs::create_dir_all(w.join("sub")).unwrap();
    assert!(prepare("en", &SystemGit, &plan_for(&w.join("sub"), &remote, &[]), &|_| {}).is_err());
    assert_eq!(sh(&w, &["symbolic-ref", "HEAD"]), "refs/heads/main");
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn branches_listed_main_first() {
    local_repos();
    let (root, remote) = remote("list");
    let r = remote.to_string_lossy().into_owned();
    assert_eq!(list_branches("en", &SystemGit, &r).unwrap(), vec!["main", "bad", "fix", "old"]);
    assert_eq!(remote_tip("en", &SystemGit, &r, "fix").unwrap(), Some(tip(&remote, "fix")));
    assert_eq!(remote_tip("en", &SystemGit, &r, "gone").unwrap(), None);
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn plan_uses_picked_or_managed_dir() {
    let mut s = Source { mode: Mode::Branch, branch: "dev".into(), ..Source::default() };
    s.extras = vec![Extra { repo: "https://github.com/a/b".into(), branch: "x".into() }];
    let p = plan(&s);
    assert!(p.managed);
    assert_eq!(p.dir, managed_build_dir(&s.repo));
    assert_eq!((p.branch.as_str(), p.extras.len()), ("dev", 1));
    s.build_dir = Some(r"C:\Users\x\source\larp-daily".into());
    let p = plan(&s);
    assert!(!p.managed);
    assert_eq!(p.dir, PathBuf::from(r"C:\Users\x\source\larp-daily"));
    s.build_dir = Some("  ".into());
    assert!(plan(&s).managed);
}

// ---------------------------------------------------------------- cargo stand-in

#[test]
fn streamed_run_passes_lines_and_codes() {
    let lines = RefCell::new(Vec::<String>::new());
    let on = |s: &str| lines.borrow_mut().push(s.to_string());
    let never = AtomicBool::new(false);
    let mut c = crate::procs::command("cmd");
    c.args(["/C", "echo hello&& echo oops 1>&2"]);
    assert_eq!(run_streamed(c, &on, &never), Ok(()));
    let mut got = lines.borrow().clone();
    got.sort();
    assert_eq!(got, vec!["hello", "oops "]);
    let mut c = crate::procs::command("cmd");
    c.args(["/C", "exit 3"]);
    assert_eq!(run_streamed(c, &on, &never), Err(RunEnd::Code(Some(3))));
    let c = crate::procs::command("no-such-program-larp-test");
    assert!(matches!(run_streamed(c, &on, &never), Err(RunEnd::Spawn(_))));
}

#[test]
fn streamed_run_cancel_kills_the_tree() {
    let cancel = AtomicBool::new(false);
    let start = Instant::now();
    let r = std::thread::scope(|s| {
        s.spawn(|| {
            std::thread::sleep(Duration::from_millis(300));
            cancel.store(true, Ordering::SeqCst);
        });
        // cmd starts ping as a child that holds the pipes
        let mut c = crate::procs::command("cmd");
        c.args(["/C", "ping -n 30 127.0.0.1"]);
        run_streamed(c, &|_| {}, &cancel)
    });
    assert_eq!(r, Err(RunEnd::Cancelled));
    assert!(start.elapsed() < Duration::from_secs(10), "{:?}", start.elapsed());
}

// ---------------------------------------------------------------- copy

fn tree(dir: &Path) -> BTreeMap<String, Vec<u8>> {
    files_under(dir).unwrap().into_iter().map(|f| {
        let bytes = fs::read(join_rel(dir, &f)).unwrap();
        (f, bytes)
    }).collect()
}

/// A larp folder with the release's larp.exe and shaders, and a build folder with new ones.
fn copy_setup(name: &str) -> (PathBuf, PathBuf, PathBuf) {
    let root = tmp(name);
    let install = root.join("larp");
    let build = root.join("build");
    write(&install, "bin/larp.exe", "release exe");
    write(&install, "bin/shader-replace/a.hlsl", "old a");
    write(&install, "bin/shader-replace/stale.hlsl", "stale");
    write(&install, "bin/shader-replace/gone/deep.hlsl", "deep");
    write(&install, "bin/D3D12/D3D12Core.dll", "dll");
    write(&install, "options.ini", "mine");
    write(&install, "BUILD.txt", "LARP v1.2.3 (FULL)\r\n");
    write(&install, "BUILD-LOCAL.txt", "Gebaut aus git: 122f313 old\r\n");
    write(&build, "target/release/larp.exe", "built exe");
    write(&build, "target/shader-replace/a.hlsl", "new a");
    write(&build, "target/shader-replace/new/b.hlsl", "new b");
    (root, install, build)
}

fn sample_build() -> LocalBuild {
    LocalBuild {
        short: "abc1234".into(),
        subject: "Merge branch 'fix' of https://github.com/a/b".into(),
        commit: Some("abc1234".to_string() + &"0".repeat(33)),
        repo: Some("https://github.com/larpcity/larp".into()),
        branch: Some("main".into()),
        base: Some("b".repeat(40)),
        extras: vec![("https://github.com/a/b".into(), "fix".into(), "e".repeat(40))],
    }
}

#[test]
fn copy_outputs_mirrors_and_backs_up() {
    let (root, install, build) = copy_setup("copy");
    let before = tree(&install);
    let b = sample_build();
    let lines = RefCell::new(Vec::<String>::new());
    let on = |s: &str| lines.borrow_mut().push(s.to_string());
    copy_outputs("en", &install, &build, &b, &on).unwrap();
    assert_eq!(fs::read_to_string(install.join("bin/larp.exe")).unwrap(), "built exe");
    assert_eq!(
        tree(&install.join("bin/shader-replace")),
        tree(&build.join("target/shader-replace")),
        "mirrored"
    );
    assert!(!install.join("bin/shader-replace/gone").exists(), "emptied folder removed");
    assert_eq!(fs::read_to_string(install.join("options.ini")).unwrap(), "mine");
    assert_eq!(fs::read_to_string(install.join("bin/D3D12/D3D12Core.dll")).unwrap(), "dll");
    let text = fs::read_to_string(install.join("BUILD-LOCAL.txt")).unwrap();
    let parsed = crate::source::parse_build_local(&text).unwrap();
    assert_eq!(parsed, b);
    assert!(text.starts_with("\u{feff}Gebaut aus git: abc1234 Merge branch"));
    let am = text.lines().last().unwrap().strip_prefix("Am: ").unwrap();
    assert_eq!(am.len(), "2026-12-07 10:00".len(), "{am}");
    assert!(lines.borrow().iter().any(|l| l.contains("abc1234")));
    assert!(install::has_previous(&install) && !install::restore_pending(&install), "committed, not pending");

    // the backup lists the replaced, removed and added files
    let m: install::Manifest =
        serde_json::from_str(&fs::read_to_string(install.join("bin/previous/manifest.json")).unwrap()).unwrap();
    let mut replaced = m.replaced.clone();
    replaced.sort();
    assert_eq!(
        replaced,
        vec!["bin/larp.exe", "bin/shader-replace/a.hlsl", "bin/shader-replace/gone/deep.hlsl", "bin/shader-replace/stale.hlsl"]
    );
    assert_eq!(m.added, vec!["bin/shader-replace/new/b.hlsl"]);
    assert!(m.build_files.contains(&"BUILD-LOCAL.txt".to_string()));

    // restore brings back exactly the old folder
    install::restore("en", &install).unwrap();
    assert_eq!(tree(&install), before);
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn copy_failure_restores_everything() {
    let (root, install, build) = copy_setup("copyfail");
    let before = tree(&install);
    hooks::FAIL_COPY.with(|c| c.set(true));
    let r = copy_outputs("en", &install, &build, &sample_build(), &|_| {});
    hooks::FAIL_COPY.with(|c| c.set(false));
    let e = r.unwrap_err();
    assert!(e.contains("injected copy failure"), "{e}");
    assert_eq!(tree(&install), before);
    assert!(!install::has_previous(&install));
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn copy_failure_with_refused_restore_stays_pending() {
    let (root, install, build) = copy_setup("copypending");
    let before = tree(&install);
    // the copy's own check passes, then larp starts before the restore
    install::hooks::RUNNING_SEQ.with(|q| *q.borrow_mut() = vec![false, true]);
    hooks::FAIL_COPY.with(|c| c.set(true));
    let r = copy_outputs("en", &install, &build, &sample_build(), &|_| {});
    hooks::FAIL_COPY.with(|c| c.set(false));
    assert!(r.is_err());
    assert!(install::restore_pending(&install));
    // the next build copy cannot replace the backup
    let e = copy_outputs("en", &install, &build, &sample_build(), &|_| {}).unwrap_err();
    assert_eq!(e, tr("en", "err.restore_pending"));
    install::restore("en", &install).unwrap();
    assert_eq!(tree(&install), before);
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn copy_refused_while_running_or_without_output() {
    let (root, install, build) = copy_setup("copyrefuse");
    let before = tree(&install);
    install::hooks::RUNNING.with(|c| c.set(true));
    let r = copy_outputs("en", &install, &build, &sample_build(), &|_| {});
    install::hooks::RUNNING.with(|c| c.set(false));
    assert_eq!(r.unwrap_err(), tr("en", "err.running"));
    fs::remove_file(build.join("target/release/larp.exe")).unwrap();
    assert!(copy_outputs("en", &install, &build, &sample_build(), &|_| {}).is_err());
    fs::remove_dir_all(build.join("target/shader-replace")).unwrap();
    write(&build, "target/release/larp.exe", "built exe");
    assert!(copy_outputs("en", &install, &build, &sample_build(), &|_| {}).is_err());
    assert_eq!(tree(&install), before);
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn copy_into_folder_without_shaders() {
    let (root, install, build) = copy_setup("copyfresh");
    fs::remove_dir_all(install.join("bin/shader-replace")).unwrap();
    let before = tree(&install);
    copy_outputs("en", &install, &build, &sample_build(), &|_| {}).unwrap();
    assert_eq!(tree(&install.join("bin/shader-replace")), tree(&build.join("target/shader-replace")));
    install::restore("en", &install).unwrap();
    assert_eq!(tree(&install), before);
    assert!(!install.join("bin/shader-replace").exists(), "added folder removed again");
    let _ = fs::remove_dir_all(&root);
}
