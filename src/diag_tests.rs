use super::*;
use std::fs;
use std::time::{Duration, UNIX_EPOCH};

/// The real fixture (a run still building pipelines) with in-world 5-second windows after the
/// "title gets its input" line, one hitch, VRAM up to 92 % of the budget and the process memory.
const INWORLD: &str = include_str!("../tests/fixtures/play-perf-inworld.log");
const REAL: &str = include_str!("../tests/fixtures/play-perf-sample.log");

fn tmp(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("larp-launcher-diag-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&d);
    fs::create_dir_all(&d).unwrap();
    d
}

fn write_at(p: &Path, bytes: &[u8], unix: u64) {
    fs::create_dir_all(p.parent().unwrap()).unwrap();
    fs::write(p, bytes).unwrap();
    let f = fs::OpenOptions::new().write(true).open(p).unwrap();
    f.set_modified(UNIX_EPOCH + Duration::from_secs(unix)).unwrap();
}

/// 2026-12-09T10:21:00Z, the fixture's first timestamp.
const LOG_START: u64 = 1_796_811_660;

fn inputs() -> Inputs {
    let figures = crate::perf::figures(INWORLD);
    Inputs {
        versions: Versions {
            launcher: "0.3.4".into(),
            larp: "v1.3.0".into(),
            build: "Release".into(),
            release: Some("v1.3.0 (8c41f0e123)".into()),
            repo: "larpcity/larp".into(),
            mode: "release v1.3.0".into(),
            extras: vec![],
        },
        sys: SysInfo {
            gpu: "NVIDIA GeForce RTX 5080".into(),
            driver: "32.0.15.6636 (NVIDIA 566.36)".into(),
            vram_gib: 16.0,
            cpu: "AMD Ryzen 9 9950X3D".into(),
            cores: 32,
            ram_gib: 64.0,
            windows: "Windows 11 Pro 26100 (64-bit)".into(),
            ..Default::default()
        },
        settings: report_settings(&figures, &BTreeMap::new()),
        session: session(
            Some(&LastRun { started_unix: LOG_START - 3, ended_unix: Some(LOG_START + 1155), exit_code: Some(0), frametimes: None }),
            &figures,
            LOG_START + 1153,
            LOG_START + 5000,
        ),
        figures,
        crash_entries: 0,
        frametimes: None,
        screenshots: vec![],
        files: vec![],
    }
}

#[test]
fn fixture_timestamps_read_as_utc() {
    let f = crate::perf::figures(INWORLD);
    assert_eq!(f.log_first_unix, Some(LOG_START));
    assert_eq!(crate::debugmode::utc(LOG_START), "2026-12-09 10:21 UTC");
    assert_eq!(f.log_seconds, Some(1152));
}

/// The figures from the in-world fixture: only the 12 windows after the input line count.
#[test]
fn figures_from_the_inworld_fixture() {
    let f = crate::perf::figures(INWORLD);
    assert_eq!(f.windows, 12);
    assert!(f.first_frame && f.input_reached);
    let avg = f.avg_fps.unwrap();
    assert!(avg > 56.0 && avg < 59.0, "{avg}");
    assert_eq!(f.low_window_fps, Some(41.3));
    assert_eq!(f.high_window_fps, Some(60.0));
    let low1 = f.low1_fps.unwrap();
    assert!(low1 > 40.0 && low1 < 56.0, "{low1}");
    assert_eq!(f.hitches, 1);
    assert_eq!(f.vram_peak_mb, Some(13990.0));
    assert_eq!(f.vram_budget_mb, Some(15209.0));
    assert!(f.vram_near_budget, "13990 of 15209 MB is over 90 %");
    assert_eq!(f.process_ram_peak_mb, Some(11800.0));
    assert!(f.commit_low, "the startup warning of the real log");
    assert_eq!(f.build.as_deref(), Some("Xbox Series master (b99f876b74d4a77f03af5f878223b27bd647b5c35a79d5decd9f716504239e93)"));
    assert_eq!(f.larp_build.as_deref(), Some("dev"));
    assert_eq!(f.ray_tracing, Some(true));
    assert_eq!(f.adapter.as_deref(), Some("NVIDIA GeForce RTX 5080"));
    assert_eq!(f.settings.get("upscaler").map(String::as_str), Some("dlss"));
}

/// The real log has frames but no in-world window: no frame-rate figures, memory still read.
#[test]
fn figures_without_inworld_windows() {
    let f = crate::perf::figures(REAL);
    assert_eq!(f.windows, 0);
    assert_eq!((f.avg_fps, f.low_window_fps, f.low1_fps, f.high_window_fps), (None, None, None, None));
    assert!(f.first_frame && !f.input_reached);
    assert_eq!(f.process_ram_peak_mb, Some(4448.0));
    assert_eq!(f.vram_peak_mb, Some(1333.0));
    assert!(!f.vram_near_budget);
    assert_eq!(stage(&f), "frames");
    assert_eq!(stage(&crate::perf::figures("")), "none");
}

#[test]
fn settings_from_the_log_else_settings_ini() {
    let f = crate::perf::figures(INWORLD);
    let s = report_settings(&f, &BTreeMap::new());
    assert_eq!(s.source, "play.log");
    assert_eq!(s.resolution.as_deref(), Some("5120x1440"));
    assert_eq!((s.upscaler.as_deref(), s.upscaler_mode.as_deref()), (Some("dlss"), Some("balanced")));
    assert_eq!((s.frame_generation.as_deref(), s.frame_generator.as_deref()), (Some("2x"), Some("dlss")));
    assert_eq!(s.frame_rate.as_deref(), Some("60"));
    assert_eq!(s.ray_tracing, Some(true));
    // no settings line: today's settings.ini, unknown stays unknown
    let none = crate::perf::figures("");
    let cur: BTreeMap<String, String> =
        [("resolution".to_string(), "1920x1080".to_string()), ("ray_tracing".to_string(), "off".to_string())].into_iter().collect();
    let s = report_settings(&none, &cur);
    assert_eq!(s.source, "settings.ini");
    assert_eq!(s.resolution.as_deref(), Some("1920x1080"));
    assert_eq!(s.upscaler, None);
    assert_eq!(s.ray_tracing, Some(false));
}

#[test]
fn session_from_the_run_record_or_the_log() {
    let f = crate::perf::figures(INWORLD);
    let run = LastRun {
        started_unix: LOG_START - 3,
        ended_unix: Some(LOG_START + 1155),
        exit_code: Some(-1073741819),
        frametimes: Some("a.csv".into()),
    };
    let s = session(Some(&run), &f, LOG_START + 1153, LOG_START + 9000).unwrap();
    assert_eq!((s.start_unix, s.end_unix, s.minutes_source), (LOG_START - 3, LOG_START + 1155, "launcher"));
    assert!((s.minutes.unwrap() - 19.3).abs() < 0.01);
    assert_eq!(s.exit_code, Some(-1073741819));
    assert_eq!(s.frametimes.as_deref(), Some("a.csv"));
    assert!(!s.open);
    // a record older than play.log's run (play.log written anew later, by hand): the log's times
    let old = LastRun { started_unix: LOG_START + 50_000, ..run.clone() };
    let s = session(Some(&old), &f, LOG_START + 1153, LOG_START + 90_000).unwrap();
    assert_eq!(s.minutes_source, "log");
    assert_eq!(s.start_unix, LOG_START);
    assert!((s.minutes.unwrap() - 19.2).abs() < 0.01);
    assert_eq!((s.exit_code, s.frametimes.clone()), (None, None));
    // still running: open, up to play.log's last change
    let open = LastRun { ended_unix: None, ..run };
    let s = session(Some(&open), &f, LOG_START + 600, LOG_START + 700).unwrap();
    assert!(s.open);
    assert_eq!(s.end_unix, LOG_START + 600);
    // neither a record nor timestamps
    assert!(session(None, &crate::perf::figures("no times here"), 0, 0).is_none());
}

#[test]
fn run_record_start_and_end() {
    let d = tmp("record");
    fs::create_dir_all(d.join("logs")).unwrap();
    assert!(load_last_run(&d).is_none());
    note_start(&d, 100, Some("2026-12-09_102100.csv".into()));
    let r = load_last_run(&d).unwrap();
    assert_eq!((r.started_unix, r.ended_unix, r.exit_code), (100, None, None));
    note_end(&d, Some(3), 200);
    let r = load_last_run(&d).unwrap();
    assert_eq!((r.ended_unix, r.exit_code, r.frametimes.as_deref()), (Some(200), Some(3), Some("2026-12-09_102100.csv")));
    // an ended run is not ended again
    note_end(&d, Some(0), 300);
    assert_eq!(load_last_run(&d).unwrap().ended_unix, Some(200));
    let _ = fs::remove_dir_all(&d);
}

#[test]
fn crashes_count_entries_of_the_session() {
    let log = "unix time 90, process 1\nboom\nunix time 150, process 2\nx\nunix time 400, process 3\n";
    assert_eq!(crashes_in(log, 100, 300), 1);
    assert_eq!(crashes_in(log, 0, 1000), 3);
    assert_eq!(crashes_in("", 0, 1000), 0);
    assert_eq!(crash_count(0, Some(0)), 0);
    assert_eq!(crash_count(0, Some(-1073741819)), 1);
    assert_eq!(crash_count(2, Some(1)), 2);
    assert_eq!(crash_count(0, None), 0);
}

/// The card's rows come in the order test-report forms ask, each with its measuring note.
#[test]
fn report_values_in_form_order() {
    let i = inputs();
    let v = report_values(&i);
    let ids: Vec<&str> = v.iter().map(|x| x.id).collect();
    assert_eq!(
        ids,
        [
            "build",
            "launcher",
            "pc",
            "resolution",
            "upscaler",
            "frame_generation",
            "frame_rate",
            "ray_tracing",
            "stage",
            "minutes",
            "crashes",
            "exit_code",
            "fps_avg",
            "fps_low",
            "fps_low1",
            "fps_high",
            "vram",
            "ram",
            "vram_full",
            "ram_full",
            "hitches",
            "frametimes",
            "screenshots"
        ]
    );
    let get = |id: &str| v.iter().find(|x| x.id == id).unwrap();
    assert_eq!(get("build").value.as_deref(), Some("v1.3.0 (Release) · v1.3.0 (8c41f0e123)"));
    assert_eq!(
        get("pc").value.as_deref(),
        Some(
            "NVIDIA GeForce RTX 5080 (driver 32.0.15.6636 (NVIDIA 566.36)), AMD Ryzen 9 9950X3D, 64 GB RAM, Windows 11 Pro 26100 (64-bit)"
        )
    );
    assert_eq!(get("upscaler").value.as_deref(), Some("dlss · balanced"));
    assert_eq!(get("frame_generation").value.as_deref(), Some("2x (dlss)"));
    assert_eq!(get("ray_tracing").flag, Some(true));
    assert_eq!(get("stage").word, Some("input"));
    assert_eq!(get("minutes").value.as_deref(), Some("19"));
    assert_eq!(get("minutes").note, Some("minutes_launcher"));
    assert_eq!(get("crashes").value.as_deref(), Some("0"));
    assert_eq!(get("fps_low").value.as_deref(), Some("41.3"));
    assert_eq!(get("fps_high").value.as_deref(), Some("60.0"));
    assert_eq!(get("vram").value.as_deref(), Some("13.7"));
    assert_eq!(get("ram").value.as_deref(), Some("11.5"));
    assert_eq!(get("vram_full").flag, Some(true));
    assert_eq!(get("ram_full").flag, Some(true));
    assert_eq!(get("hitches").value.as_deref(), Some("1 / 12"));
    assert_eq!(get("frametimes").word, Some("not_recorded"));
    // every frame figure says how it was measured
    for id in ["fps_avg", "fps_low", "fps_low1", "fps_high", "vram", "ram", "hitches"] {
        assert!(get(id).note.is_some(), "{id}");
    }
}

#[test]
fn summary_says_how_numbers_were_measured() {
    let mut i = inputs();
    i.frametimes = crate::presentmon::parse_csv("Application,MsBetweenPresents\nlarp.exe,16.0\nlarp.exe,20.0\n").map(|mut f| {
        f.file = "2026-12-09_102100.csv".into();
        f
    });
    let md = summary_md(&i);
    for want in [
        "in-world windows only",
        "None of these is a per-frame measurement",
        "**Average:** ",
        "**Lowest 5-s window:** 41.3 FPS",
        "**Highest 5-s window:** 60.0 FPS",
        "**VRAM peak:** 13.7 GB of a 14.9 GB budget",
        "**RAM used by the game process (peak):** 11.5 GB",
        "frametimes/2026-12-09_102100.csv",
        "Nothing was sent anywhere",
        "**Ray tracing:** yes",
    ] {
        assert!(md.contains(want), "summary.md lacks {want:?}:\n{md}");
    }
    let json: serde_json::Value = serde_json::from_str(&summary_json(&i)).unwrap();
    assert_eq!(json["fps"]["lowest_5s_window"], 41.3);
    assert_eq!(json["fps"]["highest_5s_window"], 60.0);
    assert!(json["fps"]["method"].as_str().unwrap().contains("5-second"));
    assert_eq!(json["memory"]["vram_peak_gb"], 13.7);
    assert_eq!(json["memory"]["vram_near_budget"], true);
    assert_eq!(json["memory"]["process_ram_peak_gb"], 11.5);
    assert_eq!(json["session"]["crashes"], 0);
    assert_eq!(json["frametimes"]["frames"], 2);
    assert!(json["frametimes"]["method"].as_str().unwrap().contains("one row per frame"));
    assert_eq!(json["settings"]["upscaler_mode"], "balanced");
    assert_eq!(json["report_values"].as_array().unwrap().len(), report_values(&i).len());
    // no name of the title anywhere in what the launcher writes itself
    for text in [md.to_lowercase(), summary_json(&i).to_lowercase()] {
        assert!(!text.contains("game_scarlett"), "{text}");
    }
}

/// The zip holds the summaries, play.log (masked), the session's screenshots (names masked,
/// bytes as they are) and the frame-time CSV.
#[test]
fn zip_contents_and_redaction() {
    let d = tmp("zip");
    let log = d.join("larp").join("logs").join("play.log");
    let text = format!(
        "{}\nsettings       C:\\Users\\Jonas\\AppData\\Local\\Larp\\data\\x\\settings.ini on JONAS-PC by Jonas\n",
        INWORLD.trim_end()
    );
    write_at(&log, text.as_bytes(), LOG_START + 1153);
    let shots_dir = d.join("Captures");
    write_at(&shots_dir.join("Jonas 1.png"), b"PNG Jonas", LOG_START + 100);
    write_at(&shots_dir.join("before.png"), b"old", LOG_START - 3600);
    let shots = crate::debugmode::find_screenshots(&[("gamebar".into(), shots_dir)], LOG_START, LOG_START + 1160);
    assert_eq!(shots.len(), 1, "only the session's screenshot");
    let csv = d.join("larp").join("logs").join("frametimes").join("2026-12-09_102100.csv");
    write_at(&csv, b"Application,MsBetweenPresents\nlarp.exe,16.7\n", LOG_START + 1160);
    let mask = |s: &str| crate::aihelp::redact(s, "Jonas", "JONAS-PC", r"C:\Users\Jonas");
    let rest = entries(&log, &shots, Some(&csv), &mask);
    let mut i = inputs();
    i.frametimes = crate::presentmon::read_csv(&csv);
    i.sys.gpu = "GPU of Jonas".into();
    let all = all_entries(&mut i, rest);
    let names: Vec<&str> = all.iter().map(|e| e.name.as_str()).collect();
    assert_eq!(names, ["summary.md", "summary.json", "logs/play.log", "screenshots/_user_ 1.png", "frametimes/2026-12-09_102100.csv"]);
    assert_eq!(i.files, names);
    assert_eq!(i.screenshots, ["_user_ 1.png"]);
    let zip_path = d.join("larp-diagnostics-2026-12-09.zip");
    assert_eq!(crate::debugmode::write_bundle(&zip_path, &all, &mask).unwrap(), 5);
    let mut a = zip::ZipArchive::new(fs::File::open(&zip_path).unwrap()).unwrap();
    let read = |a: &mut zip::ZipArchive<fs::File>, name: &str| {
        let mut s = String::new();
        std::io::Read::read_to_string(&mut a.by_name(name).unwrap(), &mut s).unwrap();
        s
    };
    let play = read(&mut a, "logs/play.log");
    assert!(!play.contains("Jonas") && !play.contains("JONAS-PC"), "names masked");
    assert!(play.contains("%USERPROFILE%\\AppData") && play.contains("<pc>") && play.contains("<user>"));
    let md = read(&mut a, "summary.md");
    assert!(md.contains("GPU of <user>") && md.contains("`screenshots/_user_ 1.png`"), "{md}");
    assert!(!read(&mut a, "summary.json").contains("Jonas"));
    assert_eq!(read(&mut a, "screenshots/_user_ 1.png"), "PNG Jonas", "a picture is copied as it is");
    assert!(read(&mut a, "frametimes/2026-12-09_102100.csv").starts_with("Application,MsBetweenPresents"));
    // missing files are left out
    let none = entries(&d.join("missing.log"), &[], Some(&d.join("missing.csv")), &mask);
    assert!(none.is_empty());
    let _ = fs::remove_dir_all(&d);
}

#[test]
fn default_file_name() {
    assert_eq!(default_name("2026-12-09"), "larp-diagnostics-2026-12-09.zip");
    assert_eq!(gb(13990.0), 13.7);
    assert_eq!(gb(1024.0), 1.0);
}
