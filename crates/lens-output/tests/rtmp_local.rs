use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::thread;
use std::time::Duration;

use lens_output::{
    AudioSource, EncodeSettings, Encoder, OutputJob, VideoSource, locate_ffmpeg, parse_target,
};

#[test]
#[ignore = "nécessite FFmpeg installé : cargo test -p lens-output -- --ignored"]
fn diffusion_vers_un_serveur_rtmp_local() {
    let ffmpeg = locate_ffmpeg("").expect("FFmpeg introuvable");
    let received = std::env::temp_dir().join(format!("lens-recu-{}.flv", std::process::id()));
    let _ = std::fs::remove_file(&received);

    let mut server = Command::new(&ffmpeg.path)
        .args([
            "-hide_banner",
            "-loglevel",
            "error",
            "-listen",
            "1",
            "-f",
            "flv",
            "-i",
            "rtmp://127.0.0.1:19350/app/cle-de-test",
            "-c",
            "copy",
            "-f",
            "flv",
        ])
        .arg(&received)
        .stdin(Stdio::null())
        .spawn()
        .expect("serveur RTMP local");
    thread::sleep(Duration::from_millis(800));

    let settings = EncodeSettings {
        width: 640,
        height: 360,
        fps: 30,
        video_kbps: 800,
        audio_kbps: 128,
        encoder: Encoder::X264,
        video: VideoSource::Test,
        audio: AudioSource::Tone,
        display: String::new(),
    };
    let target = parse_target("rtmp://127.0.0.1:19350/app").unwrap();
    let job =
        OutputJob::start_stream(&ffmpeg.path, &settings, target, "cle-de-test".to_owned()).unwrap();
    thread::sleep(Duration::from_secs(5));
    let snap = job.snapshot();
    job.stop();
    let _ = server.wait();

    assert!(snap.error.is_none(), "erreur : {:?}", snap.error);
    assert!(snap.connected, "jamais connecté");
    assert!(
        snap.sent_bytes > 50_000,
        "trop peu envoyé : {}",
        snap.sent_bytes
    );
    let size = std::fs::metadata(PathBuf::from(&received))
        .map(|m| m.len())
        .unwrap_or(0);
    assert!(
        size > 50_000,
        "le serveur n'a presque rien reçu : {size} octets"
    );
}
