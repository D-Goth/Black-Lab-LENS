use lens_core::{BlendMode, FilterKind, ScaleFilter, SceneCollection, SceneOp};
use serde::Serialize;
use tauri::State;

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
pub fn scenes_apply(shared: Shared<'_>, op: SceneOp) -> Result<SceneCollection, String> {
    let mut state = shared
        .lock()
        .map_err(|_| "état interne indisponible".to_owned())?;
    state.apply_scene_op(op)
}
