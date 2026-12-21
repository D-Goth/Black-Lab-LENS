use lens_core::ExternalText;
use serde::Serialize;

use crate::Platform;

// [PLT-11]
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum PlatformEvent {
    Chat {
        platform: Platform,
        user: ExternalText,
        text: ExternalText,
        color: Option<String>,
    },
    Follow {
        platform: Platform,
        user: ExternalText,
    },
    Subscribe {
        platform: Platform,
        user: ExternalText,
        tier: String,
    },
    Raid {
        platform: Platform,
        from: ExternalText,
        viewers: u64,
    },
    Resub {
        platform: Platform,
        user: ExternalText,
        months: u64,
    },
    GiftSubs {
        platform: Platform,
        user: Option<ExternalText>,
        count: u64,
    },
    Cheer {
        platform: Platform,
        user: Option<ExternalText>,
        bits: u64,
    },
    Live {
        platform: Platform,
        live: bool,
    },
    Stats {
        platform: Platform,
        live: bool,
        viewers: Option<u64>,
        followers: Option<u64>,
        started_at: Option<String>,
    },
    Status {
        platform: Platform,
        status: ConnectionStatus,
    },
}

// [PLT-12]
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(tag = "state", rename_all = "snake_case")]
pub enum ConnectionStatus {
    Disconnected,
    Connecting,
    Connected { login: ExternalText },
    Error { message: String },
}

// [PLT-13]
pub fn sanitize_color(raw: &str) -> Option<String> {
    let hex = raw.strip_prefix('#')?;
    (hex.len() == 6 && hex.chars().all(|c| c.is_ascii_hexdigit())).then(|| format!("#{hex}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn une_couleur_valide_est_gardee() {
        assert_eq!(sanitize_color("#FF1654"), Some("#FF1654".to_owned()));
    }

    #[test]
    fn une_couleur_piegee_est_refusee() {
        assert_eq!(sanitize_color("red;background:url(x)"), None);
        assert_eq!(sanitize_color("#FF16"), None);
        assert_eq!(sanitize_color(""), None);
    }

    #[test]
    fn serialisation_pour_l_interface() {
        let e = PlatformEvent::Follow {
            platform: Platform::Twitch,
            user: ExternalText::username("Nyx"),
        };
        let json = serde_json::to_string(&e).unwrap();
        assert_eq!(
            json,
            r#"{"kind":"follow","platform":"twitch","user":"Nyx"}"#
        );
    }
}
