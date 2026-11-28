use super::helix::{Category, ChannelInfo, Helix};
use super::oauth::{Identity, refresh, validate};
use super::{BROADCAST_SCOPE, CHAT_WRITE_SCOPE, STREAM_KEY_SCOPE, TwitchError};
use crate::{Secret, TokenSet, now_secs};

// [PLT-60]
pub struct Authorized {
    pub tokens: TokenSet,
    pub identity: Identity,
    pub refreshed: bool,
}

impl Authorized {
    fn helix<'a>(&'a self, http: &'a reqwest::Client, client_id: &'a str) -> Helix<'a> {
        Helix {
            http,
            client_id,
            access: &self.tokens.access,
        }
    }

    fn renewed(self) -> Option<TokenSet> {
        self.refreshed.then_some(self.tokens)
    }
}

// [PLT-61]
pub async fn authorize(
    http: &reqwest::Client,
    client_id: &str,
    tokens: TokenSet,
    scope: &'static str,
) -> Result<Authorized, TwitchError> {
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
    if !identity.scopes.iter().any(|s| s == scope) {
        return Err(TwitchError::MissingScope(scope));
    }
    Ok(Authorized {
        tokens,
        identity,
        refreshed,
    })
}

// [PLT-50]
pub async fn fetch_stream_key(
    http: &reqwest::Client,
    client_id: &str,
    tokens: TokenSet,
) -> Result<(Secret, Option<TokenSet>), TwitchError> {
    let auth = authorize(http, client_id, tokens, STREAM_KEY_SCOPE).await?;
    let key = auth
        .helix(http, client_id)
        .stream_key(&auth.identity.user_id)
        .await?;
    Ok((key, auth.renewed()))
}

// [PLT-62]
pub async fn send_chat_message(
    http: &reqwest::Client,
    client_id: &str,
    tokens: TokenSet,
    message: &str,
) -> Result<Option<TokenSet>, TwitchError> {
    let auth = authorize(http, client_id, tokens, CHAT_WRITE_SCOPE).await?;
    let me = auth.identity.user_id.as_str();
    auth.helix(http, client_id)
        .send_chat(me, me, message)
        .await?;
    Ok(auth.renewed())
}

// [PLT-63]
pub async fn channel_info(
    http: &reqwest::Client,
    client_id: &str,
    tokens: TokenSet,
) -> Result<(ChannelInfo, Option<TokenSet>), TwitchError> {
    let auth = authorize(http, client_id, tokens, BROADCAST_SCOPE).await?;
    let info = auth
        .helix(http, client_id)
        .channel(&auth.identity.user_id)
        .await?;
    Ok((info, auth.renewed()))
}

// [PLT-64]
pub async fn update_channel_info(
    http: &reqwest::Client,
    client_id: &str,
    tokens: TokenSet,
    info: &ChannelInfo,
) -> Result<Option<TokenSet>, TwitchError> {
    let auth = authorize(http, client_id, tokens, BROADCAST_SCOPE).await?;
    auth.helix(http, client_id)
        .update_channel(
            &auth.identity.user_id,
            &info.title,
            &info.category_id,
            &info.language,
        )
        .await?;
    Ok(auth.renewed())
}

// [PLT-65]
pub async fn search_categories(
    http: &reqwest::Client,
    client_id: &str,
    tokens: TokenSet,
    query: &str,
) -> Result<(Vec<Category>, Option<TokenSet>), TwitchError> {
    let auth = authorize(http, client_id, tokens, BROADCAST_SCOPE).await?;
    let found = auth.helix(http, client_id).search_categories(query).await?;
    Ok((found, auth.renewed()))
}
