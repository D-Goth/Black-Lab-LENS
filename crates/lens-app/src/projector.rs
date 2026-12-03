use std::sync::atomic::{AtomicU32, AtomicUsize, Ordering};

use serde::Serialize;
use tauri::{AppHandle, Manager, WebviewUrl, WebviewWindowBuilder, WindowEvent};

// [APP-192]
#[derive(Default)]
pub struct Views {
    multiview: AtomicUsize,
    counter: AtomicU32,
}

impl Views {
    pub fn multiview_open(&self) -> bool {
        self.multiview.load(Ordering::Relaxed) > 0
    }
}

pub fn view_title(kind: &str) -> Option<&'static str> {
    match kind {
        "program" => Some("Projecteur — Programme"),
        "preview" => Some("Projecteur — Aperçu studio"),
        "multiview" => Some("Multiview"),
        _ => None,
    }
}

// [APP-193]
#[derive(Debug, Serialize)]
pub struct MonitorView {
    index: usize,
    label: String,
}

#[tauri::command]
pub fn projector_monitors(app: AppHandle) -> Vec<MonitorView> {
    app.available_monitors()
        .unwrap_or_default()
        .iter()
        .enumerate()
        .map(|(index, m)| {
            let size = m.size();
            MonitorView {
                index,
                label: format!("Écran {} ({}×{})", index + 1, size.width, size.height),
            }
        })
        .collect()
}

// [APP-194]
#[tauri::command]
pub fn projector_open(app: AppHandle, kind: String, monitor: Option<usize>) -> Result<(), String> {
    let title = view_title(&kind).ok_or("vue inconnue")?;
    let views = app.state::<Views>();
    let n = views.counter.fetch_add(1, Ordering::Relaxed);
    let label = format!("projecteur-{kind}-{n}");
    let url = WebviewUrl::App(format!("projector.html?vue={kind}").into());
    let window = WebviewWindowBuilder::new(&app, label, url)
        .title(title)
        .inner_size(960.0, 540.0)
        .min_inner_size(320.0, 180.0)
        .build()
        .map_err(|e| e.to_string())?;
    if let Some(index) = monitor {
        let monitors = app.available_monitors().map_err(|e| e.to_string())?;
        let target = monitors.get(index).ok_or("écran introuvable")?;
        window
            .set_position(*target.position())
            .map_err(|e| e.to_string())?;
        window.set_fullscreen(true).map_err(|e| e.to_string())?;
    }
    if kind == "multiview" {
        views.multiview.fetch_add(1, Ordering::Relaxed);
        let handle = app.clone();
        window.on_window_event(move |event| {
            if let WindowEvent::Destroyed = event {
                let views = handle.state::<Views>();
                let mut current = views.multiview.load(Ordering::Relaxed);
                while current > 0 {
                    match views.multiview.compare_exchange_weak(
                        current,
                        current - 1,
                        Ordering::Relaxed,
                        Ordering::Relaxed,
                    ) {
                        Ok(_) => break,
                        Err(seen) => current = seen,
                    }
                }
            }
        });
    }
    Ok(())
}

// [APP-195]
#[tauri::command]
pub fn projector_fullscreen(window: tauri::Window, on: Option<bool>) -> Result<bool, String> {
    let on = match on {
        Some(on) => on,
        None => !window.is_fullscreen().map_err(|e| e.to_string())?,
    };
    window.set_fullscreen(on).map_err(|e| e.to_string())?;
    Ok(on)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn vues_connues() {
        assert!(view_title("program").is_some());
        assert!(view_title("multiview").is_some());
        assert!(view_title("../etc").is_none());
    }
}
