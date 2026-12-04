use std::net::SocketAddr;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

use futures_util::{SinkExt, StreamExt};
use serde_json::{Value, json};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::{broadcast, watch};
use tokio::time::timeout;
use tokio_tungstenite::tungstenite::Message;
use tokio_tungstenite::tungstenite::protocol::frame::coding::CloseCode;
use tokio_tungstenite::tungstenite::protocol::{CloseFrame, WebSocketConfig};

use crate::protocol::{
    Incoming, RPC_VERSION, Status, WEBSOCKET_VERSION, auth_response, batch_response, close, event,
    hello, identified, parse, random_token, response, same,
};

pub const MAX_CLIENTS: usize = 8;
const MAX_MESSAGE: usize = 1 << 20;
const HANDSHAKE: Duration = Duration::from_secs(10);
const AUTH_PENALTY: Duration = Duration::from_secs(1);

#[derive(Debug, thiserror::Error)]
pub enum AuraError {
    #[error("impossible d'ouvrir le port {0} : {1}")]
    Bind(SocketAddr, std::io::Error),
    #[error("tirage aléatoire indisponible : {0}")]
    Random(String),
}

pub type Failure = (Status, String);

// [AUR-08]
pub trait Host: Send + Sync + 'static {
    fn request(&self, kind: &str, data: &Value) -> Result<Value, Failure>;
    fn requests(&self) -> Vec<&'static str>;
    fn platform(&self) -> Value {
        Value::Null
    }
    fn clients_changed(&self, _count: usize) {}
}

#[derive(Debug, Clone)]
pub struct ServerConfig {
    pub addr: SocketAddr,
    pub password: Option<String>,
}

#[derive(Debug, Clone)]
pub struct Event {
    pub kind: String,
    pub intent: u32,
    pub data: Value,
}

// [AUR-09]
pub struct AuraServer {
    events: broadcast::Sender<Event>,
    clients: Arc<AtomicUsize>,
    shutdown: watch::Sender<bool>,
    addr: SocketAddr,
    task: Option<tokio::task::JoinHandle<()>>,
}

struct Shared {
    config: ServerConfig,
    host: Arc<dyn Host>,
    events: broadcast::Sender<Event>,
    clients: Arc<AtomicUsize>,
    shutdown: watch::Receiver<bool>,
}

impl AuraServer {
    pub async fn start(config: ServerConfig, host: Arc<dyn Host>) -> Result<Self, AuraError> {
        let listener = TcpListener::bind(config.addr)
            .await
            .map_err(|e| AuraError::Bind(config.addr, e))?;
        let addr = listener
            .local_addr()
            .map_err(|e| AuraError::Bind(config.addr, e))?;
        let (events, _) = broadcast::channel(256);
        let (shutdown, watch_rx) = watch::channel(false);
        let clients = Arc::new(AtomicUsize::new(0));
        let shared = Arc::new(Shared {
            config,
            host,
            events: events.clone(),
            clients: clients.clone(),
            shutdown: watch_rx,
        });
        let task = tokio::spawn(accept_loop(listener, shared));
        Ok(Self {
            events,
            clients,
            shutdown,
            addr,
            task: Some(task),
        })
    }

    pub fn emit(&self, kind: &str, intent: u32, data: Value) {
        let _ = self.events.send(Event {
            kind: kind.to_owned(),
            intent,
            data,
        });
    }

    pub fn clients(&self) -> usize {
        self.clients.load(Ordering::SeqCst)
    }

    pub fn addr(&self) -> SocketAddr {
        self.addr
    }

    pub fn stop(&self) {
        let _ = self.shutdown.send(true);
    }

    pub async fn shutdown(mut self) {
        self.stop();
        if let Some(task) = self.task.take() {
            let _ = task.await;
        }
    }
}

impl Drop for AuraServer {
    fn drop(&mut self) {
        self.stop();
    }
}

async fn accept_loop(listener: TcpListener, shared: Arc<Shared>) {
    let mut stop = shared.shutdown.clone();
    loop {
        tokio::select! {
            _ = stop.changed() => break,
            accepted = listener.accept() => {
                let Ok((stream, _)) = accepted else { continue };
                if shared.clients.load(Ordering::SeqCst) >= MAX_CLIENTS {
                    drop(stream);
                    continue;
                }
                tokio::spawn(session(stream, shared.clone()));
            }
        }
    }
}

struct Counted(Arc<Shared>);

impl Counted {
    fn new(shared: Arc<Shared>) -> Self {
        let n = shared.clients.fetch_add(1, Ordering::SeqCst) + 1;
        shared.host.clients_changed(n);
        Self(shared)
    }
}

impl Drop for Counted {
    fn drop(&mut self) {
        let n = self
            .0
            .clients
            .fetch_sub(1, Ordering::SeqCst)
            .saturating_sub(1);
        self.0.host.clients_changed(n);
    }
}

fn closing(code: u16, reason: &str) -> Message {
    Message::Close(Some(CloseFrame {
        code: CloseCode::from(code),
        reason: reason.to_owned().into(),
    }))
}

fn text(value: &Value) -> Message {
    Message::text(value.to_string())
}

// [AUR-10]
async fn session(stream: TcpStream, shared: Arc<Shared>) {
    let _ = stream.set_nodelay(true);
    let config = WebSocketConfig::default()
        .max_message_size(Some(MAX_MESSAGE))
        .max_frame_size(Some(MAX_MESSAGE));
    let Ok(Ok(ws)) = timeout(
        HANDSHAKE,
        tokio_tungstenite::accept_async_with_config(stream, Some(config)),
    )
    .await
    else {
        return;
    };
    let (mut tx, mut rx) = ws.split();
    let secret = match &shared.config.password {
        Some(p) if !p.is_empty() => match (random_token(), random_token()) {
            (Ok(c), Ok(s)) => Some((p.clone(), c, s)),
            _ => return,
        },
        _ => None,
    };
    let hello = hello(secret.as_ref().map(|(_, c, s)| (c.as_str(), s.as_str())));
    if tx.send(text(&hello)).await.is_err() {
        return;
    }
    let first = match timeout(HANDSHAKE, rx.next()).await {
        Ok(Some(Ok(Message::Text(t)))) => parse(t.as_str()),
        _ => return,
    };
    let mut subscriptions = match first {
        Ok(Incoming::Identify {
            rpc_version,
            authentication,
            subscriptions,
        }) => {
            if rpc_version != RPC_VERSION {
                let _ = tx
                    .send(closing(
                        close::UNSUPPORTED_RPC_VERSION,
                        "version RPC non prise en charge",
                    ))
                    .await;
                return;
            }
            if let Some((password, challenge, salt)) = &secret {
                let expected = auth_response(password, salt, challenge);
                if !authentication.is_some_and(|a| same(&a, &expected)) {
                    tokio::time::sleep(AUTH_PENALTY).await;
                    let _ = tx
                        .send(closing(
                            close::AUTHENTICATION_FAILED,
                            "authentification refusée",
                        ))
                        .await;
                    return;
                }
            }
            subscriptions
        }
        Ok(_) => {
            let _ = tx
                .send(closing(close::NOT_IDENTIFIED, "identification attendue"))
                .await;
            return;
        }
        Err(code) => {
            let _ = tx.send(closing(code, "message illisible")).await;
            return;
        }
    };
    let _counted = Counted::new(shared.clone());
    let mut events = shared.events.subscribe();
    let mut stop = shared.shutdown.clone();
    if tx.send(text(&identified())).await.is_err() {
        return;
    }
    loop {
        tokio::select! {
            _ = stop.changed() => {
                let _ = tx.send(closing(close::SESSION_INVALIDATED, "serveur arrêté")).await;
                break;
            }
            ev = events.recv() => match ev {
                Ok(e) if e.intent & subscriptions != 0 => {
                    if tx.send(text(&event(&e.kind, e.intent, e.data))).await.is_err() {
                        break;
                    }
                }
                Ok(_) | Err(broadcast::error::RecvError::Lagged(_)) => {}
                Err(broadcast::error::RecvError::Closed) => break,
            },
            msg = rx.next() => {
                let reply = match msg {
                    Some(Ok(Message::Text(t))) => match parse(t.as_str()) {
                        Ok(Incoming::Request { id, kind, data }) => {
                            let result = run(&shared, kind.clone(), data).await;
                            text(&response(&kind, &id, &result))
                        }
                        Ok(Incoming::Batch { id, halt_on_failure, requests }) => {
                            let mut results = Vec::with_capacity(requests.len());
                            for (kind, data) in requests {
                                let result = run(&shared, kind.clone(), data).await;
                                let failed = result.is_err();
                                results.push((kind, result));
                                if failed && halt_on_failure {
                                    break;
                                }
                            }
                            text(&batch_response(&id, &results))
                        }
                        Ok(Incoming::Reidentify { subscriptions: s }) => {
                            if let Some(s) = s {
                                subscriptions = s;
                            }
                            text(&identified())
                        }
                        Ok(Incoming::Identify { .. }) => {
                            let _ = tx.send(closing(close::ALREADY_IDENTIFIED, "déjà identifié")).await;
                            break;
                        }
                        Err(code) => {
                            let _ = tx.send(closing(code, "message illisible")).await;
                            break;
                        }
                    },
                    Some(Ok(Message::Ping(_) | Message::Pong(_) | Message::Frame(_))) => continue,
                    Some(Ok(Message::Binary(_))) => {
                        let _ = tx.send(closing(close::MESSAGE_DECODE_ERROR, "texte JSON attendu")).await;
                        break;
                    }
                    _ => break,
                };
                if tx.send(reply).await.is_err() {
                    break;
                }
            }
        }
    }
}

// [AUR-11]
async fn run(shared: &Arc<Shared>, kind: String, data: Value) -> Result<Value, Failure> {
    if kind == "GetVersion" {
        let host = shared.host.clone();
        return Ok(json!({
            "obsVersion": "LENS",
            "obsWebSocketVersion": WEBSOCKET_VERSION,
            "rpcVersion": RPC_VERSION,
            "availableRequests": host.requests(),
            "supportedImageFormats": ["png", "jpg", "jpeg"],
            "platform": std::env::consts::OS,
            "platformDescription": host.platform(),
        }));
    }
    if kind.is_empty() {
        return Err((Status::MissingRequestField, "requestType manquant".into()));
    }
    let host = shared.host.clone();
    tokio::task::spawn_blocking(move || host.request(&kind, &data))
        .await
        .unwrap_or_else(|e| Err((Status::RequestProcessingFailed, e.to_string())))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Mutex;
    use tokio_tungstenite::connect_async;

    struct Fake(Mutex<Vec<String>>);

    impl Host for Fake {
        fn request(&self, kind: &str, data: &Value) -> Result<Value, Failure> {
            if let Ok(mut l) = self.0.lock() {
                l.push(kind.to_owned());
            }
            match kind {
                "GetSceneList" => Ok(json!({"scenes": [], "currentProgramSceneName": "Intro"})),
                "SetCurrentProgramScene" if data["sceneName"] == "Pause" => Ok(Value::Null),
                "SetCurrentProgramScene" => {
                    Err((Status::ResourceNotFound, "scène inconnue".into()))
                }
                _ => Err((Status::UnknownRequestType, "inconnu".into())),
            }
        }
        fn requests(&self) -> Vec<&'static str> {
            vec!["GetSceneList", "SetCurrentProgramScene"]
        }
    }

    async fn read(
        ws: &mut tokio_tungstenite::WebSocketStream<tokio_tungstenite::MaybeTlsStream<TcpStream>>,
    ) -> Value {
        loop {
            match ws.next().await {
                Some(Ok(Message::Text(t))) => return serde_json::from_str(t.as_str()).unwrap(),
                Some(Ok(Message::Close(f))) => {
                    return json!({"close": f.map(|f| u16::from(f.code)).unwrap_or(0)});
                }
                Some(Ok(_)) => continue,
                other => panic!("{other:?}"),
            }
        }
    }

    async fn server(password: Option<&str>) -> AuraServer {
        AuraServer::start(
            ServerConfig {
                addr: "127.0.0.1:0".parse().unwrap(),
                password: password.map(str::to_owned),
            },
            Arc::new(Fake(Mutex::new(Vec::new()))),
        )
        .await
        .unwrap()
    }

    #[tokio::test]
    async fn echange_complet_avec_mot_de_passe() {
        let srv = server(Some("secret")).await;
        let (mut ws, _) = connect_async(format!("ws://{}", srv.addr())).await.unwrap();
        let hello = read(&mut ws).await;
        assert_eq!(hello["op"], 0);
        let auth = &hello["d"]["authentication"];
        let answer = auth_response(
            "secret",
            auth["salt"].as_str().unwrap(),
            auth["challenge"].as_str().unwrap(),
        );
        ws.send(Message::text(
            json!({"op":1,"d":{"rpcVersion":1,"authentication":answer,"eventSubscriptions":4}})
                .to_string(),
        ))
        .await
        .unwrap();
        assert_eq!(read(&mut ws).await["op"], 2);
        assert_eq!(srv.clients(), 1);
        ws.send(Message::text(
            json!({"op":6,"d":{"requestType":"GetVersion","requestId":"v"}}).to_string(),
        ))
        .await
        .unwrap();
        let v = read(&mut ws).await;
        assert_eq!(v["d"]["responseData"]["rpcVersion"], 1);
        ws.send(Message::text(
            json!({"op":6,"d":{"requestType":"SetCurrentProgramScene","requestId":"s","requestData":{"sceneName":"Nope"}}}).to_string(),
        ))
        .await
        .unwrap();
        let s = read(&mut ws).await;
        assert_eq!(s["d"]["requestStatus"]["code"], 600);
        srv.emit("InputMuteStateChanged", crate::intent::INPUTS, json!({}));
        srv.emit(
            "CurrentProgramSceneChanged",
            crate::intent::SCENES,
            json!({"sceneName": "Pause"}),
        );
        let ev = read(&mut ws).await;
        assert_eq!(ev["d"]["eventType"], "CurrentProgramSceneChanged");
        ws.send(Message::text(
            json!({"op":8,"d":{"requestId":"b","haltOnFailure":true,"requests":[
                {"requestType":"GetSceneList"},{"requestType":"Inconnu"},{"requestType":"GetSceneList"}]}}).to_string(),
        ))
        .await
        .unwrap();
        let b = read(&mut ws).await;
        assert_eq!(b["op"], 9);
        assert_eq!(b["d"]["results"].as_array().unwrap().len(), 2);
    }

    #[tokio::test]
    async fn redemarrage_sur_le_meme_port() {
        let srv = server(None).await;
        let addr = srv.addr();
        srv.shutdown().await;
        let again = AuraServer::start(
            ServerConfig {
                addr,
                password: None,
            },
            Arc::new(Fake(Mutex::new(Vec::new()))),
        )
        .await;
        assert!(again.is_ok());
    }

    #[tokio::test]
    async fn mauvais_mot_de_passe_refuse() {
        let srv = server(Some("secret")).await;
        let (mut ws, _) = connect_async(format!("ws://{}", srv.addr())).await.unwrap();
        let _ = read(&mut ws).await;
        ws.send(Message::text(
            json!({"op":1,"d":{"rpcVersion":1,"authentication":"faux"}}).to_string(),
        ))
        .await
        .unwrap();
        assert_eq!(read(&mut ws).await["close"], close::AUTHENTICATION_FAILED);
        assert_eq!(srv.clients(), 0);
    }

    #[tokio::test]
    async fn requete_avant_identification_refusee() {
        let srv = server(None).await;
        let (mut ws, _) = connect_async(format!("ws://{}", srv.addr())).await.unwrap();
        assert!(read(&mut ws).await["d"].get("authentication").is_none());
        ws.send(Message::text(
            json!({"op":6,"d":{"requestType":"GetSceneList","requestId":"x"}}).to_string(),
        ))
        .await
        .unwrap();
        assert_eq!(read(&mut ws).await["close"], close::NOT_IDENTIFIED);
    }
}
