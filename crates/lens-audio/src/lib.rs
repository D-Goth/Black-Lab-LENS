mod analysis;
mod aura;
mod devices;
mod dsp;
mod engine;
mod meter;
mod mixer;
#[cfg(target_os = "linux")]
mod pipewire;
mod resample;
mod ring;
mod system;

pub use analysis::{
    GONIO_POINTS, SCOPE_FRAMES, SPECTRUM_BANDS, Scope, correlation, goniometer, spectrum,
};
pub use aura::{AURA_AUDIO_PORT, aura_now_playing, set_aura_password, valid_host};
pub use devices::{DeviceInfo, InputCapture, OutputPlayback, list_inputs, list_outputs};
pub use dsp::{
    FADER_MAX, FADER_UNITY, MAX_DB, MIN_DB, db_to_fader, db_to_gain, fader_to_db, gain_to_db,
};
pub use engine::{AudioTap, BLOCK_FRAMES, BLOCK_SAMPLES, EngineInput, MixEngine, TAP_CHANNELS};
pub use meter::{LevelReading, Loudness, SharedLevels, block_levels};
pub use mixer::{Bus, BusSet, ChannelRole, ChannelStrip, mix_block, mix_where};
pub use resample::{ENGINE_CHANNELS, ENGINE_RATE, Resampler};
pub use ring::SampleRing;
pub use system::{
    BLAST_EXE, RunningApp, SystemSource, blast_exe, desktop_excludes_self, exe_name, running_apps,
    same_exe,
};

// [AUD-01]
#[derive(Debug, thiserror::Error)]
pub enum AudioError {
    #[error("le micro n'est jamais renvoyé dans le casque ou les enceintes")]
    MicMonitorBlocked,
    #[error("ce son passe déjà par vos enceintes : pas de renvoi en écoute (écho)")]
    SystemMonitorBlocked,
    #[error("périphérique audio : {0}")]
    Device(String),
    #[error("périphérique introuvable : {0}")]
    NotFound(String),
}
