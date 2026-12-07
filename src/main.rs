#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

// Used by the commands added in later tasks.
#[allow(dead_code)]
mod ini;
#[allow(dead_code)]
mod paths;
#[allow(dead_code)]
mod procs;

fn main() {
    tauri::Builder::default()
        .run(tauri::generate_context!())
        .expect("larp Launcher konnte nicht gestartet werden");
}
