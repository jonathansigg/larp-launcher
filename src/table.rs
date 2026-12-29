//! Every command of the UI goes through here: `handle` takes its name and arguments (JSON) and
//! answers with JSON. A command ported to another language is swapped in one place, `PORTED`
//! (docs/blood-migration.md). `compare` calls the commands through the same door.

use crate::*;
use serde_json::Value;
use tauri::ipc::{Invoke, InvokeBody, InvokeError};

/// A ported command: the arguments as the UI sends them (`{"camelCase": ...}`) in, what the UI
/// gets out, Err for the one it catches. It runs on a thread for blocking work, as the Rust
/// commands do.
pub type Ported = fn(Value) -> Result<Value, Value>;

/// The commands that no longer run in Rust, by name. The Rust one stays in `rust` for the way
/// back and for comparing.
pub const PORTED: &[(&str, Ported)] = &[];

/// The launcher's command handler. False for an unknown command.
pub fn handle(invoke: Invoke<Rt>) -> bool {
    handle_with(PORTED, invoke)
}

/// `handle` with the ported commands `ported`; none of them: every command runs in Rust.
pub fn handle_with(ported: &'static [(&'static str, Ported)], invoke: Invoke<Rt>) -> bool {
    let Some(&(_, run)) = ported.iter().find(|(name, _)| *name == invoke.message.command()) else {
        return rust(invoke);
    };
    let args = match invoke.message.payload() {
        InvokeBody::Json(v) => v.clone(),
        InvokeBody::Raw(_) => Value::Null,
    };
    invoke.resolver.respond_async(async move {
        // a panic becomes an error text, as in the Rust commands
        blocking(move || run(args)).await.map_err(InvokeError::from)?.map_err(InvokeError)
    });
    true
}

/// The commands in Rust.
fn rust(invoke: Invoke<Rt>) -> bool {
    let commands: fn(Invoke<Rt>) -> bool = tauri::generate_handler![
        get_state,
        set_lang,
        set_larp_dir,
        suggest_target,
        installs::list_installations,
        installs::installation_size,
        installs::rename_installation,
        installs::set_default_installation,
        installs::use_installation,
        installs::suggest_installation,
        installs::create_installation,
        installs::remove_installation,
        installs::open_installation_folder,
        get_source,
        set_source,
        list_releases,
        list_branches,
        parse_repo,
        open_branch_page,
        open_build_folder,
        start_install,
        start_build,
        cancel_job,
        restore_previous,
        discard_previous,
        open_install_folder,
        lmb_info,
        lmb_set_dir,
        start_lmb_install,
        lmb_set_source,
        start_lmb_build,
        #[cfg(target_os = "linux")]
        lmb_set_game_dir,
        #[cfg(target_os = "linux")]
        start_lmb_setup,
        lmb_open,
        lmb_backup,
        lmb_open_folder,
        lmb_load_settings,
        lmb_pages::lmb_load_controls,
        lmb_pages::lmb_save_controls,
        lmb_pages::lmb_mods,
        lmb_pages::lmb_mod_install,
        lmb_pages::lmb_mod_set,
        lmb_pages::lmb_mod_remove,
        lmb_pages::lmb_backups,
        lmb_pages::lmb_restore,
        lmb_pages::lmb_export,
        lmb_pages::lmb_import,
        lmb_pages::lmb_drive_upload,
        lmb_pages::lmb_drive_list,
        lmb_pages::lmb_drive_get,
        lmb_pages::lmb_drive_delete,
        share_pages::share_state,
        share_pages::share_set,
        share_pages::share_sync,
        share_pages::share_settings_offer,
        share_pages::share_settings_larp,
        lmb_save_settings,
        set_engine,
        open_prereq_link,
        install_prereq_with_winget,
        check_source_updates,
        list_mods,
        mod_releases,
        start_mod_install,
        start_mod_delete,
        get_load_order,
        move_load_order,
        get_vise_load_order,
        move_vise_load_order,
        open_mod_link,
        check_launcher_update,
        install_launcher_update,
        open_launcher_release,
        open_support_link,
        list_mods_extra,
        custom_mod_lookup,
        mod_catalog,
        open_catalog_link,
        start_custom_mod_install,
        start_custom_mod_delete,
        open_custom_mod_link,
        check_mod_updates,
        vise_release,
        start_vise_install,
        start_vise_delete,
        set_vise_enabled,
        set_vise_script_enabled,
        set_custom_plugin_enabled,
        open_vise_link,
        play,
        prepare_start,
        prepare_status,
        prepare_cancel,
        load_settings,
        save_settings,
        hardware_info,
        rebar_check,
        list_runtimes,
        start_runtime_install,
        start_runtime_delete,
        open_runtime_link,
        open_rebar_link,
        package_check,
        game_check,
        detect_game_dirs,
        set_game_dir,
        preview_recommendations,
        recommended_values,
        apply_recommendations,
        load_controls,
        save_controls,
        gamepads::list_gamepads,
        crash_report,
        open_chat,
        ai_help_prompt,
        debug_state,
        set_debug_mode,
        debug_report,
        debug_bundle,
        diag_default_path,
        diag_export,
        presentmon_state,
        screens,
        screen_set,
        presentmon_enable,
        presentmon_disable,
        issue_draft,
        open_issue,
        uninstall_inventory,
        uninstall_size,
        start_uninstall,
        open_saves_folder,
        backup_info,
        backup_export,
        backup_preview,
        backup_import,
        open_backup_folder,
        set_auto_backup,
        gdrive_info,
        gdrive_sign_in,
        gdrive_cancel_sign_in,
        gdrive_sign_out,
        gdrive_set_auto,
        gdrive_backup_now,
        gdrive_list,
        gdrive_download,
        gdrive_delete,
        gdrive_set_keep,
        cache_info,
        cache_sizes,
        cache_backup_start,
        cache_preview,
        cache_restore_start,
        cache_cancel,
        cache_copy_check,
        cache_drive_gate,
        gdrive_set_cache_limit,
        gdrive_cache_list,
        gdrive_cache_download,
        gdrive_cache_delete,
        logs::logs_list,
        logs::logs_read,
        logs::logs_mask,
        logs::logs_save,
        logs::logs_open_folder,
        logs::logs_follow,
        logs::logs_unfollow,
        logs::perf_analyze,
        pagefile::pagefile_check,
        pagefile::pagefile_apply,
        pagefile::pagefile_restart,
        aiagents::ai_agents_list,
        aiagents::ai_agents_set,
        aiagents::ai_perf_prompt,
        aiagents::ai_run,
        aifix::ai_instructions,
        aifix::ai_user_instructions_set,
        aiagents::ai_parse_answer,
        aifix::adapted_reset,
        aiagents::ai_cancel,
        aiagents::ai_open_docs,
        quit_launcher
    ];
    commands(invoke)
}
