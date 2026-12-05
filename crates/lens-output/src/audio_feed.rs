use std::fmt;
use std::io::{ErrorKind, Write};
use std::net::TcpListener;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use crate::OutputError;
use crate::pause::PauseClock;

pub const MIXER_CHANNELS: usize = 8;
pub const MIXER_RATE: u64 = 48_000;
const POLL: Duration = Duration::from_millis(5);
const LAG_FRAMES: u64 = 960;
const LEAD_FRAMES: u64 = 9_600;

pub type AudioPull = Box<dyn FnMut(&mut Vec<f32>) + Send>;

// [OUT-60]
#[derive(Clone)]
pub struct MixerAudio(pub Arc<dyn Fn() -> AudioPull + Send + Sync>);

impl fmt::Debug for MixerAudio {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("MixerAudio")
    }
}

impl PartialEq for MixerAudio {
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
    }
}

impl Eq for MixerAudio {}

// [OUT-61]
pub fn select_channels(frames: &[f32], channels: &[usize], out: &mut Vec<u8>) {
    for frame in frames.as_chunks::<MIXER_CHANNELS>().0 {
        for &c in channels {
            out.extend_from_slice(&frame.get(c).copied().unwrap_or(0.0).to_le_bytes());
        }
    }
}

// [OUT-62]
pub fn pacing(sent: u64, due: u64, incoming: u64) -> (bool, u64) {
    if sent > due + LEAD_FRAMES {
        return (false, 0);
    }
    let after = sent + incoming;
    let pad = (due.saturating_sub(LAG_FRAMES / 2)).saturating_sub(after);
    let pad = if due > after + LAG_FRAMES { pad } else { 0 };
    (true, pad)
}

// [OUT-63]
pub struct AudioFeed {
    url: String,
    stop: Arc<AtomicBool>,
    worker: Option<JoinHandle<()>>,
}

impl AudioFeed {
    pub fn start(
        mut pull: AudioPull,
        channels: Vec<usize>,
        pause: Arc<PauseClock>,
    ) -> Result<Self, OutputError> {
        let listener =
            TcpListener::bind("127.0.0.1:0").map_err(|e| OutputError::Network(e.to_string()))?;
        listener
            .set_nonblocking(true)
            .map_err(|e| OutputError::Network(e.to_string()))?;
        let port = listener
            .local_addr()
            .map_err(|e| OutputError::Network(e.to_string()))?
            .port();
        let stop = Arc::new(AtomicBool::new(false));
        let flag = stop.clone();
        let worker = thread::Builder::new()
            .name("lens-audio-feed".to_owned())
            .spawn(move || {
                let mut socket = loop {
                    if flag.load(Ordering::Relaxed) {
                        return;
                    }
                    match listener.accept() {
                        Ok((s, _)) => break s,
                        Err(e) if e.kind() == ErrorKind::WouldBlock => thread::sleep(POLL),
                        Err(_) => return,
                    }
                };
                if socket.set_nonblocking(false).is_err() {
                    return;
                }
                let _ = socket.set_nodelay(true);
                let _ = socket.set_write_timeout(Some(Duration::from_secs(1)));
                let mut samples = Vec::new();
                let mut bytes = Vec::new();
                pull(&mut samples);
                let started = Instant::now();
                let mut sent: u64 = 0;
                let width = channels.len().max(1);
                while !flag.load(Ordering::Relaxed) {
                    thread::sleep(POLL);
                    samples.clear();
                    bytes.clear();
                    pull(&mut samples);
                    // [OUT-78]
                    if pause.is_paused() {
                        continue;
                    }
                    let now = Instant::now();
                    let active = now
                        .saturating_duration_since(started)
                        .saturating_sub(pause.paused_for(now));
                    let incoming = (samples.len() / MIXER_CHANNELS) as u64;
                    let due = (active.as_secs_f64() * MIXER_RATE as f64) as u64;
                    let (keep, pad) = pacing(sent, due, incoming);
                    if keep {
                        select_channels(&samples, &channels, &mut bytes);
                        sent += incoming;
                    }
                    bytes.resize(bytes.len() + pad as usize * width * 4, 0);
                    sent += pad;
                    if !bytes.is_empty() && socket.write_all(&bytes).is_err() {
                        break;
                    }
                }
            })
            .map_err(|e| OutputError::Ffmpeg(e.to_string()))?;
        Ok(Self {
            url: format!("tcp://127.0.0.1:{port}"),
            stop,
            worker: Some(worker),
        })
    }

    pub fn url(&self) -> &str {
        &self.url
    }
}

impl Drop for AudioFeed {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        if let Some(w) = self.worker.take() {
            let _ = w.join();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn choix_des_canaux() {
        let frames: Vec<f32> = (0..16).map(|i| i as f32).collect();
        let mut out = Vec::new();
        select_channels(&frames, &[2, 3], &mut out);
        let values: Vec<f32> = out
            .as_chunks::<4>()
            .0
            .iter()
            .map(|b| f32::from_le_bytes(*b))
            .collect();
        assert_eq!(values, vec![2.0, 3.0, 10.0, 11.0]);
    }

    #[test]
    fn silence_si_le_melangeur_se_tait() {
        assert_eq!(pacing(0, 480, 480), (true, 0));
        let (keep, pad) = pacing(0, 4_800, 0);
        assert!(keep);
        assert_eq!(pad, 4_800 - LAG_FRAMES / 2);
        assert_eq!(pacing(48_000, 1_000, 480), (false, 0));
    }

    #[test]
    fn ffmpeg_recoit_le_son() {
        let mut feed = AudioFeed::start(
            Box::new(|out: &mut Vec<f32>| out.extend([0.5f32; MIXER_CHANNELS * 48])),
            vec![0, 1],
            Arc::default(),
        )
        .unwrap();
        let addr = feed.url().trim_start_matches("tcp://").to_owned();
        let mut client = std::net::TcpStream::connect(addr).unwrap();
        client
            .set_read_timeout(Some(Duration::from_secs(2)))
            .unwrap();
        let mut buf = [0u8; 8];
        std::io::Read::read_exact(&mut client, &mut buf).unwrap();
        assert_eq!(f32::from_le_bytes([buf[0], buf[1], buf[2], buf[3]]), 0.5);
        feed.stop.store(true, Ordering::Relaxed);
        drop(feed.worker.take().map(JoinHandle::join));
    }
}
