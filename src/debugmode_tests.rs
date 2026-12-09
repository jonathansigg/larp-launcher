use super::*;
use std::fs;
use std::time::{Duration, UNIX_EPOCH};

fn tmp(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("larp-launcher-debug-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&d);
    fs::create_dir_all(&d).unwrap();
    d
}

fn write(p: &Path, text: &str) {
    fs::create_dir_all(p.parent().unwrap()).unwrap();
    fs::write(p, text).unwrap();
}

/// Writes `p` and sets its change time to `unix`.
fn write_at(p: &Path, text: &str, unix: u64) {
    write(p, text);
    let f = fs::OpenOptions::new().write(true).open(p).unwrap();
    f.set_modified(UNIX_EPOCH + Duration::from_secs(unix)).unwrap();
}

const START: u64 = 1_800_000_000;
const END: u64 = START + 3600;

// ---- options

#[test]
fn options_are_larps_own_variables_once_each() {
    let mut envs: Vec<&str> = OPTIONS.iter().map(|o| o.env).collect();
    envs.sort_unstable();
    envs.dedup();
    assert_eq!(envs.len(), OPTIONS.len(), "an option twice");
    // exactly the switches larp reads (docs/environment-variables.md, cardzones.rs)
    for env in [
        "LARP_LOG",
        "LARP_PERF_OVERLAY",
        "LARP_STACKS_AT_KILL",
        "LARP_D3D12_DRED",
        "LARP_DLSS_LOG",
        "LARP_CARD_TIMES",
        "LARP_NAME_OBJECTS",
        "LARP_CAPTURE",
        "LARP_GPU_TIMING",
        "LARP_D3D12_DEBUG",
    ] {
        assert!(envs.contains(&env), "{env}");
    }
    // the slow ones are off by default; the defaults are the safe trio
    let defaults: Vec<&str> = OPTIONS.iter().filter(|o| o.default_on).map(|o| o.id).collect();
    assert_eq!(defaults, ["verbose_log", "perf_overlay", "stacks_at_kill"]);
    assert!(OPTIONS.iter().filter(|o| o.slow).all(|o| !o.default_on));
    assert!(option("d3d12_debug").unwrap().slow);
    // larp's warm-manifest identity leaves out LARP_LOG and LARP_CARD_TIMES only
    let neutral: Vec<&str> = OPTIONS.iter().filter(|o| o.cache_neutral).map(|o| o.env).collect();
    assert_eq!(neutral, ["LARP_LOG", "LARP_CARD_TIMES"]);
}

#[test]
fn env_follows_the_switch_and_the_picks() {
    let capture = Path::new(r"C:\larp\logs\debug\capture");
    let mut cfg = DebugConfig::default();
    assert!(build_env(&cfg, capture).is_empty(), "off: nothing");
    cfg.enabled = true;
    let env = build_env(&cfg, capture);
    assert_eq!(
        env,
        vec![
            ("LARP_LOG".to_string(), "info,larp=debug".to_string()),
            ("LARP_PERF_OVERLAY".to_string(), "1".to_string()),
            ("LARP_STACKS_AT_KILL".to_string(), "1".to_string()),
        ]
    );
    cfg.options.insert("perf_overlay".into(), false);
    cfg.options.insert("d3d12_debug".into(), true);
    cfg.options.insert("capture".into(), true);
    let env = build_env(&cfg, capture);
    let names: Vec<&str> = env.iter().map(|(k, _)| k.as_str()).collect();
    assert_eq!(names, ["LARP_LOG", "LARP_STACKS_AT_KILL", "LARP_CAPTURE", "LARP_D3D12_DEBUG"]);
    assert_eq!(env[2].1, capture.to_string_lossy());
}

#[test]
fn config_round_trip_drops_unknown_ids_and_session_flow() {
    let d = tmp("cfg");
    assert_eq!(load(&d), DebugFile::default());
    let mut picks = BTreeMap::new();
    picks.insert("dred".to_string(), true);
    picks.insert("no_such_option".to_string(), true);
    set_config(&d, true, picks).unwrap();
    let f = load(&d);
    assert!(f.config.enabled);
    assert_eq!(f.config.options.keys().collect::<Vec<_>>(), ["dred"]);

    // a start notes the session and gives the variables; the end copies play.log
    write(&d.join("logs").join("debug").join("capture").join("frame-4.png"), "old frame");
    set_config(&d, true, [("capture".to_string(), true)].into()).unwrap();
    let env = begin(&d);
    assert!(env.iter().any(|(k, _)| k == "LARP_CAPTURE"));
    assert!(!d.join("logs").join("debug").join("capture").join("frame-4.png").exists(), "old frames go");
    let s = load(&d).session.unwrap();
    assert!(s.ended_unix.is_none() && s.has("LARP_CAPTURE") && !s.has("LARP_D3D12_DEBUG"));
    write(&d.join("logs").join("play.log"), "the run");
    end(&d);
    let s = load(&d).session.unwrap();
    assert!(s.ended_unix.is_some());
    assert_eq!(fs::read_to_string(d.join("logs").join("debug").join("play.log")).unwrap(), "the run");
    assert_eq!(session_play_log(&d, &s), d.join("logs").join("debug").join("play.log"));

    // switched off: a start notes nothing and the last session stays
    set_config(&d, false, BTreeMap::new()).unwrap();
    assert!(begin(&d).is_empty());
    assert_eq!(load(&d).session, Some(s));
    let _ = fs::remove_dir_all(&d);
}

// ---- screenshots

#[test]
fn screenshot_window_filter() {
    assert!(in_window(START, START, END));
    assert!(in_window(END, START, END));
    assert!(in_window(START - TIME_SLACK, START, END));
    assert!(!in_window(START - TIME_SLACK - 1, START, END));
    assert!(!in_window(END + TIME_SLACK + 1, START, END));

    let d = tmp("shots");
    let bar = d.join("Captures");
    let pics = d.join("Screenshots");
    write_at(&bar.join("Game 2027-01-15 20-00-00.png"), "png", START + 60);
    write_at(&bar.join("Game HDR.jxr"), "jxr", START + 120);
    write_at(&bar.join("clip.mp4"), "video", START + 60); // no picture
    write_at(&bar.join("before.png"), "png", START - 600);
    write_at(&pics.join("Screenshot (1).png"), "png", END - 1);
    write_at(&pics.join("after.png"), "png", END + 600);
    fs::create_dir_all(pics.join("folder.png")).unwrap(); // a folder named like a picture
    let dirs = vec![
        ("gamebar".to_string(), bar.clone()),
        ("screenshots".to_string(), pics.clone()),
        ("screenshots".to_string(), pics.clone()), // the same folder twice counts once
        ("larp".to_string(), d.join("missing")),
    ];
    let shots = find_screenshots(&dirs, START, END);
    let names: Vec<&str> = shots.iter().map(|s| s.name.as_str()).collect();
    assert_eq!(names, ["Game 2027-01-15 20-00-00.png", "Game HDR.jxr", "Screenshot (1).png"]);
    assert_eq!(shots[0].source, "gamebar");
    assert_eq!(shots[2].source, "screenshots");
    assert_eq!(shots[0].modified_unix, START + 60);
    assert_eq!(shots[0].size, 3);
    let _ = fs::remove_dir_all(&d);
}

// ---- frame lines

const LOG: &str = "\
2027-01-15T20:00:00Z  INFO larp: larp v1.2.9 starting
2027-01-15T20:00:01Z  INFO larp_gpu::nvapi: NVAPI CPU-visible vidmem total_mib=12288 free_mib=11000
2027-01-15T20:00:05Z  INFO larp_gpu::host: times between presents over 300 frames: shortest 15.9 ms, median 16.7, 95th percentile 18.0, 99th 21.4, longest 30.2; change from one to the next: median 0.3 ms, 95th percentile 2.0, largest 9.0
2027-01-15T20:00:05Z  INFO larp_gpu::host: 59.9 fps, 16.7 ms/frame (3.1 ms preparing: copies 0.4 ms 2.0 MB; 12.0 ms on the GPU; 0.1 ms copying back 0.0 MB), 2400 draws/frame; dropped per frame: 0 without a host pipeline (0 being made), 0 indirect executions; the card about 80% busy
2027-01-15T20:00:05Z  INFO larp_gpu::host:   card memory, the system's count: the card's own in use 7012 MB of a budget of 7800 MB, the PC's shared with the card in use 300 MB of 16000 MB
2027-01-15T20:00:10Z  INFO larp_gpu::host: times between presents over 250 frames: shortest 15.0 ms, median 20.0, 95th percentile 30.0, 99th 45.0, longest 80.5; change
2027-01-15T20:00:10Z  INFO larp_gpu::host: 50.1 fps, 20.0 ms/frame (…)
2027-01-15T20:00:10Z  INFO larp_gpu::host:   card memory, the system's count: the card's own in use 7300 MB of a budget of 7800 MB, …
2027-01-15T20:00:15Z  INFO larp_gpu::host: 0.0 fps, 0.0 ms/frame (loading)
2027-01-15T20:00:16Z  WARN larp_gpu::host: DXGI_ERROR_DEVICE_REMOVED 0x887A0006
";

#[test]
fn frame_lines_are_parsed_and_summed() {
    let rows = parse_frame_rows(LOG);
    assert_eq!(rows.len(), 3, "{rows:#?}");
    assert_eq!(rows[0].fps, Some(59.9));
    assert_eq!(rows[0].ms, Some(16.7));
    assert_eq!(rows[0].frames, Some(300));
    assert_eq!(rows[0].median_ms, Some(16.7));
    assert_eq!(rows[0].p99_ms, Some(21.4));
    assert_eq!(rows[0].longest_ms, Some(30.2));
    assert_eq!((rows[0].vram_mb, rows[0].budget_mb), (Some(7012), Some(7800)));
    assert_eq!(rows[1].p99_ms, Some(45.0));
    assert_eq!(rows[2].fps, Some(0.0));
    let s = frame_stats(&rows).unwrap();
    assert_eq!(s.reports, 3);
    assert_eq!(s.frames, 550);
    assert!((s.avg_fps.unwrap() - 55.0).abs() < 0.01, "0 fps is left out: {:?}", s.avg_fps);
    assert_eq!(s.p99_worst_ms, Some(45.0));
    assert_eq!(s.longest_ms, Some(80.5));
    assert_eq!((s.vram_peak_mb, s.vram_budget_mb), (Some(7300), Some(7800)));
    let csv = frame_csv(&rows);
    let lines: Vec<&str> = csv.lines().collect();
    assert_eq!(lines[0], "report,fps,ms_per_frame,frames,median_ms,p99_ms,longest_ms,vram_mb,vram_budget_mb");
    assert_eq!(lines[1], "1,59.9,16.7,300,16.7,21.4,30.2,7012,7800");
    assert_eq!(lines[3], "3,0.0,0.0,,,,,,");
    assert!(frame_stats(&parse_frame_rows("nothing here\n")).is_none());

    assert_eq!(rebar_from_log(LOG).as_deref(), Some("on (12288 MiB CPU-visible VRAM)"));
    assert_eq!(rebar_from_log("NVAPI CPU-visible vidmem total_mib=256 free_mib=200").as_deref(), Some("off (256 MiB CPU-visible VRAM)"));
    assert_eq!(rebar_from_log("x"), None);
    assert!(device_removed(LOG));
    assert!(!device_removed("all fine"));
}

// ---- report.md

fn inputs() -> ReportInputs {
    ReportInputs {
        sys: SysInfo {
            gpu: "NVIDIA GeForce RTX 4070".into(),
            driver: "32.0.15.6614 (NVIDIA 566.14)".into(),
            vram_gib: 11.7,
            cpu: "AMD Ryzen 7 5800X3D 8-Core Processor".into(),
            cores: 16,
            ram_gib: 32.0,
            windows: "Windows 11 Pro 10.0.26100".into(),
            monitor: "2560x1440 @ 165 Hz, HDR off".into(),
            rebar: "on (12288 MiB CPU-visible VRAM)".into(),
        },
        versions: Versions {
            launcher: "0.3.2".into(),
            larp: "a1b2c3d · main".into(),
            build: "a1b2c3d Fix things".into(),
            release: None,
            repo: "https://github.com/larpcity/larp".into(),
            mode: "branch main".into(),
            extras: vec!["https://github.com/someone/larp fix-x".into()],
        },
        console: "series-x".into(),
        input: "auto".into(),
        mods: vec![],
        session: Some(Session {
            started_unix: START,
            ended_unix: Some(START + 3725),
            env: vec![("LARP_PERF_OVERLAY".into(), "1".into()), ("LARP_D3D12_DRED".into(), "1".into())],
        }),
        stats: frame_stats(&parse_frame_rows(LOG)),
        device_removed: true,
        screenshots: vec!["Game 1.png".into()],
        files: vec!["logs/play.log".into(), "report.md".into()],
    }
}

#[test]
fn report_follows_the_pr_template() {
    let r = render_report(&inputs());
    let ev = r.find("## Before / After Evidence").expect("evidence part");
    let hw = r.find("## Tested on hardware").expect("hardware part");
    assert!(ev < hw);
    assert!(r.contains("- **Measured impact:** avg 55.0 FPS, frame time p99 "), "{r}");
    assert!(r.contains("worst 5-s window 45.0 ms"));
    assert!(r.contains("VRAM peak 7300 MB of a 7800 MB budget over 550 frames"));
    assert!(r.contains("- **Shader / GPU spec check:** D3D12 Debug Layer off, DRED on – the log reports a device removal"));
    assert!(r.contains("- **GPU:** NVIDIA GeForce RTX 4070, driver 32.0.15.6614 (NVIDIA 566.14), 12 GB VRAM"));
    assert!(r.contains("- **CPU & RAM:** AMD Ryzen 7 5800X3D 8-Core Processor (16 threads), 32 GB RAM"));
    assert!(r.contains("- **Resizable BAR:** on (12288 MiB CPU-visible VRAM)"));
    assert!(r.contains("- **Profile:** series-x · input auto"));
    assert!(r.contains("- **Extra branches:** https://github.com/someone/larp fix-x"));
    assert!(r.contains("- **Start:** 2027-01-15 08:00 UTC"), "{r}");
    assert!(r.contains("(1 h 02 min)"));
    assert!(r.contains("`LARP_PERF_OVERLAY=1`, `LARP_D3D12_DRED=1`"));
    assert!(r.contains("- **Screenshots:** Game 1.png"));
    assert!(r.contains("- `logs/play.log`"));
    assert!(r.contains("- **Mods:** none"));

    // without a session or frame lines it still says so
    let mut i = inputs();
    i.session = None;
    i.stats = None;
    i.sys = SysInfo::default();
    let r = render_report(&i);
    assert!(r.contains("no frame lines in play.log"));
    assert!(r.contains("D3D12 Debug Layer off, DRED off"));
    assert!(r.contains("- **GPU:** unknown"));
    assert!(r.contains("no debug session"));
}

#[test]
fn times_and_driver_texts() {
    assert_eq!(utc(0), "1970-01-01 00:00 UTC");
    assert_eq!(utc(951_782_400), "2000-02-29 00:00 UTC");
    assert_eq!(utc(START), "2027-01-15 08:00 UTC");
    assert_eq!(duration(65), "1 min 05 s");
    assert_eq!(duration(3725), "1 h 02 min");
    let raw = (32u64 << 48) | (15 << 16) | 6614;
    assert_eq!(driver_text(raw, true), "32.0.15.6614 (NVIDIA 566.14)");
    assert_eq!(driver_text(raw, false), "32.0.15.6614");
}

// ---- the package

#[test]
fn bundle_lists_the_session_files_and_masks_text() {
    let d = tmp("bundle");
    let install = d.join("Larp");
    let title = install.join("data").join("7952987A");
    write_at(&install.join("logs").join("debug").join("play.log"), "run of C:\\Users\\Jonas\\Larp on PC JONAS-PC", END);
    write_at(&install.join("logs").join("play.log"), "a later ordinary run", END + 900);
    write_at(&install.join("logs").join("shader.log"), "in the session", START + 10);
    write_at(&install.join("logs").join("old.log"), "older run", START - 900);
    write_at(&install.join("bin").join("logs").join("play.log"), "bin log", START + 20);
    write(&title.join("crashes.log"), "crash");
    write(&title.join("settings.ini"), "[picture]\nframe_rate = 60\n");
    write(&title.join("menu_style.ini"), "console = series-x\n");
    write(&install.join("controls.ini"), "[keys]\n");
    write(&install.join("BUILD-LOCAL.txt"), "Gebaut aus git: a1b2c3d x\n");
    write(&state_path(&install), "{}");
    let shot_dir = d.join("Captures");
    write_at(&shot_dir.join("Jonas shot.png"), "PNGDATA Jonas", START + 30);
    write_at(&d.join("Screens").join("Jonas shot.png"), "PNG2", START + 40);
    let shots = find_screenshots(
        &[("gamebar".into(), shot_dir), ("screenshots".into(), d.join("Screens"))],
        START,
        END,
    );
    assert_eq!(shots.len(), 2);
    let session = Session { started_unix: START, ended_unix: Some(END), env: vec![] };
    let mask = |s: &str| crate::aihelp::redact(s, "Jonas", "JONAS-PC", r"C:\Users\Jonas");
    let entries = bundle_entries(&install, &session, END, Some("report,fps\r\n".into()), &shots, &mask);
    let names: Vec<&str> = entries.iter().map(|e| e.name.as_str()).collect();
    assert_eq!(
        names,
        [
            "logs/play.log",
            "logs/shader.log",
            "logs/bin/play.log",
            "logs/crashes.log",
            "frame-stats.csv",
            "version/BUILD-LOCAL.txt",
            "settings/settings.ini",
            "settings/menu_style.ini",
            "settings/controls.ini",
            "settings/launcher-debug.json",
            "screenshots/_user_ shot.png",
            "screenshots/2-_user_ shot.png",
        ]
    );
    // the session's own copy of play.log, not the later run's
    assert_eq!(entries[0].content, Content::Text(install.join("logs").join("debug").join("play.log")));
    assert!(matches!(entries[10].content, Content::Raw(_)));

    let mut all = entries.clone();
    all.insert(0, Entry { name: "report.md".into(), content: Content::Made("# report by Jonas".into()) });
    let zip_path = d.join("out.zip");
    let n = write_bundle(&zip_path, &all, &mask).unwrap();
    assert_eq!(n, all.len());
    assert!(!d.join("out.zip.part").exists());
    let mut a = zip::ZipArchive::new(fs::File::open(&zip_path).unwrap()).unwrap();
    let read = |a: &mut zip::ZipArchive<fs::File>, name: &str| {
        let mut s = String::new();
        std::io::Read::read_to_string(&mut a.by_name(name).unwrap(), &mut s).unwrap();
        s
    };
    assert_eq!(read(&mut a, "report.md"), "# report by <user>");
    let log = read(&mut a, "logs/play.log");
    assert!(!log.contains("Jonas") && !log.contains("JONAS-PC"), "{log}");
    assert!(log.contains("%USERPROFILE%") && log.contains("<pc>"), "{log}");
    // a picture is copied as it is
    assert_eq!(read(&mut a, "screenshots/_user_ shot.png"), "PNGDATA Jonas");
    let _ = fs::remove_dir_all(&d);
}
