mod devices;
mod dsp;
mod engine;
mod meter;
mod mixer;
mod resample;
mod ring;

pub use devices::{DeviceInfo, InputCapture, OutputPlayback, list_inputs, list_outputs};
pub use dsp::{
    FADER_MAX, FADER_UNITY, MAX_DB, MIN_DB, db_to_fader, db_to_gain, fader_to_db, gain_to_db,
};
pub use engine::{BLOCK_FRAMES, BLOCK_SAMPLES, EngineInput, MixEngine};
pub use meter::{LevelReading, Loudness, SharedLevels, block_levels};
pub use mixer::{Bus, BusSet, ChannelRole, ChannelStrip, mix_block};
pub use resample::{ENGINE_CHANNELS, ENGINE_RATE, Resampler};
pub use ring::SampleRing;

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
