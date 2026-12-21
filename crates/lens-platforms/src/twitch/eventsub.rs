use lens_core::ExternalText;
use serde_json::Value;

use super::TwitchError;
use crate::{Platform, PlatformEvent, sanitize_color};

// [PLT-36]
#[derive(Debug, Clone, PartialEq)]
pub enum WsMessage {
    Welcome {
        session_id: String,
        keepalive_secs: u64,
    },
    Keepalive,
    Notification(Option<PlatformEvent>),
    Reconnect {
        url: String,
    },
    Revocation {
        kind: String,
    },
    Unknown,
}

// [PLT-37]
pub fn is_trusted_reconnect_url(url: &str) -> bool {
    url.starts_with("wss://eventsub.wss.twitch.tv/")
}

// [PLT-38]
pub fn parse_ws_message(raw: &str) -> Result<WsMessage, TwitchError> {
    let value: Value = serde_json::from_str(raw)?;
    let kind = value
        .pointer("/metadata/message_type")
        .and_then(Value::as_str)
        .unwrap_or_default();
    let text = |ptr: &str| {
        value
            .pointer(ptr)
            .and_then(Value::as_str)
            .map(str::to_owned)
    };

    Ok(match kind {
        "session_welcome" => WsMessage::Welcome {
            session_id: text("/payload/session/id")
                .ok_or_else(|| TwitchError::Parse("session sans identifiant".to_owned()))?,
            keepalive_secs: value
                .pointer("/payload/session/keepalive_timeout_seconds")
                .and_then(Value::as_u64)
                .unwrap_or(10),
        },
        "session_keepalive" => WsMessage::Keepalive,
        "session_reconnect" => {
            let url = text("/payload/session/reconnect_url").unwrap_or_default();
            if !is_trusted_reconnect_url(&url) {
                return Err(TwitchError::UntrustedUrl(url));
            }
            WsMessage::Reconnect { url }
        }
        "revocation" => WsMessage::Revocation {
            kind: text("/payload/subscription/type").unwrap_or_default(),
        },
        "notification" => {
            let sub = text("/metadata/subscription_type").unwrap_or_default();
            let event = value
                .pointer("/payload/event")
                .cloned()
                .unwrap_or(Value::Null);
            WsMessage::Notification(event_from_notification(&sub, &event))
        }
        _ => WsMessage::Unknown,
    })
}

// [PLT-39]
pub fn event_from_notification(kind: &str, event: &Value) -> Option<PlatformEvent> {
    let s = |key: &str| event.get(key).and_then(Value::as_str).unwrap_or_default();
    let flag = |key: &str| event.get(key).and_then(Value::as_bool).unwrap_or(false);
    let number = |key: &str| event.get(key).and_then(Value::as_u64).unwrap_or(0);
    let named = || {
        (!flag("is_anonymous") && !s("user_name").is_empty())
            .then(|| ExternalText::username(s("user_name")))
    };
    let platform = Platform::Twitch;
    match kind {
        "channel.chat.message" => Some(PlatformEvent::Chat {
            platform,
            user: ExternalText::username(s("chatter_user_name")),
            text: ExternalText::message(
                event
                    .pointer("/message/text")
                    .and_then(Value::as_str)
                    .unwrap_or_default(),
            ),
            color: sanitize_color(s("color")),
        }),
        "channel.follow" => Some(PlatformEvent::Follow {
            platform,
            user: ExternalText::username(s("user_name")),
        }),
        "channel.subscribe" if !flag("is_gift") => Some(PlatformEvent::Subscribe {
            platform,
            user: ExternalText::username(s("user_name")),
            tier: tier_label(s("tier")).to_owned(),
        }),
        // [PLT-66]
        "channel.subscription.message" => Some(PlatformEvent::Resub {
            platform,
            user: ExternalText::username(s("user_name")),
            months: number("cumulative_months").max(1),
        }),
        "channel.subscription.gift" => Some(PlatformEvent::GiftSubs {
            platform,
            user: named(),
            count: number("total").max(1),
        }),
        "channel.cheer" => Some(PlatformEvent::Cheer {
            platform,
            user: named(),
            bits: number("bits"),
        }),
        "channel.raid" => Some(PlatformEvent::Raid {
            platform,
            from: ExternalText::username(s("from_broadcaster_user_name")),
            viewers: event.get("viewers").and_then(Value::as_u64).unwrap_or(0),
        }),
        "stream.online" => Some(PlatformEvent::Live {
            platform,
            live: true,
        }),
        "stream.offline" => Some(PlatformEvent::Live {
            platform,
            live: false,
        }),
        _ => None,
    }
}

fn tier_label(raw: &str) -> &'static str {
    match raw {
        "2000" => "Tier 2",
        "3000" => "Tier 3",
        _ => "Tier 1",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn message_de_bienvenue() {
        let raw = r#"{"metadata":{"message_id":"x","message_type":"session_welcome","message_timestamp":"t"},"payload":{"session":{"id":"AQoQ","status":"connected","keepalive_timeout_seconds":10,"reconnect_url":null}}}"#;
        assert_eq!(
            parse_ws_message(raw).unwrap(),
            WsMessage::Welcome {
                session_id: "AQoQ".to_owned(),
                keepalive_secs: 10
            }
        );
    }

    #[test]
    fn message_de_chat_nettoye() {
        let raw = r##"{"metadata":{"message_type":"notification","subscription_type":"channel.chat.message"},"payload":{"event":{"chatter_user_name":"Nyx\u202E","color":"#FF1654","message":{"text":"salut\nà tous <b>"}}}}"##;
        let WsMessage::Notification(Some(PlatformEvent::Chat {
            user, text, color, ..
        })) = parse_ws_message(raw).unwrap()
        else {
            panic!("message de chat attendu");
        };
        assert_eq!(user.as_str(), "Nyx");
        assert_eq!(text.as_str(), "salut à tous <b>");
        assert_eq!(color.as_deref(), Some("#FF1654"));
    }

    #[test]
    fn follow_sub_raid() {
        let follow =
            event_from_notification("channel.follow", &serde_json::json!({"user_name": "Ordis"}));
        assert!(matches!(follow, Some(PlatformEvent::Follow { .. })));
        let sub = event_from_notification(
            "channel.subscribe",
            &serde_json::json!({"user_name": "Lotus", "tier": "2000"}),
        );
        assert!(matches!(sub, Some(PlatformEvent::Subscribe { ref tier, .. }) if tier == "Tier 2"));
        let raid = event_from_notification(
            "channel.raid",
            &serde_json::json!({"from_broadcaster_user_name": "Teshin", "viewers": 42}),
        );
        assert!(matches!(
            raid,
            Some(PlatformEvent::Raid { viewers: 42, .. })
        ));
    }

    #[test]
    fn cadeaux_bits_reabonnements() {
        let gifted = event_from_notification(
            "channel.subscribe",
            &serde_json::json!({"user_name": "Lotus", "is_gift": true}),
        );
        assert!(gifted.is_none());
        let gift = event_from_notification(
            "channel.subscription.gift",
            &serde_json::json!({"user_name": "Ordis", "total": 5, "is_anonymous": false}),
        );
        assert!(matches!(
            gift,
            Some(PlatformEvent::GiftSubs {
                count: 5,
                user: Some(_),
                ..
            })
        ));
        let anon = event_from_notification(
            "channel.cheer",
            &serde_json::json!({"user_name": null, "bits": 100, "is_anonymous": true}),
        );
        assert!(matches!(
            anon,
            Some(PlatformEvent::Cheer {
                bits: 100,
                user: None,
                ..
            })
        ));
        let resub = event_from_notification(
            "channel.subscription.message",
            &serde_json::json!({"user_name": "Teshin", "cumulative_months": 14}),
        );
        assert!(matches!(
            resub,
            Some(PlatformEvent::Resub { months: 14, .. })
        ));
    }

    #[test]
    fn reconnexion_vers_un_domaine_etranger_refusee() {
        let raw = r#"{"metadata":{"message_type":"session_reconnect"},"payload":{"session":{"reconnect_url":"wss://evil.example/ws"}}}"#;
        assert!(matches!(
            parse_ws_message(raw),
            Err(TwitchError::UntrustedUrl(_))
        ));
    }

    #[test]
    fn evenement_inconnu_ignore() {
        let raw = r#"{"metadata":{"message_type":"notification","subscription_type":"channel.ban"},"payload":{"event":{}}}"#;
        assert_eq!(
            parse_ws_message(raw).unwrap(),
            WsMessage::Notification(None)
        );
    }
}
