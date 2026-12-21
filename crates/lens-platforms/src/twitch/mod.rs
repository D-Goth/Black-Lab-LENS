mod account;
mod eventsub;
mod helix;
mod oauth;
mod session;

pub use account::{
    Authorized, authorize, channel_info, fetch_stream_key, search_categories, send_chat_message,
    update_channel_info,
};
pub use eventsub::{
    WsMessage, event_from_notification, is_trusted_reconnect_url, parse_ws_message,
};
pub use helix::{
    Category, ChannelInfo, Helix, StreamInfo, parse_categories, parse_channel, parse_chat_drop,
    parse_followers_total, parse_stream, parse_stream_key,
};
pub use oauth::{
    DeviceAuthorization, Identity, PollOutcome, is_trusted_verification_uri, parse_device_response,
    parse_token_response, parse_validate_response, poll_token, refresh, request_device_code,
    revoke, validate,
};
pub use session::TwitchSession;

use crate::CredentialError;

// [PLT-14]
pub const AUTH_BASE: &str = "https://id.twitch.tv/oauth2";
pub const HELIX_BASE: &str = "https://api.twitch.tv/helix";
pub const EVENTSUB_URL: &str = "wss://eventsub.wss.twitch.tv/ws";

// [PLT-15]
pub const SCOPES: &[&str] = &[
    "user:read:chat",
    "user:write:chat",
    "moderator:read:followers",
    "channel:read:subscriptions",
    "channel:manage:broadcast",
    "channel:read:stream_key",
    "bits:read",
];

pub const STREAM_KEY_SCOPE: &str = "channel:read:stream_key";
pub const CHAT_WRITE_SCOPE: &str = "user:write:chat";
pub const BROADCAST_SCOPE: &str = "channel:manage:broadcast";

// [PLT-16]
#[derive(Debug, thiserror::Error)]
pub enum TwitchError {
    #[error("réseau : {0}")]
    Http(String),
    #[error("Twitch a répondu {status} : {message}")]
    Api { status: u16, message: String },
    #[error("réponse de Twitch illisible : {0}")]
    Parse(String),
    #[error("le code d'activation a expiré, recommencez la connexion")]
    Expired,
    #[error("connexion refusée sur Twitch")]
    Denied,
    #[error("session Twitch expirée, reconnectez votre compte")]
    Unauthorized,
    #[error("adresse non autorisée : {0}")]
    UntrustedUrl(String),
    #[error(
        "autorisation « {0} » manquante : reconnectez votre compte Twitch dans Paramètres › Comptes"
    )]
    MissingScope(&'static str),
    #[error(transparent)]
    Credential(#[from] CredentialError),
}

impl From<reqwest::Error> for TwitchError {
    fn from(err: reqwest::Error) -> Self {
        let reason = if err.is_timeout() {
            "Twitch ne répond pas (délai dépassé)".to_owned()
        } else if err.is_connect() || err.is_request() {
            "impossible de joindre Twitch, vérifiez votre connexion".to_owned()
        } else {
            err.without_url().to_string()
        };
        TwitchError::Http(reason)
    }
}

impl From<serde_json::Error> for TwitchError {
    fn from(err: serde_json::Error) -> Self {
        TwitchError::Parse(err.to_string())
    }
}
