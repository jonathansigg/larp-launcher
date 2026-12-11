//! Backup and restore ("Sicherung" page): larp's settings files, the
//! saves and the launcher's own preferences in one zip, and back; plus the optional automatic
//! backup into a folder of the user's choice after every run (a OneDrive, Google Drive or
//! Dropbox folder: the cloud app uploads it, the launcher needs no login).
//!
//! The zip (format 1):
//! - `manifest.json`: format, launcher version, date, the parts it holds and every file with its
//!   size and sha256 (`Manifest`).
//! - `settings/<rel>`: larp's settings files, `rel` relative to the larp folder:
//!   `controls.ini`, `launcher-options.ini`, `options.ini` (v1), `data/<title>/settings.ini` and
//!   `data/<title>/menu_style.ini` (`stores`); and `settings/launcher-prefs.json`, the launcher's
//!   own preferences (`LauncherPrefs`: language, console series and the install source of this
//!   larp folder without its build folder). Not the launcher's records of installed files,
//!   mods, hashes or larp folders: those describe this PC, not the user's choices.
//! - `saves/<rel>`: everything under `data/<title>/saves/` and `data/<title>/storage/`, where
//!   larp keeps the title's saves and its persistent storage (the folder `uninstall` keeps).
//!
//! `<title>` is a title id folder (8 hex digits, `7952987A`). Paths are relative only (never a
//! user name), and logs, crash dumps (`data/<title>/temp`), cache, mods and binaries are never
//! included. An import writes only paths of exactly these shapes, so a crafted zip cannot reach
//! `bin\` or anything else.
//!
//! An import first saves the current files of the chosen parts as
//! `<larp>\backups\pre-import-<stamp>.zip` (the same format, so it can be imported itself), then
//! stages every file (hash checked) in a folder inside the larp folder, and then moves the old
//! files aside and the new ones in. A failure moves everything back; what cannot be moved back
//! is taken from the pre-import backup.

use crate::i18n::{tr, trf};
use crate::install::{is_link, safe_rel};
use crate::paths::LauncherState;
use crate::source::Source;
use crate::stores::FOLDER_MARKERS;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};

/// The zip format this launcher writes; it reads this one and older ones.
pub const FORMAT: u32 = 1;
pub const MANIFEST_FILE: &str = "manifest.json";
/// The launcher's own preferences inside `settings/`.
pub const PREFS_FILE: &str = "launcher-prefs.json";
/// `<larp>\backups\`: the pre-import backups.
pub const BACKUPS_DIR: &str = "backups";
/// Where an import stages its files, inside the larp folder (one volume, so moves are renames).
pub const STAGING_DIR: &str = ".larp-launcher-import";
/// How many automatic backups stay in the chosen folder.
pub const AUTO_KEEP: usize = 10;

const MAX_MANIFEST: u64 = 4 * 1024 * 1024;
const MAX_FILE: u64 = 256 * 1024 * 1024;
const MAX_TOTAL: u64 = 2 * 1024 * 1024 * 1024;
const MAX_FILES: usize = 50_000;

const ROOT_SETTINGS: [&str; 3] = ["controls.ini", "launcher-options.ini", "options.ini"];
const TITLE_SETTINGS: [&str; 2] = ["settings.ini", "menu_style.ini"];
const SAVE_DIRS: [&str; 2] = ["saves", "storage"];

const SETTINGS: &str = "settings";
const SAVES: &str = "saves";

// ---------------------------------------------------------------- test hooks

#[cfg(test)]
pub(crate) mod hooks {
    use std::cell::Cell;
    thread_local! {
        /// Fail the import's commit step with this index (0-based), before it runs.
        pub static FAIL_COMMIT_AT: Cell<Option<usize>> = const { Cell::new(None) };
        /// Make every move back of a rollback fail, so the pre-import backup is used.
        pub static FAIL_MOVE_BACK: Cell<bool> = const { Cell::new(false) };
    }
}

// ---------------------------------------------------------------- types

/// Which parts a backup holds, or an export or import takes.
#[derive(Serialize, Deserialize, Debug, Clone, Copy, PartialEq, Eq, Default)]
#[serde(default)]
pub struct Parts {
    pub settings: bool,
    pub saves: bool,
}

impl Parts {
    pub fn any(self) -> bool {
        self.settings || self.saves
    }

    fn has(self, part: &str) -> bool {
        if part == SETTINGS {
            self.settings
        } else {
            self.saves
        }
    }
}

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Eq)]
pub struct FileEntry {
    /// The zip entry: `settings/<rel>` or `saves/<rel>`, `/`-separated.
    pub path: String,
    pub size: u64,
    pub sha256: String,
}

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Eq)]
pub struct Manifest {
    pub format: u32,
    /// The launcher version that wrote it.
    pub launcher: String,
    /// Local time of the export, `YYYY-MM-DDTHH:MM:SS`.
    pub created: String,
    pub parts: Parts,
    pub files: Vec<FileEntry>,
}

/// The launcher's own preferences a backup carries (`settings/launcher-prefs.json`).
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Default)]
#[serde(default)]
pub struct LauncherPrefs {
    pub lang: Option<String>,
    pub series: Option<String>,
    /// The install source of the larp folder, without `build_dir` (a path on that PC).
    pub source: Option<Source>,
}

/// The preferences of `st` for the larp folder `install`.
pub fn prefs_of(st: &LauncherState, install: &Path) -> LauncherPrefs {
    LauncherPrefs {
        lang: st.lang.clone(),
        series: Some(st.series.clone()),
        source: crate::paths::source_for(st, install).map(|mut s| {
            s.build_dir = None;
            s
        }),
    }
}

/// `p`'s source when its repos pass `source::validate_repo`; Err says why not.
fn checked_source(lang: &str, p: &LauncherPrefs) -> Result<Option<Source>, String> {
    let Some(src) = &p.source else { return Ok(None) };
    let mut s = src.clone();
    s.repo = crate::source::validate_repo(lang, &s.repo, s.mode)?;
    for e in &mut s.extras {
        e.repo = crate::source::validate_repo(lang, &e.repo, crate::source::Mode::Branch)?;
    }
    Ok(Some(s))
}

/// Takes the preferences `p` into `st` for `install`: a known language, series `x` or `s`, and
/// a source whose repos are valid (keeping this PC's build folder). Returns a warning when the
/// source was left out.
pub fn apply_prefs(lang: &str, st: &mut LauncherState, install: &Path, p: &LauncherPrefs) -> Option<String> {
    if let Some(l) = p.lang.as_deref().and_then(crate::i18n::supported) {
        st.lang = Some(l.to_string());
    }
    if let Some(s) = p.series.as_deref().filter(|s| *s == "x" || *s == "s") {
        st.series = s.to_string();
    }
    match checked_source(lang, p) {
        Ok(Some(mut src)) => {
            // Linux cannot build a branch, and its UI has no switch back
            if cfg!(target_os = "linux") {
                src.mode = crate::source::Mode::Release;
            }
            src.build_dir = crate::paths::source_for(st, install).and_then(|c| c.build_dir);
            crate::paths::set_source(st, install, src);
            None
        }
        Ok(None) => None,
        Err(e) => Some(trf(lang, "msg.backup_source_skipped", &[("e", &e)])),
    }
}

// ---------------------------------------------------------------- paths

fn eq(a: &str, b: &str) -> bool {
    a.eq_ignore_ascii_case(b)
}

/// A title id folder name: 8 hex digits.
fn is_title(name: &str) -> bool {
    name.len() == 8 && name.bytes().all(|b| b.is_ascii_hexdigit())
}

/// Whether `rel` (relative to the larp folder, `/`) is a settings file a backup may hold; the
/// preferences file counts too.
fn settings_rel_ok(rel: &str) -> bool {
    let p: Vec<&str> = rel.split('/').collect();
    match p.len() {
        1 => ROOT_SETTINGS.iter().chain([&PREFS_FILE]).any(|f| eq(f, p[0])),
        3 => eq(p[0], "data") && is_title(p[1]) && TITLE_SETTINGS.iter().any(|f| eq(f, p[2])),
        _ => false,
    }
}

/// Whether `rel` lies under `data/<title>/saves/` or `data/<title>/storage/`.
fn saves_rel_ok(rel: &str) -> bool {
    let p: Vec<&str> = rel.split('/').collect();
    p.len() >= 4 && eq(p[0], "data") && is_title(p[1]) && SAVE_DIRS.iter().any(|d| eq(d, p[2]))
}

/// A zip entry name split into its part and the path relative to the larp folder, when it is
/// one a backup may hold.
fn classify(name: &str) -> Option<(&'static str, &str)> {
    let (part, rel) = name.split_once('/')?;
    if !safe_rel(rel) {
        return None;
    }
    if part == SETTINGS && settings_rel_ok(rel) {
        Some((SETTINGS, rel))
    } else if part == SAVES && saves_rel_ok(rel) {
        Some((SAVES, rel))
    } else {
        None
    }
}

fn is_prefs(name: &str) -> bool {
    name == format!("{SETTINGS}/{PREFS_FILE}")
}

/// launcher-options.ini, which also holds the launcher's markers of this larp folder.
const LAUNCHER_OPTIONS: &str = "launcher-options.ini";

fn is_marker(section: &str, key: &str) -> bool {
    section.is_empty() && FOLDER_MARKERS.iter().any(|m| m.eq_ignore_ascii_case(key))
}

/// launcher-options.ini's text without the markers bound to its larp folder
/// (`stores::FOLDER_MARKERS`: larp started from here, stock frame rate copied).
fn strip_markers(text: &str) -> String {
    crate::ini::remove_key_lines(text, is_marker)
}

/// The markers of launcher-options.ini's text, as (section, key, value).
fn markers_of(text: &str) -> Vec<(String, String, String)> {
    crate::ini::parse(text)
        .into_iter()
        .filter(|s| is_marker(&s.section, &s.key))
        .map(|s| (s.section, s.key, s.value))
        .collect()
}

/// The bytes of the settings file `rel` as an import writes them: launcher-options.ini with
/// the backup's markers dropped and the target folder's own `markers` kept; others as they are.
fn for_target(rel: &str, bytes: Vec<u8>, markers: &[(String, String, String)]) -> Vec<u8> {
    if !eq(rel, LAUNCHER_OPTIONS) {
        return bytes;
    }
    let text = strip_markers(&String::from_utf8_lossy(&bytes));
    if markers.is_empty() {
        text.into_bytes()
    } else {
        crate::ini::set_values(&text, markers).into_bytes()
    }
}

/// `rel` (`/`) in the larp folder or staging folder `base`; `data/…` in a larp folder is in its
/// data folder, which lies elsewhere on Linux.
fn join_rel(base: &Path, rel: &str) -> PathBuf {
    let (mut p, rel) = match rel.strip_prefix("data").filter(|r| r.is_empty() || r.starts_with('/')) {
        Some(rest) => (crate::paths::data_dir(base), rest.trim_start_matches('/')),
        None => (base.to_path_buf(), rel),
    };
    for part in rel.split('/').filter(|s| !s.is_empty()) {
        p.push(part);
    }
    p
}

fn real_dir(p: &Path) -> bool {
    fs::symlink_metadata(p).is_ok_and(|m| m.is_dir() && !m.file_type().is_symlink())
}

fn real_file(p: &Path) -> bool {
    fs::symlink_metadata(p).is_ok_and(|m| m.is_file() && !m.file_type().is_symlink())
}

/// The title folders in `<install>\data\` (real folders, sorted).
fn title_dirs(install: &Path) -> Vec<String> {
    let data = crate::paths::data_dir(install);
    if !real_dir(&data) {
        return Vec::new();
    }
    let mut out: Vec<String> = fs::read_dir(&data)
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| e.file_name().to_str().map(String::from))
        .filter(|n| is_title(n) && real_dir(&data.join(n)))
        .collect();
    out.sort();
    out
}

/// The files under `dir` (relative `rel` prefix, `/`), links left out.
fn walk(dir: &Path, rel: &str, out: &mut Vec<(String, PathBuf)>) {
    let Ok(rd) = fs::read_dir(dir) else { return };
    let mut entries: Vec<_> = rd.flatten().collect();
    entries.sort_by_key(|e| e.file_name());
    for e in entries {
        let Some(name) = e.file_name().to_str().map(String::from) else { continue };
        let p = e.path();
        let r = format!("{rel}/{name}");
        if real_dir(&p) {
            walk(&p, &r, out);
        } else if real_file(&p) {
            out.push((r, p));
        }
    }
}

/// The files of `parts` in `install` as (zip entry, file), and the files left out because
/// their name is no portable path (`safe_rel`).
pub fn collect(install: &Path, parts: Parts) -> (Vec<(String, PathBuf)>, Vec<String>) {
    let mut found: Vec<(&str, String, PathBuf)> = Vec::new();
    let titles = title_dirs(install);
    if parts.settings {
        for f in ROOT_SETTINGS {
            let p = install.join(f);
            if real_file(&p) {
                found.push((SETTINGS, f.to_string(), p));
            }
        }
        for t in &titles {
            for f in TITLE_SETTINGS {
                let p = crate::paths::data_dir(install).join(t).join(f);
                if real_file(&p) {
                    found.push((SETTINGS, format!("data/{t}/{f}"), p));
                }
            }
        }
    }
    if parts.saves {
        for t in &titles {
            for d in SAVE_DIRS {
                let p = crate::paths::data_dir(install).join(t).join(d);
                if real_dir(&p) {
                    let mut files = Vec::new();
                    walk(&p, &format!("data/{t}/{d}"), &mut files);
                    found.extend(files.into_iter().map(|(r, p)| (SAVES, r, p)));
                }
            }
        }
    }
    let mut ok = Vec::new();
    let mut skipped = Vec::new();
    for (part, rel, p) in found {
        if safe_rel(&rel) {
            ok.push((format!("{part}/{rel}"), p));
        } else {
            skipped.push(rel);
        }
    }
    (ok, skipped)
}

fn sha256_hex(bytes: &[u8]) -> String {
    Sha256::digest(bytes).iter().map(|b| format!("{b:02x}")).collect()
}

fn werr(lang: &str, p: &Path, e: &dyn std::fmt::Display) -> String {
    trf(lang, "err.write_file", &[("file", &p.display().to_string()), ("e", &e.to_string())])
}

fn rerr(lang: &str, p: &Path, e: &dyn std::fmt::Display) -> String {
    trf(lang, "err.read_file", &[("file", &p.display().to_string()), ("e", &e.to_string())])
}

// ---------------------------------------------------------------- export

#[derive(Debug, Clone)]
pub struct ExportOutcome {
    pub manifest: Manifest,
    /// Files left out: their name is no portable path.
    pub skipped: Vec<String>,
}

/// `<path><suffix>` next to `path`.
fn with_suffix(path: &Path, suffix: &str) -> PathBuf {
    let mut s = path.as_os_str().to_os_string();
    s.push(suffix);
    PathBuf::from(s)
}

/// Writes the backup of `parts` of `install` (and `prefs`, with the settings) to `dest`:
/// `<dest>.part` first, renamed over `dest` once complete. Err `err.backup_empty` when there is
/// nothing to save.
pub fn export(lang: &str, install: &Path, parts: Parts, prefs: Option<&LauncherPrefs>, created: &str, dest: &Path) -> Result<ExportOutcome, String> {
    export_inner(lang, install, parts, prefs, created, dest, false)
}

fn export_inner(
    lang: &str,
    install: &Path,
    parts: Parts,
    prefs: Option<&LauncherPrefs>,
    created: &str,
    dest: &Path,
    allow_empty: bool,
) -> Result<ExportOutcome, String> {
    if !parts.any() {
        return Err(tr(lang, "err.backup_no_parts").to_string());
    }
    let (files, skipped) = collect(install, parts);
    let prefs = prefs.filter(|_| parts.settings);
    if files.is_empty() && prefs.is_none() && !allow_empty {
        return Err(tr(lang, "err.backup_empty").to_string());
    }
    if let Some(dir) = dest.parent().filter(|d| !d.as_os_str().is_empty()) {
        fs::create_dir_all(dir).map_err(|e| werr(lang, dir, &e))?;
    }
    let tmp = with_suffix(dest, ".part");
    let written = (|| -> Result<Manifest, String> {
        let file = fs::File::create(&tmp).map_err(|e| werr(lang, &tmp, &e))?;
        let mut w = zip::ZipWriter::new(std::io::BufWriter::new(file));
        let opt = zip::write::SimpleFileOptions::default()
            .compression_method(zip::CompressionMethod::Deflated)
            .large_file(false);
        let mut entries = Vec::new();
        let mut total = 0u64;
        let mut add = |w: &mut zip::ZipWriter<_>, name: &str, bytes: &[u8]| -> Result<(), String> {
            total += bytes.len() as u64;
            if bytes.len() as u64 > MAX_FILE || total > MAX_TOTAL {
                return Err(trf(lang, "err.backup_too_big", &[("name", name)]));
            }
            w.start_file(name, opt).map_err(|e| werr(lang, &tmp, &e))?;
            w.write_all(bytes).map_err(|e| werr(lang, &tmp, &e))?;
            entries.push(FileEntry { path: name.to_string(), size: bytes.len() as u64, sha256: sha256_hex(bytes) });
            Ok(())
        };
        for (name, p) in &files {
            if fs::metadata(p).map_err(|e| rerr(lang, p, &e))?.len() > MAX_FILE {
                return Err(trf(lang, "err.backup_too_big", &[("name", name)]));
            }
            let mut bytes = fs::read(p).map_err(|e| rerr(lang, p, &e))?;
            // the markers of this larp folder do not travel
            if name == &format!("{SETTINGS}/{LAUNCHER_OPTIONS}") {
                bytes = strip_markers(&String::from_utf8_lossy(&bytes)).into_bytes();
            }
            add(&mut w, name, &bytes)?;
        }
        if let Some(pr) = prefs {
            let json = serde_json::to_vec_pretty(pr).map_err(|e| werr(lang, &tmp, &e))?;
            add(&mut w, &format!("{SETTINGS}/{PREFS_FILE}"), &json)?;
        }
        let manifest = Manifest {
            format: FORMAT,
            launcher: env!("CARGO_PKG_VERSION").to_string(),
            created: created.to_string(),
            parts,
            files: entries,
        };
        let json = serde_json::to_vec_pretty(&manifest).map_err(|e| werr(lang, &tmp, &e))?;
        w.start_file(MANIFEST_FILE, opt).map_err(|e| werr(lang, &tmp, &e))?;
        w.write_all(&json).map_err(|e| werr(lang, &tmp, &e))?;
        let buf = w.finish().map_err(|e| werr(lang, &tmp, &e))?;
        let file = buf.into_inner().map_err(|e| werr(lang, &tmp, &e.error()))?;
        file.sync_all().map_err(|e| werr(lang, &tmp, &e))?;
        Ok(manifest)
    })();
    match written {
        Ok(manifest) => {
            fs::rename(&tmp, dest).map_err(|e| {
                let _ = fs::remove_file(&tmp);
                werr(lang, dest, &e)
            })?;
            Ok(ExportOutcome { manifest, skipped })
        }
        Err(e) => {
            let _ = fs::remove_file(&tmp);
            Err(e)
        }
    }
}

// ---------------------------------------------------------------- reading a backup

type Archive = zip::ZipArchive<std::io::BufReader<fs::File>>;

fn open_zip(lang: &str, path: &Path) -> Result<Archive, String> {
    let meta = fs::metadata(path).map_err(|e| rerr(lang, path, &e))?;
    if !meta.is_file() {
        return Err(trf(lang, "err.backup_invalid", &[("e", &path.display().to_string())]));
    }
    if meta.len() > MAX_TOTAL + MAX_MANIFEST {
        return Err(trf(lang, "err.backup_too_big", &[("name", &path.display().to_string())]));
    }
    let f = fs::File::open(path).map_err(|e| rerr(lang, path, &e))?;
    zip::ZipArchive::new(std::io::BufReader::new(f)).map_err(|e| trf(lang, "err.backup_invalid", &[("e", &e.to_string())]))
}

/// The bytes of the entry `name` (at most `cap`); Err when it is larger.
fn read_entry(lang: &str, archive: &mut Archive, name: &str, cap: u64) -> Result<Vec<u8>, String> {
    let entry = archive.by_name(name).map_err(|e| trf(lang, "err.backup_invalid", &[("e", &e.to_string())]))?;
    if entry.size() > cap {
        return Err(trf(lang, "err.backup_too_big", &[("name", name)]));
    }
    let mut bytes = Vec::new();
    entry.take(cap + 1).read_to_end(&mut bytes).map_err(|e| trf(lang, "err.backup_invalid", &[("e", &e.to_string())]))?;
    if bytes.len() as u64 > cap {
        return Err(trf(lang, "err.backup_too_big", &[("name", name)]));
    }
    Ok(bytes)
}

/// The zip's entries, checked: no link, no unsafe path, at most `MAX_FILES`. Folder entries are
/// left out. (name, size)
fn checked_entries(lang: &str, archive: &mut Archive) -> Result<Vec<(String, u64)>, String> {
    if archive.len() > MAX_FILES + 1 {
        return Err(trf(lang, "err.backup_too_big", &[("name", &archive.len().to_string())]));
    }
    let mut out = Vec::new();
    for i in 0..archive.len() {
        let f = archive.by_index_raw(i).map_err(|e| trf(lang, "err.backup_invalid", &[("e", &e.to_string())]))?;
        let name = f.name().to_string();
        let link = f.is_symlink() || f.unix_mode().is_some_and(|m| m & 0o170000 == 0o120000);
        let is_dir = f.is_dir();
        let path = if is_dir { name.strip_suffix('/').unwrap_or(&name) } else { name.as_str() };
        if link || !safe_rel(path) {
            return Err(trf(lang, "err.backup_unsafe", &[("name", &name)]));
        }
        if !is_dir {
            out.push((name, f.size()));
        }
    }
    Ok(out)
}

/// The manifest of the zip, parsed; Err when missing or broken.
fn parse_manifest(lang: &str, archive: &mut Archive) -> Result<Manifest, String> {
    if archive.index_for_name(MANIFEST_FILE).is_none() {
        return Err(tr(lang, "err.backup_no_manifest").to_string());
    }
    let bytes = read_entry(lang, archive, MANIFEST_FILE, MAX_MANIFEST)?;
    let m: Manifest = serde_json::from_slice(&bytes).map_err(|e| trf(lang, "err.backup_bad_manifest", &[("e", &e.to_string())]))?;
    if m.format == 0 || m.format > FORMAT {
        return Err(trf(lang, "err.backup_format", &[("v", &m.format.to_string())]));
    }
    Ok(m)
}

/// Opens and checks the backup `path` completely: a manifest that parses, a format this launcher
/// reads, only entries a backup may hold (no traversal, no link, nothing outside the settings
/// and saves shapes, no part the manifest does not name), exactly the files the manifest lists,
/// within the size caps and with matching sha256. Returns the manifest.
pub fn read_backup(lang: &str, path: &Path) -> Result<Manifest, String> {
    let mut archive = open_zip(lang, path)?;
    let entries = checked_entries(lang, &mut archive)?;
    let m = parse_manifest(lang, &mut archive)?;
    let mut listed: BTreeMap<String, &FileEntry> = BTreeMap::new();
    let mut total = 0u64;
    for f in &m.files {
        let ok_shape = classify(&f.path).is_some_and(|(part, _)| m.parts.has(part));
        if !ok_shape {
            return Err(trf(lang, "err.backup_entry", &[("name", &f.path)]));
        }
        if f.sha256.len() != 64 || !f.sha256.bytes().all(|b| b.is_ascii_hexdigit()) {
            return Err(trf(lang, "err.backup_bad_manifest", &[("e", &f.path)]));
        }
        total += f.size;
        if f.size > MAX_FILE || total > MAX_TOTAL {
            return Err(trf(lang, "err.backup_too_big", &[("name", &f.path)]));
        }
        if listed.insert(f.path.to_lowercase(), f).is_some() {
            return Err(trf(lang, "err.backup_entry", &[("name", &f.path)]));
        }
    }
    let mut seen = BTreeSet::new();
    for (name, size) in &entries {
        if name == MANIFEST_FILE {
            continue;
        }
        let Some(f) = listed.get(&name.to_lowercase()).filter(|f| f.path == *name) else {
            return Err(trf(lang, "err.backup_entry", &[("name", name)]));
        };
        if !seen.insert(name.to_lowercase()) {
            return Err(trf(lang, "err.backup_entry", &[("name", name)]));
        }
        if *size != f.size {
            return Err(trf(lang, "err.backup_hash", &[("name", name)]));
        }
    }
    if let Some(missing) = listed.values().find(|f| !seen.contains(&f.path.to_lowercase())) {
        return Err(trf(lang, "err.backup_missing", &[("name", &missing.path)]));
    }
    for f in &m.files {
        let bytes = read_entry(lang, &mut archive, &f.path, f.size)?;
        if bytes.len() as u64 != f.size || !sha256_hex(&bytes).eq_ignore_ascii_case(&f.sha256) {
            return Err(trf(lang, "err.backup_hash", &[("name", &f.path)]));
        }
    }
    Ok(m)
}

// ---------------------------------------------------------------- preview

#[derive(Serialize, Debug, Clone, Copy, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum UnitStatus {
    /// Not here yet.
    Added,
    /// Here, with other content: replaced.
    Replaced,
    /// Here with the same content.
    Same,
}

/// One save (a folder or file right under `saves\` or `storage\`).
#[derive(Serialize, Debug, Clone, PartialEq, Eq)]
pub struct SaveUnit {
    /// `saves/<name>` or `storage/<name>`.
    pub name: String,
    pub status: UnitStatus,
    pub files: usize,
}

#[derive(Serialize, Debug, Clone, PartialEq)]
pub struct Preview {
    pub created: String,
    pub launcher: String,
    pub parts: Parts,
    /// The settings files (relative to the larp folder), without the preferences.
    pub settings_files: Vec<String>,
    pub has_prefs: bool,
    /// The install source the preferences would set, when it differs from the current one
    /// (its repo, and the branch when built from one).
    pub source_change: Option<String>,
    pub saves_files: usize,
    pub saves: Vec<SaveUnit>,
}

/// The unit of a saves file: `data/<title>/<saves|storage>/<first>`.
fn unit_of(rel: &str) -> String {
    rel.split('/').take(4).collect::<Vec<_>>().join("/")
}

/// The files of the unit `unit` in `install`: relative path (lowercased) → sha256.
fn unit_files(install: &Path, unit: &str) -> BTreeMap<String, String> {
    let p = join_rel(install, unit);
    let mut files = Vec::new();
    if real_dir(&p) {
        walk(&p, unit, &mut files);
    } else if real_file(&p) {
        files.push((unit.to_string(), p));
    }
    files
        .into_iter()
        .filter_map(|(r, p)| fs::read(&p).ok().map(|b| (r.to_lowercase(), sha256_hex(&b))))
        .collect()
}

/// What importing the backup `path` into `install` would do (`read_backup` checks it first).
/// `current`: the current preferences, for `source_change`.
pub fn preview(lang: &str, path: &Path, install: &Path, current: Option<&LauncherPrefs>) -> Result<Preview, String> {
    let m = read_backup(lang, path)?;
    let mut settings_files = Vec::new();
    let mut has_prefs = false;
    let mut units: BTreeMap<String, BTreeMap<String, String>> = BTreeMap::new();
    let mut saves_files = 0;
    for f in &m.files {
        let Some((part, rel)) = classify(&f.path) else { continue };
        if is_prefs(&f.path) {
            has_prefs = true;
        } else if part == SETTINGS {
            settings_files.push(rel.to_string());
        } else {
            saves_files += 1;
            units.entry(unit_of(rel)).or_default().insert(rel.to_lowercase(), f.sha256.to_lowercase());
        }
    }
    let saves = units
        .into_iter()
        .map(|(unit, files)| {
            let here = join_rel(install, &unit);
            let status = if !here.exists() {
                UnitStatus::Added
            } else if unit_files(install, &unit) == files {
                UnitStatus::Same
            } else {
                UnitStatus::Replaced
            };
            let name = unit.split('/').skip(2).collect::<Vec<_>>().join("/");
            SaveUnit { name, status, files: files.len() }
        })
        .collect();
    let source_change = if has_prefs {
        let mut archive = open_zip(lang, path)?;
        let bytes = read_entry(lang, &mut archive, &format!("{SETTINGS}/{PREFS_FILE}"), MAX_MANIFEST)?;
        let p: LauncherPrefs = serde_json::from_slice(&bytes).unwrap_or_default();
        let cur = current.and_then(|c| c.source.clone());
        p.source.filter(|s| cur.as_ref().is_none_or(|c| c.repo != s.repo || c.mode != s.mode || c.branch != s.branch)).map(|s| {
            if s.mode == crate::source::Mode::Branch {
                format!("{} ({})", s.repo, s.branch)
            } else {
                s.repo
            }
        })
    } else {
        None
    };
    Ok(Preview {
        created: m.created,
        launcher: m.launcher,
        parts: m.parts,
        settings_files,
        has_prefs,
        source_change,
        saves_files,
        saves,
    })
}

// ---------------------------------------------------------------- import

#[derive(Debug, Clone)]
pub struct ImportOutcome {
    /// The backup of the files as they were before.
    pub pre_backup: PathBuf,
    /// Files written into the larp folder.
    pub files: usize,
    /// The preferences of the backup, when the settings were imported: the caller takes them
    /// into launcher.json (`apply_prefs`).
    pub prefs: Option<LauncherPrefs>,
}

/// `dir\<stem>.zip`, or `dir\<stem>-2.zip`, ... when taken.
fn fresh_zip(dir: &Path, stem: &str) -> PathBuf {
    let mut p = dir.join(format!("{stem}.zip"));
    let mut n = 2;
    while p.exists() {
        p = dir.join(format!("{stem}-{n}.zip"));
        n += 1;
    }
    p
}

/// The first folder between `install` and `rel` that is a link (a write through it would leave
/// the larp folder).
fn linked_ancestor(install: &Path, rel: &str) -> Option<PathBuf> {
    let parts: Vec<&str> = rel.split('/').collect();
    (1..=parts.len()).map(|d| join_rel(install, &parts[..d].join("/"))).find(|p| is_link(p))
}

/// One step of an import's commit.
enum Step {
    /// A settings file: `rel`.
    File(String),
    /// A save unit (`unit_of`).
    Unit(String),
}

impl Step {
    fn rel(&self) -> &str {
        match self {
            Step::File(r) | Step::Unit(r) => r,
        }
    }
}

/// A step done: where the old file or folder was moved (None: there was none).
struct Done {
    rel: String,
    aside: Option<PathBuf>,
}

fn remove_any(p: &Path) -> std::io::Result<()> {
    match fs::symlink_metadata(p) {
        Ok(m) if m.is_dir() => fs::remove_dir_all(p),
        Ok(_) => fs::remove_file(p),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(e) => Err(e),
    }
}

fn move_back(aside: &Path, target: &Path) -> std::io::Result<()> {
    #[cfg(test)]
    if hooks::FAIL_MOVE_BACK.with(|c| c.get()) {
        return Err(std::io::Error::other("injected failure"));
    }
    fs::rename(aside, target)
}

/// Writes the files of the backup `zip` whose relative path lies at or under one of `rels`
/// (exact for files, prefix for units) into `install`, after removing what is there.
fn restore_from(lang: &str, zip: &Path, install: &Path, rels: &[String], markers: &[(String, String, String)]) -> Result<(), String> {
    let m = read_backup(lang, zip)?;
    let mut archive = open_zip(lang, zip)?;
    for r in rels {
        remove_any(&join_rel(install, r)).map_err(|e| werr(lang, &join_rel(install, r), &e))?;
    }
    for f in &m.files {
        let Some((_, rel)) = classify(&f.path) else { continue };
        if is_prefs(&f.path) {
            continue;
        }
        let hit = rels.iter().any(|r| eq(r, rel) || rel.to_lowercase().starts_with(&format!("{}/", r.to_lowercase())));
        if !hit {
            continue;
        }
        let bytes = for_target(rel, read_entry(lang, &mut archive, &f.path, f.size)?, markers);
        let target = join_rel(install, rel);
        if let Some(dir) = target.parent() {
            fs::create_dir_all(dir).map_err(|e| werr(lang, dir, &e))?;
        }
        crate::durable::write_atomic(&target, &bytes).map_err(|e| werr(lang, &target, &e))?;
    }
    Ok(())
}

/// Imports the parts `want` of the backup `zip` into `install` (see the module docs). The
/// current files of those parts go to `<backups_dir>\pre-import-<stamp>.zip` first (with
/// `current_prefs`). Settings files the backup lacks stay; a save the backup holds replaces the
/// one here as a whole, other saves stay. The backup's install source is left out of the
/// returned preferences (`import_with` takes it on request); launcher-options.ini keeps this
/// folder's markers.
#[allow(clippy::too_many_arguments)]
pub fn import(
    lang: &str,
    zip: &Path,
    install: &Path,
    want: Parts,
    current_prefs: Option<&LauncherPrefs>,
    backups_dir: &Path,
    stamp: &str,
    created: &str,
) -> Result<ImportOutcome, String> {
    import_with(lang, zip, install, want, false, current_prefs, backups_dir, stamp, created)
}

/// `import`; `take_source`: the returned preferences keep the backup's install source (the
/// import dialog's own, unticked choice).
#[allow(clippy::too_many_arguments)]
pub fn import_with(
    lang: &str,
    zip: &Path,
    install: &Path,
    want: Parts,
    take_source: bool,
    current_prefs: Option<&LauncherPrefs>,
    backups_dir: &Path,
    stamp: &str,
    created: &str,
) -> Result<ImportOutcome, String> {
    let m = read_backup(lang, zip)?;
    // this folder's markers in launcher-options.ini stay whatever the backup says
    let markers = markers_of(&crate::stores::read_or_empty(&install.join(LAUNCHER_OPTIONS)).unwrap_or_default());
    let chosen = Parts { settings: want.settings && m.parts.settings, saves: want.saves && m.parts.saves };
    if !chosen.any() {
        return Err(tr(lang, "err.backup_no_parts").to_string());
    }
    let files: Vec<&FileEntry> = m.files.iter().filter(|f| classify(&f.path).is_some_and(|(p, _)| chosen.has(p))).collect();
    // the steps, in order: settings files, then save units
    let mut steps: Vec<Step> = Vec::new();
    let mut units = BTreeSet::new();
    for f in &files {
        let (part, rel) = classify(&f.path).expect("checked by read_backup");
        if is_prefs(&f.path) {
            continue;
        }
        if part == SETTINGS {
            steps.push(Step::File(rel.to_string()));
        } else if units.insert(unit_of(rel).to_lowercase()) {
            steps.push(Step::Unit(unit_of(rel)));
        }
    }
    for s in &steps {
        if let Some(p) = linked_ancestor(install, s.rel()) {
            return Err(trf(lang, "err.backup_link", &[("p", &p.display().to_string())]));
        }
    }
    // the current state first
    let pre = fresh_zip(backups_dir, &format!("pre-import-{stamp}"));
    export_inner(lang, install, chosen, current_prefs, created, &pre, true)?;
    // stage every file, hash checked
    let staging = install.join(STAGING_DIR);
    remove_any(&staging).map_err(|e| werr(lang, &staging, &e))?;
    let staged = (|| -> Result<Option<LauncherPrefs>, String> {
        let mut archive = open_zip(lang, zip)?;
        let mut prefs = None;
        for f in &files {
            let bytes = read_entry(lang, &mut archive, &f.path, f.size)?;
            if !sha256_hex(&bytes).eq_ignore_ascii_case(&f.sha256) {
                return Err(trf(lang, "err.backup_hash", &[("name", &f.path)]));
            }
            if is_prefs(&f.path) {
                let mut p: LauncherPrefs = serde_json::from_slice(&bytes).unwrap_or_default();
                if !take_source {
                    p.source = None;
                }
                prefs = Some(p);
                continue;
            }
            let rel = classify(&f.path).expect("checked").1;
            let bytes = for_target(rel, bytes, &markers);
            let target = join_rel(&staging.join("new"), rel);
            if let Some(dir) = target.parent() {
                fs::create_dir_all(dir).map_err(|e| werr(lang, dir, &e))?;
            }
            let mut out = fs::File::create(&target).map_err(|e| werr(lang, &target, &e))?;
            out.write_all(&bytes).and_then(|_| out.sync_all()).map_err(|e| werr(lang, &target, &e))?;
        }
        Ok(prefs)
    })();
    let prefs = match staged {
        Ok(p) => p,
        Err(e) => {
            let _ = remove_any(&staging);
            return Err(e);
        }
    };
    // commit: the old one aside, the new one in
    let old_root = staging.join("old");
    let mut done: Vec<Done> = Vec::new();
    let mut failed = None;
    for (i, s) in steps.iter().enumerate() {
        let rel = s.rel();
        let target = join_rel(install, rel);
        let r = (|| -> Result<Option<PathBuf>, String> {
            #[cfg(test)]
            if hooks::FAIL_COMMIT_AT.with(|c| c.get()) == Some(i) {
                return Err("injected failure".to_string());
            }
            let _ = i;
            let aside = join_rel(&old_root, rel);
            let had = fs::symlink_metadata(&target).is_ok();
            if had {
                if let Some(dir) = aside.parent() {
                    fs::create_dir_all(dir).map_err(|e| werr(lang, dir, &e))?;
                }
                fs::rename(&target, &aside).map_err(|e| werr(lang, &target, &e))?;
            }
            Ok(had.then_some(aside))
        })();
        let aside = match r {
            Ok(a) => a,
            Err(e) => {
                failed = Some(e);
                break;
            }
        };
        done.push(Done { rel: rel.to_string(), aside });
        let new = join_rel(&staging.join("new"), rel);
        let moved = (|| {
            if let Some(dir) = target.parent() {
                fs::create_dir_all(dir)?;
            }
            fs::rename(&new, &target)
        })();
        if let Err(e) = moved {
            failed = Some(werr(lang, &target, &e));
            break;
        }
    }
    if let Some(e) = failed {
        // back as it was: the new ones go, the old ones come back; what cannot be moved back
        // comes from the pre-import backup
        let mut from_backup = Vec::new();
        for d in done.iter().rev() {
            let target = join_rel(install, &d.rel);
            let _ = remove_any(&target);
            if let Some(aside) = &d.aside {
                if move_back(aside, &target).is_err() {
                    from_backup.push(d.rel.clone());
                }
            }
        }
        let pre_s = pre.display().to_string();
        if !from_backup.is_empty() {
            if let Err(re) = restore_from(lang, &pre, install, &from_backup, &markers) {
                return Err(trf(lang, "err.backup_rollback", &[("e", &format!("{e}; {re}")), ("p", &pre_s)]));
            }
        }
        let _ = remove_any(&staging);
        return Err(trf(lang, "err.backup_restored", &[("e", &e), ("p", &pre_s)]));
    }
    let _ = remove_any(&staging);
    let written = files.iter().filter(|f| !is_prefs(&f.path)).count();
    Ok(ImportOutcome { pre_backup: pre, files: written, prefs })
}

// ---------------------------------------------------------------- automatic backup

/// The automatic backup's settings, in launcher.json.
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Eq)]
#[serde(default)]
pub struct AutoBackup {
    pub enabled: bool,
    /// The folder the backups go to (e.g. inside OneDrive); None until chosen.
    pub dir: Option<String>,
    pub parts: Parts,
}

impl Default for AutoBackup {
    fn default() -> Self {
        AutoBackup { enabled: false, dir: None, parts: Parts { settings: true, saves: true } }
    }
}

/// The newest backup the launcher made that worked (a zip export, the automatic folder backup or
/// one into Google Drive), in launcher.json: the Start page's backup status and the Backup
/// page's menu dot read it. Pre-import backups do not count.
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Eq, Default)]
#[serde(default)]
pub struct LastBackup {
    /// Unix seconds.
    pub at: u64,
    /// "file", "folder" or "drive" (`LastBackup::KINDS`).
    pub kind: String,
}

impl LastBackup {
    pub const KINDS: [&'static str; 3] = ["file", "folder", "drive"];

    /// A backup of `kind` made now; None for a kind that is not one of `KINDS`.
    pub fn now(kind: &str) -> Option<LastBackup> {
        let at = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs());
        Self::KINDS.contains(&kind).then(|| LastBackup { at, kind: kind.to_string() })
    }
}

/// `larp-backup-<stamp>.zip`, `stamp` as `YYYY-MM-DD_HHMMSS`.
pub fn auto_name(stamp: &str) -> String {
    format!("larp-backup-{stamp}.zip")
}

/// Whether `name` is exactly `larp-backup-YYYY-MM-DD_HHMMSS.zip`.
pub fn is_auto_name(name: &str) -> bool {
    let Some(stamp) = name.strip_prefix("larp-backup-").and_then(|r| r.strip_suffix(".zip")) else { return false };
    let b = stamp.as_bytes();
    b.len() == 17
        && b.iter().enumerate().all(|(i, c)| match i {
            4 | 7 => *c == b'-',
            10 => *c == b'_',
            _ => c.is_ascii_digit(),
        })
}

/// Whether `path` is a zip carrying a manifest of ours (it parses, with a known format).
pub fn has_manifest(path: &Path) -> bool {
    open_zip("en", path).is_ok_and(|mut a| parse_manifest("en", &mut a).is_ok())
}

/// Deletes the oldest automatic backups in `dir` beyond the newest `keep`. Only files named
/// exactly as `is_auto_name` that carry our manifest count, and only those are deleted; returns
/// what was deleted.
pub fn prune(dir: &Path, keep: usize) -> Vec<PathBuf> {
    let Ok(rd) = fs::read_dir(dir) else { return Vec::new() };
    let mut ours: Vec<(String, PathBuf)> = rd
        .flatten()
        .filter_map(|e| {
            let name = e.file_name().to_str()?.to_string();
            let p = e.path();
            (is_auto_name(&name) && real_file(&p) && has_manifest(&p)).then_some((name, p))
        })
        .collect();
    // the stamp sorts by time
    ours.sort_by(|a, b| b.0.cmp(&a.0));
    ours.into_iter().skip(keep).filter_map(|(_, p)| fs::remove_file(&p).ok().map(|_| p)).collect()
}

#[derive(Debug, Clone)]
pub struct AutoOutcome {
    pub path: PathBuf,
    pub deleted: Vec<PathBuf>,
}

/// The automatic backup after a run: `<dir>\larp-backup-<stamp>.zip` of `parts`, then `prune`
/// to `AUTO_KEEP`. A missing folder (a cloud drive not mounted, say) is Err, nothing created.
pub fn auto_backup(
    lang: &str,
    install: &Path,
    dir: &Path,
    parts: Parts,
    prefs: Option<&LauncherPrefs>,
    stamp: &str,
    created: &str,
) -> Result<AutoOutcome, String> {
    if !dir.is_dir() {
        return Err(trf(lang, "err.backup_auto_missing", &[("p", &dir.display().to_string())]));
    }
    let dest = dir.join(auto_name(stamp));
    if dest.exists() {
        return Err(trf(lang, "err.backup_exists", &[("p", &dest.display().to_string())]));
    }
    export(lang, install, parts, prefs, created, &dest)?;
    let deleted = prune(dir, AUTO_KEEP);
    Ok(AutoOutcome { path: dest, deleted })
}

/// The job slot as the automatic backup asks for it: held (its guard) or busy.
pub enum Slot<G> {
    Held(G),
    Busy,
}

/// Runs `f` with the job slot held, so a backup never reads while an install, build, mod job
/// or another window works in the folder: `try_take` once; when busy `wait` (until the job has
/// ended, or a time limit) and `try_take` once more; still busy is Err `err.backup_auto_busy`
/// and `f` does not run. The slot is let go after `f`.
pub fn with_slot<G, T>(
    lang: &str,
    mut try_take: impl FnMut() -> Slot<G>,
    wait: impl FnOnce(),
    f: impl FnOnce() -> Result<T, String>,
) -> Result<T, String> {
    let guard = match try_take() {
        Slot::Held(g) => g,
        Slot::Busy => {
            wait();
            match try_take() {
                Slot::Held(g) => g,
                Slot::Busy => return Err(tr(lang, "err.backup_auto_busy").to_string()),
            }
        }
    };
    let r = f();
    drop(guard);
    r
}

// ---------------------------------------------------------------- time

/// Local time as (year, month, day, hour, minute, second).
fn local_time() -> [u16; 6] {
    #[cfg(windows)]
    {
        // SAFETY: plain call without arguments.
        let t = unsafe { windows::Win32::System::SystemInformation::GetLocalTime() };
        [t.wYear, t.wMonth, t.wDay, t.wHour, t.wMinute, t.wSecond]
    }
    #[cfg(not(windows))]
    {
        crate::linux::local_time()
    }
}

/// Now as (`YYYY-MM-DD`, `YYYY-MM-DD_HHMMSS`, `YYYY-MM-DDTHH:MM:SS`).
pub fn now_stamps() -> (String, String, String) {
    let [y, mo, d, h, mi, s] = local_time();
    (
        format!("{y:04}-{mo:02}-{d:02}"),
        format!("{y:04}-{mo:02}-{d:02}_{h:02}{mi:02}{s:02}"),
        format!("{y:04}-{mo:02}-{d:02}T{h:02}:{mi:02}:{s:02}"),
    )
}

#[cfg(test)]
#[path = "backup_tests.rs"]
mod tests;
