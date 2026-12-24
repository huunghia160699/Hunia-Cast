#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod inventory;
mod preferences;
mod updater;

use std::sync::Mutex;

fn main() {
    tauri::Builder::default()
        .manage(Mutex::new(()))
        .plugin(tauri_plugin_updater::Builder::new().build())
        .invoke_handler(tauri::generate_handler![
            inventory::list_displays,
            inventory::list_windows,
            inventory::window_icon,
            preferences::get_preferences,
            preferences::save_preferences,
            preferences::log_directory,
            updater::update_configuration,
            updater::check_update,
            updater::install_update
        ])
        .run(tauri::generate_context!())
        .expect("Hunia Cast could not start");
}
