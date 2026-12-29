//! Building and starting with made-up programs, in temp folders only.

use super::*;
use crate::lmb_linux::tests::put_program;
use std::cell::RefCell;

fn tmp(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("larp-launcher-lmb-tools-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&d);
    fs::create_dir_all(&d).unwrap();
    d
}

const COMMIT: &str = "1111111111111111111111111111111111111111";

/// Answers like git for a repository with the tag v0.9.1; a clone only makes the folders.
struct FakeGit {
    calls: RefCell<Vec<String>>,
    head: &'static str,
}

impl FakeGit {
    fn new(head: &'static str) -> FakeGit {
        FakeGit { calls: RefCell::default(), head }
    }

    fn called(&self, step: &str) -> bool {
        self.calls.borrow().iter().any(|c| c.contains(step))
    }
}

impl Git for FakeGit {
    fn run(&self, dir: &Path, args: &[&str]) -> Result<String, String> {
        self.calls.borrow_mut().push(args.join(" "));
        if args[0] == "ls-remote" {
            return Ok(format!("{}\trefs/tags/v0.9.1\n{COMMIT}\trefs/tags/v0.9.1^{{}}", "2".repeat(40)));
        }
        if args.contains(&"clone") {
            fs::create_dir_all(Path::new(args[args.len() - 1]).join(".git")).unwrap();
        }
        if args[0] == "submodule" {
            assert!(dir.join(".git").is_dir() && args.ends_with(&["--", LIBDEFLATE]));
        }
        Ok(if args[0] == "rev-parse" { self.head.into() } else { String::new() })
    }
}

/// Makes the program its `--manifest-path` names; `$0.fail` stops it at larp-baker.
const FAKE_CARGO: &str = r#"#!/bin/sh
set -eu
echo "$PWD $*" >> "$0.log"
tool=$(basename "$(dirname "$5")")
[ "$tool" != larp-baker ] || [ ! -e "$0.fail" ] || exit 101
mkdir -p "$7/release"
echo "$tool" > "$7/release/$tool"
chmod +x "$7/release/$tool"
"#;

fn build(git: &FakeGit, base: &Path, version: &str, cancel: bool) -> Result<PathBuf, String> {
    let cancel = AtomicBool::new(cancel);
    let run = Run { lang: "en", cancel: &cancel, on_line: &|_| {}, cancellable: &|_| {}, proc: Path::new("/proc") };
    // the shell's own programs for the fake cargo
    let dirs = [base.join("bin"), "/usr/bin".into(), "/bin".into()];
    tools_in(&run, git, &base.join("lmb"), "https://example.org/x", version, &dirs)
}

#[test]
fn the_tools_are_built_once_from_the_tag_of_the_release() {
    let t = tmp("build");
    for (name, text) in [("git", ""), ("cc", ""), ("cargo", FAKE_CARGO)] {
        put_program(&t.join("bin").join(name), text);
    }
    for old in ["lmb/tools/0.9.0", "lmb/src-0.9.0", "lmb/pfx"] {
        fs::create_dir_all(t.join(old)).unwrap();
    }
    // stopped halfway: nothing passes for finished tools, and the source is used again
    fs::write(t.join("bin/cargo.fail"), "").unwrap();
    let git = FakeGit::new(COMMIT);
    assert_eq!(build(&git, &t, "0.9.1", false), Err(trf("en", "err.cargo_failed", &[("code", "101")])));
    assert!(!t.join("lmb/tools/0.9.1").exists() && git.called("--branch v0.9.1 --") && git.called("submodule"));
    fs::remove_file(t.join("bin/cargo.fail")).unwrap();
    let git = FakeGit::new(COMMIT);
    let dest = build(&git, &t, "0.9.1", false).unwrap();
    assert!(!git.called("clone"));
    assert_eq!(dest, t.join("lmb/tools/0.9.1"));
    assert!(TOOLS.iter().all(|n| is_program(&dest.join(n))));
    let src = t.join("lmb/src-0.9.1");
    let log = fs::read_to_string(t.join("bin/cargo.log")).unwrap();
    let s = src.display();
    let first =
        format!("{s} build --release --locked --manifest-path {s}/tools/larp-convert/Cargo.toml --target-dir {s}/target/larp-convert");
    assert_eq!(log.lines().next(), Some(first.as_str()));
    assert!(!src.exists() && !t.join("lmb/tools/0.9.0").exists() && !t.join("lmb/src-0.9.0").exists(), "tidied");
    assert!(t.join("lmb/pfx").exists());
    // there already
    let git = FakeGit::new(COMMIT);
    assert_eq!(build(&git, &t, "0.9.1", false), Ok(dest));
    assert!(git.calls.borrow().is_empty());
    let _ = fs::remove_dir_all(&t);
}

#[test]
fn a_wrong_source_is_not_built() {
    let t = tmp("wrong");
    assert!(build(&FakeGit::new(COMMIT), &t, "0.9.1", false).unwrap_err().contains("cargo"), "programs are missing");
    for name in ["git", "cc", "cargo"] {
        put_program(&t.join("bin").join(name), FAKE_CARGO);
    }
    // a branch of the tag's name, no such tag, not a version, cancelled
    assert!(build(&FakeGit::new("3333333333333333333333333333333333333333"), &t, "0.9.1", false).is_err());
    assert!(build(&FakeGit::new(COMMIT), &t, "0.9.2", false).unwrap_err().contains("no tag v0.9.2"));
    assert!(build(&FakeGit::new(COMMIT), &t, "../x", false).is_err());
    assert_eq!(build(&FakeGit::new(COMMIT), &t, "0.9.1", true), Err(tr("en", "err.lmb_cancelled").to_string()));
    assert!(!t.join("bin/cargo.log").exists());
    let _ = fs::remove_dir_all(&t);
}

#[test]
fn a_branch_built_here_brings_its_own_tools() {
    let t = tmp("branch");
    for name in ["git", "cc", "cargo"] {
        put_program(&t.join("bin").join(name), FAKE_CARGO);
    }
    let version = crate::lmb_dir::version("0.9.1", "abc1234");
    // no release has that tag
    assert_eq!(build(&FakeGit::new(COMMIT), &t, &version, false), Err(tr("en", "err.lmb_build_again").to_string()));
    let (cancel, clone, all) = (AtomicBool::new(false), t.join("clone"), t.join("lmb/tools"));
    fs::create_dir_all(&clone).unwrap();
    let run = Run { lang: "en", cancel: &cancel, on_line: &|_| {}, cancellable: &|_| {}, proc: Path::new("/proc") };
    let made = build_tools(&run, &clone, &all, &version, &[t.join("bin"), "/usr/bin".into(), "/bin".into()]).unwrap();
    assert_eq!(build(&FakeGit::new(COMMIT), &t, &version, false), Ok(made));
    assert!(clone.is_dir(), "the clone stays for the next build");
    let _ = fs::remove_dir_all(&t);
}

/// Downloads and builds the real tools (some minutes): `cargo test -- --ignored live_tools`.
#[test]
#[ignore]
fn live_tools_of_the_first_supported_release() {
    let t = tmp("live");
    let cancel = AtomicBool::new(false);
    let run = Run { lang: "en", cancel: &cancel, on_line: &|l| println!("{l}"), cancellable: &|_| {}, proc: Path::new("/proc") };
    let repo = format!("https://github.com/{}/{}", crate::lmb_dir::OWNER, crate::lmb_dir::REPO);
    let dest = tools_in(&run, &crate::source::SystemGit, &t, &repo, "0.9.1", &program_dirs()).unwrap();
    for tool in TOOLS {
        assert!(Command::new(dest.join(tool)).arg("--help").output().unwrap().status.success(), "{tool}");
    }
    let _ = fs::remove_dir_all(&t);
}

#[test]
fn paths_inside_wine() {
    let of = |v: &str| unix_path(v, Path::new("/pfx"));
    assert_eq!(of(r"Z:\home\me\x"), Path::new("/home/me/x"));
    assert_eq!(of(r"c:\users\me"), Path::new("/pfx/drive_c/users/me"));
    assert_eq!(of(r"E:\Saves"), Path::new("/pfx/dosdevices/e:/Saves"));
    assert_eq!((of(r"..\saves"), of("/mnt/x")), (PathBuf::from("../saves"), PathBuf::from("/mnt/x")));
}

#[test]
fn proton_starts_the_right_program() {
    let t = tmp("start");
    let umu = t.join("umu-run");
    put_program(
        &umu,
        "#!/bin/sh\necho \"$*|$WINEPREFIX|${WAYLAND_DISPLAY-unset}|$PWD\"\n[ ! -e fail ] || { echo no Proton >&2; exit 3; }\n",
    );
    let dir = t.join("lmb");
    fs::create_dir(&dir).unwrap();
    let start = |play, zen5| {
        let (tx, rx) = std::sync::mpsc::channel();
        let r =
            start_with("en", command(&umu, &dir, &t.join("pfx"), None, play, zen5, &crate::lmb_settings::hdr_on), &t, &dir, move |_| {
                let _ = tx.send(());
            });
        assert!(rx.recv().is_ok(), "it says that it ended");
        (r, fs::read_to_string(t.join("start.log")).unwrap())
    };
    let (d, p) = (dir.display(), t.join("pfx"));
    let line = |args: String| format!("{args}|{}||{d}\n", p.display());
    assert_eq!(start(true, false), (Ok(()), line(format!("{d}/larp-launcher.exe --play"))));
    assert_eq!(start(false, true), (Ok(()), line(format!("{d}/larp-launcher.exe"))));
    assert_eq!(start(true, true), (Ok(()), line(format!("{d}/larp.exe"))));
    fs::write(dir.join("fail"), "").unwrap();
    let e = start(true, false).0.unwrap_err();
    assert!(e.ends_with(&format!("no Proton\n{}", t.join("start.log").display())), "{e}");
    // Zen 5 counts only with their runtime for it
    let cpu = "processor\t: 0\ncpu family\t: 26\n";
    assert!(!wants_zen5(&dir, cpu));
    fs::create_dir(dir.join("tools")).unwrap();
    fs::write(dir.join("tools/larp_runtime_znver5.dll"), "").unwrap();
    assert!(wants_zen5(&dir, cpu) && !wants_zen5(&dir, "cpu family\t: 25\n"));
    let _ = fs::remove_dir_all(&t);
}

#[test]
fn proton_sees_the_game_folder_on_any_drive() {
    let t = tmp("shared");
    let game = t.join("games/My Game");
    let shared = |own: Option<&str>| shared_read_only(&t, Path::new("/pfx"), own.map(Into::into));
    assert_eq!(shared(None), None, "not set up");
    let line = crate::lmb_linux::windows_path(&game).unwrap();
    fs::write(t.join(crate::lmb_linux::GAME_DIR_FILE), format!("{line}\n")).unwrap();
    assert_eq!(shared(None), None, "the folder is gone");
    fs::create_dir_all(&game).unwrap();
    assert_eq!((shared(None), shared(Some(""))), (Some(game.clone().into()), Some(game.clone().into())));
    assert_eq!(shared(Some("/x")), Some(format!("/x:{}", game.display()).into()));
    let _ = fs::remove_dir_all(&t);
}

#[test]
fn the_game_gets_the_chosen_proton() {
    let of = |proton: Option<&str>| {
        let cmd = command(
            Path::new("umu-run"),
            Path::new("/lmb"),
            Path::new("/pfx"),
            proton.map(OsStr::new),
            true,
            false,
            &crate::lmb_settings::hdr_on,
        );
        let v = cmd.get_envs().find(|(k, _)| *k == "PROTONPATH").and_then(|(_, v)| v.map(|v| v.to_string_lossy().into_owned()));
        v
    };
    assert_eq!(of(Some("/s/GE-Proton11-19")).as_deref(), Some("/s/GE-Proton11-19"));
    assert_eq!(of(None), None, "umu's own");
    let hint = Some(tr("en", "err.lmb_proton"));
    assert!(with_hint("crash".into(), hint).contains("GE-Proton11-19") && with_hint("crash".into(), hint).ends_with("\ncrash"));
    assert_eq!(with_hint("crash".into(), None), "crash");
}

#[test]
fn a_crash_after_the_start_is_told_and_its_logs_are_kept() {
    let t = tmp("crash");
    let (umu, dir) = (t.join("umu-run"), t.join("lmb"));
    fs::create_dir_all(dir.join("logs")).unwrap();
    // past `EARLY`; `$0.code` is the exit code
    put_program(&umu, "#!/bin/sh\necho first\nsleep 3\nexit $(cat \"$0.code\")\n");
    let run = |code: &str| {
        fs::write(t.join("umu-run.code"), code).unwrap();
        let (tx, rx) = std::sync::mpsc::channel();
        let cmd = command(&umu, &dir, &t.join("pfx"), None, true, false, &crate::lmb_settings::hdr_on);
        start_with("en", cmd, &t, &dir, move |text| tx.send(text).unwrap()).unwrap();
        rx.recv().unwrap()
    };
    let text = run("134").unwrap();
    assert!(text.contains("134") && text.contains(&t.join("start.log").display().to_string()), "{text}");
    assert!(text.contains(&dir.join("logs").display().to_string()), "{text}");
    assert!(!t.join("old-logs").exists(), "nothing before the first start");
    // the next start keeps them; a clean end is no failure
    for name in ["play.log", "play.log.err"] {
        fs::write(dir.join("logs").join(name), name).unwrap();
    }
    assert_eq!(run("0"), None);
    let kept: Vec<PathBuf> = fs::read_dir(t.join("old-logs")).unwrap().flatten().map(|e| e.path()).collect();
    assert_eq!(kept.len(), 1);
    let read = |n: &str| fs::read_to_string(kept[0].join(n)).unwrap();
    assert_eq!((read("start.log"), read("play.log"), read("play.log.err")), ("first\n".into(), "play.log".into(), "play.log.err".into()));
    // a crash code whose last eight bits are 0, as their launcher noted it
    let session = |start: i64| fs::write(dir.join("logs/session.json"), format!(r#"{{"start":{start},"exit_code":-1073741824}}"#)).unwrap();
    let now = crate::common::unix_now() as i64;
    session(now + 1);
    assert!(run("0").unwrap().contains("-1073741824"));
    session(now - 60);
    assert_eq!(noted_code(&dir, now), None, "an older run's");
    let _ = fs::remove_dir_all(&t);
}

#[test]
fn only_the_newest_old_logs_stay() {
    let t = tmp("oldlogs");
    fs::write(t.join("start.log"), "x").unwrap();
    for i in 0..OLD_LOGS {
        fs::create_dir_all(t.join(format!("old-logs/20200101-0000{i:02}"))).unwrap();
    }
    keep_logs(&t, &t.join("lmb"));
    let left = fs::read_dir(t.join("old-logs")).unwrap().count();
    assert_eq!(left, OLD_LOGS);
    assert!(!t.join("old-logs/20200101-000000").exists() && t.join("old-logs/20200101-000001").exists());
    let _ = fs::remove_dir_all(&t);
}
