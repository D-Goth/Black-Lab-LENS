use std::collections::VecDeque;
use std::io::{BufRead, BufReader, Write};
use std::path::Path;
use std::process::{Child, ChildStdin, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use serde::Serialize;

use crate::OutputError;
use crate::audio_feed::AudioFeed;
use crate::ffmpeg::{AudioSource, EncodeSettings, FfProgress, Sink, TargetOs, build_args, command};
use crate::flv::FlvReader;
use crate::hub::TagHub;
use crate::pause::PauseClock;
use crate::preview::PreviewServer;
use crate::rtmp::{NetStats, RtmpTarget, publish_loop, stream_metadata};

const LOG_LINES: usize = 20;

// [OUT-30]
#[derive(Default)]
struct Shared {
    progress: Mutex<FfProgress>,
    log: Mutex<VecDeque<String>>,
    error: Mutex<Option<String>>,
    finished: AtomicBool,
    stop: AtomicBool,
}

impl Shared {
    fn fail(&self, message: String) {
        if let Ok(mut e) = self.error.lock()
            && e.is_none()
        {
            *e = Some(message);
        }
    }

    fn last_log(&self) -> Option<String> {
        self.log.lock().ok()?.back().cloned()
    }
}

// [OUT-45]
pub struct StreamTarget {
    pub label: String,
    pub target: RtmpTarget,
    pub key: String,
}

// [OUT-46]
#[derive(Debug, Clone, Serialize)]
pub struct TargetSnapshot {
    pub label: String,
    pub connected: bool,
    pub sent_bytes: u64,
    pub blocked_ns: u64,
    pub reconnects: u64,
    pub video_ts_ms: u64,
    pub audio_ts_ms: u64,
    pub skipped_tags: u64,
    pub error: Option<String>,
}

// [OUT-31]
#[derive(Debug, Clone, Serialize)]
pub struct JobSnapshot {
    pub running: bool,
    pub uptime_s: u64,
    pub paused: bool,
    pub fps: f32,
    pub encoder_kbps: f32,
    pub drop_frames: u64,
    pub frames: u64,
    pub speed: f32,
    pub targets: Vec<TargetSnapshot>,
    pub error: Option<String>,
}

// [OUT-32]
// [OUT-54]
#[derive(Clone)]
pub struct FrameSink(Arc<Mutex<Option<ChildStdin>>>, Arc<PauseClock>);

impl FrameSink {
    pub fn write(&self, frame: &[u8]) -> bool {
        // [OUT-79]
        if self.1.is_paused() {
            return self.is_open();
        }
        let Ok(mut guard) = self.0.lock() else {
            return false;
        };
        let Some(stdin) = guard.as_mut() else {
            return false;
        };
        if stdin.write_all(frame).is_err() {
            guard.take();
            return false;
        }
        true
    }

    pub fn is_open(&self) -> bool {
        self.0.lock().map(|g| g.is_some()).unwrap_or(false)
    }

    pub fn close(&self) {
        if let Ok(mut guard) = self.0.lock() {
            guard.take();
        }
    }
}

type Servers = (Option<PreviewServer>, Option<AudioFeed>, Arc<PauseClock>);

pub struct OutputJob {
    child: Arc<Mutex<Child>>,
    stdin: Option<ChildStdin>,
    frames: Option<FrameSink>,
    shared: Arc<Shared>,
    targets: Vec<(String, Arc<NetStats>)>,
    started: Instant,
    threads: Vec<JoinHandle<()>>,
    preview: Option<PreviewServer>,
    audio: Option<AudioFeed>,
    pause: Arc<PauseClock>,
    pausable: bool,
}

// [OUT-80]
pub fn can_pause(settings: &EncodeSettings) -> bool {
    settings.video == crate::ffmpeg::VideoSource::Scene
        && matches!(settings.audio, AudioSource::Mixer(_))
}

// [OUT-64]
fn audio_feed(
    settings: &EncodeSettings,
    sink: &Sink,
    pause: &Arc<PauseClock>,
) -> Option<AudioFeed> {
    let AudioSource::Mixer(mixer) = &settings.audio else {
        return None;
    };
    let channels = match sink {
        Sink::File(_) => vec![2, 3, 4, 5, 6, 7],
        Sink::Pipe | Sink::Segments { .. } => vec![0, 1],
        Sink::PreviewOnly => return None,
    };
    AudioFeed::start((mixer.0)(), channels, pause.clone()).ok()
}

impl OutputJob {
    fn spawn(
        ffmpeg: &Path,
        settings: &EncodeSettings,
        sink: &Sink,
    ) -> Result<(Child, Arc<Shared>, Servers), OutputError> {
        let preview = if settings.video == crate::ffmpeg::VideoSource::Scene {
            None
        } else {
            PreviewServer::start().ok()
        };
        let pause = Arc::new(PauseClock::default());
        let audio = audio_feed(settings, sink, &pause);
        let mut settings = settings.clone();
        settings.preview = preview.as_ref().map(|p| p.url().to_owned());
        settings.audio_url = audio.as_ref().map(|a| a.url().to_owned());
        let args = build_args(&settings, sink, TargetOs::current());
        let child = command(ffmpeg)
            .args(&args)
            .stdin(Stdio::piped())
            .stdout(if *sink == Sink::Pipe {
                Stdio::piped()
            } else {
                Stdio::null()
            })
            .stderr(Stdio::piped())
            .spawn()
            .map_err(|e| match e.kind() {
                std::io::ErrorKind::NotFound => OutputError::FfmpegMissing,
                _ => OutputError::Ffmpeg(e.to_string()),
            })?;
        Ok((child, Arc::new(Shared::default()), (preview, audio, pause)))
    }

    fn stderr_thread(child: &mut Child, shared: Arc<Shared>) -> Option<JoinHandle<()>> {
        let stderr = child.stderr.take()?;
        Some(thread::spawn(move || {
            for line in BufReader::new(stderr).lines().map_while(Result::ok) {
                let applied = shared
                    .progress
                    .lock()
                    .map(|mut p| p.apply_line(&line))
                    .ok()
                    .flatten();
                if applied.is_none()
                    && !line.trim().is_empty()
                    && let Ok(mut log) = shared.log.lock()
                {
                    log.push_back(line.chars().take(300).collect());
                    while log.len() > LOG_LINES {
                        log.pop_front();
                    }
                }
            }
        }))
    }

    fn wait_exit(child: &Arc<Mutex<Child>>, shared: &Shared) {
        loop {
            let status = child
                .lock()
                .ok()
                .and_then(|mut c| c.try_wait().ok().flatten());
            if let Some(status) = status {
                if !status.success() && !shared.stop.load(Ordering::Relaxed) {
                    let detail = shared
                        .last_log()
                        .unwrap_or_else(|| "arrêt inattendu".to_owned());
                    shared.fail(format!("FFmpeg : {detail}"));
                }
                break;
            }
            thread::sleep(Duration::from_millis(200));
        }
        shared.finished.store(true, Ordering::Relaxed);
    }

    // [OUT-33]
    pub fn start_stream(
        ffmpeg: &Path,
        settings: &EncodeSettings,
        targets: Vec<StreamTarget>,
    ) -> Result<Self, OutputError> {
        if targets.is_empty() {
            return Err(OutputError::InvalidUrl(
                "aucun service de diffusion choisi".to_owned(),
            ));
        }
        let (mut child, shared, (preview, audio, pause)) =
            Self::spawn(ffmpeg, settings, &Sink::Pipe)?;
        let stdout = child
            .stdout
            .take()
            .ok_or_else(|| OutputError::Ffmpeg("sortie indisponible".to_owned()))?;
        let stdin = child.stdin.take();
        let mut threads: Vec<JoinHandle<()>> = Self::stderr_thread(&mut child, shared.clone())
            .into_iter()
            .collect();
        let child = Arc::new(Mutex::new(child));
        let hub = Arc::new(TagHub::default());

        let mut stats = Vec::new();
        for t in targets {
            let net = Arc::new(NetStats::default());
            stats.push((t.label.clone(), net.clone()));
            let (hub, shared) = (hub.clone(), shared.clone());
            let meta = stream_metadata(settings);
            threads.push(thread::spawn(move || {
                publish_loop(&t.target, &t.key, &meta, &hub, &net, &shared.stop);
                drop(t);
            }));
        }

        let (read_shared, read_child, read_hub) = (shared.clone(), child.clone(), hub.clone());
        threads.push(thread::spawn(move || {
            let mut reader = FlvReader::new(stdout);
            loop {
                match reader.next_tag() {
                    Ok(Some(tag)) => read_hub.push(tag),
                    Ok(None) => break,
                    Err(e) => {
                        if !read_shared.stop.load(Ordering::Relaxed) {
                            read_shared.fail(format!("FFmpeg : {e}"));
                        }
                        break;
                    }
                }
            }
            read_hub.close();
            Self::wait_exit(&read_child, &read_shared);
        }));

        Ok(Self {
            child,
            stdin,
            frames: None,
            shared,
            targets: stats,
            started: Instant::now(),
            threads,
            preview,
            audio,
            pause,
            pausable: false,
        })
    }

    // [OUT-34]
    pub fn start_record(
        ffmpeg: &Path,
        settings: &EncodeSettings,
        path: &Path,
    ) -> Result<Self, OutputError> {
        let mut job = Self::start_file(ffmpeg, settings, &Sink::File(path.to_path_buf()))?;
        job.pausable = can_pause(settings);
        Ok(job)
    }

    // [OUT-81]
    pub fn set_paused(&self, on: bool) -> Result<bool, OutputError> {
        if !self.pausable {
            return Err(OutputError::Ffmpeg(
                "pause possible seulement avec l'image des scènes et le son du mélangeur"
                    .to_owned(),
            ));
        }
        Ok(self.pause.set(on, Instant::now()))
    }

    pub fn is_paused(&self) -> bool {
        self.pause.is_paused()
    }

    pub fn can_pause(&self) -> bool {
        self.pausable
    }

    // [OUT-72]
    pub fn start_replay(
        ffmpeg: &Path,
        settings: &EncodeSettings,
        dir: &Path,
        seconds: u32,
    ) -> Result<Self, OutputError> {
        std::fs::create_dir_all(dir).map_err(|e| OutputError::Ffmpeg(e.to_string()))?;
        let sink = Sink::Segments {
            dir: dir.to_path_buf(),
            keep: crate::ffmpeg::replay_segments(seconds),
        };
        Self::start_file(ffmpeg, settings, &sink)
    }

    fn start_file(
        ffmpeg: &Path,
        settings: &EncodeSettings,
        sink: &Sink,
    ) -> Result<Self, OutputError> {
        let (mut child, shared, (preview, audio, pause)) = Self::spawn(ffmpeg, settings, sink)?;
        let stdin = child.stdin.take();
        let mut threads: Vec<JoinHandle<()>> = Self::stderr_thread(&mut child, shared.clone())
            .into_iter()
            .collect();
        let child = Arc::new(Mutex::new(child));
        let (wait_shared, wait_child) = (shared.clone(), child.clone());
        threads.push(thread::spawn(move || {
            Self::wait_exit(&wait_child, &wait_shared)
        }));
        Ok(Self {
            child,
            stdin,
            frames: None,
            shared,
            targets: Vec::new(),
            started: Instant::now(),
            threads,
            preview,
            audio,
            pause,
            pausable: false,
        })
    }

    // [OUT-53]
    pub fn start_preview(ffmpeg: &Path, settings: &EncodeSettings) -> Result<Self, OutputError> {
        let (mut child, shared, (preview, audio, pause)) =
            Self::spawn(ffmpeg, settings, &Sink::PreviewOnly)?;
        if preview.is_none() {
            let _ = child.kill();
            return Err(OutputError::Ffmpeg("aperçu indisponible".to_owned()));
        }
        let stdin = child.stdin.take();
        let mut threads: Vec<JoinHandle<()>> = Self::stderr_thread(&mut child, shared.clone())
            .into_iter()
            .collect();
        let child = Arc::new(Mutex::new(child));
        let (wait_shared, wait_child) = (shared.clone(), child.clone());
        threads.push(thread::spawn(move || {
            Self::wait_exit(&wait_child, &wait_shared)
        }));
        Ok(Self {
            child,
            stdin,
            frames: None,
            shared,
            targets: Vec::new(),
            started: Instant::now(),
            threads,
            preview,
            audio,
            pause,
            pausable: false,
        })
    }

    pub fn preview_frame(&self) -> Option<(u64, Arc<Vec<u8>>)> {
        self.preview.as_ref()?.frame()
    }

    pub fn is_finished(&self) -> bool {
        self.shared.finished.load(Ordering::Relaxed)
    }

    // [OUT-35]
    pub fn snapshot(&self) -> JobSnapshot {
        let p = self
            .shared
            .progress
            .lock()
            .map(|p| p.clone())
            .unwrap_or_default();
        JobSnapshot {
            running: !self.is_finished(),
            uptime_s: self
                .started
                .elapsed()
                .saturating_sub(self.pause.paused_for(Instant::now()))
                .as_secs(),
            paused: self.pause.is_paused(),
            fps: p.fps,
            encoder_kbps: p.bitrate_kbps,
            drop_frames: p.drop_frames,
            frames: p.frame,
            speed: p.speed,
            targets: self
                .targets
                .iter()
                .map(|(label, n)| TargetSnapshot {
                    label: label.clone(),
                    connected: n.connected.load(Ordering::Relaxed),
                    sent_bytes: n.bytes_sent.load(Ordering::Relaxed),
                    blocked_ns: n.blocked_ns.load(Ordering::Relaxed),
                    reconnects: n.reconnects.load(Ordering::Relaxed),
                    video_ts_ms: n.video_ts_ms.load(Ordering::Relaxed),
                    audio_ts_ms: n.audio_ts_ms.load(Ordering::Relaxed),
                    skipped_tags: n.skipped_tags.load(Ordering::Relaxed),
                    error: n.last_error.lock().ok().and_then(|e| e.clone()),
                })
                .collect(),
            error: self.shared.error.lock().ok().and_then(|e| e.clone()),
        }
    }

    // [OUT-36]
    // [OUT-55]
    pub fn frame_sink(&mut self) -> Option<FrameSink> {
        if self.frames.is_none() {
            let stdin = self.stdin.take()?;
            self.frames = Some(FrameSink(
                Arc::new(Mutex::new(Some(stdin))),
                self.pause.clone(),
            ));
        }
        self.frames.clone()
    }

    pub fn stop(mut self) {
        self.shared.stop.store(true, Ordering::Relaxed);
        if let Some(frames) = self.frames.take() {
            frames.close();
        }
        self.audio.take();
        if let Some(mut stdin) = self.stdin.take() {
            let _ = stdin.write_all(b"q\n");
            let _ = stdin.flush();
        }
        let deadline = Instant::now() + Duration::from_secs(5);
        while !self.is_finished() && Instant::now() < deadline {
            thread::sleep(Duration::from_millis(100));
        }
        if let Ok(mut c) = self.child.lock() {
            let _ = c.kill();
            let _ = c.wait();
        }
        for t in self.threads.drain(..) {
            let _ = t.join();
        }
    }
}

impl Drop for OutputJob {
    fn drop(&mut self) {
        self.shared.stop.store(true, Ordering::Relaxed);
        if let Ok(mut c) = self.child.lock() {
            let _ = c.kill();
        }
    }
}
