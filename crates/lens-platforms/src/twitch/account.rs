use super::helix::Helix;
use super::oauth::{refresh, validate};
use super::{STREAM_KEY_SCOPE, TwitchError};
use crate::{Secret, TokenSet, now_secs};

// [PLT-50]
pub async fn fetch_stream_key(
    http: &reqwest::Client,
    client_id: &str,
    tokens: TokenSet,
) -> Result<(Secret, Option<TokenSet>), TwitchError> {
    let mut tokens = tokens;
    let mut refreshed = false;
    if tokens.expires_within(now_secs(), 300) {
        tokens = refresh(http, client_id, &tokens, now_secs()).await?;
        refreshed = true;
    }
    let identity = match validate(http, &tokens).await {
        Err(TwitchError::Unauthorized) if !refreshed => {
            tokens = refresh(http, client_id, &tokens, now_secs()).await?;
            refreshed = true;
            validate(http, &tokens).await?
        }
        other => other?,
    };
    if !identity.scopes.iter().any(|s| s == STREAM_KEY_SCOPE) {
        return Err(TwitchError::MissingScope(STREAM_KEY_SCOPE));
    }
    let helix = Helix {
        http,
        client_id,
        access: &tokens.access,
    };
    let key = helix.stream_key(&identity.user_id).await?;
    Ok((key, refreshed.then_some(tokens)))
}
