use std::net::{IpAddr, Ipv4Addr, SocketAddr};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use lens_aura::{AuraServer, Failure, Host, ServerConfig, Status, intent};
use lens_core::{SceneCollection, SceneOp, SourceKind};
use serde::Serialize;
use serde_json::{Value, json};
use tauri::{AppHandle, Emitter, Manager};

use crate::audio::{AudioView, StripView};
use crate::output::OutputStatus;
use crate::state::AppState;

const MODULE: &str = "aura-link";
const CHANNEL: &str = "lens://aura";

// [APP-227]
#[derive(Default)]
pub struct AuraState {
    server: Option<AuraServer>,
    running: Option<(u16, bool, bool)>,
    error: Option<String>,
    clients: usize,
    outputs: Option<(bool, bool)>,
    status: Option<OutputStatus>,
    audio: Vec<(String, String, u8, bool)>,
    last_replay: Option<String>,
}

pub type Shared = Mutex<AuraState>;

#[derive(Debug, Clone, Serialize)]
pub struct AuraView {
    enabled: bool,
    loaded: bool,
    port: u16,
    lan: bool,
    password: bool,
    running: bool,
    address: Option<String>,
    clients: usize,
    error: Option<String>,
}

fn with<T>(app: &AppHandle, f: impl FnOnce(&mut AuraState) -> T) -> Option<T> {
    let state = app.try_state::<Shared>()?;
    let mut s = state.lock().ok()?;
    Some(f(&mut s))
}

fn emit(app: &AppHandle, kind: &str, intent: u32, data: Value) {
    with(app, |s| {
        if let Some(server) = &s.server {
            server.emit(kind, intent, data);
        }
    });
}

// [APP-228]
pub fn view(app: &AppHandle) -> AuraView {
    let (config, loaded) = app
        .try_state::<Mutex<AppState>>()
        .and_then(|s| {
            s.lock()
                .ok()
                .map(|s| (s.aura_config(), s.is_loaded(MODULE)))
        })
        .unwrap_or_default();
    let (running, address, clients, error) = with(app, |s| {
        (
            s.server.is_some(),
            s.server.as_ref().map(|srv| srv.addr().to_string()),
            s.clients,
            s.error.clone(),
        )
    })
    .unwrap_or_default();
    AuraView {
        enabled: config.enabled,
        loaded,
        port: config.port,
        lan: config.lan,
        password: lens_aura::Vault::get().ok().flatten().is_some(),
        running,
        address,
        clients,
        error,
    }
}

fn notify(app: &AppHandle) {
    let _ = app.emit(CHANNEL, view(app));
}

// [APP-229]
pub fn sync(app: &AppHandle) {
    let Some((config, loaded)) = app.try_state::<Mutex<AppState>>().and_then(|s| {
        s.lock()
            .ok()
            .map(|s| (s.aura_config(), s.is_loaded(MODULE)))
    }) else {
        return;
    };
    let password = lens_aura::Vault::get().ok().flatten();
    let wanted =
        (config.enabled && loaded).then_some((config.port, config.lan, password.is_some()));
    let current = with(app, |s| s.running).flatten();
    if wanted == current && (wanted.is_none() || with(app, |s| s.server.is_some()).unwrap_or(false))
    {
        return;
    }
    let old = with(app, |s| {
        s.running = None;
        s.clients = 0;
        s.error = None;
        s.server.take()
    })
    .flatten();
    if let Some(server) = old {
        tauri::async_runtime::block_on(server.shutdown());
    }
    let Some((port, lan, _)) = wanted else {
        notify(app);
        return;
    };
    if lan && password.is_none() {
        with(app, |s| {
            s.error =
                Some("un mot de passe est obligatoire pour ouvrir Aura au réseau local".to_owned());
        });
        notify(app);
        return;
    }
    let ip = if lan {
        IpAddr::V4(Ipv4Addr::UNSPECIFIED)
    } else {
        IpAddr::V4(Ipv4Addr::LOCALHOST)
    };
    let host = Arc::new(LensHost { app: app.clone() });
    let started = tauri::async_runtime::block_on(AuraServer::start(
        ServerConfig {
            addr: SocketAddr::new(ip, port),
            password,
        },
        host,
    ));
    with(app, |s| match started {
        Ok(server) => {
            s.server = Some(server);
            s.running = wanted;
        }
        Err(e) => s.error = Some(e.to_string()),
    });
    notify(app);
}

// [APP-230]
pub fn scenes_changed(app: &AppHandle, before: &SceneCollection, after: &SceneCollection) {
    let name = |c: &SceneCollection, id: u32| c.scene(id).map(|s| s.name.clone());
    for scene in &after.scenes {
        match before.scene(scene.id) {
            None => emit(
                app,
                "SceneCreated",
                intent::SCENES,
                json!({"sceneName": scene.name, "sceneUuid": scene.id.to_string(), "isGroup": false}),
            ),
            Some(old) if old.name != scene.name => emit(
                app,
                "SceneNameChanged",
                intent::SCENES,
                json!({"sceneUuid": scene.id.to_string(), "oldSceneName": old.name, "sceneName": scene.name}),
            ),
            Some(_) => {}
        }
    }
    for scene in &before.scenes {
        if after.scene(scene.id).is_none() {
            emit(
                app,
                "SceneRemoved",
                intent::SCENES,
                json!({"sceneName": scene.name, "sceneUuid": scene.id.to_string(), "isGroup": false}),
            );
        }
    }
    let order = |c: &SceneCollection| {
        c.scenes
            .iter()
            .map(|s| (s.id, s.name.clone()))
            .collect::<Vec<_>>()
    };
    if order(before) != order(after) {
        emit(
            app,
            "SceneListChanged",
            intent::SCENES,
            json!({"scenes": scene_list(after)}),
        );
    }
    if before.active != after.active
        && let Some(n) = name(after, after.active)
    {
        emit(
            app,
            "CurrentProgramSceneChanged",
            intent::SCENES,
            json!({"sceneName": n, "sceneUuid": after.active.to_string()}),
        );
    }
    if after.studio
        && before.preview != after.preview
        && let Some(n) = name(after, after.preview)
    {
        emit(
            app,
            "CurrentPreviewSceneChanged",
            intent::SCENES,
            json!({"sceneName": n, "sceneUuid": after.preview.to_string()}),
        );
    }
    if before.studio != after.studio {
        emit(
            app,
            "StudioModeStateChanged",
            intent::UI,
            json!({"studioModeEnabled": after.studio}),
        );
    }
    let sources = |c: &SceneCollection| {
        c.sources
            .iter()
            .map(|s| (s.id, s.name.clone()))
            .collect::<Vec<_>>()
    };
    if sources(before) != sources(after) {
        for src in &after.sources {
            match before.source(src.id) {
                None => emit(
                    app,
                    "InputCreated",
                    intent::INPUTS,
                    json!({"inputName": src.name, "inputUuid": format!("source-{}", src.id),
                           "inputKind": source_kind(&src.kind), "unversionedInputKind": source_kind(&src.kind)}),
                ),
                Some(old) if old.name != src.name => emit(
                    app,
                    "InputNameChanged",
                    intent::INPUTS,
                    json!({"inputUuid": format!("source-{}", src.id), "oldInputName": old.name, "inputName": src.name}),
                ),
                Some(_) => {}
            }
        }
        for src in &before.sources {
            if after.source(src.id).is_none() {
                emit(
                    app,
                    "InputRemoved",
                    intent::INPUTS,
                    json!({"inputName": src.name, "inputUuid": format!("source-{}", src.id)}),
                );
            }
        }
    }
}

// [APP-231]
pub fn audio_changed(app: &AppHandle, audio: &AudioView) {
    let now: Vec<(String, String, u8, bool)> = audio
        .strips
        .iter()
        .map(|s| (s.id.clone(), s.name.clone(), s.fader, s.muted))
        .collect();
    let Some(before) = with(app, |s| std::mem::replace(&mut s.audio, now.clone())) else {
        return;
    };
    for (id, name, fader, muted) in &now {
        match before.iter().find(|b| &b.0 == id) {
            None => emit(
                app,
                "InputCreated",
                intent::INPUTS,
                json!({"inputName": name, "inputUuid": id, "inputKind": audio_kind(audio, id),
                       "unversionedInputKind": audio_kind(audio, id)}),
            ),
            Some(old) => {
                if &old.1 != name {
                    emit(
                        app,
                        "InputNameChanged",
                        intent::INPUTS,
                        json!({"inputUuid": id, "oldInputName": old.1, "inputName": name}),
                    );
                }
                if old.3 != *muted {
                    emit(
                        app,
                        "InputMuteStateChanged",
                        intent::INPUTS,
                        json!({"inputName": name, "inputUuid": id, "inputMuted": muted}),
                    );
                }
                if old.2 != *fader {
                    let db = lens_audio::fader_to_db(*fader);
                    emit(
                        app,
                        "InputVolumeChanged",
                        intent::INPUTS,
                        json!({"inputName": name, "inputUuid": id,
                               "inputVolumeMul": mul_of(db), "inputVolumeDb": db_json(db)}),
                    );
                }
            }
        }
    }
    for (id, name, _, _) in &before {
        if !now.iter().any(|n| &n.0 == id) {
            emit(
                app,
                "InputRemoved",
                intent::INPUTS,
                json!({"inputName": name, "inputUuid": id}),
            );
        }
    }
}

fn state_name(active: bool) -> &'static str {
    if active {
        "OBS_WEBSOCKET_OUTPUT_STARTED"
    } else {
        "OBS_WEBSOCKET_OUTPUT_STOPPED"
    }
}

// [APP-232]
pub fn outputs_changed(app: &AppHandle, status: &OutputStatus) {
    let now = (status.streaming, status.recording);
    let Some(before) = with(app, |s| {
        s.status = Some(status.clone());
        s.outputs.replace(now)
    }) else {
        return;
    };
    let before = before.unwrap_or((false, false));
    if before.0 != now.0 {
        emit(
            app,
            "StreamStateChanged",
            intent::OUTPUTS,
            json!({"outputActive": now.0, "outputState": state_name(now.0)}),
        );
    }
    if before.1 != now.1 {
        emit(
            app,
            "RecordStateChanged",
            intent::OUTPUTS,
            json!({"outputActive": now.1, "outputState": state_name(now.1), "outputPath": Value::Null}),
        );
    }
}

// [APP-240]
// [APP-260]
pub fn record_paused(app: &AppHandle, paused: bool) {
    let state = if paused {
        "OBS_WEBSOCKET_OUTPUT_PAUSED"
    } else {
        "OBS_WEBSOCKET_OUTPUT_RESUMED"
    };
    emit(
        app,
        "RecordStateChanged",
        intent::OUTPUTS,
        json!({"outputActive": true, "outputState": state, "outputPath": Value::Null}),
    );
}

pub fn replay_changed(app: &AppHandle, active: bool) {
    emit(
        app,
        "ReplayBufferStateChanged",
        intent::OUTPUTS,
        json!({"outputActive": active, "outputState": state_name(active)}),
    );
}

pub fn replay_saved(app: &AppHandle, path: &str) {
    with(app, |s| s.last_replay = Some(path.to_owned()));
    emit(
        app,
        "ReplayBufferSaved",
        intent::OUTPUTS,
        json!({"savedReplayPath": path}),
    );
}

pub fn clients_changed(app: &AppHandle, count: usize) {
    with(app, |s| s.clients = count);
    notify(app);
}

fn scene_list(c: &SceneCollection) -> Vec<Value> {
    let count = c.scenes.len();
    c.scenes
        .iter()
        .enumerate()
        .rev()
        .map(|(i, s)| {
            json!({"sceneName": s.name, "sceneUuid": s.id.to_string(), "sceneIndex": count - 1 - i})
        })
        .collect()
}

fn source_kind(kind: &SourceKind) -> String {
    let tag = serde_json::to_value(kind)
        .ok()
        .and_then(|v| v.get("type").and_then(Value::as_str).map(str::to_owned))
        .unwrap_or_else(|| "source".to_owned());
    format!("lens_{tag}")
}

fn audio_kind(audio: &AudioView, id: &str) -> &'static str {
    let role = audio
        .strips
        .iter()
        .find(|s| s.id == id)
        .map(|s| s.role)
        .unwrap_or("mic");
    let output = matches!(role, "desktop" | "app" | "aura");
    match (cfg!(windows), output) {
        (true, false) => "wasapi_input_capture",
        (true, true) => "wasapi_output_capture",
        (false, false) => "pulse_input_capture",
        (false, true) => "pulse_output_capture",
    }
}

fn mul_of(db: f32) -> f64 {
    if db.is_finite() {
        f64::from(lens_audio::db_to_gain(db))
    } else {
        0.0
    }
}

fn db_json(db: f32) -> f64 {
    if db.is_finite() {
        f64::from(db)
    } else {
        -100.0
    }
}

fn fail(code: Status, message: impl Into<String>) -> Failure {
    (code, message.into())
}

fn field<'a>(data: &'a Value, key: &str) -> Result<&'a str, Failure> {
    data[key]
        .as_str()
        .filter(|s| !s.is_empty())
        .ok_or_else(|| fail(Status::MissingRequestField, format!("champ {key} manquant")))
}

// [APP-233]
struct LensHost {
    app: AppHandle,
}

const REQUESTS: &[&str] = &[
    "GetVersion",
    "GetStats",
    "GetSceneList",
    "GetCurrentProgramScene",
    "SetCurrentProgramScene",
    "GetCurrentPreviewScene",
    "SetCurrentPreviewScene",
    "GetStudioModeEnabled",
    "SetStudioModeEnabled",
    "TriggerStudioModeTransition",
    "GetStreamStatus",
    "StartStream",
    "StopStream",
    "ToggleStream",
    "GetRecordStatus",
    "StartRecord",
    "StopRecord",
    "ToggleRecord",
    "ToggleRecordPause",
    "PauseRecord",
    "ResumeRecord",
    "GetInputList",
    "GetInputMute",
    "SetInputMute",
    "ToggleInputMute",
    "GetInputVolume",
    "SetInputVolume",
    "GetInputSettings",
    "SetInputSettings",
    "SaveSourceScreenshot",
    "GetSourceScreenshot",
    "GetReplayBufferStatus",
    "StartReplayBuffer",
    "StopReplayBuffer",
    "ToggleReplayBuffer",
    "SaveReplayBuffer",
    "GetLastReplayBufferReplay",
];

impl Host for LensHost {
    fn request(&self, kind: &str, data: &Value) -> Result<Value, Failure> {
        let app = &self.app;
        match kind {
            "GetStats" => Ok(stats(app)),
            "GetSceneList" => {
                let c = scenes(app)?;
                Ok(json!({
                    "currentProgramSceneName": c.scene(c.active).map(|s| s.name.clone()),
                    "currentProgramSceneUuid": c.active.to_string(),
                    "currentPreviewSceneName": c.studio.then(|| c.scene(c.preview).map(|s| s.name.clone())).flatten(),
                    "currentPreviewSceneUuid": c.studio.then(|| c.preview.to_string()),
                    "scenes": scene_list(&c),
                }))
            }
            "GetCurrentProgramScene" => {
                let c = scenes(app)?;
                let name = c.scene(c.active).map(|s| s.name.clone());
                Ok(json!({"sceneName": name, "sceneUuid": c.active.to_string(),
                          "currentProgramSceneName": name, "currentProgramSceneUuid": c.active.to_string()}))
            }
            "SetCurrentProgramScene" => {
                let scene = find_scene(app, data)?;
                apply(app, SceneOp::SetActive { scene })
            }
            "GetCurrentPreviewScene" => {
                let c = scenes(app)?;
                if !c.studio {
                    return Err(fail(
                        Status::InvalidResourceState,
                        "le mode studio est désactivé",
                    ));
                }
                let name = c.scene(c.preview).map(|s| s.name.clone());
                Ok(
                    json!({"sceneName": name, "sceneUuid": c.preview.to_string(),
                          "currentPreviewSceneName": name, "currentPreviewSceneUuid": c.preview.to_string()}),
                )
            }
            "SetCurrentPreviewScene" => {
                if !scenes(app)?.studio {
                    return Err(fail(
                        Status::InvalidResourceState,
                        "le mode studio est désactivé",
                    ));
                }
                let scene = find_scene(app, data)?;
                apply(app, SceneOp::SetPreview { scene })
            }
            "GetStudioModeEnabled" => Ok(json!({"studioModeEnabled": scenes(app)?.studio})),
            "SetStudioModeEnabled" => {
                let on = data["studioModeEnabled"].as_bool().ok_or_else(|| {
                    fail(
                        Status::MissingRequestField,
                        "champ studioModeEnabled manquant",
                    )
                })?;
                apply(app, SceneOp::SetStudio { on })
            }
            "TriggerStudioModeTransition" => {
                if !scenes(app)?.studio {
                    return Err(fail(
                        Status::InvalidResourceState,
                        "le mode studio est désactivé",
                    ));
                }
                apply(app, SceneOp::TakePreview)
            }
            "GetStreamStatus" => {
                let s = last_status(app);
                let ms = s.as_ref().map(|s| s.uptime_s * 1000).unwrap_or(0);
                Ok(json!({
                    "outputActive": s.as_ref().is_some_and(|s| s.streaming),
                    "outputReconnecting": false,
                    "outputTimecode": timecode(ms),
                    "outputDuration": ms,
                    "outputCongestion": s.as_ref().map(|s| f64::from(s.cong_pct) / 100.0).unwrap_or(0.0),
                    "outputBytes": 0,
                    "outputSkippedFrames": 0,
                    "outputTotalFrames": 0,
                }))
            }
            "StartStream" | "StopStream" | "ToggleStream" => {
                let on = crate::output::live_state(app).0;
                let start = match kind {
                    "StartStream" if on => {
                        return Err(fail(Status::OutputRunning, "le stream est déjà lancé"));
                    }
                    "StopStream" if !on => {
                        return Err(fail(Status::OutputNotRunning, "aucun stream en cours"));
                    }
                    "StartStream" => true,
                    "StopStream" => false,
                    _ => !on,
                };
                let app = app.clone();
                let result = if start {
                    tauri::async_runtime::block_on(crate::output::output_start_stream(app))
                } else {
                    tauri::async_runtime::block_on(crate::output::output_stop_stream(app))
                };
                result.map_err(|e| fail(Status::RequestProcessingFailed, e))?;
                Ok(if kind == "ToggleStream" {
                    json!({"outputActive": start})
                } else {
                    Value::Null
                })
            }
            "GetRecordStatus" => {
                let s = last_status(app);
                let ms = s.as_ref().map(|s| s.record_uptime_s * 1000).unwrap_or(0);
                Ok(json!({
                    "outputActive": s.as_ref().is_some_and(|s| s.recording),
                    "outputPaused": s.as_ref().is_some_and(|s| s.record_paused),
                    "outputTimecode": timecode(ms),
                    "outputDuration": ms,
                    "outputBytes": 0,
                }))
            }
            "StartRecord" | "StopRecord" | "ToggleRecord" => {
                let on = crate::output::live_state(app).1;
                let start = match kind {
                    "StartRecord" if on => {
                        return Err(fail(
                            Status::OutputRunning,
                            "l'enregistrement est déjà lancé",
                        ));
                    }
                    "StopRecord" if !on => {
                        return Err(fail(
                            Status::OutputNotRunning,
                            "aucun enregistrement en cours",
                        ));
                    }
                    "StartRecord" => true,
                    "StopRecord" => false,
                    _ => !on,
                };
                let app = app.clone();
                let result = if start {
                    tauri::async_runtime::block_on(crate::output::output_start_record(app))
                } else {
                    tauri::async_runtime::block_on(crate::output::output_stop_record(app))
                };
                result.map_err(|e| fail(Status::RequestProcessingFailed, e))?;
                Ok(if kind == "ToggleRecord" {
                    json!({"outputActive": start})
                } else {
                    Value::Null
                })
            }
            "ToggleRecordPause" | "PauseRecord" | "ResumeRecord" => {
                let Some(paused) = crate::output::record_paused(app) else {
                    return Err(fail(
                        Status::OutputNotRunning,
                        "aucun enregistrement en cours",
                    ));
                };
                let want = match kind {
                    "PauseRecord" if paused => {
                        return Err(fail(
                            Status::OutputPaused,
                            "l'enregistrement est déjà en pause",
                        ));
                    }
                    "ResumeRecord" if !paused => {
                        return Err(fail(
                            Status::OutputNotPaused,
                            "l'enregistrement n'est pas en pause",
                        ));
                    }
                    "PauseRecord" => true,
                    "ResumeRecord" => false,
                    _ => !paused,
                };
                tauri::async_runtime::block_on(crate::output::output_pause_record(
                    app.clone(),
                    want,
                ))
                .map_err(|e| fail(Status::RequestProcessingFailed, e))?;
                Ok(Value::Null)
            }
            "GetReplayBufferStatus" => Ok(json!({"outputActive": replaying(app)})),
            "StartReplayBuffer" | "StopReplayBuffer" | "ToggleReplayBuffer" => {
                let on = replaying(app);
                let start = match kind {
                    "StartReplayBuffer" if on => {
                        return Err(fail(Status::OutputRunning, "le replay est déjà lancé"));
                    }
                    "StopReplayBuffer" if !on => {
                        return Err(fail(Status::OutputNotRunning, "le replay n'est pas lancé"));
                    }
                    "StartReplayBuffer" => true,
                    "StopReplayBuffer" => false,
                    _ => !on,
                };
                let app = app.clone();
                let result = if start {
                    tauri::async_runtime::block_on(crate::output::output_start_replay(app))
                } else {
                    tauri::async_runtime::block_on(crate::output::output_stop_replay(app))
                };
                result.map_err(|e| fail(Status::RequestProcessingFailed, e))?;
                Ok(if kind == "ToggleReplayBuffer" {
                    json!({"outputActive": start})
                } else {
                    Value::Null
                })
            }
            "SaveReplayBuffer" => {
                if !replaying(app) {
                    return Err(fail(Status::OutputNotRunning, "le replay n'est pas lancé"));
                }
                tauri::async_runtime::block_on(crate::output::output_save_replay(app.clone()))
                    .map_err(|e| fail(Status::RequestProcessingFailed, e))?;
                Ok(Value::Null)
            }
            "GetLastReplayBufferReplay" => {
                let path = with(app, |s| s.last_replay.clone()).flatten();
                path.map(|p| json!({"savedReplayPath": p}))
                    .ok_or_else(|| fail(Status::ResourceNotFound, "aucun replay enregistré"))
            }
            "GetInputList" => input_list(app, data["inputKind"].as_str()),
            "GetInputMute" => {
                let strip = find_strip(app, data)?;
                Ok(json!({"inputMuted": strip.muted}))
            }
            "SetInputMute" | "ToggleInputMute" => {
                let strip = find_strip(app, data)?;
                let muted = if kind == "ToggleInputMute" {
                    !strip.muted
                } else {
                    data["inputMuted"].as_bool().ok_or_else(|| {
                        fail(Status::MissingRequestField, "champ inputMuted manquant")
                    })?
                };
                crate::audio::update(app, &strip.id, |s| {
                    s.muted = muted;
                    Ok(())
                })
                .map_err(|e| fail(Status::RequestProcessingFailed, e))?;
                Ok(if kind == "ToggleInputMute" {
                    json!({"inputMuted": muted})
                } else {
                    Value::Null
                })
            }
            "GetInputVolume" => {
                let strip = find_strip(app, data)?;
                let db = lens_audio::fader_to_db(strip.fader);
                Ok(json!({"inputVolumeMul": mul_of(db), "inputVolumeDb": db_json(db)}))
            }
            "SetInputVolume" => {
                let strip = find_strip(app, data)?;
                let db = match (
                    data["inputVolumeMul"].as_f64(),
                    data["inputVolumeDb"].as_f64(),
                ) {
                    (Some(m), _) if (0.0..=20.0).contains(&m) => {
                        if m <= 0.0 {
                            f32::NEG_INFINITY
                        } else {
                            lens_audio::gain_to_db(m as f32)
                        }
                    }
                    (None, Some(d)) if (-100.0..=26.0).contains(&d) => d as f32,
                    (None, None) => {
                        return Err(fail(
                            Status::MissingRequestField,
                            "inputVolumeMul ou inputVolumeDb attendu",
                        ));
                    }
                    _ => return Err(fail(Status::InvalidRequestField, "volume hors limites")),
                };
                let fader = lens_audio::db_to_fader(db);
                crate::audio::update(app, &strip.id, |s| {
                    s.fader = fader.min(lens_audio::FADER_MAX);
                    Ok(())
                })
                .map_err(|e| fail(Status::RequestProcessingFailed, e))?;
                Ok(Value::Null)
            }
            "GetInputSettings" => {
                let (_, kind) = find_source(app, data)?;
                let settings = match &kind {
                    SourceKind::Text { text, size, color } => {
                        json!({"text": text, "size": size, "color": color})
                    }
                    other => serde_json::to_value(other).unwrap_or(Value::Null),
                };
                Ok(json!({"inputSettings": settings, "inputKind": source_kind(&kind)}))
            }
            "SetInputSettings" => {
                let (source, kind) = find_source(app, data)?;
                let SourceKind::Text { text, size, color } = kind else {
                    return Err(fail(
                        Status::InvalidResourceState,
                        "seules les sources Texte se règlent par Aura pour l'instant",
                    ));
                };
                let s = &data["inputSettings"];
                if !s.is_object() {
                    return Err(fail(
                        Status::MissingRequestField,
                        "champ inputSettings manquant",
                    ));
                }
                let text = s["text"]
                    .as_str()
                    .map(|t| t.chars().take(4000).collect())
                    .unwrap_or(text);
                let size = s["size"]
                    .as_u64()
                    .map(|v| v.clamp(6, 400) as u32)
                    .unwrap_or(size);
                let color = s["color"].as_str().map(str::to_owned).unwrap_or(color);
                apply(
                    app,
                    SceneOp::SetSourceKind {
                        source,
                        kind: SourceKind::Text { text, size, color },
                    },
                )
            }
            "SaveSourceScreenshot" => {
                let scene = screenshot_scene(app, data)?;
                let path =
                    screenshot_path(field(data, "imageFilePath")?, data["imageFormat"].as_str())?;
                crate::scenes::shoot(app, scene, path)
                    .map_err(|e| fail(Status::RequestProcessingFailed, e))?;
                Ok(Value::Null)
            }
            "GetSourceScreenshot" => {
                let scene = screenshot_scene(app, data)?;
                let format = match data["imageFormat"].as_str().unwrap_or("png") {
                    "png" => "png",
                    "jpg" | "jpeg" => "jpg",
                    _ => {
                        return Err(fail(
                            Status::InvalidRequestField,
                            "format png ou jpg attendu",
                        ));
                    }
                };
                let path =
                    std::env::temp_dir().join(format!("lens-aura-{}.{format}", std::process::id()));
                crate::scenes::shoot(app, scene, path.clone())
                    .map_err(|e| fail(Status::RequestProcessingFailed, e))?;
                let bytes = std::fs::read(&path)
                    .map_err(|e| fail(Status::RequestProcessingFailed, e.to_string()))?;
                let _ = std::fs::remove_file(&path);
                let mime = if format == "png" {
                    "image/png"
                } else {
                    "image/jpeg"
                };
                Ok(
                    json!({"imageData": format!("data:{mime};base64,{}", lens_aura::base64(&bytes))}),
                )
            }
            _ => Err(fail(
                Status::UnknownRequestType,
                format!("requête {kind} inconnue de LENS"),
            )),
        }
    }

    fn requests(&self) -> Vec<&'static str> {
        REQUESTS.to_vec()
    }

    fn platform(&self) -> Value {
        json!(format!("Black-Lab LENS {}", env!("CARGO_PKG_VERSION")))
    }

    fn clients_changed(&self, count: usize) {
        clients_changed(&self.app, count);
    }
}

fn scenes(app: &AppHandle) -> Result<SceneCollection, Failure> {
    app.try_state::<Mutex<AppState>>()
        .and_then(|s| s.lock().ok().map(|s| s.scenes()))
        .ok_or_else(|| fail(Status::NotReady, "état interne indisponible"))
}

fn apply(app: &AppHandle, op: SceneOp) -> Result<Value, Failure> {
    crate::scenes::apply(app, op)
        .map(|_| Value::Null)
        .map_err(|e| fail(Status::RequestProcessingFailed, e))
}

fn find_scene(app: &AppHandle, data: &Value) -> Result<u32, Failure> {
    let c = scenes(app)?;
    let by_uuid = data["sceneUuid"]
        .as_str()
        .and_then(|u| u.parse::<u32>().ok());
    let by_name = data["sceneName"].as_str();
    if by_uuid.is_none() && by_name.is_none() {
        return Err(fail(
            Status::MissingRequestField,
            "sceneName ou sceneUuid attendu",
        ));
    }
    c.scenes
        .iter()
        .find(|s| Some(s.id) == by_uuid || Some(s.name.as_str()) == by_name)
        .map(|s| s.id)
        .ok_or_else(|| fail(Status::ResourceNotFound, "scène introuvable"))
}

fn screenshot_scene(app: &AppHandle, data: &Value) -> Result<u32, Failure> {
    let c = scenes(app)?;
    let by_uuid = data["sourceUuid"]
        .as_str()
        .and_then(|u| u.parse::<u32>().ok());
    let by_name = data["sourceName"].as_str();
    c.scenes
        .iter()
        .find(|s| Some(s.id) == by_uuid || Some(s.name.as_str()) == by_name)
        .map(|s| s.id)
        .ok_or_else(|| {
            fail(
                Status::ResourceNotFound,
                "LENS capture seulement des scènes : scène introuvable",
            )
        })
}

// [APP-234]
fn screenshot_path(raw: &str, format: Option<&str>) -> Result<PathBuf, Failure> {
    let path = Path::new(raw);
    if !path.is_absolute() {
        return Err(fail(Status::InvalidRequestField, "chemin absolu attendu"));
    }
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .map(str::to_ascii_lowercase)
        .unwrap_or_default();
    if !matches!(ext.as_str(), "png" | "jpg" | "jpeg") {
        return Err(fail(
            Status::InvalidRequestField,
            "extension .png, .jpg ou .jpeg attendue",
        ));
    }
    if let Some(f) = format
        && !(f == ext || (f == "jpg" && ext == "jpeg") || (f == "jpeg" && ext == "jpg"))
    {
        return Err(fail(
            Status::InvalidRequestField,
            "imageFormat ne correspond pas à l'extension",
        ));
    }
    if path.exists() {
        return Err(fail(
            Status::InvalidResourceState,
            "le fichier existe déjà : LENS n'écrase rien",
        ));
    }
    if !path.parent().is_some_and(Path::is_dir) {
        return Err(fail(Status::ResourceNotFound, "dossier introuvable"));
    }
    Ok(path.to_path_buf())
}

fn find_source(app: &AppHandle, data: &Value) -> Result<(u32, SourceKind), Failure> {
    let c = scenes(app)?;
    let by_uuid = data["inputUuid"]
        .as_str()
        .and_then(|u| u.strip_prefix("source-"))
        .and_then(|u| u.parse::<u32>().ok());
    let by_name = data["inputName"].as_str();
    if by_uuid.is_none() && by_name.is_none() {
        return Err(fail(
            Status::MissingRequestField,
            "inputName ou inputUuid attendu",
        ));
    }
    c.sources
        .iter()
        .find(|s| Some(s.id) == by_uuid || Some(s.name.as_str()) == by_name)
        .map(|s| (s.id, s.kind.clone()))
        .ok_or_else(|| fail(Status::ResourceNotFound, "source introuvable"))
}

fn find_strip(app: &AppHandle, data: &Value) -> Result<StripView, Failure> {
    let audio = crate::audio::view(app).map_err(|e| fail(Status::NotReady, e))?;
    let by_uuid = data["inputUuid"].as_str();
    let by_name = data["inputName"].as_str();
    if by_uuid.is_none() && by_name.is_none() {
        return Err(fail(
            Status::MissingRequestField,
            "inputName ou inputUuid attendu",
        ));
    }
    audio
        .strips
        .into_iter()
        .find(|s| Some(s.id.as_str()) == by_uuid || Some(s.name.as_str()) == by_name)
        .ok_or_else(|| fail(Status::ResourceNotFound, "entrée audio introuvable"))
}

fn input_list(app: &AppHandle, only: Option<&str>) -> Result<Value, Failure> {
    let audio = crate::audio::view(app).map_err(|e| fail(Status::NotReady, e))?;
    let c = scenes(app)?;
    let mut inputs: Vec<Value> = audio
        .strips
        .iter()
        .map(|s| {
            let kind = audio_kind(&audio, &s.id);
            json!({"inputName": s.name, "inputUuid": s.id, "inputKind": kind, "unversionedInputKind": kind})
        })
        .collect();
    inputs.extend(c.sources.iter().map(|s| {
        let kind = source_kind(&s.kind);
        json!({"inputName": s.name, "inputUuid": format!("source-{}", s.id), "inputKind": kind, "unversionedInputKind": kind})
    }));
    if let Some(k) = only {
        inputs.retain(|i| i["inputKind"] == k);
    }
    Ok(json!({"inputs": inputs}))
}

fn replaying(app: &AppHandle) -> bool {
    crate::output::live_state(app).2
}

fn last_status(app: &AppHandle) -> Option<OutputStatus> {
    with(app, |s| s.status.clone()).flatten()
}

fn stats(app: &AppHandle) -> Value {
    let load = app
        .try_state::<crate::sysmon::LastLoad>()
        .and_then(|l| l.0.lock().ok().and_then(|l| l.clone()));
    let status = last_status(app);
    json!({
        "cpuUsage": load.as_ref().map(|l| l.cpu_pct).unwrap_or(0.0),
        "memoryUsage": load.as_ref().map(|l| l.ram_mb).unwrap_or(0),
        "activeFps": status.as_ref().map(|s| s.fps).unwrap_or(0.0),
        "averageFrameRenderTime": load.as_ref().and_then(|l| l.render_ms).unwrap_or(0.0),
        "renderSkippedFrames": load.as_ref().map(|l| l.repeated).unwrap_or(0),
        "outputSkippedFrames": 0,
        "outputTotalFrames": 0,
        "webSocketSessionIncomingMessages": 0,
        "webSocketSessionOutgoingMessages": 0,
    })
}

fn timecode(ms: u64) -> String {
    let s = ms / 1000;
    format!(
        "{:02}:{:02}:{:02}.{:03}",
        s / 3600,
        (s / 60) % 60,
        s % 60,
        ms % 1000
    )
}

// [APP-235]
#[tauri::command]
pub fn aura_state(app: AppHandle) -> AuraView {
    view(&app)
}

#[tauri::command]
pub fn aura_save(app: AppHandle, enabled: bool, port: u16, lan: bool) -> Result<AuraView, String> {
    if port < 1024 {
        return Err("port entre 1024 et 65535".to_owned());
    }
    app.state::<Mutex<AppState>>()
        .lock()
        .map_err(|_| "état interne indisponible".to_owned())?
        .set_aura_config(lens_core::AuraConfig { enabled, port, lan })?;
    sync(&app);
    Ok(view(&app))
}

#[tauri::command]
pub fn aura_set_password(app: AppHandle, password: String) -> Result<AuraView, String> {
    let password = password.trim();
    if password.chars().count() < 8 {
        return Err("8 caractères au moins".to_owned());
    }
    lens_aura::Vault::set(password).map_err(|e| e.to_string())?;
    with(&app, |s| s.running = None);
    sync(&app);
    Ok(view(&app))
}

#[tauri::command]
pub fn aura_clear_password(app: AppHandle) -> Result<AuraView, String> {
    lens_aura::Vault::delete().map_err(|e| e.to_string())?;
    with(&app, |s| s.running = None);
    sync(&app);
    Ok(view(&app))
}

#[tauri::command]
pub fn aura_generate_password() -> Result<String, String> {
    lens_aura::random_password().map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chemin_de_capture_controle() {
        let dir = std::env::temp_dir();
        let ok = dir.join("lens-aura-test-capture.png");
        let _ = std::fs::remove_file(&ok);
        assert!(screenshot_path(ok.to_str().unwrap(), Some("png")).is_ok());
        assert!(screenshot_path("relatif.png", None).is_err());
        assert!(screenshot_path(dir.join("x.exe").to_str().unwrap(), None).is_err());
        assert!(screenshot_path(dir.join("x.png").to_str().unwrap(), Some("jpg")).is_err());
        assert!(screenshot_path(dir.join("absent/x.png").to_str().unwrap(), None).is_err());
        let exists = dir.join("lens-aura-test-existe.png");
        std::fs::write(&exists, b"x").unwrap();
        assert!(screenshot_path(exists.to_str().unwrap(), None).is_err());
        let _ = std::fs::remove_file(&exists);
        assert_eq!(timecode(3_723_045), "01:02:03.045");
    }
}
