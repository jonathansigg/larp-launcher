//! Tests of the mods of larp-more-better, in temp folders only.

use super::*;
use std::io::Write;

fn dir(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("larp-launcher-lmbmods-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&d);
    fs::create_dir_all(&d).unwrap();
    d
}

fn put(p: &Path, bytes: &[u8]) {
    fs::create_dir_all(p.parent().unwrap()).unwrap();
    fs::write(p, bytes).unwrap();
}

/// The head of a 64-bit library, then `tail`.
fn library(tail: &str) -> Vec<u8> {
    let mut b = vec![0u8; 0x40];
    b[..2].copy_from_slice(b"MZ");
    b[0x3c] = 0x40;
    b.extend(b"PE\0\0");
    b.extend([0x64, 0x86]);
    b.extend([0; 16]);
    b.extend([0x22, 0x20]);
    b.extend(tail.as_bytes());
    b
}

fn zip_of(path: &Path, files: &[(&str, &[u8])]) {
    let mut z = zip::ZipWriter::new(fs::File::create(path).unwrap());
    for (n, b) in files {
        z.start_file(*n, zip::write::SimpleFileOptions::default()).unwrap();
        z.write_all(b).unwrap();
    }
    z.finish().unwrap();
}

fn ids(d: &Path) -> Vec<(String, bool)> {
    load(d).files.into_iter().map(|f| (f.id, f.on)).collect()
}

fn pair(id: &str, on: bool) -> (String, bool) {
    (id.to_string(), on)
}

#[test]
fn lists_switches_and_removes() {
    let d = dir("list");
    for f in
        ["mods/b.dll", "mods/A.asi.disabled", "mods/readme.txt", "mods/._b.dll", "mods/sub/c.dll", "bin/mods/d.DLL", "bin/plugins/e.asi"]
    {
        put(&d.join(f), f.as_bytes());
    }
    put(&d.join("bin/plugins/.disabled/g.asi"), b"g");
    let all = [("mods/A.asi.disabled", false), ("mods/b.dll", true), ("bin/mods/d.DLL", true), ("bin/plugins/e.asi", true)];
    let mut want: Vec<_> = all.iter().map(|(i, on)| pair(i, *on)).collect();
    want.push(pair("bin/plugins/.disabled/g.asi", false));
    assert_eq!(ids(&d), want);

    set_on("en", &d, "mods/A.asi.disabled", true).unwrap();
    set_on("en", &d, "mods/b.dll", false).unwrap();
    set_on("en", &d, "bin/plugins/e.asi", false).unwrap();
    set_on("en", &d, "bin/plugins/.disabled/g.asi", true).unwrap();
    for f in ["mods/A.asi", "mods/b.dll.disabled", "bin/plugins/.disabled/e.asi", "bin/plugins/g.asi"] {
        assert!(d.join(f).is_file(), "{f}");
    }
    // never over another file, and only what is listed
    put(&d.join("mods/b.dll"), b"new");
    assert!(set_on("en", &d, "mods/b.dll.disabled", true).is_err());
    assert_eq!(fs::read(d.join("mods/b.dll")).unwrap(), b"new");
    for id in ["mods/readme.txt", "mods/sub/c.dll", "../x.dll", "mods/../mods/b.dll", "nope"] {
        assert!(set_on("en", &d, id, false).is_err() && remove("en", &d, id, 5).is_err(), "{id}");
    }

    let to = remove("en", &d, "mods/b.dll", 5).unwrap();
    assert!(to.ends_with("launcher-backups/mods/5/mods/b.dll") && fs::read(to).unwrap() == b"new" && !d.join("mods/b.dll").exists());
    put(&d.join("mods/b.dll"), b"again");
    assert!(remove("en", &d, "mods/b.dll", 5).unwrap().ends_with("launcher-backups/mods/5-2/mods/b.dll"));
    let _ = fs::remove_dir_all(&d);
}

#[test]
fn installs_all_or_nothing_and_keeps_what_it_replaces() {
    let (d, from) = (dir("install"), dir("install-from"));
    put(&d.join("mods/Cool.dll.disabled"), b"old");
    put(&d.join("larp.exe"), b"engine");
    let (dll, asi) = (from.join("cool.dll"), from.join("trainer.asi"));
    put(&dll, &library("1"));
    put(&asi, &library("2"));
    zip_of(&from.join("pack.zip"), &[("mods/pack.dll", &library("3")), ("mods/pack/data.json", b"{}")]);
    let got = install("en", &d, &[dll.clone(), asi.clone(), from.join("pack.zip")], 7).unwrap();
    assert_eq!(got, ["cool.dll", "trainer.asi", "pack.dll"]);
    assert_eq!(ids(&d), [pair("mods/cool.dll", true), pair("mods/pack.dll", true), pair("mods/trainer.asi", true)]);
    assert!(d.join("mods/pack/data.json").is_file());
    assert_eq!(fs::read(d.join("launcher-backups/mods/7/mods/Cool.dll.disabled")).unwrap(), b"old");

    // refused: no library, a 32-bit one, the engine's own names, VISE's plugins without VISE
    let before = ids(&d);
    let mut small = library("x");
    small[0x44..0x46].copy_from_slice(&[0x4c, 0x01]);
    for (name, bytes) in [("text.dll", b"hello".to_vec()), ("old.asi", small), ("SDL3.dll", library("s")), ("nvngx_dlss.dll", library("n"))]
    {
        put(&from.join(name), &bytes);
        assert!(install("en", &d, &[dll.clone(), from.join(name)], 8).is_err(), "{name}");
    }
    put(&from.join("readme.txt"), b"x");
    assert!(install("en", &d, &[from.join("readme.txt")], 8).is_err());
    zip_of(&from.join("plugin.zip"), &[("plugins/p.asi", &library("p"))]);
    assert_eq!(install("en", &d, &[from.join("plugin.zip")], 8).unwrap_err(), tr("en", "err.lmb_mod_vise"));
    zip_of(&from.join("bad.zip"), &[("../evil.dll", &library("e"))]);
    assert!(install("en", &d, &[from.join("bad.zip")], 8).is_err());
    assert_eq!(ids(&d), before);
    assert!(!d.join("launcher-backups/mods/8").exists() && !d.parent().unwrap().join("evil.dll").exists());

    // with VISE an .asi is its plugin
    put(&d.join("bin/vise_core.dll"), b"v");
    put(&d.join("bin/xinput1_4.dll"), b"x");
    install("en", &d, &[from.join("plugin.zip"), asi], 9).unwrap();
    assert!(load(&d).vise && d.join("bin/plugins/p.asi").is_file() && d.join("bin/plugins/trainer.asi").is_file());
    assert_eq!(fs::read(d.join("larp.exe")).unwrap(), b"engine");
    let _ = (fs::remove_dir_all(&d), fs::remove_dir_all(&from));
}

#[cfg(unix)]
#[test]
fn a_linked_folder_is_left_alone() {
    let (d, larp) = (dir("link"), dir("link-larp"));
    put(&larp.join("mods/a.dll"), b"larp");
    put(&larp.join("new.dll"), &library("1"));
    std::os::unix::fs::symlink(larp.join("mods"), d.join("mods")).unwrap();
    assert!(set_on("en", &d, "mods/a.dll", false).is_err());
    assert!(remove("en", &d, "mods/a.dll", 1).is_err());
    assert!(install("en", &d, &[larp.join("new.dll")], 1).is_err());
    assert_eq!(fs::read_dir(larp.join("mods")).unwrap().count(), 1);
    let _ = (fs::remove_dir_all(&d), fs::remove_dir_all(&larp));
}
