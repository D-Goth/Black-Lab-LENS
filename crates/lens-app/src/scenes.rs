use lens_core::{BlendMode, FilterKind, ScaleFilter, SceneCollection, SceneOp};
use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager, State};

use crate::state::AppState;

type Shared<'a> = State<'a, std::sync::Mutex<AppState>>;

const SOURCE_TYPES: [(&str, &str); 10] = [
    ("screen", "Capture d'écran"),
    ("window", "Capture de fenêtre"),
    ("webcam", "Webcam"),
    ("image", "Image"),
    ("media", "Média (vidéo, son)"),
    ("color", "Couleur"),
    ("text", "Texte"),
    ("gamebar", "Gamebar"),
    ("input-display", "Input Display"),
    ("chat-overlay", "Chat à l'écran"),
];

#[derive(Serialize)]
struct ParamView {
    key: &'static str,
    label: &'static str,
    min: f32,
    max: f32,
    default: f32,
    choices: &'static [&'static str],
}

#[derive(Serialize)]
struct FilterView {
    kind: FilterKind,
    label: &'static str,
    params: Vec<ParamView>,
}

// [APP-131]
#[derive(Serialize)]
pub struct SceneCatalog {
    source_types: Vec<(&'static str, &'static str)>,
    filters: Vec<FilterView>,
    blends: Vec<(BlendMode, &'static str)>,
    scale_filters: Vec<(ScaleFilter, &'static str)>,
}

// [APP-132]
#[tauri::command]
pub fn scenes_catalog() -> SceneCatalog {
    SceneCatalog {
        source_types: SOURCE_TYPES.to_vec(),
        filters: FilterKind::ALL
            .iter()
            .map(|&kind| FilterView {
                kind,
                label: kind.label(),
                params: kind
                    .params()
                    .iter()
                    .map(|p| ParamView {
                        key: p.key,
                        label: p.label,
                        min: p.min,
                        max: p.max,
                        default: p.default,
                        choices: p.choices,
                    })
                    .collect(),
            })
            .collect(),
        blends: vec![
            (BlendMode::Normal, "Normal"),
            (BlendMode::Additive, "Addition"),
            (BlendMode::Subtract, "Soustraction"),
            (BlendMode::Screen, "Superposition (écran)"),
            (BlendMode::Multiply, "Produit"),
            (BlendMode::Lighten, "Éclaircir"),
            (BlendMode::Darken, "Obscurcir"),
        ],
        scale_filters: vec![
            (ScaleFilter::Auto, "Automatique"),
            (ScaleFilter::Point, "Point (pixels nets)"),
            (ScaleFilter::Bilinear, "Bilinéaire"),
            (ScaleFilter::Bicubic, "Bicubique"),
            (ScaleFilter::Lanczos, "Lanczos"),
            (ScaleFilter::Area, "Zone"),
        ],
    }
}

// [APP-165]
#[tauri::command]
pub async fn pick_file(app: tauri::AppHandle, kind: String) -> Result<Option<String>, String> {
    use tauri_plugin_dialog::DialogExt;
    let (label, ext): (&str, &[&str]) = match kind.as_str() {
        "image" => ("Images", &["png", "jpg", "jpeg"]),
        "media" => (
            "Vidéos et sons",
            &[
                "mp4", "mkv", "webm", "mov", "avi", "mp3", "wav", "ogg", "flac", "gif",
            ],
        ),
        "exe" if cfg!(windows) => ("Applications", &["exe"]),
        "exe" => ("Applications", &[]),
        _ => return Err("type de fichier inconnu".to_owned()),
    };
    let mut dialog = app.dialog().file().set_title("Choisir un fichier");
    if !ext.is_empty() {
        dialog = dialog.add_filter(label, ext);
    }
    let picked = dialog.blocking_pick_file();
    let Some(path) = picked else {
        return Ok(None);
    };
    let path = path.into_path().map_err(|e| e.to_string())?;
    let text = path.to_string_lossy().into_owned();
    if text.chars().count() > 1024 || text.chars().any(char::is_control) {
        return Err("chemin trop long ou invalide".to_owned());
    }
    Ok(Some(text))
}

// [APP-133]
#[tauri::command]
pub fn scenes_state(shared: Shared<'_>) -> Result<SceneCollection, String> {
    let state = shared
        .lock()
        .map_err(|_| "état interne indisponible".to_owned())?;
    Ok(state.scenes())
}

// [APP-134]
#[tauri::command]
pub fn scenes_apply(app: AppHandle, op: SceneOp) -> Result<SceneCollection, String> {
    apply(&app, op)
}

// [APP-226]
pub fn apply(app: &AppHandle, op: SceneOp) -> Result<SceneCollection, String> {
    let (before, collection) = {
        let state = app.state::<std::sync::Mutex<AppState>>();
        let mut s = state
            .lock()
            .map_err(|_| "état interne indisponible".to_owned())?;
        let before = s.scenes();
        let after = s.apply_scene_op(op)?;
        (before, after)
    };
    let _ = app.emit("lens://scenes-changed", &collection);
    crate::aura::scenes_changed(app, &before, &collection);
    Ok(collection)
}

// [APP-183]
#[derive(Debug, Serialize)]
pub struct KeyChoice {
    id: &'static str,
    label: &'static str,
}

#[tauri::command]
pub fn input_keys(format: String, layout: String, pad: String) -> Vec<KeyChoice> {
    lens_input::targets(
        lens_input::Format::parse(&format),
        lens_input::Layout::parse(&layout),
        lens_input::PadStyle::parse(&pad),
    )
    .into_iter()
    .map(|(id, label)| KeyChoice { id, label })
    .collect()
}

// [APP-186]
#[derive(Debug, Serialize)]
pub struct CameraView {
    id: String,
    label: String,
}

#[tauri::command]
pub async fn video_devices(app: AppHandle) -> Result<Vec<CameraView>, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let Some(ffmpeg) = crate::output::ffmpeg_for(&app) else {
            return Vec::new();
        };
        lens_output::list_video_devices(&ffmpeg, lens_output::TargetOs::current())
            .into_iter()
            .map(|d| CameraView {
                id: d.id,
                label: d.label,
            })
            .collect()
    })
    .await
    .map_err(|e| e.to_string())
}

// [APP-204]
#[tauri::command]
pub async fn scene_screenshot(app: AppHandle, scene: Option<u32>) -> Result<String, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let collection = app
            .state::<std::sync::Mutex<AppState>>()
            .lock()
            .map_err(|_| "état interne indisponible".to_owned())?
            .scenes();
        let id = scene.unwrap_or(collection.active);
        let name = collection
            .scene(id)
            .map(|s| file_safe(&s.name))
            .ok_or("scène introuvable")?;
        let output = crate::output::config(&app)?;
        let dir = crate::output::output_dir(&app, &output)?;
        let path = dir.join(format!("LENS {name} {}.png", crate::output::utc_stamp()));
        shoot(&app, id, path).map(|p| p.display().to_string())
    })
    .await
    .map_err(|e| e.to_string())?
}

pub fn shoot(
    app: &AppHandle,
    scene: u32,
    path: std::path::PathBuf,
) -> Result<std::path::PathBuf, String> {
    let rx = app
        .state::<crate::program::SharedProgram>()
        .lock()
        .map_err(|_| "moteur indisponible".to_owned())?
        .request_shot(scene, path)?;
    rx.recv_timeout(std::time::Duration::from_secs(10))
        .map_err(|_| "la capture n'a pas abouti".to_owned())?
}

fn file_safe(name: &str) -> String {
    name.chars()
        .map(|c| {
            if c.is_control() || matches!(c, '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|') {
                '-'
            } else {
                c
            }
        })
        .collect::<String>()
        .trim()
        .trim_end_matches('.')
        .to_owned()
}

#[cfg(test)]
mod capture_tests {
    use super::file_safe;

    #[test]
    fn nom_de_fichier_sur() {
        assert_eq!(file_safe("Scène: 1/2?"), "Scène- 1-2-");
        assert_eq!(file_safe(" Pause. "), "Pause");
    }
}
