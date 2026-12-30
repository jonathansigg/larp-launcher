// Tests of build.rs. They use real git in temp folders against a bare repo on disk; they never
// run cargo and never use the network. Included from build.rs as `mod tests`.
use super::*;
use crate::source::SystemGit;
use std::cell::RefCell;
use std::collections::BTreeMap;
#[cfg(windows)]
use std::time::{Duration, Instant};

fn tmp(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("larp-launcher-build-{}-{}", name, std::process::id()));
    let _ = fs::remove_dir_all(&d);
    fs::create_dir_all(&d).unwrap();
    d
}

/// git for the test setup, with an identity, failing the test on an error.
fn sh(dir: &Path, args: &[&str]) -> String {
    let mut all = vec![
        "-c",
        "user.name=test",
        "-c",
        "user.email=test@localhost",
        "-c",
        "commit.gpgsign=false",
        "-c",
        "init.defaultBranch=main",
        "-c",
        "core.autocrlf=false",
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
    write(&seed, "Cargo.lock", "version = 4\n");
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
    assert_eq!(parse_ls_remote(&out), vec![("main".to_string(), a.clone()), ("fix/ultrawide-cinematic-bars".to_string(), b.clone())]);
    assert!(parse_ls_remote("").is_empty());
}

#[test]
fn branch_names_checked() {
    for good in ["main", "fix/ultrawide-cinematic-bars", "feat/x-1.2", "release_v2"] {
        assert!(branch_ok(good), "{good}");
    }
    for bad in [
        "",
        "-x",
        "--upload-pack=evil",
        "a b",
        "a\tb",
        "a..b",
        "a:b",
        "a~1",
        "a^",
        "a\\b",
        "a?",
        "a*",
        "a[",
        "/a",
        "a/",
        "a//b",
        "a.",
        "a.lock",
        "@",
        "a@{1}",
        ".hidden",
        "a/.b",
        "a\u{7}b",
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
    assert!(prepare("en", &git, &p, None, &on).is_err());
    // a bad extra repo or branch name also stops it before git runs
    let mut p = plan_for(&root, Path::new("https://github.com/larpcity/larp"), &[]);
    p.extras = vec![Extra { repo: "file:///C:/x".into(), branch: "fix".into() }];
    assert!(prepare("en", &git, &p, None, &on).is_err());
    p.extras = vec![Extra { repo: "https://github.com/a/b".into(), branch: "--upload-pack=x".into() }];
    let e = prepare("en", &git, &p, None, &on).unwrap_err();
    assert!(e.contains("--upload-pack=x"), "{e}");
    p.extras.clear();
    p.branch = "-q".into();
    assert!(prepare("en", &git, &p, None, &on).is_err());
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
    let e = prepare("en", &git, &plan_for(&w, &remote, &["fix"]), None, &on).unwrap_err();
    assert!(e.contains(&w.display().to_string()), "{e}");
    assert!(e.contains("notes.txt"), "{e}");
    // only read-only commands ran
    for c in git.calls.borrow().iter() {
        assert!(c.starts_with("rev-parse") || c.contains("status"), "{c}");
    }
    // an uncommitted change too
    write(&w, "a.txt", "edited\n");
    let e = prepare("de", &SystemGit, &plan_for(&w, &remote, &[]), None, &on).unwrap_err();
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
    let e = prepare("en", &SystemGit, &plan_for(&w, &remote, &[]), None, &|_| {}).unwrap_err();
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
    let b = prepare("en", &SystemGit, &plan_for(&w, &remote, &["fix", "old", "bad"]), None, &on).unwrap();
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
    assert_eq!(b.skipped, vec!["bad".to_string()], "only the conflicting extra counts as built without");

    // a second run from the detached HEAD works and gives the same tree
    let b2 = prepare("en", &SystemGit, &plan_for(&w, &remote, &["fix", "bad"]), None, &|_| {}).unwrap();
    assert_eq!(b2.extras, b.extras);
    // a missing extra branch is skipped with a warning
    let lines = RefCell::new(Vec::<String>::new());
    let on = |s: &str| lines.borrow_mut().push(s.to_string());
    let b3 = prepare("en", &SystemGit, &plan_for(&w, &remote, &["gone"]), None, &on).unwrap();
    assert!(b3.extras.is_empty());
    assert_eq!(b3.skipped, vec!["gone".to_string()]);
    assert_eq!(b3.commit, b3.base, "main alone");
    assert!(lines.borrow().iter().any(|l| l.starts_with("Warning") && l.contains("gone")), "{:?}", lines.borrow());
    // git's own lines (checkout's "HEAD is now at …") arrive marked as raw output
    assert!(
        lines.borrow().iter().any(|l| matches!(crate::procs::split_raw(l), (true, text) if text.contains("HEAD"))),
        "{:?}",
        lines.borrow()
    );
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn prepare_never_moves_branches() {
    local_repos();
    let (root, remote) = remote("branches");
    let w = work(&root, &remote);
    let before = refs(&w);
    assert!(before.contains("refs/heads/keep") && before.contains("refs/remotes/origin/main"));
    prepare("en", &SystemGit, &plan_for(&w, &remote, &["fix", "bad", "old"]), None, &|_| {}).unwrap();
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
    let b = prepare("en", &SystemGit, &p, None, &on).unwrap();
    assert_eq!(b.extras.len(), 1);
    assert!(dir.join("a.txt").is_file() && dir.join("fix.txt").is_file());
    assert_eq!(lines.borrow().iter().filter(|l| **l == trf("en", "msg.build_clone", &[("repo", &p.repo)])).count(), 1);
    // the second run reuses the clone
    let lines = RefCell::new(Vec::<String>::new());
    let on = |s: &str| lines.borrow_mut().push(s.to_string());
    prepare("en", &SystemGit, &p, None, &on).unwrap();
    assert!(!lines.borrow().iter().any(|l| l.contains("Cloning")));
    // a failed clone leaves no folder behind
    let mut bad = p.clone();
    bad.dir = root.join("build").join("def456");
    bad.repo = root.join("missing.git").to_string_lossy().into_owned();
    bad.extras.clear();
    assert!(prepare("en", &SystemGit, &bad, None, &|_| {}).is_err());
    assert!(!bad.dir.exists());
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn picked_dir_must_be_top_of_a_work_tree() {
    local_repos();
    let (root, remote) = remote("picked");
    let plain = root.join("plain");
    fs::create_dir_all(&plain).unwrap();
    let e = prepare("en", &SystemGit, &plan_for(&plain, &remote, &[]), None, &|_| {}).unwrap_err();
    assert!(e.contains(&plain.display().to_string()), "{e}");
    // a picked folder is never cloned into, even when missing
    assert!(prepare("en", &SystemGit, &plan_for(&root.join("nope"), &remote, &[]), None, &|_| {}).is_err());
    assert!(!root.join("nope").exists());
    // a subfolder of a work tree is refused
    let w = work(&root, &remote);
    fs::create_dir_all(w.join("sub")).unwrap();
    assert!(prepare("en", &SystemGit, &plan_for(&w.join("sub"), &remote, &[]), None, &|_| {}).is_err());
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

fn head(dir: &Path) -> String {
    sh(dir, &["rev-parse", "HEAD"])
}

#[test]
fn commits_on_detached_head_are_never_left_behind() {
    local_repos();
    let (root, remote) = remote("orphans");
    let w = work(&root, &remote);
    prepare("en", &SystemGit, &plan_for(&w, &remote, &["fix"]), None, &|_| {}).unwrap();
    // the user commits on the detached HEAD the build left
    write(&w, "mine.txt", "work\n");
    sh(&w, &["add", "."]);
    sh(&w, &["commit", "-qm", "my work"]);
    let mine = head(&w);
    let fetch_head = fs::read(w.join(".git").join("FETCH_HEAD")).unwrap();
    let e = prepare("en", &SystemGit, &plan_for(&w, &remote, &["fix"]), None, &|_| {}).unwrap_err();
    assert_eq!(e, trf("en", "err.build_orphans", &[("dir", &w.display().to_string())]));
    assert_eq!(head(&w), mine, "nothing checked out");
    assert_eq!(fs::read(w.join(".git").join("FETCH_HEAD")).unwrap(), fetch_head, "nothing fetched");
    // a recorded BUILD-LOCAL commit that is not HEAD does not help
    let e2 = prepare("en", &SystemGit, &plan_for(&w, &remote, &[]), Some(&tip(&remote, "main")), &|_| {}).unwrap_err();
    assert_eq!(e2, e);
    // once a branch holds it, the build goes on
    sh(&w, &["branch", "saved"]);
    prepare("en", &SystemGit, &plan_for(&w, &remote, &[]), None, &|_| {}).unwrap();
    assert_eq!(sh(&w, &["rev-parse", "saved"]), mine);
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn launcher_commit_from_build_local_is_not_an_orphan() {
    local_repos();
    let (root, remote) = remote("recorded");
    let w = work(&root, &remote);
    let b = prepare("en", &SystemGit, &plan_for(&w, &remote, &["fix"]), None, &|_| {}).unwrap();
    // without the note of the last prepare, the BUILD-LOCAL commit (here abbreviated) vouches
    fs::remove_file(w.join(".git").join(LAST_BUILD)).unwrap();
    assert!(prepare("en", &SystemGit, &plan_for(&w, &remote, &["fix"]), None, &|_| {}).is_err());
    prepare("en", &SystemGit, &plan_for(&w, &remote, &["fix"]), Some(&b.short), &|_| {}).unwrap();
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn cargo_lock_of_the_last_build_is_reset() {
    local_repos();
    let (root, remote) = remote("lock");
    let w = work(&root, &remote);
    let b = prepare("en", &SystemGit, &plan_for(&w, &remote, &["fix"]), None, &|_| {}).unwrap();
    // cargo rewrote the lock during the build; BUILD-LOCAL records this commit
    fs::remove_file(w.join(".git").join(LAST_BUILD)).unwrap();
    write(&w, "Cargo.lock", "version = 4\n# rewritten\n");
    let lines = RefCell::new(Vec::<String>::new());
    let on = |s: &str| lines.borrow_mut().push(s.to_string());
    prepare("en", &SystemGit, &plan_for(&w, &remote, &["fix"]), b.commit.as_deref(), &on).unwrap();
    assert!(lines.borrow().contains(&tr("en", "msg.build_lock_reset").to_string()), "{:?}", lines.borrow());
    assert!(!fs::read_to_string(w.join("Cargo.lock")).unwrap().contains("rewritten"));
    // the retry after a failed cargo run (noted by prepare, no BUILD-LOCAL yet) resets it too
    write(&w, "Cargo.lock", "version = 4\n# rewritten\n");
    prepare("en", &SystemGit, &plan_for(&w, &remote, &["fix"]), None, &|_| {}).unwrap();
    // with another change beside it, it is refused and Cargo.lock is named
    write(&w, "Cargo.lock", "version = 4\n# rewritten\n");
    write(&w, "a.txt", "edited\n");
    let e = prepare("en", &SystemGit, &plan_for(&w, &remote, &[]), None, &|_| {}).unwrap_err();
    assert!(e.contains("git checkout -- Cargo.lock"), "{e}");
    assert!(fs::read_to_string(w.join("Cargo.lock")).unwrap().contains("rewritten"), "kept");
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn cargo_lock_change_on_a_users_commit_is_refused() {
    local_repos();
    let (root, remote) = remote("lockuser");
    let w = work(&root, &remote);
    write(&w, "Cargo.lock", "version = 4\n# mine\n");
    let e = prepare("en", &SystemGit, &plan_for(&w, &remote, &[]), Some("0123456789abcdef"), &|_| {}).unwrap_err();
    assert!(e.contains("Cargo.lock") && e.contains("git checkout -- Cargo.lock"), "{e}");
    assert!(fs::read_to_string(w.join("Cargo.lock")).unwrap().contains("mine"));
    assert_eq!(sh(&w, &["symbolic-ref", "HEAD"]), "refs/heads/main");
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn interrupted_or_broken_managed_clone_recovers() {
    local_repos();
    let (root, remote) = remote("recover");
    let dir = root.join("build").join("abc123");
    let mut p = plan_for(&dir, &remote, &[]);
    p.managed = true;
    // a clone killed half-way left its .partial folder
    write(&sibling(&dir, ".partial"), ".git/HEAD", "junk");
    prepare("en", &SystemGit, &p, None, &|_| {}).unwrap();
    assert!(!sibling(&dir, ".partial").exists());
    assert!(dir.join("a.txt").is_file());
    // a managed folder without a valid HEAD is moved aside and cloned again
    fs::remove_dir_all(&dir).unwrap();
    write(&dir, "leftover.txt", "x");
    let lines = RefCell::new(Vec::<String>::new());
    let on = |s: &str| lines.borrow_mut().push(s.to_string());
    prepare("en", &SystemGit, &p, None, &on).unwrap();
    assert!(dir.join("a.txt").is_file());
    let parent = dir.parent().unwrap();
    let aside: Vec<PathBuf> = fs::read_dir(parent)
        .unwrap()
        .flatten()
        .map(|e| e.path())
        .filter(|q| q.file_name().unwrap().to_string_lossy().starts_with("abc123.broken-"))
        .collect();
    assert_eq!(aside.len(), 1);
    assert_eq!(fs::read_to_string(aside[0].join("leftover.txt")).unwrap(), "x");
    assert_eq!(lines.borrow().iter().filter(|l| l.contains("moved")).count(), 1, "{:?}", lines.borrow());
    // a picked folder is never moved
    let picked = root.join("picked");
    write(&picked, "leftover.txt", "x");
    assert!(prepare("en", &SystemGit, &plan_for(&picked, &remote, &[]), None, &|_| {}).is_err());
    assert_eq!(fs::read_to_string(picked.join("leftover.txt")).unwrap(), "x");
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn stale_fetch_head_is_never_read() {
    local_repos();
    let (root, remote) = remote("stalefetch");
    let w = work(&root, &remote);
    sh(&w, &["config", "fetch.writeFetchHead", "false"]);
    let stale = tip(&remote, "old");
    fs::write(w.join(".git").join("FETCH_HEAD"), format!("{stale}\t\tbranch 'old' of x\n")).unwrap();
    // either git still writes FETCH_HEAD for an explicit refspec, or the fetch fails: the
    // stale tip is never used
    match prepare("en", &SystemGit, &plan_for(&w, &remote, &[]), None, &|_| {}) {
        Ok(b) => assert_eq!(b.base, Some(tip(&remote, "main"))),
        Err(_) => assert_eq!(sh(&w, &["symbolic-ref", "HEAD"]), "refs/heads/main", "not checked out"),
    }
    assert_ne!(head(&w), stale);

    // a fetch that succeeds without writing FETCH_HEAD must fail the build, not reuse the old one
    struct SilentFetch;
    impl Git for SilentFetch {
        fn run(&self, dir: &Path, args: &[&str]) -> Result<String, String> {
            if args.first() == Some(&"fetch") {
                return Ok(String::new());
            }
            SystemGit.run(dir, args)
        }
    }
    let before = head(&w);
    fs::write(
        w.join(".git").join("FETCH_HEAD"),
        format!(
            "{stale}		branch 'old' of x
"
        ),
    )
    .unwrap();
    let e = prepare("en", &SilentFetch, &plan_for(&w, &remote, &[]), None, &|_| {}).unwrap_err();
    assert!(e.contains("fetch"), "{e}");
    assert_eq!(head(&w), before);
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn busy_check_runs_before_the_lock_reset() {
    local_repos();
    let (root, remote) = remote("lockbusy");
    let w = work(&root, &remote);
    let b = prepare("en", &SystemGit, &plan_for(&w, &remote, &["fix"]), None, &|_| {}).unwrap();
    // at the launcher's own HEAD, a merge in progress with only Cargo.lock changed
    for staged in [false, true] {
        write(
            &w,
            "Cargo.lock",
            "version = 4
# merging
",
        );
        if staged {
            sh(&w, &["add", "Cargo.lock"]);
        }
        fs::write(
            w.join(".git").join("MERGE_HEAD"),
            format!(
                "{}
",
                tip(&remote, "bad")
            ),
        )
        .unwrap();
        let e = prepare("en", &SystemGit, &plan_for(&w, &remote, &["fix"]), b.commit.as_deref(), &|_| {}).unwrap_err();
        assert_eq!(e, trf("en", "err.build_busy", &[("dir", &w.display().to_string())]));
        assert!(fs::read_to_string(w.join("Cargo.lock")).unwrap().contains("merging"), "lock kept");
        if staged {
            let st = SystemGit.run(&w, &["status", "--porcelain"]).unwrap();
            assert!(st.starts_with("M "), "still staged: {st}");
        }
        fs::remove_file(w.join(".git").join("MERGE_HEAD")).unwrap();
        sh(&w, &["reset", "-q", "--", "Cargo.lock"]);
    }
    let _ = fs::remove_dir_all(&root);
}

/// Real git, but the commands starting with `prefix` fail.
struct FailOn(&'static str);

impl Git for FailOn {
    fn run(&self, dir: &Path, args: &[&str]) -> Result<String, String> {
        if args.join(" ").starts_with(self.0) {
            return Err("injected failure".to_string());
        }
        SystemGit.run(dir, args)
    }
}

#[test]
fn head_is_noted_as_soon_as_it_moves() {
    local_repos();
    let (root, remote) = remote("noted");
    let w = work(&root, &remote);
    // main moves on, so its new tip is held by no local ref after the fetch
    let seed = root.join("seed");
    write(
        &seed, "c.txt", "four
",
    );
    sh(&seed, &["add", "."]);
    sh(&seed, &["commit", "-qm", "four"]);
    sh(&seed, &["push", "-q", &remote.to_string_lossy(), "main"]);
    // a prepare that stops after the checkout, with no extras
    assert!(prepare("en", &FailOn("log"), &plan_for(&w, &remote, &[]), None, &|_| {}).is_err());
    assert_eq!(head(&w), tip(&remote, "main"));
    prepare("en", &SystemGit, &plan_for(&w, &remote, &[]), None, &|_| {}).unwrap();
    // one that stops after a merge
    assert!(prepare("en", &FailOn("log"), &plan_for(&w, &remote, &["fix"]), None, &|_| {}).is_err());
    assert_ne!(head(&w), tip(&remote, "main"), "merged");
    prepare("en", &SystemGit, &plan_for(&w, &remote, &["fix"]), None, &|_| {}).unwrap();
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn broken_managed_decision() {
    assert!(broken_managed(true, "fatal: not a git repository (or any of the parent directories): .git"));
    assert!(broken_managed(true, "fatal: Needed a single revision"));
    assert!(!broken_managed(false, "fatal: not a git repository"), "git itself does not work");
    assert!(!broken_managed(true, "fatal: detected dubious ownership in repository at 'C:/x'"));
    assert!(!broken_managed(
        true,
        "To add an exception for this directory, call:

	git config --global --add safe.directory C:/x"
    ));
}

#[test]
fn managed_dir_refused_by_git_is_not_moved() {
    /// rev-parse answers with `err`; `--version` works when `git_ok`.
    struct Refusing {
        err: &'static str,
        git_ok: bool,
    }
    impl Git for Refusing {
        fn run(&self, _dir: &Path, args: &[&str]) -> Result<String, String> {
            match args.first() {
                Some(&"--version") if self.git_ok => Ok("git version 2.56.1".into()),
                _ => Err(self.err.to_string()),
            }
        }
    }
    let root = tmp("refusedmanaged");
    let dir = root.join("abc123");
    write(
        &dir,
        ".git/HEAD",
        "ref: refs/heads/main
",
    );
    for git in [
        Refusing { err: "fatal: detected dubious ownership in repository at 'C:/x'", git_ok: true },
        Refusing { err: "program not found", git_ok: false },
    ] {
        let e = prepare_managed("en", &git, "https://github.com/a/b", &dir, &|_| {}, &AtomicBool::new(false)).unwrap_err();
        assert!(e.contains(git.err), "{e}");
        assert!(dir.join(".git").join("HEAD").is_file(), "left in place");
        assert_eq!(fs::read_dir(&root).unwrap().count(), 1, "nothing moved aside or cloned");
    }
    let _ = fs::remove_dir_all(&root);
}

// ---------------------------------------------------------------- cargo stand-in

#[cfg(windows)]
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

#[cfg(windows)]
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
    files_under(dir)
        .unwrap()
        .into_iter()
        .map(|f| {
            let bytes = fs::read(join_rel(dir, &f)).unwrap();
            (f, bytes)
        })
        .collect()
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
        repo: Some(crate::source::DEFAULT_REPO.into()),
        branch: Some("main".into()),
        base: Some("b".repeat(40)),
        extras: vec![("https://github.com/a/b".into(), "fix".into(), "e".repeat(40))],
        wanted: None,
        skipped: Vec::new(),
    }
}

#[cfg(windows)]
#[test]
fn copy_outputs_mirrors_and_backs_up() {
    let (root, install, build) = copy_setup("copy");
    let before = tree(&install);
    let b = sample_build();
    let lines = RefCell::new(Vec::<String>::new());
    let on = |s: &str| lines.borrow_mut().push(s.to_string());
    copy_outputs("en", &install, &build, &b, &on).unwrap();
    assert_eq!(fs::read_to_string(install.join("bin/larp.exe")).unwrap(), "built exe");
    assert_eq!(tree(&install.join("bin/shader-replace")), tree(&build.join("target/shader-replace")), "mirrored");
    assert!(!install.join("bin/shader-replace/gone").exists(), "emptied folder removed");
    assert_eq!(fs::read_to_string(install.join("options.ini")).unwrap(), "mine");
    assert_eq!(fs::read_to_string(install.join("bin/D3D12/D3D12Core.dll")).unwrap(), "dll");
    let text = fs::read_to_string(install.join("BUILD-LOCAL.txt")).unwrap();
    let parsed = crate::source::parse_build_local(&text).unwrap();
    assert_eq!(parsed, b);
    assert!(text.starts_with("\u{feff}Gebaut aus git: abc1234 Merge branch"));
    let am = text.lines().last().unwrap().strip_prefix("Am: ").unwrap();
    assert_eq!(am.len(), "2026-12-07 10:00".len(), "{am}");
    // the done line with the commit is the job's message (main.rs), not logged twice
    assert!(!lines.borrow().iter().any(|l| l.contains("abc1234")), "{:?}", lines.borrow());
    assert!(!install.join("bin/larp.exe.new").exists() && !install.join("BUILD-LOCAL.txt.tmp").exists());
    assert!(install::has_previous(&install) && !install::restore_pending(&install), "committed, not pending");

    // the backup lists the replaced, removed and added files
    let m: install::Manifest = serde_json::from_str(&fs::read_to_string(install.join("bin/previous/manifest.json")).unwrap()).unwrap();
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
    // the copy's two checks pass, then larp starts before the restore
    install::hooks::RUNNING_SEQ.with(|q| *q.borrow_mut() = vec![false, false, true]);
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
fn copy_failure_keeps_the_older_backup() {
    let (root, install, build) = copy_setup("copyolder");
    // an older backup (of a release install), then the live exe moved on
    install::backup_files("en", &install, &["bin/larp.exe"], &[]).unwrap();
    write(&install, "bin/larp.exe", "newer release exe");
    let before = tree(&install);
    hooks::FAIL_COPY.with(|c| c.set(true));
    let r = copy_outputs("en", &install, &build, &sample_build(), &|_| {});
    hooks::FAIL_COPY.with(|c| c.set(false));
    assert!(r.is_err());
    assert_eq!(tree(&install), before, "live files and the older backup as they were");
    assert!(install::has_previous(&install) && !install::restore_pending(&install));
    install::restore("en", &install).unwrap();
    assert_eq!(fs::read_to_string(install.join("bin/larp.exe")).unwrap(), "release exe");
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn copy_checks_running_again_after_the_backup() {
    let (root, install, build) = copy_setup("copyrunning2");
    install::backup_files("en", &install, &["bin/larp.exe"], &[]).unwrap();
    let before = tree(&install);
    install::hooks::RUNNING_SEQ.with(|q| *q.borrow_mut() = vec![false, true]);
    let r = copy_outputs("en", &install, &build, &sample_build(), &|_| {});
    install::hooks::RUNNING_SEQ.with(|q| q.borrow_mut().clear());
    assert_eq!(r.unwrap_err(), tr("en", "err.running"));
    assert_eq!(tree(&install), before, "nothing written, older backup back in place");
    assert!(!install::restore_pending(&install));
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

#[test]
fn prereq_links_are_the_fixed_download_pages() {
    assert_eq!(prereq_url("git"), Some("https://git-scm.com/download/win"));
    assert_eq!(prereq_url("rust"), Some("https://rustup.rs/"));
    assert_eq!(prereq_url("msvc"), Some("https://visualstudio.microsoft.com/visual-cpp-build-tools/"));
    assert_eq!(prereq_url("winget"), Some("https://apps.microsoft.com/detail/9NBLGGH4NNS1"));
    for bad in ["", "cargo", "https://example.com", "git "] {
        assert_eq!(prereq_url(bad), None, "{bad:?}");
    }
}

#[test]
fn winget_commands_are_the_three_fixed_ones() {
    assert_eq!(winget_command("git"), Some("winget install --id Git.Git -e --source winget"));
    assert_eq!(winget_command("rust"), Some("winget install --id Rustlang.Rustup -e --source winget"));
    assert_eq!(
        winget_command("msvc"),
        Some(
            "winget install --id Microsoft.VisualStudio.2022.BuildTools -e --source winget --override \"--quiet --wait --add Microsoft.VisualStudio.Workload.VCTools --includeRecommended\""
        )
    );
    for bad in ["", "cargo", "Git", "git ", "winget install --id Evil", "git; calc"] {
        assert_eq!(winget_command(bad), None, "{bad:?}");
        assert!(winget_console(bad).is_none(), "{bad:?}");
    }
    // the window: powershell, kept open, the fixed command as one argument (never spawned here)
    for id in ["git", "rust", "msvc"] {
        let c = winget_console(id).unwrap();
        assert_eq!(c.get_program(), "powershell.exe");
        let args: Vec<_> = c.get_args().map(|a| a.to_string_lossy().into_owned()).collect();
        assert_eq!(args, ["-NoLogo", "-NoProfile", "-NoExit", "-Command", winget_command(id).unwrap()]);
    }
    // the Source card shows the same commands (ui/source.js PREREQS)
    let ui = fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("ui").join("source.js")).unwrap();
    for id in ["git", "rust", "msvc"] {
        assert!(ui.contains(&format!("'{}'", winget_command(id).unwrap())), "ui/source.js lacks the {id} command");
    }
}

#[test]
fn tool_versions_are_parsed() {
    assert_eq!(parse_tool_version("git version 2.47.1.windows.1\n").as_deref(), Some("2.47.1"));
    assert_eq!(parse_tool_version("git version 2.45.0").as_deref(), Some("2.45.0"));
    assert_eq!(parse_tool_version("cargo 1.92.0 (ded4fd5f1 2025-11-08)\n").as_deref(), Some("1.92.0"));
    assert_eq!(parse_tool_version("cargo 1.94.0-nightly (abc 2026-01-01)").as_deref(), Some("1.94.0-nightly"));
    assert_eq!(parse_tool_version(""), None);
    assert_eq!(parse_tool_version("no version here"), None);
}

#[cfg(windows)]
#[test]
fn path_values_merge_and_tools_are_found() {
    let root = tmp("pathsearch");
    let (a, b, c) = (root.join("a"), root.join("b dir"), root.join("c"));
    for d in [&a, &b, &c] {
        fs::create_dir_all(d).unwrap();
    }
    fs::write(b.join("git.exe"), "").unwrap();
    fs::write(c.join("git.exe"), "").unwrap();
    fs::write(c.join("cargo.exe"), "").unwrap();
    let (sa, sb, sc) = (a.display().to_string(), b.display().to_string(), c.display().to_string());
    // split: blanks, quotes and empty entries; merge: each folder once (case, trailing \)
    assert_eq!(split_path(&format!(" {sa} ;;\"{sb}\";")), vec![a.clone(), b.clone()]);
    let process = format!("{sa};{}\\", sb.to_uppercase());
    let merged = merge_paths(&[&process, &format!("{sb};{sc}"), "", &sa]);
    assert_eq!(merged.len(), 3, "{merged:?}");
    assert_eq!(merged[2], c);
    // the first folder that holds the tool wins; a tool only in the registry PATH is found
    assert!(same_path_dir(&merged[1], &b), "{merged:?}");
    assert_eq!(find_tool(&merged, "git.exe"), Some(merged[1].join("git.exe")));
    assert_eq!(find_tool(&merged, "cargo.exe"), Some(c.join("cargo.exe")));
    assert_eq!(find_tool(&split_path(&sa), "cargo.exe"), None);
    assert_eq!(find_tool(&[], "git.exe"), None);
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn winget_is_found_on_path_or_as_the_app_alias() {
    let root = tmp("winget");
    let (bin, local, empty) = (root.join("bin"), root.join("local"), root.join("empty"));
    let apps = local.join("Microsoft").join("WindowsApps");
    for d in [&bin, &apps, &empty] {
        fs::create_dir_all(d).unwrap();
    }
    assert!(!winget_in(std::slice::from_ref(&bin), None));
    assert!(!winget_in(std::slice::from_ref(&bin), Some(&local)));
    assert!(!winget_in(&[], Some(&empty)));
    fs::write(apps.join("winget.exe"), "").unwrap();
    assert!(winget_in(&[], Some(&local)), "the WindowsApps alias");
    assert!(!winget_in(std::slice::from_ref(&bin), Some(&empty)));
    fs::write(bin.join("winget.exe"), "").unwrap();
    assert!(winget_in(&[empty.clone(), bin.clone()], None), "on the PATH");
    let _ = fs::remove_dir_all(&root);
}

// ---------------------------------------------------------------- git locale

/// Real git that records every command, tagging the C-locale ones.
struct LocaleRecording {
    calls: RefCell<Vec<(bool, Vec<String>)>>,
}

impl Git for LocaleRecording {
    fn run(&self, dir: &Path, args: &[&str]) -> Result<String, String> {
        self.calls.borrow_mut().push((false, args.iter().map(|a| a.to_string()).collect()));
        SystemGit.run(dir, args)
    }

    fn run_c(&self, dir: &Path, args: &[&str]) -> Result<String, String> {
        self.calls.borrow_mut().push((true, args.iter().map(|a| a.to_string()).collect()));
        SystemGit.run(dir, args)
    }
}

/// Whether a git call's result can be read whatever language git speaks: run in the C locale,
/// or a command whose output is plumbing or a porcelain/explicit format, or one whose output is
/// never read (only its success).
fn locale_proof(c_locale: bool, args: &[String]) -> bool {
    if c_locale {
        return true;
    }
    // skip `-c name=value` pairs and global options
    let mut rest = args.iter().map(String::as_str).peekable();
    while let Some(a) = rest.peek() {
        if *a == "-c" {
            rest.next();
            rest.next();
        } else if a.starts_with("--") && *a != "--version" {
            rest.next();
        } else {
            break;
        }
    }
    let cmd = rest.next().unwrap_or("");
    let tail: Vec<&str> = rest.collect();
    match cmd {
        // plumbing: machine-readable output
        "rev-parse" | "symbolic-ref" | "merge-base" | "ls-remote" | "rev-list" | "update-ref" | "config" | "remote" | "--version" => true,
        "status" => tail.contains(&"--porcelain"),
        "log" | "for-each-ref" => tail.iter().any(|a| a.starts_with("--format=")),
        // actions: only their success is read; their messages are shown, never parsed
        "fetch" | "clone" | "checkout" | "merge" => true,
        _ => false,
    }
}

#[test]
fn git_calls_that_are_parsed_are_locale_proof() {
    local_repos();
    let (root, remote) = remote("locale");
    let w = work(&root, &remote);
    let git = LocaleRecording { calls: RefCell::new(Vec::new()) };
    prepare("en", &git, &plan_for(&w, &remote, &["fix", "bad", "old"]), None, &|_| {}).unwrap();
    let mut managed = plan_for(&root.join("managed"), &remote, &[]);
    managed.managed = true;
    prepare("en", &git, &managed, None, &|_| {}).unwrap();
    // a managed folder that exists: its HEAD check reads git's error text, in the C locale
    prepare("en", &git, &managed, None, &|_| {}).unwrap();
    let r = remote.to_string_lossy().into_owned();
    list_branches("en", &git, &r).unwrap();
    remote_tip("en", &git, &r, "fix").unwrap();
    let calls = git.calls.borrow();
    assert!(calls.len() > 20, "{calls:?}");
    for (c, args) in calls.iter() {
        assert!(locale_proof(*c, args), "git {args:?} is read but depends on git's language");
    }
    assert!(
        calls.iter().any(|(c, a)| *c && a.join(" ") == "rev-parse --verify HEAD"),
        "the managed HEAD check runs in the C locale: {calls:?}"
    );
    assert!(!locale_proof(false, &["branch".to_string(), "-vv".to_string()]));
    assert!(!locale_proof(false, &["status".to_string()]));
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn git_children_get_the_locale() {
    use crate::source::git_locale;
    assert_eq!(git_locale("de"), "de_DE.UTF-8");
    assert_eq!(git_locale("fr"), "fr_FR.UTF-8");
    assert_eq!(git_locale("es"), "es_ES.UTF-8");
    assert_eq!(git_locale("pt-BR"), "pt_BR.UTF-8");
    assert_eq!(git_locale("de-CH"), "de_CH.UTF-8");
    assert_eq!(git_locale("en"), "en_US.UTF-8");
    assert_eq!(git_locale("xx"), "en_US.UTF-8");
    let envs = |locale: &str| -> BTreeMap<String, String> {
        crate::source::git_command_for_test(Path::new("."), &["status"], locale)
            .get_envs()
            .filter_map(|(k, v)| Some((k.to_string_lossy().into_owned(), v?.to_string_lossy().into_owned())))
            .collect()
    };
    for locale in ["de_DE.UTF-8", "C"] {
        let e = envs(locale);
        for var in ["LANG", "LC_ALL", "LANGUAGE"] {
            assert_eq!(e.get(var).map(String::as_str), Some(locale), "{var}");
        }
    }
    // the UI-language git still works (and answers plumbing the same)
    let ui = crate::source::UiGit("de");
    assert_eq!(ui.run(Path::new("."), &["rev-parse", "--is-inside-work-tree"]).unwrap(), "true");
}

// ---------------------------------------------------------------- cancel (final review I5)

#[test]
fn cancel_stops_clone_and_fetch() {
    local_repos();
    let (root, remote) = remote("cancel");
    let cancel = AtomicBool::new(true);
    let cancelled = cancelled_text("en");
    // the managed clone: nothing is left behind
    let dir = root.join("build").join("abc");
    let mut p = plan_for(&dir, &remote, &[]);
    p.managed = true;
    assert_eq!(prepare_cancellable("en", &SystemGit, &p, None, &|_| {}, &cancel).unwrap_err(), cancelled);
    assert!(!dir.exists() && !sibling(&dir, ".partial").exists());
    // a picked folder: the fetch stops before HEAD moves
    let w = work(&root, &remote);
    let before = head(&w);
    let e = prepare_cancellable("en", &SystemGit, &plan_for(&w, &remote, &["fix"]), None, &|_| {}, &cancel).unwrap_err();
    assert_eq!(e, cancelled);
    assert_eq!(head(&w), before);
    let _ = fs::remove_dir_all(&root);
}

#[cfg(windows)]
#[test]
fn a_stalled_network_command_is_killed_by_cancel() {
    // a "remote" that never answers: git's ext transport runs a command that only sleeps
    let cancel = std::sync::Arc::new(AtomicBool::new(false));
    let c = cancel.clone();
    let stopper = std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(1500));
        c.store(true, Ordering::SeqCst);
    });
    let started = Instant::now();
    let r = SystemGit.run_net(
        &std::env::temp_dir(),
        &["-c", "protocol.ext.allow=always", "ls-remote", "--", "ext::powershell -NoProfile -Command Start-Sleep% 60"],
        &cancel,
    );
    stopper.join().unwrap();
    assert_eq!(r, Err(crate::source::NET_CANCELLED.to_string()));
    assert!(started.elapsed() < Duration::from_secs(20), "{:?}", started.elapsed());
}

#[test]
fn network_git_has_a_low_speed_limit() {
    let cmd = crate::source::git_command_for_test(Path::new("."), &["fetch"], "C");
    let args: Vec<String> = cmd.get_args().map(|a| a.to_string_lossy().into_owned()).collect();
    assert!(args.windows(2).any(|w| w == ["-c", "http.lowSpeedLimit=1000"]), "{args:?}");
    assert!(args.windows(2).any(|w| w == ["-c", "http.lowSpeedTime=60"]), "{args:?}");
}
