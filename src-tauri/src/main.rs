#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod inventory;
mod preferences;
mod updater;
mod projection;
mod dev_sync;
mod video;
mod capture;
mod powerpoint;

use std::sync::Mutex;
use tauri::Manager;

fn main() {
    tauri::Builder::default()
        .manage(Mutex::new(()))
        .manage(projection::ProjectionState::default())
        .manage(video::VideoStore::default())
        .manage(capture::CaptureStore::default())
        .manage(powerpoint::PptStore::default())
        .on_webview_event(|webview, event| {
            if webview.label() == "main" {
                if let tauri::WebviewEvent::DragDrop(tauri::DragDropEvent::Drop { paths, .. }) = event {
                    video::record_drop(webview.app_handle(), paths);
                }
            }
        })
        .on_window_event(|window, event| {
            if window.label() == "main" && matches!(event, tauri::WindowEvent::Destroyed) {
                projection::close_output(window.app_handle());
            }
        })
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
            updater::install_update,
            projection::projection_start,
            projection::projection_frame,
            projection::projection_live_frame,
            projection::projection_ready,
            projection::projection_rejected,
            projection::projection_status,
            powerpoint::ppt_pick,
            powerpoint::ppt_info,
            powerpoint::ppt_slide,
            powerpoint::ppt_status,
            powerpoint::ppt_capture_live,
            powerpoint::ppt_navigate,
            capture::window_capture_start,
            capture::window_capture_frame,
            video::video_pick,
            video::media_pick,
            video::media_import_dropped,
            projection::projection_video_control,
            projection::projection_video_report,
            projection::projection_stop
        ])
        .run(tauri::generate_context!())
        .expect("Hunia Cast could not start");
}




