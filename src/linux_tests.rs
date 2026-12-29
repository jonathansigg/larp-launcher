use super::*;

#[test]
fn env_file_values() {
    let t = "# c\nLARP_HOME=\"$HOME/Games/l\"\nexport LARP_LINUX_DATA='/mnt/a b'\nX=~/y # z\nBAD=\"$(pwd)/x\"\n#LARP_LINUX_CACHE=/no\n";
    let get = |n| env_file_value(t, n, "/home/u");
    assert_eq!(get("LARP_HOME").as_deref(), Some("/home/u/Games/l"));
    assert_eq!(get("LARP_LINUX_DATA").as_deref(), Some("/mnt/a b"));
    assert_eq!(get("X").as_deref(), Some("/home/u/y"));
    assert_eq!(get("BAD"), None);
    assert_eq!(get("LARP_LINUX_CACHE"), None);
}

#[test]
fn larp_is_found_by_its_command_line() {
    let images = ["larp.exe", "larp-probe.exe"];
    let is = |args: &[&str]| is_larp_cmdline(args.join("\0").as_bytes(), &images);
    assert!(is(&[r"Z:\home\u\Games\Larp\bin\larp.exe", "run", r"Z:\g\game.exe"]));
    assert!(is(&["/home/u/Games/Larp/bin/LARP.EXE"]));
    assert!(is(&["bash", "/home/u/Games/Larp/linux/run.sh", "--no-tail"]));
    // the launcher, an editor with the file open, cmd.exe with the batch file
    assert!(!is(&["/home/u/source/larp-launcher/target/release/larp-launcher"]));
    assert!(!is(&["nvim", "/home/u/Games/Larp/linux/run.sh"]));
    assert!(!is(&["grep", "larp.exe"]));
    assert!(!is(&[""]));
}

#[test]
fn chosen_settings_win_over_run_sh() {
    let t = "[picture]\nframe_rate = 40\nupscaler = default\nupscaler_mode = quality\nreflex = off\n[layer]\nframe_generation = 2x\n";
    let want = [("LARP_FRAME_RATE", "40"), ("LARP_UPSCALER_SCALE", "quality"), ("LARP_REFLEX", "off")];
    assert_eq!(chosen_settings(t), want.map(|(k, v)| (k.to_string(), v.to_string())));
    assert!(chosen_settings("").is_empty());
}

#[test]
fn scripts_get_their_exec_bit() {
    use std::os::unix::fs::PermissionsExt;
    let d = std::env::temp_dir().join(format!("larp-launcher-linux-exec-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(d.join("linux")).unwrap();
    for f in ["run.sh", "config.example.env"] {
        std::fs::write(d.join("linux").join(f), "").unwrap();
        std::fs::set_permissions(d.join("linux").join(f), std::fs::Permissions::from_mode(0o644)).unwrap();
    }
    make_scripts_executable(&d);
    let mode = |f: &str| std::fs::metadata(d.join("linux").join(f)).unwrap().permissions().mode() & 0o777;
    assert_eq!((mode("run.sh"), mode("config.example.env")), (0o755, 0o644));
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn facts_are_parsed() {
    let g = parse_nvidia_smi("NVIDIA GeForce RTX 4070, 12282, 610.10, 0x278610DE\nbroken\n");
    assert_eq!(g.len(), 1);
    assert_eq!((g[0].name.as_str(), g[0].vendor_id, g[0].device_id), ("NVIDIA GeForce RTX 4070", 0x10DE, 0x2786));
    assert_eq!(g[0].vram_bytes, 12282 * 1024 * 1024);
    let l = "03:00.0 \"VGA compatible controller\" \"Advanced Micro Devices, Inc. [AMD/ATI]\" \"Navi 48 [Radeon RX 9070/9070 XT]\" -rc0 \"x\" \"y\"";
    assert_eq!(parse_lspci_name(l).as_deref(), Some("Radeon RX 9070/9070 XT"));
    let k = r#"{"outputs":[
      {"enabled":true,"connected":true,"priority":2,"currentModeId":"1","modes":[{"id":"1","refreshRate":60,"size":{"width":1920,"height":1080}}]},
      {"enabled":true,"connected":true,"priority":1,"hdr":true,"currentModeId":"7","modes":[{"id":"6","refreshRate":60,"size":{"width":1,"height":1}},{"id":"7","refreshRate":143.97,"size":{"width":3440,"height":1440}}]}]}"#;
    assert_eq!(parse_kscreen(k), Some(crate::hardware::Monitor { width: 3440, height: 1440, refresh_hz: 144, hdr_on: true }));
    let [y, mo, d, ..] = local_time();
    assert!(y >= 2026 && (1..=12).contains(&mo) && (1..=31).contains(&d));
    assert!(free_bytes(Path::new("/")).is_some_and(|b| b > 0));
    assert_eq!(free_bytes(Path::new("/does/not/exist")), None);
}

#[test]
fn pads_are_parsed() {
    use crate::gamepads::{Connection, Kind};
    let t = "I: Bus=0003 Vendor=045e Product=028e Version=0114\nN: Name=\"Xbox 360 pad\"\nH: Handlers=event6 js0 \nB: KEY=7cdb000000000000 0 0 0 0\n\n\
I: Bus=0005 Vendor=054c Product=0ce6 Version=8100\nN: Name=\"Wireless Controller\"\nH: Handlers=event7 js1 \nB: KEY=7cdb000000000000 0 0 0 0\n\n\
I: Bus=0005 Vendor=054c Product=0ce6 Version=8100\nN: Name=\"Wireless Controller Motion Sensors\"\nH: Handlers=event8 js2 \n\n\
I: Bus=0003 Vendor=3434 Product=d030 Version=0111\nN: Name=\"Some Keyboard\"\nH: Handlers=sysrq kbd event9 leds js3 \n\n\
I: Bus=0003 Vendor=3434 Product=d030 Version=0111\nN: Name=\"Some Receiver\"\nH: Handlers=event6 js4 \nB: KEY=ffff00000000 0 0 0 0\n\n\
I: Bus=0005 Vendor=045e Product=0b22 Version=0521\nN: Name=\"Xbox Wireless Controller\"\nH: Handlers=sysrq kbd event22 js5 \nB: KEY=7fff000000000000 1000000000000 8000000000 e080ffdf01cfffff fffffffffffffffe\n\n";
    let p = parse_input_devices(t);
    assert_eq!(p.len(), 3, "{p:?}");
    // over Bluetooth its Share button makes it a "kbd" too
    assert_eq!((p[2].kind, p[2].connection), (Kind::Xbox, Some(Connection::Bluetooth)));
    assert_eq!((p[0].kind, p[0].connection), (Kind::Xbox, Some(Connection::Usb)));
    assert_eq!((p[1].kind, p[1].name.as_str(), p[1].connection), (Kind::Dualsense, "DualSense", Some(Connection::Bluetooth)));
}

#[test]
fn mods_beside_larp_win_over_wines_own_libraries() {
    let d = std::env::temp_dir().join(format!("larp-launcher-linux-proxy-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    assert_eq!(dll_overrides(&d.join("missing"), None), None);
    std::fs::write(d.join("msvcp140.dll"), "").unwrap();
    assert_eq!(dll_overrides(&d, Some("dxgi=n")), None);
    std::fs::write(d.join("XInput1_4.dll"), "").unwrap();
    std::fs::write(d.join("winmm.dll.off"), "").unwrap();
    assert_eq!(dll_overrides(&d, None).as_deref(), Some("xinput1_4=n,b"));
    std::fs::write(d.join("winmm.dll"), "").unwrap();
    assert_eq!(dll_overrides(&d, Some("dxgi=n")).as_deref(), Some("winmm,xinput1_4=n,b;dxgi=n"));
    let _ = std::fs::remove_dir_all(&d);
}

/// What this PC has: `cargo test this_pcs_pads -- --ignored --nocapture`.
#[test]
#[ignore]
fn this_pcs_pads() {
    println!("{:?}", gamepads());
}

#[test]
fn secrets_go_through_the_pipe_only() {
    use std::os::unix::fs::PermissionsExt;
    let d = std::env::temp_dir().join(format!("larp-launcher-linux-secret-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    // a stand-in for secret-tool: one file as the keyring, its arguments noted
    let tool = d.join("secret-tool");
    let (args, store) = (d.join("args"), d.join("store"));
    let script = format!(
        "#!/bin/sh\necho \"$@\" >> '{}'\ncase $1 in store) cat > '{s}';; lookup) cat '{s}';; clear) rm '{s}';; esac\n",
        args.display(),
        s = store.display()
    );
    std::fs::write(&tool, script).unwrap();
    std::fs::set_permissions(&tool, std::fs::Permissions::from_mode(0o755)).unwrap();
    let t = tool.to_string_lossy().into_owned();
    assert_eq!(secret_read(&t, "a/b"), None);
    secret_write(&t, "a/b", "s3cret").unwrap();
    assert_eq!(secret_read(&t, "a/b").as_deref(), Some("s3cret"));
    secret_delete(&t, "a/b");
    assert_eq!(secret_read(&t, "a/b"), None);
    let seen = std::fs::read_to_string(&args).unwrap();
    assert!(seen.contains("store --label larp Launcher application a/b") && !seen.contains("s3cret"), "{seen}");
    // no secret-tool on this PC
    assert!(secret_write("/does/not/exist", "a", "s3cret").unwrap_err().contains("libsecret"));
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn a_larp_that_hangs_while_ending_is_found_and_ended() {
    assert_eq!(parent_and_hung("Name:\tmain\nState:\tZ (zombie)\nPPid:\t7\nThreads:\t16\n"), Some((7, true)));
    assert_eq!(parent_and_hung("Name:\tmain\nState:\tZ (zombie)\nPPid:\t7\nThreads:\t1\n"), Some((7, false)));
    assert_eq!(parent_and_hung("Name:\tmain\nState:\tS (sleeping)\nPPid:\t7\nThreads:\t16\n"), Some((7, false)));
    // like larp under Wine: the main thread ends, another one waits for ever
    let code = "import ctypes,threading,time\nthreading.Thread(target=time.sleep,args=(60,)).start()\nctypes.CDLL(None).syscall(60,0)";
    let mut run = std::process::Command::new("bash").args(["-c", "python3 -I -c \"$0\"; exit 5", code]).spawn().unwrap();
    let root = run.id() as i32;
    let end = std::time::Instant::now() + std::time::Duration::from_secs(10);
    while hung_below(root).is_empty() && std::time::Instant::now() < end {
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
    assert_eq!(hung_below(root).len(), 1);
    assert!(hung_below(i32::MAX).is_empty());
    for pid in hung_below(root) {
        unsafe { libc::kill(pid, libc::SIGKILL) };
    }
    // the script goes on after it, as run.sh does
    assert_eq!(run.wait().unwrap().code(), Some(5));
}

/// Opens an invisible KWin: `cargo test -- --ignored an_invisible_screen`.
#[test]
#[ignore]
fn an_invisible_screen() {
    assert!(can_hide());
    let d = std::env::temp_dir().join(format!("larp-launcher-hidden-{}", std::process::id()));
    std::fs::create_dir_all(&d).unwrap();
    let script = d.join("run.sh");
    std::fs::write(&script, "echo \"$DISPLAY|$WAYLAND_DISPLAY|$1\"; exit 3\n").unwrap();
    let out = std::process::Command::new("bash").args(["-c", HIDDEN_RUN, "larp-hidden"]).arg(&script).arg("a b").output().unwrap();
    let text = String::from_utf8_lossy(&out.stdout).trim().to_string();
    assert_eq!(out.status.code(), Some(3), "{}", String::from_utf8_lossy(&out.stderr));
    assert!(text.starts_with(':') && text.ends_with("||a b"), "{text}");
    assert_ne!(text.split('|').next(), std::env::var("DISPLAY").ok().as_deref());
    std::fs::remove_dir_all(&d).unwrap();
}

#[test]
fn hdr_in_settings_ini() {
    assert!(hdr_chosen("[picture]\nhdr = on\n"));
    assert!(!hdr_chosen("[picture]\nhdr = default\n"));
    assert!(!hdr_chosen("[layer]\nhdr = on\n"));
    assert!(!hdr_chosen(""));
}

#[test]
fn proton_without_a_choice_is_run_shs() {
    let d = std::env::temp_dir().join(format!("larp-launcher-proton-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    let roots = steam_roots(&d);
    let put = |p: &str| {
        let p = roots[0].join(p);
        std::fs::create_dir_all(&p).unwrap();
        std::fs::write(p.join("proton"), "").unwrap();
        p
    };
    assert_eq!(default_proton(&roots, true), None);
    for unfit in ["GE-Proton10-30", "GE-Proton11-18", "UMU-Proton-11.0-2e"] {
        put(&format!("compatibilitytools.d/{unfit}"));
    }
    std::fs::create_dir_all(roots[0].join("compatibilitytools.d/GE-Proton12-1")).unwrap(); // no Proton in it
    assert_eq!(default_proton(&roots, false), None);
    put("compatibilitytools.d/GE-Proton11-16");
    let ge = put("compatibilitytools.d/GE-Proton11-19-x86_64");
    assert_eq!((default_proton(&roots, true), default_proton(&roots, false)), (Some(ge.clone()), Some(ge.clone())));
    let experimental = put("steamapps/common/Proton - Experimental");
    assert_eq!((default_proton(&roots, true), default_proton(&roots, false)), (Some(experimental), Some(ge)));
    std::fs::remove_dir_all(&d).unwrap();
}

#[test]
fn larp_more_better_gets_a_proton_it_runs_with() {
    let d = std::env::temp_dir().join(format!("larp-launcher-lmb-proton-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    let roots = steam_roots(&d);
    let put = |p: &str| {
        let p = roots[0].join(p);
        std::fs::create_dir_all(&p).unwrap();
        std::fs::write(p.join("proton"), "").unwrap();
        OsString::from(p)
    };
    let of = |own: Option<&OsString>, larps: Option<&OsString>| {
        let p = choose_lmb_proton(own.cloned(), larps.cloned(), &roots, true);
        (p.path, p.unfit)
    };
    // nothing that does is installed: the choice stays, and the crash text says what is needed
    assert_eq!(of(None, None), (None, true));
    let old = put("compatibilitytools.d/GE-Proton11-17");
    put("compatibilitytools.d/GE-Proton11-18"); // withdrawn
    assert_eq!(of(None, None), (Some(old.clone()), true));
    assert_eq!(of(None, Some(&old)), (Some(old.clone()), true));

    let fit = put("compatibilitytools.d/GE-Proton11-19-x86_64");
    let newest = put("compatibilitytools.d/GE-Proton11-20");
    let umu: OsString = "/x/UMU-Proton-11.0-2e/".into();
    for replaced in [None, Some(&old), Some(&"GE-Proton11-18".into()), Some(&"GE-Proton10-30".into()), Some(&umu)] {
        assert_eq!(of(None, replaced), (Some(newest.clone()), false), "{replaced:?}");
    }
    // one that does, or of which nothing is known, stays
    for kept in [&fit, &"GE-Proton".into(), &"/x/proton-cachyos".into()] {
        assert_eq!(of(None, Some(kept)), (Some(kept.clone()), false));
    }
    // the launcher's own environment wins
    assert_eq!(of(Some(&old), Some(&fit)), (Some(old.clone()), true));
    let experimental = put("steamapps/common/Proton - Experimental");
    assert_eq!(of(None, None), (Some(experimental), false));
    std::fs::remove_dir_all(&d).unwrap();
}
