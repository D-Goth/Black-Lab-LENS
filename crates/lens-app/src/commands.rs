use std::sync::Mutex;

use tauri::State;

use crate::state::{AppState, StateView};

type Shared<'a> = State<'a, Mutex<AppState>>;

const MAX_ID_LEN: usize = 64;

// [APP-15]
fn with_state<T>(
    shared: &Shared<'_>,
    f: impl FnOnce(&mut AppState) -> Result<T, String>,
) -> Result<T, String> {
    let mut guard = shared
        .lock()
        .map_err(|_| "état interne indisponible".to_owned())?;
    f(&mut guard)
}

// [APP-16]
#[tauri::command]
pub fn get_state(shared: Shared<'_>) -> Result<StateView, String> {
    with_state(&shared, |s| Ok(s.view()))
}

// [APP-17]
#[tauri::command]
pub fn set_module_loaded(
    app: tauri::AppHandle,
    shared: Shared<'_>,
    id: String,
    loaded: bool,
) -> Result<StateView, String> {
    if id.is_empty() || id.len() > MAX_ID_LEN {
        return Err("identifiant de module invalide".to_owned());
    }
    let view = with_state(&shared, |s| {
        s.set_module_loaded(&id, loaded)?;
        Ok(s.view())
    })?;
    let audio_app = app.clone();
    std::thread::spawn(move || {
        crate::audio::sync(&audio_app);
        let _ = tauri::Emitter::emit(&audio_app, "lens://audio-changed", ());
        crate::aura::sync(&audio_app);
        crate::drawing::sync(&audio_app);
    });
    tauri::async_runtime::spawn(async move { crate::platforms::sync_and_notify(&app).await });
    Ok(view)
}

// [APP-208]
#[tauri::command]
pub fn set_appearance(
    shared: Shared<'_>,
    appearance: lens_core::Appearance,
) -> Result<StateView, String> {
    with_state(&shared, |s| {
        s.set_appearance(appearance)?;
        Ok(s.view())
    })
}

#[tauri::command]
pub async fn pick_wallpaper(app: tauri::AppHandle) -> Result<Option<StateView>, String> {
    use tauri::Manager;
    use tauri_plugin_dialog::DialogExt;
    let picked = app
        .dialog()
        .file()
        .set_title("Image de fond")
        .add_filter("Images", &lens_core::WALLPAPER_EXTENSIONS)
        .blocking_pick_file();
    let Some(path) = picked else {
        return Ok(None);
    };
    let path = path.into_path().map_err(|e| e.to_string())?;
    let shared = app.state::<Mutex<AppState>>();
    with_state(&shared, |s| {
        s.set_wallpaper_image(&path)?;
        Ok(Some(s.view()))
    })
}

#[tauri::command]
pub fn clear_wallpaper(shared: Shared<'_>) -> Result<StateView, String> {
    with_state(&shared, |s| {
        s.clear_wallpaper_image()?;
        Ok(s.view())
    })
}

// [APP-18]
#[tauri::command]
pub fn set_glass(shared: Shared<'_>, enabled: bool) -> Result<StateView, String> {
    with_state(&shared, |s| {
        s.set_glass(enabled)?;
        Ok(s.view())
    })
}
