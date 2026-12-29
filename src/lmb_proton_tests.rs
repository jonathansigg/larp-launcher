use super::*;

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
