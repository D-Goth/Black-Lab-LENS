mod devices;
mod dsp;
mod meter;
mod mixer;

pub use devices::{DeviceInfo, InputCapture, list_inputs, list_outputs};
pub use dsp::{
    FADER_MAX, FADER_UNITY, MAX_DB, MIN_DB, db_to_fader, db_to_gain, fader_to_db, gain_to_db,
};
pub use meter::{LevelReading, Loudness, SharedLevels, block_levels};
pub use mixer::{Bus, BusSet, ChannelRole, ChannelStrip, mix_block};

// [AUD-01]
#[derive(Debug, thiserror::Error)]
pub enum AudioError {
    #[error("le micro n'est jamais renvoyé dans le casque ou les enceintes")]
    MicMonitorBlocked,
    #[error("périphérique audio : {0}")]
    Device(String),
    #[error("périphérique introuvable : {0}")]
    NotFound(String),
}
