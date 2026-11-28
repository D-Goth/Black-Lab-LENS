use std::sync::{Arc, Mutex as StdMutex};
use std::time::Duration;

use lens_platforms::twitch::{
    DeviceAuthorization, PollOutcome, TwitchError, TwitchSession, fetch_stream_key,
    is_trusted_verification_uri, poll_token, request_device_code, revoke,
};
use lens_platforms::{
    ConnectionStatus, CredentialStore, KeyringStore, Platform, PlatformEvent, TokenSet, now_secs,
};
use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager, State};
use tokio::sync::{Mutex, mpsc};

use crate::state::AppState;

type Shared = Mutex<PlatformManager>;
type AppShared = StdMutex<AppState>;
type SharedStore = Arc<StdMutex<Box<dyn CredentialStore>>>;

pub const EVENT_CHANNEL: &str = "lens://event";
pub const STATUS_CHANNEL: &str = "lens://platforms";
const PLATFORM_MODULES: [&str; 3] = ["chat", "stats", "gamebar"];

// [APP-28]
#[derive(Debug, Clone, Serialize)]
pub struct TwitchView {
    pub client_id: String,
    pub state: &'static str,
    pub login: Option<String>,
    pub user_code: Option<String>,
    pub message: Option<String>,
}

enum Phase {
    Idle,
    Pending {
        auth: DeviceAuthorization,
        task: tauri::async_runtime::JoinHandle<()>,
    },
    Active(TwitchSession),
}

// [APP-29]
pub struct PlatformManager {
    http: reqwest::Client,
    store: SharedStore,
    sink: mpsc::UnboundedSender<PlatformEvent>,
    phase: Phase,
    login: Option<String>,
    message: Option<String>,
}

impl PlatformManager {
    pub fn new(sink: mpsc::UnboundedSender<PlatformEvent>) -> Self {
        let http = reqwest::Client::builder()
            .user_agent(concat!("Black-Lab-LENS/", env!("CARGO_PKG_VERSION")))
            .timeout(Duration::from_secs(20))
            .build()
            .unwrap_or_default();
        Self {
            http,
            store: Arc::new(StdMutex::new(Box::new(KeyringStore))),
            sink,
            phase: Phase::Idle,
            login: None,
            message: None,
        }
    }

    fn stored_tokens(&self) -> Option<TokenSet> {
        let store = self.store.lock().ok()?;
        let secret = store.get(Platform::Twitch).ok()??;
        TokenSet::from_secret(&secret).ok()
    }

    fn view(&self, client_id: &str) -> TwitchView {
        let (state, user_code) = match &self.phase {
            Phase::Pending { auth, .. } => ("pending", Some(auth.user_code.clone())),
            Phase::Active(session) if !session.is_finished() => {
                if self.login.is_some() {
                    ("connected", None)
                } else {
                    ("connecting", None)
                }
            }
            _ if self.stored_tokens().is_some() => ("paused", None),
            _ => ("disconnected", None),
        };
        TwitchView {
            client_id: client_id.to_owned(),
            state,
            login: self.login.clone(),
            user_code,
            message: self.message.clone(),
        }
    }

    // [APP-30]
    fn sync(&mut self, client_id: Option<String>, wanted: bool) {
        let running = matches!(&self.phase, Phase::Active(s) if !s.is_finished());
        match (client_id, wanted, running) {
            (Some(client_id), true, false) => {
                if matches!(self.phase, Phase::Pending { .. }) {
                    return;
                }
                if let Some(tokens) = self.stored_tokens() {
                    self.message = None;
                    self.phase = Phase::Active(TwitchSession::start(
                        self.http.clone(),
                        client_id,
                        tokens,
                        self.store.clone(),
                        self.sink.clone(),
                    ));
                }
            }
            (_, false, true) | (None, _, true) => {
                self.phase = Phase::Idle;
            }
            _ => {}
        }
    }
}

fn app_snapshot(app: &AppHandle) -> (Option<String>, String, bool) {
    let Some(shared) = app.try_state::<AppShared>() else {
        return (None, String::new(), false);
    };
    let Ok(state) = shared.lock() else {
        return (None, String::new(), false);
    };
    let client_id = state.twitch_client_id();
    let raw = client_id.clone().unwrap_or_default();
    let wanted = PLATFORM_MODULES.iter().any(|m| state.is_loaded(m));
    (client_id, raw, wanted)
}

// [APP-31]
pub async fn sync_and_notify(app: &AppHandle) {
    let (client_id, raw, wanted) = app_snapshot(app);
    let Some(shared) = app.try_state::<Shared>() else {
        return;
    };
    let mut manager = shared.lock().await;
    manager.sync(client_id, wanted);
    let _ = app.emit(STATUS_CHANNEL, manager.view(&raw));
}

// [APP-32]
fn wanted_modules(event: &PlatformEvent) -> &'static [&'static str] {
    match event {
        PlatformEvent::Chat { .. } => &["chat"],
        PlatformEvent::Follow { .. }
        | PlatformEvent::Subscribe { .. }
        | PlatformEvent::Raid { .. } => &["chat", "gamebar"],
        PlatformEvent::Live { .. } | PlatformEvent::Stats { .. } => &["stats", "gamebar"],
        PlatformEvent::Status { .. } => &[],
    }
}

// [APP-33]
pub fn spawn_forwarder(app: AppHandle, mut rx: mpsc::UnboundedReceiver<PlatformEvent>) {
    tauri::async_runtime::spawn(async move {
        while let Some(event) = rx.recv().await {
            if let PlatformEvent::Status { status, .. } = &event {
                if let Some(shared) = app.try_state::<Shared>() {
                    let mut manager = shared.lock().await;
                    match status {
                        ConnectionStatus::Connected { login } => {
                            manager.login = Some(login.to_string());
                            manager.message = None;
                        }
                        ConnectionStatus::Error { message } => {
                            manager.login = None;
                            manager.message = Some(message.clone());
                        }
                        ConnectionStatus::Connecting | ConnectionStatus::Disconnected => {}
                    }
                    let (_, raw, _) = app_snapshot(&app);
                    let _ = app.emit(STATUS_CHANNEL, manager.view(&raw));
                }
                continue;
            }
            let allowed = app
                .try_state::<AppShared>()
                .and_then(|s| {
                    s.lock()
                        .ok()
                        .map(|s| wanted_modules(&event).iter().any(|m| s.is_loaded(m)))
                })
                .unwrap_or(false);
            if allowed {
                let _ = app.emit(EVENT_CHANNEL, &event);
            }
        }
    });
}

// [APP-34]
async fn poll_until_granted(app: AppHandle, client_id: String, auth: DeviceAuthorization) {
    let Some(shared) = app.try_state::<Shared>() else {
        return;
    };
    let http = shared.lock().await.http.clone();
    let deadline = now_secs().saturating_add(auth.expires_in);
    let mut interval = auth.interval;

    let outcome = loop {
        tokio::time::sleep(Duration::from_secs(interval)).await;
        if now_secs() > deadline {
            break Err(TwitchError::Expired);
        }
        match poll_token(&http, &client_id, &auth, now_secs()).await {
            Ok(PollOutcome::Pending) => {}
            Ok(PollOutcome::SlowDown) => interval = interval.saturating_add(5).min(60),
            Ok(PollOutcome::Granted(tokens)) => break Ok(tokens),
            Err(TwitchError::Http(_)) => {}
            Err(err) => break Err(err),
        }
    };

    {
        let mut manager = shared.lock().await;
        manager.phase = Phase::Idle;
        match outcome {
            Ok(tokens) => {
                let saved = tokens
                    .to_secret()
                    .map_err(|e| e.to_string())
                    .and_then(|secret| {
                        manager
                            .store
                            .lock()
                            .map_err(|_| "trousseau verrouillé".to_owned())
                            .and_then(|mut s| {
                                s.set(Platform::Twitch, secret).map_err(|e| e.to_string())
                            })
                    });
                manager.message = saved.err();
            }
            Err(err) => manager.message = Some(err.to_string()),
        }
    }
    sync_and_notify(&app).await;
}

fn current_view(app: &AppHandle, manager: &PlatformManager) -> TwitchView {
    let (_, raw, _) = app_snapshot(app);
    manager.view(&raw)
}

// [APP-90]
pub fn twitch_account_linked() -> bool {
    KeyringStore.get(Platform::Twitch).ok().flatten().is_some()
}

// [APP-91]
pub async fn twitch_stream_key(app: &AppHandle) -> Result<Option<String>, String> {
    let (client_id, _, _) = app_snapshot(app);
    let Some(client_id) = client_id else {
        return Ok(None);
    };
    let shared = app.state::<Shared>();
    let (http, store, tokens) = {
        let manager = shared.lock().await;
        (
            manager.http.clone(),
            manager.store.clone(),
            manager.stored_tokens(),
        )
    };
    let Some(tokens) = tokens else {
        return Ok(None);
    };
    let (key, refreshed) = fetch_stream_key(&http, &client_id, tokens)
        .await
        .map_err(|e| e.to_string())?;
    if let Some(fresh) = refreshed
        && let Ok(secret) = fresh.to_secret()
        && let Ok(mut store) = store.lock()
    {
        let _ = store.set(Platform::Twitch, secret);
    }
    Ok(Some(key.expose().to_owned()))
}

// [APP-35]
#[tauri::command]
pub async fn platforms_status(
    app: AppHandle,
    shared: State<'_, Shared>,
) -> Result<TwitchView, String> {
    Ok(current_view(&app, &*shared.lock().await))
}

// [APP-36]
#[tauri::command]
pub async fn twitch_set_client_id(
    app: AppHandle,
    app_state: State<'_, AppShared>,
    client_id: String,
) -> Result<TwitchView, String> {
    if client_id.len() > 128 {
        return Err("Client ID invalide".to_owned());
    }
    app_state
        .lock()
        .map_err(|_| "état interne indisponible".to_owned())?
        .set_twitch_client_id(&client_id)?;
    sync_and_notify(&app).await;
    let shared = app.state::<Shared>();
    Ok(current_view(&app, &*shared.lock().await))
}

// [APP-37]
#[tauri::command]
pub async fn twitch_login(app: AppHandle, shared: State<'_, Shared>) -> Result<TwitchView, String> {
    let (client_id, _, _) = app_snapshot(&app);
    let client_id = client_id.ok_or("Renseigne d'abord le Client ID de ton application Twitch")?;
    let mut manager = shared.lock().await;
    if matches!(manager.phase, Phase::Pending { .. }) {
        return Ok(current_view(&app, &manager));
    }
    let auth = request_device_code(&manager.http, &client_id)
        .await
        .map_err(|e| e.to_string())?;
    let task =
        tauri::async_runtime::spawn(poll_until_granted(app.clone(), client_id, auth.clone()));
    manager.message = None;
    manager.phase = Phase::Pending { auth, task };
    let view = current_view(&app, &manager);
    let _ = app.emit(STATUS_CHANNEL, view.clone());
    Ok(view)
}

// [APP-38]
#[tauri::command]
pub async fn twitch_open_activation(shared: State<'_, Shared>) -> Result<(), String> {
    let manager = shared.lock().await;
    let Phase::Pending { auth, .. } = &manager.phase else {
        return Err("Aucune connexion en cours".to_owned());
    };
    if !is_trusted_verification_uri(&auth.verification_uri) {
        return Err("Adresse d'activation non reconnue".to_owned());
    }
    open::that_detached(&auth.verification_uri).map_err(|e| format!("navigateur introuvable : {e}"))
}

// [APP-39]
#[tauri::command]
pub async fn twitch_cancel(
    app: AppHandle,
    shared: State<'_, Shared>,
) -> Result<TwitchView, String> {
    let mut manager = shared.lock().await;
    if let Phase::Pending { task, .. } = &manager.phase {
        task.abort();
        manager.phase = Phase::Idle;
    }
    Ok(current_view(&app, &manager))
}

// [APP-40]
#[tauri::command]
pub async fn twitch_disconnect(
    app: AppHandle,
    shared: State<'_, Shared>,
) -> Result<TwitchView, String> {
    let (client_id, _, _) = app_snapshot(&app);
    let mut manager = shared.lock().await;
    if let Phase::Pending { task, .. } = &manager.phase {
        task.abort();
    }
    manager.phase = Phase::Idle;
    if let (Some(client_id), Some(tokens)) = (client_id, manager.stored_tokens()) {
        let _ = revoke(&manager.http, &client_id, &tokens).await;
    }
    manager
        .store
        .lock()
        .map_err(|_| "trousseau verrouillé".to_owned())?
        .delete(Platform::Twitch)
        .map_err(|e| e.to_string())?;
    manager.login = None;
    manager.message = None;
    let view = current_view(&app, &manager);
    let _ = app.emit(STATUS_CHANNEL, view.clone());
    Ok(view)
}

#[cfg(test)]
mod tests {
    use lens_core::ExternalText;

    use super::*;

    #[test]
    fn un_message_de_chat_ne_passe_que_par_le_module_chat() {
        let chat = PlatformEvent::Chat {
            platform: Platform::Twitch,
            user: ExternalText::username("a"),
            text: ExternalText::message("b"),
            color: None,
        };
        assert_eq!(wanted_modules(&chat), &["chat"]);
    }

    #[test]
    fn les_stats_servent_aux_stats_et_a_la_gamebar() {
        let stats = PlatformEvent::Stats {
            platform: Platform::Twitch,
            live: false,
            viewers: None,
            followers: Some(1),
            started_at: None,
        };
        assert_eq!(wanted_modules(&stats), &["stats", "gamebar"]);
    }
}
