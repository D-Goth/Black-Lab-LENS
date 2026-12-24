use std::sync::Mutex;
use std::thread;
use std::time::Duration;

use lens_audio::{
    Bus, ChannelRole, ChannelStrip, EngineInput, InputCapture, MixEngine, SystemSource,
    fader_to_db, list_inputs, list_outputs,
};
use lens_core::MonitorConfig;
use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager, State};

use crate::state::{AppState, DEFAULT_INPUT};

type Shared = Mutex<AudioManager>;
type AppShared = Mutex<AppState>;

pub const LEVELS_CHANNEL: &str = "lens://audio";
const VISUAL_MODULE: &str = "moniteur-visuel";
const AUDIO_MODULES: [&str; 2] = ["mixeur", VISUAL_MODULE];
const SCOPE_CHANNEL: &str = "lens://audio-scope";
const METER_EVERY: Duration = Duration::from_millis(66);
const SILENCE_DB: f32 = -100.0;

// [APP-50]
// [APP-153]
struct DeviceCache {
    at: std::time::Instant,
    inputs: Vec<String>,
    outputs: Vec<String>,
}

static DEVICES: Mutex<Option<DeviceCache>> = Mutex::new(None);
const DEVICE_TTL: std::time::Duration = std::time::Duration::from_secs(30);

pub const LIST_FLAG: &str = "--list-audio-devices";

// [APP-154]
pub fn print_device_list() {
    let inputs: Vec<String> = list_inputs().into_iter().map(|d| d.name).collect();
    let outputs: Vec<String> = list_outputs().into_iter().map(|d| d.name).collect();
    let json = serde_json::json!({ "inputs": inputs, "outputs": outputs });
    println!("{json}");
}

// [APP-155]
fn enumerate() -> (Vec<String>, Vec<String>) {
    if cfg!(target_os = "linux")
        && let Some(found) = enumerate_quietly()
    {
        return found;
    }
    (
        list_inputs().into_iter().map(|d| d.name).collect(),
        list_outputs().into_iter().map(|d| d.name).collect(),
    )
}

fn enumerate_quietly() -> Option<(Vec<String>, Vec<String>)> {
    let exe = std::env::current_exe().ok()?;
    let out = std::process::Command::new(exe)
        .arg(LIST_FLAG)
        .stdin(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .output()
        .ok()?;
    let v: serde_json::Value = serde_json::from_slice(&out.stdout).ok()?;
    let names = |key: &str| -> Vec<String> {
        v.get(key)
            .and_then(|a| a.as_array())
            .map(|a| {
                a.iter()
                    .filter_map(|s| s.as_str())
                    .filter(|s| s.len() <= 256 && !s.chars().any(char::is_control))
                    .take(256)
                    .map(str::to_owned)
                    .collect()
            })
            .unwrap_or_default()
    };
    Some((names("inputs"), names("outputs")))
}

fn devices(force: bool) -> (Vec<String>, Vec<String>) {
    let Ok(mut cache) = DEVICES.lock() else {
        return (Vec::new(), Vec::new());
    };
    let fresh = cache.as_ref().is_some_and(|c| c.at.elapsed() < DEVICE_TTL);
    if force || !fresh {
        let (inputs, outputs) = enumerate();
        *cache = Some(DeviceCache {
            at: std::time::Instant::now(),
            inputs,
            outputs,
        });
    }
    cache
        .as_ref()
        .map(|c| (c.inputs.clone(), c.outputs.clone()))
        .unwrap_or_default()
}

fn device_known(name: &str, output: bool) -> bool {
    let pick = |(i, o): (Vec<String>, Vec<String>)| if output { o } else { i };
    pick(devices(false)).iter().any(|d| d == name) || pick(devices(true)).iter().any(|d| d == name)
}

#[derive(Default)]
pub struct AudioManager {
    captures: Vec<(String, InputCapture)>,
    errors: Vec<String>,
    engine: Option<MixEngine>,
    monitor_applied: Option<MonitorConfig>,
    monitor_error: Option<String>,
    scope_bus: Option<Bus>,
}

impl AudioManager {
    // [APP-118]
    fn apply_monitor(&mut self, wanted: &MonitorConfig) {
        if self.monitor_applied.as_ref() == Some(wanted) {
            return;
        }
        let Some(engine) = self.engine.as_mut() else {
            return;
        };
        let device = wanted.device.trim();
        let target = wanted
            .enabled
            .then_some((!device.is_empty()).then_some(device));
        self.monitor_error = engine.set_monitor(target).err().map(|e| e.to_string());
        self.monitor_applied = Some(wanted.clone());
    }

    // [APP-119]
    fn push_routing(&self, strips: Vec<ChannelStrip>) {
        let Some(engine) = &self.engine else {
            return;
        };
        let inputs = self
            .captures
            .iter()
            .map(|(id, c)| EngineInput {
                id: id.clone(),
                ring: c.ring.clone(),
            })
            .collect();
        engine.set_routing(inputs, strips);
    }
}

// [APP-120]
#[derive(Debug, Serialize)]
pub struct MonitorView {
    pub enabled: bool,
    pub device: String,
    pub active: Option<String>,
    pub error: Option<String>,
}

// [APP-51]
#[derive(Debug, Serialize)]
pub struct AudioView {
    pub active: bool,
    pub devices: Vec<String>,
    pub strips: Vec<StripView>,
    pub errors: Vec<String>,
    pub outputs: Vec<String>,
    pub monitor: MonitorView,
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
    pub echo_risk: bool,
}

#[derive(Debug, Serialize)]
pub struct BusView {
    pub bus: &'static str,
    pub on: bool,
    pub locked: bool,
}

// [APP-289]
fn echo_risk(id: &str, monitored: bool, monitor: &MonitorConfig) -> bool {
    SystemSource::parse(id) == Some(SystemSource::Desktop)
        && monitored
        && monitor.enabled
        && monitor.device.is_empty()
        && !lens_audio::desktop_excludes_self()
}

// [APP-52]
#[derive(Debug, Clone, Serialize)]
pub struct LevelView {
    pub id: String,
    pub peak_db: f32,
    pub rms_db: f32,
    pub lufs: Option<f64>,
    pub detail: Option<String>,
}

type RawLevel = (String, f32, f32, Option<f64>);

fn wanted(state: &AppState) -> bool {
    AUDIO_MODULES.iter().any(|m| state.is_loaded(m))
}

// [APP-53]
pub fn sync(app: &AppHandle) {
    let (want, inputs, strips, monitor, visual) = {
        let Some(shared) = app.try_state::<AppShared>() else {
            return;
        };
        let Ok(state) = shared.lock() else {
            return;
        };
        let inputs = state.audio_inputs();
        let strips = inputs.iter().map(|id| state.audio_strip(id)).collect();
        (
            wanted(&state),
            inputs,
            strips,
            state.monitor_config(),
            state.is_loaded(VISUAL_MODULE),
        )
    };
    let Some(manager) = app.try_state::<Shared>() else {
        return;
    };
    let Ok(mut manager) = manager.lock() else {
        return;
    };
    if !visual {
        manager.scope_bus = None;
    }

    if !want {
        manager.engine = None;
        manager.monitor_applied = None;
        manager.monitor_error = None;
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
        let started = match SystemSource::parse(&id) {
            Some(source) => {
                if matches!(source, SystemSource::Aura { .. }) {
                    let password = lens_aura::Vault::get().ok().flatten();
                    lens_audio::set_aura_password(password.as_deref());
                }
                InputCapture::system(&source)
            }
            None => InputCapture::start((id != DEFAULT_INPUT).then_some(id.as_str())),
        };
        match started {
            Ok(capture) => manager.captures.push((id, capture)),
            Err(err) => manager.errors.push(err.to_string()),
        }
    }
    if manager.engine.is_none() {
        match MixEngine::start() {
            Ok(engine) => manager.engine = Some(engine),
            Err(err) => manager.errors.push(err.to_string()),
        }
    }
    manager.apply_monitor(&monitor);
    manager.push_routing(strips);
}

fn refresh_routing(app: &AppHandle) {
    let strips: Vec<ChannelStrip> = {
        let Some(shared) = app.try_state::<AppShared>() else {
            return;
        };
        let Ok(state) = shared.lock() else {
            return;
        };
        state
            .audio_inputs()
            .iter()
            .map(|id| state.audio_strip(id))
            .collect()
    };
    if let Some(manager) = app.try_state::<Shared>()
        && let Ok(manager) = manager.lock()
    {
        manager.push_routing(strips);
    }
}

// [APP-275]
#[derive(Clone, Serialize)]
struct ScopeView {
    bus: &'static str,
    bands: Vec<f32>,
    points: Vec<[f32; 2]>,
    correlation: f32,
}

fn emit_scope(app: &AppHandle, manager: &Shared) {
    let scope = match manager.lock() {
        Ok(m) => m.engine.as_ref().map(|e| {
            let scope = e.scope();
            scope.watch(m.scope_bus);
            scope
        }),
        Err(_) => None,
    };
    let Some(scope) = scope else {
        return;
    };
    let Some(bus) = scope.watched() else {
        return;
    };
    let samples = scope.snapshot();
    let _ = app.emit(
        SCOPE_CHANNEL,
        ScopeView {
            bus: bus.label(),
            bands: lens_audio::spectrum(&samples),
            points: lens_audio::goniometer(&samples),
            correlation: lens_audio::correlation(&samples),
        },
    );
}

// [APP-282]
pub fn bus_peak(app: &AppHandle, bus: &str) -> f32 {
    let Some(bus) = Bus::parse(bus) else {
        return 0.0;
    };
    app.try_state::<Shared>()
        .and_then(|m| {
            m.lock()
                .ok()
                .and_then(|m| m.engine.as_ref().map(|e| e.bus_peak(bus)))
        })
        .unwrap_or(0.0)
}

// [APP-276]
#[tauri::command]
pub fn audio_scope(
    state: State<'_, AppShared>,
    manager: State<'_, Shared>,
    bus: Option<String>,
) -> Result<(), String> {
    let bus = match bus {
        Some(raw) => Some(Bus::parse(&raw).ok_or("bus inconnu")?),
        None => None,
    };
    let loaded = state
        .lock()
        .map_err(|_| "état interne indisponible".to_owned())?
        .is_loaded(VISUAL_MODULE);
    if bus.is_some() && !loaded {
        return Err("Moniteur visuel déchargé : à charger dans le Catalogue".to_owned());
    }
    manager
        .lock()
        .map_err(|_| "audio indisponible".to_owned())?
        .scope_bus = bus;
    Ok(())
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
                emit_scope(&app, &manager);
                let (raw, buses): (Vec<RawLevel>, Vec<LevelView>) = match manager.lock() {
                    Ok(m) if !m.captures.is_empty() => (
                        m.captures
                            .iter()
                            .map(|(id, c)| {
                                let r = c.levels.take();
                                (id.clone(), r.peak_db, r.rms_db, c.loudness.momentary())
                            })
                            .collect(),
                        m.engine
                            .as_ref()
                            .map(|e| {
                                Bus::ALL
                                    .iter()
                                    .zip(e.bus_levels())
                                    .map(|(b, r)| LevelView {
                                        id: format!("bus:{}", b.label()),
                                        peak_db: r.peak_db.max(SILENCE_DB),
                                        rms_db: r.rms_db.max(SILENCE_DB),
                                        lufs: None,
                                        detail: None,
                                    })
                                    .collect()
                            })
                            .unwrap_or_default(),
                    ),
                    _ => continue,
                };
                let Some(shared) = app.try_state::<AppShared>() else {
                    continue;
                };
                let mut levels: Vec<LevelView> = {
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
                                detail: matches!(
                                    SystemSource::parse(&id),
                                    Some(SystemSource::Aura { .. })
                                )
                                .then(lens_audio::aura_now_playing),
                                id,
                            }
                        })
                        .collect()
                };
                levels.extend(buses);
                let _ = app.emit(LEVELS_CHANNEL, levels);
            }
        });
}

// [APP-55]
pub(crate) fn view(app: &AppHandle) -> Result<AudioView, String> {
    let shared = app.state::<AppShared>();
    let state = shared
        .lock()
        .map_err(|_| "état interne indisponible".to_owned())?;
    let manager = app.state::<Shared>();
    let manager = manager
        .lock()
        .map_err(|_| "audio indisponible".to_owned())?;
    let active = wanted(&state);
    let wanted_monitor = state.monitor_config();
    let monitored = state.audio_inputs().iter().any(|id| {
        let strip = state.audio_strip(id);
        Bus::ALL
            .iter()
            .any(|b| b.is_monitor() && strip.buses().contains(*b))
    });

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
                _ if SystemSource::parse(&id).is_some() => SystemSource::parse(&id)
                    .map(|s| s.label())
                    .unwrap_or_default(),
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
                        locked: b.is_monitor() && strip.role.monitor_blocked(),
                    })
                    .collect(),
                running: capture.is_some(),
                echo_risk: echo_risk(&id, monitored, &wanted_monitor),
                id,
            }
        })
        .collect();

    let (devices, outputs) = if active {
        devices(false)
    } else {
        (Vec::new(), Vec::new())
    };

    Ok(AudioView {
        active,
        devices,
        outputs,
        strips,
        errors: manager.errors.clone(),
        monitor: MonitorView {
            enabled: wanted_monitor.enabled,
            device: wanted_monitor.device,
            active: manager
                .engine
                .as_ref()
                .and_then(|e| e.monitor_device().map(str::to_owned)),
            error: manager.monitor_error.clone(),
        },
    })
}

pub(crate) fn update(
    app: &AppHandle,
    id: &str,
    change: impl FnOnce(&mut lens_audio::ChannelStrip) -> Result<(), String>,
) -> Result<AudioView, String> {
    app.state::<AppShared>()
        .lock()
        .map_err(|_| "état interne indisponible".to_owned())?
        .update_strip(id, change)?;
    refresh_routing(app);
    let audio = view(app)?;
    crate::aura::audio_changed(app, &audio);
    Ok(audio)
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
    if SystemSource::parse(&id).is_some() {
        return Err("le rôle d'une entrée système est fixe".to_owned());
    }
    update(&app, &id, |s| {
        s.set_role(role);
        Ok(())
    })
}

// [APP-121]
#[tauri::command]
pub fn audio_set_monitor(
    app: AppHandle,
    state: State<'_, AppShared>,
    enabled: bool,
    device: String,
) -> Result<AudioView, String> {
    let device = device.trim().to_owned();
    if !device.is_empty() && !device_known(&device, true) {
        return Err("sortie audio introuvable".to_owned());
    }
    state
        .lock()
        .map_err(|_| "état interne indisponible".to_owned())?
        .set_monitor_config(MonitorConfig { enabled, device })?;
    sync(&app);
    view(&app)
}

// [APP-60]
#[tauri::command]
pub fn audio_add_input(
    app: AppHandle,
    state: State<'_, AppShared>,
    name: String,
) -> Result<AudioView, String> {
    if !device_known(&name, false) {
        return Err("périphérique introuvable".to_owned());
    }
    state
        .lock()
        .map_err(|_| "état interne indisponible".to_owned())?
        .add_audio_input(&name)?;
    sync(&app);
    let audio = view(&app)?;
    crate::aura::audio_changed(&app, &audio);
    Ok(audio)
}

// [APP-180]
pub fn mixer_audio(app: &AppHandle) -> Option<lens_output::MixerAudio> {
    let running = app
        .try_state::<Shared>()?
        .lock()
        .ok()
        .is_some_and(|m| m.engine.is_some());
    if !running {
        return None;
    }
    let app = app.clone();
    Some(lens_output::MixerAudio(std::sync::Arc::new(
        move || -> lens_output::AudioPull {
            let tap = app.try_state::<Shared>().and_then(|m| {
                m.lock()
                    .ok()
                    .and_then(|m| m.engine.as_ref().map(MixEngine::tap))
            });
            Box::new(move |out: &mut Vec<f32>| {
                if let Some(tap) = &tap {
                    tap.drain_into(out);
                }
            })
        },
    )))
}

// [APP-178]
#[tauri::command]
pub fn audio_add_system(
    app: AppHandle,
    state: State<'_, AppShared>,
    exe: Option<String>,
) -> Result<AudioView, String> {
    let id = match exe {
        None => SystemSource::desktop_id().to_owned(),
        Some(raw) => SystemSource::app_id(&raw).ok_or("nom d'application invalide")?,
    };
    state
        .lock()
        .map_err(|_| "état interne indisponible".to_owned())?
        .add_audio_input(&id)?;
    sync(&app);
    let audio = view(&app)?;
    crate::aura::audio_changed(&app, &audio);
    Ok(audio)
}

// [APP-273]
#[tauri::command]
pub fn audio_add_blast(
    app: AppHandle,
    state: State<'_, AppShared>,
    host: Option<String>,
    port: Option<u16>,
) -> Result<AudioView, String> {
    let port = port.unwrap_or(lens_audio::AURA_AUDIO_PORT);
    let id =
        SystemSource::aura_id(host.as_deref(), port).ok_or("adresse du poste BLAST invalide")?;
    state
        .lock()
        .map_err(|_| "état interne indisponible".to_owned())?
        .add_audio_input(&id)?;
    sync(&app);
    let audio = view(&app)?;
    crate::aura::audio_changed(&app, &audio);
    Ok(audio)
}

// [APP-179]
#[derive(Debug, Serialize)]
pub struct AppView {
    exe: String,
    name: String,
}

#[tauri::command]
pub async fn audio_running_apps() -> Result<Vec<AppView>, String> {
    tauri::async_runtime::spawn_blocking(|| {
        lens_audio::running_apps()
            .into_iter()
            .map(|a| AppView {
                exe: a.exe,
                name: a.name,
            })
            .collect()
    })
    .await
    .map_err(|e| e.to_string())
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
    let audio = view(&app)?;
    crate::aura::audio_changed(&app, &audio);
    Ok(audio)
}
