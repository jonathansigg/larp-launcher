//! One set of saves for larp and larp-more-better: before a start, or on a click, the side that
//! changed since the last time is copied over the other one (`share_pages` calls it and makes sure
//! that nothing runs). The two keep their own folders; nothing is linked, and two states are never
//! mixed: `saves` and `storage` of a title go together or not at all, as larp-more-better's notes
//! ask for. Where both sides changed, or nothing is known about them, the user chooses.
//!
//! What is replaced is backed up first and the backup compared with it. The copy is made beside the
//! target in `.launcher-share` and moved in by renames; `recover` undoes a move that did not end.
//!
//! larp-more-better keeps a save container as versions (`<name>~<hash>/v<N>/`) and turns the older
//! layout, a folder with one file per blob, into that when it opens the saves; the old folder is
//! deleted (its `larp-hle/src/modules/xgamesave.rs`). So contents are compared, not files, and
//! versions only go to a larp that has written some itself: whether an older one reads them is not
//! known, and it would start without a save.

use crate::i18n::{tr, trf};
use crate::install::is_link;
use crate::mods::write_err;
use crate::{backup, durable, lmb};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

/// What belongs together in a title's folder.
const PARTS: [&str; 2] = ["saves", "storage"];
/// The one user of both engines (`xuser::XUID`).
const USER: &str = "0009000000000001";
/// The staged copy in a data folder, with `PLAN`, `new` and `old`.
const WORK: &str = ".launcher-share";
const TRASH: &str = ".launcher-share-trash";
const PLAN: &str = "plan.json";
/// The folder title data is in before the title is known.
const NO_TITLE: &str = "00000000";
/// Their unfinished exchange of saves; their launcher ends it.
const THEIR_PENDING: &str = ".save-transaction";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Side {
    Larp,
    Lmb,
}

impl Side {
    fn name(self) -> &'static str {
        match self {
            Side::Larp => "larp",
            Side::Lmb => "larp-more-better",
        }
    }
}

/// The two install folders.
pub struct Dirs {
    pub larp: PathBuf,
    pub lmb: PathBuf,
}

impl Dirs {
    fn data(&self, side: Side) -> PathBuf {
        match side {
            Side::Larp => crate::paths::data_dir(&self.larp),
            Side::Lmb => lmb::moved_data(&self.lmb).unwrap_or_else(|| self.lmb.join("data")),
        }
    }
}

// ---------------------------------------------------------------- what is remembered

/// `share.json` beside `launcher.json`.
#[derive(Debug, Default, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct State {
    pub enabled: bool,
    /// When both sides were last the same (Unix time).
    pub at: Option<u64>,
    /// The data folders `titles` is about.
    larp: String,
    lmb: String,
    titles: BTreeMap<String, Synced>,
}

#[derive(Debug, Default, Clone, PartialEq, Serialize, Deserialize)]
struct Synced {
    print: String,
    containers: BTreeSet<String>,
}

/// A file that is missing or damaged is an empty state: off, and nothing known about the sides.
pub fn load(file: &Path) -> State {
    fs::read(file).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default()
}

pub fn store(lang: &str, file: &Path, state: &State) -> Result<(), String> {
    let write = || {
        fs::create_dir_all(file.parent().unwrap_or(file))?;
        durable::write_atomic(file, &serde_json::to_vec_pretty(state)?)
    };
    write().map_err(|e: io::Error| write_err(lang, file, &e))
}

// ---------------------------------------------------------------- reading a side

/// The saves of one title on one side.
#[derive(Debug, Default)]
struct Title {
    /// The folder's name; empty: there is none.
    name: String,
    /// Every file of `PARTS` by its path in the title's folder, with its sha256.
    files: BTreeMap<String, String>,
    /// The same as contents, whatever the layout of the containers.
    contents: BTreeMap<String, String>,
    containers: BTreeSet<String>,
    /// It has a container kept as versions.
    versions: bool,
    size: u64,
    newest: u64,
}

impl Title {
    fn has(&self, part: &str) -> bool {
        self.files.keys().any(|f| f.split('/').next() == Some(part))
    }

    fn print(&self) -> String {
        let mut h = Sha256::new();
        for (k, v) in &self.contents {
            h.update((k.len() as u64).to_le_bytes());
            h.update(k);
            h.update(v);
        }
        hex(&h.finalize())
    }
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

fn digest(bytes: &[u8]) -> String {
    hex(&Sha256::digest(bytes))
}

fn read_err(lang: &str, p: &Path, e: &io::Error) -> String {
    trf(lang, "err.read_file", &[("file", &p.display().to_string()), ("e", &e.to_string())])
}

fn layout_err(lang: &str, p: &Path) -> String {
    trf(lang, "err.share_layout", &[("p", &p.display().to_string())])
}

fn no_link(lang: &str, p: &Path) -> Result<(), String> {
    if is_link(p) {
        return Err(trf(lang, "err.share_link", &[("p", &p.display().to_string())]));
    }
    Ok(())
}

/// The entries of `dir` by name; none if it is not there. A link in it is an error.
fn entries(lang: &str, dir: &Path) -> Result<Vec<(String, PathBuf)>, String> {
    no_link(lang, dir)?;
    let list = match fs::read_dir(dir) {
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(Vec::new()),
        r => r.map_err(|e| read_err(lang, dir, &e))?,
    };
    let mut out = Vec::new();
    for e in list {
        let path = e.map_err(|e| read_err(lang, dir, &e))?.path();
        no_link(lang, &path)?;
        let name = path.file_name().and_then(|n| n.to_str()).ok_or_else(|| layout_err(lang, &path))?;
        out.push((name.to_string(), path.clone()));
    }
    out.sort();
    Ok(out)
}

/// Adds the files below `dir` to `t`, their paths starting with `rel`.
fn walk(lang: &str, dir: &Path, rel: &str, t: &mut Title) -> Result<(), String> {
    for (name, path) in entries(lang, dir)? {
        let rel = format!("{rel}/{name}");
        if path.is_dir() {
            walk(lang, &path, &rel, t)?;
            continue;
        }
        let bytes = fs::read(&path).map_err(|e| read_err(lang, &path, &e))?;
        let changed = fs::metadata(&path).and_then(|m| m.modified()).ok().and_then(|m| m.duration_since(UNIX_EPOCH).ok());
        t.newest = t.newest.max(changed.map_or(0, |d| d.as_secs()));
        t.size += bytes.len() as u64;
        t.files.insert(rel, digest(&bytes));
    }
    Ok(())
}

/// The files of `PARTS` in `dir` with their sha256.
fn files_of(lang: &str, dir: &Path) -> Result<Title, String> {
    let mut t = Title::default();
    for part in PARTS {
        walk(lang, &dir.join(part), part, &mut t)?;
    }
    Ok(t)
}

/// The name behind a file name in the older layout (`decode` in `xgamesave.rs`).
fn decode(file: &str) -> Option<String> {
    if file.contains('.') {
        return None;
    }
    let mut out = Vec::new();
    let mut bytes = file.bytes();
    while let Some(b) = bytes.next() {
        if b == b'%' {
            let hex = [bytes.next()?, bytes.next()?];
            out.push(u8::from_str_radix(std::str::from_utf8(&hex).ok()?, 16).ok()?);
        } else {
            out.push(b);
        }
    }
    String::from_utf8(out).ok()
}

/// The `v<N>` folder that counts and its names (container, display, blobs), as `current` in
/// `xgamesave.rs` finds it: the highest complete one. Ok(None): no version was ever written.
fn version(lang: &str, dir: &Path) -> Result<Option<(String, Vec<String>)>, String> {
    let number = |n: &str| n.strip_prefix('v').filter(|d| !d.starts_with('0')).and_then(|d| d.parse::<u64>().ok());
    let mut found: Vec<u64> = entries(lang, dir)?.iter().filter_map(|(n, _)| number(n)).collect();
    found.sort_unstable();
    if found.is_empty() {
        return Ok(None);
    }
    for n in found.iter().rev() {
        let at = dir.join(format!("v{n}"));
        let manifest = match fs::read(at.join("manifest")) {
            Err(e) if e.kind() == io::ErrorKind::NotFound => continue,
            r => r.map_err(|e| read_err(lang, &at, &e))?,
        };
        let Some(names) = strings(&manifest).filter(|n| n.len() >= 2) else { continue };
        let own = format!("{:016x}", fnv(&names[0]));
        let ours =
            dir.file_name().and_then(|n| n.to_str()).and_then(|n| n.rsplit_once('~')).is_some_and(|(_, h)| h.eq_ignore_ascii_case(&own));
        if ours && (0..names.len() - 2).all(|b| at.join(b.to_string()).is_file()) {
            return Ok(Some((format!("v{n}"), names)));
        }
    }
    Err(layout_err(lang, dir))
}

fn fnv(name: &str) -> u64 {
    name.bytes().fold(0xcbf2_9ce4_8422_2325, |h, b| (h ^ u64::from(b)).wrapping_mul(0x100_0000_01b3))
}

/// The strings of a manifest, each after its length (u32 LE).
fn strings(mut rest: &[u8]) -> Option<Vec<String>> {
    let mut out = Vec::new();
    while !rest.is_empty() {
        let (len, tail) = rest.split_first_chunk::<4>()?;
        let (text, tail) = tail.split_at_checked(u32::from_le_bytes(*len) as usize)?;
        out.push(String::from_utf8(text.to_vec()).ok()?);
        rest = tail;
    }
    Some(out)
}

/// The title `name` in the data folder `data`, with its contents. Err for whatever is not known:
/// larp-more-better would drop it when it opens the saves, or not see it at all.
fn read_title(lang: &str, data: &Path, name: &str) -> Result<Title, String> {
    let dir = data.join(name);
    no_link(lang, &dir)?;
    let mut t = files_of(lang, &dir)?;
    t.name = name.to_string();
    let user = format!("saves/{USER}/");
    // <config>/<container>/<file…> below the user; everything else counts as it is
    let mut boxes: BTreeMap<(String, String), Vec<String>> = BTreeMap::new();
    for (rel, sha) in &t.files {
        let parts: Vec<&str> = rel.strip_prefix(&user).map(|r| r.splitn(3, '/').collect()).unwrap_or_default();
        match parts[..] {
            [config, container, file] => boxes.entry((config.into(), container.into())).or_default().push(file.into()),
            _ => {
                t.contents.insert(format!("file:{rel}"), sha.clone());
            }
        }
    }
    for ((config, folder), files) in boxes {
        let rel = format!("{user}{config}/{folder}");
        let at = dir.join(&rel);
        if folder.ends_with(".gone") {
            continue; // deleted, only not yet removed
        }
        let (container, display, blobs) = if folder.contains('~') {
            let Some((number, names)) = version(lang, &at)? else { continue };
            t.versions = true;
            let blobs: Vec<_> = names[2..].iter().enumerate().map(|(i, n)| (n.clone(), format!("{rel}/{number}/{i}"))).collect();
            (names[0].clone(), digest(names[1].as_bytes()), blobs)
        } else {
            let unknown = || layout_err(lang, &at);
            let mut blobs = Vec::new();
            for f in files.iter().filter(|f| *f != ".display") {
                blobs.push((decode(f).filter(|_| !f.contains('/')).ok_or_else(unknown)?, format!("{rel}/{f}")));
            }
            let display = t.files.get(&format!("{rel}/.display")).cloned().unwrap_or_else(|| digest(b""));
            (decode(&folder).ok_or_else(unknown)?, display, blobs)
        };
        let id = format!("{config}/{container}");
        if !t.containers.insert(id.clone()) {
            // in both layouts: larp-more-better would delete the older one unread
            return Err(layout_err(lang, &at));
        }
        t.contents.insert(format!("container:{id}"), display);
        for (blob, file) in blobs {
            let sha = t.files.get(&file).cloned().ok_or_else(|| layout_err(lang, &at))?;
            t.contents.insert(format!("blob:{}:{id}/{blob}", id.len()), sha);
        }
    }
    if t.has("saves") && t.containers.is_empty() {
        return Err(layout_err(lang, &dir.join("saves")));
    }
    Ok(t)
}

fn is_title(name: &str) -> bool {
    name.len() == 8 && name.bytes().all(|b| b.is_ascii_hexdigit()) && name != NO_TITLE
}

/// The titles in `data` by their id in capitals.
fn titles(lang: &str, data: &Path) -> Result<BTreeMap<String, Title>, String> {
    let mut out = BTreeMap::new();
    for (name, path) in entries(lang, data)? {
        if is_title(&name) && path.is_dir() {
            let t = read_title(lang, data, &name)?;
            if out.insert(name.to_ascii_uppercase(), t).is_some() {
                return Err(layout_err(lang, &path));
            }
        }
    }
    Ok(out)
}

// ---------------------------------------------------------------- deciding

#[derive(Debug, PartialEq)]
enum Next {
    /// Neither has a save.
    Nothing,
    Same,
    From(Side),
    Ask,
}

/// Which side is copied. Never by the dates of the files: they say nothing about which state the
/// user wants once both have changed.
fn decide(larp: &Title, lmb: &Title, last: Option<&Synced>) -> Next {
    let (a, b) = (larp.print(), lmb.print());
    match (larp.has("saves"), lmb.has("saves")) {
        (false, false) => return Next::Nothing,
        (true, false) => return Next::From(Side::Larp),
        (false, true) => return Next::From(Side::Lmb),
        _ if a == b => return Next::Same,
        _ => {}
    }
    let Some(last) = last else { return Next::Ask };
    let (side, changed) = match (a == last.print, b == last.print) {
        (false, true) => (Side::Larp, larp),
        (true, false) => (Side::Lmb, lmb),
        _ => return Next::Ask,
    };
    // a save that is gone may have been deleted on purpose, or lost
    if last.containers.is_subset(&changed.containers) {
        Next::From(side)
    } else {
        Next::Ask
    }
}

/// What the question shows about a side.
#[derive(Debug, Default, Serialize)]
pub struct Info {
    files: usize,
    size: u64,
    /// The newest file (Unix time).
    newest: u64,
}

impl Info {
    fn add(&mut self, t: &Title) {
        self.files += t.files.len();
        self.size += t.size;
        self.newest = self.newest.max(t.newest);
    }
}

/// The user's answer; `seen` is the `Outcome::seen` of the question, and another state asks again.
#[derive(Debug, Clone, Deserialize)]
pub struct Choice {
    pub keep: Side,
    pub seen: String,
}

#[derive(Debug, Default, Serialize)]
pub struct Outcome {
    /// "nothing", "same", "copied", "ask", or "later": larp cannot take what larp-more-better has,
    /// which does not matter for the start of the latter.
    pub status: &'static str,
    /// Which side was copied.
    pub from: Option<Side>,
    /// The backups of what was replaced.
    pub backups: Vec<String>,
    /// For "ask": both sides.
    pub larp: Info,
    pub lmb: Info,
    pub seen: String,
}

/// Brings both sides to the same saves. `starting`: the engine that is started next. The caller
/// holds the locks of both folders and has checked that nothing runs.
pub fn sync(lang: &str, dirs: &Dirs, file: &Path, choice: Option<&Choice>, starting: Option<Side>, now: u64) -> Result<Outcome, String> {
    if let Some(m) = lmb::moved_data(&dirs.lmb).filter(|m| !m.is_dir()) {
        return Err(trf(lang, "err.lmb_data_dir", &[("p", &m.display().to_string())]));
    }
    let data = (dirs.data(Side::Larp), dirs.data(Side::Lmb));
    if crate::uninstall::within(&data.0, &data.1)
        || crate::uninstall::within(&data.1, &data.0)
        || crate::uninstall::same_path(&data.0, &data.1)
    {
        return Err(tr(lang, "err.share_same").into());
    }
    recover_all(lang, dirs, now)?;
    let mut larp = titles(lang, &data.0)?;
    let mut lmb = titles(lang, &data.1)?;
    for t in lmb.values() {
        if data.1.join(&t.name).join(THEIR_PENDING).exists() {
            return Err(tr(lang, "err.share_pending").into());
        }
    }
    let mut state = load(file);
    let names = (data.0.display().to_string(), data.1.display().to_string());
    if (&state.larp, &state.lmb) != (&names.0, &names.1) {
        (state.larp, state.lmb) = names;
        state.titles.clear();
        state.at = None;
    }

    let mut out = Outcome { status: "nothing", ..Default::default() };
    let ids: BTreeSet<String> = larp.keys().chain(lmb.keys()).cloned().collect();
    let mut plan = Vec::new();
    let mut seen = Sha256::new();
    for id in ids {
        let (a, b) = (larp.remove(&id).unwrap_or_default(), lmb.remove(&id).unwrap_or_default());
        let next = decide(&a, &b, state.titles.get(&id));
        if next == Next::Ask {
            out.larp.add(&a);
            out.lmb.add(&b);
            seen.update(format!("{id} {} {};", a.print(), b.print()));
        }
        plan.push((id, a, b, next));
    }
    // all questions before the first change
    if plan.iter().any(|p| p.3 == Next::Ask) {
        out.seen = hex(&seen.finalize());
        let Some(c) = choice.filter(|c| c.seen == out.seen) else {
            out.status = "ask";
            return Ok(out);
        };
        for p in plan.iter_mut().filter(|p| p.3 == Next::Ask) {
            p.3 = Next::From(c.keep);
        }
    }
    let mut saved: Vec<(Side, PathBuf)> = Vec::new();
    for (id, a, b, next) in plan {
        let from = match next {
            Next::Nothing | Next::Ask => continue,
            Next::Same => {
                if out.status == "nothing" {
                    out.status = "same";
                }
                state.titles.insert(id, Synced { print: a.print(), containers: a.containers });
                continue;
            }
            Next::From(side) => side,
        };
        let (source, target, source_data, target_data, to) = match from {
            Side::Larp => (&a, &b, &data.0, &data.1, Side::Lmb),
            Side::Lmb => (&b, &a, &data.1, &data.0, Side::Larp),
        };
        if PARTS.iter().any(|p| !source.has(p)) {
            return Err(trf(lang, "err.share_half", &[("name", from.name())]));
        }
        if to == Side::Larp && source.versions && !target.versions {
            if starting == Some(Side::Lmb) {
                out.status = if out.status == "copied" { "copied" } else { "later" };
                continue;
            }
            return Err(tr(lang, "err.share_old_larp").into());
        }
        if !target.files.is_empty() {
            // one backup has all titles of its side
            let at = match saved.iter().find(|(side, _)| *side == to) {
                Some((_, at)) => at.clone(),
                None => {
                    let at = back_up(lang, dirs, to, now)?;
                    out.backups.push(at.display().to_string());
                    saved.push((to, at.clone()));
                    at
                }
            };
            check_backup(lang, dirs, to, target, &at)?;
        }
        replace(lang, &source_data.join(&source.name), source, target_data, target, now)?;
        out.status = "copied";
        out.from = Some(from);
        state.titles.insert(id, Synced { print: source.print(), containers: source.containers.clone() });
        // now, as a later title may fail
        state.at = Some(now);
        store(lang, file, &state)?;
    }
    if matches!(out.status, "same" | "copied") {
        state.at = Some(now);
        store(lang, file, &state)?;
    }
    Ok(out)
}

// ---------------------------------------------------------------- the backup

/// Backs up the saves of `side` where its own backups are.
fn back_up(lang: &str, dirs: &Dirs, side: Side, now: u64) -> Result<PathBuf, String> {
    let made = match side {
        Side::Lmb => lmb::backup(lang, &dirs.lmb, now)?,
        Side::Larp => {
            let (_, stamp, created) = backup::now_stamps();
            let to = free_name(&dirs.larp.join(backup::BACKUPS_DIR), &format!("pre-share-{stamp}"));
            backup::export(lang, &dirs.larp, backup::Parts { settings: false, saves: true }, None, &created, &to)?;
            Some(to)
        }
    };
    made.ok_or_else(|| tr(lang, "err.share_backup").to_string())
}

/// `<name>.zip` in `dir`, numbered where that is taken.
pub fn free_name(dir: &Path, name: &str) -> PathBuf {
    let mut to = dir.join(format!("{name}.zip"));
    let mut n = 1;
    while to.exists() {
        n += 1;
        to = dir.join(format!("{name}-{n}.zip"));
    }
    to
}

/// Err unless the backup `at` holds every file of `t` as it is.
fn check_backup(lang: &str, dirs: &Dirs, side: Side, t: &Title, at: &Path) -> Result<(), String> {
    let whole = match side {
        Side::Lmb => {
            let base = if lmb::moved_data(&dirs.lmb).is_some() { lmb::MOVED_DATA } else { "data" };
            files_of(lang, &at.join(base).join(&t.name))?.files == t.files
        }
        Side::Larp => {
            let prefix = format!("saves/data/{}/", t.name);
            let all = backup::read_backup(lang, at)?.files;
            let held: BTreeMap<_, _> =
                all.into_iter().filter_map(|f| Some((f.path.strip_prefix(&prefix)?.to_string(), f.sha256))).collect();
            held == t.files
        }
    };
    if whole {
        Ok(())
    } else {
        Err(tr(lang, "err.share_backup").into())
    }
}

// ---------------------------------------------------------------- the copy

/// What a move in progress is about.
#[derive(Serialize, Deserialize)]
struct Plan {
    title: String,
    /// The files of `new`.
    files: BTreeMap<String, String>,
}

fn copy_dir(from: &Path, to: &Path) -> io::Result<()> {
    fs::create_dir_all(to)?;
    for e in fs::read_dir(from)? {
        let e = e?;
        let (path, to) = (e.path(), to.join(e.file_name()));
        if is_link(&path) {
            return Err(io::Error::other("link"));
        }
        if path.is_dir() {
            copy_dir(&path, &to)?;
        } else {
            durable::copy_synced(&path, &to)?;
            // only for the question about both sides
            if let Ok(changed) = fs::metadata(&path).and_then(|m| m.modified()) {
                let _ = fs::OpenOptions::new().write(true).open(&to).and_then(|f| f.set_modified(changed));
            }
        }
    }
    Ok(())
}

/// Puts `PARTS` of the title folder `from` in the place of those of `target` in `data`; on an
/// error the old ones are back.
fn replace(lang: &str, from: &Path, source: &Title, data: &Path, target: &Title, now: u64) -> Result<(), String> {
    let work = data.join(WORK);
    let title = if target.name.is_empty() { source.name.clone() } else { target.name.clone() };
    let dir = data.join(&title);
    let fail = |e: io::Error| write_err(lang, &dir, &e);
    let run = || -> Result<(), String> {
        for part in PARTS {
            copy_dir(&from.join(part), &work.join("new").join(part)).map_err(fail)?;
        }
        // the source as it was read, and the copy as the source
        if files_of(lang, &work.join("new"))?.files != source.files {
            return Err(write_err(lang, &work, &io::Error::other("copy differs")));
        }
        fs::create_dir_all(work.join("old")).map_err(fail)?;
        fs::create_dir_all(&dir).map_err(fail)?;
        let plan = serde_json::to_vec(&Plan { title: title.clone(), files: source.files.clone() }).map_err(|e| fail(e.into()))?;
        durable::write_atomic(&work.join(PLAN), &plan).map_err(fail)?;
        for part in PARTS {
            if dir.join(part).exists() {
                fs::rename(dir.join(part), work.join("old").join(part)).map_err(fail)?;
            }
            fs::rename(work.join("new").join(part), dir.join(part)).map_err(fail)?;
        }
        Ok(())
    };
    let done = run();
    // the same steps end a move that worked and undo one that did not
    let tidied = recover(lang, data, now);
    done?;
    tidied
}

/// Whether `recover` has something to do in one of the data folders.
pub fn interrupted(dirs: &Dirs) -> bool {
    [Side::Larp, Side::Lmb].iter().any(|s| dirs.data(*s).join(WORK).exists())
}

pub fn recover_all(lang: &str, dirs: &Dirs, now: u64) -> Result<(), String> {
    recover(lang, &dirs.data(Side::Larp), now)?;
    recover(lang, &dirs.data(Side::Lmb), now)
}

/// Ends what a `replace` left in `data`: with both parts moved in it is done, else the old ones go
/// back. Nothing but the launcher's own copy is ever deleted here: what appeared in their place
/// meanwhile is kept in a folder beside.
fn recover(lang: &str, data: &Path, now: u64) -> Result<(), String> {
    let work = data.join(WORK);
    let _ = fs::remove_dir_all(data.join(TRASH));
    if !work.exists() && !is_link(&work) {
        return Ok(());
    }
    let stuck = |e: String| trf(lang, "err.share_interrupted", &[("p", &work.display().to_string()), ("e", &e)]);
    no_link(lang, &work).map_err(stuck)?;
    let (new, old, extra) = (work.join("new"), work.join("old"), work.join("extra"));
    let plan = fs::read(work.join(PLAN)).ok().and_then(|b| serde_json::from_slice::<Plan>(&b).ok()).filter(|p| is_title(&p.title));
    let Some(plan) = plan else {
        // the plan is written before the first move, so this is an unfinished copy
        if PARTS.iter().any(|p| old.join(p).exists()) {
            return Err(stuck("plan.json".into()));
        }
        return trash(data).map_err(|e| stuck(e.to_string()));
    };
    if PARTS.iter().all(|p| !new.join(p).exists()) {
        return trash(data).map_err(|e| stuck(e.to_string()));
    }
    let dir = data.join(&plan.title);
    let undo = || -> io::Result<()> {
        for part in PARTS {
            let (here, new, old) = (dir.join(part), new.join(part), old.join(part));
            if here.exists() && !new.exists() {
                fs::rename(&here, &new)?;
            } else if here.exists() && old.exists() {
                fs::create_dir_all(&extra)?;
                fs::rename(&here, extra.join(part))?;
            }
            if old.exists() {
                fs::rename(&old, &here)?;
            }
        }
        Ok(())
    };
    undo().map_err(|e| stuck(e.to_string()))?;
    if extra.exists() || !files_of(lang, &new).is_ok_and(|t| t.files == plan.files) {
        let kept = data.join(format!("launcher-share-kept-{now}"));
        fs::rename(&work, &kept).map_err(|e| stuck(e.to_string()))?;
        // only now: without the plan the next try would take the folder for an unfinished copy
        let _ = fs::remove_file(kept.join(PLAN));
        return Ok(());
    }
    trash(data).map_err(|e| stuck(e.to_string()))
}

/// Removes the work folder; renamed first, so that a removal cut short cannot be taken for a move.
fn trash(data: &Path) -> io::Result<()> {
    fs::rename(data.join(WORK), data.join(TRASH))?;
    let _ = fs::remove_dir_all(data.join(TRASH));
    Ok(())
}

#[cfg(test)]
#[path = "share_tests.rs"]
mod tests;
