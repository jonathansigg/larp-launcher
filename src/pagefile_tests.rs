use super::*;
use std::path::PathBuf;

const GB: u64 = 1024;

fn s(v: &[&str]) -> Vec<String> {
    v.iter().map(|x| x.to_string()).collect()
}

fn pc(ram_gib: u64, setting: Setting, allocated: &[(char, u64)], free_gib: u64) -> Detected {
    let alloc: u64 = allocated.iter().map(|a| a.1).sum();
    Detected {
        ram_mib: ram_gib * GB,
        commit_limit_mib: ram_gib * GB + alloc,
        commit_now_mib: 0,
        commit_peak_mib: 0,
        setting: Some(setting),
        allocated: allocated.iter().map(|&(drive, mib)| Allocated { drive, mib }).collect(),
        system_drive: 'C',
        drive_free_mib: Some(free_gib * GB),
        drive_total_mib: Some(1000 * GB),
    }
}

fn manual(drive: char, initial: u32, max: u32) -> Setting {
    Setting::Files(vec![FileSetting { drive, initial_mib: initial, max_mib: max }])
}

#[test]
fn paging_files_parse() {
    assert_eq!(parse_paging_files(&s(&["?:\\pagefile.sys"])), Setting::Automatic);
    assert_eq!(parse_paging_files(&s(&[])), Setting::None);
    assert_eq!(parse_paging_files(&s(&["", "  "])), Setting::None);
    assert_eq!(parse_paging_files(&s(&["C:\\pagefile.sys 32768 65536"])), manual('C', 32768, 65536));
    assert_eq!(parse_paging_files(&s(&["c:\\pagefile.sys 0 0"])), manual('C', 0, 0));
    assert_eq!(parse_paging_files(&s(&["D:\\pagefile.sys"])), manual('D', 0, 0));
    // a maximum below the initial size counts as the initial size
    assert_eq!(parse_paging_files(&s(&["C:\\pagefile.sys 8192 4096"])), manual('C', 8192, 8192));
    let two = parse_paging_files(&s(&["C:\\pagefile.sys 0 0", "D:\\pagefile.sys 4096 8192"]));
    assert!(two.manual());
    assert!(!Setting::Automatic.manual());
    assert!(!manual('C', 0, 0).manual());
    assert_eq!(parse_existing(&s(&["\\??\\C:\\pagefile.sys", "\\??\\d:\\pagefile.sys", "\\??\\C:\\pagefile.sys"])), vec!['C', 'D']);
    assert_eq!(parse_existing(&s(&["garbage"])), Vec::<char>::new());
}

#[test]
fn recommendation_sizes() {
    // RAM 16 → target 48 → 32 GB initial; 32 → 64 → 32; 64 → 96 → 32; 128 → 192 → 64
    for (ram, init) in [(16, 32), (32, 32), (64, 32), (128, 64)] {
        let r = recommend(ram * GB, 'C', None).unwrap();
        assert_eq!((r.initial_mib as u64, r.max_mib as u64), (init * GB, 2 * init * GB), "{ram} GB");
    }
    // the user's 63 GB: 32768 / 65536
    let r = recommend(63 * GB, 'C', None).unwrap();
    assert_eq!((r.initial_mib, r.max_mib), (32768, 65536));
    // rounded up to 4 GB
    let r = recommend(100 * GB, 'C', None).unwrap();
    assert_eq!(r.initial_mib, 52 * 1024);
    // the maximum is capped by the room, never below the initial size
    let r = recommend(64 * GB, 'C', Some(40 * GB)).unwrap();
    assert_eq!((r.initial_mib, r.max_mib), (32768, 40 * 1024));
    assert_eq!(recommend(64 * GB, 'C', Some(31 * GB)), None);
}

#[test]
fn assessment_matrix() {
    for ram in [16, 32, 64, 128] {
        // automatic with a small page file: recommend
        let a = assess(&pc(ram, Setting::Automatic, &[('C', 8 * GB)], 500));
        assert_eq!(a.state, State::Recommend, "{ram} GB automatic");
        assert!(!a.pending_restart);
        let rec = a.recommended.clone().unwrap();
        assert_eq!(rec.drive, 'C');
        // applying the recommendation makes it ok (pending until the restart)
        let after = pc(ram, manual('C', rec.initial_mib, rec.max_mib), &[('C', 8 * GB)], 500);
        let b = assess(&after);
        assert_eq!(b.state, State::Ok, "{ram} GB applied");
        assert!(b.pending_restart);
        let restarted = assess(&pc(ram, manual('C', rec.initial_mib, rec.max_mib), &[('C', rec.initial_mib as u64)], 500));
        assert_eq!(restarted.state, State::Ok);
        assert!(!restarted.pending_restart);
        // automatic that is already large: ok
        let big = assess(&pc(ram, Setting::Automatic, &[('C', (ram * GB).max(32 * GB))], 500));
        assert_eq!(big.state, State::Ok, "{ram} GB big automatic");
        // low disk: not enough space
        let low = assess(&pc(ram, Setting::Automatic, &[('C', 4 * GB)], 40));
        assert_eq!(low.state, State::NoSpace, "{ram} GB low disk");
        assert_eq!(low.recommended, None);
        // no page file at all
        assert_eq!(assess(&pc(ram, Setting::None, &[], 500)).state, State::Recommend);
    }
    // the user's PC: 63 GB, automatic 15.5 GB → recommend 32768/65536
    let a = assess(&pc(63, Setting::Automatic, &[('C', 15872)], 500));
    assert_eq!(a.state, State::Recommend);
    let r = a.recommended.unwrap();
    assert_eq!((r.initial_mib, r.max_mib), (32768, 65536));
    // a manual setting too small
    assert_eq!(assess(&pc(64, manual('C', 8192, 16384), &[('C', 8192)], 500)).state, State::Recommend);
    // the room counts the page file already on the drive: 25 GB free + 16 GB file − 120 GB reserve
    let tight = pc(64, Setting::Automatic, &[('C', 16 * GB)], 125);
    assert_eq!(assess(&tight).room_mib, Some(21 * GB));
    // unknown without RAM or setting
    let mut u = pc(64, Setting::Automatic, &[], 500);
    u.setting = None;
    assert_eq!(assess(&u).state, State::Unknown);
    u = pc(0, Setting::Automatic, &[], 500);
    assert_eq!(assess(&u).state, State::Unknown);
    // switched back to none while a file is still in use: pending
    assert!(assess(&pc(64, Setting::None, &[('C', 4096)], 500)).pending_restart);
    // a file left on another drive: pending
    assert!(assess(&pc(64, manual('C', 32768, 65536), &[('C', 32768), ('D', 2048)], 500)).pending_restart);
}

#[test]
fn script_only_has_validated_values() {
    let op = Op::Manual { drive: 'c', initial_mib: 32768, max_mib: 65536 };
    let script = build_script(&op, None).unwrap();
    assert!(script.contains("'C:\\pagefile.sys'"));
    assert!(script.contains("[uint32]32768") && script.contains("[uint32]65536"));
    assert!(script.contains("AutomaticManagedPagefile = $false"));
    assert!(script.contains("$result = $null"));
    let auto = build_script(&Op::Automatic, None).unwrap();
    assert!(auto.contains("AutomaticManagedPagefile = $true") && !auto.contains("PageFileSetting"));
    // refused
    for bad in [
        Op::Manual { drive: '1', initial_mib: 4096, max_mib: 8192 },
        Op::Manual { drive: '\'', initial_mib: 4096, max_mib: 8192 },
        Op::Manual { drive: 'ä', initial_mib: 4096, max_mib: 8192 },
        Op::Manual { drive: 'C', initial_mib: 1023, max_mib: 8192 },
        Op::Manual { drive: 'C', initial_mib: 8192, max_mib: 4096 },
        Op::Manual { drive: 'C', initial_mib: 4096, max_mib: 1_048_577 },
        Op::Manual { drive: 'C', initial_mib: 0, max_mib: 0 },
    ] {
        assert!(build_script(&bad, None).is_err(), "{bad:?}");
    }
    assert!(build_script(&Op::Manual { drive: 'Z', initial_mib: 1024, max_mib: 1_048_576 }, None).is_ok());
    // the result path only when it is plain
    let ok = PathBuf::from(r"C:\Users\Jo Doe\AppData\Local\Temp\larp-launcher-pagefile-1-2.json");
    assert!(build_script(&op, Some(&ok))
        .unwrap()
        .contains(r"$result = 'C:\Users\Jo Doe\AppData\Local\Temp\larp-launcher-pagefile-1-2.json'"));
    for bad in [
        r"C:\Users\O'Brien\Temp\r.json",
        r"C:\Users\O’Brien\Temp\r.json",
        r"C:\Temp\$(calc).json",
        r"C:\Temp\r.txt",
        r"relative\r.json",
        r"C:\Temp\..\r.json",
        r"C:\Temp\a`b.json",
    ] {
        assert!(build_script(&op, Some(Path::new(bad))).unwrap().contains("$result = $null"), "{bad}");
    }
    // every number in the manual script is one of ours (or the exit codes)
    let digits: Vec<&str> = script.split(|c: char| !c.is_ascii_digit()).filter(|w| !w.is_empty()).collect();
    for d in digits {
        assert!(["32768", "65536", "32", "0", "1", "8"].contains(&d), "unexpected number {d}");
    }
}

#[test]
fn result_file_parse() {
    assert_eq!(parse_result("\u{feff}{\"ok\":true,\"error\":\"\"}\r\n"), Some(Ok(())));
    assert_eq!(parse_result("{\"error\":\"Zugriff verweigert\",\"ok\":false}"), Some(Err("Zugriff verweigert".into())));
    assert_eq!(parse_result("{\"ok\":false}"), Some(Err(String::new())));
    assert_eq!(parse_result("nope"), None);
    assert_eq!(parse_result("{}"), None);
}

#[test]
fn encoded_command_is_utf16_base64() {
    assert_eq!(base64(b""), "");
    assert_eq!(base64(b"f"), "Zg==");
    assert_eq!(base64(b"fo"), "Zm8=");
    assert_eq!(base64(b"foo"), "Zm9v");
    assert_eq!(base64(b"foobar"), "Zm9vYmFy");
    // "a" in UTF-16LE is 61 00
    assert_eq!(encoded_command("a"), "YQA=");
}

#[test]
fn ui_keys_exist_in_every_language() {
    let text = std::fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("ui").join("i18n.js")).unwrap();
    for key in [
        "pagefile.heading",
        "pagefile.intro",
        "pagefile.recheck",
        "pagefile.status_loading",
        "pagefile.status_ok",
        "pagefile.status_recommend",
        "pagefile.status_nospace",
        "pagefile.status_unknown",
        "pagefile.status_pending",
        "pagefile.ram",
        "pagefile.commit",
        "pagefile.setting",
        "pagefile.allocated",
        "pagefile.drive",
        "pagefile.verdict_ok",
        "pagefile.verdict_recommend",
        "pagefile.verdict_nospace",
        "pagefile.verdict_unknown",
        "pagefile.why",
        "pagefile.nospace_why",
        "pagefile.pending",
        "pagefile.warning",
        "pagefile.warning_paused",
        "pagefile.apply",
        "pagefile.automatic",
        "pagefile.restart",
        "pagefile.confirm_title",
        "pagefile.confirm_text",
        "pagefile.confirm_ok",
        "pagefile.auto_title",
        "pagefile.auto_text",
        "pagefile.auto_ok",
        "pagefile.restart_title",
        "pagefile.restart_text",
        "pagefile.restart_ok",
        "pagefile.saved",
        "pagefile.cancelled",
        "pagefile.failed",
        "pagefile.set_auto",
        "pagefile.set_none",
        "pagefile.set_system",
        "pagefile.set_manual",
        "pagefile.privacy",
        "pagefile.restarting",
        "pagefile.commit_value",
        "pagefile.drive_value",
        "pagefile.allocated_none",
        "logs.jump_pagefile",
    ] {
        assert_eq!(text.matches(&format!("    \"{key}\":")).count(), crate::i18n::LANGS.len(), "{key}");
    }
}

/// Reads this PC (read-only); shows what the card would say with `--nocapture`.
#[cfg(windows)]
#[test]
fn detect_reads_this_pc() {
    let d = detect();
    let a = assess(&d);
    println!("{d:#?}\n{a:#?}");
    assert!(d.ram_mib > 0 && d.commit_limit_mib >= d.ram_mib);
    assert!(d.setting.is_some());
}
