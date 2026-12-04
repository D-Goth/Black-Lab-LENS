#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::thread;
use std::time::Duration;

use lens_output::{
    AudioSource, EncodeSettings, Encoder, OutputJob, StreamTarget, VideoSource, locate_ffmpeg,
    parse_target,
};

fn settings() -> EncodeSettings {
    EncodeSettings {
        width: 640,
        height: 360,
        fps: 30,
        video_kbps: 800,
        audio_kbps: 128,
        encoder: Encoder::X264,
        video: VideoSource::Test,
        audio: AudioSource::Tone,
        display: String::new(),
        desktop_duplication: false,
        software: "Black-Lab LENS test".to_owned(),
        preview: None,
        preview_fps: 10,
        preview_width: 640,
        audio_url: None,
        nv12: false,
    }
}

fn server(ffmpeg: &Path, port: u16, out: &Path) -> Child {
    let _ = std::fs::remove_file(out);
    Command::new(ffmpeg)
        .args([
            "-hide_banner",
            "-loglevel",
            "error",
            "-listen",
            "1",
            "-f",
            "flv",
            "-i",
        ])
        .arg(format!("rtmp://127.0.0.1:{port}/app/cle"))
        .args(["-c", "copy", "-f", "flv"])
        .arg(out)
        .stdin(Stdio::null())
        .spawn()
        .expect("serveur RTMP local")
}

fn received(path: &Path) -> u64 {
    std::fs::metadata(path).map(|m| m.len()).unwrap_or(0)
}

fn target(label: &str, port: u16) -> StreamTarget {
    StreamTarget {
        label: label.to_owned(),
        target: parse_target(&format!("rtmp://127.0.0.1:{port}/app")).unwrap(),
        key: "cle".to_owned(),
    }
}

fn tmp(name: &str) -> PathBuf {
    std::env::temp_dir().join(format!("lens-{name}-{}.flv", std::process::id()))
}

#[test]
#[ignore = "nécessite FFmpeg installé : cargo test -p lens-output -- --ignored"]
fn multi_diffusion_vers_deux_serveurs() {
    let ffmpeg = locate_ffmpeg("").expect("FFmpeg introuvable").path;
    let (a, b) = (tmp("a"), tmp("b"));
    let mut sa = server(&ffmpeg, 19350, &a);
    let mut sb = server(&ffmpeg, 19352, &b);
    thread::sleep(Duration::from_millis(800));

    let job = OutputJob::start_stream(
        &ffmpeg,
        &settings(),
        vec![target("A", 19350), target("B", 19352)],
    )
    .unwrap();
    thread::sleep(Duration::from_secs(5));
    let snap = job.snapshot();
    job.stop();
    let _ = (sa.wait(), sb.wait());

    assert!(snap.error.is_none(), "erreur : {:?}", snap.error);
    for t in &snap.targets {
        assert!(t.connected, "{} jamais connecté : {:?}", t.label, t.error);
        assert!(t.sent_bytes > 50_000, "{} : trop peu envoyé", t.label);
    }
    assert!(
        received(&a) > 50_000 && received(&b) > 50_000,
        "{} / {}",
        received(&a),
        received(&b)
    );
}

#[test]
#[ignore = "nécessite FFmpeg installé : cargo test -p lens-output -- --ignored"]
fn reconnexion_apres_coupure_du_serveur() {
    let ffmpeg = locate_ffmpeg("").expect("FFmpeg introuvable").path;
    let (first, second) = (tmp("avant"), tmp("apres"));
    let mut s1 = server(&ffmpeg, 19354, &first);
    thread::sleep(Duration::from_millis(800));

    let job = OutputJob::start_stream(&ffmpeg, &settings(), vec![target("C", 19354)]).unwrap();
    thread::sleep(Duration::from_secs(3));
    let _ = s1.kill();
    let _ = s1.wait();
    thread::sleep(Duration::from_secs(1));
    let mut s2 = server(&ffmpeg, 19354, &second);
    thread::sleep(Duration::from_secs(9));
    let snap = job.snapshot();
    job.stop();
    let _ = s2.wait();

    let t = &snap.targets[0];
    assert!(t.reconnects >= 1, "aucune reconnexion");
    assert!(t.connected, "pas reconnecté : {:?}", t.error);
    assert!(
        received(&second) > 20_000,
        "rien reçu après reconnexion : {}",
        received(&second)
    );
}
