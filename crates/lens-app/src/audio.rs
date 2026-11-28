use std::sync::Mutex;
use std::thread;
use std::time::Duration;

use lens_audio::{Bus, ChannelRole, InputCapture, fader_to_db, list_inputs};
use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager, State};

use crate::state::{AppState, DEFAULT_INPUT};

type Shared = Mutex<AudioManager>;
type AppShared = Mutex<AppState>;

pub const LEVELS_CHANNEL: &str = "lens://audio";
const AUDIO_MODULES: [&str; 2] = ["mixeur", "moniteur-visuel"];
const METER_EVERY: Duration = Duration::from_millis(66);
const SILENCE_DB: f32 = -100.0;

// [APP-50]
#[derive(Default)]
pub struct AudioManager {
    captures: Vec<(String, InputCapture)>,
    errors: Vec<String>,
}

// [APP-51]
#[derive(Debug, Serialize)]
pub struct AudioView {
    pub active: bool,
    pub devices: Vec<String>,
    pub strips: Vec<StripView>,
    pub errors: Vec<String>,
}

#[derive(Debug, Serialize)]
pub struct StripView {
    pub id: String,
    pub name: String,
    pub fader: u8,
    pub fader_db: f32,
    pub muted: bool,
    pub role: &'static str,
    pub buses: Vec<BusView>,
    pub running: bool,
}

#[derive(Debug, Serialize)]
pub struct BusView {
    pub bus: &'static str,
    pub on: bool,
    pub locked: bool,
}

// [APP-52]
#[derive(Debug, Clone, Serialize)]
pub struct LevelView {
    pub id: String,
    pub peak_db: f32,
    pub rms_db: f32,
    pub lufs: Option<f64>,
}

fn wanted(state: &AppState) -> bool {
    AUDIO_MODULES.iter().any(|m| state.is_loaded(m))
}

// [APP-53]
pub fn sync(app: &AppHandle) {
    let (want, inputs) = {
        let Some(shared) = app.try_state::<AppShared>() else {
            return;
        };
        let Ok(state) = shared.lock() else {
            return;
        };
        (wanted(&state), state.audio_inputs())
    };
    let Some(manager) = app.try_state::<Shared>() else {
        return;
    };
    let Ok(mut manager) = manager.lock() else {
        return;
    };

    if !want {
        manager.captures.clear();
        manager.errors.clear();
        return;
    }
    manager.captures.retain(|(id, _)| inputs.contains(id));
    manager.errors.clear();
    for id in inputs {
        if manager.captures.iter().any(|(c, _)| *c == id) {
            continue;
        }
        let device = (id != DEFAULT_INPUT).then_some(id.as_str());
        match InputCapture::start(device) {
            Ok(capture) => manager.captures.push((id, capture)),
            Err(err) => manager.errors.push(err.to_string()),
        }
    }
}

// [APP-54]
pub fn spawn_meter(app: AppHandle) {
    let _ = thread::Builder::new()
        .name("lens-audio-meter".to_owned())
        .spawn(move || {
            loop {
                thread::sleep(METER_EVERY);
                let Some(manager) = app.try_state::<Shared>() else {
                    continue;
                };
                let raw: Vec<(String, f32, f32, Option<f64>)> = match manager.lock() {
                    Ok(m) if !m.captures.is_empty() => m
                        .captures
                        .iter()
                        .map(|(id, c)| {
                            let r = c.levels.take();
                            (id.clone(), r.peak_db, r.rms_db, c.loudness.momentary())
                        })
                        .collect(),
                    _ => continue,
                };
                let Some(shared) = app.try_state::<AppShared>() else {
                    continue;
                };
                let levels: Vec<LevelView> = {
                    let Ok(state) = shared.lock() else {
                        continue;
                    };
                    raw.into_iter()
                        .map(|(id, peak, rms, lufs)| {
                            let strip = state.audio_strip(&id);
                            let offset = fader_to_db(strip.fader);
                            let post = |db: f32| {
                                if strip.muted || !offset.is_finite() {
                                    SILENCE_DB
                                } else {
                                    (db + offset).max(SILENCE_DB)
                                }
                            };
                            let lufs = lufs
                                .filter(|_| !strip.muted && offset.is_finite())
                                .map(|l| l + f64::from(offset));
                            LevelView {
                                peak_db: post(peak),
                                rms_db: post(rms),
                                lufs,
                                id,
                            }
                        })
                        .collect()
                };
                let _ = app.emit(LEVELS_CHANNEL, levels);
            }
        });
}

// [APP-55]
fn view(app: &AppHandle) -> Result<AudioView, String> {
    let shared = app.state::<AppShared>();
    let state = shared
        .lock()
        .map_err(|_| "état interne indisponible".to_owned())?;
    let manager = app.state::<Shared>();
    let manager = manager
        .lock()
        .map_err(|_| "audio indisponible".to_owned())?;
    let active = wanted(&state);

    let strips = state
        .audio_inputs()
        .into_iter()
        .map(|id| {
            let strip = state.audio_strip(&id);
            let capture = manager
                .captures
                .iter()
                .find(|(c, _)| *c == id)
                .map(|(_, c)| c);
            let name = match capture {
                Some(c) if id == DEFAULT_INPUT => format!("Entrée par défaut ({})", c.device.name),
                _ if id == DEFAULT_INPUT => "Entrée par défaut".to_owned(),
                _ => id.clone(),
            };
            StripView {
                name,
                fader: strip.fader,
                fader_db: fader_to_db(strip.fader).max(SILENCE_DB),
                muted: strip.muted,
                role: strip.role.key(),
                buses: Bus::ALL
                    .iter()
                    .map(|b| BusView {
                        bus: b.label(),
                        on: strip.buses().contains(*b),
                        locked: b.is_monitor() && strip.role == ChannelRole::Microphone,
                    })
                    .collect(),
                running: capture.is_some(),
                id,
            }
        })
        .collect();

    let devices = if active {
        list_inputs().into_iter().map(|d| d.name).collect()
    } else {
        Vec::new()
    };

    Ok(AudioView {
        active,
        devices,
        strips,
        errors: manager.errors.clone(),
    })
}

fn update(
    app: &AppHandle,
    id: &str,
    change: impl FnOnce(&mut lens_audio::ChannelStrip) -> Result<(), String>,
) -> Result<AudioView, String> {
    app.state::<AppShared>()
        .lock()
        .map_err(|_| "état interne indisponible".to_owned())?
        .update_strip(id, change)?;
    view(app)
}

// [APP-56]
#[tauri::command]
pub fn audio_state(app: AppHandle) -> Result<AudioView, String> {
    view(&app)
}

// [APP-57]
#[tauri::command]
pub fn audio_set_fader(app: AppHandle, id: String, fader: u8) -> Result<AudioView, String> {
    update(&app, &id, |s| {
        s.fader = fader.min(lens_audio::FADER_MAX);
        Ok(())
    })
}

// [APP-58]
#[tauri::command]
pub fn audio_set_mute(app: AppHandle, id: String, muted: bool) -> Result<AudioView, String> {
    update(&app, &id, |s| {
        s.muted = muted;
        Ok(())
    })
}

// [APP-59]
#[tauri::command]
pub fn audio_set_route(
    app: AppHandle,
    id: String,
    bus: String,
    on: bool,
) -> Result<AudioView, String> {
    let bus = Bus::parse(&bus).ok_or("bus inconnu")?;
    update(&app, &id, |s| {
        s.set_route(bus, on).map_err(|e| e.to_string())
    })
}

// [APP-115]
#[tauri::command]
pub fn audio_set_role(app: AppHandle, id: String, role: String) -> Result<AudioView, String> {
    let role = ChannelRole::input_role(&role).ok_or("rôle inconnu")?;
    update(&app, &id, |s| {
        s.set_role(role);
        Ok(())
    })
}

// [APP-60]
#[tauri::command]
pub fn audio_add_input(
    app: AppHandle,
    state: State<'_, AppShared>,
    name: String,
) -> Result<AudioView, String> {
    if !list_inputs().iter().any(|d| d.name == name) {
        return Err("périphérique introuvable".to_owned());
    }
    state
        .lock()
        .map_err(|_| "état interne indisponible".to_owned())?
        .add_audio_input(&name)?;
    sync(&app);
    view(&app)
}

// [APP-61]
#[tauri::command]
pub fn audio_remove_input(
    app: AppHandle,
    state: State<'_, AppShared>,
    id: String,
) -> Result<AudioView, String> {
    if id == DEFAULT_INPUT {
        return Err("l'entrée par défaut ne peut pas être retirée".to_owned());
    }
    state
        .lock()
        .map_err(|_| "état interne indisponible".to_owned())?
        .remove_audio_input(&id)?;
    sync(&app);
    view(&app)
}
