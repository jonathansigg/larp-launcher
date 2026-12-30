//! The commands of the Mods, Controls and Backup pages while larp-more-better is selected
//! (`lmb_mods`, `lmb_controls`, `lmb_backup`). Every one that writes asks `lmb_writable` first, so
//! larp's files are never touched from here.

use super::*;

/// `lmb_writable` with none of larp-more-better's own programs running, and their start lock.
fn alone() -> Result<(PathBuf, String, Vec<std::fs::File>), String> {
    let (dir, lang) = lmb_writable()?;
    let theirs = lmb::lock(&lang, &dir, &[lmb::START_LOCK])?;
    // with the lock, so that a start just before is seen
    lmb::check_idle(&lang, &dir)?;
    Ok((dir, lang, theirs))
}

/// `[controls]` of `lmb.toml` for the editor of the Controls page (`ControlsInfo` is larp's).
#[derive(Serialize)]
pub(crate) struct LmbControls {
    view: lmb_controls::View,
    file_exists: bool,
    actions: &'static [controls::Action],
    groups: &'static [&'static str],
    key_names: &'static [&'static str],
    sensitivity_range: (f64, f64),
    auto_center_values: &'static [&'static str],
    /// The named profiles with the keys each sets.
    presets: Vec<(&'static str, &'static [(&'static str, &'static str)])>,
}

/// Reads the mapping; nothing is created.
#[tauri::command]
pub(crate) async fn lmb_load_controls() -> Result<LmbControls, String> {
    blocking(|| {
        let (dir, lang) = lmb_installed()?;
        Ok(LmbControls {
            view: lmb_controls::load(&lang, &dir)?,
            file_exists: true,
            actions: &lmb_controls::ACTIONS,
            groups: controls::GROUPS,
            key_names: controls::KEY_NAMES,
            sensitivity_range: controls::SENSITIVITY_RANGE,
            auto_center_values: controls::AUTO_CENTER_VALUES,
            presets: lmb_controls::PRESETS.iter().map(|(n, p)| (*n, p.as_slice())).collect(),
        })
    })
    .await?
}

#[tauri::command]
pub(crate) async fn lmb_save_controls(ops: Vec<lmb_controls::Op>) -> Result<lmb_controls::View, String> {
    blocking(move || {
        let (dir, lang) = lmb_writable()?;
        lmb_controls::save(&lang, &dir, &ops)
    })
    .await?
}

#[tauri::command]
pub(crate) async fn lmb_mods() -> Result<lmb_mods::Loaded, String> {
    blocking(|| lmb_installed().map(|(dir, _)| lmb_mods::load(&dir))).await?
}

/// Installs the picked files; returns the mods' names.
#[tauri::command]
pub(crate) async fn lmb_mod_install(paths: Vec<String>) -> Result<Vec<String>, String> {
    blocking(move || {
        let (dir, lang, _theirs) = alone()?;
        let picked: Vec<PathBuf> = paths.iter().map(PathBuf::from).collect();
        lmb_mods::install(&lang, &dir, &picked, crate::common::unix_now())
    })
    .await?
}

#[tauri::command]
pub(crate) async fn lmb_mod_set(id: String, on: bool) -> Result<(), String> {
    blocking(move || {
        let (dir, lang, _theirs) = alone()?;
        lmb_mods::set_on(&lang, &dir, &id, on)
    })
    .await?
}

/// Returns where the removed file is now.
#[tauri::command]
pub(crate) async fn lmb_mod_remove(id: String) -> Result<String, String> {
    blocking(move || {
        let (dir, lang, _theirs) = alone()?;
        lmb_mods::remove(&lang, &dir, &id, crate::common::unix_now()).map(|p| p.display().to_string())
    })
    .await?
}

#[derive(Serialize)]
pub(crate) struct LmbBackups {
    list: Vec<lmb_backup::Entry>,
    /// The save dialog's default.
    export_default: String,
}

#[tauri::command]
pub(crate) async fn lmb_backups() -> Result<LmbBackups, String> {
    blocking(|| {
        let (dir, _) = lmb_installed()?;
        let name = lmb_backup::zip_name(&backup::now_stamps().1);
        let docs = uninstall::Env::real(dir.clone()).documents;
        Ok(LmbBackups { list: lmb_backup::list(&dir), export_default: docs.unwrap_or_default().join(name).display().to_string() })
    })
    .await?
}

/// Puts a backup back; returns the backup made of what was there.
#[tauri::command]
pub(crate) async fn lmb_restore(id: String) -> Result<Option<String>, String> {
    blocking(move || {
        let (dir, lang, _theirs) = alone()?;
        lmb_backup::restore(&lang, &dir, &id, crate::common::unix_now()).map(|p| p.map(|p| p.display().to_string()))
    })
    .await?
}

/// Writes a new backup as the zip `path`; returns how many files it has.
#[tauri::command]
pub(crate) async fn lmb_export(path: String) -> Result<usize, String> {
    blocking(move || {
        let (dir, lang, _theirs) = alone()?;
        lmb_backup::export(&lang, &dir, Path::new(&path))
    })
    .await?
}

/// Adds the backup in the zip `path` to the list; returns its id.
#[tauri::command]
pub(crate) async fn lmb_import(path: String) -> Result<String, String> {
    blocking(move || {
        let (dir, lang, _theirs) = alone()?;
        lmb_backup::import(&lang, &dir, Path::new(&path), crate::common::unix_now())
    })
    .await?
}

/// Backs up into the Drive folder of larp's backups; those are told apart by their name and kind.
/// Returns the name there, None when there is nothing to back up.
#[tauri::command]
pub(crate) async fn lmb_drive_upload() -> Result<Option<String>, String> {
    blocking(|| {
        let (zip, lang) = {
            let (dir, lang, _theirs) = alone()?;
            drive_client(&lang)?;
            let zip = drive_tmp(&lang, "lmb-upload")?.join(lmb_backup::zip_name(&backup::now_stamps().1));
            if lmb_backup::export(&lang, &dir, &zip)? == 0 {
                return Ok(None);
            }
            (zip, lang)
        };
        let send = || {
            let http = gdrive::Ureq;
            let token = drive_token(&lang, &http)?;
            let folder = drive_folder(&lang, &http, &token)?;
            let name = zip.file_name().unwrap_or_default().to_string_lossy();
            gdrive::upload_lmb(&lang, &http, &token, &folder, &name, &zip).map(|f| Some(f.name))
        };
        let result = send();
        let _ = std::fs::remove_file(&zip);
        result
    })
    .await?
}

#[tauri::command]
pub(crate) async fn lmb_drive_list() -> Result<Vec<gdrive::DriveItem>, String> {
    blocking(|| {
        let lang = lang();
        let http = gdrive::Ureq;
        let token = drive_token(&lang, &http)?;
        let folder = drive_folder(&lang, &http, &token)?;
        Ok(gdrive::list_lmb(&lang, &http, &token, &folder)?.iter().map(gdrive::item_of).collect())
    })
    .await?
}

/// Downloads a backup from Drive into the list; returns its id there.
#[tauri::command]
pub(crate) async fn lmb_drive_get(id: String) -> Result<String, String> {
    blocking(move || {
        let (_, lang) = lmb_writable()?;
        let http = gdrive::Ureq;
        let token = drive_token(&lang, &http)?;
        let folder = drive_folder(&lang, &http, &token)?;
        let file = gdrive::list_lmb(&lang, &http, &token, &folder)?.into_iter().find(|f| f.id == id);
        let file = file.ok_or_else(|| tr(&lang, "err.gdrive_not_found").to_string())?;
        // `list_lmb` keeps only names of the pattern, so the name is a plain file name
        let zip = drive_tmp(&lang, "lmb-restore")?.join(&file.name);
        let result = gdrive::download(&lang, &http, &token, &file.id, &zip).and_then(|()| {
            let (dir, lang, _theirs) = alone()?;
            lmb_backup::import(&lang, &dir, &zip, crate::common::unix_now())
        });
        let _ = std::fs::remove_file(&zip);
        result
    })
    .await?
}

/// Moves a backup of larp-more-better in Drive to the trash there.
#[tauri::command]
pub(crate) async fn lmb_drive_delete(id: String) -> Result<(), String> {
    blocking(move || {
        let lang = lang();
        let http = gdrive::Ureq;
        let token = drive_token(&lang, &http)?;
        let folder = drive_folder(&lang, &http, &token)?;
        gdrive::delete_lmb(&lang, &http, &token, &folder, &id)
    })
    .await?
}
