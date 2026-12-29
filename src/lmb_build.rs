//! larp-more-better built from a git branch on this PC: `build` gets the branch, cargo
//! builds the programs upstream's release holds, and they go into a copy of the newest release's
//! zip, which `lmb::install_zip` then installs like any release.
//!
//! The release is needed because the repository is not the whole package: the DLLs of NVIDIA, AMD,
//! Intel and Microsoft are only in the zip. `larp_hal.dll` stays the release's too, with the
//! `tools/*.json` that belong to it: its full build needs a plan made from the game's executable
//! (upstream's `tools/larp-hal/EXTRA_DETOURS.md`).
//!
//! On Windows with Microsoft's compiler as upstream does it, on Linux with `lmb_cross`.

use crate::build::{run_streamed, BuildPlan, RunEnd};
use crate::i18n::{tr, trf};
use crate::lmb::MANIFEST;
use crate::mods::{sha256_file, write_err};
use crate::source::{Git, LocalBuild, Mode, Source};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::fs;
use std::io::{self, Read};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicBool, Ordering};

pub const REPO: &str = "https://github.com/larp-more-better/larp-more-better";
#[cfg(not(target_os = "linux"))]
const TARGET: &str = "x86_64-pc-windows-msvc";
#[cfg(target_os = "linux")]
use crate::lmb_cross::TARGET;
/// The submodule the texture baker is built with.
pub const LIBDEFLATE: &str = "tools/larp-baker/vendor/libdeflate";
/// What must match the release's `larp_hal.dll`.
const HAL_SOURCES: [&str; 3] = ["tools/larp-hal", "tools/scarlett-gut/manifests", "crates/larp-recomp/manifests"];
/// Our entry in the installed manifest (`Built`).
const KEY: &str = "launcher_build";
/// The runtime tuned for one processor. It goes: with it their setup would take the release's
/// runtime there instead of the built one.
const TUNED_RUNTIME: &str = "tools/larp_runtime_";

/// One cargo run: where, what, with which flags, and what it gives.
struct Part {
    /// The workspace, relative to the clone. Its own `rust-toolchain.toml` or the root's applies.
    dir: &'static str,
    args: &'static [&'static str],
    flags: &'static str,
    /// The file cargo makes, and its place in the release.
    file: &'static str,
    to: &'static str,
}

/// The runtime loads the C runtime beside it, everything else has it built in, as in the release.
const STATIC: &str = "-C target-feature=+crt-static";
const PARTS: [Part; 6] = [
    // the release's flags (upstream's CREDITS.md); `release` and not `dist`, whose fat LTO takes
    // far more time and memory
    Part {
        dir: "",
        args: &["-p", "larp", "--lib"],
        flags: "-C target-cpu=x86-64-v3",
        file: "larp_runtime.dll",
        to: "tools/larp_runtime.dll",
    },
    Part { dir: "", args: &["-p", "larp-shader-baker"], flags: STATIC, file: "larp-shader-baker.exe", to: "tools/larp-shader-baker.exe" },
    Part { dir: "tools/larp-convert", args: &[], flags: STATIC, file: "larp-convert.exe", to: "tools/larp-convert.exe" },
    Part { dir: "tools/scarlett-gut", args: &[], flags: STATIC, file: "scarlett-gut.exe", to: "tools/scarlett-gut.exe" },
    Part { dir: "tools/larp-baker", args: &[], flags: STATIC, file: "larp-baker.exe", to: "tools/larp-baker.exe" },
    Part { dir: "launcher", args: &["-p", "larp-launcher"], flags: STATIC, file: crate::lmb::EXE, to: crate::lmb::EXE },
];

impl Part {
    /// Each in a target folder of its own: other flags in the same one would build all again.
    fn target(&self, clone: &Path) -> PathBuf {
        clone.join("target").join(self.file.split('.').next().unwrap_or(self.file))
    }

    fn output(&self, clone: &Path) -> PathBuf {
        self.target(clone).join(TARGET).join("release").join(self.file)
    }
}

/// The source before anything was chosen.
pub fn default_source() -> Source {
    Source { repo: REPO.into(), mode: Mode::Release, branch: "main".into(), ..Source::default() }
}

/// `src` with what the user chose; None leaves a field. An empty repository goes back to
/// upstream's; another one starts at its `main`, or at the branch its address names.
pub fn change(lang: &str, mut src: Source, mode: Option<Mode>, repo: Option<&str>, branch: Option<&str>) -> Result<Source, String> {
    if let Some(repo) = repo.map(str::trim) {
        let typed = crate::source::normalize_repo(lang, if repo.is_empty() { REPO } else { repo }, Mode::Branch)?;
        if !typed.repo.eq_ignore_ascii_case(&src.repo) {
            src.branch = "main".into();
        }
        src.repo = typed.repo;
        src.branch = typed.branch.unwrap_or(src.branch);
    }
    if let Some(branch) = branch {
        src.branch = branch.trim().to_string();
    }
    if !crate::build::branch_ok(&src.branch) {
        return Err(trf(lang, "err.branch_invalid", &[("branch", &src.branch)]));
    }
    src.mode = mode.unwrap_or(src.mode);
    Ok(src)
}

/// What an installed build was made from. A release has none, so it is gone with the next one.
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
pub struct Built {
    pub repo: String,
    pub branch: String,
    pub commit: String,
    pub short: String,
}

pub fn installed(dir: &Path) -> Option<Built> {
    let manifest: Value = serde_json::from_slice(&fs::read(dir.join(MANIFEST)).ok()?).ok()?;
    serde_json::from_value(manifest.get(KEY)?.clone()).ok()
}

/// The version of a build on top of release `base`. Upstream's launcher and `lmb::newer` offer
/// the next release over it, but not `base` itself: a suffix after `+` ranks above none there.
pub fn version(base: &str, short: &str) -> String {
    format!("{base}{MARK}{short}")
}
const MARK: &str = "+git.";

/// Whether `version` is one of ours.
#[cfg(target_os = "linux")]
pub fn is_build(version: &str) -> bool {
    version.contains(MARK)
}

// ---------------------------------------------------------------- the source

/// Checks the submodule out at the commit the clone's HEAD names, if there is one.
fn submodule(git: &dyn Git, clone: &Path, cancel: &AtomicBool) -> Result<(), String> {
    // 160000: a commit, so not a plain folder of a fork
    if !git.run(clone, &["ls-files", "--stage", "--", LIBDEFLATE])?.starts_with("160000 ") {
        return Ok(());
    }
    git.run_net(clone, &["submodule", "--quiet", "update", "--init", "--force", "--", LIBDEFLATE], cancel).map(drop)
}

/// Gets the launcher's clone to the tip of the branch, submodule included.
pub fn prepare(
    lang: &str,
    git: &dyn Git,
    plan: &BuildPlan,
    built: Option<&Built>,
    on_line: &dyn Fn(&str),
    cancel: &AtomicBool,
) -> Result<LocalBuild, String> {
    let r = (|| {
        if plan.dir.join(".git").exists() {
            // a run stopped between checkout and submodule left it at another commit, which
            // would count as a change of the user's; the clone is ours alone
            let _ = submodule(git, &plan.dir, cancel);
        }
        let recorded = built.map(|b| b.commit.as_str());
        let local = crate::build::prepare_cancellable(lang, git, plan, recorded, on_line, cancel)?;
        submodule(git, &plan.dir, cancel).map_err(|e| trf(lang, "err.build_git", &[("step", "submodule"), ("e", &e)]))?;
        Ok(local)
    })();
    // the shared step's own text speaks of the larp folder
    r.map_err(|e| if cancel.load(Ordering::SeqCst) { tr(lang, "err.build_cancelled").into() } else { e })
}

/// Whether the clone differs from release `tag` in what belongs to `larp_hal.dll`. None: unknown.
pub fn hal_changed(git: &dyn Git, clone: &Path, repo: &str, tag: &str, cancel: &AtomicBool) -> Option<bool> {
    git.run_net(clone, &["fetch", "--quiet", "--no-tags", "--", repo, &format!("refs/tags/{tag}")], cancel).ok()?;
    let mut args = vec!["diff", "--name-only", "FETCH_HEAD", "HEAD", "--"];
    args.extend(HAL_SOURCES);
    git.run(clone, &args).ok().map(|out| !out.is_empty())
}

// ---------------------------------------------------------------- cargo

fn command(part: &Part, clone: &Path, more: impl FnOnce(&mut Command) -> Vec<String>) -> Command {
    let mut cmd = crate::procs::command("cargo");
    cmd.args(["build", "--release", "--locked", "--target", TARGET]).args(part.args);
    cmd.arg("--target-dir").arg(part.target(clone)).current_dir(clone.join(part.dir));
    // these would move the output or take another Rust
    for name in ["CARGO_BUILD_TARGET", "RUSTUP_TOOLCHAIN"] {
        cmd.env_remove(name);
    }
    let mut flags: Vec<String> = part.flags.split(' ').map(String::from).collect();
    flags.extend(more(&mut cmd));
    // wins over the user's own flags; a flag may hold a path with a space
    cmd.env("CARGO_ENCODED_RUSTFLAGS", flags.join("\x1f"));
    cmd
}

/// Builds all parts, one after the other.
pub fn compile(lang: &str, clone: &Path, on_line: &dyn Fn(&str), cancel: &AtomicBool) -> Result<(), String> {
    let run = |cmd: Command| {
        run_streamed(cmd, &|l| on_line(&crate::procs::raw_line(l)), cancel).map_err(|end| match end {
            RunEnd::Spawn(e) => trf(lang, "err.cargo_start", &[("e", &e)]),
            RunEnd::Code(c) => trf(lang, "err.cargo_failed", &[("code", &c.map_or("?".to_string(), |c| c.to_string()))]),
            RunEnd::Cancelled => tr(lang, "err.build_cancelled").to_string(),
        })
    };
    #[cfg(target_os = "linux")]
    let cross = crate::lmb_cross::write(lang, clone)?;
    for (i, part) in PARTS.iter().enumerate() {
        let n = format!("{}/{}", i + 1, PARTS.len());
        on_line(&trf(lang, "msg.lmb_build_part", &[("n", &n), ("name", part.file)]));
        #[cfg(target_os = "linux")]
        let cmd = {
            let dir = clone.join(part.dir);
            for mut cmd in crate::lmb_cross::rust_target() {
                cmd.env_remove("RUSTUP_TOOLCHAIN").current_dir(&dir);
                run(cmd)?;
            }
            let linker = crate::lmb_cross::linker(&dir);
            command(part, clone, |cmd| crate::lmb_cross::set_up(cmd, &cross, clone, linker.as_deref()))
        };
        #[cfg(not(target_os = "linux"))]
        let cmd = command(part, clone, |_| Vec::new());
        run(cmd)?;
    }
    Ok(())
}

// ---------------------------------------------------------------- the package

/// Writes the release zip `base` with the built files in place of its own; the new zip's path.
pub fn package(lang: &str, base: &Path, clone: &Path, local: &LocalBuild) -> Result<PathBuf, String> {
    let layout = || tr(lang, "err.zip_layout").to_string();
    let invalid = |e: &dyn std::fmt::Display| trf(lang, "err.zip_invalid", &[("e", &e.to_string())]);
    if let Some(p) = PARTS.iter().map(|p| p.output(clone)).find(|p| !p.is_file()) {
        return Err(trf(lang, "err.build_output_missing", &[("file", &p.display().to_string())]));
    }
    let mut from = zip::ZipArchive::new(fs::File::open(base).map_err(|e| invalid(&e))?).map_err(|e| invalid(&e))?;
    let root = from.file_names().find_map(|n| n.strip_suffix(MANIFEST)).filter(|r| r.matches('/').count() <= 1);
    let root = root.ok_or_else(layout)?.to_string();
    let mut text = String::new();
    from.by_name(&format!("{root}{MANIFEST}")).map_err(|e| invalid(&e))?.read_to_string(&mut text).map_err(|e| invalid(&e))?;
    let mut manifest: Value = serde_json::from_str(&text).map_err(|e| invalid(&e))?;

    let release = manifest["version"].as_str().ok_or_else(layout)?.to_string();
    let files = manifest["files"].as_object_mut().ok_or_else(layout)?;
    files.retain(|name, _| !name.starts_with(TUNED_RUNTIME));
    for part in &PARTS {
        let out = part.output(clone);
        let read = |e: io::Error| trf(lang, "err.read_file", &[("file", &out.display().to_string()), ("e", &e.to_string())]);
        let size = out.metadata().map_err(read)?.len();
        // a release that no longer has this file is laid out in another way than we know
        *files.get_mut(part.to).ok_or_else(layout)? = json!({ "sha256": sha256_file(&out).map_err(read)?, "size": size });
    }
    let commit = local.commit.clone().unwrap_or_default();
    manifest["version"] = version(&release, &local.short).into();
    manifest[KEY] = json!(Built {
        repo: local.repo.clone().unwrap_or_default(),
        branch: local.branch.clone().unwrap_or_default(),
        commit,
        short: local.short.clone(),
    });

    let to = clone.join("target").join("larp-launcher-package.zip");
    let mut write = || -> io::Result<()> {
        let mut zip = zip::ZipWriter::new(fs::File::create(&to)?);
        for i in 0..from.len() {
            let entry = from.by_index_raw(i)?;
            let rel = entry.name().strip_prefix(&root).unwrap_or("");
            if rel != MANIFEST && !rel.starts_with(TUNED_RUNTIME) && !PARTS.iter().any(|p| p.to == rel) {
                zip.raw_copy_file(entry)?;
            }
        }
        // read once, right after: not worth compressing
        let options = zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Stored);
        for part in &PARTS {
            zip.start_file(format!("{root}{}", part.to), options)?;
            io::copy(&mut fs::File::open(part.output(clone))?, &mut zip)?;
        }
        zip.start_file(format!("{root}{MANIFEST}"), options)?;
        io::Write::write_all(&mut zip, &serde_json::to_vec_pretty(&manifest)?)?;
        zip.finish()?.sync_all()
    };
    write().map_err(|e| {
        let _ = fs::remove_file(&to);
        write_err(lang, &to, &e)
    })?;
    Ok(to)
}

#[cfg(test)]
#[path = "lmb_build_tests.rs"]
mod tests;
