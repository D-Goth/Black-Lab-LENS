use serde_json::Value;

use super::{HELIX_BASE, TwitchError};
use crate::Secret;

// [PLT-29]
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StreamInfo {
    pub viewers: u64,
    pub started_at: String,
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
