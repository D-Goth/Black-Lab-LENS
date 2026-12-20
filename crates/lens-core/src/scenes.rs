use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::chat_style::{ChatStyle, GamebarStyle};
use crate::groups::{Group, GroupOp};

pub const MAX_NAME_CHARS: usize = 64;
pub const MAX_SCENES: usize = 200;
pub const MAX_ITEMS: usize = 200;
pub const MAX_FILTERS: usize = 32;
pub const CANVAS_W: f32 = 1920.0;
pub const CANVAS_H: f32 = 1080.0;

// [COR-21]
#[derive(Debug, Error, PartialEq, Eq)]
pub enum SceneError {
    #[error("nom vide ou invalide")]
    InvalidName,
    #[error("ce nom existe déjà")]
    DuplicateName,
    #[error("élément introuvable")]
    NotFound,
    #[error("il faut garder au moins une scène")]
    LastScene,
    #[error("limite atteinte")]
    Limit,
    #[error("valeur invalide : {0}")]
    InvalidValue(&'static str),
    #[error("cette source est verrouillée")]
    Locked,
    #[error("une scène ne peut pas se contenir elle-même")]
    Cycle,
}

pub const MAX_NESTING: usize = 8;

pub const MAX_KEY_GROUPS: usize = 6;
const MAX_GROUP_KEYS: usize = 128;

// [COR-44]
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct KeyGroup {
    pub color: String,
    pub keys: Vec<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct InputStyle {
    pub format: String,
    pub layout: String,
    pub accent: String,
    pub key_color: String,
    pub text_color: String,
    pub pad: String,
    pub hide_mouse: bool,
    pub groups: Vec<KeyGroup>,
}

impl InputStyle {
    pub fn validate(&self) -> Result<(), SceneError> {
        if !matches!(
            self.format.as_str(),
            "" | "arpg" | "moba" | "mmo" | "full" | "mouse" | "pad"
        ) {
            return Err(SceneError::InvalidValue("format"));
        }
        if !matches!(self.layout.as_str(), "" | "azerty" | "qwerty") {
            return Err(SceneError::InvalidValue("disposition"));
        }
        if !matches!(self.pad.as_str(), "" | "xbox" | "playstation" | "switch") {
            return Err(SceneError::InvalidValue("manette"));
        }
        if [&self.accent, &self.key_color, &self.text_color]
            .iter()
            .any(|c| !c.is_empty() && !is_hex_color(c))
        {
            return Err(SceneError::InvalidValue("couleur"));
        }
        if self.groups.len() > MAX_KEY_GROUPS {
            return Err(SceneError::InvalidValue("groupes"));
        }
        for g in &self.groups {
            if !is_hex_color(&g.color) || g.keys.len() > MAX_GROUP_KEYS {
                return Err(SceneError::InvalidValue("groupes"));
            }
            if g.keys.iter().any(|k| {
                k.is_empty() || k.len() > 24 || !k.chars().all(|c| c.is_ascii_alphanumeric())
            }) {
                return Err(SceneError::InvalidValue("touches"));
            }
        }
        Ok(())
    }
}

// [COR-22]
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum SourceKind {
    Screen {
        monitor: u32,
    },
    Window {
        title: String,
    },
    Webcam {
        device: String,
    },
    Image {
        path: String,
    },
    Media {
        path: String,
        looped: bool,
    },
    Color {
        color: String,
        width: u32,
        height: u32,
    },
    Text {
        text: String,
        size: u32,
        color: String,
    },
    Module {
        module: String,
        #[serde(default)]
        style: String,
        #[serde(default)]
        input: InputStyle,
        #[serde(default)]
        chat: Box<ChatStyle>,
        #[serde(default)]
        gamebar: Box<GamebarStyle>,
    },
    Scene {
        scene: u32,
    },
}

impl SourceKind {
    pub fn default_for(key: &str) -> Option<Self> {
        Some(match key {
            "screen" => Self::Screen { monitor: 0 },
            "window" => Self::Window {
                title: String::new(),
            },
            "webcam" => Self::Webcam {
                device: String::new(),
            },
            "image" => Self::Image {
                path: String::new(),
            },
            "media" => Self::Media {
                path: String::new(),
                looped: true,
            },
            "color" => Self::Color {
                color: "#1e1e2e".to_owned(),
                width: CANVAS_W as u32,
                height: CANVAS_H as u32,
            },
            "text" => Self::Text {
                text: "Texte".to_owned(),
                size: 64,
                color: "#ffffff".to_owned(),
            },
            "gamebar" | "input-display" | "chat-overlay" => Self::Module {
                module: key.to_owned(),
                style: String::new(),
                input: InputStyle::default(),
                chat: Box::default(),
                gamebar: Box::default(),
            },
            _ => return None,
        })
    }

    // [COR-39]
    pub fn default_transform(&self) -> Transform {
        let at = |x: f32, y: f32, width: f32, height: f32| Transform {
            x,
            y,
            width,
            height,
            ..Transform::default()
        };
        match self {
            Self::Text { .. } => at(100.0, 100.0, 800.0, 160.0),
            Self::Module { module, .. } => match module.as_str() {
                "gamebar" => at(40.0, 990.0, 1840.0, 72.0),
                "chat-overlay" => at(1300.0, 280.0, 580.0, 760.0),
                _ => at(60.0, 700.0, 720.0, 300.0),
            },
            _ => Transform::default(),
        }
    }

    pub fn label(&self) -> &'static str {
        match self {
            Self::Screen { .. } => "Capture d'écran",
            Self::Window { .. } => "Capture de fenêtre",
            Self::Webcam { .. } => "Webcam",
            Self::Image { .. } => "Image",
            Self::Media { .. } => "Média",
            Self::Color { .. } => "Couleur",
            Self::Text { .. } => "Texte",
            Self::Module { .. } => "Module",
            Self::Scene { .. } => "Scène",
        }
    }

    // [COR-23]
    pub fn validate(&self) -> Result<(), SceneError> {
        let short =
            |s: &str, max: usize| s.chars().count() <= max && !s.chars().any(char::is_control);
        match self {
            Self::Screen { monitor } if *monitor > 16 => Err(SceneError::InvalidValue("écran")),
            Self::Window { title } if !short(title, 256) => {
                Err(SceneError::InvalidValue("fenêtre"))
            }
            Self::Webcam { device } if !short(device, 256) => {
                Err(SceneError::InvalidValue("périphérique"))
            }
            Self::Image { path } | Self::Media { path, .. } if !short(path, 1024) => {
                Err(SceneError::InvalidValue("chemin"))
            }
            Self::Color {
                color,
                width,
                height,
            } => {
                if !is_hex_color(color) {
                    return Err(SceneError::InvalidValue("couleur"));
                }
                if !(1..=8192).contains(width) || !(1..=8192).contains(height) {
                    return Err(SceneError::InvalidValue("taille"));
                }
                Ok(())
            }
            Self::Text { text, size, color } => {
                if text.chars().count() > 2000 || text.chars().any(|c| c.is_control() && c != '\n')
                {
                    return Err(SceneError::InvalidValue("texte"));
                }
                if !(6..=512).contains(size) {
                    return Err(SceneError::InvalidValue("taille du texte"));
                }
                if !is_hex_color(color) {
                    return Err(SceneError::InvalidValue("couleur"));
                }
                Ok(())
            }
            Self::Module { module, .. }
                if !matches!(
                    module.as_str(),
                    "gamebar" | "input-display" | "chat-overlay"
                ) =>
            {
                Err(SceneError::InvalidValue("module"))
            }
            // [COR-43]
            Self::Module { style, .. }
                if !matches!(style.as_str(), "" | "azerty" | "qwerty" | "manette") =>
            {
                Err(SceneError::InvalidValue("style"))
            }
            Self::Module {
                input,
                chat,
                gamebar,
                ..
            } => {
                input.validate()?;
                chat.validate()?;
                gamebar.validate()
            }
            _ => Ok(()),
        }
    }
}

pub fn is_hex_color(s: &str) -> bool {
    s.len() == 7 && s.starts_with('#') && s[1..].chars().all(|c| c.is_ascii_hexdigit())
}

// [COR-24]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FilterKind {
    ColorCorrection,
    ChromaKey,
    Crop,
    Sharpen,
    Scroll,
    Opacity,
    Slices,
    Glitch,
    Look,
}

const LOOKS: &[&str] = &[
    "Aucun",
    "Vintage",
    "Noir et blanc",
    "Sépia",
    "Teal & orange",
    "Cyberpunk",
    "Duotone",
    "VHS",
    "Pastel",
    "Glacé",
    "Néon",
    "Infrarouge",
];

pub struct FilterParam {
    pub key: &'static str,
    pub label: &'static str,
    pub min: f32,
    pub max: f32,
    pub default: f32,
    pub choices: &'static [&'static str],
}

const fn c(
    key: &'static str,
    label: &'static str,
    choices: &'static [&'static str],
    default: f32,
) -> FilterParam {
    FilterParam {
        key,
        label,
        min: 0.0,
        max: (choices.len() - 1) as f32,
        default,
        choices,
    }
}

const fn p(
    key: &'static str,
    label: &'static str,
    min: f32,
    max: f32,
    default: f32,
) -> FilterParam {
    FilterParam {
        key,
        label,
        min,
        max,
        default,
        choices: &[],
    }
}

impl FilterKind {
    pub const ALL: [Self; 9] = [
        Self::ColorCorrection,
        Self::ChromaKey,
        Self::Crop,
        Self::Sharpen,
        Self::Scroll,
        Self::Opacity,
        Self::Slices,
        Self::Glitch,
        Self::Look,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::ColorCorrection => "Correction des couleurs",
            Self::ChromaKey => "Incrustation (fond vert)",
            Self::Crop => "Rogner",
            Self::Sharpen => "Netteté",
            Self::Scroll => "Défilement",
            Self::Opacity => "Opacité",
            Self::Slices => "Découpe en bandes",
            Self::Glitch => "Glitch",
            Self::Look => "Look photo",
        }
    }

    // [COR-25]
    pub fn params(self) -> &'static [FilterParam] {
        const COLOR: [FilterParam; 4] = [
            p("brightness", "Luminosité", -1.0, 1.0, 0.0),
            p("contrast", "Contraste", -2.0, 2.0, 0.0),
            p("saturation", "Saturation", -1.0, 5.0, 0.0),
            p("gamma", "Gamma", -3.0, 3.0, 0.0),
        ];
        const CHROMA: [FilterParam; 4] = [
            p("hue", "Teinte de la clé (°)", 0.0, 360.0, 120.0),
            p("similarity", "Similarité", 1.0, 1000.0, 400.0),
            p("smoothness", "Lissage", 1.0, 1000.0, 80.0),
            p("spill", "Réduction du débordement", 1.0, 1000.0, 100.0),
        ];
        const CROP: [FilterParam; 4] = [
            p("left", "Gauche", 0.0, 8192.0, 0.0),
            p("top", "Haut", 0.0, 8192.0, 0.0),
            p("right", "Droite", 0.0, 8192.0, 0.0),
            p("bottom", "Bas", 0.0, 8192.0, 0.0),
        ];
        const SHARPEN: [FilterParam; 1] = [p("amount", "Intensité", 0.0, 1.0, 0.08)];
        const SCROLL: [FilterParam; 2] = [
            p("speed_x", "Vitesse horizontale", -500.0, 500.0, 0.0),
            p("speed_y", "Vitesse verticale", -500.0, 500.0, 0.0),
        ];
        const OPACITY: [FilterParam; 1] = [p("opacity", "Opacité (%)", 0.0, 100.0, 100.0)];
        const SLICES: [FilterParam; 12] = [
            p("count", "Nombre de bandes", 1.0, 64.0, 8.0),
            c(
                "direction",
                "Orientation",
                &["Horizontales", "Verticales"],
                0.0,
            ),
            c(
                "motion",
                "Mouvement",
                &[
                    "Immobiles",
                    "Vers le bas / la droite",
                    "Vers le haut / la gauche",
                    "Alternées",
                ],
                3.0,
            ),
            p("speed", "Vitesse (px/s)", 0.0, 1000.0, 120.0),
            p("offset", "Décalage max (px)", 0.0, 1000.0, 60.0),
            p("random", "Formes aléatoires (%)", 0.0, 100.0, 0.0),
            p("seed", "Graine aléatoire", 0.0, 9999.0, 1.0),
            c("look", "Look des bandes", LOOKS, 0.0),
            c(
                "look_mode",
                "Répartition du look",
                &[
                    "Toutes les bandes",
                    "Une sur deux",
                    "Au hasard",
                    "En dégradé",
                ],
                1.0,
            ),
            p("look_strength", "Intensité du look (%)", 0.0, 100.0, 70.0),
            p("gap", "Espace entre bandes (px)", 0.0, 200.0, 0.0),
            c(
                "edges",
                "Bords",
                &[
                    "Sans bord (l'image reboucle)",
                    "Butée aux bords (aller-retour)",
                ],
                0.0,
            ),
        ];
        const LOOK: [FilterParam; 6] = [
            c("look", "Look", LOOKS, 1.0),
            p("strength", "Intensité (%)", 0.0, 100.0, 80.0),
            p("grain", "Grain (%)", 0.0, 100.0, 10.0),
            p("vignette", "Vignettage (%)", 0.0, 100.0, 20.0),
            p("fade", "Délavé (%)", 0.0, 100.0, 0.0),
            p("warmth", "Température", -100.0, 100.0, 0.0),
        ];
        const GLITCH: [FilterParam; 7] = [
            p("intensity", "Intensité (%)", 0.0, 100.0, 40.0),
            p("frequency", "Fréquence (par seconde)", 0.0, 30.0, 4.0),
            p("block", "Taille des blocs (px)", 2.0, 400.0, 32.0),
            p("rgb_shift", "Décalage RVB (px)", 0.0, 60.0, 6.0),
            p("noise", "Bruit (%)", 0.0, 100.0, 10.0),
            p("scanlines", "Lignes de balayage (%)", 0.0, 100.0, 0.0),
            p("seed", "Graine aléatoire", 0.0, 9999.0, 1.0),
        ];
        match self {
            Self::ColorCorrection => &COLOR,
            Self::ChromaKey => &CHROMA,
            Self::Crop => &CROP,
            Self::Sharpen => &SHARPEN,
            Self::Scroll => &SCROLL,
            Self::Opacity => &OPACITY,
            Self::Slices => &SLICES,
            Self::Glitch => &GLITCH,
            Self::Look => &LOOK,
        }
    }
}

// [COR-26]
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Filter {
    pub id: u32,
    pub kind: FilterKind,
    pub name: String,
    pub enabled: bool,
    pub values: Vec<(String, f32)>,
}

// [COR-27]
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Source {
    pub id: u32,
    pub name: String,
    pub kind: SourceKind,
    #[serde(default)]
    pub filters: Vec<Filter>,
}

// [COR-28]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BlendMode {
    #[default]
    Normal,
    Additive,
    Subtract,
    Screen,
    Multiply,
    Lighten,
    Darken,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ScaleFilter {
    #[default]
    Auto,
    Point,
    Bilinear,
    Bicubic,
    Lanczos,
    Area,
}

// [COR-29]
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Transform {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
    pub rotation: f32,
    pub flip_h: bool,
    pub flip_v: bool,
    pub crop_left: f32,
    pub crop_top: f32,
    pub crop_right: f32,
    pub crop_bottom: f32,
}

impl Default for Transform {
    fn default() -> Self {
        Self {
            x: 0.0,
            y: 0.0,
            width: CANVAS_W,
            height: CANVAS_H,
            rotation: 0.0,
            flip_h: false,
            flip_v: false,
            crop_left: 0.0,
            crop_top: 0.0,
            crop_right: 0.0,
            crop_bottom: 0.0,
        }
    }
}

impl Transform {
    pub(crate) fn validate(&self) -> Result<(), SceneError> {
        let all = [
            self.x,
            self.y,
            self.width,
            self.height,
            self.rotation,
            self.crop_left,
            self.crop_top,
            self.crop_right,
            self.crop_bottom,
        ];
        if all.iter().any(|v| !v.is_finite()) {
            return Err(SceneError::InvalidValue("transformation"));
        }
        let pos = -100_000.0..=100_000.0;
        if !pos.contains(&self.x) || !pos.contains(&self.y) {
            return Err(SceneError::InvalidValue("position"));
        }
        if !(1.0..=32_768.0).contains(&self.width) || !(1.0..=32_768.0).contains(&self.height) {
            return Err(SceneError::InvalidValue("taille"));
        }
        let crop = [
            self.crop_left,
            self.crop_top,
            self.crop_right,
            self.crop_bottom,
        ];
        if crop.iter().any(|c| !(0.0..=16_384.0).contains(c)) {
            return Err(SceneError::InvalidValue("rognage"));
        }
        Ok(())
    }
}

// [COR-30]
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SceneItem {
    pub id: u32,
    pub source: u32,
    #[serde(default = "yes")]
    pub visible: bool,
    #[serde(default)]
    pub locked: bool,
    #[serde(default)]
    pub transform: Transform,
    #[serde(default)]
    pub blend: BlendMode,
    #[serde(default)]
    pub scale_filter: ScaleFilter,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub group: Option<u32>,
}

fn yes() -> bool {
    true
}

// [COR-31]
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Scene {
    pub id: u32,
    pub name: String,
    #[serde(default)]
    pub items: Vec<SceneItem>,
    #[serde(default)]
    pub filters: Vec<Filter>,
    #[serde(default)]
    pub groups: Vec<Group>,
}

// [COR-32]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Order {
    Up,
    Down,
    Top,
    Bottom,
}

// [COR-33]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TransformAction {
    Reset,
    RotateRight,
    RotateLeft,
    Rotate180,
    FlipHorizontal,
    FlipVertical,
    FitToScreen,
    StretchToScreen,
    CenterToScreen,
}

// [COR-34]
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "op", rename_all = "snake_case")]
pub enum SceneOp {
    AddScene {
        name: String,
    },
    DuplicateScene {
        scene: u32,
    },
    RenameScene {
        scene: u32,
        name: String,
    },
    RemoveScene {
        scene: u32,
    },
    MoveScene {
        scene: u32,
        order: Order,
    },
    SetActive {
        scene: u32,
    },
    SetPreview {
        scene: u32,
    },
    SetStudio {
        on: bool,
    },
    SetTransition {
        kind: String,
        duration_ms: u32,
    },
    TakePreview,
    AddSource {
        scene: u32,
        kind: String,
        name: String,
    },
    AddSceneSource {
        scene: u32,
        nested: u32,
    },
    RenameSource {
        source: u32,
        name: String,
    },
    RemoveItem {
        scene: u32,
        item: u32,
    },
    MoveItem {
        scene: u32,
        item: u32,
        order: Order,
    },
    SetVisible {
        scene: u32,
        item: u32,
        visible: bool,
    },
    SetLocked {
        scene: u32,
        item: u32,
        locked: bool,
    },
    Transform {
        scene: u32,
        item: u32,
        action: TransformAction,
    },
    SetTransform {
        scene: u32,
        item: u32,
        transform: Transform,
    },
    SetBlend {
        scene: u32,
        item: u32,
        blend: BlendMode,
    },
    SetScaleFilter {
        scene: u32,
        item: u32,
        filter: ScaleFilter,
    },
    SetSourceKind {
        source: u32,
        kind: SourceKind,
    },
    PasteReference {
        scene: u32,
        source: u32,
    },
    PasteDuplicate {
        scene: u32,
        source: u32,
    },
    AddFilter {
        source: u32,
        kind: FilterKind,
    },
    RemoveFilter {
        source: u32,
        filter: u32,
    },
    ToggleFilter {
        source: u32,
        filter: u32,
        enabled: bool,
    },
    MoveFilter {
        source: u32,
        filter: u32,
        order: Order,
    },
    SetFilterValue {
        source: u32,
        filter: u32,
        key: String,
        value: f32,
    },
    PasteFilters {
        from: u32,
        to: u32,
    },
    #[serde(untagged)]
    Group(GroupOp),
}

// [COR-35]
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct SceneCollection {
    pub scenes: Vec<Scene>,
    pub sources: Vec<Source>,
    pub active: u32,
    pub next_id: u32,
    #[serde(default)]
    pub preview: u32,
    #[serde(default)]
    pub studio: bool,
    #[serde(default)]
    pub transition: TransitionConfig,
}

pub const MAX_TRANSITION_MS: u32 = 5000;

// [COR-45]
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct TransitionConfig {
    pub kind: String,
    pub duration_ms: u32,
}

impl Default for TransitionConfig {
    fn default() -> Self {
        Self {
            kind: "fade".to_owned(),
            duration_ms: 300,
        }
    }
}

impl Default for SceneCollection {
    fn default() -> Self {
        Self {
            scenes: vec![Scene {
                id: 1,
                name: "Scène 1".to_owned(),
                items: Vec::new(),
                filters: Vec::new(),
                groups: Vec::new(),
            }],
            sources: Vec::new(),
            active: 1,
            next_id: 2,
            preview: 1,
            studio: false,
            transition: TransitionConfig::default(),
        }
    }
}

pub(crate) fn clean_name(raw: &str) -> Result<String, SceneError> {
    let name = raw.trim();
    if name.is_empty()
        || name.chars().count() > MAX_NAME_CHARS
        || name.chars().any(char::is_control)
    {
        return Err(SceneError::InvalidName);
    }
    Ok(name.to_owned())
}

pub(crate) fn reorder<T>(list: &mut Vec<T>, index: usize, order: Order) {
    let last = list.len().saturating_sub(1);
    let target = match order {
        Order::Up => index.saturating_sub(1),
        Order::Down => (index + 1).min(last),
        Order::Top => 0,
        Order::Bottom => last,
    };
    if target != index {
        let item = list.remove(index);
        list.insert(target, item);
    }
}

impl SceneCollection {
    // [COR-36]
    pub fn normalized(mut self) -> Self {
        if self.scenes.is_empty() {
            return Self::default();
        }
        let max = self
            .scenes
            .iter()
            .flat_map(|s| {
                std::iter::once(s.id)
                    .chain(s.items.iter().map(|i| i.id))
                    .chain(s.filters.iter().map(|f| f.id))
                    .chain(s.groups.iter().map(|g| g.id))
            })
            .chain(
                self.sources
                    .iter()
                    .flat_map(|s| std::iter::once(s.id).chain(s.filters.iter().map(|f| f.id))),
            )
            .max()
            .unwrap_or(0);
        self.next_id = self.next_id.max(max + 1);
        let scene_ids: Vec<u32> = self.scenes.iter().map(|s| s.id).collect();
        if !scene_ids.contains(&self.preview) {
            self.preview = self.active;
        }
        if !matches!(
            self.transition.kind.as_str(),
            "cut" | "fade" | "black" | "slide"
        ) || self.transition.duration_ms > MAX_TRANSITION_MS
        {
            self.transition = TransitionConfig::default();
        }
        self.sources.retain(|s| match s.kind {
            SourceKind::Scene { scene } => scene_ids.contains(&scene),
            _ => true,
        });
        for source in &mut self.sources {
            if let SourceKind::Module { style, input, .. } = &mut source.kind
                && input.format.is_empty()
                && !style.is_empty()
            {
                input.format = if style == "manette" { "pad" } else { "arpg" }.to_owned();
                if style != "manette" {
                    input.layout = std::mem::take(style);
                }
                style.clear();
            }
        }
        let known: Vec<u32> = self.sources.iter().map(|s| s.id).collect();
        for scene in &mut self.scenes {
            scene.items.retain(|i| known.contains(&i.source));
            scene.regroup();
        }
        if !self.scenes.iter().any(|s| s.id == self.active) {
            self.active = self.scenes[0].id;
        }
        self
    }

    pub(crate) fn new_id(&mut self) -> u32 {
        let id = self.next_id;
        self.next_id = self.next_id.saturating_add(1);
        id
    }

    fn scene_index(&self, id: u32) -> Result<usize, SceneError> {
        self.scenes
            .iter()
            .position(|s| s.id == id)
            .ok_or(SceneError::NotFound)
    }

    pub(crate) fn scene_mut(&mut self, id: u32) -> Result<&mut Scene, SceneError> {
        self.scenes
            .iter_mut()
            .find(|s| s.id == id)
            .ok_or(SceneError::NotFound)
    }

    fn item_mut(&mut self, scene: u32, item: u32) -> Result<&mut SceneItem, SceneError> {
        self.scene_mut(scene)?
            .items
            .iter_mut()
            .find(|i| i.id == item)
            .ok_or(SceneError::NotFound)
    }

    fn source_mut(&mut self, id: u32) -> Result<&mut Source, SceneError> {
        self.sources
            .iter_mut()
            .find(|s| s.id == id)
            .ok_or(SceneError::NotFound)
    }

    fn unique_scene_name(&self, name: &str, except: Option<u32>) -> Result<(), SceneError> {
        if self
            .scenes
            .iter()
            .any(|s| Some(s.id) != except && s.name.eq_ignore_ascii_case(name))
        {
            return Err(SceneError::DuplicateName);
        }
        Ok(())
    }

    fn unique_source_name(&self, name: &str, except: Option<u32>) -> Result<(), SceneError> {
        if self
            .sources
            .iter()
            .any(|s| Some(s.id) != except && s.name.eq_ignore_ascii_case(name))
        {
            return Err(SceneError::DuplicateName);
        }
        Ok(())
    }

    fn free_name(&self, base: &str, taken: impl Fn(&str) -> bool) -> String {
        if !taken(base) {
            return base.to_owned();
        }
        let base: String = base.chars().take(MAX_NAME_CHARS - 4).collect();
        (2..)
            .map(|n| format!("{base} {n}"))
            .find(|candidate| !taken(candidate))
            .unwrap_or(base)
    }

    fn new_item(&mut self, source: u32) -> SceneItem {
        let transform = self
            .sources
            .iter()
            .find(|s| s.id == source)
            .map(|s| s.kind.default_transform())
            .unwrap_or_default();
        SceneItem {
            id: self.new_id(),
            source,
            visible: true,
            locked: false,
            transform,
            blend: BlendMode::Normal,
            scale_filter: ScaleFilter::Auto,
            group: None,
        }
    }

    fn check_item_count(&self, scene: u32) -> Result<(), SceneError> {
        let n = self.scenes[self.scene_index(scene)?].items.len();
        if n >= MAX_ITEMS {
            return Err(SceneError::Limit);
        }
        Ok(())
    }

    // [COR-47]
    fn filters_mut(&mut self, id: u32) -> Result<&mut Vec<Filter>, SceneError> {
        if let Some(s) = self.sources.iter_mut().find(|s| s.id == id) {
            return Ok(&mut s.filters);
        }
        self.scenes
            .iter_mut()
            .find(|s| s.id == id)
            .map(|s| &mut s.filters)
            .ok_or(SceneError::NotFound)
    }

    fn filter_mut(&mut self, source: u32, filter: u32) -> Result<&mut Filter, SceneError> {
        self.filters_mut(source)?
            .iter_mut()
            .find(|f| f.id == filter)
            .ok_or(SceneError::NotFound)
    }

    // [COR-37]
    pub fn apply(&mut self, op: SceneOp) -> Result<(), SceneError> {
        match op {
            SceneOp::AddScene { name } => {
                if self.scenes.len() >= MAX_SCENES {
                    return Err(SceneError::Limit);
                }
                let name = clean_name(&name)?;
                self.unique_scene_name(&name, None)?;
                let id = self.new_id();
                self.scenes.push(Scene {
                    id,
                    name,
                    items: Vec::new(),
                    filters: Vec::new(),
                    groups: Vec::new(),
                });
                self.active = id;
            }
            SceneOp::DuplicateScene { scene } => {
                if self.scenes.len() >= MAX_SCENES {
                    return Err(SceneError::Limit);
                }
                let index = self.scene_index(scene)?;
                let mut copy = self.scenes[index].clone();
                copy.name = self.free_name(&copy.name, |n| {
                    self.scenes.iter().any(|s| s.name.eq_ignore_ascii_case(n))
                });
                copy.id = self.new_id();
                for item in &mut copy.items {
                    item.id = self.new_id();
                }
                for group in &mut copy.groups {
                    let id = self.new_id();
                    for item in &mut copy.items {
                        if item.group == Some(group.id) {
                            item.group = Some(id);
                        }
                    }
                    group.id = id;
                }
                for filter in &mut copy.filters {
                    filter.id = self.new_id();
                }
                self.active = copy.id;
                self.scenes.insert(index + 1, copy);
            }
            SceneOp::RenameScene { scene, name } => {
                let name = clean_name(&name)?;
                self.unique_scene_name(&name, Some(scene))?;
                self.scene_mut(scene)?.name = name;
            }
            SceneOp::RemoveScene { scene } => {
                if self.scenes.len() <= 1 {
                    return Err(SceneError::LastScene);
                }
                let index = self.scene_index(scene)?;
                self.scenes.remove(index);
                if self.active == scene {
                    self.active = self.scenes[index.min(self.scenes.len() - 1)].id;
                }
                if self.preview == scene {
                    self.preview = self.active;
                }
                let gone: Vec<u32> = self
                    .sources
                    .iter()
                    .filter(|s| s.kind == SourceKind::Scene { scene })
                    .map(|s| s.id)
                    .collect();
                for sc in &mut self.scenes {
                    sc.items.retain(|i| !gone.contains(&i.source));
                }
                self.drop_orphans();
            }
            SceneOp::MoveScene { scene, order } => {
                let index = self.scene_index(scene)?;
                reorder(&mut self.scenes, index, order);
            }
            SceneOp::SetActive { scene } => {
                self.scene_index(scene)?;
                self.active = scene;
            }
            // [COR-46]
            SceneOp::SetPreview { scene } => {
                self.scene_index(scene)?;
                self.preview = scene;
            }
            SceneOp::SetStudio { on } => {
                self.studio = on;
                self.preview = self.active;
            }
            SceneOp::SetTransition { kind, duration_ms } => {
                if !matches!(kind.as_str(), "cut" | "fade" | "black" | "slide") {
                    return Err(SceneError::InvalidValue("transition"));
                }
                if duration_ms > MAX_TRANSITION_MS {
                    return Err(SceneError::InvalidValue("durée"));
                }
                self.transition = TransitionConfig { kind, duration_ms };
            }
            SceneOp::TakePreview => {
                self.scene_index(self.preview)?;
                self.active = self.preview;
            }
            SceneOp::AddSource { scene, kind, name } => {
                self.check_item_count(scene)?;
                let kind =
                    SourceKind::default_for(&kind).ok_or(SceneError::InvalidValue("type"))?;
                let name = clean_name(&name)?;
                self.unique_source_name(&name, None)?;
                let id = self.new_id();
                self.sources.push(Source {
                    id,
                    name,
                    kind,
                    filters: Vec::new(),
                });
                let item = self.new_item(id);
                self.scene_mut(scene)?.items.insert(0, item);
            }
            SceneOp::AddSceneSource { scene, nested } => {
                self.check_item_count(scene)?;
                self.scene_index(nested)?;
                let kind = SourceKind::Scene { scene: nested };
                let source = match self.sources.iter().find(|s| s.kind == kind) {
                    Some(s) => s.id,
                    None => {
                        let base = self.scenes[self.scene_index(nested)?].name.clone();
                        let name = self.free_name(&base, |n| {
                            self.sources.iter().any(|s| s.name.eq_ignore_ascii_case(n))
                        });
                        let id = self.new_id();
                        self.sources.push(Source {
                            id,
                            name,
                            kind,
                            filters: Vec::new(),
                        });
                        id
                    }
                };
                self.check_nesting(scene, source)?;
                let item = self.new_item(source);
                self.scene_mut(scene)?.items.insert(0, item);
            }
            SceneOp::RenameSource { source, name } => {
                let name = clean_name(&name)?;
                self.unique_source_name(&name, Some(source))?;
                self.source_mut(source)?.name = name;
            }
            SceneOp::RemoveItem { scene, item } => {
                let s = self.scene_mut(scene)?;
                let index = s
                    .items
                    .iter()
                    .position(|i| i.id == item)
                    .ok_or(SceneError::NotFound)?;
                if s.is_locked(&s.items[index]) {
                    return Err(SceneError::Locked);
                }
                s.items.remove(index);
                s.regroup();
                self.drop_orphans();
            }
            SceneOp::MoveItem { scene, item, order } => {
                self.scene_mut(scene)?.move_item(item, order)?
            }
            SceneOp::SetVisible {
                scene,
                item,
                visible,
            } => self.item_mut(scene, item)?.visible = visible,
            SceneOp::SetLocked {
                scene,
                item,
                locked,
            } => self.item_mut(scene, item)?.locked = locked,
            SceneOp::Transform {
                scene,
                item,
                action,
            } => {
                self.check_unlocked(scene, item)?;
                apply_transform(&mut self.item_mut(scene, item)?.transform, action);
            }
            SceneOp::SetTransform {
                scene,
                item,
                transform,
            } => {
                transform.validate()?;
                self.check_unlocked(scene, item)?;
                self.item_mut(scene, item)?.transform = transform;
            }
            SceneOp::SetBlend { scene, item, blend } => self.item_mut(scene, item)?.blend = blend,
            SceneOp::SetScaleFilter {
                scene,
                item,
                filter,
            } => self.item_mut(scene, item)?.scale_filter = filter,
            SceneOp::SetSourceKind { source, kind } => {
                kind.validate()?;
                let s = self.source_mut(source)?;
                if std::mem::discriminant(&s.kind) != std::mem::discriminant(&kind)
                    || (matches!(kind, SourceKind::Scene { .. }) && s.kind != kind)
                {
                    return Err(SceneError::InvalidValue("type"));
                }
                s.kind = kind;
            }
            SceneOp::PasteReference { scene, source } => {
                self.check_item_count(scene)?;
                if !self.sources.iter().any(|s| s.id == source) {
                    return Err(SceneError::NotFound);
                }
                self.check_nesting(scene, source)?;
                let item = self.new_item(source);
                self.scene_mut(scene)?.items.insert(0, item);
            }
            SceneOp::PasteDuplicate { scene, source } => {
                self.check_item_count(scene)?;
                let mut copy = self
                    .sources
                    .iter()
                    .find(|s| s.id == source)
                    .cloned()
                    .ok_or(SceneError::NotFound)?;
                copy.name = self.free_name(&copy.name, |n| {
                    self.sources.iter().any(|s| s.name.eq_ignore_ascii_case(n))
                });
                copy.id = self.new_id();
                for f in &mut copy.filters {
                    f.id = self.new_id();
                }
                let id = copy.id;
                self.sources.push(copy);
                let item = self.new_item(id);
                self.scene_mut(scene)?.items.insert(0, item);
            }
            SceneOp::AddFilter { source, kind } => {
                let id = self.new_id();
                let filters = self.filters_mut(source)?;
                if filters.len() >= MAX_FILTERS {
                    return Err(SceneError::Limit);
                }
                filters.push(Filter {
                    id,
                    kind,
                    name: kind.label().to_owned(),
                    enabled: true,
                    values: kind
                        .params()
                        .iter()
                        .map(|p| (p.key.to_owned(), p.default))
                        .collect(),
                });
            }
            SceneOp::RemoveFilter { source, filter } => {
                let filters = self.filters_mut(source)?;
                let before = filters.len();
                filters.retain(|f| f.id != filter);
                if filters.len() == before {
                    return Err(SceneError::NotFound);
                }
            }
            SceneOp::ToggleFilter {
                source,
                filter,
                enabled,
            } => self.filter_mut(source, filter)?.enabled = enabled,
            SceneOp::MoveFilter {
                source,
                filter,
                order,
            } => {
                let filters = self.filters_mut(source)?;
                let index = filters
                    .iter()
                    .position(|f| f.id == filter)
                    .ok_or(SceneError::NotFound)?;
                reorder(filters, index, order);
            }
            SceneOp::SetFilterValue {
                source,
                filter,
                key,
                value,
            } => {
                let f = self.filter_mut(source, filter)?;
                let param = f
                    .kind
                    .params()
                    .iter()
                    .find(|p| p.key == key)
                    .ok_or(SceneError::InvalidValue("paramètre"))?;
                if !value.is_finite() || value < param.min || value > param.max {
                    return Err(SceneError::InvalidValue("paramètre hors limites"));
                }
                let value = if param.choices.is_empty() {
                    value
                } else {
                    value.round()
                };
                if let Some(slot) = f.values.iter_mut().find(|(k, _)| *k == key) {
                    slot.1 = value;
                } else {
                    f.values.push((key, value));
                }
            }
            SceneOp::Group(op) => self.apply_group(op)?,
            SceneOp::PasteFilters { from, to } => {
                let filters = self
                    .sources
                    .iter()
                    .find(|s| s.id == from)
                    .map(|s| s.filters.clone())
                    .ok_or(SceneError::NotFound)?;
                if self.source_mut(to)?.filters.len() + filters.len() > MAX_FILTERS {
                    return Err(SceneError::Limit);
                }
                let mut copies = Vec::with_capacity(filters.len());
                for mut f in filters {
                    f.id = self.new_id();
                    copies.push(f);
                }
                self.source_mut(to)?.filters.extend(copies);
            }
        }
        Ok(())
    }

    fn check_unlocked(&self, scene: u32, item: u32) -> Result<(), SceneError> {
        let s = &self.scenes[self.scene_index(scene)?];
        let it = s
            .items
            .iter()
            .find(|i| i.id == item)
            .ok_or(SceneError::NotFound)?;
        if s.is_locked(it) {
            return Err(SceneError::Locked);
        }
        Ok(())
    }

    pub(crate) fn drop_orphans(&mut self) {
        let used: Vec<u32> = self
            .scenes
            .iter()
            .flat_map(|s| s.items.iter().map(|i| i.source))
            .collect();
        self.sources.retain(|s| used.contains(&s.id));
    }

    // [COR-40]
    fn nested_of(&self, scene: &Scene, visible_only: bool) -> Vec<(u32, u32)> {
        scene
            .items
            .iter()
            .filter(|i| scene.shown(i) || !visible_only)
            .filter_map(|i| match self.source(i.source)?.kind {
                SourceKind::Scene { scene } => Some((i.source, scene)),
                _ => None,
            })
            .collect()
    }

    pub fn contains_scene(&self, outer: u32, target: u32) -> bool {
        let mut stack = vec![outer];
        let mut seen = Vec::new();
        while let Some(id) = stack.pop() {
            if id == target {
                return true;
            }
            if seen.contains(&id) {
                continue;
            }
            seen.push(id);
            if let Some(scene) = self.scenes.iter().find(|s| s.id == id) {
                stack.extend(self.nested_of(scene, false).into_iter().map(|(_, s)| s));
            }
        }
        false
    }

    fn check_nesting(&self, into: u32, source: u32) -> Result<(), SceneError> {
        if let Some(Source {
            kind: SourceKind::Scene { scene },
            ..
        }) = self.source(source)
            && self.contains_scene(*scene, into)
        {
            return Err(SceneError::Cycle);
        }
        Ok(())
    }

    // [COR-41]
    pub fn nested_order(&self, root: u32) -> Vec<(u32, u32)> {
        let mut out = Vec::new();
        self.walk_nested(root, 0, &mut vec![root], &mut out);
        out
    }

    fn walk_nested(&self, id: u32, depth: usize, path: &mut Vec<u32>, out: &mut Vec<(u32, u32)>) {
        if depth >= MAX_NESTING {
            return;
        }
        let Some(scene) = self.scenes.iter().find(|s| s.id == id) else {
            return;
        };
        for (source, child) in self.nested_of(scene, true) {
            if path.contains(&child) || out.iter().any(|(s, _)| *s == source) {
                continue;
            }
            path.push(child);
            self.walk_nested(child, depth + 1, path, out);
            path.pop();
            out.push((source, child));
        }
    }

    // [COR-42]
    pub fn visible_items(&self, root: u32) -> Vec<&SceneItem> {
        let mut ids = vec![root];
        ids.extend(self.nested_order(root).into_iter().map(|(_, s)| s));
        ids.iter()
            .filter_map(|id| self.scenes.iter().find(|s| s.id == *id))
            .flat_map(|s| s.items.iter().filter(|i| s.shown(i)))
            .collect()
    }

    pub fn scene(&self, id: u32) -> Option<&Scene> {
        self.scenes.iter().find(|s| s.id == id)
    }

    pub fn active_scene(&self) -> Option<&Scene> {
        self.scenes.iter().find(|s| s.id == self.active)
    }

    pub fn source(&self, id: u32) -> Option<&Source> {
        self.sources.iter().find(|s| s.id == id)
    }
}

// [COR-38]
fn apply_transform(t: &mut Transform, action: TransformAction) {
    match action {
        TransformAction::Reset => *t = Transform::default(),
        TransformAction::RotateRight => t.rotation = (t.rotation + 90.0).rem_euclid(360.0),
        TransformAction::RotateLeft => t.rotation = (t.rotation - 90.0).rem_euclid(360.0),
        TransformAction::Rotate180 => t.rotation = (t.rotation + 180.0).rem_euclid(360.0),
        TransformAction::FlipHorizontal => t.flip_h = !t.flip_h,
        TransformAction::FlipVertical => t.flip_v = !t.flip_v,
        TransformAction::FitToScreen => {
            let ratio = t.width / t.height;
            if ratio > CANVAS_W / CANVAS_H {
                t.width = CANVAS_W;
                t.height = CANVAS_W / ratio;
            } else {
                t.height = CANVAS_H;
                t.width = CANVAS_H * ratio;
            }
            t.x = (CANVAS_W - t.width) / 2.0;
            t.y = (CANVAS_H - t.height) / 2.0;
        }
        TransformAction::StretchToScreen => {
            t.x = 0.0;
            t.y = 0.0;
            t.width = CANVAS_W;
            t.height = CANVAS_H;
        }
        TransformAction::CenterToScreen => {
            t.x = (CANVAS_W - t.width) / 2.0;
            t.y = (CANVAS_H - t.height) / 2.0;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn with_source() -> (SceneCollection, u32, u32) {
        let mut c = SceneCollection::default();
        c.apply(SceneOp::AddSource {
            scene: 1,
            kind: "screen".into(),
            name: "Écran".into(),
        })
        .unwrap();
        let item = c.scenes[0].items[0].id;
        let source = c.scenes[0].items[0].source;
        (c, item, source)
    }

    #[test]
    fn ajout_renommage_et_doublon_de_scene() {
        let mut c = SceneCollection::default();
        c.apply(SceneOp::AddScene { name: "Jeu".into() }).unwrap();
        assert_eq!(c.scenes.len(), 2);
        assert_eq!(c.active, c.scenes[1].id);
        assert_eq!(
            c.apply(SceneOp::AddScene {
                name: " jeu ".into()
            }),
            Err(SceneError::DuplicateName)
        );
        assert_eq!(
            c.apply(SceneOp::RenameScene {
                scene: 1,
                name: "\u{7}".into()
            }),
            Err(SceneError::InvalidName)
        );
    }

    #[test]
    fn on_garde_toujours_une_scene() {
        let mut c = SceneCollection::default();
        assert_eq!(
            c.apply(SceneOp::RemoveScene { scene: 1 }),
            Err(SceneError::LastScene)
        );
    }

    #[test]
    fn dupliquer_copie_les_elements_avec_de_nouveaux_identifiants() {
        let (mut c, item, source) = with_source();
        c.apply(SceneOp::DuplicateScene { scene: 1 }).unwrap();
        let copy = &c.scenes[1];
        assert_eq!(copy.name, "Scène 1 2");
        assert_ne!(copy.items[0].id, item);
        assert_eq!(copy.items[0].source, source);
    }

    #[test]
    fn source_orpheline_supprimee() {
        let (mut c, item, _) = with_source();
        c.apply(SceneOp::RemoveItem { scene: 1, item }).unwrap();
        assert!(c.sources.is_empty());
    }

    #[test]
    fn reference_partagee_et_copie_independante() {
        let (mut c, _, source) = with_source();
        c.apply(SceneOp::AddScene { name: "B".into() }).unwrap();
        let b = c.active;
        c.apply(SceneOp::PasteReference { scene: b, source })
            .unwrap();
        c.apply(SceneOp::PasteDuplicate { scene: b, source })
            .unwrap();
        assert_eq!(c.sources.len(), 2);
        assert_eq!(c.sources[1].name, "Écran 2");
    }

    #[test]
    fn style_input_display() {
        let mut style = InputStyle {
            format: "full".into(),
            layout: "azerty".into(),
            accent: "#ff8800".into(),
            pad: "playstation".into(),
            hide_mouse: false,
            groups: vec![KeyGroup {
                color: "#00ff00".into(),
                keys: vec!["Z".into(), "Q".into(), "MouseLeft".into()],
            }],
            ..InputStyle::default()
        };
        assert!(style.validate().is_ok());
        style.key_color = "rouge".into();
        assert!(style.validate().is_err());
        style.key_color = "#1a1a20".into();
        style.groups[0].keys.push("<script>".into());
        assert!(style.validate().is_err());
        style.groups = vec![
            KeyGroup {
                color: "#000000".into(),
                keys: vec![]
            };
            7
        ];
        assert!(style.validate().is_err());
        let json = r#"{"scenes":[{"id":1,"name":"A","items":[{"id":3,"source":2}]}],"sources":[{"id":2,"name":"ID","kind":{"type":"module","module":"input-display","style":"qwerty"}}],"active":1,"next_id":4}"#;
        let c: SceneCollection = serde_json::from_str::<SceneCollection>(json)
            .unwrap()
            .normalized();
        let SourceKind::Module { style, input, .. } = &c.sources[0].kind else {
            panic!("module attendu");
        };
        assert!(style.is_empty());
        assert_eq!(
            (input.format.as_str(), input.layout.as_str()),
            ("arpg", "qwerty")
        );
    }

    #[test]
    fn mode_studio_et_transition() {
        let mut c = SceneCollection::default();
        c.apply(SceneOp::AddScene { name: "B".into() }).unwrap();
        let b = c.active;
        c.apply(SceneOp::SetActive { scene: 1 }).unwrap();
        c.apply(SceneOp::SetStudio { on: true }).unwrap();
        assert_eq!(c.preview, 1);
        c.apply(SceneOp::SetPreview { scene: b }).unwrap();
        assert_eq!(c.active, 1);
        c.apply(SceneOp::TakePreview).unwrap();
        assert_eq!((c.active, c.preview), (b, b));
        assert!(
            c.apply(SceneOp::SetTransition {
                kind: "spirale".into(),
                duration_ms: 300
            })
            .is_err()
        );
        assert!(
            c.apply(SceneOp::SetTransition {
                kind: "slide".into(),
                duration_ms: 9000
            })
            .is_err()
        );
        c.apply(SceneOp::SetTransition {
            kind: "black".into(),
            duration_ms: 800,
        })
        .unwrap();
        c.apply(SceneOp::RemoveScene { scene: b }).unwrap();
        assert_eq!(c.preview, c.active);
        let old: SceneCollection = serde_json::from_str(
            r#"{"scenes":[{"id":1,"name":"A","items":[]}],"sources":[],"active":1,"next_id":2}"#,
        )
        .unwrap();
        let old = old.normalized();
        assert_eq!((old.preview, old.transition.kind.as_str()), (1, "fade"));
    }

    #[test]
    fn filtres_de_scene() {
        let mut c = SceneCollection::default();
        c.apply(SceneOp::AddFilter {
            source: 1,
            kind: FilterKind::Look,
        })
        .unwrap();
        let f = c.scenes[0].filters[0].id;
        c.apply(SceneOp::ToggleFilter {
            source: 1,
            filter: f,
            enabled: false,
        })
        .unwrap();
        assert!(!c.scenes[0].filters[0].enabled);
        c.apply(SceneOp::RemoveFilter {
            source: 1,
            filter: f,
        })
        .unwrap();
        assert!(c.scenes[0].filters.is_empty());
        assert_eq!(
            c.apply(SceneOp::AddFilter {
                source: 999,
                kind: FilterKind::Look
            }),
            Err(SceneError::NotFound)
        );
    }

    #[test]
    fn scene_imbriquee() {
        let mut c = SceneCollection::default();
        c.apply(SceneOp::AddScene {
            name: "Caméra".into(),
        })
        .unwrap();
        let cam = c.active;
        c.apply(SceneOp::AddSource {
            scene: cam,
            kind: "text".into(),
            name: "Pseudo".into(),
        })
        .unwrap();
        c.apply(SceneOp::AddSceneSource {
            scene: 1,
            nested: cam,
        })
        .unwrap();
        let nested = c.scenes[0].items[0].source;
        assert_eq!(c.source(nested).unwrap().name, "Caméra");
        assert_eq!(c.nested_order(1), vec![(nested, cam)]);
        assert_eq!(c.visible_items(1).len(), 2);
        assert_eq!(
            c.apply(SceneOp::AddSceneSource {
                scene: cam,
                nested: 1
            }),
            Err(SceneError::Cycle)
        );
        assert_eq!(
            c.apply(SceneOp::AddSceneSource {
                scene: cam,
                nested: cam
            }),
            Err(SceneError::Cycle)
        );
        assert_eq!(
            c.apply(SceneOp::PasteReference {
                scene: cam,
                source: nested
            }),
            Err(SceneError::Cycle)
        );
        c.apply(SceneOp::RemoveScene { scene: cam }).unwrap();
        assert!(c.scenes[0].items.is_empty());
        assert!(c.sources.is_empty());
    }

    #[test]
    fn ordre_et_verrou() {
        let (mut c, first, _) = with_source();
        c.apply(SceneOp::AddSource {
            scene: 1,
            kind: "text".into(),
            name: "Titre".into(),
        })
        .unwrap();
        c.apply(SceneOp::MoveItem {
            scene: 1,
            item: first,
            order: Order::Top,
        })
        .unwrap();
        assert_eq!(c.scenes[0].items[0].id, first);
        c.apply(SceneOp::SetLocked {
            scene: 1,
            item: first,
            locked: true,
        })
        .unwrap();
        assert_eq!(
            c.apply(SceneOp::RemoveItem {
                scene: 1,
                item: first
            }),
            Err(SceneError::Locked)
        );
    }

    #[test]
    fn transformations() {
        let mut t = Transform {
            width: 1280.0,
            height: 1024.0,
            ..Transform::default()
        };
        apply_transform(&mut t, TransformAction::FitToScreen);
        assert_eq!(t.height, CANVAS_H);
        assert_eq!(t.width, 1350.0);
        assert_eq!(t.x, 285.0);
        apply_transform(&mut t, TransformAction::RotateLeft);
        assert_eq!(t.rotation, 270.0);
        let bad = Transform {
            width: f32::NAN,
            ..Transform::default()
        };
        assert!(bad.validate().is_err());
    }

    #[test]
    fn filtres_bornes_et_copie() {
        let (mut c, _, source) = with_source();
        c.apply(SceneOp::AddFilter {
            source,
            kind: FilterKind::Opacity,
        })
        .unwrap();
        let f = c.sources[0].filters[0].id;
        assert!(
            c.apply(SceneOp::SetFilterValue {
                source,
                filter: f,
                key: "opacity".into(),
                value: 150.0
            })
            .is_err()
        );
        c.apply(SceneOp::SetFilterValue {
            source,
            filter: f,
            key: "opacity".into(),
            value: 40.0,
        })
        .unwrap();
        c.apply(SceneOp::AddSource {
            scene: 1,
            kind: "color".into(),
            name: "Fond".into(),
        })
        .unwrap();
        let other = c.sources[1].id;
        c.apply(SceneOp::PasteFilters {
            from: source,
            to: other,
        })
        .unwrap();
        assert_eq!(c.sources[1].filters[0].values[0].1, 40.0);
        assert_ne!(c.sources[1].filters[0].id, f);
    }

    #[test]
    fn filtre_bandes_choix_arrondi() {
        let (mut c, _, source) = with_source();
        c.apply(SceneOp::AddFilter {
            source,
            kind: FilterKind::Slices,
        })
        .unwrap();
        let f = c.sources[0].filters[0].id;
        c.apply(SceneOp::SetFilterValue {
            source,
            filter: f,
            key: "direction".into(),
            value: 0.7,
        })
        .unwrap();
        let dir = c.sources[0].filters[0]
            .values
            .iter()
            .find(|(k, _)| k == "direction")
            .unwrap()
            .1;
        assert_eq!(dir, 1.0);
        assert!(
            c.apply(SceneOp::SetFilterValue {
                source,
                filter: f,
                key: "motion".into(),
                value: 4.0
            })
            .is_err()
        );
    }

    #[test]
    fn proprietes_du_meme_type_seulement() {
        let (mut c, _, source) = with_source();
        assert!(
            c.apply(SceneOp::SetSourceKind {
                source,
                kind: SourceKind::Screen { monitor: 1 }
            })
            .is_ok()
        );
        assert!(
            c.apply(SceneOp::SetSourceKind {
                source,
                kind: SourceKind::Text {
                    text: "x".into(),
                    size: 20,
                    color: "#fff".into()
                }
            })
            .is_err()
        );
    }

    #[test]
    fn configuration_abimee_reparee() {
        let raw = r#"{"scenes":[{"id":5,"name":"A","items":[{"id":9,"source":42}]}],"sources":[],"active":77,"next_id":1}"#;
        let c: SceneCollection = serde_json::from_str::<SceneCollection>(raw)
            .unwrap()
            .normalized();
        assert!(c.scenes[0].items.is_empty());
        assert_eq!(c.active, 5);
        assert_eq!(c.next_id, 10);
    }
}
