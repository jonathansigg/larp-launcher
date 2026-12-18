//! The order larp loads the mods of `<larp>\mods\` in (the Mods page's "Ladereihenfolge").
//!
//! larp (`apps/larp/src/mods.rs` `load_folders`) loads every `.dll` and `.asi` directly in the
//! folder, sorted by file name (byte order, so upper case before lower case and digits before
//! letters). With a plugin host there (`ASI_HOSTS`), the `.asi` files are left to the host, after
//! the DLLs. So the only lever is the file name: the launcher gives the files it installed into
//! `mods\` an order prefix `NN-` (`10-worldsmith.dll`, `20-cool.asi`, steps of 10).
//!
//! Only files the launcher recorded (a catalog mod in `mods\`, an own mod of the `mods\` kind)
//! are ever renamed, never a file put there by hand, and never one whose name matters
//! (`FIXED_NAMES`: a proxy DLL Windows loads by name, a plugin host larp looks for by name).
//! VISE plugins (`<larp>\bin\plugins\`, `Folder::VisePlugins`) get the same: VISE
//! (`hosts/offline_plugin_manager.hpp` `PluginManager::load_directory`) loads every `.asi`
//! directly in that folder, sorted by file name (byte order, subfolders such as `.disabled\` are
//! never read), and has no other order setting. There the movable files are the top-level `.asi`
//! of own VISE plugins; VISE's own plugins keep their name (its record and updates know them by it).
//!
//! The order the user picked is stored per larp folder (launcher.json `load_order`, for VISE
//! plugins `vise_load_order`); without one nothing is renamed. Records always hold the name on
//! disk; a rename keeps the content, so the recorded sha256 stays.

use crate::custom_mods::{self, ModKind};
use crate::i18n::trf;
use crate::mods::{self, plain_name, sha256_file, ModFile, MODS_DIR};
use crate::paths::LauncherState;
use serde::{Deserialize, Serialize};
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

/// larp's plugin hosts (`apps/larp/src/mods.rs` `ASI_HOSTS`): with one in the folder, its
/// `.asi` files are loaded by the host, after larp's DLLs.
pub const ASI_HOSTS: &[&str] = &["vicehook.dll"];

/// File names (lowercase) that are never renamed: larp's plugin hosts (larp finds them by
/// name), proxy DLLs that Windows or a game loads by their system name, and ASI loaders.
pub const FIXED_NAMES: &[&str] = &[
    "vicehook.dll",
    "d3d9.dll",
    "d3d10.dll",
    "d3d11.dll",
    "d3d12.dll",
    "dbghelp.dll",
    "dinput.dll",
    "dinput8.dll",
    "dsound.dll",
    "dxgi.dll",
    "msacm32.dll",
    "msvfw32.dll",
    "opengl32.dll",
    "version.dll",
    "vorbisfile.dll",
    "winhttp.dll",
    "wininet.dll",
    "winmm.dll",
    "xinput1_1.dll",
    "xinput1_2.dll",
    "xinput1_3.dll",
    "xinput1_4.dll",
    "xinput9_1_0.dll",
    "binkw64.dll",
    "bink2w64.dll",
];

/// Catalog mods (`mods::CATALOG` ids) whose files keep their name. Empty: WorldSmith Trainer VI
/// (`mods\worldsmith.dll`) does not need its file name: its loader takes only the folder of its
/// own path (`GetModuleFileNameW`, then `parent()`) to find its core and data, and compares its
/// name with nothing; the launcher finds it through its record. MFG Unlocker lives in `mfg\`,
/// which larp does not load in name order. A catalog mod that needs its name goes here.
pub const FIXED_MODS: &[&str] = &[];

/// Whether the files of the catalog mod `id` keep their name (`FIXED_MODS`).
pub fn is_fixed_mod(id: &str) -> bool {
    FIXED_MODS.contains(&id)
}

/// The folder an order is for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Folder {
    /// `<larp>\mods\`, loaded by larp.
    Mods,
    /// `<larp>\bin\plugins\`, loaded by VISE.
    VisePlugins,
}

impl Folder {
    /// The folder in `install`.
    pub fn dir(self, install: &Path) -> PathBuf {
        match self {
            Folder::Mods => install.join(MODS_DIR),
            Folder::VisePlugins => install.join(crate::bundle::BIN).join(custom_mods::PLUGINS_DIR),
        }
    }

    /// Whether the folder's loader takes `name`: `.dll`/`.asi` for larp, `.asi` for VISE.
    pub fn loads(self, name: &str) -> bool {
        match self {
            Folder::Mods => is_load_file(name),
            Folder::VisePlugins => is_asi(name) && name.len() > ".asi".len(),
        }
    }

    /// `name` in the folder as the user reads it (`mods\a.dll`, `bin\plugins\a.asi`).
    pub fn shown(self, name: &str) -> String {
        match self {
            Folder::Mods => custom_mods::shown(name),
            Folder::VisePlugins => custom_mods::shown_in(ModKind::VisePlugin, name),
        }
    }

    fn orders(self, st: &LauncherState) -> &std::collections::BTreeMap<String, Vec<OrderEntry>> {
        match self {
            Folder::Mods => &st.load_order,
            Folder::VisePlugins => &st.vise_load_order,
        }
    }

    fn orders_mut(self, st: &mut LauncherState) -> &mut std::collections::BTreeMap<String, Vec<OrderEntry>> {
        match self {
            Folder::Mods => &mut st.load_order,
            Folder::VisePlugins => &mut st.vise_load_order,
        }
    }
}

/// The most files one order can number (`01-` … `99-`).
pub const MAX_SLOTS: usize = 99;

/// The suffix of a file set aside during a rename.
const TMP_SUFFIX: &str = ".order-tmp";

/// One place in the stored order: the mod (`owner`: `mod:<id>` or `custom:<repo>`) and the file
/// name without the order prefix (`base`).
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Eq)]
pub struct OrderEntry {
    pub owner: String,
    pub base: String,
}

// ---------------------------------------------------------------- names

/// The order prefix (`NN-`) of `name` and the name without it.
pub fn split_prefix(name: &str) -> (Option<u8>, &str) {
    let b = name.as_bytes();
    if b.len() > 3 && b[0].is_ascii_digit() && b[1].is_ascii_digit() && b[2] == b'-' {
        (Some((b[0] - b'0') * 10 + (b[1] - b'0')), &name[3..])
    } else {
        (None, name)
    }
}

/// `name` without its order prefix.
pub fn base_name(name: &str) -> &str {
    split_prefix(name).1
}

/// Whether larp loads `name` from `mods\`: a `.dll` or `.asi` (any case).
pub fn is_load_file(name: &str) -> bool {
    let lower = name.to_ascii_lowercase();
    lower.ends_with(".dll") || lower.ends_with(".asi")
}

fn is_asi(name: &str) -> bool {
    name.to_ascii_lowercase().ends_with(".asi")
}

/// Whether a file under `name` must keep its name (`FIXED_NAMES`, with or without a prefix).
pub fn is_fixed_name(name: &str) -> bool {
    let (lower, base) = (name.to_ascii_lowercase(), base_name(name).to_ascii_lowercase());
    FIXED_NAMES.iter().any(|f| *f == lower || *f == base)
}

/// The plugin host among `names`, if any (larp takes the first by name).
pub fn host_of(names: &[String]) -> Option<String> {
    let mut sorted = names.to_vec();
    sorted.sort();
    sorted.into_iter().find(|n| ASI_HOSTS.contains(&n.to_ascii_lowercase().as_str()))
}

/// The order larp loads `names` (the `.dll`/`.asi` files of one folder) in: sorted by file name
/// in byte order (as larp sorts the paths of one folder); with a plugin host among them, its
/// `.asi` files come after the DLLs (the host loads them).
pub fn effective_order(names: &[String]) -> Vec<String> {
    let mut sorted = names.to_vec();
    sorted.sort();
    if host_of(&sorted).is_some() {
        let (asi, other): (Vec<String>, Vec<String>) = sorted.into_iter().partition(|n| is_asi(n));
        return other.into_iter().chain(asi).collect();
    }
    sorted
}

fn same(a: &str, b: &str) -> bool {
    a.eq_ignore_ascii_case(b)
}

// ---------------------------------------------------------------- plan

/// What `plan_renames` gives.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Plan {
    /// (from, to), only names that change.
    pub renames: Vec<(String, String)>,
    /// The order larp loads in after the renames.
    pub result: Vec<String>,
    /// The result is the desired order (false when a file that keeps its name sorts in between).
    pub exact: bool,
}

/// Why no plan could be made.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PlanError {
    /// More than `MAX_SLOTS` files to number.
    TooMany,
    /// A new name is taken by a file that keeps its name, or two files would get the same name.
    Taken(String),
}

impl PlanError {
    pub fn text(&self, lang: &str) -> String {
        match self {
            PlanError::TooMany => trf(lang, "err.order_too_many", &[("n", &MAX_SLOTS.to_string())]),
            PlanError::Taken(n) => trf(lang, "err.order_taken", &[("file", &mods::display_name(n))]),
        }
    }
}

/// The renames that make larp load `current` (every `.dll`/`.asi` of the folder) in `desired`
/// order as far as the file names allow. Files in `fixed` (fixed names and files the launcher
/// did not install) keep their name and so their place by name; the others (movable) get the
/// prefixes `NN-` in the desired order (steps of 10, closer when there are more than nine), their
/// old prefix replaced. Names of `current` missing from `desired` keep their relative place at
/// the end; names in `desired` that are not in `current` are ignored.
pub fn plan_renames(current: &[String], desired: &[String], fixed: &[String]) -> Result<Plan, PlanError> {
    let is_fixed = |n: &str| fixed.iter().any(|f| same(f, n));
    let mut order: Vec<String> = desired.iter().filter(|d| current.iter().any(|c| c == *d)).cloned().collect();
    for c in effective_order(current) {
        if !order.contains(&c) {
            order.push(c);
        }
    }
    let movable: Vec<&String> = order.iter().filter(|n| !is_fixed(n)).collect();
    if movable.len() > MAX_SLOTS {
        return Err(PlanError::TooMany);
    }
    let step = if movable.is_empty() { 10 } else { (MAX_SLOTS / movable.len()).min(10) };
    let mut renames = Vec::new();
    let mut new_names: Vec<String> = Vec::new();
    for (i, from) in movable.iter().enumerate() {
        let to = format!("{:02}-{}", step * (i + 1), base_name(from));
        if new_names.iter().any(|n| same(n, &to)) || current.iter().any(|c| is_fixed(c) && same(c, &to)) {
            return Err(PlanError::Taken(to));
        }
        if **from != to {
            renames.push(((*from).clone(), to.clone()));
        }
        new_names.push(to);
    }
    let renamed = |n: &String| renames.iter().find(|(f, _)| f == n).map(|(_, t)| t.clone()).unwrap_or_else(|| n.clone());
    let after: Vec<String> = current.iter().map(renamed).collect();
    let result = effective_order(&after);
    let wanted: Vec<String> = order.iter().map(renamed).collect();
    Ok(Plan { exact: result == wanted, renames, result })
}

// ---------------------------------------------------------------- renaming

/// Renames `from` to `to`, never over an existing file (Windows: `MoveFileExW` without
/// `MOVEFILE_REPLACE_EXISTING`).
pub fn rename_no_replace(from: &Path, to: &Path) -> io::Result<()> {
    #[cfg(windows)]
    {
        use std::os::windows::ffi::OsStrExt;
        use windows::core::PCWSTR;
        use windows::Win32::Storage::FileSystem::{MoveFileExW, MOVE_FILE_FLAGS};
        let wide = |p: &Path| p.as_os_str().encode_wide().chain(std::iter::once(0)).collect::<Vec<u16>>();
        let (f, t) = (wide(from), wide(to));
        unsafe { MoveFileExW(PCWSTR(f.as_ptr()), PCWSTR(t.as_ptr()), MOVE_FILE_FLAGS(0)) }
            .map_err(|e| io::Error::from_raw_os_error(e.code().0 & 0xFFFF))
    }
    #[cfg(not(windows))]
    {
        if fs::symlink_metadata(to).is_ok() {
            return Err(io::Error::new(io::ErrorKind::AlreadyExists, "target exists"));
        }
        fs::rename(from, to)
    }
}

/// `file` in the folder `dir` as the user reads it (`bin\plugins\` or `mods\`).
fn shown_at(dir: &Path, file: &str) -> String {
    let plugins = dir.file_name().is_some_and(|n| n.eq_ignore_ascii_case(custom_mods::PLUGINS_DIR))
        && dir.parent().and_then(|p| p.file_name()).is_some_and(|n| n.eq_ignore_ascii_case(crate::bundle::BIN));
    let folder = if plugins { Folder::VisePlugins } else { Folder::Mods };
    folder.shown(&mods::display_name(file))
}

fn rename_err(lang: &str, dir: &Path, file: &str, e: &dyn std::fmt::Display) -> String {
    trf(lang, "err.order_rename", &[("file", &shown_at(dir, file)), ("e", &e.to_string())])
}

/// Applies `renames` in the folder `dir`: all or nothing. Every source must be a plain file and
/// every target free (or one of the sources); then each source is set aside under a temp name
/// and each temp name renamed to its target, never over an existing file. A failure puts every
/// file back under its old name and is returned.
pub fn apply_renames(lang: &str, dir: &Path, renames: &[(String, String)]) -> Result<(), String> {
    apply_with(lang, dir, renames, &mut |a, b| rename_no_replace(a, b))
}

/// `apply_renames` with the rename step `mv` (tests make it fail).
pub(crate) fn apply_with(
    lang: &str,
    dir: &Path,
    renames: &[(String, String)],
    mv: &mut dyn FnMut(&Path, &Path) -> io::Result<()>,
) -> Result<(), String> {
    for (from, to) in renames {
        if !plain_name(from) || !mods::is_plain_file(&dir.join(from)) {
            return Err(rename_err(lang, dir, from, &"not a plain file"));
        }
        if !plain_name(to) {
            return Err(rename_err(lang, dir, to, &"not a plain name"));
        }
        if fs::symlink_metadata(dir.join(to)).is_ok() && !renames.iter().any(|(f, _)| same(f, to)) {
            return Err(trf(lang, "err.order_taken", &[("file", &mods::display_name(to))]));
        }
        if fs::symlink_metadata(dir.join(format!("{from}{TMP_SUFFIX}"))).is_ok() {
            return Err(rename_err(lang, dir, &format!("{from}{TMP_SUFFIX}"), &"exists"));
        }
    }
    // (moved from, moved to), undone backwards on a failure
    let mut done: Vec<(std::path::PathBuf, std::path::PathBuf)> = Vec::new();
    let undo = |done: &[(std::path::PathBuf, std::path::PathBuf)]| {
        for (a, b) in done.iter().rev() {
            let _ = rename_no_replace(b, a);
        }
    };
    let steps = renames
        .iter()
        .map(|(f, _)| (f.clone(), format!("{f}{TMP_SUFFIX}")))
        .chain(renames.iter().map(|(f, t)| (format!("{f}{TMP_SUFFIX}"), t.clone())))
        .collect::<Vec<_>>();
    for (a, b) in steps {
        let (pa, pb) = (dir.join(&a), dir.join(&b));
        if let Err(e) = mv(&pa, &pb) {
            undo(&done);
            return Err(rename_err(lang, dir, &b, &e));
        }
        done.push((pa, pb));
    }
    Ok(())
}

/// `renames` backwards (to undo applied renames).
pub fn reversed(renames: &[(String, String)]) -> Vec<(String, String)> {
    renames.iter().map(|(f, t)| (t.clone(), f.clone())).collect()
}

// ---------------------------------------------------------------- state

/// The stored order of `folder` in the larp folder `install`.
pub fn order_of(st: &LauncherState, install: &Path, folder: Folder) -> Vec<OrderEntry> {
    folder.orders(st).get(&crate::source::install_key(install)).cloned().unwrap_or_default()
}

/// Stores (non-empty) or forgets (empty) the order of `folder` in `install`.
pub fn set_order(st: &mut LauncherState, install: &Path, folder: Folder, order: Vec<OrderEntry>) {
    let key = crate::source::install_key(install);
    if order.is_empty() {
        folder.orders_mut(st).remove(&key);
    } else {
        folder.orders_mut(st).insert(key, order);
    }
}

/// Renames the recorded files of `install`'s mods in `folder` by `renames` (in `mods\`: catalog
/// mods of that folder and own mods of the `mods\` kind; in `bin\plugins\`: own VISE plugins);
/// the sha256 stays.
pub fn rename_in_state(st: &mut LauncherState, install: &Path, folder: Folder, renames: &[(String, String)]) {
    let key = crate::source::install_key(install);
    let fix = |files: &mut Vec<ModFile>| {
        for f in files.iter_mut() {
            if let Some((_, to)) = renames.iter().find(|(from, _)| same(from, &f.name)) {
                f.name = to.clone();
            }
        }
    };
    let kind = match folder {
        Folder::Mods => ModKind::Mods,
        Folder::VisePlugins => ModKind::VisePlugin,
    };
    if let Some(m) = st.mods.get_mut(&key).filter(|_| folder == Folder::Mods) {
        for (id, rec) in m.iter_mut() {
            if mods::find(id).is_some_and(|e| e.dir == MODS_DIR) {
                fix(&mut rec.files);
            }
        }
    }
    if let Some(list) = st.custom_mods.get_mut(&key) {
        for c in list.iter_mut().filter(|c| c.kind == kind) {
            fix(&mut c.files);
        }
    }
}

/// A file of the folder the launcher recorded.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Managed {
    /// The recorded (on-disk) name.
    pub name: String,
    /// `mod:<id>`, `custom:<repo>` or `vise` (a plugin of VISE itself).
    pub owner: String,
    /// The mod's name as the page shows it.
    pub title: String,
    /// Keeps its name (`FIXED_NAMES`, `FIXED_MODS`, `custom_mods::has_data`, VISE's own plugins).
    pub fixed: bool,
}

/// The recorded files of `install`'s mods in `folder`. In `bin\plugins\`: the top-level `.asi`
/// of own VISE plugins (movable) and VISE's own plugins (fixed, also with VISE installed by hand).
pub fn managed(st: &LauncherState, install: &Path, folder: Folder) -> Vec<Managed> {
    let mut out = Vec::new();
    if folder == Folder::VisePlugins {
        let vise = custom_mods::vise_protected(crate::bundle::record_of(st, install).as_ref());
        let is_vise = |n: &str| vise.iter().any(|v| same(v, n));
        for c in custom_mods::customs_of(st, install).into_iter().filter(|c| c.kind == ModKind::VisePlugin) {
            for f in c.files.iter().filter(|f| plain_name(&f.name) && folder.loads(&f.name)) {
                out.push(Managed { name: f.name.clone(), owner: c.id(), title: c.repo.clone(), fixed: is_vise(&f.name) });
            }
        }
        for v in vise.iter().filter(|v| plain_name(v) && folder.loads(v)) {
            if !out.iter().any(|m| same(&m.name, v)) {
                out.push(Managed {
                    name: v.clone(),
                    owner: crate::bundle::VISE_ID.to_string(),
                    title: crate::bundle::VISE_NAME.to_string(),
                    fixed: true,
                });
            }
        }
        return out;
    }
    for m in mods::CATALOG.iter().filter(|m| m.dir == MODS_DIR) {
        let Some(rec) = crate::paths::mod_record(st, install, m.id) else { continue };
        for f in rec.files.iter().filter(|f| plain_name(&f.name)) {
            let fixed = is_fixed_mod(m.id) || is_fixed_name(&f.name);
            out.push(Managed { name: f.name.clone(), owner: format!("mod:{}", m.id), title: m.name.to_string(), fixed });
        }
    }
    for c in custom_mods::customs_of(st, install).into_iter().filter(|c| c.kind == ModKind::Mods) {
        let data = custom_mods::has_data(&c);
        for f in c.files.iter().filter(|f| plain_name(&f.name) && folder.loads(&f.name)) {
            out.push(Managed { name: f.name.clone(), owner: c.id(), title: c.repo.clone(), fixed: data || is_fixed_name(&f.name) });
        }
    }
    out
}

/// The files the loader of `folder` takes directly in it (plain files, as larp or VISE list them:
/// `.dll`/`.asi` in `mods\`, `.asi` in `bin\plugins\`).
pub fn folder_files(install: &Path, folder: Folder) -> Vec<String> {
    let dir = folder.dir(install);
    if !fs::symlink_metadata(&dir).is_ok_and(|m| m.file_type().is_dir()) {
        return Vec::new();
    }
    let Ok(entries) = fs::read_dir(&dir) else { return Vec::new() };
    entries
        .flatten()
        .filter(|e| e.file_type().is_ok_and(|t| t.is_file()))
        .filter_map(|e| e.file_name().into_string().ok())
        .filter(|n| folder.loads(n))
        .collect()
}

/// The managed file under `name`, if a movable one.
fn movable_of<'a>(list: &'a [Managed], name: &str) -> Option<&'a Managed> {
    list.iter().find(|m| same(&m.name, name) && !m.fixed)
}

/// The files of `files` that keep their name: everything that is not a movable managed file.
fn fixed_of(files: &[String], list: &[Managed]) -> Vec<String> {
    files.iter().filter(|f| movable_of(list, f).is_none()).cloned().collect()
}

/// `current` (an order) with its movable files in the order of `movable_order`, each in one of the
/// places movable files had: fixed files stay where they are.
fn refill(current: &[String], is_movable: &dyn Fn(&str) -> bool, movable_order: &[String]) -> Vec<String> {
    let mut next = movable_order.iter();
    current.iter().map(|c| if is_movable(c) { next.next().cloned().unwrap_or_else(|| c.clone()) } else { c.clone() }).collect()
}

/// The movable files of `current` (in effective order) sorted by the stored order: a file takes
/// the place of its (owner, base) entry, else the first entry of its owner that no present file
/// has (an update whose file name changed), else it goes to the end.
fn sorted_by_stored(current: &[String], list: &[Managed], stored: &[OrderEntry]) -> Vec<String> {
    let movables: Vec<&Managed> = current.iter().filter_map(|c| movable_of(list, c)).collect();
    let mut taken = vec![false; stored.len()];
    let mut slot = vec![usize::MAX; movables.len()];
    for (i, m) in movables.iter().enumerate() {
        if let Some(j) = stored.iter().position(|e| same(&e.owner, &m.owner) && same(&e.base, base_name(&m.name))) {
            if !taken[j] {
                taken[j] = true;
                slot[i] = j;
            }
        }
    }
    for (i, m) in movables.iter().enumerate() {
        if slot[i] == usize::MAX {
            if let Some(j) = (0..stored.len()).find(|&j| !taken[j] && same(&stored[j].owner, &m.owner)) {
                taken[j] = true;
                slot[i] = j;
            }
        }
    }
    let mut keyed: Vec<(usize, usize, String)> = movables.iter().enumerate().map(|(i, m)| (slot[i], i, m.name.clone())).collect();
    keyed.sort();
    keyed.into_iter().map(|(_, _, n)| n).collect()
}

/// The stored order for the movable files `order` (by their new names).
fn entries_for(order: &[String], list: &[Managed], renames: &[(String, String)]) -> Vec<OrderEntry> {
    order
        .iter()
        .filter_map(|n| {
            let old = renames.iter().find(|(_, t)| t == n).map(|(f, _)| f.as_str()).unwrap_or(n);
            movable_of(list, old).map(|m| OrderEntry { owner: m.owner.clone(), base: base_name(n).to_string() })
        })
        .collect()
}

/// Puts the movable files in `desired` order (a full order of the folder's files): plans, renames
/// (all or nothing), updates the records and the stored order in `st` and saves it with `save`;
/// a failed save renames everything back. Ok(exact): the result is the desired order.
fn apply_order(
    lang: &str,
    install: &Path,
    folder: Folder,
    st: &mut LauncherState,
    desired: &[String],
    save: &dyn Fn(&LauncherState) -> Result<(), String>,
) -> Result<bool, String> {
    let list = managed(st, install, folder);
    let files = folder_files(install, folder);
    let plan = plan_renames(&files, desired, &fixed_of(&files, &list)).map_err(|e| e.text(lang))?;
    let dir = folder.dir(install);
    apply_renames(lang, &dir, &plan.renames)?;
    let old_name = |n: &str| plan.renames.iter().find(|(_, t)| t == n).map_or(n.to_string(), |(f, _)| f.clone());
    let new_movable: Vec<String> = plan.result.iter().filter(|n| movable_of(&list, &old_name(n)).is_some()).cloned().collect();
    let mut next = st.clone();
    rename_in_state(&mut next, install, folder, &plan.renames);
    set_order(&mut next, install, folder, entries_for(&new_movable, &list, &plan.renames));
    if let Err(e) = save(&next) {
        let _ = apply_renames(lang, &dir, &reversed(&plan.renames));
        return Err(e);
    }
    *st = next;
    Ok(plan.exact)
}

/// Moves the managed file `file` one place up (`up`) or down among the movable files (with a
/// plugin host, among the files of its kind: DLLs or `.asi`). Ok(exact), see `apply_order`.
pub fn move_file(
    lang: &str,
    install: &Path,
    folder: Folder,
    st: &mut LauncherState,
    file: &str,
    up: bool,
    save: &dyn Fn(&LauncherState) -> Result<(), String>,
) -> Result<bool, String> {
    let list = managed(st, install, folder);
    let files = folder_files(install, folder);
    let current = effective_order(&files);
    let host = host_of(&files).is_some();
    let group = |n: &str| host && is_asi(n);
    let movables: Vec<String> = current.iter().filter(|c| movable_of(&list, c).is_some()).cloned().collect();
    let Some(i) = movables.iter().position(|m| m == file) else {
        return Err(trf(lang, "err.order_fixed", &[("file", &mods::display_name(file))]));
    };
    let j = if up { i.checked_sub(1) } else { Some(i + 1).filter(|&j| j < movables.len()) };
    let Some(j) = j.filter(|&j| group(&movables[j]) == group(file)) else { return Ok(true) };
    let mut order = movables.clone();
    order.swap(i, j);
    let desired = refill(&current, &|n| movable_of(&list, n).is_some(), &order);
    apply_order(lang, install, folder, st, &desired, save)
}

/// After an install or update of a mod in `mods\` (its files `old` before, `new` after): an old
/// file under another name that the new one replaces (same name without the order prefix) is
/// deleted while unchanged, else set aside as a free `.bak` name, so larp never loads both. Then,
/// when the folder has a stored order, the files are put in it again (a new mod at the end).
/// Problems come back as warnings; the install itself stands.
pub fn settle(
    lang: &str,
    install: &Path,
    folder: Folder,
    (old, new): (&[ModFile], &[ModFile]),
    st: &mut LauncherState,
    save: &dyn Fn(&LauncherState) -> Result<(), String>,
    on_line: &dyn Fn(&str),
) -> Vec<String> {
    let mut warnings = Vec::new();
    let dir = folder.dir(install);
    for f in old.iter().filter(|f| plain_name(&f.name) && !new.iter().any(|n| same(&n.name, &f.name))) {
        if !new.iter().any(|n| same(base_name(&n.name), base_name(&f.name))) {
            continue;
        }
        let p = dir.join(&f.name);
        if !mods::is_plain_file(&p) {
            continue;
        }
        let shown = folder.shown(&mods::display_name(&f.name));
        if sha256_file(&p).ok().as_deref() == Some(f.sha256.as_str()) {
            match fs::remove_file(&p) {
                Ok(()) => on_line(&trf(lang, "msg.mod_removed", &[("file", &shown)])),
                Err(e) => warnings.push(mods::write_err(lang, &p, &e)),
            }
        } else {
            match mods::free_backup(&p).map(|b| fs::rename(&p, &b).map(|_| b)) {
                Some(Ok(b)) => on_line(&trf(
                    lang,
                    "msg.mod_backup",
                    &[("file", &shown), ("bak", &folder.shown(&b.file_name().unwrap_or_default().to_string_lossy()))],
                )),
                Some(Err(e)) => warnings.push(mods::write_err(lang, &p, &e)),
                None => warnings.push(mods::write_err(lang, &p, &"no free .bak name")),
            }
        }
    }
    let stored = order_of(st, install, folder);
    if stored.is_empty() {
        return warnings;
    }
    let list = managed(st, install, folder);
    let current = effective_order(&folder_files(install, folder));
    let desired = refill(&current, &|n| movable_of(&list, n).is_some(), &sorted_by_stored(&current, &list, &stored));
    if let Err(e) = apply_order(lang, install, folder, st, &desired, save) {
        warnings.push(e);
    }
    warnings
}

// ---------------------------------------------------------------- the page

/// One file of the list.
#[derive(Serialize, Debug, Clone, PartialEq, Eq)]
pub struct Row {
    /// The file name on disk (what `move_load_order` takes).
    pub file: String,
    /// As shown (`mods::display_name`).
    pub shown: String,
    /// The mod's name; None for a file the launcher did not install.
    pub title: Option<String>,
    /// `movable`, `fixed` (a name that matters) or `foreign` (not installed by the launcher).
    pub kind: &'static str,
    /// An `.asi` the plugin host loads.
    pub by_host: bool,
    pub can_up: bool,
    pub can_down: bool,
}

/// The list as the page shows it.
#[derive(Serialize, Debug, Clone, PartialEq, Eq)]
pub struct View {
    pub rows: Vec<Row>,
    /// The plugin host, when there is one.
    pub host: Option<String>,
    /// An order is stored (the launcher numbered the files).
    pub ordered: bool,
    /// The folder is there (for VISE plugins: VISE is installed).
    pub exists: bool,
}

/// The files larp (or VISE) loads from `folder` in `install`, in its order.
pub fn view(st: &LauncherState, install: &Path, folder: Folder) -> View {
    let list = managed(st, install, folder);
    let files = folder_files(install, folder);
    let host = host_of(&files);
    let current = effective_order(&files);
    let movables: Vec<&String> = current.iter().filter(|c| movable_of(&list, c).is_some()).collect();
    let group = |n: &str| host.is_some() && is_asi(n);
    let rows = current
        .iter()
        .map(|f| {
            let m = list.iter().find(|m| same(&m.name, f));
            let kind = match m {
                Some(m) if !m.fixed => "movable",
                Some(_) => "fixed",
                None if is_fixed_name(f) => "fixed",
                None => "foreign",
            };
            let at = movables.iter().position(|n| *n == f);
            let can_up = at.is_some_and(|i| i > 0 && group(movables[i - 1]) == group(f));
            let can_down = at.is_some_and(|i| i + 1 < movables.len() && group(movables[i + 1]) == group(f));
            Row {
                file: f.clone(),
                shown: mods::display_name(f),
                title: m.map(|m| m.title.clone()),
                kind,
                by_host: group(f),
                can_up,
                can_down,
            }
        })
        .collect();
    let exists = fs::symlink_metadata(folder.dir(install)).is_ok_and(|m| m.file_type().is_dir());
    View { rows, host, ordered: !order_of(st, install, folder).is_empty(), exists }
}

#[cfg(test)]
#[path = "loadorder_tests.rs"]
mod tests;
