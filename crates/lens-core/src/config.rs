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
}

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
}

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
        }
    }
}

impl Default for Appearance {
    fn default() -> Self {
        Self {
            glass: true,
            accent: "#5b7cfa".to_owned(),
            wallpaper: "nebuleuse".to_owned(),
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
}
