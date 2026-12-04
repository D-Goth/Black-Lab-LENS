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

// [OUT-68]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ScreenGrab {
    Gdi,
    Dda,
    DdaChanges,
}

impl ScreenGrab {
    pub fn detect(desktop_duplication: bool, only_changes: bool) -> Self {
        match (desktop_duplication, only_changes) {
            (false, _) => Self::Gdi,
            (true, false) => Self::Dda,
            (true, true) => Self::DdaChanges,
        }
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
    grab: ScreenGrab,
) -> Option<Vec<String>> {
    let mut a: Vec<String> = Vec::new();
    push(&mut a, &["-hide_banner", "-loglevel", "error", "-nostdin"]);
    let rate = fps.to_string();
    let mut pre = String::new();
    let mut changes_only = false;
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
        (CaptureSpec::Screen { monitor }, TargetOs::Windows) if grab != ScreenGrab::Gdi => {
            changes_only = grab == ScreenGrab::DdaChanges;
            let dup = if changes_only { ":dup_frames=0" } else { "" };
            let src = format!("ddagrab=output_idx={monitor}:framerate={fps}:draw_mouse=1{dup}");
            push(&mut a, &["-f", "lavfi", "-i", &src]);
            pre = "hwdownload,format=bgra,format=bgr0,".to_owned();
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
        _ if changes_only => (
            format!("{pre}scale={width}:{height}:flags=bilinear,format=rgba"),
            "rgba",
        ),
        _ => (
            format!("{pre}fps={fps},scale={width}:{height}:flags=bilinear,format=rgba"),
            "rgba",
        ),
    };
    if changes_only {
        push(&mut a, &["-fps_mode", "passthrough"]);
    }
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

// [OUT-67]
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VideoDevice {
    pub id: String,
    pub label: String,
}

pub fn parse_dshow_devices(stderr: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let mut in_video = false;
    for line in stderr.lines() {
        if line.contains("DirectShow video devices") {
            in_video = true;
            continue;
        }
        if line.contains("DirectShow audio devices") {
            in_video = false;
            continue;
        }
        if line.contains("Alternative name") {
            continue;
        }
        let Some(start) = line.find('"') else {
            continue;
        };
        let rest = &line[start + 1..];
        let Some(end) = rest.find('"') else {
            continue;
        };
        let name = &rest[..end];
        let tail = &rest[end + 1..];
        let video = tail.contains("(video)") || (in_video && !tail.contains("(audio)"));
        if video && !name.is_empty() && !out.iter().any(|n| n == name) {
            out.push(name.to_owned());
        }
    }
    out
}

pub fn list_video_devices(ffmpeg: &Path, os: TargetOs) -> Vec<VideoDevice> {
    match os {
        TargetOs::Windows => {
            let output = command(ffmpeg)
                .args([
                    "-hide_banner",
                    "-list_devices",
                    "true",
                    "-f",
                    "dshow",
                    "-i",
                    "dummy",
                ])
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .output();
            let Ok(output) = output else {
                return Vec::new();
            };
            parse_dshow_devices(&String::from_utf8_lossy(&output.stderr))
                .into_iter()
                .map(|name| VideoDevice {
                    id: name.clone(),
                    label: name,
                })
                .collect()
        }
        _ => {
            let Ok(dir) = std::fs::read_dir("/dev") else {
                return Vec::new();
            };
            let mut nodes: Vec<String> = dir
                .flatten()
                .map(|e| e.file_name().to_string_lossy().into_owned())
                .filter(|n| {
                    n.strip_prefix("video")
                        .is_some_and(|d| !d.is_empty() && d.chars().all(|c| c.is_ascii_digit()))
                })
                .collect();
            nodes.sort_by_key(|n| n[5..].parse::<u32>().unwrap_or(u32::MAX));
            nodes
                .into_iter()
                .map(|n| {
                    let name = std::fs::read_to_string(format!("/sys/class/video4linux/{n}/name"))
                        .map(|s| s.trim().to_owned())
                        .unwrap_or_default();
                    let id = format!("/dev/{n}");
                    let label = if name.is_empty() {
                        id.clone()
                    } else {
                        format!("{name} ({id})")
                    };
                    VideoDevice { id, label }
                })
                .collect()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cameras_windows() {
        let recent = "[dshow @ 01] \"Integrated Camera\" (video)\n[dshow @ 01]   Alternative name \"@device_pnp_x\"\n[dshow @ 01] \"Micro (Realtek)\" (audio)\n[dshow @ 01] \"OBS Virtual Camera\" (none)";
        assert_eq!(parse_dshow_devices(recent), vec!["Integrated Camera"]);
        let ancien = "[dshow @ 02] DirectShow video devices (some may be both video and audio devices)\n[dshow @ 02]  \"HD Webcam C270\"\n[dshow @ 02]     Alternative name \"@device_pnp_y\"\n[dshow @ 02] DirectShow audio devices\n[dshow @ 02]  \"Micro\"";
        assert_eq!(parse_dshow_devices(ancien), vec!["HD Webcam C270"]);
    }

    #[test]
    fn arguments_de_capture() {
        let screen = capture_args(
            &CaptureSpec::Screen { monitor: 1 },
            TargetOs::Windows,
            640,
            360,
            30,
            "",
            ScreenGrab::Dda,
        )
        .unwrap()
        .join(" ");
        assert!(screen.contains("ddagrab=output_idx=1:framerate=30:draw_mouse=1 "));
        assert!(screen.contains("hwdownload,format=bgra,format=bgr0,fps=30,scale=640:360"));
        assert!(screen.ends_with("-f rawvideo -pix_fmt rgba pipe:1"));
        let changes = capture_args(
            &CaptureSpec::Screen { monitor: 0 },
            TargetOs::Windows,
            960,
            540,
            60,
            "",
            ScreenGrab::DdaChanges,
        )
        .unwrap()
        .join(" ");
        assert!(changes.contains("draw_mouse=1:dup_frames=0"));
        assert!(changes.contains("format=bgr0,scale=960:540"));
        assert!(!changes.contains("fps=60,"));
        assert!(changes.contains("-fps_mode passthrough"));
        let cam = capture_args(
            &CaptureSpec::Webcam {
                device: "/etc/passwd".into(),
            },
            TargetOs::Linux,
            640,
            360,
            30,
            "",
            ScreenGrab::Gdi,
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
            ScreenGrab::Gdi,
        );
        assert!(web.is_none());
        let clip = std::env::temp_dir().join("lens-capture-test.mp4");
        std::fs::write(&clip, b"x").unwrap();
        let media = CaptureSpec::Media {
            path: clip.to_string_lossy().into_owned(),
            looped: true,
        };
        let args = capture_args(&media, TargetOs::Linux, 1281, 721, 60, "", ScreenGrab::Gdi)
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
            ScreenGrab::Gdi,
        )
        .unwrap()
        .join(" ");
        assert!(win.contains("-f gdigrab -framerate 30 -i title=Jeu"));
    }
}
