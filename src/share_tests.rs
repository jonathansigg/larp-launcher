//! Tests of the shared saves, in temp folders only.

use super::*;

const T: &str = "0A1B2C3D";
const BOX: &str = "saves/0009000000000001/cfg";

struct Pc {
    root: PathBuf,
    dirs: Dirs,
    file: PathBuf,
}

/// Both engines installed, without saves.
fn pc(name: &str) -> Pc {
    let root = std::env::temp_dir().join(format!("larp-launcher-share-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&root);
    let dirs = Dirs { larp: root.join("larp"), lmb: root.join("lmb") };
    fs::create_dir_all(&dirs.larp).unwrap();
    fs::create_dir_all(&dirs.lmb).unwrap();
    #[cfg(target_os = "linux")]
    crate::linux::hooks::DATA_ROOT.with(|c| *c.borrow_mut() = Some(root.join("larp-data")));
    Pc { file: root.join("state").join("share.json"), dirs, root }
}

impl Pc {
    fn title(&self, side: Side) -> PathBuf {
        self.dirs.data(side).join(T)
    }

    fn put(&self, side: Side, rel: &str, text: &str) {
        put(&self.title(side).join(rel), text.as_bytes());
    }

    /// A save in the older layout, and something in storage.
    fn old(&self, side: Side, name: &str, text: &str) {
        self.put(side, &format!("{BOX}/{name}/.display"), "Slot");
        self.put(side, &format!("{BOX}/{name}/data%2Ebin"), text);
        self.put(side, "storage/s/index", "storage");
    }

    /// The same as version `n`.
    fn versioned(&self, side: Side, name: &str, n: u32, text: &str) {
        let dir = format!("{BOX}/{name}~{:016x}/v{n}", fnv(name));
        let mut manifest = Vec::new();
        for s in [name, "Slot", "data.bin"] {
            manifest.extend_from_slice(&(s.len() as u32).to_le_bytes());
            manifest.extend_from_slice(s.as_bytes());
        }
        put(&self.title(side).join(&dir).join("manifest"), &manifest);
        self.put(side, &format!("{dir}/0"), text);
        self.put(side, "storage/s/index", "storage");
    }

    fn sync(&self) -> Result<Outcome, String> {
        self.sync_as(None, None)
    }

    fn sync_as(&self, choice: Option<&Choice>, starting: Option<Side>) -> Result<Outcome, String> {
        sync("en", &self.dirs, &self.file, choice, starting, 1000)
    }

    fn status(&self) -> &'static str {
        self.sync().unwrap().status
    }

    fn tree(&self, side: Side) -> BTreeMap<String, String> {
        files_of("en", &self.title(side)).unwrap().files
    }
}

impl Drop for Pc {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.root);
    }
}

fn put(p: &Path, bytes: &[u8]) {
    fs::create_dir_all(p.parent().unwrap()).unwrap();
    fs::write(p, bytes).unwrap();
}

use Side::{Larp, Lmb};

#[test]
fn a_side_without_saves_gets_the_others() {
    let p = pc("first");
    assert_eq!(p.status(), "nothing");
    p.old(Larp, "slot", "one");
    let o = p.sync().unwrap();
    assert_eq!((o.status, o.from, o.backups.len()), ("copied", Some(Larp), 0));
    assert_eq!(p.tree(Larp), p.tree(Lmb));
    assert_eq!(p.status(), "same");
    assert!(!p.dirs.data(Lmb).join(WORK).exists() && !p.dirs.data(Lmb).join(TRASH).exists());
}

#[test]
fn a_started_game_without_a_save_only_receives() {
    let p = pc("started");
    p.put(Lmb, "storage/s/index", "fresh");
    p.old(Larp, "slot", "one");
    let o = p.sync().unwrap();
    assert_eq!((o.status, o.from), ("copied", Some(Larp)));
    let kept = Path::new(&o.backups[0]).join("data").join(T).join("storage/s/index");
    assert_eq!(fs::read_to_string(kept).unwrap(), "fresh");
}

#[test]
fn the_side_that_changed_wins_and_the_other_is_backed_up() {
    let p = pc("changed");
    p.versioned(Larp, "slot", 1, "one");
    assert_eq!(p.status(), "copied");
    p.versioned(Lmb, "slot", 2, "two");
    let before = p.tree(Larp);
    let o = p.sync().unwrap();
    assert_eq!((o.status, o.from), ("copied", Some(Lmb)));
    assert_eq!(p.tree(Larp), p.tree(Lmb));
    // the backup of larp's side is one its Backup page takes
    let zip = Path::new(&o.backups[0]);
    assert!(zip.starts_with(p.dirs.larp.join("backups")));
    let held = backup::read_backup("en", zip).unwrap().files;
    assert_eq!(held.len(), before.len());
    p.versioned(Larp, "slot", 3, "three");
    assert_eq!(p.sync().unwrap().from, Some(Larp));
}

#[test]
fn the_conversion_of_larp_more_better_is_no_change() {
    let p = pc("converted");
    p.old(Larp, "slot", "one");
    assert_eq!(p.status(), "copied");
    fs::remove_dir_all(p.title(Lmb).join(BOX).join("slot")).unwrap();
    p.versioned(Lmb, "slot", 1, "one");
    let before = p.tree(Larp);
    assert_eq!(p.status(), "same");
    assert_eq!(p.tree(Larp), before);
    // and larp's next save still goes over
    p.old(Larp, "slot", "two");
    assert_eq!(p.sync().unwrap().from, Some(Larp));
}

#[test]
fn versions_do_not_go_to_a_larp_that_never_wrote_one() {
    let p = pc("older");
    p.old(Larp, "slot", "one");
    p.status();
    fs::remove_dir_all(p.title(Lmb).join(BOX).join("slot")).unwrap();
    p.versioned(Lmb, "slot", 2, "two");
    let before = p.tree(Larp);
    assert!(p.sync().unwrap_err().contains("newer format"));
    assert_eq!(p.sync_as(None, Some(Lmb)).unwrap().status, "later");
    assert!(p.sync_as(None, Some(Larp)).is_err());
    assert_eq!(p.tree(Larp), before);
}

#[test]
fn both_changed_asks_and_the_answer_counts_only_for_what_was_shown() {
    let p = pc("ask");
    p.versioned(Larp, "slot", 1, "larp");
    p.versioned(Lmb, "slot", 1, "lmb");
    let (larp, lmb) = (p.tree(Larp), p.tree(Lmb));
    let o = p.sync().unwrap();
    assert_eq!((o.status, o.larp.files, o.lmb.files), ("ask", 3, 3));
    assert_eq!((p.tree(Larp), p.tree(Lmb)), (larp, lmb.clone()), "nothing is touched by the question");
    let choice = Choice { keep: Lmb, seen: o.seen };
    p.versioned(Larp, "slot", 2, "larp again");
    let again = p.sync_as(Some(&choice), None).unwrap();
    assert_eq!(again.status, "ask");
    let done = p.sync_as(Some(&Choice { keep: Lmb, seen: again.seen }), None).unwrap();
    assert_eq!((done.status, p.tree(Larp)), ("copied", lmb));
    assert_eq!(done.backups.len(), 1);
    // both changed after a sync
    p.versioned(Larp, "slot", 5, "a");
    p.versioned(Lmb, "slot", 6, "b");
    assert_eq!(p.status(), "ask");
}

#[test]
fn a_save_that_is_gone_is_asked_about() {
    let p = pc("gone");
    p.versioned(Larp, "a", 1, "a");
    p.versioned(Larp, "b", 1, "b");
    p.status();
    fs::remove_dir_all(p.title(Lmb).join(BOX).join(format!("b~{:016x}", fnv("b")))).unwrap();
    assert_eq!(p.status(), "ask");
}

#[test]
fn half_or_unknown_saves_are_not_copied() {
    let p = pc("half");
    p.versioned(Larp, "slot", 1, "one");
    fs::remove_dir_all(p.title(Larp).join("storage")).unwrap();
    assert!(p.sync().unwrap_err().contains("not complete"));

    // no complete version; both layouts of one container; a file larp-more-better would drop
    let p = pc("broken");
    p.versioned(Larp, "slot", 1, "one");
    fs::remove_file(p.title(Larp).join(BOX).join(format!("slot~{:016x}/v1/0", fnv("slot")))).unwrap();
    assert!(p.sync().unwrap_err().contains("layout"));
    let p = pc("twice");
    p.versioned(Larp, "slot", 1, "one");
    p.old(Larp, "slot", "one");
    assert!(p.sync().unwrap_err().contains("layout"));
    let p = pc("odd");
    p.old(Larp, "slot", "one");
    p.put(Larp, &format!("{BOX}/slot/readme.txt"), "x");
    assert!(p.sync().unwrap_err().contains("layout"));
    let p = pc("user");
    p.put(Larp, "saves/0001/slot.dat", "x");
    p.put(Larp, "storage/x", "x");
    assert!(p.sync().unwrap_err().contains("layout"));
    assert!(!p.title(Lmb).exists());
}

#[test]
fn an_exchange_of_theirs_and_one_folder_for_both_are_refused() {
    let p = pc("pending");
    p.versioned(Larp, "slot", 1, "one");
    p.put(Lmb, ".save-transaction/x", "x");
    assert!(p.sync().unwrap_err().contains("has not finished"));

    let p = pc("same");
    p.versioned(Larp, "slot", 1, "one");
    let data = p.dirs.data(Larp).display().to_string();
    // on Linux an absolute path of the PC is one below Z: in Wine
    let data = if cfg!(target_os = "linux") { format!("Z:{}", data.replace('/', "\\")) } else { data };
    put(&p.dirs.lmb.join("lmb.toml"), format!("[overrides]\nLARP_DATA_DIR = '{data}'\n").as_bytes());
    if lmb::moved_data(&p.dirs.lmb).is_some_and(|m| m.is_dir()) {
        assert!(p.sync().unwrap_err().contains("same data folder"));
    } else {
        assert!(p.sync().is_err());
    }
}

#[cfg(unix)]
#[test]
fn links_are_refused() {
    let p = pc("link");
    p.versioned(Larp, "slot", 1, "one");
    fs::create_dir_all(p.title(Lmb)).unwrap();
    let elsewhere = p.root.join("elsewhere");
    put(&elsewhere.join("x"), b"mine");
    std::os::unix::fs::symlink(&elsewhere, p.title(Lmb).join("saves")).unwrap();
    assert!(p.sync().unwrap_err().contains("is a link"));
    assert_eq!(fs::read(elsewhere.join("x")).unwrap(), b"mine");
}

/// A move of larp's saves to larp-more-better, stopped after `steps` renames.
fn stopped(p: &Pc, steps: usize) {
    let source = read_title("en", &p.dirs.data(Larp), T).unwrap();
    let work = p.dirs.data(Lmb).join(WORK);
    for part in PARTS {
        copy_dir(&p.title(Larp).join(part), &work.join("new").join(part)).unwrap();
    }
    fs::create_dir_all(work.join("old")).unwrap();
    let plan = Plan { title: T.into(), files: source.files };
    fs::write(work.join(PLAN), serde_json::to_vec(&plan).unwrap()).unwrap();
    let dir = p.title(Lmb);
    let moves = PARTS.iter().flat_map(|q| [(dir.join(q), work.join("old").join(q)), (work.join("new").join(q), dir.join(q))]);
    for (from, to) in moves.take(steps) {
        fs::rename(from, to).unwrap();
    }
}

#[test]
fn a_move_that_broke_off_is_undone_or_ended() {
    for steps in 0..=4 {
        let p = pc(&format!("stop{steps}"));
        p.versioned(Larp, "slot", 2, "new");
        p.versioned(Lmb, "slot", 1, "old");
        let before = p.tree(Lmb);
        stopped(&p, steps);
        assert!(interrupted(&p.dirs));
        recover_all("en", &p.dirs, 7).unwrap();
        let want = if steps == 4 { p.tree(Larp) } else { before };
        assert_eq!(p.tree(Lmb), want, "{steps}");
        assert!(!interrupted(&p.dirs));
        assert!(!p.dirs.data(Lmb).join("launcher-share-kept-7").exists(), "{steps}");
    }
}

#[test]
fn saves_made_after_a_move_broke_off_are_kept() {
    for steps in [1, 2] {
        let p = pc(&format!("played{steps}"));
        p.versioned(Larp, "slot", 2, "new");
        p.versioned(Lmb, "slot", 1, "old");
        let before = p.tree(Lmb);
        stopped(&p, steps);
        p.versioned(Lmb, "played", 1, "since");
        recover_all("en", &p.dirs, 7).unwrap();
        assert_eq!(p.tree(Lmb), before);
        let kept = titles_below(&p.dirs.data(Lmb).join("launcher-share-kept-7"));
        assert!(kept.iter().any(|f| f.contains("played~")), "{steps}: {kept:?}");
    }
}

/// Setting the found saves aside fails once: the next try must not take them for its own copy.
#[test]
fn saves_found_in_the_way_survive_a_failed_attempt_to_keep_them() {
    for steps in [1, 2] {
        let p = pc(&format!("keepfail{steps}"));
        p.versioned(Larp, "slot", 2, "new");
        p.versioned(Lmb, "slot", 1, "old");
        let before = p.tree(Lmb);
        stopped(&p, steps);
        p.versioned(Lmb, "played", 1, "since");
        put(&p.dirs.data(Lmb).join("launcher-share-kept-7/x"), b"taken");
        assert!(recover_all("en", &p.dirs, 7).is_err());
        recover_all("en", &p.dirs, 8).unwrap();
        assert_eq!(p.tree(Lmb), before);
        let kept = titles_below(&p.dirs.data(Lmb).join("launcher-share-kept-8"));
        assert!(kept.iter().any(|f| f.contains("played~")), "{steps}: {kept:?}");
    }
}

/// What cannot be compared with the plan is not known to be the launcher's copy.
#[cfg(unix)]
#[test]
fn a_copy_that_cannot_be_read_again_is_kept() {
    let p = pc("unreadable");
    p.versioned(Larp, "slot", 2, "new");
    p.versioned(Lmb, "slot", 1, "old");
    let before = p.tree(Lmb);
    stopped(&p, 2);
    p.versioned(Lmb, "played", 1, "since");
    std::os::unix::fs::symlink(&p.root, p.title(Lmb).join("saves/link")).unwrap();
    recover_all("en", &p.dirs, 7).unwrap();
    assert_eq!(p.tree(Lmb), before);
    assert!(p.dirs.data(Lmb).join(format!("launcher-share-kept-7/new/{BOX}/played~{:016x}/v1/0", fnv("played"))).is_file());
}

fn titles_below(d: &Path) -> Vec<String> {
    let mut out = Vec::new();
    for e in fs::read_dir(d).unwrap().flatten() {
        if e.path().is_dir() {
            out.extend(titles_below(&e.path()));
        } else {
            out.push(e.path().display().to_string());
        }
    }
    out
}

#[test]
fn an_unfinished_copy_is_removed_and_the_saves_stay() {
    let p = pc("unfinished");
    p.versioned(Lmb, "slot", 1, "old");
    put(&p.dirs.data(Lmb).join(WORK).join("new/saves/x"), b"part");
    let before = p.tree(Lmb);
    recover_all("en", &p.dirs, 7).unwrap();
    assert_eq!(p.tree(Lmb), before);
    assert!(!interrupted(&p.dirs));
}

#[test]
fn an_incomplete_backup_is_noticed() {
    let p = pc("backup");
    p.versioned(Larp, "slot", 1, "one");
    p.versioned(Lmb, "slot", 1, "two");
    for side in [Larp, Lmb] {
        let at = back_up("en", &p.dirs, side, 5).unwrap();
        let t = read_title("en", &p.dirs.data(side), T).unwrap();
        check_backup("en", &p.dirs, side, &t, &at).unwrap();
        p.versioned(side, "slot", 2, "later");
        let t = read_title("en", &p.dirs.data(side), T).unwrap();
        assert!(check_backup("en", &p.dirs, side, &t, &at).is_err());
    }
}

#[test]
fn the_state_is_off_when_damaged_and_forgets_other_folders() {
    let p = pc("state");
    put(&p.file, b"{");
    assert_eq!(load(&p.file), State::default());
    p.versioned(Larp, "slot", 1, "one");
    p.status();
    let mut s = load(&p.file);
    assert!(s.at.is_some() && s.titles.contains_key(T) && !s.enabled);
    s.larp = "elsewhere".into();
    store("en", &p.file, &s).unwrap();
    p.versioned(Lmb, "slot", 2, "two");
    assert_eq!(p.status(), "ask", "the record was about another folder");
}
