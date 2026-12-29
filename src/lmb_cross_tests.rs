//! Tests of the Windows toolchain on Linux. The real build is `lmb_build::tests::build_for_real`.

use super::*;

fn tmp(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("larp-launcher-lmb-cross-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&d);
    fs::create_dir_all(&d).unwrap();
    d
}

fn program(p: &Path) {
    fs::write(p, "#!/bin/sh\n").unwrap();
    fs::set_permissions(p, fs::Permissions::from_mode(0o755)).unwrap();
}

#[test]
fn the_card_names_what_is_missing_and_how_to_get_it() {
    let t = tmp("prereqs");
    let dirs = [t.clone()];
    for p in ["git", "cargo", "rustc", "cc", "clang", "clang++", "x86_64-w64-mingw32-g++", "x86_64-w64-mingw32-ar"] {
        program(&t.join(p));
    }
    let arch = "NAME=\"CachyOS Linux\"\nID=cachyos\nID_LIKE=arch\n";
    let p = prereqs_in(&dirs, arch);
    let missing: Vec<&str> = p.needs.iter().filter(|n| !n.ok).map(|n| n.name).collect();
    // a distribution's cargo without rustup is not enough, nor is half of mingw-w64
    assert_eq!(missing, ["Rust (rustup)", "mingw-w64"]);
    assert_eq!(p.command.as_deref(), Some("sudo pacman -S --needed rustup mingw-w64-gcc"));
    let command = |os: &str| prereqs_in(&dirs, os).command;
    assert_eq!(command("ID=linuxmint\nID_LIKE=\"ubuntu debian\"\n").as_deref(), Some("sudo apt install rustup g++-mingw-w64-x86-64"));
    assert!(command("ID=fedora\nVERSION_ID=43\n").unwrap().starts_with("sudo dnf install rustup mingw64-gcc-c++"));
    assert_eq!(command("ID=nixos\n"), None);
    for p in ["rustup", "x86_64-w64-mingw32-dlltool"] {
        program(&t.join(p));
    }
    let p = prereqs_in(&dirs, arch);
    assert!(p.needs.iter().all(|n| n.ok) && p.command.is_none());
    let _ = fs::remove_dir_all(&t);
}

#[test]
fn the_compiler_script_adds_what_each_file_needs() {
    let t = tmp("cc");
    let cross = write("en", &t.join("a clone")).unwrap();
    assert_eq!(write("en", &t.join("a clone")).unwrap(), cross);
    // stand-ins that show how they were called
    for p in ["clang", "clang++"] {
        program(&t.join(p));
        fs::write(t.join(p), "#!/bin/sh\necho \"$(basename \"$0\") $*\"\n").unwrap();
    }
    let run = |name: &str, args: &[&str]| {
        let out = Command::new(cross.join(name)).args(args).env("PATH", format!("{}:/usr/bin:/bin", t.display())).output().unwrap();
        String::from_utf8(out.stdout).unwrap().trim().to_string()
    };
    let to = "--target=x86_64-w64-mingw32 -fms-extensions";
    let here = cross.display();
    assert_eq!(run("cc", &["-c", "src/guard.c"]), format!("clang {to} -c src/guard.c"));
    assert_eq!(run("cc", &["-c", "d3d12ma/seh_guard.c"]), format!("clang -include {here}/seh.h {to} -c d3d12ma/seh_guard.c"));
    assert_eq!(run("cc", &["vendor/libdeflate/lib/utils.c"]), format!("clang -include stdlib.h {to} vendor/libdeflate/lib/utils.c"));
    assert_eq!(run("c++", &["-c", "a b.cpp"]), format!("clang++ -include {here}/d3d12-extra.h {to} -c a b.cpp"));
    // or larp-hle's build script takes it for clang-cl
    assert!(!run("cc", &["--version"]).contains("clang"));
    let _ = fs::remove_dir_all(&t);
}
