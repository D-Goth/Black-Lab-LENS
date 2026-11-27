#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod catalog;
mod commands;
mod state;

use std::sync::Mutex;

use tauri::Manager;

use crate::state::AppState;

// [APP-01]
fn main() -> anyhow::Result<()> {
    tauri::Builder::default()
        .setup(|app| {
            let config_path = app.path().app_config_dir()?.join("config.json");
            app.manage(Mutex::new(AppState::init(Some(config_path))));
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::get_state,
            commands::set_module_loaded,
            commands::set_glass
        ])
        .run(tauri::generate_context!())?;
    Ok(())
}
