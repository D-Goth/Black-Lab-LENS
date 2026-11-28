mod config;
mod text;

pub use config::{
    Appearance, AudioConfig, ConfigError, ModuleConfig, MonitorConfig, OutputConfig,
    PlatformsConfig, StripConfig, TwitchConfig, UserConfig, is_valid_client_id,
};
pub use text::{ExternalText, MAX_MESSAGE_CHARS, MAX_TITLE_CHARS, MAX_USERNAME_CHARS};
