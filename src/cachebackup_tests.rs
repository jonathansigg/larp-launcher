use super::*;
use crate::paths::CACHE_DIR;
use std::sync::atomic::AtomicBool;

fn tmp(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("larp-launcher-cachebk-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&d);
    fs::create_dir_all(&d).unwrap();
    d
}

fn write(p: &Path, bytes: &[u8]) {
    fs::create_dir_all(p.parent().unwrap()).unwrap();
    fs::write(p, bytes).unwrap();
}

/// A larp folder with a small cache: pipelines (two files, one nested), shaders, dstorage.
fn larp_with_cache(name: &str) -> PathBuf {
    let d = tmp(name);
    let c = d.join(CACHE_DIR);
    write(&c.join("pipelines").join("created-pipelines.bin"), &[7u8; 3000]);
    write(&c.join("pipelines").join("blobs-windows-v1-ab-0020000000100863-plain").join("00").join("blob"), b"blob data");
    write(&c.join("shaders").join("00").join("s1"), b"shader one");
    write(&c.join("dstorage").join("data.bin"), &[1u8; 5000]);
    d
}

fn gpu(name: &str, vendor: u32, device: u32, raw: &str, shown: &str) -> GpuId {
    GpuId { name: name.into(), vendor_id: vendor, device_id: device, driver: shown.into(), driver_raw: raw.into() }
}

fn larp(v: &str) -> LarpId {
    LarpId { version: Some(v.into()), ..Default::default() }
}

fn here() -> (GpuId, LarpId) {
    (gpu("NVIDIA GeForce RTX 5080", 0x10DE, 0x2C02, "32.0.15.7680", "576.80"), larp("v1.2.6-rc.2"))
}

fn quiet(cancel: &AtomicBool) -> Progress<'_> {
    Progress { cancel, report: &|_, _| {} }
}

fn s(v: &[&str]) -> Vec<String> {
    v.iter().map(|x| x.to_string()).collect()
}

// ---------------------------------------------------------------- identity

#[test]
fn nvidia_driver_versions_read_as_nvidia_names_them() {
    // 32.0.15.7680 is 576.80, 32.0.16.2147 is 621.47
    let v = (32u64 << 48) | (15 << 16) | 7680;
    assert_eq!(driver_raw(v), "32.0.15.7680");
    assert_eq!(driver_display(0x10DE, v), "576.80");
    let w = (32u64 << 48) | (16 << 16) | 2147;
    assert_eq!(driver_display(0x10DE, w), "621.47");
    // larp's own folder name carries the same number
    assert_eq!(format!("{w:016x}"), "0020000000100863");
    // other vendors keep the file version
    assert_eq!(driver_display(0x1002, v), "32.0.15.7680");
}

#[test]
fn build_txt_names_the_releases_that_share_the_cache() {
    let txt = "LarpCity v1.2.6-rc.2 - Windows NVIDIA (FULL)\nBuilt from: main at 06c7b8573e2062678a3f8ee3e463ee9abffc2d48 (pre-release)\n\
               Shader Cache Impact: NONE vs v1.2.6-rc.1, v1.2.5 and v1.2.4 (translated shaders and pipeline blobs are reused)\n";
    assert_eq!(cache_same_as(txt), s(&["v1.2.6-rc.1", "v1.2.5", "v1.2.4"]));
    assert!(cache_same_as("Shader Cache Impact: FULL vs v1.2.5\n").is_empty());
    assert!(cache_same_as("nothing here").is_empty());
    let d = tmp("larpid");
    fs::write(d.join("BUILD.txt"), txt).unwrap();
    let id = larp_id(&d);
    assert_eq!(id.version.as_deref(), Some("v1.2.6-rc.2"));
    assert_eq!(id.commit.as_deref(), Some("06c7b8573e2062678a3f8ee3e463ee9abffc2d48"));
    assert!(!id.local_build);
    assert_eq!(id.cache_same_as.len(), 3);
    // a local build: its own commit
    fs::write(d.join("BUILD-LOCAL.txt"), "Gebaut aus git: 8ec0d4d Merge\nCommit: 8EC0D4DB8847AAA44D0F557DB93E22089D104479\n").unwrap();
    let id = larp_id(&d);
    assert!(id.local_build);
    assert_eq!(id.commit.as_deref(), Some("8ec0d4db8847aaa44d0f557db93e22089d104479"));
    let _ = fs::remove_dir_all(&d);
}

// ---------------------------------------------------------------- compatibility

#[test]
fn compare_matrix() {
    let (g, l) = here();
    let whats = |c: &Compat| c.diffs.iter().map(|d| d.what).collect::<Vec<_>>();
    // all equal: fits
    let c = compare(&g, &l, &g, &l);
    assert!(c.fits && c.diffs.is_empty());
    // another driver: does not fit, says from and to as NVIDIA names them
    let newer = gpu("NVIDIA GeForce RTX 5080", 0x10DE, 0x2C02, "32.0.15.8115", "581.15");
    let c = compare(&g, &l, &newer, &l);
    assert!(!c.fits);
    assert_eq!(c.diffs, vec![Diff { what: "driver", from: "576.80".into(), to: "581.15".into() }]);
    // another GPU (by its ids, whatever the name says)
    let other = gpu("NVIDIA GeForce RTX 5080", 0x10DE, 0x2C05, "32.0.15.7680", "576.80");
    assert_eq!(whats(&compare(&g, &l, &other, &l)), ["gpu"]);
    // without ids: by name, case-insensitive
    let a = gpu("Radeon RX 7900 XTX", 0, 0, "1.2.3.4", "1.2.3.4");
    let b = gpu("radeon rx 7900 xtx", 0, 0, "1.2.3.4", "1.2.3.4");
    assert!(compare(&a, &l, &b, &l).fits);
    let c2 = gpu("Radeon RX 7800 XT", 0, 0, "1.2.3.4", "1.2.3.4");
    assert_eq!(whats(&compare(&a, &l, &c2, &l)), ["gpu"]);
    // another larp version
    assert_eq!(whats(&compare(&g, &larp("v1.2.5"), &g, &larp("v1.3.0"))), ["larp"]);
    // ... that BUILD.txt says shares the cache: a note, still fits
    let mut cur = larp("v1.2.6-rc.2");
    cur.cache_same_as = s(&["v1.2.6-rc.1", "v1.2.5"]);
    let c = compare(&g, &larp("v1.2.5"), &g, &cur);
    assert!(c.fits);
    assert_eq!(whats(&c), ["larp_same_cache"]);
    // ... the other way round too
    let mut old = larp("v1.2.5");
    old.cache_same_as = s(&["v1.2.6-rc.2"]);
    assert!(compare(&g, &old, &g, &larp("v1.2.6-rc.2")).fits);
    // ... but not for an own build, which may change the cache
    let mut own = cur.clone();
    own.local_build = true;
    assert_eq!(whats(&compare(&g, &larp("v1.2.5"), &g, &own)), ["larp"]);
    // the same version, another state of an own build
    let mut b1 = larp("v1.2.6");
    b1.commit = Some("aaaaaaa1111".into());
    let mut b2 = larp("v1.2.6");
    b2.commit = Some("bbbbbbb2222".into());
    let c = compare(&g, &b1, &g, &b2);
    assert_eq!(whats(&c), ["larp_build"]);
    assert_eq!(c.diffs[0].from, "v1.2.6 aaaaaaa");
    // unknowns cannot be checked
    let none = GpuId::default();
    let c = compare(&none, &LarpId::default(), &g, &l);
    assert_eq!(whats(&c), ["gpu_unknown", "driver_unknown", "larp_unknown"]);
    assert!(!c.fits);
    // everything at once, in order
    let mut all = other.clone();
    all.driver_raw = "x".into();
    assert_eq!(whats(&compare(&g, &larp("v1.2.5"), &all, &larp("v1.3"))), ["gpu", "driver", "larp"]);
}

// ---------------------------------------------------------------- manifest

#[test]
fn manifest_builds_and_parses() {
    let (g, l) = here();
    let files = vec![
        CacheFile { path: "pipelines/a.bin".into(), size: 10, crc32: 1 },
        CacheFile { path: "shaders/00/b".into(), size: 5, crc32: 2 },
    ];
    let m = new_manifest(&g, &l, "2026-12-09T10:00:00", &["pipelines", "shaders"], files);
    assert_eq!(m.kind, KIND);
    assert_eq!(m.format, FORMAT);
    assert_eq!(m.total, 15);
    assert_eq!(m.launcher, env!("CARGO_PKG_VERSION"));
    assert_eq!(m.part_size("pipelines"), (10, 1));
    let json = serde_json::to_vec(&m).unwrap();
    assert_eq!(parse_manifest("en", &json).unwrap(), m);
    let bad = |f: &dyn Fn(&mut serde_json::Value)| {
        let mut v: serde_json::Value = serde_json::to_value(&m).unwrap();
        f(&mut v);
        parse_manifest("en", &serde_json::to_vec(&v).unwrap()).unwrap_err()
    };
    // a settings backup's manifest is no cache backup
    assert!(bad(&|v| v["kind"] = "settings".into()).contains("kind"));
    assert_eq!(bad(&|v| v["format"] = 9.into()), trf("en", "err.cache_format", &[("v", "9")]));
    assert!(bad(&|v| v["parts"] = serde_json::json!(["pipelines", "bin"])).contains("bin"));
    assert!(bad(&|v| v["parts"] = serde_json::json!(["shaders", "shaders"])).contains("shaders"));
    assert!(bad(&|v| v["files"][0]["path"] = "pipelines/../../bin/larp.exe".into()).contains("larp.exe"));
    assert!(bad(&|v| v["files"][0]["path"] = "dstorage/x".into()).contains("dstorage/x"), "a part the manifest does not name");
    assert!(bad(&|v| v["files"][1]["path"] = "PIPELINES/A.BIN".into()).contains("A.BIN"), "the same file twice");
    assert!(bad(&|v| v["files"][0]["path"] = "pipelines".into()).contains("pipelines"));
    assert!(parse_manifest("en", b"not json").unwrap_err().starts_with("Not a valid cache backup"));
}

// ---------------------------------------------------------------- names and space

#[test]
fn file_names_are_sanitized() {
    assert_eq!(sanitize_part("NVIDIA GeForce RTX 5080", 40), "NVIDIA-GeForce-RTX-5080");
    assert_eq!(sanitize_part("  a/b\\c:*?\"<>|d ", 40), "a-b-c-d");
    assert_eq!(sanitize_part("..", 40), "unknown");
    assert_eq!(sanitize_part("", 40), "unknown");
    assert_eq!(sanitize_part("abcdefghij", 4), "abcd");
    let (g, l) = here();
    let n = default_name(&g, &l, "2026-12-09");
    assert_eq!(n, "larp-cache-GeForce-RTX-5080-576.80-v1.2.6-rc.2-2026-12-09.zip");
    assert!(is_cache_name(&n));
    // nothing known
    let n = default_name(&GpuId::default(), &LarpId::default(), "2026-12-09");
    assert_eq!(n, "larp-cache-unknown-unknown-unknown-2026-12-09.zip");
    // an own build without a tag: the short commit
    let own = LarpId { commit: Some("8ec0d4db8847".into()), local_build: true, ..Default::default() };
    assert!(default_name(&g, &own, "2026-12-09").contains("-8ec0d4d-"));
    // odd GPU names stay one plain file name
    let odd = gpu("Intel(R) Arc(TM) A770 Graphics / \"x\"", 0x8086, 1, "31.0.101.5590", "31.0.101.5590");
    let n = default_name(&odd, &l, "2026-12-09");
    assert!(is_cache_name(&n), "{n}");
    assert!(!n.contains(' ') && !n.contains('(') && !n.contains('"'));
    for bad in ["larp-backup-2026-01-01_000000.zip", "larp-cache-.zip", "larp-cache-a b.zip", "larp-cache-a/b.zip", "larp-cache-x.zip.exe"]
    {
        assert!(!is_cache_name(bad), "{bad}");
    }
}

#[test]
fn free_space_needs_size_plus_ten_percent() {
    assert_eq!(need_with_margin(1000), 1100);
    assert_eq!(need_with_margin(u64::MAX), u64::MAX);
    assert!(space_ok(1100, Some(1100)));
    assert!(!space_ok(1100, Some(1099)));
    assert!(space_ok(1100, None), "unknown free space does not refuse");
    let d = tmp("space");
    hooks::FREE.with(|c| c.set(Some(1099)));
    let e = check_space("en", &d, 1000).unwrap_err();
    assert!(e.starts_with("Not enough free space"), "{e}");
    hooks::FREE.with(|c| c.set(Some(1100)));
    assert!(check_space("en", &d, 1000).is_ok());
    hooks::FREE.with(|c| c.set(None));
    let _ = fs::remove_dir_all(&d);
}

// ---------------------------------------------------------------- backup and restore

#[test]
fn sizes_and_collect_see_the_subfolders() {
    let d = larp_with_cache("sizes");
    let sz = sizes(&d);
    assert_eq!(sz.iter().map(|x| x.name).collect::<Vec<_>>(), SUBDIRS);
    assert_eq!((sz[0].bytes, sz[0].files, sz[0].exists), (3009, 2, true));
    assert_eq!((sz[1].bytes, sz[1].files), (10, 1));
    assert_eq!((sz[2].bytes, sz[2].files), (5000, 1));
    assert!(!sz[3].exists && sz[3].bytes == 0);
    assert_eq!(normalize(&s(&["images", "shaders", "bin", "shaders"])), ["shaders", "images"]);
    let (files, skipped) = collect(&d, &["pipelines"]);
    assert!(skipped.is_empty());
    assert_eq!(files.len(), 2);
    assert!(files.iter().all(|(n, _, _)| n.starts_with("pipelines/")));
    assert!(estimate(&[("pipelines/a".into(), 100)]) > 100);
    let _ = fs::remove_dir_all(&d);
}

#[test]
fn stored_zip_roundtrip() {
    let src = larp_with_cache("rt-src");
    let out = tmp("rt-out");
    let dest = out.join("larp-cache-test.zip");
    let (g, l) = here();
    let cancel = AtomicBool::new(false);
    let seen = std::cell::RefCell::new(Vec::new());
    let report = |d: u64, t: u64| seen.borrow_mut().push((d, t));
    let p = Progress { cancel: &cancel, report: &report };
    let r = backup("en", &src, &s(&["shaders", "pipelines"]), &g, &l, "2026-12-09T10:00:00", &dest, &p).unwrap();
    assert!(dest.is_file() && !out.join("larp-cache-test.zip.part").exists());
    assert_eq!(r.manifest.parts, s(&["pipelines", "shaders"]));
    assert_eq!(r.manifest.files.len(), 3);
    assert_eq!(r.manifest.total, 3019);
    assert_eq!(r.bytes, fs::metadata(&dest).unwrap().len());
    // progress from 0 to everything
    let seen = seen.into_inner();
    assert_eq!(seen.first(), Some(&(0, 3019)));
    assert_eq!(seen.last(), Some(&(3019, 3019)));
    // stored entries, no dstorage, the manifest's CRC32 as the zip's
    let mut a = zip::ZipArchive::new(fs::File::open(&dest).unwrap()).unwrap();
    for f in &r.manifest.files {
        let e = a.by_name(&f.path).unwrap();
        assert_eq!(e.compression(), zip::CompressionMethod::Stored);
        assert_eq!((e.size(), e.crc32()), (f.size, f.crc32));
    }
    assert!(a.by_name("dstorage/data.bin").is_err());
    drop(a);
    // read back and restore into another larp folder
    let m = read_backup("en", &dest).unwrap();
    assert_eq!(m, r.manifest);
    let dst = tmp("rt-dst");
    write(&dst.join(CACHE_DIR).join("dstorage").join("keep"), b"untouched");
    let pv = preview("en", &dest, &dst, &g, &l).unwrap();
    assert!(pv.compat.fits);
    assert_eq!(
        pv.parts.iter().map(|p| (p.name.as_str(), p.bytes, p.files)).collect::<Vec<_>>(),
        [("pipelines", 3009, 2), ("shaders", 10, 1)]
    );
    let out_r = restore("en", &dest, &dst, &s(&["pipelines", "shaders", "dstorage"]), "20261209_100000", &quiet(&cancel)).unwrap();
    assert_eq!((out_r.files, out_r.bytes), (3, 3019));
    assert_eq!(out_r.parts, s(&["pipelines", "shaders"]), "dstorage is not in the backup");
    let c = dst.join(CACHE_DIR);
    assert_eq!(fs::read(c.join("pipelines").join("created-pipelines.bin")).unwrap(), vec![7u8; 3000]);
    assert_eq!(
        fs::read(c.join("pipelines").join("blobs-windows-v1-ab-0020000000100863-plain").join("00").join("blob")).unwrap(),
        b"blob data"
    );
    assert_eq!(fs::read(c.join("shaders").join("00").join("s1")).unwrap(), b"shader one");
    assert_eq!(fs::read(c.join("dstorage").join("keep")).unwrap(), b"untouched");
    assert!(!fs::read_dir(&dst).unwrap().flatten().any(|e| e.file_name().to_string_lossy().starts_with(ASIDE_PREFIX)), "aside folder gone");
    for d in [src, out, dst] {
        let _ = fs::remove_dir_all(d);
    }
}

#[test]
fn backup_refuses_nothing_chosen_empty_and_no_space_and_stops_on_cancel() {
    let src = larp_with_cache("refuse");
    let out = tmp("refuse-out");
    let dest = out.join("c.zip");
    let (g, l) = here();
    let cancel = AtomicBool::new(false);
    let e = backup("en", &src, &s(&["bin"]), &g, &l, "t", &dest, &quiet(&cancel)).unwrap_err();
    assert_eq!(e, tr("en", "err.cache_none_chosen"));
    let e = backup("en", &src, &s(&["images"]), &g, &l, "t", &dest, &quiet(&cancel)).unwrap_err();
    assert_eq!(e, tr("en", "err.cache_empty"));
    hooks::FREE.with(|c| c.set(Some(10)));
    let e = backup("en", &src, &s(&["pipelines"]), &g, &l, "t", &dest, &quiet(&cancel)).unwrap_err();
    hooks::FREE.with(|c| c.set(None));
    assert!(e.starts_with("Not enough free space"), "{e}");
    cancel.store(true, Ordering::SeqCst);
    let e = backup("en", &src, &s(&["pipelines"]), &g, &l, "t", &dest, &quiet(&cancel)).unwrap_err();
    assert_eq!(e, tr("en", "err.cache_cancelled"));
    assert!(!dest.exists() && !out.join("c.zip.part").exists(), "nothing left behind");
    let _ = fs::remove_dir_all(&src);
    let _ = fs::remove_dir_all(&out);
}

#[test]
fn zip64_headers_for_large_entries() {
    assert!(needs_zip64(5 * 1024 * 1024 * 1024));
    assert!(needs_zip64(0xFFFF_FFFF));
    assert!(!needs_zip64(0xFFFF_FFFE));
    assert!(!needs_zip64(0));
    // a small file written as a 4 GiB one would be: the local header points to the zip64 field
    let src = tmp("z64");
    write(&src.join(CACHE_DIR).join("dstorage").join("data.bin"), b"0123456789");
    let out = tmp("z64-out");
    let dest = out.join("c.zip");
    let (g, l) = here();
    let cancel = AtomicBool::new(false);
    hooks::FORCE_ZIP64.with(|c| c.set(true));
    let r = backup("en", &src, &s(&["dstorage"]), &g, &l, "t", &dest, &quiet(&cancel));
    hooks::FORCE_ZIP64.with(|c| c.set(false));
    r.unwrap();
    let bytes = fs::read(&dest).unwrap();
    assert_eq!(&bytes[0..4], &[0x50, 0x4b, 0x03, 0x04], "local file header first");
    let u16_at = |i: usize| u16::from_le_bytes([bytes[i], bytes[i + 1]]);
    let u32_at = |i: usize| u32::from_le_bytes(bytes[i..i + 4].try_into().unwrap());
    let u64_at = |i: usize| u64::from_le_bytes(bytes[i..i + 8].try_into().unwrap());
    assert_eq!(u16_at(8), 0, "stored");
    assert_eq!(u32_at(18), 0xFFFF_FFFF, "compressed size in the zip64 field");
    assert_eq!(u32_at(22), 0xFFFF_FFFF, "uncompressed size in the zip64 field");
    let name_len = u16_at(26) as usize;
    assert_eq!(&bytes[30..30 + name_len], b"dstorage/data.bin");
    let extra = 30 + name_len;
    assert!(u16_at(28) >= 20, "an extra field with room for two sizes");
    assert_eq!(u16_at(extra), 0x0001, "zip64 extended information");
    assert_eq!(u64_at(extra + 4), 10, "uncompressed size");
    assert_eq!(u64_at(extra + 12), 10, "compressed size");
    // and it reads back
    let m = read_backup("en", &dest).unwrap();
    assert_eq!(m.files[0].size, 10);
    let dst = tmp("z64-dst");
    restore("en", &dest, &dst, &s(&["dstorage"]), "x", &quiet(&cancel)).unwrap();
    assert_eq!(fs::read(dst.join(CACHE_DIR).join("dstorage").join("data.bin")).unwrap(), b"0123456789");
    for d in [src, out, dst] {
        let _ = fs::remove_dir_all(d);
    }
}

/// A backup of `larp_with_cache` and a target larp folder with an older cache.
fn restore_setup(name: &str) -> (PathBuf, PathBuf, PathBuf) {
    let src = larp_with_cache(&format!("{name}-src"));
    let out = tmp(&format!("{name}-out"));
    let dest = out.join("c.zip");
    let (g, l) = here();
    let cancel = AtomicBool::new(false);
    backup("en", &src, &s(&["pipelines", "shaders"]), &g, &l, "t", &dest, &quiet(&cancel)).unwrap();
    let _ = fs::remove_dir_all(&src);
    let dst = tmp(&format!("{name}-dst"));
    let c = dst.join(CACHE_DIR);
    write(&c.join("pipelines").join("old"), b"old pipelines");
    write(&c.join("shaders").join("old"), b"old shaders");
    write(&c.join("dstorage").join("old"), b"old dstorage");
    (out, dest, dst)
}

fn old_cache_intact(dst: &Path) {
    let c = dst.join(CACHE_DIR);
    assert_eq!(fs::read(c.join("pipelines").join("old")).unwrap(), b"old pipelines");
    assert!(!c.join("pipelines").join("created-pipelines.bin").exists(), "nothing new stayed");
    assert_eq!(fs::read(c.join("shaders").join("old")).unwrap(), b"old shaders");
    assert!(!c.join("shaders").join("00").exists());
    assert_eq!(fs::read(c.join("dstorage").join("old")).unwrap(), b"old dstorage");
}

fn asides(dst: &Path) -> Vec<PathBuf> {
    fs::read_dir(dst).unwrap().flatten().filter(|e| e.file_name().to_string_lossy().starts_with(ASIDE_PREFIX)).map(|e| e.path()).collect()
}

#[test]
fn a_failed_restore_puts_the_old_cache_back() {
    let (out, dest, dst) = restore_setup("rb");
    let cancel = AtomicBool::new(false);
    hooks::FAIL_AT_FILE.with(|c| c.set(Some(2)));
    let e = restore("en", &dest, &dst, &s(&["pipelines", "shaders"]), "s1", &quiet(&cancel)).unwrap_err();
    hooks::FAIL_AT_FILE.with(|c| c.set(None));
    assert_eq!(e, trf("en", "err.cache_restored", &[("e", "injected failure")]));
    old_cache_intact(&dst);
    assert!(asides(&dst).is_empty(), "the aside folder goes once all is back");
    // a cancel does the same
    cancel.store(true, Ordering::SeqCst);
    let e = restore("en", &dest, &dst, &s(&["pipelines"]), "s2", &quiet(&cancel)).unwrap_err();
    assert!(e.contains(tr("en", "err.cache_cancelled")), "{e}");
    old_cache_intact(&dst);
    // and a restore that works replaces only the chosen folders
    cancel.store(false, Ordering::SeqCst);
    restore("en", &dest, &dst, &s(&["shaders"]), "s3", &quiet(&cancel)).unwrap();
    let c = dst.join(CACHE_DIR);
    assert!(!c.join("shaders").join("old").exists());
    assert_eq!(fs::read(c.join("shaders").join("00").join("s1")).unwrap(), b"shader one");
    assert_eq!(fs::read(c.join("pipelines").join("old")).unwrap(), b"old pipelines");
    assert!(asides(&dst).is_empty());
    let _ = fs::remove_dir_all(&out);
    let _ = fs::remove_dir_all(&dst);
}

#[test]
fn a_rollback_that_cannot_move_back_keeps_the_aside_folder() {
    let (out, dest, dst) = restore_setup("rb2");
    let cancel = AtomicBool::new(false);
    hooks::FAIL_AT_FILE.with(|c| c.set(Some(0)));
    hooks::FAIL_MOVE_BACK.with(|c| c.set(true));
    let e = restore("en", &dest, &dst, &s(&["pipelines", "shaders"]), "s1", &quiet(&cancel)).unwrap_err();
    hooks::FAIL_AT_FILE.with(|c| c.set(None));
    hooks::FAIL_MOVE_BACK.with(|c| c.set(false));
    let a = asides(&dst);
    assert_eq!(a.len(), 1);
    assert!(e.contains(&a[0].display().to_string()), "{e}");
    assert_eq!(fs::read(a[0].join("pipelines").join("old")).unwrap(), b"old pipelines", "nothing lost");
    assert_eq!(fs::read(a[0].join("shaders").join("old")).unwrap(), b"old shaders");
    let _ = fs::remove_dir_all(&out);
    let _ = fs::remove_dir_all(&dst);
}

#[test]
fn a_damaged_or_crafted_backup_is_refused() {
    let (out, dest, dst) = restore_setup("bad");
    let cancel = AtomicBool::new(false);
    // a flipped byte in the stored data: the CRC check stops it, the old cache comes back
    let mut bytes = fs::read(&dest).unwrap();
    let at = bytes.windows(10).position(|w| w == b"shader one").unwrap();
    bytes[at] = b'S';
    let broken = out.join("broken.zip");
    fs::write(&broken, &bytes).unwrap();
    let e = restore("en", &broken, &dst, &s(&["shaders"]), "s1", &quiet(&cancel)).unwrap_err();
    assert!(e.contains("shaders/00/s1"), "{e}");
    old_cache_intact(&dst);
    // an entry the manifest does not list
    let m = read_backup("en", &dest).unwrap();
    let crafted = out.join("crafted.zip");
    {
        let mut w = zip::ZipWriter::new(fs::File::create(&crafted).unwrap());
        let o = zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Stored);
        w.start_file("pipelines/../../bin/larp.exe", o).unwrap();
        w.write_all(b"x").unwrap();
        w.start_file(MANIFEST_FILE, o).unwrap();
        w.write_all(&serde_json::to_vec(&m).unwrap()).unwrap();
        w.finish().unwrap();
    }
    assert!(read_backup("en", &crafted).unwrap_err().contains("larp.exe"));
    // a settings backup is no cache backup
    let settings = out.join("settings.zip");
    {
        let mut w = zip::ZipWriter::new(fs::File::create(&settings).unwrap());
        w.start_file(MANIFEST_FILE, zip::write::SimpleFileOptions::default()).unwrap();
        w.write_all(br#"{"format":1,"launcher":"0.3.1","created":"x","parts":{"settings":true,"saves":false},"files":[]}"#).unwrap();
        w.finish().unwrap();
    }
    assert!(read_backup("en", &settings).is_err());
    // a listed file missing from the zip
    let short = out.join("short.zip");
    {
        let mut w = zip::ZipWriter::new(fs::File::create(&short).unwrap());
        w.start_file(MANIFEST_FILE, zip::write::SimpleFileOptions::default()).unwrap();
        w.write_all(&serde_json::to_vec(&m).unwrap()).unwrap();
        w.finish().unwrap();
    }
    assert!(read_backup("en", &short).unwrap_err().starts_with("A file is missing"));
    let _ = fs::remove_dir_all(&out);
    let _ = fs::remove_dir_all(&dst);
}

#[test]
fn restore_refuses_too_little_space_before_touching_anything() {
    let (out, dest, dst) = restore_setup("nospace");
    let cancel = AtomicBool::new(false);
    hooks::FREE.with(|c| c.set(Some(100)));
    let e = restore("en", &dest, &dst, &s(&["pipelines"]), "s1", &quiet(&cancel)).unwrap_err();
    hooks::FREE.with(|c| c.set(None));
    assert!(e.starts_with("Not enough free space"), "{e}");
    old_cache_intact(&dst);
    assert!(asides(&dst).is_empty());
    let _ = fs::remove_dir_all(&out);
    let _ = fs::remove_dir_all(&dst);
}

// ---------------------------------------------------------------- copy into another installation

/// The driver larp_with_cache's blob folder was made with (0020000000100863: 32.0.16.2147).
fn this_pc() -> GpuId {
    gpu("NVIDIA GeForce RTX 5080", 0x10DE, 0x2C02, "32.0.16.2147", "621.47")
}

fn names_under(d: &Path) -> Vec<String> {
    let mut out = Vec::new();
    walk(d, "", &mut out);
    out.into_iter().map(|(r, _, _)| r).collect()
}

#[test]
fn blob_folders_name_their_driver() {
    assert_eq!(blob_dir_driver("blobs-windows-v1-ab-0020000000100863-plain"), Some(0x0020_0000_0010_0863));
    let full = format!("blobs-windows-v1-{}-0020000000100863-pix", "0f".repeat(32));
    assert_eq!(blob_dir_driver(&full), Some(0x0020_0000_0010_0863));
    for other in [
        "blobs",
        "blobs-pix",
        "blobs-0123456789abcdef",
        "blobs-windows-v1-ab-123-plain",
        "blobs-windows-v1-ab-0020000000100863",
        "blobs-windows-v1--0020000000100863-plain",
        "blobs-windows-v1-ab-0000000000000000-plain",
        "blobs-windows-v1-ab-002000000010086g-plain",
        "created-pipelines.bin",
    ] {
        assert_eq!(blob_dir_driver(other), None, "{other}");
    }
    let d = larp_with_cache("drivers");
    fs::create_dir_all(d.join(CACHE_DIR).join("pipelines").join("blobs-windows-v1-cd-00200000000f1e00-plain")).unwrap();
    fs::create_dir_all(d.join(CACHE_DIR).join("pipelines").join("blobs-pix")).unwrap();
    let drivers = blob_drivers(&d);
    assert_eq!(drivers, vec![0x0020_0000_000f_1e00, 0x0020_0000_0010_0863]);
    // one of them is this PC's: fits; shown as NVIDIA names them
    let c = driver_check(&drivers, &this_pc());
    assert!(c.fits);
    assert_eq!(c.recorded, ["576.80", "621.47"]);
    assert_eq!(c.current, "621.47");
    // none of them: does not fit
    let newer = gpu("NVIDIA GeForce RTX 5080", 0x10DE, 0x2C02, "32.0.16.3000", "630.00");
    assert!(!driver_check(&drivers, &newer).fits);
    // nothing recorded, or this PC's driver unknown: nothing says no
    assert!(driver_check(&[], &newer).fits);
    assert!(driver_check(&drivers, &GpuId::default()).fits);
    assert!(blob_drivers(&tmp("drivers-none")).is_empty());
    let _ = fs::remove_dir_all(&d);
}

#[test]
fn copy_blocker_says_why_a_copy_would_not_help() {
    let d = larp_with_cache("blocker");
    let pc = this_pc();
    assert_eq!(copy_blocker(&d, &pc, &larp("v1.2.6"), &larp("v1.2.6")), None);
    // another driver than the blobs'
    let newer = gpu("NVIDIA GeForce RTX 5080", 0x10DE, 0x2C02, "32.0.16.3000", "630.00");
    let b = copy_blocker(&d, &newer, &larp("v1.2.6"), &larp("v1.2.6")).unwrap();
    assert_eq!((b.what, b.from.as_str(), b.to.as_str()), ("driver", "621.47", "630.00"));
    // another larp version
    let b = copy_blocker(&d, &pc, &larp("v1.2.5"), &larp("v1.2.6")).unwrap();
    assert_eq!((b.what, b.from.as_str(), b.to.as_str()), ("larp", "v1.2.5", "v1.2.6"));
    // ... unless BUILD.txt says they share the cache
    let shared = LarpId { cache_same_as: s(&["v1.2.5"]), ..larp("v1.2.6") };
    assert_eq!(copy_blocker(&d, &pc, &larp("v1.2.5"), &shared), None);
    // a version unknown on one side
    assert_eq!(copy_blocker(&d, &pc, &larp("v1.2.6"), &LarpId::default()).unwrap().what, "larp_unknown");
    let _ = fs::remove_dir_all(&d);
}

#[test]
fn copy_plan_takes_pipelines_and_shaders_without_other_drivers_blobs() {
    let d = larp_with_cache("plan");
    write(&d.join(CACHE_DIR).join("pipelines").join("blobs-windows-v1-cd-00200000000f1e00-plain").join("00").join("old"), b"old driver");
    write(&d.join(CACHE_DIR).join("pipelines").join("blobs-pix").join("p"), b"pix");
    let names = |g: &GpuId| copy_plan(&d, g).into_iter().map(|(r, _, _)| r).collect::<Vec<_>>();
    assert_eq!(
        names(&this_pc()),
        [
            "pipelines/blobs-pix/p",
            "pipelines/blobs-windows-v1-ab-0020000000100863-plain/00/blob",
            "pipelines/created-pipelines.bin",
            "shaders/00/s1",
        ]
    );
    // this PC's driver unknown: every blob folder goes along
    assert_eq!(names(&GpuId::default()).len(), 5);
    let _ = fs::remove_dir_all(&d);
}

#[test]
fn copy_cache_moves_only_complete_folders_into_place() {
    let from = larp_with_cache("copy-from");
    let to = tmp("copy-to");
    // left over from a killed copy
    write(&to.join(COPY_TMP).join("pipelines").join("half"), b"half");
    let cancel = AtomicBool::new(false);
    let seen = std::cell::RefCell::new(Vec::new());
    let report = |d: u64, t: u64| seen.borrow_mut().push((d, t));
    let out = copy_cache("en", &from, &to, &this_pc(), &Progress { cancel: &cancel, report: &report }).unwrap();
    assert_eq!(out, CopyOutcome { files: 3, bytes: 3019, parts: s(&["pipelines", "shaders"]), kept: vec![] });
    let c = to.join(CACHE_DIR);
    assert_eq!(
        fs::read(c.join("pipelines").join("blobs-windows-v1-ab-0020000000100863-plain").join("00").join("blob")).unwrap(),
        b"blob data"
    );
    assert_eq!(fs::read(c.join("shaders").join("00").join("s1")).unwrap(), b"shader one");
    assert!(!c.join("dstorage").exists(), "only pipelines and shaders");
    assert!(!to.join(COPY_TMP).exists(), "no temp folder stays");
    assert_eq!(seen.borrow().last(), Some(&(3019, 3019)));
    assert_eq!(names_under(&from.join(CACHE_DIR)).len(), 4, "the source is untouched");
    let _ = fs::remove_dir_all(&from);
    let _ = fs::remove_dir_all(&to);
}

#[test]
fn copy_cache_keeps_what_the_target_has() {
    let from = larp_with_cache("keep-from");
    let to = tmp("keep-to");
    write(&to.join(CACHE_DIR).join("shaders").join("mine"), b"own");
    // an empty folder makes way
    fs::create_dir_all(to.join(CACHE_DIR).join("pipelines")).unwrap();
    let cancel = AtomicBool::new(false);
    let out = copy_cache("en", &from, &to, &this_pc(), &quiet(&cancel)).unwrap();
    assert_eq!((out.files, out.parts.clone(), out.kept.clone()), (2, s(&["pipelines"]), s(&["shaders"])));
    assert_eq!(names_under(&to.join(CACHE_DIR).join("shaders")), ["/mine"]);
    // both there now: nothing to copy
    let again = copy_cache("en", &from, &to, &this_pc(), &quiet(&cancel)).unwrap();
    assert_eq!((again.files, again.kept.len()), (0, 2));
    let _ = fs::remove_dir_all(&from);
    let _ = fs::remove_dir_all(&to);
}

#[test]
fn a_failed_or_cancelled_copy_leaves_nothing_behind() {
    let from = larp_with_cache("fail-from");
    let to = tmp("fail-to");
    let cancel = AtomicBool::new(false);
    // fails at the last file: the first two were written to the temp folder only
    hooks::FAIL_AT_FILE.with(|c| c.set(Some(2)));
    let e = copy_cache("en", &from, &to, &this_pc(), &quiet(&cancel));
    hooks::FAIL_AT_FILE.with(|c| c.set(None));
    assert_eq!(e.unwrap_err(), "injected failure");
    assert!(!to.join(CACHE_DIR).join("pipelines").exists() && !to.join(CACHE_DIR).join("shaders").exists());
    assert!(!to.join(COPY_TMP).exists());
    // cancelled
    cancel.store(true, Ordering::SeqCst);
    let e = copy_cache("en", &from, &to, &this_pc(), &quiet(&cancel)).unwrap_err();
    assert_eq!(e, "Cancelled");
    assert!(!to.join(CACHE_DIR).join("pipelines").exists() && !to.join(COPY_TMP).exists());
    cancel.store(false, Ordering::SeqCst);
    // too little space: refused before anything is written
    hooks::FREE.with(|c| c.set(Some(3000)));
    let e = copy_cache("en", &from, &to, &this_pc(), &quiet(&cancel)).unwrap_err();
    hooks::FREE.with(|c| c.set(None));
    assert!(e.starts_with("Not enough free space"), "{e}");
    assert!(!to.join(COPY_TMP).exists() && !to.join(CACHE_DIR).exists());
    // no cache at the source
    let empty = tmp("fail-empty");
    assert_eq!(copy_cache("en", &empty, &to, &this_pc(), &quiet(&cancel)).unwrap_err(), tr("en", "err.cache_empty"));
    for d in [from, to, empty] {
        let _ = fs::remove_dir_all(&d);
    }
}

// ---------------------------------------------------------------- the UI's texts

/// Every `cachebk.` key cachebackup.js and index.html use exists in all six languages, and
/// cachebackup.js is loaded before app.js.
#[test]
fn ui_cache_backup_keys_exist() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("ui");
    let i18n = fs::read_to_string(root.join("i18n.js")).unwrap();
    // the keys per language block (`  de: {` … `  },`)
    let mut langs: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    let mut cur: Option<String> = None;
    for line in i18n.lines() {
        if let Some(c) = &cur {
            let t = line.trim();
            if t == "}," || t == "}" {
                cur = None;
            } else if let Some(rest) = line.strip_prefix("    \"") {
                langs.get_mut(c).unwrap().insert(rest[..rest.find('"').unwrap()].to_string());
            }
        } else if let Some(head) = line.strip_prefix("  ").and_then(|l| l.strip_suffix(": {")) {
            let l = head.trim_matches('"');
            if crate::i18n::LANGS.contains(&l) {
                langs.insert(l.to_string(), BTreeSet::new());
                cur = Some(l.to_string());
            }
        }
    }
    assert_eq!(langs.len(), crate::i18n::LANGS.len());
    let mut used = BTreeSet::new();
    for file in ["cachebackup.js", "index.html"] {
        let src = fs::read_to_string(root.join(file)).unwrap();
        for (pos, _) in src.match_indices('"') {
            let rest = &src[pos + 1..];
            let Some(end) = rest.find('"') else { continue };
            let lit = &rest[..end];
            if lit.starts_with("cachebk.") && lit.bytes().all(|b| b.is_ascii_lowercase() || b == b'.' || b == b'_') {
                used.insert(lit.to_string());
            }
        }
    }
    // `cachebk.d_${what}`: Diff::what, `cachebk.part_${name}` and `cachebk.phase_${phase}`
    for w in ["gpu", "driver", "larp", "larp_build", "larp_same_cache", "gpu_unknown", "driver_unknown", "larp_unknown"] {
        used.insert(format!("cachebk.d_{w}"));
    }
    for p in SUBDIRS {
        used.insert(format!("cachebk.part_{p}"));
    }
    for p in ["backup", "restore", "upload"] {
        used.insert(format!("cachebk.phase_{p}"));
    }
    assert!(used.len() > 40, "only {} keys found", used.len());
    for key in &used {
        for (l, keys) in &langs {
            assert!(keys.contains(key), "{l}: unknown key {key}");
        }
    }
    let html = fs::read_to_string(root.join("index.html")).unwrap();
    let at = |s: &str| html.find(&format!("<script src=\"{s}\"></script>")).unwrap_or_else(|| panic!("{s} not loaded"));
    assert!(at("cachebackup.js") < at("app.js"));
}

// ---------------------------------------------------------------- the real cache (manual)

/// Reads the sizes of the real `%LOCALAPPDATA%\larp\cache` (or `LARP_LAUNCHER_DIR`'s); reads
/// only. `cargo test real_cache_sizes -- --ignored --nocapture`
#[test]
#[ignore]
fn real_cache_sizes() {
    let dir = crate::paths::larp_dir_override().unwrap_or_else(crate::paths::default_larp_dir);
    let start = Instant::now();
    let s = sizes(&dir);
    let total: u64 = s.iter().map(|x| x.bytes).sum();
    println!("{}", dir.join(CACHE_DIR).display());
    for x in &s {
        println!("  {:<10} {:>10} files  {:>12} bytes  {}", x.name, x.files, x.bytes, fmt_size(x.bytes));
    }
    println!("  total {} in {:.1} s", fmt_size(total), start.elapsed().as_secs_f64());
    let g = detect_gpu();
    let l = larp_id(&dir);
    println!("  gpu {:?} {:04x}:{:04x} driver {} ({})", g.name, g.vendor_id, g.device_id, g.driver, g.driver_raw);
    println!("  larp {:?} commit {:?} local {} same cache as {:?}", l.version, l.commit, l.local_build, l.cache_same_as);
    println!("  default name {}", default_name(&g, &l, "2026-12-09"));
}
