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
use crate::ffmpeg::{EncodeSettings, FfProgress, Sink, TargetOs, build_args, command};
use crate::rtmp::{NetStats, RtmpTarget, publish};

const LOG_LINES: usize = 20;

// [OUT-30]
#[derive(Default)]
struct Shared {
    progress: Mutex<FfProgress>,
    log: Mutex<VecDeque<String>>,
    error: Mutex<Option<String>>,
    finished: AtomicBool,
    stop: AtomicBool,
    net: Arc<NetStats>,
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

// [OUT-31]
#[derive(Debug, Clone, Serialize)]
pub struct JobSnapshot {
    pub running: bool,
    pub connected: bool,
    pub uptime_s: u64,
    pub fps: f32,
    pub encoder_kbps: f32,
    pub sent_bytes: u64,
    pub drop_frames: u64,
    pub frames: u64,
    pub speed: f32,
    pub blocked_ns: u64,
    pub error: Option<String>,
}

// [OUT-32]
pub struct OutputJob {
    child: Arc<Mutex<Child>>,
    stdin: Option<ChildStdin>,
    shared: Arc<Shared>,
    started: Instant,
    threads: Vec<JoinHandle<()>>,
}

impl OutputJob {
    fn spawn(
        ffmpeg: &Path,
        settings: &EncodeSettings,
        sink: &Sink,
    ) -> Result<(Child, Arc<Shared>), OutputError> {
        let args = build_args(settings, sink, TargetOs::current());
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
        Ok((child, Arc::new(Shared::default())))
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

    // [OUT-33]
    pub fn start_stream(
        ffmpeg: &Path,
        settings: &EncodeSettings,
        target: RtmpTarget,
        stream_key: String,
    ) -> Result<Self, OutputError> {
        let (mut child, shared) = Self::spawn(ffmpeg, settings, &Sink::Pipe)?;
        let stdout = child
            .stdout
            .take()
            .ok_or_else(|| OutputError::Ffmpeg("sortie indisponible".to_owned()))?;
        let stdin = child.stdin.take();
        let mut threads: Vec<JoinHandle<()>> = Self::stderr_thread(&mut child, shared.clone())
            .into_iter()
            .collect();
        let child = Arc::new(Mutex::new(child));

        let pub_shared = shared.clone();
        let pub_child = child.clone();
        threads.push(thread::spawn(move || {
            let result = publish(
                &target,
                &stream_key,
                stdout,
                pub_shared.net.clone(),
                &pub_shared.stop,
            );
            drop(stream_key);
            if let Err(err) = result {
                pub_shared.fail(err.to_string());
                if let Ok(mut c) = pub_child.lock() {
                    let _ = c.kill();
                }
            }
            let failed = pub_child
                .lock()
                .ok()
                .and_then(|mut c| c.wait().ok())
                .is_some_and(|s| !s.success());
            if failed && !pub_shared.stop.load(Ordering::Relaxed) {
                let detail = pub_shared
                    .last_log()
                    .unwrap_or_else(|| "arrêt inattendu".to_owned());
                pub_shared.fail(format!("FFmpeg : {detail}"));
            }
            pub_shared.finished.store(true, Ordering::Relaxed);
        }));

        Ok(Self {
            child,
            stdin,
            shared,
            started: Instant::now(),
            threads,
        })
    }

    // [OUT-34]
    pub fn start_record(
        ffmpeg: &Path,
        settings: &EncodeSettings,
        path: &Path,
    ) -> Result<Self, OutputError> {
        let (mut child, shared) = Self::spawn(ffmpeg, settings, &Sink::File(path.to_path_buf()))?;
        let stdin = child.stdin.take();
        let mut threads: Vec<JoinHandle<()>> = Self::stderr_thread(&mut child, shared.clone())
            .into_iter()
            .collect();
        let child = Arc::new(Mutex::new(child));

        let wait_shared = shared.clone();
        let wait_child = child.clone();
        threads.push(thread::spawn(move || {
            loop {
                let status = wait_child
                    .lock()
                    .ok()
                    .and_then(|mut c| c.try_wait().ok().flatten());
                if let Some(status) = status {
                    if !status.success() && !wait_shared.stop.load(Ordering::Relaxed) {
                        let detail = wait_shared
                            .last_log()
                            .unwrap_or_else(|| "arrêt inattendu".to_owned());
                        wait_shared.fail(format!("FFmpeg : {detail}"));
                    }
                    break;
                }
                thread::sleep(Duration::from_millis(200));
            }
            wait_shared.finished.store(true, Ordering::Relaxed);
        }));

        Ok(Self {
            child,
            stdin,
            shared,
            started: Instant::now(),
            threads,
        })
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
            connected: self.shared.net.connected.load(Ordering::Relaxed),
            uptime_s: self.started.elapsed().as_secs(),
            fps: p.fps,
            encoder_kbps: p.bitrate_kbps,
            sent_bytes: self.shared.net.bytes_sent.load(Ordering::Relaxed),
            drop_frames: p.drop_frames,
            frames: p.frame,
            speed: p.speed,
            blocked_ns: self.shared.net.blocked_ns.load(Ordering::Relaxed),
            error: self.shared.error.lock().ok().and_then(|e| e.clone()),
        }
    }

    // [OUT-36]
    pub fn stop(mut self) {
        self.shared.stop.store(true, Ordering::Relaxed);
        if let Some(mut stdin) = self.stdin.take() {
            let _ = stdin.write_all(b"q\n");
            let _ = stdin.flush();
        }
        let deadline = Instant::now() + Duration::from_secs(5);
        while !self.is_finished() && Instant::now() < deadline {
            let exited = self
                .child
                .lock()
                .ok()
                .and_then(|mut c| c.try_wait().ok().flatten())
                .is_some();
            if exited {
                break;
            }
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
