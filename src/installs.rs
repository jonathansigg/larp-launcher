//! Several larp installations side by side ("Installationen"): a named list of larp folders in
//! launcher.json, one of them the default (★), one the current one. The current installation
//! is the larp folder every page shows and acts on (`LauncherState::larp_dir`, read through
//! `effective_dir`); switching sets it. What the launcher keeps per larp folder (source, mods,
//! load order, VISE, title values) stays keyed by folder (`source::install_key`), so an
//! installation's source is the stored source of its folder.
//!
//! Each installation is a whole larp folder: its own `bin\`, `data\` (settings and saves),
//! `cache\` (shader cache) and `mods\`. A new one may take over the settings and saves of
//! another once its first install has finished (`copy_data`).

use crate::i18n::{tr, trf};
use crate::paths::LauncherState;
use crate::source::{install_key, Mode, Source};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

/// Longest name, in characters.
pub const NAME_MAX: usize = 40;

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Default)]
#[serde(default)]
pub struct Installation {
    /// Stable id (`inst-<n>`), never reused within one list.
    pub id: String,
    pub name: String,
    /// The larp folder.
    pub dir: String,
    /// Local time it was added, `YYYY-MM-DD HH:MM`.
    pub created: String,
    /// Local time larp was last started from it (or it was switched to).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub last_used: Option<String>,
    /// The larp folder whose settings and saves this one takes over once its first install has
    /// finished (`copy_data`); cleared then.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub copy_from: Option<String>,
    /// The larp folder whose shader and pipeline cache this one takes over once its first
    /// install has finished (`cachebackup::copy_cache`, if the larp versions share the cache);
    /// cleared then.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cache_from: Option<String>,
}

/// The list entries that parse; a broken entry costs only itself.
pub fn lenient_list<'de, D>(d: D) -> Result<Vec<Installation>, D::Error>
where
    D: serde::Deserializer<'de>,
{
    use serde::Deserialize as _;
    let raw = serde_json::Value::deserialize(d)?;
    let serde_json::Value::Array(items) = raw else { return Ok(Vec::new()) };
    Ok(items
        .into_iter()
        .filter_map(|v| serde_json::from_value::<Installation>(v).ok())
        .filter(|i| !i.id.is_empty() && !i.dir.trim().is_empty())
        .collect())
}

/// The larp folder in use: the current installation's (`larp_dir`), else `default` (the
/// launcher's default folder). `LARP_LAUNCHER_DIR` is checked before this, by the caller.
pub fn effective_dir(st: &LauncherState, default: impl FnOnce() -> PathBuf) -> PathBuf {
    st.larp_dir.as_deref().map(PathBuf::from).unwrap_or_else(default)
}

fn same_dir(a: &Path, b: &Path) -> bool {
    install_key(a) == install_key(b)
}

/// The installation of the larp folder `dir`, if listed.
pub fn by_dir<'a>(st: &'a LauncherState, dir: &Path) -> Option<&'a Installation> {
    st.installations.iter().find(|i| same_dir(Path::new(&i.dir), dir))
}

pub fn by_id<'a>(st: &'a LauncherState, id: &str) -> Option<&'a Installation> {
    st.installations.iter().find(|i| i.id == id)
}

fn by_id_mut<'a>(st: &'a mut LauncherState, id: &str) -> Option<&'a mut Installation> {
    st.installations.iter_mut().find(|i| i.id == id)
}

fn unknown(lang: &str, id: &str) -> String {
    trf(lang, "err.inst_unknown", &[("id", id)])
}

/// The next free id: one above the highest `inst-<n>` in the list.
fn next_id(st: &LauncherState) -> String {
    let n = st.installations.iter().filter_map(|i| i.id.strip_prefix("inst-")?.parse::<u64>().ok()).max().unwrap_or(0);
    format!("inst-{}", n + 1)
}

/// A name a source suggests: `Release v1.2.4` (the installed tag, else the chosen one),
/// `main`, `main + 2 Erweiterungen`; plain `larp` without a source.
pub fn derive_name(lang: &str, src: Option<&Source>, installed_tag: Option<&str>) -> String {
    let Some(s) = src else { return "larp".into() };
    match s.mode {
        Mode::Release => match installed_tag.or(s.release_tag.as_deref()).filter(|t| !t.trim().is_empty()) {
            Some(tag) => trf(lang, "inst.name_release", &[("tag", tag.trim())]),
            None => tr(lang, "inst.name_release_any").to_string(),
        },
        Mode::Branch => {
            let branch = if s.branch.trim().is_empty() { "main" } else { s.branch.trim() };
            match s.extras.len() {
                0 => branch.to_string(),
                1 => format!("{branch}{}", tr(lang, "inst.name_extra_one")),
                n => format!("{branch}{}", trf(lang, "inst.name_extras", &[("n", &n.to_string())])),
            }
        }
    }
    .chars()
    .take(NAME_MAX)
    .collect()
}

/// A name checked for the list: trimmed, 1 to `NAME_MAX` characters, no control characters.
pub fn validate_name(lang: &str, name: &str) -> Result<String, String> {
    let n = name.trim();
    if n.is_empty() {
        return Err(tr(lang, "err.inst_name_empty").to_string());
    }
    if n.chars().any(char::is_control) {
        return Err(tr(lang, "err.inst_name_control").to_string());
    }
    if n.chars().count() > NAME_MAX {
        return Err(trf(lang, "err.inst_name_long", &[("n", &NAME_MAX.to_string())]));
    }
    Ok(n.to_string())
}

/// `wanted`, or `wanted (2)`, `wanted (3)`, ... when another installation (not `except`) has
/// that name already (case ignored). The suffix fits within `NAME_MAX`.
pub fn unique_name(st: &LauncherState, wanted: &str, except: Option<&str>) -> String {
    let taken =
        |n: &str| st.installations.iter().any(|i| Some(i.id.as_str()) != except && i.name.trim().to_lowercase() == n.to_lowercase());
    if !taken(wanted) {
        return wanted.to_string();
    }
    (2..)
        .map(|k| {
            let suffix = format!(" ({k})");
            let head: String = wanted.chars().take(NAME_MAX.saturating_sub(suffix.chars().count())).collect();
            format!("{}{suffix}", head.trim_end())
        })
        .find(|n| !taken(n))
        .unwrap_or_else(|| wanted.to_string())
}

/// Makes the list whole: an old launcher.json (no list) gets one installation for the larp
/// folder in use (`current`), named after its source (`name`); a current folder that is not
/// listed (changed from outside) is added; a missing or unknown default becomes the current
/// installation. True when something changed.
pub fn ensure(st: &mut LauncherState, current: &Path, name: impl FnOnce() -> String, now: &str) -> bool {
    let mut changed = false;
    if by_dir(st, current).is_none() {
        let wanted = name();
        let name = unique_name(st, &wanted, None);
        let id = next_id(st);
        st.installations.push(Installation {
            id,
            name,
            dir: current.display().to_string(),
            created: now.to_string(),
            last_used: None,
            copy_from: None,
            cache_from: None,
        });
        changed = true;
    }
    let default_ok = st.default_install.as_deref().is_some_and(|d| by_id(st, d).is_some());
    if !default_ok {
        st.default_install = by_dir(st, current).map(|i| i.id.clone());
        changed = true;
    }
    changed
}

/// Makes `id` the current installation: its folder becomes the larp folder. Err for an
/// unknown id.
pub fn switch_to(st: &mut LauncherState, lang: &str, id: &str, now: &str) -> Result<PathBuf, String> {
    let inst = by_id_mut(st, id).ok_or_else(|| unknown(lang, id))?;
    inst.last_used = Some(now.to_string());
    let dir = inst.dir.clone();
    st.larp_dir = Some(dir.clone());
    Ok(PathBuf::from(dir))
}

/// The folder row's "Change" / "Choose folder" moved the larp folder from `old` to `new`: the
/// installation of `old` now points at `new`, unless `new` is listed already (then that one is
/// simply the current installation).
pub fn retarget(st: &mut LauncherState, old: &Path, new: &Path) {
    if by_dir(st, new).is_some() {
        return;
    }
    if let Some(i) = st.installations.iter_mut().find(|i| same_dir(Path::new(&i.dir), old)) {
        i.dir = new.display().to_string();
    }
}

/// Notes a start of larp from the larp folder `dir`.
pub fn touch(st: &mut LauncherState, dir: &Path, now: &str) {
    if let Some(i) = st.installations.iter_mut().find(|i| same_dir(Path::new(&i.dir), dir)) {
        i.last_used = Some(now.to_string());
    }
}

pub fn set_default(st: &mut LauncherState, lang: &str, id: &str) -> Result<(), String> {
    by_id(st, id).ok_or_else(|| unknown(lang, id))?;
    st.default_install = Some(id.to_string());
    Ok(())
}

/// Renames `id` (checked by `validate_name`, made unique). Returns the stored name.
pub fn rename(st: &mut LauncherState, lang: &str, id: &str, name: &str) -> Result<String, String> {
    let name = validate_name(lang, name)?;
    by_id(st, id).ok_or_else(|| unknown(lang, id))?;
    let name = unique_name(st, &name, Some(id));
    if let Some(i) = by_id_mut(st, id) {
        i.name = name.clone();
    }
    Ok(name)
}

/// Adds the larp folder `dir` (already checked by `paths::check_target`) as a new
/// installation named `name` (validated, made unique). `copy_from`: the folder whose settings
/// and saves it takes over after its first install. Err when the folder is listed already.
pub fn add(st: &mut LauncherState, lang: &str, name: &str, dir: &Path, copy_from: Option<&Path>, now: &str) -> Result<String, String> {
    let name = validate_name(lang, name)?;
    if let Some(other) = by_dir(st, dir) {
        return Err(trf(lang, "err.inst_dup_dir", &[("p", &dir.display().to_string()), ("name", &other.name)]));
    }
    let name = unique_name(st, &name, None);
    let id = next_id(st);
    st.installations.push(Installation {
        id: id.clone(),
        name,
        dir: dir.display().to_string(),
        created: now.to_string(),
        last_used: None,
        copy_from: copy_from.filter(|c| !same_dir(c, dir)).map(|c| c.display().to_string()),
        cache_from: None,
    });
    if st.default_install.is_none() {
        st.default_install = Some(id.clone());
    }
    Ok(id)
}

/// After a remove: which installation is the default and which the current one now.
#[derive(Debug, Clone, PartialEq)]
pub struct Removed {
    pub removed: Installation,
    /// The removed one was the current installation: the larp folder switched to this one.
    pub switched_to: Option<PathBuf>,
}

/// Takes `id` off the list (its folder stays). A removed default makes the most recently used
/// of the rest the default; a removed current installation switches to the default. The last
/// installation cannot be removed.
pub fn remove(st: &mut LauncherState, lang: &str, id: &str, current: &Path) -> Result<Removed, String> {
    let pos = st.installations.iter().position(|i| i.id == id).ok_or_else(|| unknown(lang, id))?;
    if st.installations.len() == 1 {
        return Err(tr(lang, "err.inst_last").to_string());
    }
    let removed = st.installations.remove(pos);
    if st.default_install.as_deref() == Some(id) {
        // the most recently used, else the first (the stamps sort as text)
        let next = st
            .installations
            .iter()
            .enumerate()
            .max_by(|(ai, a), (bi, b)| a.last_used.cmp(&b.last_used).then(bi.cmp(ai)))
            .map(|(_, i)| i.id.clone());
        st.default_install = next;
    }
    let switched_to = if same_dir(Path::new(&removed.dir), current) {
        let def = st.default_install.clone().and_then(|d| by_id(st, &d).map(|i| i.dir.clone()));
        let dir = def.unwrap_or_else(|| st.installations[0].dir.clone());
        st.larp_dir = Some(dir.clone());
        Some(PathBuf::from(dir))
    } else {
        None
    };
    Ok(Removed { removed, switched_to })
}

/// Forgets what launcher.json keeps for the larp folder `dir` (source, mods, own mods,
/// bundles, title values, load order): after its folder was deleted.
pub fn forget_folder(st: &mut LauncherState, dir: &Path) {
    let key = install_key(dir);
    st.sources.remove(&key);
    st.mods.remove(&key);
    st.custom_mods.remove(&key);
    st.bundles.remove(&key);
    st.title_values.remove(&key);
    st.load_order.remove(&key);
    st.vise_load_order.remove(&key);
}

/// The larp folder `%LOCALAPPDATA%` points `name` at: `larp-<slug>` beside the default folder,
/// with `-2`, `-3`, ... while that one is taken (`taken`: listed, or not a place for a first
/// install). The slug keeps ASCII letters and digits, anything else becomes one `-`.
pub fn suggest_dir(base: &Path, name: &str, taken: impl Fn(&Path) -> bool) -> PathBuf {
    let mut slug = String::new();
    for c in name.chars() {
        if c.is_ascii_alphanumeric() {
            slug.push(c.to_ascii_lowercase());
        } else if !slug.ends_with('-') && !slug.is_empty() {
            slug.push('-');
        }
    }
    let slug: String = slug.trim_end_matches('-').chars().take(32).collect();
    let slug = slug.trim_end_matches('-');
    let stem = if slug.is_empty() { "larp-2".to_string() } else { format!("larp-{slug}") };
    let first = base.join(&stem);
    if !taken(&first) {
        return first;
    }
    (2..).map(|k| base.join(format!("{stem}-{k}"))).find(|p| !taken(p)).unwrap_or(first)
}

/// Copies the settings and saves of the larp folder `from` into `to` (backup's settings and
/// saves parts: controls.ini, launcher-options.ini, options.ini, `data\<title>\settings.ini`,
/// menu_style.ini, saves, storage). A file `to` has already stays. launcher-options.ini goes
/// without the markers of its own folder (`stores::FOLDER_MARKERS`). The number of files copied.
pub fn copy_data(lang: &str, from: &Path, to: &Path) -> Result<usize, String> {
    let (files, _) = crate::backup::collect(from, crate::backup::Parts { settings: true, saves: true });
    let mut n = 0;
    for (entry, src) in files {
        // the zip entry name: `settings/<rel>` or `saves/<rel>`
        let rel = entry.split_once('/').map_or(entry.as_str(), |(_, r)| r);
        let mut dst = to.to_path_buf();
        for part in rel.split('/') {
            dst.push(part);
        }
        if std::fs::symlink_metadata(&dst).is_ok() {
            continue;
        }
        let err = |e: std::io::Error| trf(lang, "err.write_file", &[("file", &dst.display().to_string()), ("e", &e.to_string())]);
        if let Some(dir) = dst.parent() {
            std::fs::create_dir_all(dir).map_err(err)?;
        }
        if rel.eq_ignore_ascii_case("launcher-options.ini") {
            let text = std::fs::read(&src).map(|b| String::from_utf8_lossy(&b).into_owned()).map_err(err)?;
            std::fs::write(&dst, strip_folder_markers(&text)).map_err(err)?;
        } else {
            std::fs::copy(&src, &dst).map_err(err)?;
        }
        n += 1;
    }
    Ok(n)
}

/// launcher-options.ini without the top-level `key = value` lines of `stores::FOLDER_MARKERS`.
fn strip_folder_markers(text: &str) -> String {
    let mut in_section = false;
    let mut out = String::with_capacity(text.len());
    for line in text.split_inclusive('\n') {
        let t = line.trim();
        if t.starts_with('[') {
            in_section = true;
        }
        let key = t.split('=').next().unwrap_or("").trim();
        let marker = !in_section && t.contains('=') && crate::stores::FOLDER_MARKERS.iter().any(|m| m.eq_ignore_ascii_case(key));
        if !marker {
            out.push_str(line);
        }
    }
    out
}

/// After a successful job in the larp folder `dir`: the pending takeover of settings and saves
/// (`Installation::copy_from`) once larp is installed there. Cleared whatever the outcome, so a
/// failed copy is not retried over files larp has written since. The folder to copy from.
pub fn take_pending_copy(st: &mut LauncherState, dir: &Path) -> Option<PathBuf> {
    if !crate::paths::is_larp_dir(dir) {
        return None;
    }
    let inst = st.installations.iter_mut().find(|i| same_dir(Path::new(&i.dir), dir))?;
    inst.copy_from.take().map(PathBuf::from)
}

/// Notes that `id` takes over the shader and pipeline cache of the larp folder `from` after its
/// first install (`take_pending_cache`). Its own folder is never its source.
pub fn set_pending_cache(st: &mut LauncherState, lang: &str, id: &str, from: &Path) -> Result<(), String> {
    let inst = by_id_mut(st, id).ok_or_else(|| unknown(lang, id))?;
    inst.cache_from = (!same_dir(from, Path::new(&inst.dir))).then(|| from.display().to_string());
    Ok(())
}

/// After a successful job in the larp folder `dir`: the pending takeover of the shader and
/// pipeline cache (`Installation::cache_from`) once larp is installed there. Cleared whatever
/// the outcome, like `take_pending_copy`. The folder to copy from.
pub fn take_pending_cache(st: &mut LauncherState, dir: &Path) -> Option<PathBuf> {
    if !crate::paths::is_larp_dir(dir) {
        return None;
    }
    let inst = st.installations.iter_mut().find(|i| same_dir(Path::new(&i.dir), dir))?;
    // on Linux the larp folders share one cache: nothing to copy
    inst.cache_from.take().map(PathBuf::from).filter(|from| crate::paths::larp_cache_dir(from) != crate::paths::larp_cache_dir(dir))
}

/// The size of the folder `p` in bytes; links are not followed.
pub fn dir_size(p: &Path) -> u64 {
    let Ok(m) = std::fs::symlink_metadata(p) else { return 0 };
    if m.file_type().is_symlink() {
        return 0;
    }
    if !m.is_dir() {
        return m.len();
    }
    std::fs::read_dir(p).into_iter().flatten().flatten().map(|e| dir_size(&e.path())).fold(0u64, u64::saturating_add)
}

/// Deletes the larp folder of an installation the way the uninstaller does (`uninstall::run`):
/// only when the folder is listed as a larp folder and not refused by its checks (the user's
/// own folders, Windows and Program Files, the game, links, an unknown folder), larp's own
/// entries only (the user's own files stay), the saves moved to Documents first when
/// `keep_saves`. Err: refused, nothing deleted. A folder that does not exist is nothing to do.
pub fn delete_folder(
    lang: &str,
    env: &crate::uninstall::Env,
    keep_saves: bool,
    stamp: &str,
    unlock: &mut dyn FnMut(),
    on_line: &dyn Fn(&str),
) -> Result<crate::uninstall::Outcome, String> {
    use crate::uninstall::{inventory, same_path, Kind};
    let dir = env.larp_dir.as_path();
    if std::fs::symlink_metadata(dir).is_err() {
        return Ok(crate::uninstall::Outcome::default());
    }
    let inv = inventory(lang, env);
    let shown = dir.display().to_string();
    let item = inv
        .items
        .iter()
        .find(|i| matches!(i.kind, Kind::Larp | Kind::LarpRoot) && same_path(Path::new(&i.path), dir))
        .ok_or_else(|| trf(lang, "err.inst_not_larp", &[("p", &shown)]))?;
    if let Some(why) = &item.refused {
        return Err(why.clone());
    }
    crate::uninstall::run(lang, env, std::slice::from_ref(&item.path), keep_saves, stamp, unlock, on_line)
}

/// One installation as the UI shows it.
#[derive(Serialize, Debug, Clone, PartialEq)]
pub struct View {
    pub id: String,
    pub name: String,
    pub dir: String,
    pub created: String,
    pub last_used: Option<String>,
    pub is_default: bool,
    pub is_current: bool,
    /// `bin\larp.exe` is there.
    pub installed: bool,
    pub damaged: bool,
    pub dir_exists: bool,
    /// The installed version (`source::build_label`), empty when nothing is installed.
    pub version: String,
    /// The installed release, None for a local build or nothing installed.
    pub installed_tag: Option<String>,
    /// The folder's stored source, if any.
    pub source: Option<Source>,
    /// Settings and saves wait to be taken over after the first install.
    pub copy_pending: bool,
    /// The shader and pipeline cache waits to be copied after the first install.
    pub cache_pending: bool,
}

pub fn view(st: &LauncherState, current: &Path, i: &Installation) -> View {
    let dir = Path::new(&i.dir);
    let installed = crate::paths::is_larp_dir(dir);
    let source = crate::paths::source_for(st, dir);
    View {
        id: i.id.clone(),
        name: i.name.clone(),
        dir: i.dir.clone(),
        created: i.created.clone(),
        last_used: i.last_used.clone(),
        is_default: st.default_install.as_deref() == Some(i.id.as_str()),
        is_current: same_dir(dir, current),
        installed,
        damaged: !installed && crate::paths::is_damaged_larp_dir(dir),
        dir_exists: dir.is_dir(),
        version: if installed { crate::source::build_label(dir) } else { String::new() },
        installed_tag: source.as_ref().and_then(|s| crate::installed_release(dir, s)),
        source,
        copy_pending: i.copy_from.is_some(),
        cache_pending: i.cache_from.is_some(),
    }
}

// ---------------------------------------------------------------- commands

use std::sync::atomic::Ordering;

/// Refused while a job runs (it works in the current folder) or `LARP_LAUNCHER_DIR` forces the
/// folder (development: the list is not touched then).
fn need_free(lang: &str) -> Result<(), String> {
    if crate::UPDATING.load(Ordering::SeqCst) {
        return Err(tr(lang, "err.updating").to_string());
    }
    if crate::paths::larp_dir_override().is_some() {
        return Err(tr(lang, "err.inst_override").to_string());
    }
    Ok(())
}

/// The name an old setup's folder gets (`derive_name` of its stored source and release).
fn name_of_folder(lang: &str, st: &LauncherState, dir: &Path) -> String {
    let src = crate::paths::source_for(st, dir);
    let tag = src.as_ref().and_then(|s| crate::installed_release(dir, s));
    derive_name(lang, src.as_ref(), tag.as_deref())
}

/// launcher.json with a whole list (`ensure`), saved when that changed something. The caller
/// holds `STATE_LOCK`.
fn load_ensured() -> (LauncherState, PathBuf) {
    let mut st = crate::paths::load_state();
    let current = crate::larp_dir(&st);
    let lang = st.lang().to_string();
    let snapshot = st.clone();
    if ensure(&mut st, &current, || name_of_folder(&lang, &snapshot, &current), &crate::build::local_now())
        && crate::paths::larp_dir_override().is_none()
    {
        if let Err(e) = crate::paths::save_state(&st) {
            eprintln!("installations not saved: {e}");
        }
    }
    (st, current)
}

fn save(st: &LauncherState) -> Result<(), String> {
    crate::paths::save_state(st).map_err(|e| trf(st.lang(), "err.save_choice", &[("e", &e.to_string())]))
}

#[derive(Serialize)]
pub struct List {
    pub items: Vec<View>,
    pub current: Option<String>,
    pub default: Option<String>,
    /// `LARP_LAUNCHER_DIR` forces the folder: no switching.
    pub locked: bool,
}

/// All installations, the current one and the default.
#[tauri::command]
pub async fn list_installations() -> Result<List, String> {
    crate::blocking(|| {
        let _l = crate::lock(&crate::STATE_LOCK);
        let (st, current) = load_ensured();
        let items: Vec<View> = st.installations.iter().map(|i| view(&st, &current, i)).collect();
        List {
            current: items.iter().find(|v| v.is_current).map(|v| v.id.clone()),
            default: st.default_install.clone(),
            locked: crate::paths::larp_dir_override().is_some(),
            items,
        }
    })
    .await
}

/// The size of an installation's folder in bytes (may take a moment: the shader cache).
#[tauri::command]
pub async fn installation_size(id: String) -> Result<u64, String> {
    crate::blocking(move || {
        let st = crate::paths::load_state();
        let i = by_id(&st, &id).ok_or_else(|| unknown(st.lang(), &id))?;
        Ok(dir_size(Path::new(&i.dir)))
    })
    .await?
}

#[tauri::command]
pub async fn rename_installation(id: String, name: String) -> Result<String, String> {
    crate::blocking(move || {
        let _l = crate::lock(&crate::STATE_LOCK);
        let (mut st, _) = load_ensured();
        let lang = st.lang().to_string();
        let name = rename(&mut st, &lang, &id, &name)?;
        save(&st)?;
        Ok(name)
    })
    .await?
}

#[tauri::command]
pub async fn set_default_installation(id: String) -> Result<(), String> {
    crate::blocking(move || {
        let _l = crate::lock(&crate::STATE_LOCK);
        let (mut st, _) = load_ensured();
        let lang = st.lang().to_string();
        set_default(&mut st, &lang, &id)?;
        save(&st)
    })
    .await?
}

/// Makes `id` the current installation ("Verwenden", the Start page's selector). Refused while
/// a job or larp runs.
#[tauri::command]
pub async fn use_installation(id: String) -> Result<(), String> {
    crate::blocking(move || {
        let _l = crate::lock(&crate::STATE_LOCK);
        let (mut st, _) = load_ensured();
        let lang = st.lang().to_string();
        need_free(&lang)?;
        if crate::procs::larp_running() {
            return Err(crate::procs::running_text(&lang).to_string());
        }
        switch_to(&mut st, &lang, &id, &crate::build::local_now())?;
        save(&st)
    })
    .await?
}

#[derive(Serialize)]
pub struct Suggestion {
    pub name: String,
    pub dir: String,
}

/// A name (from `name`, else from `source` and `tag`, else from the current installation's
/// source; made unique) and a folder for it (`suggest_dir` in `%LOCALAPPDATA%`).
#[tauri::command]
pub async fn suggest_installation(name: Option<String>, source: Option<Source>, tag: Option<String>) -> Result<Suggestion, String> {
    crate::blocking(move || {
        let st = crate::paths::load_state();
        let lang = st.lang().to_string();
        let current = crate::larp_dir(&st);
        let wanted = match name.as_deref().map(str::trim).filter(|n| !n.is_empty()) {
            Some(n) => n.chars().take(NAME_MAX).collect(),
            None => match &source {
                Some(s) => derive_name(&lang, Some(s), tag.as_deref()),
                None => name_of_folder(&lang, &st, &current),
            },
        };
        let name = unique_name(&st, &wanted, None);
        let base = std::env::var_os("LOCALAPPDATA")
            .filter(|v| !v.is_empty())
            .map(PathBuf::from)
            .or_else(|| current.parent().map(Path::to_path_buf))
            .unwrap_or_default();
        let dir = suggest_dir(&base, &name, |p| by_dir(&st, p).is_some() || crate::paths::check_target(&lang, p).is_err());
        Suggestion { name, dir: dir.display().to_string() }
    })
    .await
}

/// Adds a new installation in `dir` (a place for a first install, or an existing larp folder,
/// see `paths::check_target`) with `source` (None: the current installation's), takes over the
/// current one's settings and saves after its first install when `copy_data` (and its shader and
/// pipeline cache when `copy_cache`, `pending_cache`), and makes it the current installation.
/// The UI then starts the install or build job. Its id.
#[tauri::command]
pub async fn create_installation(
    name: String,
    dir: String,
    source: Option<Source>,
    copy_data: bool,
    copy_cache: Option<bool>,
) -> Result<String, String> {
    crate::blocking(move || {
        let _l = crate::lock(&crate::STATE_LOCK);
        let (mut st, current) = load_ensured();
        let lang = st.lang().to_string();
        need_free(&lang)?;
        if crate::procs::larp_running() {
            return Err(crate::procs::running_text(&lang).to_string());
        }
        let dir = dir.trim().trim_matches('"').trim().to_string();
        if dir.is_empty() {
            return Err(trf(&lang, "err.target_relative", &[("p", "")]));
        }
        let target = PathBuf::from(&dir);
        crate::paths::check_target(&lang, &target)?;
        let mut src = match source {
            Some(s) => s,
            None => crate::paths::source_for(&st, &current).unwrap_or_default(),
        };
        src.branch = src.branch.trim().to_string();
        if !crate::build::branch_ok(&src.branch) {
            return Err(trf(&lang, "err.branch_invalid", &[("branch", &src.branch)]));
        }
        // the install record belongs to the folder it was made in
        src.release_tag = None;
        let from = (copy_data && crate::paths::is_larp_dir(&current)).then_some(current.as_path());
        let now = crate::build::local_now();
        let id = add(&mut st, &lang, &name, &target, from, &now)?;
        if copy_cache.unwrap_or(false) && crate::paths::is_larp_dir(&current) {
            set_pending_cache(&mut st, &lang, &id, &current)?;
        }
        // an existing larp folder keeps the source stored for it
        if crate::paths::source_for(&st, &target).is_none() || !crate::paths::is_larp_dir(&target) {
            crate::paths::set_source(&mut st, &target, src);
        }
        switch_to(&mut st, &lang, &id, &now)?;
        save(&st)?;
        Ok(id)
    })
    .await?
}

#[derive(Serialize)]
pub struct RemoveDone {
    /// The removed one was the current installation: the pages show another one now.
    pub switched: bool,
    pub saves_dir: Option<String>,
    pub failures: Vec<crate::uninstall::Failure>,
    pub kept: Vec<crate::uninstall::Failure>,
}

/// Takes `id` off the list; with `delete_folder` its folder is deleted first like the
/// uninstaller does (`delete_folder`: protected checks, larp's own entries only, the saves to
/// Documents when `keep_saves`). A refused delete changes nothing.
#[tauri::command]
pub async fn remove_installation(id: String, delete_folder: bool, keep_saves: bool) -> Result<RemoveDone, String> {
    crate::blocking(move || {
        let (st, current) = {
            let _l = crate::lock(&crate::STATE_LOCK);
            load_ensured()
        };
        let lang = st.lang().to_string();
        need_free(&lang)?;
        let inst = by_id(&st, &id).ok_or_else(|| unknown(&lang, &id))?.clone();
        if st.installations.len() == 1 {
            return Err(tr(&lang, "err.inst_last").to_string());
        }
        let dir = PathBuf::from(&inst.dir);
        let mut done = RemoveDone { switched: false, saves_dir: None, failures: Vec::new(), kept: Vec::new() };
        if delete_folder {
            let guard = crate::uninstall_slot(&lang, &dir)?;
            let held = guard.folder_lock.clone();
            let env = crate::uninstall::Env::real(dir.clone());
            let stamp = crate::build::local_now().replace(':', "-");
            let out = self::delete_folder(&lang, &env, keep_saves, &stamp, &mut || drop(crate::lock(&held).take()), &|_| {});
            drop(guard);
            let out = out?;
            done.saves_dir = out.saves_dir.map(|p| p.display().to_string());
            done.failures = out.failures;
            done.kept = out.kept;
        }
        let _l = crate::lock(&crate::STATE_LOCK);
        let mut st = crate::paths::load_state();
        let r = remove(&mut st, &lang, &id, &current)?;
        if delete_folder && done.failures.is_empty() {
            forget_folder(&mut st, &dir);
        }
        done.switched = r.switched_to.is_some();
        save(&st)?;
        Ok(done)
    })
    .await?
}

#[tauri::command]
pub async fn open_installation_folder(id: String) -> Result<(), String> {
    crate::blocking(move || {
        let st = crate::paths::load_state();
        let lang = st.lang().to_string();
        let i = by_id(&st, &id).ok_or_else(|| unknown(&lang, &id))?;
        if !Path::new(&i.dir).is_dir() {
            return Err(trf(&lang, "err.dir_not_found", &[("p", &i.dir)]));
        }
        crate::crash::open_url(&i.dir).map_err(|e| trf(&lang, "err.open_folder", &[("e", &e)]))
    })
    .await?
}

/// At the launcher's start: the list made whole (an old launcher.json migrated) and the default
/// installation (★) made the current one, so the Start page preselects it.
pub fn startup() {
    if crate::paths::larp_dir_override().is_some() {
        return;
    }
    let _l = crate::lock(&crate::STATE_LOCK);
    let (mut st, current) = load_ensured();
    let Some(def) = st.default_install.clone().and_then(|d| by_id(&st, &d).map(|i| i.dir.clone())) else { return };
    if same_dir(Path::new(&def), &current) {
        return;
    }
    st.larp_dir = Some(def);
    if let Err(e) = crate::paths::save_state(&st) {
        eprintln!("default installation not selected: {e}");
    }
}

/// Notes a start of larp from `dir` (`touch`).
pub fn note_start(dir: &Path) {
    let _l = crate::lock(&crate::STATE_LOCK);
    let mut st = crate::paths::load_state();
    if by_dir(&st, dir).is_none() {
        return;
    }
    touch(&mut st, dir, &crate::build::local_now());
    if let Err(e) = crate::paths::save_state(&st) {
        eprintln!("last use not saved: {e}");
    }
}

/// After a successful job in `dir`: the pending takeover of settings and saves
/// (`take_pending_copy`, `copy_data`). Its log line, if one was pending.
pub fn pending_copy(lang: &str, dir: &Path) -> Option<String> {
    let from = {
        let _l = crate::lock(&crate::STATE_LOCK);
        let mut st = crate::paths::load_state();
        let from = take_pending_copy(&mut st, dir)?;
        if let Err(e) = crate::paths::save_state(&st) {
            eprintln!("installation not saved: {e}");
        }
        from
    };
    let shown = from.display().to_string();
    Some(match copy_data(lang, &from, dir) {
        Ok(n) => trf(lang, "msg.inst_copied", &[("n", &n.to_string()), ("p", &shown)]),
        Err(e) => trf(lang, "err.inst_copy", &[("p", &shown), ("e", &e)]),
    })
}

#[cfg(test)]
#[path = "installs_tests.rs"]
mod tests;
