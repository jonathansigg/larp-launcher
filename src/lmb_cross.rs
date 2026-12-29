//! larp-more-better's Windows programs built on Linux, for `lmb_build`: Rust's
//! `x86_64-pc-windows-gnu` target, clang for the C and C++ parts, mingw-w64's headers and
//! libraries, and the linker that comes with Rust. Upstream builds with Microsoft's compiler; why
//! this is another one, and what differs: docs/development.md, *Pitfalls*.
//!
//! The clone is never patched. What its C and C++ need comes from `lmb_cross/`, a compiler script
//! with two headers.

use crate::lmb_tools::{is_program, program_dirs};
use crate::mods::{sha256_hex, write_err};
use serde::Serialize;
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::Command;

pub const TARGET: &str = "x86_64-pc-windows-gnu";
const CC: &str = include_str!("lmb_cross/cc.sh");
const FILES: [(&str, &str); 4] =
    [("cc", CC), ("c++", CC), ("d3d12-extra.h", include_str!("lmb_cross/d3d12-extra.h")), ("seh.h", include_str!("lmb_cross/seh.h"))];

// ---------------------------------------------------------------- what this PC needs

/// A package a build needs: its name on the card, the programs that show it is there, and what it
/// is called on Arch, Debian/Ubuntu and Fedora.
struct Need {
    name: &'static str,
    programs: &'static [&'static str],
    packages: [&'static str; 3],
}

const NEEDS: [Need; 5] = [
    Need { name: "git", programs: &["git"], packages: ["git", "git", "git"] },
    // rustup and not only cargo: Rust's libraries for Windows are fetched with it
    Need { name: "Rust (rustup)", programs: &["cargo", "rustc", "rustup"], packages: ["rustup", "rustup", "rustup"] },
    Need { name: "C compiler (cc)", programs: &["cc"], packages: ["gcc", "gcc", "gcc"] },
    Need { name: "clang", programs: &["clang", "clang++"], packages: ["clang", "clang", "clang"] },
    Need {
        name: "mingw-w64",
        programs: &["x86_64-w64-mingw32-g++", "x86_64-w64-mingw32-ar", "x86_64-w64-mingw32-dlltool"],
        packages: ["mingw-w64-gcc", "g++-mingw-w64-x86-64", "mingw64-gcc-c++ mingw64-winpthreads-static"],
    },
];

#[derive(Serialize, Debug, PartialEq)]
pub struct Needed {
    name: &'static str,
    ok: bool,
}

/// What the card shows of the prerequisites.
#[derive(Serialize, Debug, PartialEq)]
pub struct Prereqs {
    needs: Vec<Needed>,
    /// The command that installs what is missing; None: nothing is, or an unknown distribution.
    command: Option<String>,
}

pub fn prereqs() -> Prereqs {
    prereqs_in(&program_dirs(), &fs::read_to_string("/etc/os-release").unwrap_or_default())
}

fn prereqs_in(dirs: &[PathBuf], os_release: &str) -> Prereqs {
    let there = |program: &&str| dirs.iter().any(|d| d.is_absolute() && is_program(&d.join(program)));
    let missing: Vec<&Need> = NEEDS.iter().filter(|n| !n.programs.iter().all(there)).collect();
    let field = |name: &str| os_release.lines().find_map(|l| l.strip_prefix(name)).unwrap_or("").trim_matches('"').to_string();
    let ids = format!("{} {}", field("ID="), field("ID_LIKE="));
    let install = ids.split_whitespace().find_map(|id| match id {
        "arch" => Some((0, "sudo pacman -S --needed")),
        "debian" | "ubuntu" => Some((1, "sudo apt install")),
        "fedora" => Some((2, "sudo dnf install")),
        _ => None,
    });
    let command = install.filter(|_| !missing.is_empty()).map(|(i, start)| {
        let packages: Vec<&str> = missing.iter().map(|n| n.packages[i]).collect();
        format!("{start} {}", packages.join(" "))
    });
    let needs = NEEDS.iter().map(|n| Needed { name: n.name, ok: !missing.iter().any(|m| m.name == n.name) }).collect();
    Prereqs { needs, command }
}

/// Why a build cannot run here, or None.
pub fn refusal(lang: &str) -> Option<String> {
    let missing: Vec<&str> = prereqs().needs.iter().filter(|n| !n.ok).map(|n| n.name).collect();
    (!missing.is_empty()).then(|| crate::i18n::trf(lang, "err.lmb_missing", &[("names", &missing.join(", "))]))
}

// ---------------------------------------------------------------- the toolchain

/// Writes the compiler script and its headers below `clone` and gives their folder. Its name
/// changes with them, so that cargo then compiles the C and C++ again.
pub fn write(lang: &str, clone: &Path) -> Result<PathBuf, String> {
    let all: String = FILES.iter().map(|(_, text)| *text).collect();
    let dir = clone.join("target").join(format!("cross-{}", &sha256_hex(all.as_bytes())[..8]));
    fs::create_dir_all(&dir).map_err(|e| write_err(lang, &dir, &e))?;
    for (name, text) in FILES {
        let file = dir.join(name);
        fs::write(&file, text)
            .and_then(|()| fs::set_permissions(&file, fs::Permissions::from_mode(0o755)))
            .map_err(|e| write_err(lang, &file, &e))?;
    }
    Ok(dir)
}

/// `cmd` finds its programs where `prereqs` looked for them.
pub fn with_path(cmd: &mut Command) {
    let dirs = program_dirs();
    cmd.env("PATH", std::env::join_paths(dirs.iter().filter(|d| d.is_absolute())).unwrap_or_default());
}

/// Gets the Rust version that `dir` asks for and its libraries for Windows.
pub fn rust_target() -> [Command; 2] {
    // rustup only adds a target to a version that is there; its cargo installs that by itself
    let mut commands = [Command::new("cargo"), Command::new("rustup")];
    commands[0].arg("--version");
    commands[1].args(["target", "add", TARGET]);
    commands.iter_mut().for_each(with_path);
    commands
}

/// Rust's own linker for the version that `dir` asks for. One of the system may not be there.
pub fn linker(dir: &Path) -> Option<PathBuf> {
    let mut cmd = Command::new("rustc");
    with_path(&mut cmd);
    // as for the build itself (`lmb_build::command`)
    cmd.env_remove("RUSTUP_TOOLCHAIN");
    let out = cmd.args(["--print", "sysroot"]).current_dir(dir).output().ok()?;
    let libs = PathBuf::from(String::from_utf8_lossy(&out.stdout).trim()).join("lib/rustlib");
    fs::read_dir(libs).ok()?.flatten().map(|e| e.path().join("bin/gcc-ld/ld.lld")).find(|p| is_program(p))
}

/// Sets `cmd`, a cargo build for `TARGET`, up with the compiler in `cross`; the flags for rustc
/// that belong to it.
pub fn set_up(cmd: &mut Command, cross: &Path, clone: &Path, linker: Option<&Path>) -> Vec<String> {
    with_path(cmd);
    // the user's own are for this PC, and all of them would be used together
    for name in ["CFLAGS", "CXXFLAGS", "CPPFLAGS", "LDFLAGS"] {
        for name in [name.to_string(), format!("TARGET_{name}"), format!("{name}_x86_64_pc_windows_gnu"), format!("{name}_{TARGET}")] {
            cmd.env_remove(name);
        }
    }
    for name in ["CC", "CXX", "AR", "CXXSTDLIB"] {
        cmd.env_remove(format!("{name}_{TARGET}"));
    }
    cmd.env("CC_x86_64_pc_windows_gnu", cross.join("cc"));
    cmd.env("CXX_x86_64_pc_windows_gnu", cross.join("c++"));
    cmd.env("AR_x86_64_pc_windows_gnu", "x86_64-w64-mingw32-ar");
    cmd.env("CARGO_TARGET_X86_64_PC_WINDOWS_GNU_LINKER", cross.join("cc"));
    // empty: the C++ library is linked below, into the program
    cmd.env("CXXSTDLIB_x86_64_pc_windows_gnu", "");
    // a branch's replacement shaders would need Microsoft's dxc, and the package leaves them out
    cmd.env("LARP_SHADERS_DIR", clone.join("target").join("no-shaders")).env_remove("DXC");
    let ld = linker.map_or("-fuse-ld=lld".to_string(), |l| format!("--ld-path={}", l.display()));
    let args = [
        // the debug info would be inside the program here, not in a file beside it
        "strip=debuginfo".to_string(),
        format!("link-arg={ld}"),
        // no DLL of mingw-w64 is needed beside it
        "link-arg=-Wl,-Bstatic,-lstdc++,-lpthread,-luuid".to_string(),
    ];
    args.into_iter().flat_map(|a| ["-C".to_string(), a]).collect()
}

#[cfg(test)]
#[path = "lmb_cross_tests.rs"]
mod tests;
