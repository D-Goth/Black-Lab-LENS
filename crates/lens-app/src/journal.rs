use std::collections::HashMap;
use std::fs::{self, File};
use std::io::{BufWriter, Write};
use std::path::{Path, PathBuf};
use std::time::Instant;

use lens_output::{EncodeSettings, JobSnapshot};

use crate::sysmon::SystemLoad;

const KEEP: usize = 10;

// [APP-123]
pub struct StreamJournal {
    out: BufWriter<File>,
    started: Instant,
    last_sent: HashMap<String, u64>,
}

impl StreamJournal {
    pub fn create(dir: &Path, stamp: &str, s: &EncodeSettings) -> Option<Self> {
        fs::create_dir_all(dir).ok()?;
        prune(dir);
        let name: String = stamp
            .chars()
            .map(|c| {
                if c.is_ascii_alphanumeric() || c == '-' {
                    c
                } else {
                    '_'
                }
            })
            .collect();
        let path = dir.join(format!("diffusion_{name}.csv"));
        let mut out = BufWriter::new(File::create(&path).ok()?);
        writeln!(
            out,
            "# {} · {}x{} {} i/s · vidéo {} kb/s · audio {} kb/s · encodeur {} · source {:?} · audio {:?} · capture GPU {}",
            s.software,
            s.width,
            s.height,
            s.fps,
            s.video_kbps,
            s.audio_kbps,
            s.encoder.label(),
            s.video,
            s.audio,
            s.desktop_duplication
        )
        .ok()?;
        writeln!(
            out,
            "temps_s;ffmpeg_ips;ffmpeg_vitesse;images_perdues;destination;connecte;envoi_kbps;ts_video_s;ts_audio_s;paquets_ignores;reconnexions;cpu_lens_pct;gpu_pct;vram_lens_mo;vram_carte_mo;ram_lens_mo;rendu_ms;images_repetees"
        )
        .ok()?;
        out.flush().ok()?;
        Some(Self {
            out,
            started: Instant::now(),
            last_sent: HashMap::new(),
        })
    }

    // [APP-124]
    pub fn write(&mut self, snap: &JobSnapshot, load: Option<&SystemLoad>) {
        let elapsed = self.started.elapsed().as_secs_f64();
        let system = system_columns(load);
        for t in &snap.targets {
            let previous = self
                .last_sent
                .insert(t.label.clone(), t.sent_bytes)
                .unwrap_or(0);
            let kbps = t.sent_bytes.saturating_sub(previous) as f64 * 8.0 / 1000.0;
            let _ = writeln!(
                self.out,
                "{elapsed:.1};{:.1};{:.3};{};{};{};{kbps:.0};{:.3};{:.3};{};{};{system}",
                snap.fps,
                snap.speed,
                snap.drop_frames,
                t.label,
                u8::from(t.connected),
                t.video_ts_ms as f64 / 1000.0,
                t.audio_ts_ms as f64 / 1000.0,
                t.skipped_tags,
                t.reconnects
            );
        }
        let _ = self.out.flush();
    }
}

// [APP-223]
pub fn system_columns(load: Option<&SystemLoad>) -> String {
    let Some(l) = load else {
        return ";;;;;;".to_owned();
    };
    let opt = |v: Option<u64>| v.map(|v| v.to_string()).unwrap_or_default();
    format!(
        "{:.1};{};{};{};{};{};{}",
        l.cpu_pct,
        l.gpu.busy_pct.map(|v| v.to_string()).unwrap_or_default(),
        opt(l.gpu.vram_lens_mb),
        opt(l.gpu.vram_used_mb),
        l.ram_mb,
        l.render_ms.map(|v| format!("{v:.2}")).unwrap_or_default(),
        l.repeated
    )
}

fn prune(dir: &Path) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    let mut files: Vec<PathBuf> = entries
        .filter_map(Result::ok)
        .map(|e| e.path())
        .filter(|p| {
            p.file_name()
                .and_then(|n| n.to_str())
                .is_some_and(|n| n.starts_with("diffusion_") && n.ends_with(".csv"))
        })
        .collect();
    files.sort();
    while files.len() >= KEEP {
        let oldest = files.remove(0);
        let _ = fs::remove_file(oldest);
    }
}
