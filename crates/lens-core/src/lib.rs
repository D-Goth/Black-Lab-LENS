mod config;
mod text;

pub use config::{Appearance, ConfigError, ModuleConfig, UserConfig};
pub use text::{ExternalText, MAX_MESSAGE_CHARS, MAX_TITLE_CHARS, MAX_USERNAME_CHARS};
