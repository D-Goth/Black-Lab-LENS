mod audio_feed;
mod capture;
mod ffmpeg;
mod flv;
mod hub;
mod pause;
mod pipeline;
mod preview;
mod replay;
mod rtmp;
mod service;
mod vault;

pub use audio_feed::{AudioFeed, AudioPull, MIXER_CHANNELS, MixerAudio};
pub use capture::{
    CaptureFeed, CaptureSpec, FrameFormat, ScreenGrab, VideoDevice, capture_args, capture_format,
    list_video_devices, parse_dshow_devices,
};
pub use ffmpeg::{
    AudioSource, EncodeSettings, Encoder, FfProgress, FfmpegInfo, Sink, TargetOs, VideoSource,
    build_args, detect_encoders, locate_ffmpeg,
};
pub use flv::{FlvReader, FlvTag};
pub use hub::{Subscription, TagHub};
pub use pause::PauseClock;
pub use pipeline::{FrameSink, JobSnapshot, OutputJob, StreamTarget, TargetSnapshot, can_pause};
pub use replay::{replay_parts, save_replay};
pub use rtmp::{NetStats, RtmpTarget, parse_target, publish_loop};
pub use service::{Service, mask_key, validate_server_url, validate_stream_key};
pub use vault::StreamKeyVault;

// [OUT-01]
#[derive(Debug, thiserror::Error)]
pub enum OutputError {
    #[error("FFmpeg introuvable : installez-le ou indiquez son chemin dans Paramètres › Diffusion")]
    FfmpegMissing,
    #[error("FFmpeg : {0}")]
    Ffmpeg(String),
    #[error("réseau : {0}")]
    Network(String),
    #[error("le serveur a refusé la diffusion : {0}")]
    Rejected(String),
    #[error("connexion sécurisée impossible : {0}")]
    Tls(String),
    #[error("adresse du serveur invalide : {0}")]
    InvalidUrl(String),
    #[error("clé de stream invalide")]
    InvalidKey,
    #[error("aucune clé de stream enregistrée pour ce service")]
    MissingKey,
    #[error("trousseau du système : {0}")]
    Vault(String),
    #[error("protocole RTMP : {0}")]
    Protocol(String),
}
