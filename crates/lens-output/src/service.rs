use serde::{Deserialize, Serialize};

use crate::OutputError;

// [OUT-02]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Service {
    Twitch,
    YouTube,
    Kick,
    Custom,
}

impl Service {
    pub const ALL: [Service; 4] = [
        Service::Twitch,
        Service::YouTube,
        Service::Kick,
        Service::Custom,
    ];

    pub fn key(self) -> &'static str {
        match self {
            Service::Twitch => "twitch",
            Service::YouTube => "youtube",
            Service::Kick => "kick",
            Service::Custom => "custom",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Service::Twitch => "Twitch",
            Service::YouTube => "YouTube (RTMPS)",
            Service::Kick => "Kick",
            Service::Custom => "Personnalisé",
        }
    }

    pub fn parse(raw: &str) -> Option<Self> {
        Service::ALL.into_iter().find(|s| s.key() == raw)
    }

    // [OUT-03]
    pub fn default_server(self) -> Option<&'static str> {
        match self {
            Service::Twitch => Some("rtmp://live.twitch.tv/app"),
            Service::YouTube => Some("rtmps://a.rtmps.youtube.com:443/live2"),
            Service::Kick | Service::Custom => None,
        }
    }
}

// [OUT-04]
pub fn validate_server_url(url: &str) -> Result<(), OutputError> {
    let url = url.trim();
    let rest = url
        .strip_prefix("rtmps://")
        .or_else(|| url.strip_prefix("rtmp://"))
        .ok_or_else(|| {
            OutputError::InvalidUrl("doit commencer par rtmp:// ou rtmps://".to_owned())
        })?;
    if url.len() > 512 {
        return Err(OutputError::InvalidUrl("trop longue".to_owned()));
    }
    if url
        .chars()
        .any(|c| c.is_whitespace() || c.is_control() || matches!(c, '"' | '\'' | '`' | '\\'))
    {
        return Err(OutputError::InvalidUrl("caractère interdit".to_owned()));
    }
    let host = rest.split(['/', ':']).next().unwrap_or_default();
    if host.is_empty() {
        return Err(OutputError::InvalidUrl("serveur manquant".to_owned()));
    }
    Ok(())
}

// [OUT-05]
pub fn validate_stream_key(key: &str) -> Result<(), OutputError> {
    if key.is_empty() || key.len() > 256 || !key.chars().all(|c| c.is_ascii_graphic()) {
        return Err(OutputError::InvalidKey);
    }
    Ok(())
}

// [OUT-06]
pub fn mask_key(key: &str) -> String {
    let tail: String = key
        .chars()
        .rev()
        .take(4)
        .collect::<Vec<_>>()
        .into_iter()
        .rev()
        .collect();
    format!("••••••••{tail}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn serveurs_par_defaut() {
        assert_eq!(
            Service::Twitch.default_server(),
            Some("rtmp://live.twitch.tv/app")
        );
        assert!(
            Service::YouTube
                .default_server()
                .unwrap()
                .starts_with("rtmps://")
        );
        assert_eq!(Service::Kick.default_server(), None);
    }

    #[test]
    fn adresses_acceptees_et_refusees() {
        assert!(
            validate_server_url("rtmps://fa723fc1b171.global-contribute.live-video.net:443/app/")
                .is_ok()
        );
        assert!(validate_server_url("rtmp://127.0.0.1:1935/app").is_ok());
        assert!(validate_server_url("https://twitch.tv").is_err());
        assert!(validate_server_url("rtmp://").is_err());
        assert!(validate_server_url("rtmp://host/app\" -f null").is_err());
    }

    #[test]
    fn cles_acceptees_et_refusees() {
        assert!(validate_stream_key("live_123456789_AbCdEf?bandwidthtest=true").is_ok());
        assert!(validate_stream_key("").is_err());
        assert!(validate_stream_key("cle avec espace").is_err());
        assert!(validate_stream_key("clé").is_err());
    }

    #[test]
    fn cle_masquee() {
        assert_eq!(mask_key("live_123_abcd"), "••••••••abcd");
    }
}
