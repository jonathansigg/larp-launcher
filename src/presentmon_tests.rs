use super::*;
use std::fs;

fn temp(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("larp-launcher-pm-{}-{}", name, std::process::id()));
    let _ = fs::remove_dir_all(&d);
    fs::create_dir_all(&d).unwrap();
    d
}

/// The download is pinned: GitHub's release asset of exactly `VERSION`, over https, and a
/// SHA-256 in lower-case hex.
#[test]
fn url_and_hash_are_pinned() {
    assert_eq!(VERSION, "2.6.1");
    assert_eq!(ASSET, format!("PresentMon-{VERSION}-x64.exe"));
    assert_eq!(URL, format!("https://github.com/GameTechDev/PresentMon/releases/download/v{VERSION}/{ASSET}"));
    assert_eq!(SHA256.len(), 64);
    assert!(SHA256.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b)), "lower-case hex");
    assert_eq!(SHA256, "809c339627136cb618b1c702a330045614d90bed42a9a4c74f0d817d8142845a");
    const { assert!(SIZE > 100_000 && SIZE < DOWNLOAD_MAX) };
    assert_eq!(LICENSE, "MIT");
    // the known value of the hash function itself
    assert_eq!(sha256_hex(b"abc"), "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad");
}

#[cfg(windows)]
#[test]
fn tools_folder_is_below_appdata() {
    let d = tools_dir_in(Path::new(r"C:\Users\X\AppData\Roaming"));
    assert_eq!(d, Path::new(r"C:\Users\X\AppData\Roaming\larp-launcher\tools\presentmon"));
    assert_eq!(exe_in(&d).file_name().unwrap(), ASSET);
}

/// A file that is not the pinned asset is refused and nothing is written; a changed file in
/// the folder does not count as installed.
#[test]
fn wrong_bytes_are_refused() {
    let d = temp("refuse");
    let tools = d.join("tools");
    assert_eq!(store(&tools, b"not presentmon"), Err("hash".into()));
    assert!(!exe_in(&tools).exists() && !exe_in(&tools).with_extension("exe.part").exists());
    fs::create_dir_all(&tools).unwrap();
    fs::write(exe_in(&tools), b"tampered").unwrap();
    assert!(checked_exe(&tools).is_none());
    assert!(!verify(b""));
    let _ = fs::remove_dir_all(&d);
}

#[test]
fn command_line_targets_larp_and_ends_with_it() {
    let csv = Path::new(r"C:\larp dir\logs\frametimes\2026-12-09_102100.csv");
    let a = args(csv);
    let at = |flag: &str| a.iter().position(|x| x == flag).unwrap_or_else(|| panic!("{flag}"));
    assert_eq!(a[at("--process_name") + 1], "larp.exe");
    assert_eq!(a[at("--output_file") + 1], csv.to_string_lossy());
    assert_eq!(a[at("--session_name") + 1], SESSION_NAME);
    for flag in ["--terminate_on_proc_exit", "--no_console_stats", "--stop_existing_session"] {
        at(flag);
    }
    // never asks to elevate itself (the launcher does, once) and never records everything
    assert!(!a.iter().any(|x| x == "--restart_as_admin" || x == "--process_id"));
    let line = command_line(&a);
    assert!(line.contains(r#"--output_file "C:\larp dir\logs\frametimes\2026-12-09_102100.csv""#), "{line}");
    assert!(line.starts_with("--process_name larp.exe "), "{line}");
}

#[test]
fn quoting_follows_windows_rules() {
    assert_eq!(quote_arg("plain"), "plain");
    assert_eq!(quote_arg(""), "\"\"");
    assert_eq!(quote_arg(r"C:\a b\c"), r#""C:\a b\c""#);
    assert_eq!(quote_arg(r"C:\a b\"), r#""C:\a b\\""#);
    assert_eq!(quote_arg(r#"say "hi""#), r#""say \"hi\"""#);
}

const V1: &str = "Application,ProcessID,SwapChainAddress,Runtime,SyncInterval,PresentFlags,AllowsTearing,PresentMode,Dropped,TimeInSeconds,MsBetweenPresents,MsBetweenDisplayChange,MsInPresentAPI,MsUntilRenderComplete,MsUntilDisplayed\n\
larp.exe,1234,0x1,DXGI,0,512,1,Hardware: Independent Flip,0,0.0,16.667,16.667,0.2,1.0,2.0\n\
larp.exe,1234,0x1,DXGI,0,512,1,Hardware: Independent Flip,0,0.016,16.667,16.667,0.2,1.0,2.0\n\
larp.exe,1234,0x1,DXGI,0,512,1,Hardware: Independent Flip,0,0.033,33.333,33.333,0.2,1.0,2.0\n\
larp.exe,1234,0x1,DXGI,0,512,1,Hardware: Independent Flip,0,0.066,16.667,16.667,0.2,1.0,2.0\n";

/// PresentMon 2.0–2.3 (`--v2_metrics`): `FrameTime`, `NA` where a value is missing.
const V2: &str = "Application,ProcessID,SwapChainAddress,PresentRuntime,SyncInterval,PresentFlags,AllowsTearing,PresentMode,FrameType,CPUStartTime,FrameTime,CPUBusy,CPUWait,GPULatency,GPUTime,GPUBusy,GPUWait,DisplayLatency,DisplayedTime,AnimationError,ClickToPhotonLatency\r\n\
larp.exe,1234,0x1,DXGI,0,512,1,Composed: Flip,Application,0.0,NA,1.0,1.0,1.0,1.0,1.0,1.0,NA,NA,NA,NA\r\n\
larp.exe,1234,0x1,DXGI,0,512,1,Composed: Flip,Application,10.0,10.000,1.0,1.0,1.0,1.0,1.0,1.0,5.0,10.0,0.0,NA\r\n\
larp.exe,1234,0x1,DXGI,0,512,1,Composed: Flip,Application,20.0,20.000,1.0,1.0,1.0,1.0,1.0,1.0,5.0,10.0,0.0,NA\r\n";

#[test]
fn parses_presentmon_1x_columns() {
    let f = parse_csv(V1).unwrap();
    assert_eq!(f.column, "MsBetweenPresents");
    assert_eq!(f.frames, 4);
    assert!((f.seconds - 0.083334).abs() < 1e-6, "{}", f.seconds);
    assert!((f.avg_fps - 4.0 / 0.083334).abs() < 0.01, "{}", f.avg_fps);
    // nearest rank: the 99th percentile of 4 frames is the slowest
    assert!((f.p99_ms - 33.333).abs() < 1e-9);
    assert!((f.low1_fps - 30.0).abs() < 0.01);
    assert!((f.max_ms - 33.333).abs() < 1e-9);
}

#[test]
fn parses_presentmon_2x_columns_and_skips_na() {
    let f = parse_csv(V2).unwrap();
    assert_eq!(f.column, "FrameTime");
    assert_eq!(f.frames, 2);
    assert!((f.avg_fps - 2.0 / 0.03).abs() < 0.01, "{}", f.avg_fps);
    assert!((f.low1_fps - 50.0).abs() < 1e-9);
    // 2.4+ default metrics name it MsBetweenPresents again, beside FrameType and Ms* columns
    let v26 = "Application,ProcessID,FrameType,CPUStartTime,MsCPUBusy,MsBetweenPresents,MsBetweenDisplayChange\nlarp.exe,1,Application,0,1,20.0,20.0\nlarp.exe,1,Application,20,1,30.0,30.0\n";
    let f = parse_csv(v26).unwrap();
    assert_eq!((f.column.as_str(), f.frames), ("MsBetweenPresents", 2));
    // quoted fields (other tools)
    let q = "\"Application\",\"MsBetweenPresents\"\n\"larp, the exe\",\"25.0\"\n";
    assert_eq!(parse_csv(q).unwrap().frames, 1);
}

#[test]
fn unknown_or_empty_csv_is_none() {
    assert!(parse_csv("").is_none());
    assert!(parse_csv("a,b,c\n1,2,3\n").is_none());
    assert!(parse_csv("Application,MsBetweenPresents\n").is_none());
    assert!(parse_csv("Application,MsBetweenPresents\nlarp.exe,NA\nlarp.exe,0\n").is_none());
}

#[test]
fn read_csv_names_the_file() {
    let d = temp("read");
    let p = d.join("2026-12-09_102100.csv");
    fs::write(&p, V1).unwrap();
    assert_eq!(read_csv(&p).unwrap().file, "2026-12-09_102100.csv");
    assert!(read_csv(&d.join("missing.csv")).is_none());
    let _ = fs::remove_dir_all(&d);
}

/// The newest `KEEP` recordings stay (the names are start times); other files are not touched.
#[test]
fn keeps_the_newest_ten_recordings() {
    let d = temp("prune");
    let names: Vec<String> = (1..=13).map(|i| csv_name(&format!("2026-12-{i:02}_120000"))).collect();
    for n in &names {
        fs::write(d.join(n), "x").unwrap();
    }
    fs::write(d.join("notes.txt"), "keep me").unwrap();
    assert_eq!(prune(&d, KEEP), 3);
    let left: Vec<String> = recordings(&d).iter().map(|p| p.file_name().unwrap().to_string_lossy().into_owned()).collect();
    assert_eq!(left.len(), 10);
    assert_eq!(left[0], "2026-12-13_120000.csv");
    assert_eq!(left[9], "2026-12-04_120000.csv");
    assert!(d.join("notes.txt").is_file());
    // before a new recording: room for it
    assert_eq!(prune(&d, KEEP - 1), 1);
    assert_eq!(recordings(&d).len(), 9);
    assert_eq!(prune(&d.join("missing"), KEEP), 0);
    let _ = fs::remove_dir_all(&d);
}

#[cfg(windows)]
#[test]
fn frametimes_live_in_the_larp_logs() {
    assert_eq!(frametimes_dir(Path::new(r"C:\larp")), Path::new(r"C:\larp\logs\frametimes"));
}

#[test]
fn start_serializes_for_the_ui() {
    assert_eq!(serde_json::to_string(&Start::Off).unwrap(), r#"{"state":"off"}"#);
    assert_eq!(serde_json::to_string(&Start::Declined).unwrap(), r#"{"state":"declined"}"#);
    assert_eq!(serde_json::to_string(&Start::Recording("a.csv".into())).unwrap(), r#"{"state":"recording","detail":"a.csv"}"#);
    assert_eq!(serde_json::to_string(&Start::Failed("x".into())).unwrap(), r#"{"state":"failed","detail":"x"}"#);
}
