use serde::{Deserialize, Serialize};

use super::{AUTH_BASE, SCOPES, TwitchError};
use crate::{Secret, TokenSet};

// [PLT-17]
#[derive(Debug, Clone, Serialize)]
pub struct DeviceAuthorization {
    #[serde(skip)]
    pub device_code: Secret,
    pub user_code: String,
    pub verification_uri: String,
    pub expires_in: u64,
    pub interval: u64,
}

// [PLT-18]
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PollOutcome {
    Pending,
    SlowDown,
    Granted(TokenSet),
}

// [PLT-19]
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Identity {
    pub login: String,
    pub user_id: String,
    pub expires_in: u64,
    pub scopes: Vec<String>,
}

#[derive(Deserialize)]
struct RawDevice {
    device_code: String,
    user_code: String,
    verification_uri: String,
    expires_in: u64,
    interval: u64,
}

#[derive(Deserialize)]
struct RawToken {
    access_token: String,
    refresh_token: Option<String>,
    expires_in: u64,
    #[serde(default)]
    scope: Vec<String>,
}

#[derive(Deserialize)]
struct RawError {
    #[serde(default)]
    message: String,
}

#[derive(Deserialize)]
struct RawValidate {
    login: String,
    user_id: String,
    expires_in: u64,
    #[serde(default)]
    scopes: Vec<String>,
}

// [PLT-20]
pub fn is_trusted_verification_uri(uri: &str) -> bool {
    uri.starts_with("https://www.twitch.tv/activate") || uri.starts_with("https://id.twitch.tv/")
}

// [PLT-21]
pub fn parse_device_response(status: u16, body: &str) -> Result<DeviceAuthorization, TwitchError> {
    if status != 200 {
        return Err(api_error(status, body));
    }
    let raw: RawDevice = serde_json::from_str(body)?;
    if !is_trusted_verification_uri(&raw.verification_uri) {
        return Err(TwitchError::UntrustedUrl(raw.verification_uri));
    }
    if raw.user_code.is_empty()
        || raw.user_code.len() > 32
        || !raw
            .user_code
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-')
    {
        return Err(TwitchError::Parse("code d'activation inattendu".to_owned()));
    }
    Ok(DeviceAuthorization {
        device_code: Secret::new(raw.device_code),
        user_code: raw.user_code,
        verification_uri: raw.verification_uri,
        expires_in: raw.expires_in,
        interval: raw.interval.clamp(1, 60),
    })
}

// [PLT-22]
pub fn parse_token_response(status: u16, body: &str, now: u64) -> Result<PollOutcome, TwitchError> {
    if status == 200 {
        let raw: RawToken = serde_json::from_str(body)?;
        return Ok(PollOutcome::Granted(TokenSet {
            access: Secret::new(raw.access_token),
            refresh: raw.refresh_token.map(Secret::new),
            expires_at: now.saturating_add(raw.expires_in),
            scopes: raw.scope,
        }));
    }
    let message = serde_json::from_str::<RawError>(body)
        .map(|e| e.message)
        .unwrap_or_default();
    match message.as_str() {
        "authorization_pending" => Ok(PollOutcome::Pending),
        "slow_down" => Ok(PollOutcome::SlowDown),
        "expired_token" | "invalid device code" => Err(TwitchError::Expired),
        "access_denied" => Err(TwitchError::Denied),
        _ if status == 400 && message.contains("Invalid refresh token") => {
            Err(TwitchError::Unauthorized)
        }
        _ => Err(api_error(status, body)),
    }
}

// [PLT-23]
pub fn parse_validate_response(status: u16, body: &str) -> Result<Identity, TwitchError> {
    match status {
        200 => {
            let raw: RawValidate = serde_json::from_str(body)?;
            Ok(Identity {
                login: raw.login,
                user_id: raw.user_id,
                expires_in: raw.expires_in,
                scopes: raw.scopes,
            })
        }
        401 => Err(TwitchError::Unauthorized),
        _ => Err(api_error(status, body)),
    }
}

fn api_error(status: u16, body: &str) -> TwitchError {
    let message = serde_json::from_str::<RawError>(body)
        .map(|e| e.message)
        .unwrap_or_else(|_| "réponse inattendue".to_owned());
    TwitchError::Api { status, message }
}

// [PLT-24]
pub async fn request_device_code(
    http: &reqwest::Client,
    client_id: &str,
) -> Result<DeviceAuthorization, TwitchError> {
    let scopes = SCOPES.join(" ");
    let resp = http
        .post(format!("{AUTH_BASE}/device"))
        .form(&[("client_id", client_id), ("scopes", scopes.as_str())])
        .send()
        .await?;
    let status = resp.status().as_u16();
    parse_device_response(status, &resp.text().await?)
}

// [PLT-25]
pub async fn poll_token(
    http: &reqwest::Client,
    client_id: &str,
    device: &DeviceAuthorization,
    now: u64,
) -> Result<PollOutcome, TwitchError> {
    let scopes = SCOPES.join(" ");
    let resp = http
        .post(format!("{AUTH_BASE}/token"))
        .form(&[
            ("client_id", client_id),
            ("scopes", scopes.as_str()),
            ("device_code", device.device_code.expose()),
            ("grant_type", "urn:ietf:params:oauth:grant-type:device_code"),
        ])
        .send()
        .await?;
    let status = resp.status().as_u16();
    parse_token_response(status, &resp.text().await?, now)
}

// [PLT-26]
pub async fn refresh(
    http: &reqwest::Client,
    client_id: &str,
    tokens: &TokenSet,
    now: u64,
) -> Result<TokenSet, TwitchError> {
    let Some(refresh_token) = &tokens.refresh else {
        return Err(TwitchError::Unauthorized);
    };
    let resp = http
        .post(format!("{AUTH_BASE}/token"))
        .form(&[
            ("client_id", client_id),
            ("grant_type", "refresh_token"),
            ("refresh_token", refresh_token.expose()),
        ])
        .send()
        .await?;
    let status = resp.status().as_u16();
    if status == 400 || status == 401 {
        return Err(TwitchError::Unauthorized);
    }
    match parse_token_response(status, &resp.text().await?, now)? {
        PollOutcome::Granted(t) => Ok(t),
        _ => Err(TwitchError::Unauthorized),
    }
}

// [PLT-27]
pub async fn validate(http: &reqwest::Client, tokens: &TokenSet) -> Result<Identity, TwitchError> {
    let resp = http
        .get(format!("{AUTH_BASE}/validate"))
        .header("Authorization", format!("OAuth {}", tokens.access.expose()))
        .send()
        .await?;
    let status = resp.status().as_u16();
    parse_validate_response(status, &resp.text().await?)
}

// [PLT-28]
pub async fn revoke(
    http: &reqwest::Client,
    client_id: &str,
    tokens: &TokenSet,
) -> Result<(), TwitchError> {
    let resp = http
        .post(format!("{AUTH_BASE}/revoke"))
        .form(&[("client_id", client_id), ("token", tokens.access.expose())])
        .send()
        .await?;
    match resp.status().as_u16() {
        200 | 400 => Ok(()),
        status => Err(api_error(status, &resp.text().await.unwrap_or_default())),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn code_d_activation_valide() {
        let body = r#"{"device_code":"dc","expires_in":1800,"interval":5,"user_code":"ABCDEFGH","verification_uri":"https://www.twitch.tv/activate?device-code=ABCDEFGH"}"#;
        let d = parse_device_response(200, body).unwrap();
        assert_eq!(d.user_code, "ABCDEFGH");
        assert_eq!(d.interval, 5);
        assert_eq!(d.device_code.expose(), "dc");
    }

    #[test]
    fn une_adresse_d_activation_etrangere_est_refusee() {
        let body = r#"{"device_code":"dc","expires_in":1800,"interval":5,"user_code":"ABCD","verification_uri":"https://evil.example/activate"}"#;
        assert!(matches!(
            parse_device_response(200, body),
            Err(TwitchError::UntrustedUrl(_))
        ));
    }

    #[test]
    fn le_code_d_activation_ne_sort_jamais_en_json() {
        let body = r#"{"device_code":"secret-dc","expires_in":1800,"interval":5,"user_code":"ABCD","verification_uri":"https://www.twitch.tv/activate"}"#;
        let json = serde_json::to_string(&parse_device_response(200, body).unwrap()).unwrap();
        assert!(!json.contains("secret-dc"));
    }

    #[test]
    fn attente_puis_ralentir_puis_accord() {
        let pending = r#"{"status":400,"message":"authorization_pending"}"#;
        let slow = r#"{"status":400,"message":"slow_down"}"#;
        let ok = r#"{"access_token":"a","refresh_token":"r","expires_in":14000,"scope":["user:read:chat"],"token_type":"bearer"}"#;
        assert_eq!(
            parse_token_response(400, pending, 0).unwrap(),
            PollOutcome::Pending
        );
        assert_eq!(
            parse_token_response(400, slow, 0).unwrap(),
            PollOutcome::SlowDown
        );
        let PollOutcome::Granted(t) = parse_token_response(200, ok, 100).unwrap() else {
            panic!("accord attendu");
        };
        assert_eq!(t.expires_at, 14_100);
        assert_eq!(t.refresh.unwrap().expose(), "r");
    }

    #[test]
    fn code_expire_ou_refuse() {
        assert!(matches!(
            parse_token_response(400, r#"{"status":400,"message":"expired_token"}"#, 0),
            Err(TwitchError::Expired)
        ));
        assert!(matches!(
            parse_token_response(400, r#"{"status":400,"message":"access_denied"}"#, 0),
            Err(TwitchError::Denied)
        ));
    }

    #[test]
    fn validation_du_jeton() {
        let body =
            r#"{"client_id":"x","login":"dgoth","scopes":[],"user_id":"123","expires_in":5000}"#;
        let id = parse_validate_response(200, body).unwrap();
        assert_eq!(id.login, "dgoth");
        assert_eq!(id.user_id, "123");
        assert!(matches!(
            parse_validate_response(401, "{}"),
            Err(TwitchError::Unauthorized)
        ));
    }
}
