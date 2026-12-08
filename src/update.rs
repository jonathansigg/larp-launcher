//! The update check that follows the source: in Release mode the newest release of the line
//! that is newer than the installed one, in Branch mode whether the built branch or one of the
//! merged extra branches moved on since the last build. The network and git are passed in, so
//! the decisions run offline in tests.

use crate::build;
use crate::i18n::trf;
use crate::releases::{newer_than, Release};
use crate::source::{tips_from_merge, Git, LocalBuild, Source};
use serde::Serialize;
use std::path::Path;

/// UI key: the branch check starts after the first build by the launcher.
pub const NOTE_AFTER_FIRST_BUILD: &str = "update.after_first_build";
/// UI key: the installed release is not known, so the newest one is offered.
pub const NOTE_INSTALLED_UNKNOWN: &str = "update.installed_unknown";
/// UI key: the branch moved on, but its new commits could not be listed.
pub const NOTE_COMMITS_UNKNOWN: &str = "update.commits_unknown";

/// Most commit lines a branch check lists.
const MAX_COMMITS: usize = 100;

/// The check's own ref in the build folder, deleted again right after use. The check never
/// writes FETCH_HEAD, a branch or HEAD, which are what a build's `prepare` reads, so a check
/// and a build in the same folder cannot mix up their tips.
const CHECK_REF: &str = "refs/larp-launcher/check";

#[derive(Serialize, Debug, Clone, Copy, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum UpdateKind {
    Release,
    Branch,
    Unknown,
}

#[derive(Serialize, Debug, Clone, PartialEq, Eq)]
pub struct UpdateInfo {
    pub kind: UpdateKind,
    /// Release mode: the newest newer release, None when up to date.
    pub newer_tag: Option<String>,
    /// Branch mode: `<short hash> <subject>` of each new commit on the branch, newest first.
    pub commits: Vec<String>,
    /// Branch mode: the extra branches whose tip moved since the build.
    pub extras_changed: Vec<String>,
    /// A UI i18n key with more to say (`update.*`).
    pub note: Option<String>,
}

impl UpdateInfo {
    fn new(kind: UpdateKind) -> UpdateInfo {
        UpdateInfo { kind, newer_tag: None, commits: Vec::new(), extras_changed: Vec::new(), note: None }
    }

    fn unknown() -> UpdateInfo {
        UpdateInfo { note: Some(NOTE_AFTER_FIRST_BUILD.into()), ..UpdateInfo::new(UpdateKind::Unknown) }
    }
}

/// Release mode: the newest release in `visible` newer than `installed`. Without a known
/// installed release, the newest one is offered with a note.
pub fn release_check(installed: Option<&str>, visible: &[&Release]) -> UpdateInfo {
    let mut info = UpdateInfo::new(UpdateKind::Release);
    match installed {
        Some(tag) => info.newer_tag = newer_than(tag, visible).map(|r| r.tag.clone()),
        None => {
            info.newer_tag = visible.first().map(|r| r.tag.clone());
            info.note = Some(NOTE_INSTALLED_UNKNOWN.into());
        }
    }
    info
}

/// Whether two commit ids name the same commit (one may be abbreviated, at least 7 hex).
fn same_commit(a: &str, b: &str) -> bool {
    let (a, b) = (a.trim().to_ascii_lowercase(), b.trim().to_ascii_lowercase());
    let hex = |s: &str| s.len() >= 7 && s.chars().all(|c| c.is_ascii_hexdigit());
    hex(&a) && hex(&b) && (a.starts_with(&b) || b.starts_with(&a))
}

fn is_hex_id(s: &str) -> bool {
    s.len() >= 7 && s.chars().all(|c| c.is_ascii_hexdigit())
}

/// Branch mode. `local`: the install's BUILD-LOCAL.txt; `build_dir`: the build folder, where
/// the new commits are fetched and listed.
/// - With the tips recorded by a launcher build (`Base:`/`Extra:`), compares them with the
///   remote tips (`git ls-remote`).
/// - With the old script's BUILD-LOCAL.txt, takes the tips from the merge parents of the built
///   commit (base first, then the extras in the source's order); when it is no merge, or there
///   is no BUILD-LOCAL.txt, the answer is `unknown` with the note `update.after_first_build`.
///
/// When the base moved, the new commits come from `git log <base>..<fetched tip>` in the build
/// folder after a fetch into the private `CHECK_REF` (FETCH_HEAD, branches and HEAD stay as
/// they are); when that fails, they stay empty with the note `update.commits_unknown`. Err when the remote cannot be asked or the branch is gone.
pub fn branch_check(
    lang: &str,
    git: &dyn Git,
    src: &Source,
    local: Option<&LocalBuild>,
    build_dir: &Path,
) -> Result<UpdateInfo, String> {
    let Some(local) = local else { return Ok(UpdateInfo::unknown()) };
    // (repo, branch, tip) of each extra the build merged
    let (base, extras): (String, Vec<(String, String, String)>) = match &local.base {
        Some(b) => (b.clone(), local.extras.clone()),
        None => match tips_from_merge(git, build_dir, &local.short) {
            Some((b, tips)) => (
                b,
                src.extras.iter().zip(tips).map(|(x, t)| (x.repo.clone(), x.branch.clone(), t)).collect(),
            ),
            None => return Ok(UpdateInfo::unknown()),
        },
    };
    if !is_hex_id(&base) {
        return Ok(UpdateInfo::unknown());
    }
    let tip = build::remote_tip(lang, git, &src.repo, &src.branch)?
        .ok_or_else(|| trf(lang, "err.branch_missing", &[("branch", &src.branch)]))?;
    let mut info = UpdateInfo::new(UpdateKind::Branch);
    if !same_commit(&tip, &base) {
        info.commits = new_commits(lang, git, src, &base, build_dir).unwrap_or_default();
        if info.commits.is_empty() {
            info.note = Some(NOTE_COMMITS_UNKNOWN.into());
        }
    }
    for (repo, branch, old) in extras {
        if let Ok(Some(now)) = build::remote_tip(lang, git, &repo, &branch) {
            if !same_commit(&now, &old) {
                info.extras_changed.push(branch);
            }
        }
    }
    Ok(info)
}

/// The commits on the source's branch after `base`: fetched into `CHECK_REF` of `build_dir`
/// (without writing FETCH_HEAD), listed with `git log`, then the ref is deleted. The branch
/// name was checked by `remote_tip` before.
fn new_commits(lang: &str, git: &dyn Git, src: &Source, base: &str, build_dir: &Path) -> Result<Vec<String>, String> {
    if !build_dir.is_dir() {
        return Err(String::new());
    }
    let repo = build::checked_repo(lang, &src.repo)?;
    let spec = format!("+refs/heads/{}:{CHECK_REF}", src.branch);
    let fetched = git.run(build_dir, &["fetch", "--quiet", "--no-tags", "--no-write-fetch-head", "--", &repo, &spec]);
    let listed = fetched.and_then(|_| {
        let tip = git.run(build_dir, &["rev-parse", "--verify", &format!("{CHECK_REF}^{{commit}}")])?;
        let max = format!("--max-count={MAX_COMMITS}");
        let range = format!("{base}..{tip}");
        git.run(build_dir, &["log", &max, "--format=%h %s", &range, "--"])
    });
    let _ = git.run(build_dir, &["update-ref", "-d", CHECK_REF]);
    Ok(listed?.lines().map(str::trim).filter(|l| !l.is_empty()).map(String::from).collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::releases::{parse_releases, visible};
    use crate::source::{Extra, Line, Mode};
    use std::cell::RefCell;
    use std::collections::HashMap;
    use std::path::PathBuf;

    const REPO: &str = "https://github.com/larpcity/larp";
    const FORK: &str = "https://github.com/jonathansigg/larp";

    /// Canned git answers by the joined arguments; unknown commands fail. Records the calls.
    struct FakeGit {
        answers: HashMap<String, String>,
        calls: RefCell<Vec<String>>,
    }

    impl FakeGit {
        fn new(answers: &[(&str, &str)]) -> FakeGit {
            FakeGit {
                answers: answers.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect(),
                calls: RefCell::new(Vec::new()),
            }
        }
    }

    impl Git for FakeGit {
        fn run(&self, _dir: &Path, args: &[&str]) -> Result<String, String> {
            let key = args.join(" ");
            self.calls.borrow_mut().push(key.clone());
            self.answers.get(&key).cloned().ok_or_else(|| format!("fatal: unexpected {key}"))
        }
    }

    fn temp(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("larp-launcher-update-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    fn branch_source() -> Source {
        Source {
            mode: Mode::Branch,
            extras: vec![Extra { repo: FORK.into(), branch: "fix/x".into() }],
            ..Source::default()
        }
    }

    fn ls(repo: &str, branch: &str) -> String {
        format!("ls-remote --heads -- {repo} refs/heads/{branch}")
    }

    #[test]
    fn branch_check_unknown_without_tips() {
        let dir = temp("unknown");
        // an old-script BUILD-LOCAL.txt: no Base line; its commit has a single parent
        let local = LocalBuild { short: "122f313".into(), subject: "fix".into(), ..Default::default() };
        let git = FakeGit::new(&[("rev-list --parents -n1 122f313", &format!("{} {}", "1".repeat(40), "2".repeat(40)))]);
        let info = branch_check("en", &git, &branch_source(), Some(&local), &dir).unwrap();
        assert_eq!(info.kind, UpdateKind::Unknown);
        assert_eq!(info.note.as_deref(), Some(NOTE_AFTER_FIRST_BUILD));
        assert!(!git.calls.borrow().iter().any(|c| c.starts_with("ls-remote")), "no network for an unknown base");
        // no BUILD-LOCAL.txt at all
        let info = branch_check("en", &FakeGit::new(&[]), &branch_source(), None, &dir).unwrap();
        assert_eq!(info.kind, UpdateKind::Unknown);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn branch_check_detects_new_base() {
        let dir = temp("newbase");
        let (base, tip, fix) = ("b".repeat(40), "c".repeat(40), "e".repeat(40));
        let local = LocalBuild {
            short: "abc1234".into(),
            base: Some(base.clone()),
            extras: vec![(FORK.into(), "fix/x".into(), fix.clone())],
            ..Default::default()
        };
        let log = format!("log --max-count=100 --format=%h %s {base}..{tip} --");
        let answers = [
            (ls(REPO, "main"), format!("{tip}	refs/heads/main")),
            (ls(FORK, "fix/x"), format!("{fix}	refs/heads/fix/x")),
            (format!("fetch --quiet --no-tags --no-write-fetch-head -- {REPO} +refs/heads/main:{CHECK_REF}"), String::new()),
            (format!("rev-parse --verify {CHECK_REF}^{{commit}}"), tip.clone()),
            (log, "ccccccc newer
ddddddd new
".into()),
            (format!("update-ref -d {CHECK_REF}"), String::new()),
        ];
        let refs: Vec<(&str, &str)> = answers.iter().map(|(k, v)| (k.as_str(), v.as_str())).collect();
        let git = FakeGit::new(&refs);
        let info = branch_check("en", &git, &branch_source(), Some(&local), &dir).unwrap();
        assert_eq!(info.kind, UpdateKind::Branch);
        assert_eq!(info.commits, vec!["ccccccc newer".to_string(), "ddddddd new".to_string()]);
        // nothing a build reads: no FETCH_HEAD, branch or HEAD; the private ref is removed again
        let calls = git.calls.borrow();
        assert!(calls.iter().all(|c| !c.contains("FETCH_HEAD") && !c.contains("refs/heads/main:refs/heads")), "{calls:?}");
        let pos = |prefix: &str| calls.iter().position(|c| c.starts_with(prefix)).unwrap_or_else(|| panic!("{prefix}: {calls:?}"));
        assert!(pos("fetch") < pos("log") && pos("log") < pos(&format!("update-ref -d {CHECK_REF}")));
        drop(calls);
        assert!(info.extras_changed.is_empty(), "the extra did not move");
        assert_eq!(info.note, None);

        // up to date: the remote tip is the base; only the extra moved
        let answers = [
            (ls(REPO, "main"), format!("{base}\trefs/heads/main")),
            (ls(FORK, "fix/x"), format!("{}\trefs/heads/fix/x", "f".repeat(40))),
        ];
        let refs: Vec<(&str, &str)> = answers.iter().map(|(k, v)| (k.as_str(), v.as_str())).collect();
        let git = FakeGit::new(&refs);
        let info = branch_check("en", &git, &branch_source(), Some(&local), &dir).unwrap();
        assert!(info.commits.is_empty() && info.note.is_none());
        assert_eq!(info.extras_changed, vec!["fix/x".to_string()]);
        assert!(!git.calls.borrow().iter().any(|c| c.starts_with("fetch")), "no fetch when the base did not move");

        // the base moved but the fetch fails: still an update, without commit lines
        let answers = [(ls(REPO, "main"), format!("{tip}\trefs/heads/main"))];
        let refs: Vec<(&str, &str)> = answers.iter().map(|(k, v)| (k.as_str(), v.as_str())).collect();
        let info = branch_check("en", &FakeGit::new(&refs), &branch_source(), Some(&local), &dir).unwrap();
        assert_eq!(info.kind, UpdateKind::Branch);
        assert!(info.commits.is_empty());
        assert_eq!(info.note.as_deref(), Some(NOTE_COMMITS_UNKNOWN));

        // the branch is gone on the remote
        let git = FakeGit::new(&[(ls(REPO, "main").as_str(), "")]);
        assert!(branch_check("en", &git, &branch_source(), Some(&local), &dir).unwrap_err().contains("main"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn branch_check_takes_old_tips_from_the_merge_parents() {
        let dir = temp("parents");
        let (base, fix) = ("1".repeat(40), "2".repeat(40));
        let local = LocalBuild { short: "122f313".into(), ..Default::default() };
        let parents = format!("{} {base} {fix}", "9".repeat(40));
        let answers = [
            ("rev-list --parents -n1 122f313".to_string(), parents),
            (ls(REPO, "main"), format!("{base}\trefs/heads/main")),
            (ls(FORK, "fix/x"), format!("{}\trefs/heads/fix/x", "3".repeat(40))),
        ];
        let refs: Vec<(&str, &str)> = answers.iter().map(|(k, v)| (k.as_str(), v.as_str())).collect();
        let info = branch_check("en", &FakeGit::new(&refs), &branch_source(), Some(&local), &dir).unwrap();
        assert_eq!(info.kind, UpdateKind::Branch);
        assert!(info.commits.is_empty());
        assert_eq!(info.extras_changed, vec!["fix/x".to_string()]);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn release_check_newer() {
        let rs = parse_releases(include_str!("../tests/fixtures/releases-larpcity.json"));
        let nv = visible(&rs, Line::Nvidia, false);
        let info = release_check(Some("v1.2.3"), &nv);
        assert_eq!((info.kind, info.newer_tag.as_deref(), info.note), (UpdateKind::Release, Some("v1.2.4"), None));
        assert_eq!(release_check(Some("v1.2.4"), &nv).newer_tag, None);
        let amd = visible(&rs, Line::Amd, false);
        assert_eq!(release_check(Some("v1.2.3-amd.2"), &amd).newer_tag.as_deref(), Some("v1.2.4-amd"));
        // unknown installed release: the newest, with a note
        let info = release_check(None, &nv);
        assert_eq!(info.newer_tag.as_deref(), Some("v1.2.4"));
        assert_eq!(info.note.as_deref(), Some(NOTE_INSTALLED_UNKNOWN));
        assert_eq!(serde_json::to_value(&info).unwrap()["kind"], "release");
    }

    #[test]
    fn note_keys_exist_in_the_ui_in_every_language() {
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("ui").join("i18n.js");
        let text = std::fs::read_to_string(path).unwrap();
        for key in [NOTE_AFTER_FIRST_BUILD, NOTE_INSTALLED_UNKNOWN, NOTE_COMMITS_UNKNOWN] {
            assert_eq!(text.matches(&format!("    \"{key}\":")).count(), crate::i18n::LANGS.len(), "{key}");
        }
    }
}

/// With real git in temp folders: the check leaves nothing a build's `prepare` reads.
#[cfg(test)]
mod real_git_tests {
    use super::*;
    use crate::source::{Extra, SystemGit};
    use std::fs;
    use std::path::PathBuf;

    fn sh(dir: &Path, args: &[&str]) -> String {
        let mut all = vec![
            "-c", "user.name=test", "-c", "user.email=test@localhost",
            "-c", "commit.gpgsign=false", "-c", "init.defaultBranch=main", "-c", "core.autocrlf=false",
        ];
        all.extend_from_slice(args);
        SystemGit.run(dir, &all).unwrap_or_else(|e| panic!("git {args:?}: {e}"))
    }

    fn commit(dir: &Path, file: &str, msg: &str) {
        fs::write(dir.join(file), msg).unwrap();
        sh(dir, &["add", "."]);
        sh(dir, &["commit", "-qm", msg]);
    }

    #[test]
    fn check_never_writes_what_a_build_reads() {
        crate::build::hooks::LOCAL_REPOS.with(|c| c.set(true));
        let root = std::env::temp_dir().join(format!("larp-launcher-update-real-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(&root).unwrap();
        let (remote, seed, work) = (root.join("remote.git"), root.join("seed"), root.join("work"));
        sh(&root, &["init", "-q", "--bare", &remote.to_string_lossy()]);
        sh(&root, &["init", "-q", &seed.to_string_lossy()]);
        commit(&seed, "a.txt", "one");
        sh(&seed, &["branch", "fix"]);
        sh(&seed, &["push", "-q", &remote.to_string_lossy(), "main", "fix"]);
        sh(&root, &["clone", "-q", &remote.to_string_lossy(), &work.to_string_lossy()]);
        let base = sh(&work, &["rev-parse", "HEAD"]);
        // the remote moves on after the build
        commit(&seed, "b.txt", "two");
        sh(&seed, &["push", "-q", &remote.to_string_lossy(), "main"]);

        // what a running prepare would have in the folder right now
        let fetch_head = PathBuf::from(sh(&work, &["rev-parse", "--absolute-git-dir"])).join("FETCH_HEAD");
        fs::write(&fetch_head, format!("{base}\t\tbranch 'fix' of x\n")).unwrap();
        let refs_before = sh(&work, &["for-each-ref"]);
        let head_before = sh(&work, &["rev-parse", "HEAD"]);

        let repo = remote.to_string_lossy().into_owned();
        let src = Source {
            repo: repo.clone(),
            branch: "main".into(),
            extras: vec![Extra { repo: repo.clone(), branch: "fix".into() }],
            ..Source::default()
        };
        let local = LocalBuild { short: base[..7].into(), base: Some(base.clone()), ..Default::default() };
        let info = branch_check("en", &SystemGit, &src, Some(&local), &work).unwrap();
        assert_eq!(info.kind, UpdateKind::Branch);
        assert_eq!(info.commits.len(), 1, "{:?}", info.commits);
        assert!(info.commits[0].ends_with(" two"), "{:?}", info.commits);

        assert_eq!(fs::read_to_string(&fetch_head).unwrap(), format!("{base}\t\tbranch 'fix' of x\n"), "FETCH_HEAD untouched");
        assert_eq!(sh(&work, &["for-each-ref"]), refs_before, "no ref left or changed");
        assert_eq!(sh(&work, &["rev-parse", "HEAD"]), head_before);
        let _ = fs::remove_dir_all(&root);
    }
}
