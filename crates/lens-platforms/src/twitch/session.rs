use std::sync::{Arc, Mutex as StdMutex};
use std::time::Duration;

use futures_util::StreamExt;
use lens_core::ExternalText;
use tokio::sync::{Mutex, mpsc};
use tokio::task::JoinHandle;
use tokio_tungstenite::tungstenite::Message;

use super::eventsub::{WsMessage, parse_ws_message};
use super::helix::Helix;
use super::oauth::{Identity, refresh, validate};
use super::{EVENTSUB_URL, TwitchError};
use crate::{
    ConnectionStatus, CredentialStore, Platform, PlatformEvent, Secret, TokenSet, now_secs,
};

pub type SharedStore = Arc<StdMutex<Box<dyn CredentialStore>>>;
pub type EventSink = mpsc::UnboundedSender<PlatformEvent>;

const STATS_EVERY: Duration = Duration::from_secs(30);
const REFRESH_MARGIN_SECS: u64 = 300;
const BACKOFF_SECS: [u64; 5] = [5, 5, 10, 10, 30];

// [PLT-40]
pub struct TwitchSession {
    handle: JoinHandle<()>,
}

impl TwitchSession {
    pub fn start(
        http: reqwest::Client,
        client_id: String,
        tokens: TokenSet,
        store: SharedStore,
        sink: EventSink,
    ) -> Self {
        let ctx = Arc::new(Ctx {
            http,
            client_id,
            tokens: Mutex::new(tokens),
            store,
            sink,
        });
        Self {
            handle: tokio::spawn(run(ctx)),
        }
    }

    pub fn is_finished(&self) -> bool {
        self.handle.is_finished()
    }
}

impl Drop for TwitchSession {
    fn drop(&mut self) {
        self.handle.abort();
    }
}

struct AbortOnDrop(JoinHandle<()>);

impl Drop for AbortOnDrop {
    fn drop(&mut self) {
        self.0.abort();
    }
}

struct Ctx {
    http: reqwest::Client,
    client_id: String,
    tokens: Mutex<TokenSet>,
    store: SharedStore,
    sink: EventSink,
}

impl Ctx {
    fn emit(&self, event: PlatformEvent) -> bool {
        self.sink.send(event).is_ok()
    }

    fn status(&self, status: ConnectionStatus) {
        self.emit(PlatformEvent::Status {
            platform: Platform::Twitch,
            status,
        });
    }

    async fn access(&self) -> Secret {
        self.tokens.lock().await.access.clone()
    }

    // [PLT-41]
    async fn refresh_tokens(&self) -> Result<(), TwitchError> {
        let mut tokens = self.tokens.lock().await;
        let fresh = refresh(&self.http, &self.client_id, &tokens, now_secs()).await?;
        let secret = fresh.to_secret()?;
        if let Ok(mut store) = self.store.lock() {
            store.set(Platform::Twitch, secret)?;
        }
        *tokens = fresh;
        Ok(())
    }

    // [PLT-42]
    async fn identity(&self) -> Result<Identity, TwitchError> {
        let expiring = self
            .tokens
            .lock()
            .await
            .expires_within(now_secs(), REFRESH_MARGIN_SECS);
        if expiring {
            self.refresh_tokens().await?;
        }
        let tokens = self.tokens.lock().await.clone();
        match validate(&self.http, &tokens).await {
            Err(TwitchError::Unauthorized) => {
                self.refresh_tokens().await?;
                let tokens = self.tokens.lock().await.clone();
                validate(&self.http, &tokens).await
            }
            other => other,
        }
    }
}

// [PLT-43]
async fn run(ctx: Arc<Ctx>) {
    ctx.status(ConnectionStatus::Connecting);
    let identity = match ctx.identity().await {
        Ok(identity) => identity,
        Err(err) => {
            ctx.status(ConnectionStatus::Error {
                message: err.to_string(),
            });
            return;
        }
    };
    ctx.status(ConnectionStatus::Connected {
        login: ExternalText::username(&identity.login),
    });

    let _stats = AbortOnDrop(tokio::spawn(stats_loop(
        ctx.clone(),
        identity.user_id.clone(),
    )));
    let err = eventsub_loop(&ctx, &identity.user_id).await;
    ctx.status(ConnectionStatus::Error {
        message: err.to_string(),
    });
}

// [PLT-44]
async fn stats_loop(ctx: Arc<Ctx>, user_id: String) {
    loop {
        let access = ctx.access().await;
        let helix = Helix {
            http: &ctx.http,
            client_id: &ctx.client_id,
            access: &access,
        };
        let result = async {
            let followers = helix.followers_total(&user_id).await?;
            let stream = helix.stream(&user_id).await?;
            Ok::<_, TwitchError>((followers, stream))
        }
        .await;

        match result {
            Ok((followers, stream)) => {
                let sent = ctx.emit(PlatformEvent::Stats {
                    platform: Platform::Twitch,
                    live: stream.is_some(),
                    viewers: stream.as_ref().map(|s| s.viewers),
                    followers: Some(followers),
                    started_at: stream.map(|s| s.started_at),
                });
                if !sent {
                    return;
                }
            }
            Err(TwitchError::Unauthorized) => {
                if ctx.refresh_tokens().await.is_err() {
                    return;
                }
                continue;
            }
            Err(_) => {}
        }
        tokio::time::sleep(STATS_EVERY).await;
    }
}

enum Next {
    Reconnect(String),
    Restart,
}

// [PLT-45]
async fn eventsub_loop(ctx: &Ctx, user_id: &str) -> TwitchError {
    let mut url = EVENTSUB_URL.to_owned();
    let mut fresh = true;
    let mut attempt = 0usize;
    loop {
        match eventsub_once(ctx, user_id, &url, fresh).await {
            Ok(Next::Reconnect(next)) => {
                url = next;
                fresh = false;
                attempt = 0;
                continue;
            }
            Err(TwitchError::Unauthorized) => {
                if let Err(err) = ctx.refresh_tokens().await {
                    return err;
                }
            }
            Err(TwitchError::Credential(err)) => return TwitchError::Credential(err),
            Ok(Next::Restart) | Err(_) => {}
        }
        if ctx.sink.is_closed() {
            return TwitchError::Http("session arrêtée".to_owned());
        }
        url = EVENTSUB_URL.to_owned();
        fresh = true;
        let wait = BACKOFF_SECS[attempt.min(BACKOFF_SECS.len() - 1)];
        attempt += 1;
        tokio::time::sleep(Duration::from_secs(wait)).await;
    }
}

// [PLT-46]
fn subscriptions(user_id: &str) -> Vec<(&'static str, &'static str, serde_json::Value)> {
    use serde_json::json;
    vec![
        (
            "channel.chat.message",
            "1",
            json!({ "broadcaster_user_id": user_id, "user_id": user_id }),
        ),
        (
            "channel.follow",
            "2",
            json!({ "broadcaster_user_id": user_id, "moderator_user_id": user_id }),
        ),
        (
            "channel.subscribe",
            "1",
            json!({ "broadcaster_user_id": user_id }),
        ),
        (
            "channel.subscription.message",
            "1",
            json!({ "broadcaster_user_id": user_id }),
        ),
        (
            "channel.subscription.gift",
            "1",
            json!({ "broadcaster_user_id": user_id }),
        ),
        (
            "channel.cheer",
            "1",
            json!({ "broadcaster_user_id": user_id }),
        ),
        (
            "channel.raid",
            "1",
            json!({ "to_broadcaster_user_id": user_id }),
        ),
        (
            "stream.online",
            "1",
            json!({ "broadcaster_user_id": user_id }),
        ),
        (
            "stream.offline",
            "1",
            json!({ "broadcaster_user_id": user_id }),
        ),
    ]
}

// [PLT-47]
async fn eventsub_once(
    ctx: &Ctx,
    user_id: &str,
    url: &str,
    fresh: bool,
) -> Result<Next, TwitchError> {
    let (mut ws, _) = tokio_tungstenite::connect_async(url)
        .await
        .map_err(|e| TwitchError::Http(e.to_string()))?;

    let welcome = tokio::time::timeout(Duration::from_secs(15), next_text(&mut ws))
        .await
        .map_err(|_| TwitchError::Http("pas de message de bienvenue".to_owned()))??;
    let (session_id, keepalive_secs) = match parse_ws_message(&welcome)? {
        WsMessage::Welcome {
            session_id,
            keepalive_secs,
        } => (session_id, keepalive_secs),
        _ => return Ok(Next::Restart),
    };

    if fresh {
        let access = ctx.access().await;
        let helix = Helix {
            http: &ctx.http,
            client_id: &ctx.client_id,
            access: &access,
        };
        for (kind, version, condition) in subscriptions(user_id) {
            if let Err(TwitchError::Unauthorized) =
                helix.subscribe(&session_id, kind, version, condition).await
            {
                return Err(TwitchError::Unauthorized);
            }
        }
    }

    let silence = Duration::from_secs(keepalive_secs.saturating_add(10));
    loop {
        let raw = match tokio::time::timeout(silence, next_text(&mut ws)).await {
            Ok(Ok(raw)) => raw,
            Ok(Err(_)) | Err(_) => return Ok(Next::Restart),
        };
        match parse_ws_message(&raw) {
            Ok(WsMessage::Notification(Some(event))) => {
                if !ctx.emit(event) {
                    return Ok(Next::Restart);
                }
            }
            Ok(WsMessage::Reconnect { url }) => return Ok(Next::Reconnect(url)),
            Ok(_) => {}
            Err(TwitchError::UntrustedUrl(_)) => return Ok(Next::Restart),
            Err(_) => {}
        }
    }
}

async fn next_text<S>(ws: &mut S) -> Result<String, TwitchError>
where
    S: futures_util::Stream<Item = Result<Message, tokio_tungstenite::tungstenite::Error>> + Unpin,
{
    while let Some(msg) = ws.next().await {
        match msg.map_err(|e| TwitchError::Http(e.to_string()))? {
            Message::Text(text) => return Ok(text.to_string()),
            Message::Close(_) => return Err(TwitchError::Http("connexion fermée".to_owned())),
            _ => {}
        }
    }
    Err(TwitchError::Http("connexion fermée".to_owned()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn abonnements_pour_la_chaine() {
        let subs = subscriptions("123");
        assert_eq!(subs.len(), 9);
        let chat = subs
            .iter()
            .find(|(k, _, _)| *k == "channel.chat.message")
            .unwrap();
        assert_eq!(chat.2["user_id"], "123");
        let follow = subs
            .iter()
            .find(|(k, _, _)| *k == "channel.follow")
            .unwrap();
        assert_eq!(follow.1, "2");
    }
}
