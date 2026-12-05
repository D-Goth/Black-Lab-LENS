use std::collections::HashMap;
use std::sync::Mutex;

use lens_core::{Hotkey, SceneOp};
use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager};
use tauri_plugin_global_shortcut::{GlobalShortcutExt, Shortcut, ShortcutEvent, ShortcutState};

use crate::state::AppState;

const CHANNEL: &str = "lens://hotkey";

// [APP-252]
#[derive(Default)]
pub struct Hotkeys {
    actions: Mutex<HashMap<u32, String>>,
    errors: Mutex<Vec<String>>,
}

#[derive(Debug, Clone, Serialize)]
pub struct HotkeyView {
    hotkeys: Vec<Hotkey>,
    errors: Vec<String>,
    wayland: bool,
}

#[derive(Debug, Clone, Serialize)]
struct Fired {
    action: String,
    ok: bool,
    message: String,
}

pub fn wayland() -> bool {
    cfg!(target_os = "linux")
        && (std::env::var("XDG_SESSION_TYPE").is_ok_and(|s| s.eq_ignore_ascii_case("wayland"))
            || std::env::var_os("WAYLAND_DISPLAY").is_some())
}

fn saved(app: &AppHandle) -> Vec<Hotkey> {
    app.try_state::<Mutex<AppState>>()
        .and_then(|s| s.lock().ok().map(|s| s.hotkeys()))
        .unwrap_or_default()
}

// [APP-253]
pub fn apply(app: &AppHandle) {
    let Some(state) = app.try_state::<Hotkeys>() else {
        return;
    };
    let gs = app.global_shortcut();
    let _ = gs.unregister_all();
    let mut actions = HashMap::new();
    let mut errors = Vec::new();
    for h in saved(app) {
        match h.keys.parse::<Shortcut>() {
            Ok(sc) => match gs.register(sc) {
                Ok(()) => {
                    actions.insert(sc.id(), h.action.clone());
                }
                Err(e) => errors.push(format!(
                    "{} : déjà pris par une autre application ({e})",
                    h.keys
                )),
            },
            Err(e) => errors.push(format!("{} : combinaison non reconnue ({e})", h.keys)),
        }
    }
    if let Ok(mut a) = state.actions.lock() {
        *a = actions;
    }
    if let Ok(mut e) = state.errors.lock() {
        *e = errors;
    }
}

// [APP-254]
pub fn on_shortcut(app: &AppHandle, shortcut: &Shortcut, event: ShortcutEvent) {
    if event.state != ShortcutState::Pressed {
        return;
    }
    let action = app.try_state::<Hotkeys>().and_then(|s| {
        s.actions
            .lock()
            .ok()
            .and_then(|a| a.get(&shortcut.id()).cloned())
    });
    let Some(action) = action else {
        return;
    };
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        let result = run(&app, &action).await;
        let (ok, message) = match result {
            Ok(m) => (true, m),
            Err(e) => (false, e),
        };
        let _ = app.emit(
            CHANNEL,
            Fired {
                action,
                ok,
                message,
            },
        );
    });
}

fn scene_name(app: &AppHandle, id: u32) -> String {
    app.try_state::<Mutex<AppState>>()
        .and_then(|s| {
            s.lock()
                .ok()
                .and_then(|s| s.scenes().scene(id).map(|sc| sc.name.clone()))
        })
        .unwrap_or_default()
}

// [APP-255]
async fn run(app: &AppHandle, action: &str) -> Result<String, String> {
    let (stream, record, replay) = crate::output::live_state(app);
    match action.split_once(':') {
        Some(("scene", id)) => {
            let scene: u32 = id.parse().map_err(|_| "scène inconnue".to_owned())?;
            let studio = app
                .state::<Mutex<AppState>>()
                .lock()
                .map_err(|_| "état interne indisponible".to_owned())?
                .scenes()
                .studio;
            let op = if studio {
                SceneOp::SetPreview { scene }
            } else {
                SceneOp::SetActive { scene }
            };
            crate::scenes::apply(app, op)?;
            Ok(format!(
                "{} : {}",
                if studio { "Aperçu" } else { "À l'antenne" },
                scene_name(app, scene)
            ))
        }
        Some(("mute", id)) => {
            let audio = crate::audio::update(app, id, |s| {
                s.muted = !s.muted;
                Ok(())
            })?;
            let strip = audio.strips.iter().find(|s| s.id == id);
            Ok(match strip {
                Some(s) if s.muted => format!("{} coupé", s.name),
                Some(s) => format!("{} actif", s.name),
                None => String::new(),
            })
        }
        _ => match action {
            "stream" if stream => crate::output::output_stop_stream(app.clone())
                .await
                .map(|_| "Stream arrêté".to_owned()),
            "stream" => crate::output::output_start_stream(app.clone())
                .await
                .map(|_| "Stream lancé".to_owned()),
            "record" if record => crate::output::output_stop_record(app.clone())
                .await
                .map(|_| "Enregistrement arrêté".to_owned()),
            "record" => crate::output::output_start_record(app.clone())
                .await
                .map(|_| "Enregistrement lancé".to_owned()),
            "draw-clear" => crate::drawing::clear_from_hotkey(app),
            "record-pause" => match crate::output::record_paused(app) {
                Some(paused) => crate::output::output_pause_record(app.clone(), !paused)
                    .await
                    .map(|_| {
                        if paused {
                            "Enregistrement repris".to_owned()
                        } else {
                            "Enregistrement en pause".to_owned()
                        }
                    }),
                None => Err("aucun enregistrement en cours".to_owned()),
            },
            "replay" if replay => crate::output::output_stop_replay(app.clone())
                .await
                .map(|_| "Replay arrêté".to_owned()),
            "replay" => crate::output::output_start_replay(app.clone())
                .await
                .map(|_| "Replay lancé".to_owned()),
            "replay-save" => crate::output::output_save_replay(app.clone())
                .await
                .map(|p| format!("Replay enregistré : {p}")),
            "transition" => {
                crate::scenes::apply(app, SceneOp::TakePreview)?;
                Ok("Transition".to_owned())
            }
            "studio" => {
                let on = !app
                    .state::<Mutex<AppState>>()
                    .lock()
                    .map_err(|_| "état interne indisponible".to_owned())?
                    .scenes()
                    .studio;
                crate::scenes::apply(app, SceneOp::SetStudio { on })?;
                Ok(if on { "Mode studio" } else { "Mode direct" }.to_owned())
            }
            "preview" => {
                let on = !crate::output::engine_previewing(app);
                crate::output::output_preview(app.clone(), on).await?;
                Ok(if on {
                    "Aperçu affiché"
                } else {
                    "Aperçu en pause"
                }
                .to_owned())
            }
            "screenshot" => crate::scenes::scene_screenshot(app.clone(), None)
                .await
                .map(|p| format!("Capture enregistrée : {p}")),
            _ => Err(format!("action inconnue : {action}")),
        },
    }
}

fn view(app: &AppHandle) -> HotkeyView {
    HotkeyView {
        hotkeys: saved(app),
        errors: app
            .try_state::<Hotkeys>()
            .and_then(|s| s.errors.lock().ok().map(|e| e.clone()))
            .unwrap_or_default(),
        wayland: wayland(),
    }
}

// [APP-256]
#[tauri::command]
pub fn hotkeys_state(app: AppHandle) -> HotkeyView {
    view(&app)
}

#[tauri::command]
pub fn hotkeys_save(app: AppHandle, hotkeys: Vec<Hotkey>) -> Result<HotkeyView, String> {
    if hotkeys.len() > lens_core::HOTKEYS_MAX {
        return Err("trop de raccourcis".to_owned());
    }
    if let Some(bad) = hotkeys.iter().find(|h| !h.valid()) {
        return Err(format!("raccourci invalide : {}", bad.keys));
    }
    app.state::<Mutex<AppState>>()
        .lock()
        .map_err(|_| "état interne indisponible".to_owned())?
        .set_hotkeys(lens_core::clean_hotkeys(hotkeys))?;
    apply(&app);
    Ok(view(&app))
}
