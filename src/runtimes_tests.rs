use super::*;
use crate::mods::sha256_hex;
use std::cell::{Cell, RefCell};

fn tmp(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("larp-launcher-runtimes-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&d);
    fs::create_dir_all(&d).unwrap();
    d
}

/// A runtime of two small files, as single downloads or in a zip.
fn small(archive: Option<&[u8]>, included: bool) -> Runtime {
    let leak = |s: String| -> &'static str { Box::leak(s.into_boxed_str()) };
    let file = |name: &'static str, text: &str| File {
        name,
        size: text.len() as u64,
        sha256: leak(sha256_hex(text.as_bytes())),
        path: leak(format!("x/{name}")),
    };
    Runtime {
        id: "small",
        name: "Small",
        version: "1",
        dir: "bin/small",
        included,
        nvidia: true,
        page: "https://example.org",
        from: match archive {
            Some(z) => From::Archive { url: "https://example.org/a/small.zip", size: z.len() as u64, sha256: leak(sha256_hex(z)) },
            None => From::Files { base: "https://example.org/files" },
        },
        files: Box::leak(Box::new([file("a.dll", "AAA"), file("b.dll", "BBBB")])),
    }
}

/// Installs with canned answers (`url` -> bytes), checked as the real download does.
fn run(install: &Path, rt: &Runtime, answers: &[(&str, &[u8])], stop: bool) -> (Result<(), String>, Vec<String>) {
    let asked = RefCell::new(Vec::new());
    let fetch = |host: &str, a: &Asset, dest: &Path| {
        assert_eq!(host, "example.org");
        asked.borrow_mut().push(a.url.clone());
        let bytes = answers.iter().find(|(u, _)| *u == a.url).map(|(_, b)| *b).ok_or("HTTP 404")?;
        fs::write(dest, bytes).unwrap();
        install::verify_file("en", dest, a.size, a.sha256.as_deref())
    };
    let hooks = Hooks {
        line: &|_| {},
        progress: &|_, _| {},
        cancel: &AtomicBool::new(false),
        before_write: &|| if stop { Err("larp runs".into()) } else { Ok(()) },
    };
    let dl = install.join("dl");
    let r = install_with("en", install, rt, &dl, &hooks, &fetch);
    assert!(fs::read_dir(&dl).map_or(true, |mut d| d.next().is_none()), "the download folder is empty again");
    (r, asked.into_inner())
}

const A: &str = "https://example.org/files/x/a.dll";
const B: &str = "https://example.org/files/x/b.dll";

#[test]
fn the_table_is_sound() {
    let mut ids = std::collections::BTreeSet::new();
    for r in RUNTIMES {
        assert!(ids.insert(r.id), "{}", r.id);
        assert!(r.dir.starts_with("bin") && !r.dir.contains(".."), "{}", r.dir);
        assert!(r.page.starts_with("https://"));
        let sum = |s: &str| s.len() == 64 && s.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b));
        match r.from {
            From::Archive { url, size, sha256 } => assert!(url.starts_with("https://") && size > 0 && sum(sha256)),
            // a fixed commit, never a branch
            From::Files { base } => {
                assert!(base.starts_with("https://raw.githubusercontent.com/") && base.split('/').any(|p| p.len() == 40), "{base}")
            }
        }
        for f in r.files {
            assert!(f.name.ends_with(".dll") && !f.name.contains('/') && f.size > 0 && sum(f.sha256), "{}", f.name);
            // an update of larp may replace them, but they are never user data
            assert!(!install::is_protected(Path::new(&format!("{}/{}", r.dir, f.name)), true, true, ""));
        }
    }
}

#[test]
fn states_and_recommendation() {
    let d = tmp("states");
    let rt = small(None, true);
    let dir = d.join("bin/small");
    let s = status(&d, &rt, Some(Vendor::Nvidia));
    assert_eq!((s.state, s.missing.len(), s.download, s.recommended, s.removable), (State::Missing, 2, 7, true, false));
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join("a.dll"), "AAA").unwrap();
    let s = status(&d, &rt, Some(Vendor::Amd));
    assert_eq!((s.state, s.missing.as_slice(), s.download, s.recommended), (State::Missing, &["b.dll"][..], 4, false));
    // the same size, other bytes
    fs::write(dir.join("b.dll"), "bbbb").unwrap();
    let s = status(&d, &rt, None);
    assert_eq!((s.state, s.different.as_slice(), s.recommended), (State::Different, &["b.dll"][..], true));
    fs::write(dir.join("b.dll"), "BBBB").unwrap();
    let s = status(&d, &rt, None);
    assert_eq!((s.state, s.download), (State::Verified, 0));
    let _ = fs::remove_dir_all(&d);
}

#[test]
fn installs_only_what_is_needed_and_keeps_the_old_file() {
    let d = tmp("install");
    let rt = small(None, true);
    let dir = d.join("bin/small");
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join("a.dll"), "AAA").unwrap();
    fs::write(dir.join("b.dll"), "mine").unwrap();
    let (r, asked) = run(&d, &rt, &[(A, b"AAA"), (B, b"BBBB")], false);
    r.unwrap();
    assert_eq!(asked, [B]);
    assert_eq!(status(&d, &rt, None).state, State::Verified);
    assert_eq!(fs::read_to_string(dir.join("b.dll.bak")).unwrap(), "mine");
    // nothing to do: nothing asked
    assert!(run(&d, &rt, &[], false).1.is_empty());
    let _ = fs::remove_dir_all(&d);
}

#[test]
fn a_wrong_download_or_a_running_game_changes_nothing() {
    let d = tmp("refused");
    let rt = small(None, true);
    let dir = d.join("bin/small");
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join("a.dll"), "mine").unwrap();
    let names = || fs::read_dir(&dir).unwrap().map(|e| e.unwrap().file_name().into_string().unwrap()).collect::<Vec<_>>();
    // the second file is not the official one
    assert!(run(&d, &rt, &[(A, b"AAA"), (B, b"evil")], false).0.is_err());
    assert_eq!(names(), ["a.dll"]);
    assert!(run(&d, &rt, &[(A, b"AAA")], false).0.is_err());
    assert_eq!(run(&d, &rt, &[(A, b"AAA"), (B, b"BBBB")], true).0.unwrap_err(), "larp runs");
    assert_eq!(names(), ["a.dll"]);
    assert_eq!(fs::read_to_string(dir.join("a.dll")).unwrap(), "mine");
    let _ = fs::remove_dir_all(&d);
}

fn zip_of(files: &[(&str, &[u8])]) -> Vec<u8> {
    use std::io::Write;
    let mut w = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
    for (name, bytes) in files {
        w.start_file(*name, zip::write::SimpleFileOptions::default()).unwrap();
        w.write_all(bytes).unwrap();
    }
    w.finish().unwrap().into_inner()
}

#[test]
fn an_archive_gives_only_its_listed_files() {
    let d = tmp("archive");
    let z = zip_of(&[("x/a.dll", b"AAA"), ("x/b.dll", b"BBBB"), ("x/other.exe", b"no")]);
    let rt = small(Some(&z), false);
    run(&d, &rt, &[("https://example.org/a/small.zip", &z)], false).0.unwrap();
    let s = status(&d, &rt, None);
    assert_eq!((s.state, s.recommended, s.removable), (State::Verified, false, true));
    assert_eq!(fs::read_dir(d.join("bin/small")).unwrap().count(), 2);
    // the pinned archive with another file inside is refused
    let d2 = tmp("archive-bad");
    let z = zip_of(&[("x/a.dll", b"AAA"), ("x/b.dll", b"EVIL")]);
    assert!(run(&d2, &small(Some(&z), false), &[("https://example.org/a/small.zip", &z)], false).0.is_err());
    assert!(!d2.join("bin/small").exists());
    let _ = fs::remove_dir_all(&d);
    let _ = fs::remove_dir_all(&d2);
}

#[test]
fn removing_keeps_changed_files() {
    let d = tmp("remove");
    let rt = small(None, false);
    let dir = d.join("bin/small");
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join("a.dll"), "AAA").unwrap();
    fs::write(dir.join("b.dll"), "mine").unwrap();
    assert_eq!(remove("en", &d, &rt).unwrap(), ["b.dll"]);
    assert!(!dir.join("a.dll").exists() && dir.join("b.dll").exists());
    fs::write(dir.join("b.dll"), "BBBB").unwrap();
    assert!(remove("en", &d, &rt).unwrap().is_empty());
    assert!(!dir.exists());
    let _ = fs::remove_dir_all(&d);
}

#[cfg(unix)]
#[test]
fn a_linked_folder_is_refused() {
    let (d, elsewhere) = (tmp("link"), tmp("link-target"));
    fs::create_dir_all(d.join("bin")).unwrap();
    std::os::unix::fs::symlink(&elsewhere, d.join("bin/small")).unwrap();
    let rt = small(None, false);
    assert!(run(&d, &rt, &[(A, b"AAA"), (B, b"BBBB")], false).0.is_err());
    assert!(remove("en", &d, &rt).is_err());
    assert!(fs::read_dir(&elsewhere).unwrap().next().is_none());
    let _ = fs::remove_dir_all(&d);
    let _ = fs::remove_dir_all(&elsewhere);
}

/// Every runtime from its maker into an empty folder (about 550 MB):
/// `cargo test -- --ignored runtimes_for_real`
#[test]
#[ignore = "network"]
fn runtimes_for_real() {
    let d = tmp("real");
    let lines = Cell::new(0);
    let hooks = Hooks {
        line: &|l| {
            lines.set(lines.get() + 1);
            println!("{l}");
        },
        progress: &|_, _| {},
        cancel: &AtomicBool::new(false),
        before_write: &|| Ok(()),
    };
    for r in RUNTIMES {
        install("en", &d, r, &d.join("dl"), &hooks).unwrap();
        assert_eq!(status(&d, r, None).state, State::Verified, "{}", r.id);
    }
    assert!(lines.get() > 0);
    let _ = fs::remove_dir_all(&d);
}
