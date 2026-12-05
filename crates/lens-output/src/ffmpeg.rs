use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use serde::{Deserialize, Serialize};

// [OUT-18]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Encoder {
    Nvenc,
    Qsv,
    Amf,
    Vaapi,
    X264,
}

impl Encoder {
    pub const PREFERENCE: [Encoder; 5] = [
        Encoder::Nvenc,
        Encoder::Qsv,
        Encoder::Amf,
        Encoder::Vaapi,
        Encoder::X264,
    ];

    pub fn ffmpeg_name(self) -> &'static str {
        match self {
            Encoder::Nvenc => "h264_nvenc",
            Encoder::Qsv => "h264_qsv",
            Encoder::Amf => "h264_amf",
            Encoder::Vaapi => "h264_vaapi",
            Encoder::X264 => "libx264",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Encoder::Nvenc => "NVIDIA NVENC H.264 (GPU)",
            Encoder::Qsv => "Intel Quick Sync H.264 (GPU)",
            Encoder::Amf => "AMD AMF H.264 (GPU)",
            Encoder::Vaapi => "VA-API H.264 (GPU Linux)",
            Encoder::X264 => "x264 (processeur)",
        }
    }

    pub fn key(self) -> &'static str {
        match self {
            Encoder::Nvenc => "nvenc",
            Encoder::Qsv => "qsv",
            Encoder::Amf => "amf",
            Encoder::Vaapi => "vaapi",
            Encoder::X264 => "x264",
        }
    }

    pub fn parse(raw: &str) -> Option<Self> {
        Encoder::PREFERENCE.into_iter().find(|e| e.key() == raw)
    }
}

// [OUT-19]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum VideoSource {
    Test,
    Screen,
    Scene,
}

// [OUT-20]
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AudioSource {
    Microphone(Option<String>),
    Mixer(crate::audio_feed::MixerAudio),
    Tone,
    Silence,
}

// [OUT-21]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TargetOs {
    Linux,
    Windows,
}

impl TargetOs {
    pub fn current() -> Self {
        if cfg!(windows) {
            TargetOs::Windows
        } else {
            TargetOs::Linux
        }
    }
}

// [OUT-22]
#[derive(Debug, Clone, PartialEq)]
pub struct EncodeSettings {
    pub width: u32,
    pub height: u32,
    pub fps: u32,
    pub video_kbps: u32,
    pub audio_kbps: u32,
    pub encoder: Encoder,
    pub video: VideoSource,
    pub audio: AudioSource,
    pub display: String,
    pub desktop_duplication: bool,
    pub software: String,
    pub preview: Option<String>,
    pub preview_fps: u32,
    pub preview_width: u32,
    pub audio_url: Option<String>,
    pub nv12: bool,
}

// [OUT-23]
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Sink {
    Pipe,
    File(PathBuf),
    PreviewOnly,
    Segments { dir: PathBuf, keep: u32 },
}

// [OUT-71]
pub const REPLAY_SEGMENT_S: u32 = 2;

pub fn replay_segments(seconds: u32) -> u32 {
    seconds.div_ceil(REPLAY_SEGMENT_S) + 3
}

// [OUT-52]
// [OUT-66]
pub fn preview_quality(width: u32) -> (u32, &'static str) {
    match width {
        0..=640 => (640, "8"),
        641..=960 => (960, "5"),
        _ => (1280, "3"),
    }
}

fn push_preview(a: &mut Vec<String>, url: &str, fps: u32, width: u32) {
    let (width, q) = preview_quality(width);
    let vf = format!("fps={},scale={width}:-2:flags=bilinear", fps.clamp(1, 60));
    push(
        a,
        &[
            "-map", "0:v:0", "-an", "-vf", &vf, "-c:v", "mjpeg", "-q:v", q, "-f", "mjpeg", url,
        ],
    );
}

fn push(args: &mut Vec<String>, items: &[&str]) {
    args.extend(items.iter().map(|s| (*s).to_owned()));
}

// [OUT-24]
pub fn build_args(s: &EncodeSettings, sink: &Sink, os: TargetOs) -> Vec<String> {
    let mut a = Vec::new();
    push(
        &mut a,
        &[
            "-hide_banner",
            "-loglevel",
            "error",
            "-nostats",
            "-progress",
            "pipe:2",
        ],
    );
    if s.encoder == Encoder::Vaapi {
        push(&mut a, &["-vaapi_device", "/dev/dri/renderD128"]);
    }

    let fps = s.fps.to_string();
    match s.video {
        VideoSource::Scene => {
            let size = format!("{}x{}", s.width, s.height);
            push(
                &mut a,
                &[
                    "-f",
                    "rawvideo",
                    "-pix_fmt",
                    if s.nv12 { "nv12" } else { "rgba" },
                    "-video_size",
                    &size,
                    "-framerate",
                    &fps,
                    "-thread_queue_size",
                    "64",
                    "-i",
                    "pipe:0",
                ],
            );
        }
        VideoSource::Test => {
            let src = format!("testsrc2=size={}x{}:rate={}", s.width, s.height, s.fps);
            push(&mut a, &["-re", "-f", "lavfi", "-i", &src]);
        }
        VideoSource::Screen => match os {
            TargetOs::Linux => push(
                &mut a,
                &[
                    "-f",
                    "x11grab",
                    "-framerate",
                    &fps,
                    "-draw_mouse",
                    "1",
                    "-i",
                    &s.display,
                ],
            ),
            TargetOs::Windows if s.desktop_duplication => {
                let src = format!(
                    "ddagrab=output_idx=0:framerate={fps}:draw_mouse=1,hwdownload,format=bgra"
                );
                push(&mut a, &["-f", "lavfi", "-i", &src]);
            }
            TargetOs::Windows => push(
                &mut a,
                &[
                    "-f",
                    "gdigrab",
                    "-framerate",
                    &fps,
                    "-draw_mouse",
                    "1",
                    "-i",
                    "desktop",
                ],
            ),
        },
    }

    if *sink == Sink::PreviewOnly {
        if let Some(url) = &s.preview {
            push_preview(&mut a, url, s.preview_fps, s.preview_width);
        }
        return a;
    }
    let silence = "anullsrc=channel_layout=stereo:sample_rate=48000";
    match (&s.audio, os) {
        (AudioSource::Tone, _) => push(
            &mut a,
            &[
                "-re",
                "-f",
                "lavfi",
                "-i",
                "sine=frequency=440:sample_rate=48000",
            ],
        ),
        (AudioSource::Microphone(_), TargetOs::Linux) => {
            push(&mut a, &["-f", "pulse", "-i", "default"])
        }
        (AudioSource::Microphone(Some(name)), TargetOs::Windows) => {
            let device = format!("audio={name}");
            push(&mut a, &["-f", "dshow", "-i", &device]);
        }
        (AudioSource::Mixer(_), _) if s.audio_url.is_some() => {
            let url = s.audio_url.as_deref().unwrap_or_default();
            let channels = if matches!(sink, Sink::File(_)) {
                "6"
            } else {
                "2"
            };
            push(
                &mut a,
                &[
                    "-thread_queue_size",
                    "1024",
                    "-f",
                    "f32le",
                    "-ar",
                    "48000",
                    "-ac",
                    channels,
                    "-i",
                    url,
                ],
            );
        }
        (AudioSource::Microphone(None), TargetOs::Windows)
        | (AudioSource::Silence, _)
        | (AudioSource::Mixer(_), _) => {
            push(&mut a, &["-re", "-f", "lavfi", "-i", silence]);
        }
    }

    let tracks = matches!(s.audio, AudioSource::Mixer(_))
        && s.audio_url.is_some()
        && matches!(sink, Sink::File(_));
    if tracks {
        push(
            &mut a,
            &[
                "-filter_complex",
                "[1:a]asplit=3[s0][s1][s2];[s0]pan=stereo|c0=c0|c1=c1[a0];[s1]pan=stereo|c0=c2|c1=c3[a1];[s2]pan=stereo|c0=c4|c1=c5[a2]",
                "-map",
                "0:v:0",
                "-map",
                "[a0]",
                "-map",
                "[a1]",
                "-map",
                "[a2]",
                "-metadata:s:a:0",
                "title=Mix complet",
                "-metadata:s:a:1",
                "title=Micros seuls",
                "-metadata:s:a:2",
                "title=Sans les micros",
            ],
        );
    } else {
        push(&mut a, &["-map", "0:v:0", "-map", "1:a:0"]);
    }

    // [OUT-69]
    let gpu_frames = s.nv12 && s.video == VideoSource::Scene;
    let scale = format!("scale={}:{}:flags=bicubic", s.width, s.height);
    let filter = match (gpu_frames, s.encoder == Encoder::Vaapi) {
        (true, true) => Some("format=nv12,hwupload".to_owned()),
        (true, false) => None,
        (false, true) => Some(format!("{scale},format=nv12,hwupload")),
        (false, false) => Some(format!("{scale},format=yuv420p")),
    };
    if let Some(filter) = &filter {
        push(&mut a, &["-vf", filter]);
    }
    push(&mut a, &["-r", &fps]);
    if gpu_frames {
        push(
            &mut a,
            &[
                "-colorspace",
                "bt709",
                "-color_primaries",
                "bt709",
                "-color_trc",
                "bt709",
                "-color_range",
                "tv",
            ],
        );
    }

    let kbps = format!("{}k", s.video_kbps);
    let buf = kbps.clone();
    let gop = (s.fps * 2).to_string();
    push(&mut a, &["-c:v", s.encoder.ffmpeg_name()]);
    match s.encoder {
        Encoder::X264 => push(
            &mut a,
            &[
                "-preset",
                "veryfast",
                "-profile:v",
                "high",
                "-sc_threshold",
                "0",
            ],
        ),
        Encoder::Nvenc => push(
            &mut a,
            &[
                "-preset",
                "p5",
                "-tune",
                "hq",
                "-rc",
                "cbr",
                "-profile:v",
                "high",
            ],
        ),
        Encoder::Qsv => push(&mut a, &["-preset", "veryfast", "-profile:v", "high"]),
        Encoder::Amf => push(
            &mut a,
            &["-usage", "transcoding", "-rc", "cbr", "-profile:v", "high"],
        ),
        Encoder::Vaapi => push(&mut a, &["-rc_mode", "CBR", "-profile:v", "high"]),
    }
    push(
        &mut a,
        &[
            "-b:v",
            &kbps,
            "-maxrate",
            &kbps,
            "-bufsize",
            &buf,
            "-g",
            &gop,
            "-keyint_min",
            &gop,
        ],
    );

    let akbps = format!("{}k", s.audio_kbps);
    push(
        &mut a,
        &["-c:a", "aac", "-b:a", &akbps, "-ar", "48000", "-ac", "2"],
    );

    match sink {
        Sink::Pipe => push(
            &mut a,
            &["-f", "flv", "-flvflags", "no_duration_filesize", "pipe:1"],
        ),
        Sink::File(path) => {
            push(&mut a, &["-f", "matroska"]);
            a.push(path.to_string_lossy().into_owned());
        }
        Sink::PreviewOnly => {}
        Sink::Segments { dir, keep } => {
            let every = format!("expr:gte(t,n_forced*{REPLAY_SEGMENT_S})");
            let time = REPLAY_SEGMENT_S.to_string();
            let wrap = keep.to_string();
            push(
                &mut a,
                &[
                    "-force_key_frames",
                    &every,
                    "-f",
                    "segment",
                    "-segment_time",
                    &time,
                    "-segment_wrap",
                    &wrap,
                    "-segment_format",
                    "mpegts",
                ],
            );
            a.push(dir.join("replay%03d.ts").to_string_lossy().into_owned());
        }
    }
    if let Some(url) = &s.preview {
        push_preview(&mut a, url, s.preview_fps, s.preview_width);
    }
    a
}

// [OUT-25]
#[derive(Debug, Clone, Default, PartialEq)]
pub struct FfProgress {
    pub frame: u64,
    pub fps: f32,
    pub bitrate_kbps: f32,
    pub dup_frames: u64,
    pub drop_frames: u64,
    pub speed: f32,
    pub out_time_ms: u64,
}

impl FfProgress {
    // [OUT-26]
    pub fn apply_line(&mut self, line: &str) -> Option<bool> {
        let (key, value) = line.trim().split_once('=')?;
        let value = value.trim();
        match key {
            "frame" => self.frame = value.parse().unwrap_or(self.frame),
            "fps" => self.fps = value.parse().unwrap_or(self.fps),
            "bitrate" => {
                self.bitrate_kbps = value
                    .trim_end_matches("kbits/s")
                    .parse()
                    .unwrap_or(self.bitrate_kbps);
            }
            "dup_frames" => self.dup_frames = value.parse().unwrap_or(self.dup_frames),
            "drop_frames" => self.drop_frames = value.parse().unwrap_or(self.drop_frames),
            "speed" => self.speed = value.trim_end_matches('x').parse().unwrap_or(self.speed),
            "out_time_us" | "out_time_ms" => {
                self.out_time_ms = value
                    .parse::<u64>()
                    .map(|us| us / 1000)
                    .unwrap_or(self.out_time_ms);
            }
            "progress" => return Some(value == "end"),
            _ => return None,
        }
        Some(false)
    }
}

// [OUT-27]
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct FfmpegInfo {
    pub path: PathBuf,
    pub version: String,
    pub desktop_duplication: bool,
    pub ddagrab_changes_only: bool,
}

// [OUT-47]
fn has_filter(path: &Path, name: &str) -> bool {
    command(path)
        .args(["-hide_banner", "-filters"])
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output()
        .map(|out| {
            String::from_utf8_lossy(&out.stdout)
                .lines()
                .any(|l| l.split_whitespace().nth(1) == Some(name))
        })
        .unwrap_or(false)
}

// [OUT-70]
fn filter_has_option(path: &Path, filter: &str, option: &str) -> bool {
    command(path)
        .args(["-hide_banner", "-h", &format!("filter={filter}")])
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output()
        .map(|out| {
            String::from_utf8_lossy(&out.stdout)
                .lines()
                .any(|l| l.split_whitespace().next() == Some(option))
        })
        .unwrap_or(false)
}

pub(crate) fn command(path: &Path) -> Command {
    #[cfg_attr(not(windows), allow(unused_mut))]
    let mut cmd = Command::new(path);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000);
    }
    cmd
}

// [OUT-28]
pub fn locate_ffmpeg(configured: &str) -> Option<FfmpegInfo> {
    let exe = if cfg!(windows) {
        "ffmpeg.exe"
    } else {
        "ffmpeg"
    };
    let mut candidates: Vec<PathBuf> = Vec::new();
    if !configured.trim().is_empty() {
        candidates.push(PathBuf::from(configured.trim()));
    }
    if let Some(dir) = std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(Path::to_path_buf))
    {
        candidates.push(dir.join(exe));
    }
    candidates.push(PathBuf::from(exe));

    candidates.into_iter().find_map(|path| {
        let out = command(&path)
            .args(["-hide_banner", "-version"])
            .stdin(Stdio::null())
            .stderr(Stdio::null())
            .output()
            .ok()?;
        if !out.status.success() {
            return None;
        }
        let first = String::from_utf8_lossy(&out.stdout)
            .lines()
            .next()?
            .to_owned();
        let version = first
            .split_whitespace()
            .nth(2)
            .unwrap_or("?")
            .chars()
            .take(40)
            .collect();
        let desktop_duplication = cfg!(windows) && has_filter(&path, "ddagrab");
        let ddagrab_changes_only =
            desktop_duplication && filter_has_option(&path, "ddagrab", "dup_frames");
        Some(FfmpegInfo {
            path,
            version,
            desktop_duplication,
            ddagrab_changes_only,
        })
    })
}

// [OUT-29]
pub fn detect_encoders(ffmpeg: &Path) -> Vec<Encoder> {
    Encoder::PREFERENCE
        .into_iter()
        .filter(|e| *e != Encoder::Vaapi || cfg!(target_os = "linux"))
        .filter(|e| probe(ffmpeg, *e))
        .collect()
}

fn probe(ffmpeg: &Path, encoder: Encoder) -> bool {
    let mut cmd = command(ffmpeg);
    cmd.args(["-hide_banner", "-loglevel", "error"]);
    if encoder == Encoder::Vaapi {
        cmd.args(["-vaapi_device", "/dev/dri/renderD128"]);
    }
    cmd.args(["-f", "lavfi", "-i", "color=c=black:s=640x360:r=30:d=0.3"]);
    if encoder == Encoder::Vaapi {
        cmd.args(["-vf", "format=nv12,hwupload"]);
    }
    cmd.args([
        "-frames:v",
        "5",
        "-c:v",
        encoder.ffmpeg_name(),
        "-f",
        "null",
        "-",
    ])
    .stdin(Stdio::null())
    .stdout(Stdio::null())
    .stderr(Stdio::null())
    .status()
    .map(|s| s.success())
    .unwrap_or(false)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nettete_de_l_apercu() {
        assert_eq!(preview_quality(640), (640, "8"));
        assert_eq!(preview_quality(960), (960, "5"));
        assert_eq!(preview_quality(4000), (1280, "3"));
    }

    #[test]
    fn melangeur_et_pistes_separees() {
        let mut s = settings();
        s.audio = AudioSource::Mixer(crate::audio_feed::MixerAudio(std::sync::Arc::new(|| {
            Box::new(|_: &mut Vec<f32>| {})
        })));
        s.audio_url = Some("tcp://127.0.0.1:7000".to_owned());
        let stream = build_args(&s, &Sink::Pipe, TargetOs::Linux).join(" ");
        assert!(stream.contains("-f f32le -ar 48000 -ac 2 -i tcp://127.0.0.1:7000"));
        assert!(stream.contains("-map 0:v:0 -map 1:a:0"));
        let rec = build_args(&s, &Sink::File("/tmp/a.mkv".into()), TargetOs::Linux).join(" ");
        assert!(rec.contains("-ac 6 -i tcp://127.0.0.1:7000"));
        assert!(rec.contains("-map [a0] -map [a1] -map [a2]"));
        assert!(rec.contains("title=Micros seuls"));
        s.audio_url = None;
        let fallback = build_args(&s, &Sink::Pipe, TargetOs::Linux).join(" ");
        assert!(fallback.contains("anullsrc"));
    }

    #[test]
    fn apercu_en_sortie_secondaire_et_seul() {
        let mut s = settings();
        s.preview = Some("tcp://127.0.0.1:5000".to_owned());
        let full = build_args(&s, &Sink::Pipe, TargetOs::Linux).join(" ");
        assert!(full.contains("pipe:1 -map 0:v:0 -an -vf fps=10,scale=640:-2"));
        assert!(full.ends_with("-f mjpeg tcp://127.0.0.1:5000"));
        let only = build_args(&s, &Sink::PreviewOnly, TargetOs::Linux).join(" ");
        assert!(!only.contains("-map 1:a:0"));
        assert!(!only.contains("flv"));
        assert!(only.ends_with("-f mjpeg tcp://127.0.0.1:5000"));
    }

    fn settings() -> EncodeSettings {
        EncodeSettings {
            width: 1280,
            height: 720,
            fps: 30,
            video_kbps: 4500,
            audio_kbps: 160,
            encoder: Encoder::X264,
            video: VideoSource::Test,
            audio: AudioSource::Tone,
            display: ":0.0".to_owned(),
            desktop_duplication: false,
            software: String::new(),
            preview: None,
            preview_fps: 10,
            preview_width: 640,
            audio_url: None,
            nv12: false,
        }
    }

    #[test]
    fn pause_seulement_scene_et_melangeur() {
        let mut s = settings();
        assert!(!crate::can_pause(&s));
        s.video = VideoSource::Scene;
        assert!(!crate::can_pause(&s));
        s.audio = AudioSource::Mixer(crate::MixerAudio(std::sync::Arc::new(|| {
            Box::new(|_: &mut Vec<f32>| {})
        })));
        assert!(crate::can_pause(&s));
    }

    #[test]
    fn replay_en_morceaux() {
        let s = settings();
        let sink = Sink::Segments {
            dir: PathBuf::from("/tmp/r"),
            keep: replay_segments(30),
        };
        let args = build_args(&s, &sink, TargetOs::Linux).join(" ");
        assert!(args.contains("-force_key_frames expr:gte(t,n_forced*2)"));
        assert!(
            args.contains("-f segment -segment_time 2 -segment_wrap 18 -segment_format mpegts")
        );
        assert!(args.ends_with("replay%03d.ts"));
        assert_eq!(replay_segments(15), 11);
    }

    #[test]
    fn images_nv12_du_moteur_sans_conversion() {
        let mut s = settings();
        s.video = VideoSource::Scene;
        s.encoder = Encoder::Amf;
        s.nv12 = true;
        let args = build_args(&s, &Sink::Pipe, TargetOs::Windows).join(" ");
        assert!(args.contains("-f rawvideo -pix_fmt nv12 -video_size 1280x720"));
        assert!(!args.contains("-vf"));
        assert!(args.contains("-colorspace bt709 -color_primaries bt709"));
        s.encoder = Encoder::Vaapi;
        let vaapi = build_args(&s, &Sink::Pipe, TargetOs::Linux).join(" ");
        assert!(vaapi.contains("-vf format=nv12,hwupload"));
        s.nv12 = false;
        s.encoder = Encoder::X264;
        let rgba = build_args(&s, &Sink::Pipe, TargetOs::Linux).join(" ");
        assert!(rgba.contains("-pix_fmt rgba"));
        assert!(rgba.contains("-vf scale=1280:720:flags=bicubic,format=yuv420p"));
    }

    #[test]
    fn la_sortie_en_tuyau_ne_contient_aucune_adresse_ni_cle() {
        let args = build_args(&settings(), &Sink::Pipe, TargetOs::Linux);
        assert_eq!(args.last().map(String::as_str), Some("pipe:1"));
        assert!(!args.iter().any(|a| a.starts_with("rtmp")));
    }

    #[test]
    fn debit_et_images_cles() {
        let args = build_args(&settings(), &Sink::Pipe, TargetOs::Linux).join(" ");
        assert!(args.contains("-b:v 4500k -maxrate 4500k -bufsize 4500k -g 60"));
        assert!(args.contains("-c:a aac -b:a 160k"));
    }

    #[test]
    fn capture_d_ecran_selon_le_systeme() {
        let mut s = settings();
        s.video = VideoSource::Screen;
        assert!(
            build_args(&s, &Sink::Pipe, TargetOs::Linux)
                .join(" ")
                .contains("-f x11grab")
        );
        assert!(
            build_args(&s, &Sink::Pipe, TargetOs::Windows)
                .join(" ")
                .contains("-f gdigrab")
        );
        s.desktop_duplication = true;
        let dda = build_args(&s, &Sink::Pipe, TargetOs::Windows).join(" ");
        assert!(dda.contains(
            "-f lavfi -i ddagrab=output_idx=0:framerate=30:draw_mouse=1,hwdownload,format=bgra"
        ));
        assert!(!dda.contains("gdigrab"));
    }

    #[test]
    fn micro_windows_par_son_nom() {
        let mut s = settings();
        s.audio = AudioSource::Microphone(Some("Microphone (2- Auna Mic CM900)".to_owned()));
        let args = build_args(&s, &Sink::Pipe, TargetOs::Windows);
        assert!(args.contains(&"audio=Microphone (2- Auna Mic CM900)".to_owned()));
    }

    #[test]
    fn nvenc_en_debit_constant() {
        let mut s = settings();
        s.encoder = Encoder::Nvenc;
        let args = build_args(&s, &Sink::Pipe, TargetOs::Windows).join(" ");
        assert!(args.contains("-c:v h264_nvenc -preset p5 -tune hq -rc cbr"));
    }

    #[test]
    fn enregistrement_en_mkv() {
        let args = build_args(
            &settings(),
            &Sink::File(PathBuf::from("/tmp/a.mkv")),
            TargetOs::Linux,
        );
        assert_eq!(&args[args.len() - 3..], ["-f", "matroska", "/tmp/a.mkv"]);
    }

    #[test]
    fn lecture_de_la_progression() {
        let mut p = FfProgress::default();
        for line in [
            "frame=120",
            "fps=59.9",
            "bitrate=4512.3kbits/s",
            "drop_frames=2",
            "speed=1.01x",
            "out_time_us=2000000",
        ] {
            assert_eq!(p.apply_line(line), Some(false));
        }
        assert_eq!(p.apply_line("progress=continue"), Some(false));
        assert_eq!(p.apply_line("progress=end"), Some(true));
        assert_eq!(p.apply_line("Connection refused"), None);
        assert_eq!((p.frame, p.drop_frames, p.out_time_ms), (120, 2, 2000));
        assert!((p.bitrate_kbps - 4512.3).abs() < 0.01);
        assert!((p.speed - 1.01).abs() < 0.001);
    }
}
