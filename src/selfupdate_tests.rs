use super::*;
use std::cell::Cell;
use std::fs;

fn temp(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("larp-launcher-selfupdate-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&d);
    fs::create_dir_all(&d).unwrap();
    d
}

const SHA_A: &str = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
const SHA_B: &str = "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb";

fn asset(name: &str, digest: Option<&str>) -> String {
    let d = digest.map(|d| format!(r#","digest":"sha256:{d}""#)).unwrap_or_default();
    let size = if name.ends_with(".sha256") { 100 } else { 1234 };
    format!(
        r#"{{"name":"{name}","size":{size},"browser_download_url":"https://github.com/jonathansigg/larp-launcher/releases/download/x/{name}"{d}}}"#
    )
}

fn release(tag: &str, prerelease: bool, assets: &[String]) -> String {
    format!(r#"{{"tag_name":"{tag}","draft":false,"prerelease":{prerelease},"assets":[{}]}}"#, assets.join(","))
}

fn pair(v: &str, digest: Option<&str>) -> Vec<String> {
    vec![asset(&format!("larp-launcher-v{v}.exe"), digest), asset(&format!("larp-launcher-v{v}.exe.sha256"), None)]
}

fn list(releases: &[String]) -> String {
    format!("[{}]", releases.join(","))
}

fn sha_text(hash: &str, v: &str) -> impl Fn(&Asset) -> Result<String, String> {
    let text = format!("{hash}  larp-launcher-v{v}.exe\n");
    move |_| Ok(text.clone())
}

#[test]
fn semver_compare() {
    let v = |s| parse_version(s).unwrap();
    assert!(v("0.3.0") < v("0.3.1"));
    assert!(v("0.3.1") < v("0.10.0"));
    assert!(v("v1.0.0") > v("0.99.99"));
    assert_eq!(v("v0.3.1"), (0, 3, 1));
    // pre-releases and anything that is not X.Y.Z are ignored
    for bad in ["0.4.0-rc1", "v0.4.0-amd", "0.4", "1.2.3.4", "x.y.z", "", "v"] {
        assert_eq!(parse_version(bad), None, "{bad}");
    }
}

#[test]
fn newest_stable_newer_than_current_is_offered() {
    let json = list(&[
        release("v0.3.0", false, &pair("0.3.0", Some(SHA_A))),
        release("v0.10.0", false, &pair("0.10.0", Some(SHA_A))),
        release("v0.4.0", false, &pair("0.4.0", Some(SHA_A))),
        // a pre-release is newer still, and ignored
        release("v0.11.0-rc1", true, &pair("0.11.0-rc1", Some(SHA_A))),
        // flagged as pre-release even though the tag looks stable
        release("v0.12.0", true, &pair("0.12.0", Some(SHA_A))),
    ]);
    let offer = find_offer("en", &json, "0.3.0", &sha_text(SHA_A, "0.10.0")).unwrap().unwrap();
    assert_eq!(offer.version, "0.10.0");
    assert_eq!(offer.tag, "v0.10.0");
    assert_eq!(offer.release_url, "https://github.com/jonathansigg/larp-launcher/releases/tag/v0.10.0");
    assert_eq!(offer.exe.name, "larp-launcher-v0.10.0.exe");
    assert_eq!(offer.exe.sha256.as_deref(), Some(SHA_A));
    // the UI gets version, tag and page, not the asset
    let ui = serde_json::to_value(&offer).unwrap();
    assert!(ui.get("exe").is_none() && ui["version"] == "0.10.0");
    // up to date, or newer than the newest release: no offer, no complaint
    assert_eq!(find_offer("en", &json, "0.10.0", &sha_text(SHA_A, "0.10.0")), Ok(None));
    assert_eq!(find_offer("en", &json, "0.11.0", &sha_text(SHA_A, "0.10.0")), Ok(None));
    assert_eq!(find_offer("en", "[]", "0.3.0", &sha_text(SHA_A, "0.10.0")), Ok(None));
    assert_eq!(find_offer("en", "not json", "0.3.0", &sha_text(SHA_A, "0.10.0")), Ok(None));
}

#[test]
fn both_assets_are_required() {
    let calls = Cell::new(0);
    let fetch = |_: &Asset| {
        calls.set(calls.get() + 1);
        Ok(format!("{SHA_A}  larp-launcher-v0.4.0.exe"))
    };
    let exe_only = list(&[release("v0.4.0", false, &[asset("larp-launcher-v0.4.0.exe", None)])]);
    let sha_only = list(&[release("v0.4.0", false, &[asset("larp-launcher-v0.4.0.exe.sha256", None)])]);
    let wrong_names = list(&[release("v0.4.0", false, &[asset("larp-launcher.exe", None), asset("larp-launcher.exe.sha256", None)])]);
    for json in [exe_only, sha_only, wrong_names, list(&[release("v0.4.0", false, &[])])] {
        let e = find_offer("en", &json, "0.3.0", &fetch).unwrap_err();
        assert!(e.contains("v0.4.0"), "{e}");
    }
    assert_eq!(calls.get(), 0, "no checksum is fetched without both files");
}

#[test]
fn sha_mismatch_gives_no_offer() {
    let json = list(&[release("v0.4.0", false, &pair("0.4.0", Some(SHA_A)))]);
    // the .sha256 file says something else than the GitHub digest
    let e = find_offer("en", &json, "0.3.0", &sha_text(SHA_B, "0.4.0")).unwrap_err();
    assert!(e.contains("v0.4.0"), "{e}");
    // the same hash in upper case is the same hash
    let upper = SHA_A.to_uppercase();
    assert!(find_offer("en", &json, "0.3.0", &sha_text(&upper, "0.4.0")).unwrap().is_some());
    // without a digest from GitHub the file alone counts
    let json = list(&[release("v0.4.0", false, &pair("0.4.0", None))]);
    assert!(find_offer("en", &json, "0.3.0", &sha_text(SHA_B, "0.4.0")).unwrap().is_some());
    // an unreadable or unfetchable checksum file
    assert!(find_offer("en", &json, "0.3.0", &|_| Ok("nonsense".into())).is_err());
    assert!(find_offer("en", &json, "0.3.0", &|_| Err("HTTP 404".into())).unwrap_err().contains("HTTP 404"));
}

#[test]
fn oversized_files_are_refused() {
    let big = format!(
        r#"{{"name":"larp-launcher-v0.4.0.exe","size":{},"browser_download_url":"https://github.com/x/y/z.exe"}}"#,
        MAX_EXE_BYTES + 1
    );
    let json = list(&[release("v0.4.0", false, &[big, asset("larp-launcher-v0.4.0.exe.sha256", None)])]);
    assert!(find_offer("en", &json, "0.3.0", &sha_text(SHA_A, "0.4.0")).is_err());
}

#[test]
fn sha_file_formats() {
    assert_eq!(parse_sha_file(&format!("{SHA_A}  larp-launcher-v0.4.0.exe\n")).as_deref(), Some(SHA_A));
    assert_eq!(parse_sha_file(&format!("\u{feff}{}\r\n", SHA_B.to_uppercase())).as_deref(), Some(SHA_B));
    assert_eq!(parse_sha_file("abc  file"), None);
    assert_eq!(parse_sha_file(&"g".repeat(64)), None);
    assert_eq!(parse_sha_file(""), None);
}

#[test]
fn release_urls_only_for_plain_versions() {
    assert_eq!(release_url("v0.4.0").as_deref(), Some("https://github.com/jonathansigg/larp-launcher/releases/tag/v0.4.0"));
    assert_eq!(release_url("v0.4.0/../../x"), None);
    assert_eq!(release_url("v0.4.0-rc1"), None);
}

/// The support link is one fixed https page on buymeacoffee.com; the command that opens it takes
/// no URL from the UI.
#[test]
fn support_link_is_fixed() {
    let rest = SUPPORT_URL.strip_prefix("https://").expect("https");
    let host = rest.split('/').next().unwrap();
    assert_eq!(host, "buymeacoffee.com");
    assert_eq!(SUPPORT_URL, "https://buymeacoffee.com/jonathansigg");
    let main = fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("src").join("main.rs")).unwrap().replace("\r\n", "\n");
    assert!(main.contains("async fn open_support_link() -> Result<(), String> {"), "no arguments");
    assert!(main.contains("crash::open_url(selfupdate::SUPPORT_URL)"));
    assert!(main.contains("            open_support_link,\n"), "registered");
}

fn files(dir: &Path) -> Vec<String> {
    let mut v: Vec<String> = fs::read_dir(dir).unwrap().map(|e| e.unwrap().file_name().to_string_lossy().into_owned()).collect();
    v.sort();
    v
}

fn setup(name: &str) -> (PathBuf, PathBuf, PathBuf) {
    let dir = temp(name);
    let exe = dir.join("larp Launcher.exe");
    let new = dir.join(DOWNLOAD_NAME);
    fs::write(&exe, "old").unwrap();
    fs::write(&new, "new").unwrap();
    (dir, exe, new)
}

#[cfg(windows)]
#[test]
fn paths_are_next_to_the_exe() {
    let exe = Path::new(r"C:\x\larp Launcher.exe");
    assert_eq!(old_path(exe), PathBuf::from(r"C:\x\larp Launcher.exe.old"));
    assert_eq!(download_path(exe), Path::new(r"C:\x").join(DOWNLOAD_NAME));
}

#[test]
fn swap_success() {
    let (dir, exe, new) = setup("swap-ok");
    swap_with(&exe, &new, &|a, b| fs::rename(a, b)).unwrap();
    assert_eq!(fs::read_to_string(&exe).unwrap(), "new");
    assert_eq!(fs::read_to_string(old_path(&exe)).unwrap(), "old");
    assert!(!new.exists());
    // a stale .old of an earlier update does not stop the next one
    fs::write(&new, "newer").unwrap();
    swap_with(&exe, &new, &|a, b| fs::rename(a, b)).unwrap();
    assert_eq!(fs::read_to_string(&exe).unwrap(), "newer");
    assert_eq!(fs::read_to_string(old_path(&exe)).unwrap(), "new");
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn failure_before_the_swap_leaves_the_exe_alone() {
    let (dir, exe, new) = setup("swap-before");
    fs::remove_file(&new).unwrap();
    assert!(swap_with(&exe, &new, &|a, b| fs::rename(a, b)).is_err());
    assert_eq!(files(&dir), vec!["larp Launcher.exe".to_string()]);
    assert_eq!(fs::read_to_string(&exe).unwrap(), "old");
    // the first rename fails: still nothing changed
    fs::write(&new, "new").unwrap();
    assert!(swap_with(&exe, &new, &|_, _| Err(io::Error::other("locked"))).is_err());
    assert_eq!(fs::read_to_string(&exe).unwrap(), "old");
    assert_eq!(fs::read_to_string(&new).unwrap(), "new");
    assert!(!old_path(&exe).exists());
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn failure_mid_swap_restores_the_old_exe() {
    let (dir, exe, new) = setup("swap-mid");
    let n = Cell::new(0);
    // the second rename (the download onto the exe's name) fails
    let rename = |a: &Path, b: &Path| {
        n.set(n.get() + 1);
        if n.get() == 2 {
            Err(io::Error::other("denied"))
        } else {
            fs::rename(a, b)
        }
    };
    let e = swap_with(&exe, &new, &rename).unwrap_err();
    assert!(e.to_string().contains("denied"));
    assert_eq!(n.get(), 3, "the first rename was undone");
    assert_eq!(fs::read_to_string(&exe).unwrap(), "old");
    assert_eq!(fs::read_to_string(&new).unwrap(), "new");
    assert!(!old_path(&exe).exists());
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn swap_and_start_runs_the_new_exe_or_goes_back() {
    let (dir, exe, new) = setup("start");
    let started = Cell::new(false);
    swap_and_start("en", &exe, &new, &|p| {
        // the new exe is in place when it is started
        assert_eq!(fs::read_to_string(p).unwrap(), "new");
        started.set(true);
        Ok(())
    })
    .unwrap();
    assert!(started.get());
    assert_eq!(fs::read_to_string(old_path(&exe)).unwrap(), "old");

    // the new exe cannot be started: the old one is back, nothing else is left
    let (dir2, exe2, new2) = setup("start-fail");
    let e = swap_and_start("en", &exe2, &new2, &|_| Err(io::Error::other("no start"))).unwrap_err();
    assert!(e.contains("no start"), "{e}");
    assert_eq!(files(&dir2), vec!["larp Launcher.exe".to_string()]);
    assert_eq!(fs::read_to_string(&exe2).unwrap(), "old");
    let _ = fs::remove_dir_all(&dir);
    let _ = fs::remove_dir_all(&dir2);
}

#[test]
fn old_cleanup_only_removes_its_own_old_file() {
    let dir = temp("old-cleanup");
    let exe = dir.join("larp Launcher.exe");
    for f in ["larp Launcher.exe", "larp Launcher.exe.old", "other.exe.old", "larp Launcher.old", DOWNLOAD_NAME] {
        fs::write(dir.join(f), "x").unwrap();
    }
    assert!(remove_old(&exe));
    assert_eq!(
        files(&dir),
        vec![DOWNLOAD_NAME.to_string(), "larp Launcher.exe".to_string(), "larp Launcher.old".to_string(), "other.exe.old".to_string()]
    );
    // nothing to remove is fine, a folder of that name is left alone
    assert!(remove_old(&exe));
    fs::create_dir(dir.join("larp Launcher.exe.old")).unwrap();
    assert!(!remove_old(&exe));
    assert!(dir.join("larp Launcher.exe.old").is_dir());
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn writable_probe() {
    let dir = temp("writable");
    assert!(dir_writable(&dir));
    assert!(files(&dir).is_empty(), "the probe file is removed");
    assert!(!dir_writable(&dir.join("missing")));
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn ui_keys_exist_in_every_language() {
    let text = fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("ui").join("i18n.js")).unwrap();
    for key in [
        "selfupdate.check",
        "selfupdate.confirm_ok",
        "selfupdate.checking",
        "selfupdate.available",
        "selfupdate.apply",
        "selfupdate.confirm_title",
        "selfupdate.confirm_text",
        "selfupdate.notes",
        "selfupdate.current",
        "selfupdate.check_failed",
        "selfupdate.downloading",
        "selfupdate.page_opened",
    ] {
        assert_eq!(text.matches(&format!("    \"{key}\":")).count(), crate::i18n::LANGS.len(), "{key}");
    }
}

// ---- apply: the guards, with the check, the download and the start passed in

fn offer(tag: &str) -> Offer {
    Offer {
        version: tag.trim_start_matches('v').into(),
        tag: tag.into(),
        release_url: release_url(tag).unwrap(),
        exe: Asset { name: format!("larp-launcher-{tag}.exe"), url: "https://github.com/x".into(), size: 3, sha256: Some(SHA_A.into()) },
    }
}

struct Applying {
    dir: PathBuf,
    exe: PathBuf,
    downloads: Cell<u32>,
    starts: Cell<u32>,
}

impl Applying {
    fn new(name: &str) -> Applying {
        let (dir, exe, new) = setup(name);
        fs::remove_file(new).unwrap();
        Applying { dir, exe, downloads: Cell::new(0), starts: Cell::new(0) }
    }

    fn run(&self, tag: &str, checked: LauncherCheck, running: &dyn Fn() -> Option<String>, exe: &Path) -> Result<Applied, String> {
        apply_with(
            "en",
            tag,
            exe,
            &|| Ok(checked.clone()),
            &|_, dest, _| {
                self.downloads.set(self.downloads.get() + 1);
                fs::write(dest, "new").map_err(|e| e.to_string())
            },
            &|_, _| {},
            running,
            &|_| {
                self.starts.set(self.starts.get() + 1);
                Ok(())
            },
        )
    }

    fn untouched(&self) -> bool {
        files(&self.dir) == vec!["larp Launcher.exe".to_string()] && fs::read_to_string(&self.exe).unwrap() == "old"
    }
}

fn found(tag: &str) -> LauncherCheck {
    LauncherCheck { offer: Some(offer(tag)), note: None }
}

#[test]
fn apply_succeeds_when_nothing_is_in_the_way() {
    let a = Applying::new("apply-ok");
    assert_eq!(a.run("v0.4.0", found("v0.4.0"), &|| None, &a.exe), Ok(Applied::Started));
    assert_eq!((a.downloads.get(), a.starts.get()), (1, 1));
    assert_eq!(fs::read_to_string(&a.exe).unwrap(), "new");
    assert_eq!(fs::read_to_string(old_path(&a.exe)).unwrap(), "old");
    let _ = fs::remove_dir_all(&a.dir);
}

#[test]
fn apply_refuses_while_larp_or_a_job_runs_before_downloading() {
    let a = Applying::new("apply-running");
    let e = a.run("v0.4.0", found("v0.4.0"), &|| Some("busy".into()), &a.exe).unwrap_err();
    assert_eq!(e, "busy");
    assert_eq!((a.downloads.get(), a.starts.get()), (0, 0));
    assert!(a.untouched());
    let _ = fs::remove_dir_all(&a.dir);
}

#[test]
fn apply_asks_again_right_before_the_swap() {
    let a = Applying::new("apply-late");
    let asked = Cell::new(0);
    // free at first, running when the download is done
    let running = || {
        asked.set(asked.get() + 1);
        (asked.get() > 1).then(|| "larp started".to_string())
    };
    let e = a.run("v0.4.0", found("v0.4.0"), &running, &a.exe).unwrap_err();
    assert_eq!(e, "larp started");
    assert_eq!((a.downloads.get(), a.starts.get()), (1, 0));
    assert!(a.untouched(), "the download is deleted, the exe untouched: {:?}", files(&a.dir));
    let _ = fs::remove_dir_all(&a.dir);
}

#[test]
fn apply_refuses_a_version_that_changed_since_the_confirm() {
    let a = Applying::new("apply-changed");
    let e = a.run("v0.4.0", found("v0.5.0"), &|| None, &a.exe).unwrap_err();
    assert_eq!(e, crate::i18n::tr("en", "selfupdate.changed"));
    // no offer any more: the reason of the check, else the same text
    let gone = LauncherCheck { offer: None, note: Some("why not".into()) };
    assert_eq!(a.run("v0.4.0", gone, &|| None, &a.exe).unwrap_err(), "why not");
    assert_eq!((a.downloads.get(), a.starts.get()), (0, 0));
    assert!(a.untouched());
    let _ = fs::remove_dir_all(&a.dir);
}

#[test]
fn apply_falls_back_to_the_browser_when_the_folder_is_not_writable() {
    let a = Applying::new("apply-readonly");
    // a folder that cannot be written to (it does not exist)
    let exe = a.dir.join("missing").join("larp Launcher.exe");
    assert_eq!(a.run("v0.4.0", found("v0.4.0"), &|| None, &exe), Ok(Applied::NotWritable));
    assert_eq!((a.downloads.get(), a.starts.get()), (0, 0));
    assert!(a.untouched());
    let _ = fs::remove_dir_all(&a.dir);
}

#[test]
fn a_failed_download_leaves_nothing_behind() {
    let a = Applying::new("apply-dl-fail");
    let r = apply_with(
        "en",
        "v0.4.0",
        &a.exe,
        &|| Ok(found("v0.4.0")),
        &|_, dest, _| {
            fs::write(dest, "half").unwrap();
            Err("network".into())
        },
        &|_, _| {},
        &|| None,
        &|_| Ok(()),
    );
    assert_eq!(r, Err("network".to_string()));
    assert!(a.untouched());
    let _ = fs::remove_dir_all(&a.dir);
}
