use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

// [COR-05]
pub const CONFIG_VERSION: u32 = 1;

// [COR-06]
#[derive(Debug, thiserror::Error)]
pub enum ConfigError {
    #[error("configuration illisible : {0}")]
    Parse(#[from] serde_json::Error),
    #[error("configuration créée par une version plus récente de LENS ({found} > {supported})")]
    TooRecent { found: u32, supported: u32 },
}

// [COR-07]
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct UserConfig {
    pub version: u32,
    pub appearance: Appearance,
    pub modules: BTreeMap<String, ModuleConfig>,
    pub platforms: PlatformsConfig,
    pub audio: AudioConfig,
    pub output: OutputConfig,
    pub scenes: crate::SceneCollection,
    pub aura: AuraConfig,
    pub hotkeys: Vec<Hotkey>,
    pub updates: UpdatesConfig,
}

// [COR-61]
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Hotkey {
    pub action: String,
    pub keys: String,
}

pub const HOTKEYS_MAX: usize = 128;

const HOTKEY_ACTIONS: &[&str] = &[
    "stream",
    "record",
    "record-pause",
    "replay",
    "replay-save",
    "transition",
    "studio",
    "preview",
    "screenshot",
    "draw-clear",
];

impl Hotkey {
    pub fn valid(&self) -> bool {
        let action_ok = match self.action.split_once(':') {
            None => HOTKEY_ACTIONS.contains(&self.action.as_str()),
            Some(("scene", id)) => id.parse::<u32>().is_ok(),
            Some(("mute", id)) => {
                !id.is_empty()
                    && id.len() <= 64
                    && id
                        .chars()
                        .all(|c| c.is_ascii_alphanumeric() || "-_:".contains(c))
            }
            _ => false,
        };
        action_ok
            && !self.keys.is_empty()
            && self.keys.len() <= 64
            && self
                .keys
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '+')
    }
}

pub fn clean_hotkeys(list: Vec<Hotkey>) -> Vec<Hotkey> {
    let mut out: Vec<Hotkey> = Vec::new();
    for h in list.into_iter().filter(Hotkey::valid) {
        if out.len() < HOTKEYS_MAX && !out.iter().any(|o| o.keys.eq_ignore_ascii_case(&h.keys)) {
            out.push(h);
        }
    }
    out
}

// [COR-60]
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct UpdatesConfig {
    pub check_on_start: bool,
    pub skipped: Option<String>,
}

impl Default for UpdatesConfig {
    fn default() -> Self {
        Self {
            check_on_start: true,
            skipped: None,
        }
    }
}

// [COR-58]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct AuraConfig {
    pub enabled: bool,
    pub port: u16,
    pub lan: bool,
}

pub const AURA_PORT: u16 = 4455;

impl Default for AuraConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            port: AURA_PORT,
            lan: false,
        }
    }
}

impl AuraConfig {
    pub fn normalized(mut self) -> Self {
        if self.port < 1024 {
            self.port = AURA_PORT;
        }
        self
    }
}

// [COR-18]
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct OutputConfig {
    pub service: String,
    pub server: String,
    pub video_source: String,
    pub audio_source: String,
    pub width: u32,
    pub height: u32,
    pub fps: u32,
    pub preview_fps: u32,
    pub preview_width: u32,
    pub encoder: String,
    pub video_kbps: u32,
    pub audio_kbps: u32,
    pub record_dir: String,
    pub ffmpeg_path: String,
    pub twitch_bandwidth_test: bool,
    pub servers: BTreeMap<String, String>,
    pub targets: Vec<String>,
    pub replay_seconds: u32,
}

// [COR-59]
pub const REPLAY_SECONDS: [u32; 6] = [15, 30, 60, 120, 180, 300];

impl OutputConfig {
    // [COR-19]
    pub fn normalized(mut self) -> Self {
        let legacy = self.server.trim().to_owned();
        if !legacy.is_empty() && !self.servers.contains_key(&self.service) {
            self.servers.insert(self.service.clone(), legacy);
        }
        self.server.clear();
        if self.targets.is_empty() {
            self.targets.push(self.service.clone());
        }
        self.servers.retain(|_, v| !v.trim().is_empty());
        self.video_source = "scene".to_owned();
        if !REPLAY_SECONDS.contains(&self.replay_seconds) {
            self.replay_seconds = 30;
        }
        self
    }
}

impl Default for OutputConfig {
    fn default() -> Self {
        Self {
            service: "twitch".to_owned(),
            server: String::new(),
            video_source: "scene".to_owned(),
            audio_source: "mic".to_owned(),
            width: 1920,
            height: 1080,
            fps: 60,
            preview_fps: 30,
            preview_width: 960,
            encoder: "auto".to_owned(),
            video_kbps: 6000,
            audio_kbps: 160,
            record_dir: String::new(),
            ffmpeg_path: String::new(),
            twitch_bandwidth_test: false,
            servers: BTreeMap::new(),
            targets: Vec::new(),
            replay_seconds: 30,
        }
    }
}

// [COR-16]
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct AudioConfig {
    pub inputs: Vec<String>,
    pub strips: BTreeMap<String, StripConfig>,
    pub monitor: MonitorConfig,
}

// [COR-20]
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct MonitorConfig {
    pub enabled: bool,
    pub device: String,
}

impl Default for MonitorConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            device: String::new(),
        }
    }
}

// [COR-17]
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct StripConfig {
    pub fader: u8,
    pub muted: bool,
    pub buses: u8,
    pub role: String,
}

impl Default for StripConfig {
    fn default() -> Self {
        Self {
            fader: 84,
            muted: false,
            buses: 0b1100,
            role: "mic".to_owned(),
        }
    }
}

// [COR-13]
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct PlatformsConfig {
    pub twitch: TwitchConfig,
}

// [COR-14]
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct TwitchConfig {
    pub client_id: String,
}

// [COR-15]
pub fn is_valid_client_id(value: &str) -> bool {
    (20..=64).contains(&value.len()) && value.chars().all(|c| c.is_ascii_alphanumeric())
}

// [COR-08]
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Appearance {
    pub glass: bool,
    pub accent: String,
    pub wallpaper: String,
    pub wallpaper_image: Option<String>,
    pub blur: f32,
    pub opacity: f32,
    pub dim: f32,
}

// [COR-55]
pub const WALLPAPERS: [&str; 4] = ["nebuleuse", "aurore", "crepuscule", "ardoise"];

impl Appearance {
    // [COR-56]
    pub fn clamped(mut self) -> Self {
        let custom = self.wallpaper == "image" && self.wallpaper_image.is_some();
        if !custom && !WALLPAPERS.contains(&self.wallpaper.as_str()) {
            self.wallpaper = WALLPAPERS[0].to_owned();
        }
        if self
            .wallpaper_image
            .as_deref()
            .is_some_and(|n| !is_wallpaper_file(n))
        {
            self.wallpaper_image = None;
            if self.wallpaper == "image" {
                self.wallpaper = WALLPAPERS[0].to_owned();
            }
        }
        let finite = |v: f32, d: f32| if v.is_finite() { v } else { d };
        self.blur = finite(self.blur, 22.0).clamp(0.0, 40.0);
        self.opacity = finite(self.opacity, 0.48).clamp(0.15, 0.95);
        self.dim = finite(self.dim, 0.0).clamp(0.0, 0.85);
        self
    }
}

// [COR-57]
pub fn is_wallpaper_file(name: &str) -> bool {
    let Some(rest) = name.strip_prefix("background-") else {
        return false;
    };
    let Some((stamp, ext)) = rest.split_once('.') else {
        return false;
    };
    !stamp.is_empty()
        && stamp.chars().all(|c| c.is_ascii_digit())
        && WALLPAPER_EXTENSIONS.contains(&ext)
}

pub const WALLPAPER_EXTENSIONS: [&str; 5] = ["jpg", "jpeg", "png", "webp", "avif"];

// [COR-09]
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct ModuleConfig {
    pub loaded: bool,
    pub settings: serde_json::Value,
}

impl Default for UserConfig {
    fn default() -> Self {
        Self {
            version: CONFIG_VERSION,
            appearance: Appearance::default(),
            modules: BTreeMap::new(),
            platforms: PlatformsConfig::default(),
            audio: AudioConfig::default(),
            output: OutputConfig::default(),
            scenes: crate::SceneCollection::default(),
            aura: AuraConfig::default(),
            hotkeys: Vec::new(),
            updates: UpdatesConfig::default(),
        }
    }
}

impl Default for Appearance {
    fn default() -> Self {
        Self {
            glass: true,
            accent: "#5b7cfa".to_owned(),
            wallpaper: "nebuleuse".to_owned(),
            wallpaper_image: None,
            blur: 22.0,
            opacity: 0.48,
            dim: 0.0,
        }
    }
}

impl UserConfig {
    // [COR-10]
    pub fn from_json(raw: &str) -> Result<Self, ConfigError> {
        let mut config: Self = serde_json::from_str(raw)?;
        if config.version > CONFIG_VERSION {
            return Err(ConfigError::TooRecent {
                found: config.version,
                supported: CONFIG_VERSION,
            });
        }
        config.version = CONFIG_VERSION;
        config.appearance = config.appearance.clamped();
        config.aura = config.aura.normalized();
        config.hotkeys = clean_hotkeys(std::mem::take(&mut config.hotkeys));
        if config.updates.skipped.as_ref().is_some_and(|v| {
            v.len() > 32
                || !v
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || ".-+".contains(c))
        }) {
            config.updates.skipped = None;
        }
        Ok(config)
    }

    // [COR-11]
    pub fn to_json(&self) -> Result<String, ConfigError> {
        Ok(serde_json::to_string_pretty(self)?)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn une_ancienne_configuration_garde_les_choix_de_l_utilisateur() {
        let ancienne = r#"{ "version": 1, "appearance": { "glass": false } }"#;
        let config = UserConfig::from_json(ancienne).unwrap();
        assert!(!config.appearance.glass);
        assert_eq!(config.appearance.accent, "#5b7cfa");
    }

    #[test]
    fn les_champs_inconnus_ne_bloquent_pas_le_chargement() {
        let config = UserConfig::from_json(r#"{ "champ_futur": 42 }"#).unwrap();
        assert_eq!(config, UserConfig::default());
    }

    #[test]
    fn une_configuration_trop_recente_est_refusee_sans_etre_ecrasee() {
        let err = UserConfig::from_json(r#"{ "version": 99 }"#).unwrap_err();
        assert!(matches!(err, ConfigError::TooRecent { found: 99, .. }));
    }

    #[test]
    fn ancienne_config_de_diffusion_migree() {
        let raw =
            r#"{ "output": { "service": "kick", "server": "rtmps://x.live-video.net:443/app/" } }"#;
        let out = UserConfig::from_json(raw).unwrap().output.normalized();
        assert_eq!(
            out.servers.get("kick").map(String::as_str),
            Some("rtmps://x.live-video.net:443/app/")
        );
        assert_eq!(out.targets, vec!["kick".to_owned()]);
        assert!(out.server.is_empty());
    }

    #[test]
    fn identifiant_client_twitch_valide() {
        assert!(is_valid_client_id("abcdefghij0123456789abcdefghij"));
        assert!(!is_valid_client_id("trop-court"));
        assert!(!is_valid_client_id("abcdefghij0123456789<script>"));
    }

    #[test]
    fn aller_retour_json_sans_perte() {
        let mut config = UserConfig::default();
        config.modules.insert(
            "gamebar".to_owned(),
            ModuleConfig {
                loaded: true,
                settings: serde_json::json!({ "orientation": "verticale" }),
            },
        );
        let relu = UserConfig::from_json(&config.to_json().unwrap()).unwrap();
        assert_eq!(relu, config);
    }

    #[test]
    fn apparence_bornee() {
        let a = Appearance {
            wallpaper: "inconnu".into(),
            wallpaper_image: Some("../secret.png".into()),
            blur: 500.0,
            opacity: f32::NAN,
            dim: -1.0,
            ..Appearance::default()
        }
        .clamped();
        assert_eq!(a.wallpaper, "nebuleuse");
        assert_eq!(a.wallpaper_image, None);
        assert_eq!((a.blur, a.opacity, a.dim), (40.0, 0.48, 0.0));
        let b = Appearance {
            wallpaper: "image".into(),
            wallpaper_image: Some("background-1764790000000.webp".into()),
            ..Appearance::default()
        }
        .clamped();
        assert_eq!(b.wallpaper, "image");
        assert!(!is_wallpaper_file("background-12.exe"));
        assert!(!is_wallpaper_file("background-.png"));
    }

    #[test]
    fn ancienne_apparence_lue() {
        let c = UserConfig::from_json(r##"{"version":1,"appearance":{"glass":false,"accent":"#ff0000","wallpaper":"nebuleuse"}}"##).unwrap();
        assert!(!c.appearance.glass);
        assert_eq!(c.appearance.blur, 22.0);
    }

    #[test]
    fn raccourcis_controles() {
        let h = |a: &str, k: &str| Hotkey {
            action: a.into(),
            keys: k.into(),
        };
        assert!(h("stream", "Control+Shift+F9").valid());
        assert!(h("scene:12", "F13").valid());
        assert!(h("mute:input:default", "Alt+KeyM").valid());
        assert!(!h("scene:x", "F1").valid());
        assert!(!h("rm -rf", "F1").valid());
        assert!(!h("stream", "").valid());
        assert!(!h("stream", "Ctrl+<").valid());
        let list = clean_hotkeys(vec![
            h("stream", "F9"),
            h("record", "f9"),
            h("inconnu", "F1"),
            h("record", "F10"),
        ]);
        assert_eq!(list, vec![h("stream", "F9"), h("record", "F10")]);
    }
}
