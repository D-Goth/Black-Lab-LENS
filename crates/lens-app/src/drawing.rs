use std::sync::Mutex;

use lens_core::{Drawing, Stroke};
use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager, State};

use crate::state::AppState;

pub const MODULE: &str = "surface-dessin";
const CHANNEL: &str = "lens://drawing";

// [APP-262]
#[derive(Default)]
pub struct DrawingState(Mutex<Drawing>);

#[derive(Serialize)]
pub struct DrawingView {
    loaded: bool,
    strokes: Vec<Stroke>,
    version: u64,
}

fn loaded(app: &AppHandle) -> bool {
    app.try_state::<Mutex<AppState>>()
        .and_then(|s| s.lock().ok().map(|s| s.is_loaded(MODULE)))
        .unwrap_or(false)
}

fn view(app: &AppHandle, d: &Drawing) -> DrawingView {
    DrawingView {
        loaded: loaded(app),
        strokes: d.strokes.clone(),
        version: d.version,
    }
}

// [APP-263]
fn change<T>(
    app: &AppHandle,
    state: &DrawingState,
    f: impl FnOnce(&mut Drawing) -> Result<T, String>,
) -> Result<DrawingView, String> {
    if !loaded(app) {
        return Err("Surface de dessin déchargée : à charger dans le Catalogue".to_owned());
    }
    let out = {
        let mut d = state
            .0
            .lock()
            .map_err(|_| "dessin indisponible".to_owned())?;
        let before = d.version;
        f(&mut d)?;
        (d.version != before).then(|| view(app, &d))
    };
    match out {
        Some(v) => {
            let _ = app.emit(CHANNEL, v.version);
            Ok(v)
        }
        None => drawing_state(app.clone(), app.state()),
    }
}

// [APP-264]
pub fn snapshot(app: &AppHandle, last: u64) -> Option<(u64, Vec<Stroke>)> {
    let state = app.try_state::<DrawingState>()?;
    let d = state.0.lock().ok()?;
    let version = if loaded(app) { d.version } else { 0 };
    if version == last {
        return None;
    }
    let strokes = if version == 0 {
        Vec::new()
    } else {
        d.strokes.clone()
    };
    Some((version, strokes))
}

// [APP-265]
pub fn sync(app: &AppHandle) {
    if loaded(app) {
        return;
    }
    let Some(state) = app.try_state::<DrawingState>() else {
        return;
    };
    let cleared = state.0.lock().map(|mut d| d.clear()).unwrap_or(false);
    if cleared {
        let _ = app.emit(CHANNEL, 0u64);
    }
}

// [APP-266]
#[tauri::command]
pub fn drawing_state(
    app: AppHandle,
    state: State<'_, DrawingState>,
) -> Result<DrawingView, String> {
    let d = state
        .0
        .lock()
        .map_err(|_| "dessin indisponible".to_owned())?;
    Ok(view(&app, &d))
}

#[tauri::command]
pub fn drawing_add(
    app: AppHandle,
    state: State<'_, DrawingState>,
    stroke: Stroke,
) -> Result<DrawingView, String> {
    change(&app, &state, |d| d.add(stroke).map_err(|e| e.to_string()))
}

#[tauri::command]
pub fn drawing_undo(app: AppHandle, state: State<'_, DrawingState>) -> Result<DrawingView, String> {
    change(&app, &state, |d| Ok(d.undo()))
}

#[tauri::command]
pub fn drawing_clear(
    app: AppHandle,
    state: State<'_, DrawingState>,
) -> Result<DrawingView, String> {
    change(&app, &state, |d| Ok(d.clear()))
}

#[tauri::command]
pub fn drawing_erase(
    app: AppHandle,
    state: State<'_, DrawingState>,
    x: f32,
    y: f32,
    radius: f32,
) -> Result<DrawingView, String> {
    if !x.is_finite() || !y.is_finite() || !radius.is_finite() {
        return Err("position invalide".to_owned());
    }
    change(&app, &state, |d| Ok(d.erase_at([x, y], radius)))
}

pub fn clear_from_hotkey(app: &AppHandle) -> Result<String, String> {
    let state = app
        .try_state::<DrawingState>()
        .ok_or_else(|| "dessin indisponible".to_owned())?;
    change(app, &state, |d| Ok(d.clear())).map(|_| "Dessin effacé".to_owned())
}
