use std::io::{self, Read, Write};
use std::net::{TcpStream, ToSocketAddrs};
use std::sync::Arc;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc::RecvTimeoutError;
use std::time::{Duration, Instant};

use bytes::Bytes;
use rml_rtmp::handshake::{Handshake, HandshakeProcessResult, PeerType};
use rml_rtmp::sessions::{
    ClientSession, ClientSessionConfig, ClientSessionEvent, ClientSessionResult,
    PublishRequestType, StreamMetadata,
};
use rml_rtmp::time::RtmpTimestamp;

use crate::ffmpeg::EncodeSettings;
use crate::flv::FlvTag;
use crate::hub::TagHub;
use crate::{OutputError, validate_server_url};

const CONNECT_TIMEOUT: Duration = Duration::from_secs(10);
const IO_TIMEOUT: Duration = Duration::from_secs(15);
const POLL_TIMEOUT: Duration = Duration::from_millis(1);
const RECV_TIMEOUT: Duration = Duration::from_millis(200);
const BACKOFF_SECS: [u64; 5] = [5, 5, 10, 10, 30];

// [OUT-11]
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RtmpTarget {
    pub tls: bool,
    pub host: String,
    pub port: u16,
    pub app: String,
    pub tc_url: String,
}

// [OUT-12]
pub fn parse_target(server_url: &str) -> Result<RtmpTarget, OutputError> {
    validate_server_url(server_url)?;
    let url = server_url.trim().trim_end_matches('/');
    let (tls, rest) = match url.strip_prefix("rtmps://") {
        Some(rest) => (true, rest),
        None => (false, url.trim_start_matches("rtmp://")),
    };
    let (authority, app) = rest.split_once('/').unwrap_or((rest, ""));
    let (host, port) = match authority.rsplit_once(':') {
        Some((h, p)) => (
            h,
            p.parse::<u16>()
                .map_err(|_| OutputError::InvalidUrl("port invalide".to_owned()))?,
        ),
        None => (authority, if tls { 443 } else { 1935 }),
    };
    if app.is_empty() {
        return Err(OutputError::InvalidUrl(
            "application manquante (ex. /app)".to_owned(),
        ));
    }
    Ok(RtmpTarget {
        tls,
        host: host.to_owned(),
        port,
        app: app.to_owned(),
        tc_url: url.to_owned(),
    })
}

// [OUT-13]
#[derive(Debug, Default)]
pub struct NetStats {
    pub bytes_sent: AtomicU64,
    pub blocked_ns: AtomicU64,
    pub last_timestamp_ms: AtomicU64,
    pub video_ts_ms: AtomicU64,
    pub audio_ts_ms: AtomicU64,
    pub skipped_tags: AtomicU64,
    pub connected: AtomicBool,
    pub reconnects: AtomicU64,
    pub last_error: Mutex<Option<String>>,
}

impl NetStats {
    fn set_error(&self, error: Option<String>) {
        if let Ok(mut e) = self.last_error.lock() {
            *e = error;
        }
    }
}

enum Conn {
    Plain(TcpStream),
    Tls(Box<native_tls::TlsStream<TcpStream>>),
}

impl Conn {
    fn tcp(&self) -> &TcpStream {
        match self {
            Conn::Plain(s) => s,
            Conn::Tls(s) => s.get_ref(),
        }
    }
}

impl Read for Conn {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        match self {
            Conn::Plain(s) => s.read(buf),
            Conn::Tls(s) => s.read(buf),
        }
    }
}

impl Write for Conn {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        match self {
            Conn::Plain(s) => s.write(buf),
            Conn::Tls(s) => s.write(buf),
        }
    }

    fn flush(&mut self) -> io::Result<()> {
        match self {
            Conn::Plain(s) => s.flush(),
            Conn::Tls(s) => s.flush(),
        }
    }
}

fn net(err: io::Error) -> OutputError {
    let text = match err.kind() {
        io::ErrorKind::ConnectionRefused => {
            "connexion refusée : vérifiez l'adresse et le port du serveur".to_owned()
        }
        io::ErrorKind::TimedOut | io::ErrorKind::WouldBlock => {
            "le serveur ne répond pas (délai dépassé)".to_owned()
        }
        io::ErrorKind::ConnectionReset
        | io::ErrorKind::ConnectionAborted
        | io::ErrorKind::BrokenPipe => {
            "connexion coupée par le serveur (clé de stream refusée ?)".to_owned()
        }
        _ => err.to_string(),
    };
    OutputError::Network(text)
}

fn protocol(err: impl std::fmt::Debug) -> OutputError {
    OutputError::Protocol(format!("{err:?}"))
}

// [OUT-14]
fn connect(target: &RtmpTarget) -> Result<Conn, OutputError> {
    let addr = (target.host.as_str(), target.port)
        .to_socket_addrs()
        .map_err(|_| OutputError::Network(format!("serveur introuvable : {}", target.host)))?
        .next()
        .ok_or_else(|| OutputError::Network(format!("serveur introuvable : {}", target.host)))?;
    let tcp = TcpStream::connect_timeout(&addr, CONNECT_TIMEOUT).map_err(net)?;
    tcp.set_nodelay(true).map_err(net)?;
    tcp.set_read_timeout(Some(IO_TIMEOUT)).map_err(net)?;
    tcp.set_write_timeout(Some(IO_TIMEOUT)).map_err(net)?;
    if target.tls {
        let connector =
            native_tls::TlsConnector::new().map_err(|e| OutputError::Tls(e.to_string()))?;
        let stream = connector
            .connect(&target.host, tcp)
            .map_err(|e| OutputError::Tls(e.to_string()))?;
        Ok(Conn::Tls(Box::new(stream)))
    } else {
        Ok(Conn::Plain(tcp))
    }
}

// [OUT-15]
fn handshake(conn: &mut Conn) -> Result<Vec<u8>, OutputError> {
    let mut hs = Handshake::new(PeerType::Client);
    conn.write_all(&hs.generate_outbound_p0_and_p1().map_err(protocol)?)
        .map_err(net)?;
    let mut buf = [0u8; 4096];
    loop {
        let n = conn.read(&mut buf).map_err(net)?;
        if n == 0 {
            return Err(OutputError::Network(
                "le serveur a fermé la connexion".to_owned(),
            ));
        }
        match hs.process_bytes(&buf[..n]).map_err(protocol)? {
            HandshakeProcessResult::InProgress { response_bytes } => {
                conn.write_all(&response_bytes).map_err(net)?;
            }
            HandshakeProcessResult::Completed {
                response_bytes,
                remaining_bytes,
            } => {
                conn.write_all(&response_bytes).map_err(net)?;
                return Ok(remaining_bytes);
            }
        }
    }
}

struct Publisher {
    conn: Conn,
    session: ClientSession,
    stats: Arc<NetStats>,
}

impl Publisher {
    fn publish(&mut self, tag: &FlvTag, ts: u32) -> Result<(), OutputError> {
        let data = Bytes::copy_from_slice(&tag.data);
        let result = match tag.kind {
            FlvTag::VIDEO => self
                .session
                .publish_video_data(data, RtmpTimestamp::new(ts), false),
            FlvTag::AUDIO => self
                .session
                .publish_audio_data(data, RtmpTimestamp::new(ts), false),
            _ => return Ok(()),
        };
        let packet = result.map_err(protocol)?;
        self.send(packet).map(|_| ())
    }

    fn send(
        &mut self,
        result: ClientSessionResult,
    ) -> Result<Vec<ClientSessionEvent>, OutputError> {
        match result {
            ClientSessionResult::OutboundResponse(packet) => {
                let started = Instant::now();
                self.conn.write_all(&packet.bytes).map_err(net)?;
                self.stats
                    .blocked_ns
                    .fetch_add(started.elapsed().as_nanos() as u64, Ordering::Relaxed);
                self.stats
                    .bytes_sent
                    .fetch_add(packet.bytes.len() as u64, Ordering::Relaxed);
                Ok(Vec::new())
            }
            ClientSessionResult::RaisedEvent(event) => Ok(vec![event]),
            ClientSessionResult::UnhandleableMessageReceived(_) => Ok(Vec::new()),
        }
    }

    fn send_all(
        &mut self,
        results: Vec<ClientSessionResult>,
    ) -> Result<Vec<ClientSessionEvent>, OutputError> {
        let mut events = Vec::new();
        for r in results {
            events.extend(self.send(r)?);
        }
        Ok(events)
    }

    fn receive(&mut self, blocking: bool) -> Result<Vec<ClientSessionEvent>, OutputError> {
        let timeout = if blocking { IO_TIMEOUT } else { POLL_TIMEOUT };
        self.conn
            .tcp()
            .set_read_timeout(Some(timeout))
            .map_err(net)?;
        let mut buf = [0u8; 8192];
        match self.conn.read(&mut buf) {
            Ok(0) => Err(OutputError::Network(
                "le serveur a fermé la connexion (clé de stream refusée ?)".to_owned(),
            )),
            Ok(n) => {
                let results = self.session.handle_input(&buf[..n]).map_err(protocol)?;
                self.send_all(results)
            }
            Err(e)
                if !blocking
                    && matches!(
                        e.kind(),
                        io::ErrorKind::WouldBlock | io::ErrorKind::TimedOut
                    ) =>
            {
                Ok(Vec::new())
            }
            Err(e)
                if matches!(
                    e.kind(),
                    io::ErrorKind::WouldBlock | io::ErrorKind::TimedOut
                ) =>
            {
                Err(OutputError::Network("le serveur ne répond pas".to_owned()))
            }
            Err(e) => Err(net(e)),
        }
    }

    // [OUT-16]
    fn wait_for(&mut self, accepted: fn(&ClientSessionEvent) -> bool) -> Result<(), OutputError> {
        let deadline = Instant::now() + IO_TIMEOUT;
        while Instant::now() < deadline {
            for event in self.receive(true)? {
                if accepted(&event) {
                    return Ok(());
                }
                match event {
                    ClientSessionEvent::ConnectionRequestRejected { description } => {
                        return Err(OutputError::Rejected(description));
                    }
                    ClientSessionEvent::UnhandleableAmf0Command {
                        command_name,
                        command_object,
                        additional_values,
                        ..
                    } if command_name == "onStatus" || command_name == "_error" => {
                        let detail = format!("{command_object:?} {additional_values:?}");
                        if detail.contains("error") || command_name == "_error" {
                            return Err(OutputError::Rejected(status_code(&detail)));
                        }
                    }
                    _ => {}
                }
            }
        }
        Err(OutputError::Network("le serveur ne répond pas".to_owned()))
    }
}

fn status_code(detail: &str) -> String {
    detail
        .split('"')
        .find(|s| s.starts_with("NetStream.") || s.starts_with("NetConnection."))
        .unwrap_or("refus du serveur")
        .to_owned()
}

// [OUT-17]
fn publish_session(
    target: &RtmpTarget,
    stream_key: &str,
    meta: &StreamMetadata,
    hub: &TagHub,
    stats: &Arc<NetStats>,
    stop: &AtomicBool,
) -> Result<(), OutputError> {
    let mut conn = connect(target)?;
    let leftover = handshake(&mut conn)?;

    let mut config = ClientSessionConfig::new();
    config.tc_url = Some(target.tc_url.clone());
    let (session, initial) = ClientSession::new(config).map_err(protocol)?;
    let mut p = Publisher {
        conn,
        session,
        stats: stats.clone(),
    };
    p.send_all(initial)?;
    if !leftover.is_empty() {
        let results = p.session.handle_input(&leftover).map_err(protocol)?;
        p.send_all(results)?;
    }

    let request = p
        .session
        .request_connection(target.app.clone())
        .map_err(protocol)?;
    p.send(request)?;
    p.wait_for(|e| matches!(e, ClientSessionEvent::ConnectionRequestAccepted))?;

    let request = p
        .session
        .request_publishing(stream_key.to_owned(), PublishRequestType::Live)
        .map_err(protocol)?;
    p.send(request)?;
    p.wait_for(|e| matches!(e, ClientSessionEvent::PublishRequestAccepted))?;
    let Some(sub) = hub.subscribe(crate::hub::DEFAULT_CAPACITY) else {
        return Ok(());
    };
    stats.connected.store(true, Ordering::Relaxed);
    stats.set_error(None);

    let request = p.session.publish_metadata(meta).map_err(protocol)?;
    p.send(request)?;
    for header in &sub.headers {
        p.publish(header, 0)?;
    }

    let mut base: Option<u32> = None;
    let mut waiting_keyframe = true;
    let mut seen_drops = sub.dropped.load(Ordering::Relaxed);
    let result = loop {
        if stop.load(Ordering::Relaxed) {
            break Ok(());
        }
        let tag = match sub.rx.recv_timeout(RECV_TIMEOUT) {
            Ok(tag) => tag,
            Err(RecvTimeoutError::Timeout) => {
                if let Err(e) = p.receive(false) {
                    break Err(e);
                }
                continue;
            }
            Err(RecvTimeoutError::Disconnected) => break Ok(()),
        };
        let drops = sub.dropped.load(Ordering::Relaxed);
        if drops != seen_drops {
            seen_drops = drops;
            waiting_keyframe = true;
        }
        if tag.is_sequence_header() {
            let ts = base.map_or(0, |b| tag.timestamp.saturating_sub(b));
            if let Err(e) = p.publish(&tag, ts) {
                break Err(e);
            }
            continue;
        }
        if waiting_keyframe {
            if !tag.is_keyframe() {
                stats.skipped_tags.fetch_add(1, Ordering::Relaxed);
                continue;
            }
            waiting_keyframe = false;
        }
        let ts = tag
            .timestamp
            .saturating_sub(*base.get_or_insert(tag.timestamp));
        if let Err(e) = p.publish(&tag, ts) {
            break Err(e);
        }
        stats
            .last_timestamp_ms
            .store(u64::from(tag.timestamp), Ordering::Relaxed);
        let sent = if tag.kind == FlvTag::VIDEO {
            &stats.video_ts_ms
        } else {
            &stats.audio_ts_ms
        };
        sent.store(u64::from(ts), Ordering::Relaxed);
        if let Err(e) = p.receive(false) {
            break Err(e);
        }
    };

    stats.connected.store(false, Ordering::Relaxed);
    if let Ok(results) = p.session.stop_publishing() {
        let _ = p.send_all(results);
    }
    result
}

// [OUT-48]
pub fn stream_metadata(settings: &EncodeSettings) -> StreamMetadata {
    let mut meta = StreamMetadata::new();
    meta.video_width = Some(settings.width);
    meta.video_height = Some(settings.height);
    meta.video_codec_id = Some(7);
    meta.video_frame_rate = Some(settings.fps as f32);
    meta.video_bitrate_kbps = Some(settings.video_kbps);
    meta.audio_codec_id = Some(10);
    meta.audio_bitrate_kbps = Some(settings.audio_kbps);
    meta.audio_sample_rate = Some(48_000);
    meta.audio_channels = Some(2);
    meta.audio_is_stereo = Some(true);
    let software = settings.software.trim();
    meta.encoder = (!software.is_empty()).then(|| software.to_owned());
    meta
}

// [OUT-44]
pub fn publish_loop(
    target: &RtmpTarget,
    stream_key: &str,
    meta: &StreamMetadata,
    hub: &TagHub,
    stats: &Arc<NetStats>,
    stop: &AtomicBool,
) {
    let mut attempt = 0usize;
    while !stop.load(Ordering::Relaxed) {
        if hub.is_closed() {
            return;
        }
        match publish_session(target, stream_key, meta, hub, stats, stop) {
            Ok(()) => return,
            Err(err) => {
                stats.connected.store(false, Ordering::Relaxed);
                stats.set_error(Some(err.to_string()));
            }
        }
        if stop.load(Ordering::Relaxed) || hub.is_closed() {
            return;
        }
        let wait = BACKOFF_SECS[attempt.min(BACKOFF_SECS.len() - 1)];
        attempt += 1;
        stats.reconnects.fetch_add(1, Ordering::Relaxed);
        let deadline = Instant::now() + Duration::from_secs(wait);
        while Instant::now() < deadline {
            if stop.load(Ordering::Relaxed) || hub.is_closed() {
                return;
            }
            std::thread::sleep(Duration::from_millis(200));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cible_twitch() {
        let t = parse_target("rtmp://live.twitch.tv/app").unwrap();
        assert_eq!(
            (t.tls, t.host.as_str(), t.port, t.app.as_str()),
            (false, "live.twitch.tv", 1935, "app")
        );
    }

    #[test]
    fn cible_youtube_rtmps() {
        let t = parse_target("rtmps://a.rtmps.youtube.com:443/live2").unwrap();
        assert_eq!((t.tls, t.port, t.app.as_str()), (true, 443, "live2"));
        assert_eq!(t.tc_url, "rtmps://a.rtmps.youtube.com:443/live2");
    }

    #[test]
    fn cible_kick_avec_slash_final() {
        let t =
            parse_target("rtmps://fa723fc1b171.global-contribute.live-video.net:443/app/").unwrap();
        assert_eq!((t.port, t.app.as_str()), (443, "app"));
    }

    #[test]
    fn cible_sans_application_refusee() {
        assert!(parse_target("rtmp://live.twitch.tv").is_err());
        assert!(parse_target("rtmp://host:abc/app").is_err());
    }

    #[test]
    fn code_de_refus_lisible() {
        let detail = r#"Object({"level": Utf8String("error"), "code": Utf8String("NetStream.Publish.BadName")})"#;
        assert_eq!(status_code(detail), "NetStream.Publish.BadName");
    }
}
