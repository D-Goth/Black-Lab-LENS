use serde_json::Value;

use super::{HELIX_BASE, TwitchError};
use crate::Secret;

// [PLT-29]
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StreamInfo {
    pub viewers: u64,
    pub started_at: String,
}

// [PLT-51]
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct ChannelInfo {
    pub title: String,
    pub category_id: String,
    pub category: String,
    pub language: String,
}

// [PLT-52]
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct Category {
    pub id: String,
    pub name: String,
}

// [PLT-30]
pub struct Helix<'a> {
    pub http: &'a reqwest::Client,
    pub client_id: &'a str,
    pub access: &'a Secret,
}

impl Helix<'_> {
    async fn get(&self, path: &str, query: &[(&str, &str)]) -> Result<Value, TwitchError> {
        let resp = self
            .http
            .get(format!("{HELIX_BASE}/{path}"))
            .query(query)
            .header("Client-Id", self.client_id)
            .bearer_auth(self.access.expose())
            .send()
            .await?;
        read_json(resp).await
    }

    // [PLT-31]
    pub async fn followers_total(&self, broadcaster_id: &str) -> Result<u64, TwitchError> {
        let body = self
            .get(
                "channels/followers",
                &[("broadcaster_id", broadcaster_id), ("first", "1")],
            )
            .await?;
        Ok(parse_followers_total(&body))
    }

    // [PLT-32]
    pub async fn stream(&self, user_id: &str) -> Result<Option<StreamInfo>, TwitchError> {
        let body = self.get("streams", &[("user_id", user_id)]).await?;
        Ok(parse_stream(&body))
    }

    // [PLT-48]
    pub async fn stream_key(&self, broadcaster_id: &str) -> Result<Secret, TwitchError> {
        let body = self
            .get("streams/key", &[("broadcaster_id", broadcaster_id)])
            .await?;
        parse_stream_key(&body)
            .ok_or_else(|| TwitchError::Parse("clé de stream absente".to_owned()))
    }

    // [PLT-53]
    pub async fn send_chat(
        &self,
        broadcaster_id: &str,
        sender_id: &str,
        message: &str,
    ) -> Result<(), TwitchError> {
        let body = serde_json::json!({
            "broadcaster_id": broadcaster_id,
            "sender_id": sender_id,
            "message": message,
        });
        let resp = self
            .http
            .post(format!("{HELIX_BASE}/chat/messages"))
            .header("Client-Id", self.client_id)
            .bearer_auth(self.access.expose())
            .json(&body)
            .send()
            .await?;
        let body = read_json(resp).await?;
        match parse_chat_drop(&body) {
            None => Ok(()),
            Some(reason) => Err(TwitchError::Api {
                status: 200,
                message: format!("message refusé : {reason}"),
            }),
        }
    }

    // [PLT-54]
    pub async fn channel(&self, broadcaster_id: &str) -> Result<ChannelInfo, TwitchError> {
        let body = self
            .get("channels", &[("broadcaster_id", broadcaster_id)])
            .await?;
        parse_channel(&body).ok_or_else(|| TwitchError::Parse("chaîne introuvable".to_owned()))
    }

    // [PLT-55]
    pub async fn update_channel(
        &self,
        broadcaster_id: &str,
        title: &str,
        category_id: &str,
        language: &str,
    ) -> Result<(), TwitchError> {
        let body = serde_json::json!({
            "title": title,
            "game_id": category_id,
            "broadcaster_language": language,
        });
        let resp = self
            .http
            .patch(format!("{HELIX_BASE}/channels"))
            .query(&[("broadcaster_id", broadcaster_id)])
            .header("Client-Id", self.client_id)
            .bearer_auth(self.access.expose())
            .json(&body)
            .send()
            .await?;
        match resp.status().as_u16() {
            204 => Ok(()),
            401 => Err(TwitchError::Unauthorized),
            status => Err(TwitchError::Api {
                status,
                message: "modification de la chaîne refusée".to_owned(),
            }),
        }
    }

    // [PLT-56]
    pub async fn search_categories(&self, query: &str) -> Result<Vec<Category>, TwitchError> {
        let body = self
            .get("search/categories", &[("query", query), ("first", "10")])
            .await?;
        Ok(parse_categories(&body))
    }

    // [PLT-33]
    pub async fn subscribe(
        &self,
        session_id: &str,
        kind: &str,
        version: &str,
        condition: Value,
    ) -> Result<(), TwitchError> {
        let body = serde_json::json!({
            "type": kind,
            "version": version,
            "condition": condition,
            "transport": { "method": "websocket", "session_id": session_id },
        });
        let resp = self
            .http
            .post(format!("{HELIX_BASE}/eventsub/subscriptions"))
            .header("Client-Id", self.client_id)
            .bearer_auth(self.access.expose())
            .json(&body)
            .send()
            .await?;
        match resp.status().as_u16() {
            202 => Ok(()),
            401 => Err(TwitchError::Unauthorized),
            status => Err(TwitchError::Api {
                status,
                message: format!("abonnement {kind} refusé"),
            }),
        }
    }
}

async fn read_json(resp: reqwest::Response) -> Result<Value, TwitchError> {
    match resp.status().as_u16() {
        200 => Ok(serde_json::from_str(&resp.text().await?)?),
        401 => Err(TwitchError::Unauthorized),
        status => Err(TwitchError::Api {
            status,
            message: "requête Helix refusée".to_owned(),
        }),
    }
}

// [PLT-34]
pub fn parse_followers_total(body: &Value) -> u64 {
    body.get("total").and_then(Value::as_u64).unwrap_or(0)
}

// [PLT-35]
pub fn parse_stream(body: &Value) -> Option<StreamInfo> {
    let first = body.get("data")?.as_array()?.first()?;
    if first.get("type").and_then(Value::as_str) != Some("live") {
        return None;
    }
    Some(StreamInfo {
        viewers: first
            .get("viewer_count")
            .and_then(Value::as_u64)
            .unwrap_or(0),
        started_at: first
            .get("started_at")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .chars()
            .take(40)
            .collect(),
    })
}

// [PLT-49]
pub fn parse_stream_key(body: &Value) -> Option<Secret> {
    let key = body
        .get("data")?
        .as_array()?
        .first()?
        .get("stream_key")?
        .as_str()?;
    (!key.is_empty() && key.len() <= 256 && key.chars().all(|c| c.is_ascii_graphic()))
        .then(|| Secret::new(key))
}

fn text_field(item: &Value, key: &str, max: usize) -> String {
    lens_core::ExternalText::new(
        item.get(key).and_then(Value::as_str).unwrap_or_default(),
        max,
    )
    .as_str()
    .to_owned()
}

// [PLT-57]
pub fn parse_chat_drop(body: &Value) -> Option<String> {
    let first = body.get("data")?.as_array()?.first()?;
    if first.get("is_sent").and_then(Value::as_bool) == Some(true) {
        return None;
    }
    let reason = first
        .get("drop_reason")
        .map(|r| text_field(r, "message", lens_core::MAX_MESSAGE_CHARS))
        .filter(|r| !r.is_empty())
        .unwrap_or_else(|| "raison inconnue".to_owned());
    Some(reason)
}

// [PLT-58]
pub fn parse_channel(body: &Value) -> Option<ChannelInfo> {
    let first = body.get("data")?.as_array()?.first()?;
    Some(ChannelInfo {
        title: text_field(first, "title", lens_core::MAX_TITLE_CHARS),
        category_id: text_field(first, "game_id", 32),
        category: text_field(first, "game_name", 100),
        language: text_field(first, "broadcaster_language", 8),
    })
}

// [PLT-59]
pub fn parse_categories(body: &Value) -> Vec<Category> {
    body.get("data")
        .and_then(Value::as_array)
        .map(|items| {
            items
                .iter()
                .map(|i| Category {
                    id: text_field(i, "id", 32),
                    name: text_field(i, "name", 100),
                })
                .filter(|c| !c.id.is_empty() && c.id.chars().all(|ch| ch.is_ascii_digit()))
                .take(10)
                .collect()
        })
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cle_de_stream_lue_et_verifiee() {
        let ok = serde_json::json!({"data": [{"stream_key": "live_123_abc"}]});
        assert_eq!(parse_stream_key(&ok).unwrap().expose(), "live_123_abc");
        assert!(parse_stream_key(&serde_json::json!({"data": [{"stream_key": "a b"}]})).is_none());
        assert!(parse_stream_key(&serde_json::json!({"data": []})).is_none());
    }

    #[test]
    fn message_de_chat_refuse() {
        let ok = serde_json::json!({"data": [{"message_id": "1", "is_sent": true}]});
        assert!(parse_chat_drop(&ok).is_none());
        let ko = serde_json::json!({"data": [{"is_sent": false, "drop_reason": {"code": "msg_duplicate", "message": "Doublon\u{202E}"}}]});
        assert_eq!(parse_chat_drop(&ko).as_deref(), Some("Doublon"));
    }

    #[test]
    fn infos_de_chaine() {
        let body = serde_json::json!({"data": [{"title": "Run <b>Warframe</b>", "game_id": "459931", "game_name": "Warframe", "broadcaster_language": "fr"}]});
        let c = parse_channel(&body).unwrap();
        assert_eq!(c.title, "Run <b>Warframe</b>");
        assert_eq!(c.category_id, "459931");
        assert_eq!(c.language, "fr");
    }

    #[test]
    fn categories_filtrees() {
        let body = serde_json::json!({"data": [
            {"id": "459931", "name": "Warframe"},
            {"id": "abc", "name": "Faux"},
            {"name": "Sans id"}
        ]});
        let cats = parse_categories(&body);
        assert_eq!(cats.len(), 1);
        assert_eq!(cats[0].name, "Warframe");
    }

    #[test]
    fn total_des_followers() {
        let body = serde_json::json!({"total": 1284, "data": [], "pagination": {}});
        assert_eq!(parse_followers_total(&body), 1284);
        assert_eq!(parse_followers_total(&serde_json::json!({})), 0);
    }

    #[test]
    fn stream_en_direct() {
        let body = serde_json::json!({"data": [{"type": "live", "viewer_count": 842, "started_at": "2026-11-28T03:00:00Z"}]});
        assert_eq!(
            parse_stream(&body),
            Some(StreamInfo {
                viewers: 842,
                started_at: "2026-11-28T03:00:00Z".to_owned()
            })
        );
    }

    #[test]
    fn hors_ligne() {
        assert_eq!(parse_stream(&serde_json::json!({"data": []})), None);
    }
}
