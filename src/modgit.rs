//! Mods straight out of a Git repository: for a site whose releases the launcher cannot read,
//! and for a project without any. `git` itself talks to the site, so every Git host works.
//!
//! The repository's newest state stands for a release (`files`, in the form of GitHub's API): its
//! tag is `<date>-<commit>`, its assets are the `.dll`, `.asi` and `.zip` files in the tree.
//! `fetch` takes one of them out by its blob id, so it is exactly the file that was listed.
//!
//! Nothing of the repository is ever checked out or run (a bare clone: no hooks, filters or
//! submodules), git may only speak https to the one host, at an address of the public internet
//! (`modhost::resolve_public`), follows no redirect, uses no credentials and none of the user's
//! git settings, and is stopped when it takes too long or too much space.

use crate::i18n::{tr, trf};
use crate::modhost::{host_ok, resolve_public, Repo};
use std::fs::{self, File};
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::time::{Duration, Instant};

/// What an asset's address starts with when the file is in the repository: `git-blob:<id>`.
const BLOB: &str = "git-blob:";
const TIMEOUT: Duration = Duration::from_secs(300);
/// The most a clone may take on disk.
const MAX_BYTES: u64 = 1024 * 1024 * 1024;
/// The most files offered.
const MAX_FILES: usize = 40;

/// Whether the asset with the address `url` comes out of a repository (`fetch`).
pub fn is_blob(url: &str) -> bool {
    blob_id(url).is_some()
}

fn blob_id(url: &str) -> Option<&str> {
    let id = url.strip_prefix(BLOB)?;
    ((id.len() == 40 || id.len() == 64) && id.bytes().all(|b| b.is_ascii_hexdigit())).then_some(id)
}

/// A folder of its own, gone with the value.
struct Temp(PathBuf);

impl Temp {
    fn new() -> std::io::Result<Temp> {
        static NEXT: AtomicU64 = AtomicU64::new(0);
        let base = crate::paths::cache_dir().unwrap_or_else(std::env::temp_dir).join("git");
        let dir = base.join(format!("{}-{}", std::process::id(), NEXT.fetch_add(1, Ordering::Relaxed)));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir)?;
        Ok(Temp(dir))
    }
}

impl Drop for Temp {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn size_of(dir: &Path) -> u64 {
    let Ok(list) = fs::read_dir(dir) else { return 0 };
    list.flatten()
        .map(|e| match e.metadata() {
            Ok(m) if m.is_dir() => size_of(&e.path()),
            Ok(m) => m.len(),
            Err(_) => 0,
        })
        .sum()
}

/// git's settings for everything it does here.
fn settings(host: &str, addresses: &[String], no_hooks: &Path) -> Vec<(String, String)> {
    let mut out: Vec<(String, String)> = [
        ("protocol.allow", "never"),
        ("protocol.https.allow", "always"),
        ("http.followRedirects", "false"),
        ("http.lowSpeedLimit", "1000"),
        ("http.lowSpeedTime", "30"),
        // an empty value takes back what another settings file says
        ("credential.helper", ""),
        ("http.extraHeader", ""),
        ("core.fsmonitor", "false"),
        ("gc.auto", "0"),
    ]
    .map(|(k, v)| (k.to_string(), v.to_string()))
    .to_vec();
    out.push(("core.hooksPath".into(), no_hooks.to_string_lossy().into_owned()));
    // the addresses just checked, so that git does not look the name up again
    out.push(("http.curloptResolve".into(), format!("{host}:443:{}", addresses.join(","))));
    out
}

struct Git<'a> {
    dir: &'a Path,
    settings: Vec<(String, String)>,
    cancel: &'a AtomicBool,
}

enum Failed {
    /// git is not installed.
    Missing,
    Cancelled,
    Other(String),
}

impl Git<'_> {
    /// Runs git; its output goes to the file `out`.
    fn run(&self, args: &[&str], out: &Path) -> Result<(), Failed> {
        let other = |e: std::io::Error| Failed::Other(e.to_string());
        let err_path = self.dir.join("stderr.txt");
        let mut cmd = crate::procs::command("git");
        for (k, _) in std::env::vars_os() {
            // an environment that points git at another repository or other settings
            if k.to_string_lossy().to_ascii_uppercase().starts_with("GIT_") {
                cmd.env_remove(&k);
            }
        }
        cmd.current_dir(self.dir)
            .args(args)
            .env("LC_ALL", "C")
            .env("GIT_TERMINAL_PROMPT", "0")
            .env("GIT_ASKPASS", "")
            .env("SSH_ASKPASS", "")
            .env("GCM_INTERACTIVE", "never")
            .env("GIT_CONFIG_GLOBAL", if cfg!(windows) { "NUL" } else { "/dev/null" })
            .env("GIT_CONFIG_COUNT", self.settings.len().to_string())
            .stdin(Stdio::null())
            .stdout(File::create(out).map_err(other)?)
            .stderr(File::create(&err_path).map_err(other)?);
        for (i, (k, v)) in self.settings.iter().enumerate() {
            cmd.env(format!("GIT_CONFIG_KEY_{i}"), k).env(format!("GIT_CONFIG_VALUE_{i}"), v);
        }
        #[cfg(unix)]
        std::os::unix::process::CommandExt::process_group(&mut cmd, 0);
        let mut child = cmd.spawn().map_err(|e| if e.kind() == std::io::ErrorKind::NotFound { Failed::Missing } else { other(e) })?;
        let start = Instant::now();
        let mut round = 0u32;
        let status = loop {
            if let Some(s) = child.try_wait().map_err(other)? {
                break s;
            }
            round += 1;
            let stop = if self.cancel.load(Ordering::SeqCst) {
                Some(Failed::Cancelled)
            } else if start.elapsed() > TIMEOUT {
                Some(Failed::Other("timed out".into()))
            } else if round.is_multiple_of(10) && size_of(self.dir) > MAX_BYTES {
                Some(Failed::Other("the repository is too big".into()))
            } else {
                None
            };
            if let Some(why) = stop {
                crate::procs::kill_descendants(&child);
                let _ = child.kill();
                let _ = child.wait();
                return Err(why);
            }
            std::thread::sleep(Duration::from_millis(100));
        };
        if status.success() {
            return Ok(());
        }
        let mut text = String::new();
        let _ = File::open(&err_path).and_then(|f| f.take(8192).read_to_string(&mut text));
        let line = text.lines().rev().find(|l| !l.trim().is_empty()).unwrap_or("git failed").trim();
        Err(Failed::Other(line.to_string()))
    }

    fn text(&self, args: &[&str]) -> Result<String, Failed> {
        let out = self.dir.join("stdout.txt");
        self.run(args, &out)?;
        // names that are no UTF-8 are only garbled, and no mod file's
        fs::read(&out).map(|b| String::from_utf8_lossy(&b).into_owned()).map_err(|e| Failed::Other(e.to_string()))
    }
}

fn message(lang: &str, repo: &Repo, f: Failed) -> String {
    match f {
        Failed::Missing => trf(lang, "err.mod_git_missing", &[("repo", &repo.key())]),
        Failed::Cancelled => tr(lang, "err.download_cancelled").to_string(),
        Failed::Other(e) => trf(lang, "err.mod_git_read", &[("repo", &repo.key()), ("e", &e)]),
    }
}

/// Clones the newest state of `repo` (its files only as they are needed, where the site can do
/// that) and hands it to `then`.
fn with_clone<T>(lang: &str, repo: &Repo, cancel: &AtomicBool, then: &dyn Fn(&Git) -> Result<T, Failed>) -> Result<T, String> {
    let fail = |f: Failed| message(lang, repo, f);
    if !host_ok(&repo.host) {
        return Err(tr(lang, "err.mod_repo").to_string());
    }
    let addresses: Vec<String> = resolve_public(&format!("{}:443", repo.host))
        .map_err(|e| fail(Failed::Other(e.to_string())))?
        .iter()
        .map(|a| match a.ip() {
            std::net::IpAddr::V4(ip) => ip.to_string(),
            std::net::IpAddr::V6(ip) => format!("[{ip}]"),
        })
        .collect();
    let mut last = None;
    for suffix in ["", ".git"] {
        let temp = Temp::new().map_err(|e| fail(Failed::Other(e.to_string())))?;
        let no_hooks = temp.0.join("no-hooks");
        fs::create_dir_all(&no_hooks).map_err(|e| fail(Failed::Other(e.to_string())))?;
        let git = Git { dir: &temp.0, settings: settings(&repo.host, &addresses, &no_hooks), cancel };
        let url = format!("{}{suffix}", repo.url());
        let args = [
            "clone",
            "--quiet",
            "--bare",
            "--depth=1",
            "--single-branch",
            "--no-tags",
            "--filter=blob:none",
            "--template=",
            "--",
            &url,
            "repo",
        ];
        match git.run(&args, &temp.0.join("stdout.txt")) {
            Ok(()) => return then(&git).map_err(fail),
            Err(f @ (Failed::Missing | Failed::Cancelled)) => return Err(fail(f)),
            Err(f) => {
                last.get_or_insert(f);
            }
        }
    }
    Err(fail(last.unwrap_or(Failed::Other(String::new()))))
}

/// The mod files in the newest state of `repo`, as a release list in the form of GitHub's API.
pub fn files(lang: &str, repo: &Repo) -> Result<String, String> {
    let (head, tree) = with_clone(lang, repo, &AtomicBool::new(false), &|git| {
        let head = git.text(&["--git-dir=repo", "log", "-1", "--format=%cs %h"])?;
        let tree = git.text(&["--git-dir=repo", "ls-tree", "-r", "-z", "--full-tree", "HEAD"])?;
        Ok((head, tree))
    })?;
    shape(&head, &tree).ok_or_else(|| trf(lang, "err.mod_git_no_files", &[("repo", &repo.key())]))
}

/// The release list for a commit (`<date> <short id>`) and its `ls-tree -r -z`; None without a
/// mod file. Of two files with the same name the one nearer the top is taken.
fn shape(head: &str, tree: &str) -> Option<String> {
    let (date, commit) = head.trim().split_once(' ')?;
    let mut found: Vec<(usize, &str, &str)> = tree
        .split('\0')
        .filter_map(|line| {
            let (info, path) = line.split_once('\t')?;
            let mut info = info.split(' ');
            // a plain file: no link, no submodule
            let plain = matches!(info.next(), Some("100644" | "100755")) && info.next() == Some("blob");
            let id = info.next()?;
            let name = path.rsplit('/').next()?;
            (plain && crate::custom_mods::is_mod_asset(name)).then_some((path.matches('/').count(), name, id))
        })
        .collect();
    // of a file kept in several versions (`mod-v1.0.zip`, `mod-v1.1.zip`) only the newest
    let all: Vec<&str> = found.iter().map(|(_, name, _)| *name).collect();
    found.retain(|(_, name, _)| {
        let Some(mine) = version(name) else { return true };
        !all.iter().any(|o| version(o).is_some_and(|v| v > mine) && same_but_version(o, name))
    });
    found.sort_by_key(|(depth, ..)| *depth);
    let mut files: Vec<(&str, &str)> = Vec::new();
    for (_, name, id) in found {
        if files.len() < MAX_FILES && !files.iter().any(|(n, _)| n.eq_ignore_ascii_case(name)) {
            files.push((name, id));
        }
    }
    if files.is_empty() {
        return None;
    }
    let assets: Vec<_> = files
        .iter()
        .map(|(name, id)| serde_json::json!({ "name": name, "size": 0, "browser_download_url": format!("{BLOB}{id}"), "digest": null }))
        .collect();
    // never reads as a version number (`custom_mods::is_newer`): any other commit is an update
    let tag = format!("{date}-{commit}");
    serde_json::to_string(
        &serde_json::json!([{ "tag_name": tag, "draft": false, "prerelease": false, "published_at": date, "assets": assets }]),
    )
    .ok()
}

/// The numbers in a file name that holds a version (`1.2`, so not the 64 of `x64`).
fn version(name: &str) -> Option<Vec<u64>> {
    let b = name.as_bytes();
    let dotted = b.windows(3).any(|w| w[0].is_ascii_digit() && w[1] == b'.' && w[2].is_ascii_digit());
    dotted.then(|| name.split(|c: char| !c.is_ascii_digit()).filter(|p| !p.is_empty()).map(|p| p.parse().unwrap_or(u64::MAX)).collect())
}

fn same_but_version(a: &str, b: &str) -> bool {
    crate::custom_mods::asset_pattern(a).eq_ignore_ascii_case(&crate::custom_mods::asset_pattern(b))
}

/// Takes the file `asset` (listed by `files`) out of `repo` into `dest`.
pub fn fetch(lang: &str, repo: &Repo, asset: &crate::releases::Asset, dest: &Path, cancel: &AtomicBool) -> Result<(), String> {
    let id = blob_id(&asset.url).ok_or_else(|| tr(lang, "err.mod_repo").to_string())?;
    let done = with_clone(lang, repo, cancel, &|git| git.run(&["--git-dir=repo", "cat-file", "blob", id], dest));
    let checked = done.and_then(|()| match looks_right(dest, &asset.name) {
        true => Ok(()),
        false => Err(trf(lang, "err.mod_git_bad_file", &[("name", &asset.name)])),
    });
    if checked.is_err() {
        let _ = fs::remove_file(dest);
    }
    checked
}

/// Whether the file is of the kind its name says: a pointer of Git LFS, or a page, is not.
fn looks_right(path: &Path, name: &str) -> bool {
    let mut start = [0u8; 2];
    let read = File::open(path).and_then(|mut f| f.read_exact(&mut start));
    read.is_ok() && &start == if name.to_ascii_lowercase().ends_with(".zip") { b"PK" } else { b"MZ" }
}

#[cfg(test)]
#[path = "modgit_tests.rs"]
mod tests;
