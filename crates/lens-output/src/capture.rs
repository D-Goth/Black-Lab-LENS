use std::io::Read;
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};

use crate::OutputError;
use crate::ffmpeg::{TargetOs, command};

// [OUT-56]
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CaptureSpec {
    Screen { monitor: u32 },
    Window { title: String },
    Webcam { device: String },
    Media { path: String, looped: bool },
}

// [OUT-65]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FrameFormat {
    Rgba,
    I420,
}

impl FrameFormat {
    pub fn frame_len(self, width: u32, height: u32) -> usize {
        let px = (width as usize) * (height as usize);
        match self {
            Self::Rgba => px * 4,
            Self::I420 => px * 3 / 2,
        }
    }
}

pub fn capture_format(spec: &CaptureSpec) -> FrameFormat {
    match spec {
        CaptureSpec::Webcam { .. } | CaptureSpec::Media { .. } => FrameFormat::I420,
        _ => FrameFormat::Rgba,
    }
}

fn push(a: &mut Vec<String>, items: &[&str]) {
    a.extend(items.iter().map(|s| (*s).to_owned()));
}

// [OUT-57]
pub fn capture_args(
    spec: &CaptureSpec,
    os: TargetOs,
    width: u32,
    height: u32,
    fps: u32,
    display: &str,
    desktop_duplication: bool,
) -> Option<Vec<String>> {
    let mut a: Vec<String> = Vec::new();
    push(&mut a, &["-hide_banner", "-loglevel", "error", "-nostdin"]);
    let rate = fps.to_string();
    let mut pre = String::new();
    match (spec, os) {
        (CaptureSpec::Screen { .. }, TargetOs::Linux) => {
            push(
                &mut a,
                &[
                    "-f",
                    "x11grab",
                    "-framerate",
                    &rate,
                    "-draw_mouse",
                    "1",
                    "-i",
                    display,
                ],
            );
        }
        (CaptureSpec::Screen { monitor }, TargetOs::Windows) if desktop_duplication => {
            let src = format!("ddagrab=output_idx={monitor}:framerate={fps}:draw_mouse=1");
            push(&mut a, &["-f", "lavfi", "-i", &src]);
            pre = "hwdownload,format=bgra,".to_owned();
        }
        (CaptureSpec::Screen { .. }, TargetOs::Windows) => {
            push(
                &mut a,
                &[
                    "-f",
                    "gdigrab",
                    "-framerate",
                    &rate,
                    "-draw_mouse",
                    "1",
                    "-i",
                    "desktop",
                ],
            );
        }
        (CaptureSpec::Window { title }, TargetOs::Windows) if !title.is_empty() => {
            let target = format!("title={title}");
            push(
                &mut a,
                &["-f", "gdigrab", "-framerate", &rate, "-i", &target],
            );
        }
        (CaptureSpec::Window { .. }, _) => return None,
        (CaptureSpec::Webcam { device }, TargetOs::Linux) => {
            let dev = if device.is_empty() {
                "/dev/video0"
            } else {
                device
            };
            if !dev.starts_with("/dev/video") {
                return None;
            }
            push(&mut a, &["-f", "v4l2", "-i", dev]);
        }
        (CaptureSpec::Webcam { device }, TargetOs::Windows) => {
            if device.is_empty() {
                return None;
            }
            let target = format!("video={device}");
            push(&mut a, &["-f", "dshow", "-rtbufsize", "64M", "-i", &target]);
        }
        (CaptureSpec::Media { path, looped }, _) => {
            if path.is_empty() || path.contains("://") || !Path::new(path).is_file() {
                return None;
            }
            push(&mut a, &["-hwaccel", "auto", "-re"]);
            if *looped {
                push(&mut a, &["-stream_loop", "-1"]);
            }
            push(&mut a, &["-i", path]);
        }
    }
    let (width, height) = match capture_format(spec) {
        FrameFormat::I420 => (width & !1, height & !1),
        FrameFormat::Rgba => (width, height),
    };
    let (vf, pix) = match spec {
        CaptureSpec::Media { .. } => (
            format!("scale={width}:{height}:flags=fast_bilinear,format=yuv420p"),
            "yuv420p",
        ),
        CaptureSpec::Webcam { .. } => (
            format!("fps={fps},scale={width}:{height}:flags=fast_bilinear,format=yuv420p"),
            "yuv420p",
        ),
        _ => (
            format!("{pre}fps={fps},scale={width}:{height}:flags=bilinear,format=rgba"),
            "rgba",
        ),
    };
    push(
        &mut a,
        &[
            "-an", "-vf", &vf, "-f", "rawvideo", "-pix_fmt", pix, "pipe:1",
        ],
    );
    Some(a)
}

#[derive(Default)]
struct Latest {
    frame: Mutex<Option<Arc<Vec<u8>>>>,
    count: AtomicU64,
    stop: AtomicBool,
    ended: AtomicBool,
}

// [OUT-58]
pub struct CaptureFeed {
    child: Child,
    latest: Arc<Latest>,
    reader: Option<JoinHandle<()>>,
    pub width: u32,
    pub height: u32,
    pub format: FrameFormat,
}

impl CaptureFeed {
    pub fn start(
        ffmpeg: &Path,
        args: &[String],
        width: u32,
        height: u32,
    ) -> Result<Self, OutputError> {
        let mut cmd = command(ffmpeg);
        cmd.args(args).stdin(Stdio::null());
        Self::spawn(cmd, width, height)
    }

    pub fn start_as(
        ffmpeg: &Path,
        args: &[String],
        width: u32,
        height: u32,
        format: FrameFormat,
    ) -> Result<Self, OutputError> {
        let mut cmd = command(ffmpeg);
        cmd.args(args).stdin(Stdio::null());
        let (width, height) = match format {
            FrameFormat::I420 => (width & !1, height & !1),
            FrameFormat::Rgba => (width, height),
        };
        Self::spawn_as(cmd, width, height, format)
    }

    // [OUT-59]
    pub fn spawn(cmd: Command, width: u32, height: u32) -> Result<Self, OutputError> {
        Self::spawn_as(cmd, width, height, FrameFormat::Rgba)
    }

    pub fn spawn_as(
        mut cmd: Command,
        width: u32,
        height: u32,
        format: FrameFormat,
    ) -> Result<Self, OutputError> {
        let frame_len = format.frame_len(width, height);
        if frame_len == 0 {
            return Err(OutputError::Ffmpeg("taille de capture invalide".to_owned()));
        }
        let mut child = cmd
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|e| OutputError::Ffmpeg(e.to_string()))?;
        let mut stdout = child
            .stdout
            .take()
            .ok_or_else(|| OutputError::Ffmpeg("sortie de capture indisponible".to_owned()))?;
        let latest = Arc::new(Latest::default());
        let shared = latest.clone();
        let reader = thread::Builder::new()
            .name("lens-capture".to_owned())
            .spawn(move || {
                let mut buf = vec![0u8; frame_len];
                let mut spare: Option<Vec<u8>> = None;
                while !shared.stop.load(Ordering::Relaxed) {
                    if stdout.read_exact(&mut buf).is_err() {
                        break;
                    }
                    let next = spare.take().unwrap_or_else(|| vec![0u8; frame_len]);
                    let full = Arc::new(std::mem::replace(&mut buf, next));
                    let old = shared
                        .frame
                        .lock()
                        .ok()
                        .and_then(|mut slot| slot.replace(full));
                    spare = old.and_then(|o| Arc::try_unwrap(o).ok());
                    shared.count.fetch_add(1, Ordering::Relaxed);
                }
                shared.ended.store(true, Ordering::Relaxed);
            })
            .map_err(|e| OutputError::Ffmpeg(e.to_string()))?;
        Ok(Self {
            child,
            latest,
            reader: Some(reader),
            width,
            height,
            format,
        })
    }

    pub fn frame(&self) -> Option<(u64, Arc<Vec<u8>>)> {
        let f = self.latest.frame.lock().ok()?.clone()?;
        Some((self.latest.count.load(Ordering::Relaxed), f))
    }

    pub fn has_ended(&self) -> bool {
        self.latest.ended.load(Ordering::Relaxed)
    }
}

impl Drop for CaptureFeed {
    fn drop(&mut self) {
        self.latest.stop.store(true, Ordering::Relaxed);
        let _ = self.child.kill();
        let _ = self.child.wait();
        if let Some(r) = self.reader.take() {
            let _ = r.join();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn arguments_de_capture() {
        let screen = capture_args(
            &CaptureSpec::Screen { monitor: 1 },
            TargetOs::Windows,
            640,
            360,
            30,
            "",
            true,
        )
        .unwrap()
        .join(" ");
        assert!(screen.contains("ddagrab=output_idx=1:framerate=30"));
        assert!(screen.contains("hwdownload,format=bgra,fps=30,scale=640:360"));
        assert!(screen.ends_with("-f rawvideo -pix_fmt rgba pipe:1"));
        let cam = capture_args(
            &CaptureSpec::Webcam {
                device: "/etc/passwd".into(),
            },
            TargetOs::Linux,
            640,
            360,
            30,
            "",
            false,
        );
        assert!(cam.is_none());
        let web = capture_args(
            &CaptureSpec::Media {
                path: "http://x/y.mp4".into(),
                looped: true,
            },
            TargetOs::Linux,
            640,
            360,
            30,
            "",
            false,
        );
        assert!(web.is_none());
        let clip = std::env::temp_dir().join("lens-capture-test.mp4");
        std::fs::write(&clip, b"x").unwrap();
        let media = CaptureSpec::Media {
            path: clip.to_string_lossy().into_owned(),
            looped: true,
        };
        let args = capture_args(&media, TargetOs::Linux, 1281, 721, 60, "", false)
            .unwrap()
            .join(" ");
        assert!(args.contains("-hwaccel auto -re -stream_loop -1"));
        assert!(!args.contains("fps="));
        assert!(args.contains("scale=1280:720"));
        assert!(args.ends_with("-pix_fmt yuv420p pipe:1"));
        assert_eq!(capture_format(&media), FrameFormat::I420);
        assert_eq!(FrameFormat::I420.frame_len(1280, 720), 1280 * 720 * 3 / 2);
        let _ = std::fs::remove_file(&clip);
        let win = capture_args(
            &CaptureSpec::Window {
                title: "Jeu".into(),
            },
            TargetOs::Windows,
            640,
            360,
            30,
            "",
            false,
        )
        .unwrap()
        .join(" ");
        assert!(win.contains("-f gdigrab -framerate 30 -i title=Jeu"));
    }
}
