//! What larp-more-better needs on Linux besides its release: the programs that must be there, its
//! setup tools, built on this PC from its source (GPL-3.0-or-later; a port of
//! `tools/lmb-linux/build-tools.sh`), and its start under Proton with umu-launcher.
//!
//! All of it is kept in `folder()`: `tools/<version>`, `pfx` (the Wine prefix), `start.log` and
//! `old-logs` (what earlier starts wrote).

use crate::build::branch_ok;
use crate::i18n::{tr, trf};
use crate::lmb_dir::EXE;
use crate::lmb_linux::Run;
use crate::mods::write_err;
use crate::procs::{run_streamed, RunEnd};
use crate::source::Git;
use std::ffi::{OsStr, OsString};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

const TOOLS: [&str; 3] = ["larp-convert", "scarlett-gut", "larp-baker"];
const LIBDEFLATE: &str = "tools/larp-baker/vendor/libdeflate";
/// What building the tools needs, and what starting does.
const TO_BUILD: [&str; 3] = ["git", "cargo", "cc"];
const UMU: &str = "umu-run";

/// `~/.local/share/larp-launcher/lmb`
pub fn folder() -> Option<PathBuf> {
    Some(crate::linux::data_home()?.join("larp-launcher").join("lmb"))
}

/// Where programs are looked for: `PATH`, then the places a launcher started from the desktop may
/// not have in it (rustup's, pipx's and a local install's).
pub(crate) fn program_dirs() -> Vec<PathBuf> {
    let var = |n: &str| std::env::var_os(n).filter(|v| !v.is_empty());
    let mut dirs: Vec<PathBuf> = var("PATH").iter().flat_map(std::env::split_paths).collect();
    dirs.extend(var("CARGO_HOME").map(|h| PathBuf::from(h).join("bin")));
    dirs.extend(crate::linux::home().iter().flat_map(|h| [h.join(".cargo/bin"), h.join(".local/bin")]));
    dirs.push("/usr/local/bin".into());
    dirs
}

pub(crate) fn is_program(p: &Path) -> bool {
    use std::os::unix::fs::PermissionsExt;
    fs::metadata(p).is_ok_and(|m| m.is_file() && m.permissions().mode() & 0o111 != 0)
}

fn find(dirs: &[PathBuf], name: &str) -> Option<PathBuf> {
    dirs.iter().filter(|d| d.is_absolute()).map(|d| d.join(name)).find(|p| is_program(p))
}

fn missing_in(dirs: &[PathBuf], names: &[&str]) -> Vec<String> {
    names.iter().filter(|n| find(dirs, n).is_none()).map(|n| n.to_string()).collect()
}

/// The programs that setting up and playing need and this PC does not have.
pub fn missing() -> Vec<String> {
    missing_in(&program_dirs(), &[TO_BUILD[0], TO_BUILD[1], TO_BUILD[2], UMU])
}

// ---------------------------------------------------------------- the setup tools

/// The commit of `tag` in `git ls-remote --tags` output; of an annotated tag the one it names.
fn tag_commit(out: &str, tag: &str) -> Option<String> {
    let of = |name: String| out.lines().find_map(|l| l.split_once('\t').filter(|(_, n)| *n == name).map(|(sha, _)| sha.to_string()));
    of(format!("refs/tags/{tag}^{{}}")).or_else(|| of(format!("refs/tags/{tag}")))
}

fn remove_dir(lang: &str, dir: &Path) -> Result<(), String> {
    match fs::remove_dir_all(dir) {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(write_err(lang, dir, &e)),
        _ => Ok(()),
    }
}

/// The folder with the tools of release `version`, built when it is not there yet.
pub fn tools(run: &Run, git: &dyn Git, version: &str) -> Result<PathBuf, String> {
    let base = folder().ok_or_else(|| tr(run.lang, "err.state_path").to_string())?;
    let repo = format!("https://github.com/{}/{}", crate::lmb_dir::OWNER, crate::lmb_dir::REPO);
    tools_in(run, git, &base, &repo, version, &program_dirs())
}

fn tools_in(run: &Run, git: &dyn Git, base: &Path, repo: &str, version: &str, dirs: &[PathBuf]) -> Result<PathBuf, String> {
    let lang = run.lang;
    let tag = format!("v{version}");
    if version.contains('/') || !branch_ok(&tag) {
        return Err(trf(lang, "err.branch_invalid", &[("branch", &tag)]));
    }
    let all = base.join("tools");
    let dest = all.join(version);
    if TOOLS.iter().all(|t| is_program(&dest.join(t))) {
        return Ok(dest);
    }
    if crate::lmb_dir::is_build(version) {
        // made with it (`tools_of_build`), and there is no tag to make them from
        return Err(tr(lang, "err.lmb_build_again").into());
    }
    let missing = missing_in(dirs, &TO_BUILD);
    if !missing.is_empty() {
        return Err(trf(lang, "err.lmb_missing", &[("names", &missing.join(", "))]));
    }
    run.say("msg.lmb_tools", &[("tag", version)]);
    fs::create_dir_all(base).map_err(|e| write_err(lang, base, &e))?;
    let src = source(run, git, base, repo, version, &tag)?;

    let dest = build_tools(run, &src, &all, version, dirs)?;
    // several GB that nothing needs any more, also of a version whose build was given up
    let sources = fs::read_dir(base).into_iter().flatten().flatten().filter(|e| e.file_name().to_string_lossy().starts_with("src-"));
    for e in sources {
        let _ = fs::remove_dir_all(e.path());
    }
    Ok(dest)
}

/// Builds the tools of `version`, a branch built here, from its source `clone`: `tools` finds them.
pub fn tools_of_build(run: &Run, clone: &Path, version: &str) -> Result<(), String> {
    let all = folder().ok_or_else(|| tr(run.lang, "err.state_path").to_string())?.join("tools");
    build_tools(run, clone, &all, version, &program_dirs()).map(drop)
}

/// Builds the tools from the source `src` into `<all>/<version>`, which it gives, in place of those
/// of any other version.
fn build_tools(run: &Run, src: &Path, all: &Path, version: &str, dirs: &[PathBuf]) -> Result<PathBuf, String> {
    let lang = run.lang;
    let dest = all.join(version);
    let cargo = find(dirs, "cargo").unwrap_or_else(|| "cargo".into());
    // rustup's cargo and the build scripts find their programs where we did
    let path = std::env::join_paths(dirs.iter().filter(|d| !d.as_os_str().is_empty())).unwrap_or_default();
    let partial = all.join(format!("{version}.partial"));
    remove_dir(lang, &partial)?;
    fs::create_dir_all(&partial).map_err(|e| write_err(lang, &partial, &e))?;
    for tool in TOOLS {
        let target = src.join("target").join(tool);
        let mut cmd = Command::new(&cargo);
        cmd.args(["build", "--release", "--locked", "--manifest-path"]).arg(src.join("tools").join(tool).join("Cargo.toml"));
        // inside the clone, so that its rust-toolchain.toml applies
        cmd.arg("--target-dir").arg(&target).current_dir(src).env("PATH", &path);
        run_streamed(cmd, &|l| (run.on_line)(&crate::procs::raw_line(l)), run.cancel).map_err(|end| match end {
            RunEnd::Spawn(e) => trf(lang, "err.cargo_start", &[("e", &e)]),
            RunEnd::Code(c) => trf(lang, "err.cargo_failed", &[("code", &c.map_or("?".to_string(), |c| c.to_string()))]),
            RunEnd::Cancelled => tr(lang, "err.lmb_cancelled").to_string(),
        })?;
        let built = target.join("release").join(tool);
        if !is_program(&built) {
            return Err(trf(lang, "err.build_output_missing", &[("file", &built.display().to_string())]));
        }
        fs::copy(&built, partial.join(tool)).map_err(|e| write_err(lang, &partial.join(tool), &e))?;
    }
    remove_dir(lang, &dest)?;
    fs::rename(&partial, &dest).map_err(|e| write_err(lang, &dest, &e))?;
    for e in fs::read_dir(all).into_iter().flatten().flatten().filter(|e| e.path() != dest) {
        let _ = fs::remove_dir_all(e.path());
    }
    Ok(dest)
}

/// The source of `tag` with the one submodule the tools need. It stays until they are built, so a
/// build that was stopped goes on where it was.
fn source(run: &Run, git: &dyn Git, base: &Path, repo: &str, version: &str, tag: &str) -> Result<PathBuf, String> {
    let lang = run.lang;
    let net = |dir: &Path, step: &str, args: &[&str]| {
        git.run_net(dir, args, run.cancel).map_err(|e| match run.cancel.load(Ordering::SeqCst) {
            true => tr(lang, "err.lmb_cancelled").to_string(),
            false => trf(lang, "err.build_git", &[("step", step), ("e", &e)]),
        })
    };
    let refs = [format!("refs/tags/{tag}"), format!("refs/tags/{tag}^{{}}")];
    let out = net(base, "ls-remote", &["ls-remote", "--tags", "--", repo, &refs[0], &refs[1]])?;
    let no_tag = |e: &str| trf(lang, "err.build_git", &[("step", "ls-remote"), ("e", e)]);
    let commit = tag_commit(&out, tag).ok_or_else(|| no_tag(&format!("no tag {tag}")))?;
    let head = |dir: &Path| git.run(dir, &["rev-parse", "--verify", "HEAD"]).unwrap_or_default();
    let src = base.join(format!("src-{version}"));
    if src.join(".git").exists() && head(&src) == commit {
        return Ok(src);
    }
    remove_dir(lang, &src)?;
    let partial = base.join(format!("src-{version}.partial"));
    remove_dir(lang, &partial)?;
    (run.on_line)(&trf(lang, "msg.build_clone", &[("repo", repo)]));
    let to = partial.to_string_lossy();
    net(base, "clone", &["-c", "advice.detachedHead=false", "clone", "--quiet", "--depth", "1", "--branch", tag, "--", repo, &to])?;
    // `--branch` would also take a branch of that name
    if head(&partial) != commit {
        return Err(no_tag(&format!("{tag} is not {commit}")));
    }
    net(&partial, "submodule", &["submodule", "--quiet", "update", "--init", "--depth", "1", "--", LIBDEFLATE])?;
    fs::rename(&partial, &src).map_err(|e| write_err(lang, &src, &e))?;
    Ok(src)
}

// ---------------------------------------------------------------- start

/// The Wine prefix: the user's `WINEPREFIX`, else one of our own.
pub fn prefix() -> Option<PathBuf> {
    let own = std::env::var_os("WINEPREFIX").filter(|v| !v.is_empty()).map(PathBuf::from).filter(|p| p.is_absolute());
    own.or_else(|| Some(folder()?.join("pfx")))
}

/// A path as a Windows program in `prefix` means it. A relative one has its backslashes turned.
pub fn unix_path(value: &str, prefix: &Path) -> PathBuf {
    let turned = value.replace('\\', "/");
    match turned.split_once(':') {
        Some((drive, rest)) if drive.len() == 1 && drive.as_bytes()[0].is_ascii_alphabetic() => {
            let root = match drive.to_ascii_lowercase().as_str() {
                "z" => PathBuf::from("/"),
                "c" => prefix.join("drive_c"),
                d => prefix.join("dosdevices").join(format!("{d}:")),
            };
            root.join(rest.trim_start_matches('/'))
        }
        _ => PathBuf::from(turned),
    }
}

/// Their engine's default data folder in `prefix`, if it is there. Proton names the user itself.
pub fn default_data(prefix: &Path) -> Option<PathBuf> {
    let users = fs::read_dir(prefix.join("drive_c").join("users")).ok()?;
    users.flatten().map(|u| u.path().join("AppData/Local/larp/data")).find(|d| d.is_dir())
}

/// Whether what `start` started still runs: Proton may work for minutes before their program shows
/// among the processes.
static STARTED: AtomicBool = AtomicBool::new(false);

pub fn started() -> bool {
    STARTED.load(Ordering::SeqCst)
}

/// How long `start` waits to tell a start that fails at once.
const EARLY: Duration = Duration::from_millis(2500);
/// Up to this long after a start an end with an error counts as a failed start. Umu may first
/// fetch its container or a Proton.
const FAILED_START: Duration = Duration::from_secs(180);
/// How many starts `old-logs` keeps.
const OLD_LOGS: usize = 10;

/// Copies what the last start wrote to `<base>/old-logs/<time>`, as this one writes it anew: our
/// `start.log`, and the game's own logs in `dir`. Best effort: it must not keep the game from starting.
fn keep_logs(base: &Path, dir: &Path) {
    let logs = dir.join("logs");
    let files = [base.join("start.log"), logs.join("play.log"), logs.join("play.log.err"), logs.join("session.json")];
    let files: Vec<&PathBuf> = files.iter().filter(|f| f.is_file()).collect();
    if files.is_empty() {
        return;
    }
    let all = base.join("old-logs");
    let to = crate::lmb_linux::free_name(&all.join(crate::lmb_linux::stamp()));
    let copy = || files.iter().try_for_each(|f| fs::copy(f, to.join(f.file_name().unwrap_or_default())).map(drop));
    if let Err(e) = fs::create_dir_all(&to).and_then(|_| copy()) {
        eprintln!("old logs {}: {e}", to.display());
    }
    let mut kept: Vec<PathBuf> = fs::read_dir(&all).into_iter().flatten().flatten().map(|e| e.path()).collect();
    kept.sort();
    for old in &kept[..kept.len().saturating_sub(OLD_LOGS)] {
        let _ = fs::remove_dir_all(old);
    }
}

/// The game's exit code as their launcher noted it in `dir`, for a run since `since` (seconds
/// since 1970). A program's own code has only eight bits here: a crash's may read as 0.
fn noted_code(dir: &Path, since: i64) -> Option<i64> {
    let text = fs::read(dir.join("logs").join("session.json")).ok()?;
    let v: serde_json::Value = serde_json::from_slice(&text).ok()?;
    (v["start"].as_i64()? >= since - 2).then(|| v["exit_code"].as_i64())?
}

/// What to tell of a run that ended with an error, with where its logs are.
fn failed_text(lang: &str, base: &Path, dir: &Path, secs: u64, code: &str) -> String {
    let start_log = base.join("start.log").display().to_string();
    let logs = dir.join("logs").display().to_string();
    trf(lang, "err.lmb_ended", &[("s", &secs.to_string()), ("code", code), ("log", &start_log), ("logs", &logs)])
}

fn with_hint(text: String, hint: Option<&str>) -> String {
    match hint {
        Some(h) => format!("{h}\n{text}"),
        None => text,
    }
}

/// Whether this is a Zen 5 processor and `dir` has their runtime for it. Their launcher then
/// expects its own setup to have installed that and would ask for it again.
fn wants_zen5(dir: &Path, cpuinfo: &str) -> bool {
    dir.join("tools/larp_runtime_znver5.dll").is_file()
        && cpuinfo.lines().find(|l| l.starts_with("cpu family")).is_some_and(|l| l.ends_with(": 26"))
}

/// Starts larp-more-better in `dir` under Proton: the game (`play`), else its window. It goes on
/// when the launcher is closed. `hdr_on`: whether its settings in a folder have HDR on. `failed` gets
/// the text when it ends with an error soon after.
pub fn start(
    lang: &str,
    dir: &Path,
    play: bool,
    hdr_on: &dyn Fn(&Path) -> bool,
    failed: impl FnOnce(String) + Send + 'static,
) -> Result<(), String> {
    let umu = find(&program_dirs(), UMU).ok_or_else(|| trf(lang, "err.lmb_missing", &[("names", UMU)]))?;
    let base = folder().ok_or_else(|| tr(lang, "err.state_path").to_string())?;
    let prefix = prefix().ok_or_else(|| tr(lang, "err.state_path").to_string())?;
    let cpuinfo = fs::read_to_string("/proc/cpuinfo").unwrap_or_default();
    if STARTED.swap(true, Ordering::SeqCst) {
        return Err(tr(lang, "err.lmb_busy").into());
    }
    let proton = crate::lmb_proton::lmb_proton();
    let cmd = command(&umu, dir, &prefix, proton.path.as_deref(), play, wants_zen5(dir, &cpuinfo), hdr_on);
    let hint = proton.unfit.then(|| tr(lang, "err.lmb_proton"));
    let r = start_with(lang, cmd, &base, dir, move |text| {
        STARTED.store(false, Ordering::SeqCst);
        if let Some(text) = text {
            failed(with_hint(text, hint));
        }
    });
    if r.is_err() {
        STARTED.store(false, Ordering::SeqCst);
    }
    r
}

/// What Proton's container must show besides its own choice, for `PRESSURE_VESSEL_FILESYSTEMS_RO`:
/// the game folder the setup recorded, after what the user has set (`own`). Without it a game on a
/// drive mounted at a place such as `/games` is not there for the engine.
fn shared_read_only(dir: &Path, prefix: &Path, own: Option<OsString>) -> Option<OsString> {
    let text = fs::read_to_string(dir.join(crate::lmb_linux::GAME_DIR_FILE)).ok()?;
    let game = Some(unix_path(text.trim(), prefix)).filter(|g| g.is_absolute() && g.is_dir())?;
    let mut all = own.filter(|o| !o.is_empty()).map_or_else(OsString::new, |mut o| {
        o.push(":");
        o
    });
    all.push(game);
    Some(all)
}

fn command(
    umu: &Path,
    dir: &Path,
    prefix: &Path,
    proton: Option<&OsStr>,
    play: bool,
    zen5: bool,
    hdr_on: &dyn Fn(&Path) -> bool,
) -> Command {
    let mut cmd = Command::new(umu);
    for (name, _) in std::env::vars_os() {
        // ours, and larp's with Linux paths
        let n = name.to_string_lossy();
        if n.starts_with("LARP_") || n == "WEBKIT_DISABLE_DMABUF_RENDERER" {
            cmd.env_remove(&name);
        }
    }
    if play && zen5 {
        cmd.arg(dir.join("larp.exe"));
    } else {
        cmd.arg(dir.join(EXE)).args(play.then_some("--play"));
    }
    // `lmb_proton`: umu's own default crashed the game
    cmd.envs(proton.map(|p| ("PROTONPATH", p)));
    // GAMEID stays the user's; without it umu takes its own default. No Wayland is
    // what their Steam shortcut for Proton sets (`steam_shortcut.rs`); HDR has no other way to the
    // screen, as with larp (`launch.rs`).
    cmd.env("WINEPREFIX", prefix).current_dir(dir);
    if play && hdr_on(dir) && crate::linux::wayland_for_hdr() {
        cmd.env(crate::linux::PROTON_WAYLAND, "1");
        // Wayland alone left the game in SDR on a real PC; a value the user set stays
        if std::env::var_os("PROTON_FORCE_HDR").is_none() {
            cmd.env("PROTON_FORCE_HDR", "1");
        }
    } else {
        cmd.env("WAYLAND_DISPLAY", "");
    }
    const SHARED: &str = "PRESSURE_VESSEL_FILESYSTEMS_RO";
    if let Some(paths) = shared_read_only(dir, prefix, std::env::var_os(SHARED)) {
        cmd.env(SHARED, paths);
    }
    cmd
}

/// `ended` is called once the program has ended, with the text of a failure `start` could not
/// answer any more.
fn start_with(
    lang: &str,
    mut cmd: Command,
    base: &Path,
    dir: &Path,
    ended: impl FnOnce(Option<String>) + Send + 'static,
) -> Result<(), String> {
    use std::os::unix::process::CommandExt;
    let fail = |e: &dyn std::fmt::Display| trf(lang, "err.lmb_start", &[("e", &e.to_string())]);
    let log = base.join("start.log");
    fs::create_dir_all(base).map_err(|e| fail(&e))?;
    keep_logs(base, dir);
    let out = fs::File::create(&log).map_err(|e| fail(&e))?;
    let err = out.try_clone().map_err(|e| fail(&e))?;
    // its own group: Ctrl+C in the terminal the launcher runs in does not end the game
    let mut child = cmd.stdin(Stdio::null()).stdout(out).stderr(err).process_group(0).spawn().map_err(|e| fail(&e))?;
    let begun = Instant::now();
    let since = crate::common::unix_now() as i64;
    while begun.elapsed() < EARLY {
        match child.try_wait() {
            Ok(Some(status)) => {
                ended(None);
                if status.success() {
                    return Ok(());
                }
                let text = String::from_utf8_lossy(&fs::read(&log).unwrap_or_default()).into_owned();
                let lines: Vec<&str> = text.lines().filter(|l| !l.trim().is_empty()).collect();
                let last = lines[lines.len().saturating_sub(5)..].join("\n");
                let what = if last.is_empty() { status.to_string() } else { last };
                return Err(fail(&format!("{what}\n{}", log.display())));
            }
            _ => std::thread::sleep(Duration::from_millis(50)),
        }
    }
    let (lang, base, dir) = (lang.to_string(), base.to_path_buf(), dir.to_path_buf());
    std::thread::spawn(move || {
        let status = child.wait();
        let took = begun.elapsed();
        let noted = noted_code(&dir, since).filter(|c| *c != 0);
        let code = match status {
            Ok(s) if !s.success() || noted.is_some() => {
                // `exit status: 5`, `signal: 6 (SIGABRT)`: a signal has no code
                noted.or(s.code().map(i64::from)).map_or_else(|| s.to_string(), |c| c.to_string())
            }
            _ => return ended(None),
        };
        ended((took < FAILED_START).then(|| failed_text(&lang, &base, &dir, took.as_secs(), &code)));
    });
    Ok(())
}

#[cfg(test)]
#[path = "lmb_tools_tests.rs"]
mod tests;
