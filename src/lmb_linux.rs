//! larp-more-better on Linux: prepares its Windows release from the user's own game files, in the
//! order its own setup uses. The converter, `scarlett-gut` and the texture baker are built on this
//! PC (`lmb_tools`). A port of `tools/lmb-linux/setup`; the files in `STATE` are the same, so either
//! undoes a run of the other that was interrupted. The shader bake is left out: it is optional, and
//! the game then prepares shaders while it runs.
//!
//! The game folder is only read. Converted files are made in `STATE`, checked, and only then moved
//! in; what they replace goes to `BACKUPS`.

use crate::common::is_link;
use crate::i18n::{tr, trf};
use crate::mods::{sha256_file, sha256_hex, write_err};
use crate::procs::raw_line;
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::ffi::OsString;
use std::fs;
use std::io::{self, Read};
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicBool, Ordering};

/// The folder with the staged files and the plan of a run.
const STATE: &str = ".larp-lmb-setup";
const BACKUPS: &str = "larp-lmb-setup-backup";
/// What the last complete setup was made for (`Done`).
const DONE: &str = ".larp-lmb-setup-done.json";
const PACKS: &str = "packs";
const MANIFEST: &str = "larp-manifest.json";
const MANIFEST_SUM: &str = "larp-manifest.sha256";
pub const GAME_DIR_FILE: &str = "larp-game-dir.txt";
/// Their own setup's record. It describes the files it installed, so it steps aside with them.
const LAUNCHER_RECORD: &str = "moonshot-setup.json";

/// Every file the conversion makes. Anything else in its output is refused, so saves, packs, mods
/// and settings can never be a target. The manifest goes last.
const OUTPUTS: [&str; 9] = [
    "larp_hal.dll",
    "larp_runtime.dll",
    "static_byte_patches.json",
    "launch-larp.ps1",
    "Launch-Larp.cmd",
    GAME_DIR_FILE,
    "larp.exe",
    MANIFEST_SUM,
    MANIFEST,
];
/// What the converter reads from the release's `tools` folder.
const RELEASE_TOOLS: [&str; 9] = [
    "larp_hal.dll",
    "larp_runtime.dll",
    "sga_157_detours.json",
    "cut10c_fixed.json",
    "cut10_runtime_entry_detours.json",
    "m6_1_ring_rmw_detours.json",
    "m6_1b_escaped_rmw_detours.json",
    "m6_2_readbacks_detours.json",
    "cut10c_calls.json",
];
/// The executable names their converter accepts, best first.
const TITLE_NAMES: [&str; 2] = [crate::paths::GAME_EXE, "scarlett.exe"];

/// How a setup reports and stops.
pub struct Run<'a> {
    pub lang: &'a str,
    pub cancel: &'a AtomicBool,
    pub on_line: &'a dyn Fn(&str),
    /// Told false before the installed files change, true once they are in place.
    pub cancellable: &'a dyn Fn(bool),
    /// `/proc`; the tests have their own.
    pub proc: &'a Path,
}

impl Run<'_> {
    pub fn say(&self, key: &str, args: &[(&str, &str)]) {
        (self.on_line)(&trf(self.lang, key, args));
    }
}

fn read_err(lang: &str, p: &Path, e: &dyn std::fmt::Display) -> String {
    trf(lang, "err.read_file", &[("file", &p.display().to_string()), ("e", &e.to_string())])
}

/// Whether something is at `p`, also a link to nowhere.
fn exists(p: &Path) -> bool {
    fs::symlink_metadata(p).is_ok()
}

fn read_text(lang: &str, p: &Path) -> Result<String, String> {
    fs::read_to_string(p).map_err(|e| read_err(lang, p, &e))
}

/// A Linux path as Wine shows it: its default prefix maps drive Z: to the root folder. None: it
/// has a name that Windows cannot hold.
pub fn windows_path(path: &Path) -> Option<String> {
    let text = path.to_str().filter(|t| t.starts_with('/'))?;
    let odd = |c: char| c < ' ' || "\\:*?\"<>|".contains(c);
    if text.contains(odd) || text.split('/').any(|part| part.ends_with(['.', ' '])) {
        return None;
    }
    Some(format!("Z:{}", text.replace('/', "\\")))
}

// ---------------------------------------------------------------- running programs

const BUSY: [&str; 13] = [
    "larp.exe",
    "larp-launcher.exe",
    "game_scarlett_master.exe",
    "scarlett.exe",
    "larp-convert",
    "larp-convert.exe",
    "larp-baker",
    "larp-baker.exe",
    "scarlett-gut",
    "scarlett-gut.exe",
    "larp-shader-baker",
    "larp-shader-baker.exe",
    "larp-lmb-setup",
];
/// The kernel cuts a process name to this many bytes in `/proc/<pid>/comm`.
const COMM_BYTES: usize = 15;

/// Whether a process is one that must not run while files change, by its first argument (Wine
/// shows a Windows path there) and its `comm` name. Any program from the folder `root` is.
fn is_busy(argv0: &str, comm: &str, root: &Path) -> bool {
    let path = argv0.replace('\\', "/").to_ascii_lowercase();
    let file = path.rsplit('/').next().unwrap_or("");
    let comm = comm.trim().to_ascii_lowercase();
    if BUSY.iter().any(|name| file == *name || comm == name[..name.len().min(COMM_BYTES)]) {
        return true;
    }
    let root = format!("{}/", root.to_string_lossy().trim_end_matches('/').to_ascii_lowercase());
    path.strip_prefix("z:").unwrap_or(&path).starts_with(&root)
}

/// Whether the game, their launcher, a setup tool or any program from `root` runs; true when
/// `proc` cannot be read.
pub fn running_in(proc: &Path, root: &Path) -> bool {
    let Ok(entries) = fs::read_dir(proc) else { return true };
    let own = std::process::id();
    let real = fs::canonicalize(root).unwrap_or_else(|_| root.to_path_buf());
    // a process that is gone has empty texts
    let first = |p: PathBuf| {
        let bytes = fs::read(p).unwrap_or_default();
        String::from_utf8_lossy(bytes.split(|b| *b == 0).next().unwrap_or_default()).into_owned()
    };
    entries.flatten().any(|e| {
        if e.file_name().to_string_lossy().parse::<u32>().map_or(true, |pid| pid == own) {
            return false;
        }
        let (argv0, comm) = (first(e.path().join("cmdline")), first(e.path().join("comm")));
        is_busy(&argv0, &comm, &real) || is_busy(&argv0, &comm, root)
    })
}

fn ensure_idle(run: &Run, root: &Path) -> Result<(), String> {
    if running_in(run.proc, root) {
        return Err(tr(run.lang, "err.lmb_busy").into());
    }
    Ok(())
}

// ---------------------------------------------------------------- the game folder

/// One texture archive; `name` is its path below the game folder.
struct Archive {
    name: String,
    bytes: u64,
    modified_ns: i64,
}

/// The title's files in the user's game folder.
pub struct Source {
    pub dir: PathBuf,
    exe: PathBuf,
    textures: Vec<Archive>,
}

/// The file called `name` in `dir`, in any letter case.
fn file_named(dir: &Path, name: &str) -> Option<PathBuf> {
    let exact = dir.join(name);
    if exact.is_file() {
        return Some(exact);
    }
    let same = |e: &fs::DirEntry| e.file_name().to_string_lossy().eq_ignore_ascii_case(name);
    fs::read_dir(dir).ok()?.flatten().filter(same).map(|e| e.path()).find(|p| p.is_file())
}

struct Top {
    exe: Option<PathBuf>,
    shaders: Option<PathBuf>,
    missing: Vec<String>,
}

fn look_at(dir: &Path) -> Top {
    let exe = TITLE_NAMES.iter().find_map(|n| file_named(dir, n));
    let shaders = file_named(dir, "shaders.rpf");
    let mut missing = Vec::new();
    if exe.is_none() {
        missing.push(TITLE_NAMES.join(" / "));
    }
    if file_named(dir, "MicrosoftGame.config").is_none() {
        missing.push("MicrosoftGame.config".into());
    }
    if shaders.is_none() {
        missing.push("shaders.rpf".into());
    }
    Top { exe, shaders, missing }
}

/// The folder that really holds the title: `dir`, or its only complete subfolder, or `Content`.
fn title_dir(dir: &Path) -> PathBuf {
    let whole = |d: &Path| look_at(d).missing.is_empty();
    if whole(dir) {
        return dir.to_path_buf();
    }
    let subs = fs::read_dir(dir).into_iter().flatten().flatten().filter(|e| e.file_type().is_ok_and(|t| t.is_dir()));
    let mut found: Vec<PathBuf> = subs.map(|e| e.path()).filter(|p| whole(p)).collect();
    if found.len() == 1 {
        return found.remove(0);
    }
    let content = |p: &PathBuf| p.file_name().is_some_and(|n| n.eq_ignore_ascii_case("content"));
    found.into_iter().find(content).unwrap_or_else(|| dir.to_path_buf())
}

/// The files below `dir`, relative to it. A link to a folder is not followed, as in the baker.
fn files_below(lang: &str, dir: &Path) -> Result<Vec<PathBuf>, String> {
    let (mut out, mut stack) = (Vec::new(), vec![PathBuf::new()]);
    while let Some(rel) = stack.pop() {
        let here = dir.join(&rel);
        let fail = |e: io::Error| read_err(lang, &here, &e);
        for e in fs::read_dir(&here).map_err(fail)? {
            let e = e.map_err(fail)?;
            let rel = rel.join(e.file_name());
            if e.file_type().map_err(fail)?.is_dir() {
                stack.push(rel);
            } else {
                out.push(rel);
            }
        }
    }
    Ok(out)
}

/// Checks the game folder as their own setup does and lists its texture archives.
pub fn find_source(lang: &str, game: &Path) -> Result<Source, String> {
    let shown = game.display().to_string();
    if !game.is_absolute() || !game.is_dir() {
        return Err(trf(lang, "err.dir_not_found", &[("p", &shown)]));
    }
    let dir = title_dir(&fs::canonicalize(game).map_err(|e| read_err(lang, game, &e))?);
    let Top { exe, shaders, mut missing } = look_at(&dir);
    let mut content = false;
    let mut textures: Vec<Archive> = Vec::new();
    let mut seen = HashSet::new();
    for rel in files_below(lang, &dir)? {
        let path = dir.join(&rel);
        let is = |ext: &str| rel.extension().is_some_and(|e| e.eq_ignore_ascii_case(ext));
        content |= is("rpf") && Some(&path) != shaders.as_ref();
        if !is("ttpf") {
            continue;
        }
        let meta = fs::metadata(&path).map_err(|e| read_err(lang, &path, &e))?;
        let name = rel.to_str().ok_or_else(|| read_err(lang, &path, &"not UTF-8"))?.to_string();
        if !seen.insert(name.to_ascii_lowercase()) {
            return Err(trf(lang, "err.lmb_game_twice", &[("name", &name)]));
        }
        textures.push(Archive { name, bytes: meta.len(), modified_ns: meta.mtime() * 1_000_000_000 + meta.mtime_nsec() });
    }
    if !content {
        missing.push("*.rpf".into());
    }
    if textures.is_empty() {
        missing.push("*.ttpf".into());
    }
    let shown = dir.display().to_string();
    let Some(exe) = exe.filter(|_| missing.is_empty()) else {
        return Err(trf(lang, "err.lmb_game_dir", &[("p", &shown), ("files", &missing.join(", "))]));
    };
    if windows_path(&dir).is_none() {
        return Err(trf(lang, "err.lmb_path", &[("p", &shown)]));
    }
    textures.sort_by(|a, b| a.name.cmp(&b.name));
    Ok(Source { dir, exe, textures })
}

// ---------------------------------------------------------------- checks

/// The checked folders of a setup, as real paths.
pub struct Plan {
    root: PathBuf,
    source: Source,
}

/// Where a write to `path` really ends: its nearest folder that is there, without links.
fn lands_in(lang: &str, path: &Path) -> Result<PathBuf, String> {
    let there = path.ancestors().find(|a| exists(a)).unwrap_or(path);
    fs::canonicalize(there).map_err(|e| read_err(lang, there, &e))
}

/// Checks the release in `lmb` and the user's `game` folder. Writes nothing.
pub fn check(lang: &str, lmb: &Path, game: &Path) -> Result<Plan, String> {
    let root = fs::canonicalize(lmb).map_err(|e| read_err(lang, lmb, &e))?;
    let shown = root.display().to_string();
    let needed = RELEASE_TOOLS.iter().map(|n| format!("tools/{n}")).chain([crate::lmb_dir::EXE.to_string()]);
    let missing: Vec<String> = needed.filter(|n| !root.join(n).is_file()).collect();
    if !missing.is_empty() {
        return Err(trf(lang, "err.lmb_incomplete", &[("files", &missing.join(", "))]));
    }
    let source = find_source(lang, game)?;
    let games = [fs::canonicalize(game).map_err(|e| read_err(lang, game, &e))?, source.dir.clone()];
    let in_game = |p: &Path| games.iter().any(|g| p.starts_with(g));
    if in_game(&root) {
        return Err(trf(lang, "err.lmb_overlap", &[("p", &shown), ("q", &games[0].display().to_string())]));
    }
    // the converter refuses such a place, but only after a while
    if let Some(repo) = root.ancestors().find(|a| exists(&a.join(".git"))) {
        return Err(trf(lang, "err.lmb_in_git", &[("p", &shown), ("q", &repo.display().to_string())]));
    }
    for name in [STATE, BACKUPS] {
        if is_link(&root.join(name)) {
            return Err(write_err(lang, &root.join(name), &"link"));
        }
    }
    let packs = root.join(PACKS);
    let folders: HashSet<PathBuf> =
        source.textures.iter().filter_map(|a| packs.join(&a.name).parent().map(Path::to_path_buf)).chain([packs.clone()]).collect();
    for folder in folders {
        if in_game(&lands_in(lang, &folder)?) {
            return Err(trf(lang, "err.lmb_link_game", &[("p", &folder.display().to_string())]));
        }
    }
    // their own setup stopped halfway: only that can put its files back
    let record = root.join(LAUNCHER_RECORD);
    if record.is_file() && read_text(lang, &record)?.contains("\"pending\": {") {
        return Err(tr(lang, "err.lmb_setup_pending").into());
    }
    Ok(Plan { root, source })
}

// ---------------------------------------------------------------- moving files in, and back

/// The converter records the Linux game path. Writes it as Windows programs see it, and renews the
/// two hashes that cover it.
fn use_windows_game_path(lang: &str, new: &Path, game: &Path) -> Result<(), String> {
    let odd = |e: &str| trf(lang, "err.lmb_converter", &[("e", e)]);
    let manifest = read_text(lang, &new.join(MANIFEST))?;
    if read_text(lang, &new.join(MANIFEST_SUM))?.trim() != sha256_hex(manifest.as_bytes()) {
        return Err(odd(MANIFEST_SUM));
    }
    let file = new.join(GAME_DIR_FILE);
    let entry = |sum: &str| format!("\"{GAME_DIR_FILE}\": \"{sum}\"");
    let old = entry(&sha256_file(&file).map_err(|e| read_err(lang, &file, &e))?);
    if manifest.matches(&old).count() != 1 {
        return Err(odd(MANIFEST));
    }
    let shown = game.display().to_string();
    let line = format!("{}\n", windows_path(game).ok_or_else(|| trf(lang, "err.lmb_path", &[("p", &shown)]))?);
    let sealed = manifest.replace(&old, &entry(&sha256_hex(line.as_bytes())));
    let sum = format!("{}\n", sha256_hex(sealed.as_bytes()));
    for (name, text) in [(GAME_DIR_FILE, line), (MANIFEST, sealed), (MANIFEST_SUM, sum)] {
        fs::write(new.join(name), text).map_err(|e| write_err(lang, &new.join(name), &e))?;
    }
    Ok(())
}

/// The staged files that differ from the installed ones. Err on a missing or unknown file.
fn changed_outputs(lang: &str, root: &Path, new: &Path) -> Result<Vec<&'static str>, String> {
    let odd = |e: &str| trf(lang, "err.lmb_converter", &[("e", e)]);
    for e in fs::read_dir(new).map_err(|e| read_err(lang, new, &e))? {
        let e = e.map_err(|e| read_err(lang, new, &e))?;
        let name = e.file_name().to_string_lossy().into_owned();
        if !e.file_type().is_ok_and(|t| t.is_file()) || !OUTPUTS.contains(&name.as_str()) {
            return Err(odd(&name));
        }
    }
    let mut changed = Vec::new();
    for name in OUTPUTS {
        let (staged, target) = (new.join(name), root.join(name));
        if !staged.is_file() {
            return Err(odd(name));
        }
        // the converter's check refuses links, so a link goes to the backup
        let same = if is_link(&target) || !exists(&target) {
            false
        } else if !target.is_file() {
            return Err(write_err(lang, &target, &"not a file"));
        } else {
            let sum = |p: &Path| sha256_file(p).map_err(|e| read_err(lang, p, &e));
            sum(&target)? == sum(&staged)?
        };
        if !same {
            changed.push(name);
        }
    }
    Ok(changed)
}

/// `path`, or `path-2`, `path-3` ... when that is taken.
pub(crate) fn free_name(path: &Path) -> PathBuf {
    let named = |n: u32| {
        let mut s = path.as_os_str().to_os_string();
        s.push(format!("-{n}"));
        PathBuf::from(s)
    };
    std::iter::once(path.to_path_buf()).chain((2..).map(named)).find(|p| !exists(p)).expect("endless")
}

/// The time for names of backups, such as `20250131-120000`.
pub(crate) fn stamp() -> String {
    let [y, mo, d, h, mi, s] = crate::common::local_time();
    format!("{y:04}{mo:02}{d:02}-{h:02}{mi:02}{s:02}")
}

fn plan_file(root: &Path) -> PathBuf {
    root.join(STATE).join("plan")
}

/// Whether a run stopped while files were moved.
pub fn is_interrupted(root: &Path) -> bool {
    exists(&plan_file(root))
}

/// Backs up what `names` replace, then moves the staged files in. Answers the backup folder, None
/// when nothing was replaced. After an error, call `undo`.
///
/// The plan is there before the first file moves: the backup folder below `root`, then one line
/// for each file: `old NAME` when something stood there (it goes to the backup), `new NAME` when
/// nothing did. It is removed only when the result is verified or everything is back.
fn publish(lang: &str, root: &Path, names: &[&str]) -> Result<Option<PathBuf>, String> {
    let backup = free_name(&root.join(BACKUPS).join(stamp()));
    let mut plan = format!("{BACKUPS}/{}\n", backup.file_name().unwrap_or_default().to_string_lossy());
    let record = Some(LAUNCHER_RECORD).filter(|r| exists(&root.join(r)));
    let old: Vec<&str> = names.iter().copied().filter(|n| exists(&root.join(n))).chain(record).collect();
    for name in names.iter().copied().chain(record) {
        plan.push_str(&format!("{} {name}\n", if old.contains(&name) { "old" } else { "new" }));
    }
    let file = plan_file(root);
    crate::durable::write_atomic(&file, plan.as_bytes()).map_err(|e| write_err(lang, &file, &e))?;
    if !old.is_empty() {
        fs::create_dir_all(&backup).map_err(|e| write_err(lang, &backup, &e))?;
    }
    for name in &old {
        fs::rename(root.join(name), backup.join(name)).map_err(|e| write_err(lang, &root.join(name), &e))?;
    }
    for name in names {
        fs::rename(root.join(STATE).join("new").join(name), root.join(name)).map_err(|e| write_err(lang, &root.join(name), &e))?;
    }
    Ok((!old.is_empty()).then_some(backup))
}

/// Puts the files back as they were before `publish`. Safe to repeat after an interruption, also
/// when the folder was moved in between. Without a plan nothing was moved.
fn undo(lang: &str, root: &Path) -> Result<(), String> {
    if !is_interrupted(root) {
        return Ok(());
    }
    let file = plan_file(root);
    let text = read_text(lang, &file)?;
    let odd = || read_err(lang, &file, &"unknown content");
    let mut lines = text.trim().lines();
    let backup = lines.next().and_then(|l| l.strip_prefix(BACKUPS)?.strip_prefix('/')).filter(|n| !n.contains('/') && !n.starts_with('.'));
    let backup = root.join(BACKUPS).join(backup.ok_or_else(odd)?);
    // all lines are read before the first file moves
    let entries: Option<Vec<(bool, &str)>> = lines
        .map(|l| {
            let (kind, name) = l.split_once(' ')?;
            let known = ["old", "new"].contains(&kind) && (OUTPUTS.contains(&name) || name == LAUNCHER_RECORD);
            known.then_some((kind == "old", name))
        })
        .collect();
    for (was_there, name) in entries.ok_or_else(odd)? {
        let (target, staged, kept) = (root.join(name), root.join(STATE).join("new").join(name), backup.join(name));
        let back = if was_there && exists(&kept) {
            fs::rename(&kept, &target)
        } else if !was_there && !exists(&staged) && exists(&target) {
            fs::rename(&target, &staged)
        } else {
            Ok(())
        };
        back.map_err(|e| write_err(lang, &target, &e))?;
    }
    // each goes only when it is empty
    let _ = fs::remove_dir(&backup).and_then(|()| fs::remove_dir(root.join(BACKUPS)));
    fs::remove_file(&file).map_err(|e| write_err(lang, &file, &e))
}

// ---------------------------------------------------------------- texture packs

const DEFAULT_LEVEL: u8 = 2;
const PACK_MAGIC: &[u8] = b"NVTXP001\x01\x00\x00\x00";
const PACK_HEADER: usize = 128;
/// 100 ns ticks from 1601 to 1970, as Windows counts file times.
const FILETIME_1970: i64 = 116_444_736_000_000_000;

/// `a/b.ttpf` becomes `a/b.txp`.
fn pack_name(archive: &str) -> String {
    format!("{}.txp", &archive[..archive.len() - ".ttpf".len()])
}

/// The level of the pack at `path` when it is whole and was made from `archive` as it is now. This
/// is the test the baker uses to keep a pack.
fn current_level(path: &Path, archive: &Archive) -> Option<u8> {
    let mut file = fs::File::open(path).ok()?;
    let meta = file.metadata().ok().filter(|m| m.is_file())?;
    let mut head = [0u8; PACK_HEADER];
    file.read_exact(&mut head).ok()?;
    let number = |at: usize| u64::from_le_bytes(head[at..at + 8].try_into().unwrap_or_default());
    let current = head.starts_with(PACK_MAGIC)
        && head[96..].iter().any(|b| *b != 0)
        && number(80) == meta.len()
        && number(24) == archive.bytes
        && number(32) == (archive.modified_ns.div_euclid(100) + FILETIME_1970) as u64;
    current.then_some(head[20])
}

struct PackPlan {
    level: u8,
    kept: usize,
    /// Packs that are damaged, outdated or of another level. The baker would overwrite them.
    stale: Vec<PathBuf>,
}

/// Keeps the level of the finished packs when they agree on one, as their setup does.
fn plan_packs(root: &Path, archives: &[Archive]) -> PackPlan {
    let packs: Vec<(PathBuf, Option<u8>)> = archives
        .iter()
        .map(|a| {
            let path = root.join(PACKS).join(pack_name(&a.name));
            let level = current_level(&path, a);
            (path, level)
        })
        .collect();
    let found: HashSet<u8> = packs.iter().filter_map(|p| p.1).collect();
    let level = found.iter().next().copied().filter(|_| found.len() == 1).unwrap_or(DEFAULT_LEVEL);
    let (kept, rest): (Vec<_>, Vec<_>) = packs.into_iter().partition(|p| p.1 == Some(level));
    PackPlan { level, kept: kept.len(), stale: rest.into_iter().map(|p| p.0).filter(|p| exists(p)).collect() }
}

/// Renames a pack out of the baker's way, in its own folder, and answers the new path.
fn set_aside(lang: &str, path: &Path) -> Result<String, String> {
    let mut to = path.as_os_str().to_os_string();
    to.push(format!(".old-{}", stamp()));
    let to = free_name(Path::new(&to));
    fs::rename(path, &to).map_err(|e| write_err(lang, path, &e))?;
    Ok(to.display().to_string())
}

// ---------------------------------------------------------------- the steps

/// Runs a tool with its output in the job log; the exit code (None: ended by a signal).
fn run_tool(run: &Run, plan: &Plan, tools: &Path, name: &str, args: &[OsString], cancel: &AtomicBool) -> Result<Option<i32>, String> {
    use crate::procs::RunEnd;
    let shown: Vec<_> = args.iter().map(|a| a.to_string_lossy()).collect();
    (run.on_line)(&raw_line(&format!("> {name} {}", shown.join(" "))));
    let mut cmd = Command::new(tools.join(name));
    cmd.args(args).current_dir(&plan.root);
    match crate::procs::run_streamed(cmd, &|l| (run.on_line)(&raw_line(l)), cancel) {
        Ok(()) => Ok(Some(0)),
        Err(RunEnd::Code(code)) => Ok(code),
        Err(RunEnd::Cancelled) => Err(tr(run.lang, "err.lmb_cancelled").into()),
        Err(RunEnd::Spawn(e)) => Err(trf(run.lang, "err.lmb_tool", &[("name", name), ("e", &e)])),
    }
}

fn must_run(run: &Run, plan: &Plan, tools: &Path, name: &str, args: &[OsString], cancel: &AtomicBool) -> Result<(), String> {
    match run_tool(run, plan, tools, name, args, cancel)? {
        Some(0) => Ok(()),
        code => Err(tool_failed(run.lang, name, code)),
    }
}

fn tool_failed(lang: &str, name: &str, code: Option<i32>) -> String {
    let e = code.map_or("signal".to_string(), |c| format!("exit code {c}"));
    trf(lang, "err.lmb_tool", &[("name", name), ("e", &e)])
}

/// The converter's arguments: the ones their setup passes, plus the Linux `scarlett-gut`, which is
/// not in the release's own tools folder.
fn convert_args(plan: &Plan, tools: &Path) -> Vec<OsString> {
    let flags = "convert --direct-boot --readonly-text --rehost-http --rehost-bink --tls-mode keep-index0 --skip-shaders --skip-textures";
    let theirs = plan.root.join("tools");
    let paths = [
        ("--game-dir", plan.source.dir.clone()),
        ("--title-exe", plan.source.exe.clone()),
        ("--runtime-dll", theirs.join("larp_runtime.dll")),
        ("--tools-dir", theirs),
        ("--out-dir", plan.root.join(STATE).join("new")),
        ("--pe-gut", tools.join("scarlett-gut")),
    ];
    flags.split(' ').map(OsString::from).chain(paths.into_iter().flat_map(|(k, v)| [k.into(), v.into_os_string()])).collect()
}

fn convert(run: &Run, plan: &Plan, tools: &Path) -> Result<(), String> {
    let (lang, root) = (run.lang, &plan.root);
    let state = root.join(STATE);
    let clear = || match fs::remove_dir_all(&state) {
        Err(e) if e.kind() != io::ErrorKind::NotFound => Err(write_err(lang, &state, &e)),
        _ => Ok(()),
    };
    run.say("msg.lmb_convert", &[]);
    clear()?;
    fs::create_dir_all(&state).map_err(|e| write_err(lang, &state, &e))?;
    must_run(run, plan, tools, "larp-convert", &convert_args(plan, tools), run.cancel)?;
    let new = state.join("new");
    use_windows_game_path(lang, &new, &plan.source.dir)?;
    let changed = changed_outputs(lang, root, &new)?;
    if run.cancel.load(Ordering::SeqCst) {
        return Err(tr(lang, "err.lmb_cancelled").into());
    }
    // the converter's own check of the installed files; from here on nothing is cancelled
    (run.cancellable)(false);
    let mut args: Vec<OsString> = vec!["verify".into(), "--out-dir".into(), root.into()];
    args.extend(["--rehost-http".into(), "--rehost-bink".into()]);
    let verify = || must_run(run, plan, tools, "larp-convert", &args, &AtomicBool::new(false));
    if changed.is_empty() {
        verify()?;
        run.say("msg.lmb_uptodate", &[]);
    } else {
        ensure_idle(run, root)?;
        match publish(lang, root, &changed).and_then(|backup| verify().map(|()| backup)) {
            Ok(backup) => {
                let plan = plan_file(root);
                fs::remove_file(&plan).map_err(|e| write_err(lang, &plan, &e))?;
                if let Some(b) = backup {
                    run.say("msg.lmb_replaced", &[("p", &b.display().to_string())]);
                }
            }
            Err(e) => {
                let kept = root.join(BACKUPS).display().to_string();
                undo(lang, root).map_err(|why| trf(lang, "err.lmb_undo", &[("e", &e), ("why", &why), ("p", &kept)]))?;
                run.say("msg.lmb_restored", &[]);
                return Err(e);
            }
        }
    }
    clear()?;
    (run.cancellable)(true);
    Ok(())
}

fn bake(run: &Run, plan: &Plan, tools: &Path) -> Result<(), String> {
    let lang = run.lang;
    let todo = plan_packs(&plan.root, &plan.source.textures);
    run.say("msg.lmb_packs", &[("n", &plan.source.textures.len().to_string()), ("kept", &todo.kept.to_string())]);
    for path in &todo.stale {
        run.say("msg.lmb_pack_renamed", &[("p", &set_aside(lang, path)?)]);
    }
    let packs = plan.root.join(PACKS);
    let args: [OsString; 7] = [
        "ttpf-bake".into(),
        "--game-dir".into(),
        plan.source.dir.clone().into(),
        "--out-dir".into(),
        packs.clone().into(),
        "--level".into(),
        todo.level.to_string().into(),
    ];
    let again = |e: String| trf(lang, "err.lmb_bake", &[("e", &e)]);
    must_run(run, plan, tools, "larp-baker", &args, run.cancel).map_err(again)?;
    for archive in &plan.source.textures {
        let path = packs.join(pack_name(&archive.name));
        if !path.is_file() {
            return Err(trf(lang, "err.build_output_missing", &[("file", &path.display().to_string())]));
        }
        let args: [OsString; 3] = ["verify-pack".into(), "--pack".into(), path.clone().into()];
        match run_tool(run, plan, tools, "larp-baker", &args, run.cancel).map_err(again)? {
            Some(0) => {}
            // 1 means a bad pack, as their setup reads it; anything else says nothing about it
            Some(1) => return Err(trf(lang, "err.lmb_pack_damaged", &[("p", &set_aside(lang, &path)?)])),
            code => return Err(tool_failed(lang, "larp-baker", code)),
        }
    }
    Ok(())
}

/// What a complete setup was made for.
#[derive(Serialize, Deserialize, PartialEq)]
struct Done {
    version: String,
    game: PathBuf,
}

/// Whether the setup ran to its end in `dir` for this release and this game folder.
pub fn set_up(dir: &Path, version: &str, game: &Path) -> bool {
    let done = fs::read(dir.join(DONE)).ok().and_then(|b| serde_json::from_slice::<Done>(&b).ok());
    done.is_some_and(|d| d.version == version && d.game == game)
        && !is_interrupted(dir)
        && ["larp.exe", MANIFEST].iter().all(|n| dir.join(n).is_file())
}

/// Converts and bakes with the tools in `tools`. The caller holds the locks of `plan`'s folder.
/// `game`: the folder the user chose, `version`: the installed release.
pub fn setup(run: &Run, plan: &Plan, tools: &Path, version: &str, game: &Path) -> Result<(), String> {
    let (lang, root) = (run.lang, &plan.root);
    ensure_idle(run, root)?;
    if is_interrupted(root) {
        undo(lang, root)?;
        run.say("msg.lmb_undone", &[]);
    }
    convert(run, plan, tools)?;
    ensure_idle(run, root)?;
    let done = root.join(DONE);
    match fs::remove_file(&done) {
        Err(e) if e.kind() != io::ErrorKind::NotFound => return Err(write_err(lang, &done, &e)),
        _ => {}
    }
    bake(run, plan, tools)?;
    let text = serde_json::to_vec(&Done { version: version.into(), game: game.into() }).map_err(|e| write_err(lang, &done, &e))?;
    crate::durable::write_atomic(&done, &text).map_err(|e| write_err(lang, &done, &e))
}

#[cfg(test)]
#[path = "lmb_linux_tests.rs"]
pub(crate) mod tests;
