#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod audio;
mod aura;
mod base64;
mod catalog;
mod commands;
mod drawing;
mod gpumon;
mod hotkeys;
mod journal;
mod output;
mod overlay;
mod platforms;
mod portal;
mod program;
mod projector;
mod scenes;
mod state;
mod sysmon;
mod update;

use std::sync::Mutex;

use tauri::Manager;

use crate::platforms::PlatformManager;
use crate::state::AppState;

// [APP-01]
fn main() -> anyhow::Result<()> {
    if std::env::args().nth(1).as_deref() == Some(audio::LIST_FLAG) {
        audio::print_device_list();
        return Ok(());
    }
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(
            tauri_plugin_global_shortcut::Builder::new()
                .with_handler(hotkeys::on_shortcut)
                .build(),
        )
        .plugin(tauri_plugin_updater::Builder::new().build())
        .setup(|app| {
            let config_path = app.path().app_config_dir()?.join("config.json");
            app.manage(Mutex::new(AppState::init(Some(config_path))));

            let (sink, rx) = tokio::sync::mpsc::unbounded_channel();
            app.manage(tokio::sync::Mutex::new(PlatformManager::new(sink)));
            platforms::spawn_forwarder(app.handle().clone(), rx);

            sysmon::spawn(app.handle().clone());

            app.manage(Mutex::new(output::OutputManager::default()));
            app.manage(Mutex::new(program::Program::default()));
            app.manage(drawing::DrawingState::default());
            app.manage(projector::Views::default());
            app.manage(sysmon::LastLoad::default());
            app.manage(aura::Shared::default());
            app.manage(hotkeys::Hotkeys::default());
            hotkeys::apply(app.handle());
            let aura_app = app.handle().clone();
            std::thread::spawn(move || aura::sync(&aura_app));
            output::spawn_monitor(app.handle().clone());
            output::spawn_preview(app.handle().clone());

            app.manage(Mutex::new(audio::AudioManager::default()));
            audio::spawn_meter(app.handle().clone());
            let audio_handle = app.handle().clone();
            std::thread::spawn(move || audio::sync(&audio_handle));

            let handle = app.handle().clone();
            tauri::async_runtime::spawn(async move { platforms::sync_and_notify(&handle).await });
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::get_state,
            commands::set_module_loaded,
            hotkeys::hotkeys_state,
            hotkeys::hotkeys_save,
            update::app_info,
            update::check_update,
            update::save_updates,
            update::install_update,
            update::open_link,
            aura::aura_state,
            aura::aura_save,
            aura::aura_set_password,
            aura::aura_clear_password,
            aura::aura_generate_password,
            commands::set_glass,
            commands::set_appearance,
            commands::pick_wallpaper,
            commands::clear_wallpaper,
            platforms::platforms_status,
            platforms::twitch_set_client_id,
            platforms::twitch_login,
            platforms::twitch_open_activation,
            platforms::twitch_cancel,
            platforms::twitch_disconnect,
            platforms::twitch_send_chat,
            platforms::twitch_channel_get,
            platforms::twitch_channel_update,
            platforms::twitch_search_categories,
            audio::audio_state,
            audio::audio_set_fader,
            audio::audio_set_mute,
            audio::audio_set_route,
            audio::audio_set_role,
            audio::audio_set_monitor,
            audio::audio_add_input,
            audio::audio_add_system,
            audio::audio_running_apps,
            audio::audio_add_blast,
            audio::audio_scope,
            overlay::overlay_simulate,
            audio::audio_remove_input,
            output::output_state,
            output::output_detect,
            output::output_save,
            output::output_set_key,
            output::output_clear_key,
            output::output_start_stream,
            output::output_open_journals,
            output::output_preview,
            scenes::scenes_catalog,
            scenes::scenes_state,
            scenes::scenes_apply,
            projector::projector_open,
            projector::projector_monitors,
            projector::projector_fullscreen,
            scenes::pick_file,
            scenes::input_keys,
            scenes::video_devices,
            scenes::scene_screenshot,
            overlay::set_utc_offset,
            output::output_stop_stream,
            output::output_start_record,
            output::output_pause_record,
            drawing::drawing_state,
            drawing::drawing_add,
            drawing::drawing_undo,
            drawing::drawing_clear,
            drawing::drawing_erase,
            output::output_stop_record,
            output::output_start_replay,
            output::output_stop_replay,
            output::output_save_replay
        ])
        .run(tauri::generate_context!())?;
    Ok(())
}
