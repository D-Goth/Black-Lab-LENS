use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::thread;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use lens_core::OutputConfig;
use lens_output::{
    AudioSource, EncodeSettings, Encoder, FfmpegInfo, JobSnapshot, OutputJob, Service,
    StreamKeyVault, StreamTarget, VideoSource, detect_encoders, locate_ffmpeg, mask_key,
    parse_target, validate_server_url,
};
use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager};

use crate::state::AppState;

type Shared = Mutex<OutputManager>;
type AppShared = Mutex<AppState>;

pub const STATUS_CHANNEL: &str = "lens://output";
const PREVIEW_CHANNEL: &str = "lens://preview";
const RESOLUTIONS: [(u32, u32); 4] = [(1920, 1080), (1600, 900), (1280, 720), (854, 480)];
const AUDIO_KBPS: [u32; 6] = [96, 128, 160, 192, 256, 320];

// [APP-67]
#[derive(Default)]
pub struct OutputManager {
    stream: Option<OutputJob>,
    record: Option<OutputJob>,
    replay: Option<Replay>,
    preview: Option<OutputJob>,
    ffmpeg: Option<FfmpegInfo>,
    encoders: Vec<Encoder>,
    detected: bool,
    last_error: Option<String>,
    counters: HashMap<String, (u64, u64)>,
    journal: Option<crate::journal::StreamJournal>,
}

// [APP-237]
struct Replay {
    job: OutputJob,
    dir: PathBuf,
    seconds: u32,
}

// [APP-68]
pub fn validate_config(c: &OutputConfig) -> Result<(), String> {
    Service::parse(&c.service).ok_or("service inconnu")?;
    for (key, url) in &c.servers {
        Service::parse(key).ok_or("service inconnu")?;
        validate_server_url(url).map_err(|e| e.to_string())?;
    }
    if c.targets.is_empty() {
        return Err("choisissez au moins une destination".to_owned());
    }
    for (i, key) in c.targets.iter().enumerate() {
        if c.targets[..i].contains(key) {
            return Err("destination en double".to_owned());
        }
        let svc = Service::parse(key).ok_or("service inconnu")?;
        if server_for(c, svc).is_none() {
            return Err(format!("{} : indiquez l'adresse du serveur", svc.label()));
        }
    }
    if !matches!(c.video_source.as_str(), "test" | "screen" | "scene") {
        return Err("source vidéo inconnue".to_owned());
    }
    if !matches!(c.audio_source.as_str(), "mic" | "tone" | "none") {
        return Err("source audio inconnue".to_owned());
    }
    if !RESOLUTIONS.contains(&(c.width, c.height)) {
        return Err("résolution non proposée".to_owned());
    }
    if !matches!(c.preview_width, 640 | 960 | 1280) {
        return Err("qualité d'aperçu invalide".to_owned());
    }
    if !lens_core::REPLAY_SECONDS.contains(&c.replay_seconds) {
        return Err("durée de replay invalide".to_owned());
    }
    if !matches!(c.preview_fps, 10 | 30 | 60) {
        return Err("cadence d'aperçu invalide".to_owned());
    }
    if !matches!(c.fps, 30 | 60) {
        return Err("30 ou 60 images par seconde".to_owned());
    }
    if c.encoder != "auto" && Encoder::parse(&c.encoder).is_none() {
        return Err("encodeur inconnu".to_owned());
    }
    if !(500..=20_000).contains(&c.video_kbps) {
        return Err("débit vidéo entre 500 et 20 000 kb/s".to_owned());
    }
    if !AUDIO_KBPS.contains(&c.audio_kbps) {
        return Err("débit audio non proposé".to_owned());
    }
    if c.record_dir.len() > 1024 || c.ffmpeg_path.len() > 1024 {
        return Err("chemin trop long".to_owned());
    }
    Ok(())
}

// [APP-99]
fn server_for(c: &OutputConfig, svc: Service) -> Option<String> {
    c.servers
        .get(svc.key())
        .map(|s| s.trim().to_owned())
        .filter(|s| !s.is_empty())
        .or_else(|| svc.default_server().map(str::to_owned))
}

// [APP-100]
#[derive(Debug, Serialize)]
struct Destination {
    key: &'static str,
    label: &'static str,
    enabled: bool,
    has_key: bool,
    account: bool,
    server: Option<String>,
}

// [APP-101]
#[derive(Debug, Clone, Serialize)]
pub struct TargetStatus {
    label: String,
    connected: bool,
    reconnects: u64,
    net_kbps: f32,
    error: Option<String>,
}

#[derive(Debug, Serialize)]
struct Choice {
    key: &'static str,
    label: &'static str,
    server: Option<&'static str>,
}

// [APP-69]
#[derive(Debug, Serialize)]
pub struct OutputView {
    settings: OutputConfig,
    services: Vec<Choice>,
    encoders: Vec<Choice>,
    resolutions: Vec<String>,
    audio_kbps: Vec<u32>,
    key_hint: Option<String>,
    twitch_account: bool,
    multi: bool,
    destinations: Vec<Destination>,
    ffmpeg: Option<FfmpegInfo>,
    detected: bool,
    streaming: bool,
    previewing: bool,
    recording: bool,
    record_paused: bool,
    record_pausable: bool,
    replaying: bool,
    replay_seconds: Vec<u32>,
    error: Option<String>,
}

// [APP-70]
#[derive(Debug, Clone, Serialize, Default)]
pub struct OutputStatus {
    pub(crate) streaming: bool,
    pub(crate) connected: bool,
    pub(crate) recording: bool,
    pub(crate) replaying: bool,
    pub(crate) previewing: bool,
    pub(crate) uptime_s: u64,
    pub(crate) record_uptime_s: u64,
    pub(crate) record_paused: bool,
    pub(crate) fps: f32,
    pub(crate) net_kbps: f32,
    pub(crate) cong_pct: f32,
    pub(crate) drop_pct: f32,
    pub(crate) enc_pct: f32,
    pub(crate) targets: Vec<TargetStatus>,
    pub(crate) error: Option<String>,
}

// [APP-110]
fn multi_loaded(app: &AppHandle) -> bool {
    app.state::<AppShared>()
        .lock()
        .map(|s| s.is_loaded("multi-diffusion"))
        .unwrap_or(false)
}

fn active_targets(c: &OutputConfig, multi: bool) -> &[String] {
    let n = if multi {
        c.targets.len()
    } else {
        c.targets.len().min(1)
    };
    &c.targets[..n]
}

pub(crate) fn config(app: &AppHandle) -> Result<OutputConfig, String> {
    Ok(app
        .state::<AppShared>()
        .lock()
        .map_err(|_| "état interne indisponible".to_owned())?
        .output_config())
}

fn service(c: &OutputConfig) -> Result<Service, String> {
    Service::parse(&c.service).ok_or_else(|| "service inconnu".to_owned())
}

fn view(app: &AppHandle) -> Result<OutputView, String> {
    let engine_preview = engine_previewing(app);
    let settings = config(app)?;
    let key_hint = service(&settings)
        .ok()
        .and_then(|s| StreamKeyVault::get(s).ok().flatten())
        .map(|k| mask_key(&k));
    let twitch_account = crate::platforms::twitch_account_linked();
    let multi = multi_loaded(app);
    let destinations = Service::ALL
        .iter()
        .map(|&svc| Destination {
            key: svc.key(),
            label: svc.label(),
            enabled: active_targets(&settings, multi)
                .iter()
                .any(|t| t == svc.key()),
            has_key: StreamKeyVault::get(svc).ok().flatten().is_some(),
            account: svc == Service::Twitch && twitch_account,
            server: server_for(&settings, svc),
        })
        .collect();
    let manager = app.state::<Shared>();
    let m = manager
        .lock()
        .map_err(|_| "diffusion indisponible".to_owned())?;
    Ok(OutputView {
        services: Service::ALL
            .iter()
            .map(|s| Choice {
                key: s.key(),
                label: s.label(),
                server: s.default_server(),
            })
            .collect(),
        encoders: m
            .encoders
            .iter()
            .map(|e| Choice {
                key: e.key(),
                label: e.label(),
                server: None,
            })
            .collect(),
        resolutions: RESOLUTIONS
            .iter()
            .map(|(w, h)| format!("{w}x{h}"))
            .collect(),
        audio_kbps: AUDIO_KBPS.to_vec(),
        key_hint,
        twitch_account,
        multi,
        destinations,
        ffmpeg: m.ffmpeg.clone(),
        detected: m.detected,
        streaming: m.stream.is_some(),
        recording: m.record.is_some(),
        record_paused: m.record.as_ref().is_some_and(OutputJob::is_paused),
        record_pausable: m.record.as_ref().is_some_and(OutputJob::can_pause),
        replaying: m.replay.is_some(),
        replay_seconds: lens_core::REPLAY_SECONDS.to_vec(),
        previewing: m.preview.is_some() || engine_preview,
        error: m.last_error.clone(),
        settings,
    })
}

// [APP-185]
pub fn ffmpeg_for(app: &AppHandle) -> Option<std::path::PathBuf> {
    let known = app
        .state::<Shared>()
        .lock()
        .ok()
        .and_then(|m| m.ffmpeg.as_ref().map(|f| f.path.clone()));
    known.or_else(|| locate_ffmpeg("").map(|f| f.path))
}

// [APP-71]
fn ensure_detected(app: &AppHandle, ffmpeg_path: &str) {
    let needed = app
        .state::<Shared>()
        .lock()
        .map(|m| !m.detected)
        .unwrap_or(false);
    if needed {
        detect(app, ffmpeg_path);
    }
}

fn detect(app: &AppHandle, ffmpeg_path: &str) {
    let info = locate_ffmpeg(ffmpeg_path);
    let encoders = info
        .as_ref()
        .map(|i| detect_encoders(&i.path))
        .unwrap_or_default();
    if let Ok(mut m) = app.state::<Shared>().lock() {
        m.ffmpeg = info;
        m.encoders = encoders;
        m.detected = true;
    }
}

// [APP-72]
fn encode_settings(
    c: &OutputConfig,
    encoders: &[Encoder],
    ffmpeg: Option<&FfmpegInfo>,
) -> EncodeSettings {
    let encoder = Encoder::parse(&c.encoder)
        .filter(|e| encoders.contains(e))
        .or_else(|| encoders.first().copied())
        .unwrap_or(Encoder::X264);
    let audio = match c.audio_source.as_str() {
        "tone" => AudioSource::Tone,
        "none" => AudioSource::Silence,
        _ => AudioSource::Microphone(
            lens_audio::list_inputs()
                .into_iter()
                .find(|d| d.is_default)
                .map(|d| d.name),
        ),
    };
    EncodeSettings {
        width: c.width,
        height: c.height,
        fps: c.fps,
        video_kbps: c.video_kbps,
        audio_kbps: c.audio_kbps,
        encoder,
        video: if c.video_source == "scene" {
            VideoSource::Scene
        } else if c.video_source == "screen" {
            VideoSource::Screen
        } else {
            VideoSource::Test
        },
        audio,
        display: std::env::var("DISPLAY").unwrap_or_else(|_| ":0.0".to_owned()),
        desktop_duplication: ffmpeg.is_some_and(|f| f.desktop_duplication),
        software: format!("Black-Lab LENS {}", env!("CARGO_PKG_VERSION")),
        preview: None,
        preview_fps: c.preview_fps,
        preview_width: c.preview_width,
        audio_url: None,
        nv12: c.video_source == "scene" && c.width.is_multiple_of(2) && c.height.is_multiple_of(2),
    }
}

// [APP-73]
fn recording_path(app: &AppHandle, c: &OutputConfig) -> Result<PathBuf, String> {
    Ok(output_dir(app, c)?.join(format!("LENS {}.mkv", utc_stamp())))
}

pub(crate) fn output_dir(app: &AppHandle, c: &OutputConfig) -> Result<PathBuf, String> {
    let dir = if c.record_dir.trim().is_empty() {
        let paths = app.path();
        paths
            .video_dir()
            .or_else(|_| paths.home_dir().map(|h| h.join("Videos")))
            .or_else(|_| paths.app_data_dir().map(|d| d.join("enregistrements")))
            .map_err(|_| {
                "aucun dossier d'enregistrement trouvé : indiquez-le dans Paramètres › Diffusion"
                    .to_owned()
            })?
    } else {
        PathBuf::from(c.record_dir.trim())
    };
    std::fs::create_dir_all(&dir).map_err(|e| format!("dossier d'enregistrement : {e}"))?;
    Ok(dir)
}

// [APP-74]
pub(crate) fn utc_stamp() -> String {
    let secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let days = (secs / 86_400) as i64;
    let rem = secs % 86_400;
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + i64::from(month <= 2);
    format!(
        "{year:04}-{month:02}-{day:02} {:02}-{:02}-{:02} UTC",
        rem / 3600,
        (rem % 3600) / 60,
        rem % 60
    )
}

fn notify(app: &AppHandle) {
    let _ = app.emit("lens://output-changed", ());
}

// [APP-75]
pub fn spawn_monitor(app: AppHandle) {
    let _ = thread::Builder::new()
        .name("lens-output-monitor".to_owned())
        .spawn(move || {
            loop {
                thread::sleep(Duration::from_secs(1));
                let Some(shared) = app.try_state::<Shared>() else {
                    continue;
                };
                let engine_preview = engine_previewing(&app);
                let last_load = app
                    .try_state::<crate::sysmon::LastLoad>()
                    .and_then(|l| l.0.lock().ok().and_then(|l| l.clone()));
                let (status, changed) = {
                    let Ok(mut m) = shared.lock() else {
                        continue;
                    };
                    if m.preview.as_ref().is_some_and(OutputJob::is_finished) {
                        let error = m.preview.as_ref().and_then(|p| p.snapshot().error);
                        if let Some(p) = m.preview.take() {
                            p.stop();
                        }
                        m.last_error = error.or(Some("l'aperçu s'est arrêté".to_owned()));
                        drop(m);
                        notify(&app);
                        continue;
                    }
                    if m.stream.is_none() && m.record.is_none() {
                        continue;
                    }
                    let stream = m.stream.as_ref().map(OutputJob::snapshot);
                    let record = m.record.as_ref().map(OutputJob::snapshot);
                    let mut changed = false;

                    if let Some(s) = &stream
                        && !s.running
                    {
                        m.last_error = s.error.clone();
                        if let Some(job) = m.stream.take() {
                            job.stop();
                        }
                        changed = true;
                    }
                    if let Some(r) = &record
                        && !r.running
                    {
                        m.last_error = r.error.clone().or(m.last_error.take());
                        if let Some(job) = m.record.take() {
                            job.stop();
                        }
                        changed = true;
                    }

                    let replay_dead = m.replay.as_ref().is_some_and(|r| !r.job.snapshot().running);
                    if replay_dead && let Some(r) = m.replay.take() {
                        m.last_error = r.job.snapshot().error.or(m.last_error.take());
                        r.job.stop();
                        clear_replay_dir(&r.dir);
                        changed = true;
                    }

                    if let (Some(j), Some(s)) = (m.journal.as_mut(), stream.as_ref()) {
                        j.write(s, last_load.as_ref());
                    }
                    if m.stream.is_none() {
                        m.journal = None;
                    }
                    let mut status = compute_status(&mut m, stream.as_ref(), record.as_ref());
                    status.previewing |= engine_preview;
                    (status, changed)
                };
                crate::aura::outputs_changed(&app, &status);
                let _ = app.emit(STATUS_CHANNEL, status);
                if changed {
                    notify(&app);
                }
            }
        });
}

// [APP-76]
fn compute_status(
    m: &mut OutputManager,
    stream: Option<&JobSnapshot>,
    record: Option<&JobSnapshot>,
) -> OutputStatus {
    let main = stream.or(record);
    let mut status = OutputStatus {
        previewing: m.preview.is_some(),
        streaming: m.stream.is_some(),
        recording: m.record.is_some(),
        replaying: m.replay.is_some(),
        record_uptime_s: record.map(|r| r.uptime_s).unwrap_or(0),
        record_paused: record.is_some_and(|r| r.paused),
        error: m.last_error.clone(),
        ..OutputStatus::default()
    };
    if let Some(s) = stream {
        status.uptime_s = s.uptime_s;
        for t in &s.targets {
            let (last_sent, last_blocked) = m.counters.get(&t.label).copied().unwrap_or((0, 0));
            let sent = t.sent_bytes.saturating_sub(last_sent);
            let blocked = t.blocked_ns.saturating_sub(last_blocked);
            m.counters
                .insert(t.label.clone(), (t.sent_bytes, t.blocked_ns));
            let kbps = sent as f32 * 8.0 / 1000.0;
            let cong = (blocked as f32 / 1e9 * 100.0).clamp(0.0, 100.0);
            status.connected |= t.connected;
            status.net_kbps += kbps;
            status.cong_pct = status.cong_pct.max(cong);
            status.targets.push(TargetStatus {
                label: t.label.clone(),
                connected: t.connected,
                reconnects: t.reconnects,
                net_kbps: kbps,
                error: t.error.clone(),
            });
        }
    }
    if let Some(p) = main {
        status.fps = p.fps;
        status.drop_pct = if p.frames > 0 {
            p.drop_frames as f32 * 100.0 / p.frames as f32
        } else {
            0.0
        };
        status.enc_pct = if p.speed > 0.0 {
            ((1.0 - p.speed) * 100.0).clamp(0.0, 100.0)
        } else {
            0.0
        };
    }
    status
}

// [APP-77]
#[tauri::command]
pub async fn output_state(app: AppHandle) -> Result<OutputView, String> {
    let path = config(&app)?.ffmpeg_path;
    let detect_app = app.clone();
    tauri::async_runtime::spawn_blocking(move || ensure_detected(&detect_app, &path))
        .await
        .map_err(|e| e.to_string())?;
    view(&app)
}

// [APP-78]
#[tauri::command]
pub async fn output_detect(app: AppHandle) -> Result<OutputView, String> {
    let path = config(&app)?.ffmpeg_path;
    let detect_app = app.clone();
    tauri::async_runtime::spawn_blocking(move || detect(&detect_app, &path))
        .await
        .map_err(|e| e.to_string())?;
    view(&app)
}

// [APP-79]
#[tauri::command]
pub fn output_save(app: AppHandle, settings: OutputConfig) -> Result<OutputView, String> {
    app.state::<AppShared>()
        .lock()
        .map_err(|_| "état interne indisponible".to_owned())?
        .set_output_config(settings)?;
    view(&app)
}

// [APP-80]
#[tauri::command]
pub fn output_set_key(app: AppHandle, key: String) -> Result<OutputView, String> {
    let svc = service(&config(&app)?)?;
    StreamKeyVault::set(svc, key.trim()).map_err(|e| e.to_string())?;
    view(&app)
}

// [APP-81]
#[tauri::command]
pub fn output_clear_key(app: AppHandle) -> Result<OutputView, String> {
    let svc = service(&config(&app)?)?;
    StreamKeyVault::delete(svc).map_err(|e| e.to_string())?;
    view(&app)
}

// [APP-125]
#[tauri::command]
pub fn output_open_journals(app: AppHandle) -> Result<(), String> {
    let dir = app
        .path()
        .app_log_dir()
        .map_err(|e| e.to_string())?
        .join("diffusion");
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    open::that_detached(&dir).map_err(|e| e.to_string())
}

// [APP-82]
#[tauri::command]
pub async fn output_start_stream(app: AppHandle) -> Result<OutputView, String> {
    let c = config(&app)?;
    validate_config(&c)?;
    let multi = multi_loaded(&app);
    let mut targets = Vec::with_capacity(c.targets.len());
    for raw in active_targets(&c, multi) {
        let svc = Service::parse(raw).ok_or("service inconnu")?;
        let server = server_for(&c, svc)
            .ok_or_else(|| format!("{} : indiquez l'adresse du serveur", svc.label()))?;
        let target = parse_target(&server).map_err(|e| format!("{} : {e}", svc.label()))?;
        let key = resolve_key(&app, svc, &c)
            .await
            .map_err(|e| format!("{} : {e}", svc.label()))?;
        targets.push(StreamTarget {
            label: svc.label().to_owned(),
            target,
            key,
        });
    }

    let journal_dir = app.path().app_log_dir().ok().map(|d| d.join("diffusion"));
    let job_app = app.clone();
    tauri::async_runtime::spawn_blocking(move || -> Result<(), String> {
        ensure_detected(&job_app, &c.ffmpeg_path);
        let shared = job_app.state::<Shared>();
        let mut m = shared
            .lock()
            .map_err(|_| "diffusion indisponible".to_owned())?;
        if m.stream.is_some() {
            return Ok(());
        }
        let ffmpeg = m
            .ffmpeg
            .clone()
            .ok_or_else(|| lens_output::OutputError::FfmpegMissing.to_string())?;
        let mut settings = encode_settings(&c, &m.encoders, Some(&ffmpeg));
        if c.audio_source == "mic"
            && let Some(mixer) = crate::audio::mixer_audio(&job_app)
        {
            settings.audio = AudioSource::Mixer(mixer);
        }
        if let Some(p) = m.preview.take() {
            p.stop();
        }
        let mut job =
            OutputJob::start_stream(&ffmpeg.path, &settings, targets).map_err(|e| e.to_string())?;
        feed_program(&job_app, &mut job, &settings, &ffmpeg);
        m.stream = Some(job);
        m.last_error = None;
        m.counters.clear();
        m.journal = journal_dir
            .and_then(|dir| crate::journal::StreamJournal::create(&dir, &utc_stamp(), &settings));
        Ok(())
    })
    .await
    .map_err(|e| e.to_string())??;
    notify(&app);
    view(&app)
}

// [APP-92]
async fn resolve_key(app: &AppHandle, svc: Service, c: &OutputConfig) -> Result<String, String> {
    let from_account = if svc == Service::Twitch {
        crate::platforms::twitch_stream_key(app).await?
    } else {
        None
    };
    let key = match from_account {
        Some(key) => key,
        None => StreamKeyVault::get(svc)
            .map_err(|e| e.to_string())?
            .ok_or("aucune clé de stream enregistrée")?,
    };
    Ok(with_bandwidth_test(
        key,
        svc == Service::Twitch && c.twitch_bandwidth_test,
    ))
}

// [APP-93]
fn with_bandwidth_test(key: String, enabled: bool) -> String {
    if !enabled || key.contains("bandwidthtest=") {
        return key;
    }
    let sep = if key.contains('?') { '&' } else { '?' };
    format!("{key}{sep}bandwidthtest=true")
}

// [APP-83]
#[tauri::command]
pub async fn output_stop_stream(app: AppHandle) -> Result<OutputView, String> {
    let job = app
        .state::<Shared>()
        .lock()
        .map_err(|_| "diffusion indisponible".to_owned())?
        .stream
        .take();
    if let Some(job) = job {
        tauri::async_runtime::spawn_blocking(move || job.stop())
            .await
            .map_err(|e| e.to_string())?;
    }
    notify(&app);
    view(&app)
}

// [APP-84]
#[tauri::command]
pub async fn output_start_record(app: AppHandle) -> Result<OutputView, String> {
    let c = config(&app)?;
    validate_config(&c)?;
    let path = recording_path(&app, &c)?;
    let job_app = app.clone();
    tauri::async_runtime::spawn_blocking(move || -> Result<(), String> {
        ensure_detected(&job_app, &c.ffmpeg_path);
        let shared = job_app.state::<Shared>();
        let mut m = shared
            .lock()
            .map_err(|_| "diffusion indisponible".to_owned())?;
        if m.record.is_some() {
            return Ok(());
        }
        let ffmpeg = m
            .ffmpeg
            .clone()
            .ok_or_else(|| lens_output::OutputError::FfmpegMissing.to_string())?;
        let mut settings = encode_settings(&c, &m.encoders, Some(&ffmpeg));
        if c.audio_source == "mic"
            && let Some(mixer) = crate::audio::mixer_audio(&job_app)
        {
            settings.audio = AudioSource::Mixer(mixer);
        }
        if let Some(p) = m.preview.take() {
            p.stop();
        }
        let mut job =
            OutputJob::start_record(&ffmpeg.path, &settings, &path).map_err(|e| e.to_string())?;
        feed_program(&job_app, &mut job, &settings, &ffmpeg);
        m.record = Some(job);
        m.last_error = None;
        Ok(())
    })
    .await
    .map_err(|e| e.to_string())??;
    notify(&app);
    view(&app)
}

// [APP-238]
#[tauri::command]
pub async fn output_start_replay(app: AppHandle) -> Result<OutputView, String> {
    let c = config(&app)?;
    validate_config(&c)?;
    let dir = std::env::temp_dir().join(format!("lens-replay-{}", std::process::id()));
    let job_app = app.clone();
    tauri::async_runtime::spawn_blocking(move || -> Result<(), String> {
        ensure_detected(&job_app, &c.ffmpeg_path);
        let shared = job_app.state::<Shared>();
        let mut m = shared
            .lock()
            .map_err(|_| "diffusion indisponible".to_owned())?;
        if m.replay.is_some() {
            return Ok(());
        }
        let ffmpeg = m
            .ffmpeg
            .clone()
            .ok_or_else(|| lens_output::OutputError::FfmpegMissing.to_string())?;
        let mut settings = encode_settings(&c, &m.encoders, Some(&ffmpeg));
        if c.audio_source == "mic"
            && let Some(mixer) = crate::audio::mixer_audio(&job_app)
        {
            settings.audio = AudioSource::Mixer(mixer);
        }
        if let Some(p) = m.preview.take() {
            p.stop();
        }
        clear_replay_dir(&dir);
        let mut job = OutputJob::start_replay(&ffmpeg.path, &settings, &dir, c.replay_seconds)
            .map_err(|e| e.to_string())?;
        feed_program(&job_app, &mut job, &settings, &ffmpeg);
        m.replay = Some(Replay {
            job,
            dir,
            seconds: c.replay_seconds,
        });
        m.last_error = None;
        Ok(())
    })
    .await
    .map_err(|e| e.to_string())??;
    notify(&app);
    crate::aura::replay_changed(&app, true);
    view(&app)
}

#[tauri::command]
pub async fn output_stop_replay(app: AppHandle) -> Result<OutputView, String> {
    let replay = app
        .state::<Shared>()
        .lock()
        .map_err(|_| "diffusion indisponible".to_owned())?
        .replay
        .take();
    if let Some(r) = replay {
        tauri::async_runtime::spawn_blocking(move || {
            r.job.stop();
            clear_replay_dir(&r.dir);
        })
        .await
        .map_err(|e| e.to_string())?;
        crate::aura::replay_changed(&app, false);
    }
    notify(&app);
    view(&app)
}

// [APP-239]
#[tauri::command]
pub async fn output_save_replay(app: AppHandle) -> Result<String, String> {
    let c = config(&app)?;
    let out_dir = output_dir(&app, &c)?;
    let (ffmpeg, dir, seconds) = {
        let shared = app.state::<Shared>();
        let m = shared
            .lock()
            .map_err(|_| "diffusion indisponible".to_owned())?;
        let r = m.replay.as_ref().ok_or("le replay n'est pas lancé")?;
        let ffmpeg = m
            .ffmpeg
            .as_ref()
            .ok_or_else(|| lens_output::OutputError::FfmpegMissing.to_string())?
            .path
            .clone();
        (ffmpeg, r.dir.clone(), r.seconds)
    };
    let out = out_dir.join(format!("LENS Replay {}.mkv", utc_stamp()));
    let saved = tauri::async_runtime::spawn_blocking(move || {
        lens_output::save_replay(&ffmpeg, &dir, seconds, &out)
    })
    .await
    .map_err(|e| e.to_string())?
    .map_err(|e| e.to_string())?;
    let path = saved.display().to_string();
    crate::aura::replay_saved(&app, &path);
    let _ = app.emit("lens://replay-saved", &path);
    Ok(path)
}

pub(crate) fn live_state(app: &AppHandle) -> (bool, bool, bool) {
    app.try_state::<Shared>()
        .and_then(|m| {
            m.lock()
                .ok()
                .map(|m| (m.stream.is_some(), m.record.is_some(), m.replay.is_some()))
        })
        .unwrap_or_default()
}

fn clear_replay_dir(dir: &Path) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for e in entries.flatten() {
        let name = e.file_name().to_string_lossy().into_owned();
        if name.starts_with("replay") && name.ends_with(".ts") {
            let _ = std::fs::remove_file(e.path());
        }
    }
}

// [APP-85]
#[tauri::command]
pub async fn output_stop_record(app: AppHandle) -> Result<OutputView, String> {
    let job = app
        .state::<Shared>()
        .lock()
        .map_err(|_| "diffusion indisponible".to_owned())?
        .record
        .take();
    if let Some(job) = job {
        tauri::async_runtime::spawn_blocking(move || job.stop())
            .await
            .map_err(|e| e.to_string())?;
    }
    notify(&app);
    view(&app)
}

// [APP-259]
#[tauri::command]
pub async fn output_pause_record(app: AppHandle, paused: bool) -> Result<OutputView, String> {
    let changed = {
        let shared = app.state::<Shared>();
        let m = shared
            .lock()
            .map_err(|_| "diffusion indisponible".to_owned())?;
        let job = m
            .record
            .as_ref()
            .ok_or_else(|| "aucun enregistrement en cours".to_owned())?;
        job.set_paused(paused).map_err(|e| e.to_string())?
    };
    if changed {
        notify(&app);
        crate::aura::record_paused(&app, paused);
    }
    view(&app)
}

pub(crate) fn record_paused(app: &AppHandle) -> Option<bool> {
    let shared = app.try_state::<Shared>()?;
    let m = shared.lock().ok()?;
    m.record.as_ref().map(OutputJob::is_paused)
}

// [APP-126]
#[tauri::command]
pub async fn output_preview(app: AppHandle, on: bool) -> Result<OutputView, String> {
    let c = config(&app)?;
    if on {
        validate_config(&c)?;
    }
    let job_app = app.clone();
    tauri::async_runtime::spawn_blocking(move || -> Result<(), String> {
        ensure_detected(&job_app, &c.ffmpeg_path);
        let shared = job_app.state::<Shared>();
        let mut m = shared
            .lock()
            .map_err(|_| "diffusion indisponible".to_owned())?;
        if let Some(p) = m.preview.take() {
            p.stop();
        }
        let ffmpeg = m.ffmpeg.clone();
        // [APP-215]
        if c.video_source == "scene" {
            let ffmpeg =
                ffmpeg.ok_or_else(|| lens_output::OutputError::FfmpegMissing.to_string())?;
            let settings = encode_settings(&c, &m.encoders, Some(&ffmpeg));
            drop(m);
            if let Some(program) = job_app.try_state::<crate::program::SharedProgram>()
                && let Ok(mut p) = program.lock()
            {
                p.set_preview(
                    &job_app,
                    on,
                    (c.preview_fps, c.preview_width),
                    program_settings(&settings, &ffmpeg),
                );
            }
            return Ok(());
        }
        if !on || m.stream.is_some() || m.record.is_some() {
            return Ok(());
        }
        let ffmpeg = ffmpeg.ok_or_else(|| lens_output::OutputError::FfmpegMissing.to_string())?;
        let settings = encode_settings(&c, &m.encoders, Some(&ffmpeg));
        let mut job =
            OutputJob::start_preview(&ffmpeg.path, &settings).map_err(|e| e.to_string())?;
        feed_program(&job_app, &mut job, &settings, &ffmpeg);
        m.preview = Some(job);
        Ok(())
    })
    .await
    .map_err(|e| e.to_string())??;
    notify(&app);
    view(&app)
}

// [APP-152]
fn feed_program(
    app: &AppHandle,
    job: &mut OutputJob,
    settings: &EncodeSettings,
    ffmpeg: &FfmpegInfo,
) {
    if settings.video != VideoSource::Scene {
        return;
    }
    let Some(sink) = job.frame_sink() else {
        return;
    };
    let Some(program) = app.try_state::<crate::program::SharedProgram>() else {
        return;
    };
    if let Ok(mut p) = program.lock() {
        p.attach(app, sink, program_settings(settings, ffmpeg));
    }
}

fn program_settings(
    settings: &EncodeSettings,
    ffmpeg: &FfmpegInfo,
) -> crate::program::ProgramSettings {
    crate::program::ProgramSettings {
        width: settings.width,
        height: settings.height,
        fps: settings.fps,
        ffmpeg: ffmpeg.path.clone(),
        desktop_duplication: settings.desktop_duplication,
        ddagrab_changes_only: ffmpeg.ddagrab_changes_only,
        display: settings.display.clone(),
    }
}

pub(crate) fn engine_previewing(app: &AppHandle) -> bool {
    app.try_state::<crate::program::SharedProgram>()
        .and_then(|p| p.lock().ok().map(|p| p.previewing()))
        .unwrap_or(false)
}

// [APP-162]
pub fn stream_uptime(app: &AppHandle) -> Option<u64> {
    let shared = app.try_state::<Shared>()?;
    let m = shared.try_lock().ok()?;
    m.stream.as_ref().map(|s| s.snapshot().uptime_s)
}

// [APP-127]
pub fn spawn_preview(app: AppHandle) {
    let _ = thread::Builder::new()
        .name("lens-preview-emit".to_owned())
        .spawn(move || {
            let mut last = 0u64;
            loop {
                thread::sleep(Duration::from_millis(8));
                let Some(shared) = app.try_state::<Shared>() else {
                    continue;
                };
                let frame = {
                    let Ok(m) = shared.try_lock() else {
                        continue;
                    };
                    [&m.stream, &m.record, &m.preview]
                        .into_iter()
                        .flatten()
                        .find_map(OutputJob::preview_frame)
                };
                let Some((count, jpeg)) = frame else {
                    continue;
                };
                if count == last {
                    continue;
                }
                last = count;
                let url = format!("data:image/jpeg;base64,{}", crate::base64::encode(&jpeg));
                let _ = app.emit(PREVIEW_CHANNEL, url);
            }
        });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn configuration_par_defaut_valide() {
        assert!(validate_config(&OutputConfig::default().normalized()).is_ok());
    }

    #[test]
    fn kick_exige_une_adresse() {
        let c = OutputConfig {
            service: "kick".to_owned(),
            ..OutputConfig::default()
        }
        .normalized();
        assert!(validate_config(&c).is_err());
        let mut c = c;
        c.servers.insert(
            "kick".to_owned(),
            "rtmps://fa723fc1b171.global-contribute.live-video.net:443/app/".to_owned(),
        );
        assert!(validate_config(&c).is_ok());
    }

    #[test]
    fn multi_diffusion_sans_doublon() {
        let mut c = OutputConfig::default().normalized();
        c.targets = vec!["twitch".to_owned(), "youtube".to_owned()];
        assert!(validate_config(&c).is_ok());
        c.targets.push("twitch".to_owned());
        assert!(validate_config(&c).is_err());
        c.targets.clear();
        assert!(validate_config(&c).is_err());
    }

    #[test]
    fn valeurs_hors_bornes_refusees() {
        let c = OutputConfig {
            video_kbps: 100_000,
            ..OutputConfig::default()
        }
        .normalized();
        assert!(validate_config(&c).is_err());
        let c = OutputConfig {
            width: 1234,
            ..OutputConfig::default()
        }
        .normalized();
        assert!(validate_config(&c).is_err());
        let c = OutputConfig {
            encoder: "inconnu".to_owned(),
            ..OutputConfig::default()
        }
        .normalized();
        assert!(validate_config(&c).is_err());
    }

    #[test]
    fn mode_test_twitch() {
        assert_eq!(
            with_bandwidth_test("live_1".to_owned(), true),
            "live_1?bandwidthtest=true"
        );
        assert_eq!(
            with_bandwidth_test("live_1?a=b".to_owned(), true),
            "live_1?a=b&bandwidthtest=true"
        );
        assert_eq!(
            with_bandwidth_test("live_1?bandwidthtest=true".to_owned(), true),
            "live_1?bandwidthtest=true"
        );
        assert_eq!(with_bandwidth_test("live_1".to_owned(), false), "live_1");
    }

    #[test]
    fn horodatage_utc() {
        let s = utc_stamp();
        assert_eq!(s.len(), "2026-11-28 05-16-00 UTC".len());
        assert!(s.ends_with(" UTC"));
    }

    #[test]
    fn mire_et_encodeur_de_secours() {
        let c = OutputConfig {
            encoder: "nvenc".to_owned(),
            audio_source: "tone".to_owned(),
            ..OutputConfig::default()
        };
        let s = encode_settings(&c, &[], None);
        assert_eq!(s.encoder, Encoder::X264);
        assert_eq!(s.audio, AudioSource::Tone);
        assert_eq!(s.video, VideoSource::Scene);
    }
}
