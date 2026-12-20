use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{Arc, Mutex, Weak};
use std::thread;
use std::time::{Duration, Instant};

use crate::AudioError;
use crate::analysis::Scope;
use crate::devices::OutputPlayback;
use crate::meter::{LevelReading, SharedLevels, block_levels};
use crate::mixer::{Bus, ChannelRole, ChannelStrip, mix_block, mix_where};
use crate::resample::{ENGINE_CHANNELS, ENGINE_RATE};
use crate::ring::SampleRing;

pub const BLOCK_FRAMES: usize = (ENGINE_RATE / 100) as usize;
pub const BLOCK_SAMPLES: usize = BLOCK_FRAMES * ENGINE_CHANNELS;
const TICK: Duration = Duration::from_millis(10);
pub const PREFILL_SAMPLES: usize = BLOCK_SAMPLES * 3;
const MAX_BUFFERED_SAMPLES: usize = BLOCK_SAMPLES * 12;

pub const TAP_CHANNELS: usize = 8;
const TAP_CAPACITY: usize = BLOCK_FRAMES * 100 * TAP_CHANNELS;

// [AUD-53]
#[derive(Default)]
pub struct AudioTap {
    queue: Mutex<VecDeque<f32>>,
}

impl AudioTap {
    fn push(&self, frames: &[f32]) {
        if let Ok(mut q) = self.queue.lock() {
            q.extend(frames.iter().copied());
            if q.len() > TAP_CAPACITY {
                let excess = q.len() - TAP_CAPACITY;
                let excess = (excess.div_ceil(TAP_CHANNELS) * TAP_CHANNELS).min(q.len());
                q.drain(..excess);
            }
        }
    }

    pub fn drain_into(&self, out: &mut Vec<f32>) {
        if let Ok(mut q) = self.queue.lock() {
            let n = q.len() - q.len() % TAP_CHANNELS;
            out.extend(q.drain(..n));
        }
    }
}

pub fn interleave_tap(stream: &[f32], record: &[f32], mics: &[f32], out: &mut Vec<f32>) {
    out.clear();
    let at = |v: &[f32], i: usize| v.get(i).copied().unwrap_or(0.0);
    for f in 0..BLOCK_FRAMES {
        let (l, r) = (f * 2, f * 2 + 1);
        out.extend_from_slice(&[
            at(stream, l),
            at(stream, r),
            at(record, l),
            at(record, r),
            at(mics, l),
            at(mics, r),
            at(record, l) - at(mics, l),
            at(record, r) - at(mics, r),
        ]);
    }
}

type Taps = Arc<Mutex<Vec<Weak<AudioTap>>>>;

// [AUD-38]
#[derive(Clone)]
pub struct EngineInput {
    pub id: String,
    pub ring: Arc<SampleRing>,
}

#[derive(Default)]
struct Routing {
    inputs: Vec<EngineInput>,
    strips: Vec<ChannelStrip>,
}

// [AUD-39]
pub struct MixEngine {
    routing: Arc<Mutex<Routing>>,
    bus_levels: Arc<[SharedLevels; 4]>,
    monitor_ring: Arc<SampleRing>,
    monitor: Option<OutputPlayback>,
    taps: Taps,
    scope: Arc<Scope>,
    peaks: Arc<[AtomicU32; 4]>,
    stop: Arc<AtomicBool>,
    worker: Option<thread::JoinHandle<()>>,
}

impl MixEngine {
    pub fn start() -> Result<Self, AudioError> {
        let routing = Arc::new(Mutex::new(Routing::default()));
        let bus_levels: Arc<[SharedLevels; 4]> = Arc::new(Default::default());
        let monitor_ring = Arc::new(SampleRing::new(ENGINE_RATE as usize));
        let stop = Arc::new(AtomicBool::new(false));
        let taps: Taps = Arc::default();
        let scope: Arc<Scope> = Arc::default();
        let peaks: Arc<[AtomicU32; 4]> = Arc::default();
        let worker = {
            let peaks = peaks.clone();
            let taps = taps.clone();
            let scope = scope.clone();
            let routing = routing.clone();
            let bus_levels = bus_levels.clone();
            let monitor_ring = monitor_ring.clone();
            let stop = stop.clone();
            thread::Builder::new()
                .name("lens-audio-mix".to_owned())
                .spawn(move || {
                    run(
                        &routing,
                        (&bus_levels, &peaks),
                        &monitor_ring,
                        &taps,
                        &scope,
                        &stop,
                    )
                })
                .map_err(|e| AudioError::Device(e.to_string()))?
        };
        Ok(Self {
            routing,
            bus_levels,
            monitor_ring,
            monitor: None,
            taps,
            scope,
            peaks,
            stop,
            worker: Some(worker),
        })
    }

    // [AUD-40]
    pub fn set_routing(&self, inputs: Vec<EngineInput>, strips: Vec<ChannelStrip>) {
        if let Ok(mut r) = self.routing.lock() {
            r.inputs = inputs;
            r.strips = strips;
        }
    }

    // [AUD-41]
    pub fn set_monitor(&mut self, device: Option<Option<&str>>) -> Result<(), AudioError> {
        self.monitor = None;
        let Some(name) = device else {
            return Ok(());
        };
        self.monitor_ring.trim_to(0);
        self.monitor = Some(OutputPlayback::start(name, self.monitor_ring.clone())?);
        Ok(())
    }

    // [AUD-54]
    pub fn tap(&self) -> Arc<AudioTap> {
        let tap = Arc::new(AudioTap::default());
        if let Ok(mut list) = self.taps.lock() {
            list.retain(|t| t.strong_count() > 0);
            list.push(Arc::downgrade(&tap));
        }
        tap
    }

    // [AUD-62]
    pub fn bus_peak(&self, bus: Bus) -> f32 {
        f32::from_bits(self.peaks[bus.index()].load(Ordering::Relaxed))
    }

    pub fn scope(&self) -> Arc<Scope> {
        self.scope.clone()
    }

    pub fn monitor_device(&self) -> Option<&str> {
        self.monitor.as_ref().map(|m| m.device.name.as_str())
    }

    pub fn bus_levels(&self) -> [LevelReading; 4] {
        let l = &self.bus_levels;
        [l[0].take(), l[1].take(), l[2].take(), l[3].take()]
    }
}

impl Drop for MixEngine {
    fn drop(&mut self) {
        self.monitor = None;
        self.stop.store(true, Ordering::Relaxed);
        if let Some(worker) = self.worker.take() {
            let _ = worker.join();
        }
    }
}

// [AUD-42]
fn run(
    routing: &Mutex<Routing>,
    (bus_levels, peaks): (&[SharedLevels; 4], &[AtomicU32; 4]),
    monitor_ring: &SampleRing,
    taps: &Mutex<Vec<Weak<AudioTap>>>,
    scope: &Scope,
    stop: &AtomicBool,
) {
    let mut mics: Vec<f32> = Vec::new();
    let mut tap_block: Vec<f32> = Vec::with_capacity(BLOCK_FRAMES * TAP_CHANNELS);
    let mut buffers: Vec<Vec<f32>> = Vec::new();
    let mut strips: Vec<ChannelStrip> = Vec::new();
    let mut outputs: [Vec<f32>; 4] = Default::default();
    let mut deadline = Instant::now();
    while !stop.load(Ordering::Relaxed) {
        deadline += TICK;
        let now = Instant::now();
        if deadline > now {
            thread::sleep(deadline - now);
        } else if now - deadline > TICK * 10 {
            deadline = now;
        }

        strips.clear();
        let used = {
            let Ok(r) = routing.lock() else {
                continue;
            };
            if buffers.len() < r.inputs.len() {
                buffers.resize_with(r.inputs.len(), || vec![0.0; BLOCK_SAMPLES]);
            }
            let mut used = 0;
            for input in &r.inputs {
                let Some(strip) = r.strips.iter().find(|s| s.id == input.id) else {
                    continue;
                };
                if input.ring.len() > MAX_BUFFERED_SAMPLES {
                    input.ring.trim_to(PREFILL_SAMPLES + BLOCK_SAMPLES);
                }
                input
                    .ring
                    .pull_buffered(&mut buffers[used], PREFILL_SAMPLES);
                strips.push(strip.clone());
                used += 1;
            }
            used
        };

        let views: Vec<&[f32]> = buffers[..used].iter().map(Vec::as_slice).collect();
        mix_block(&strips, &views, &mut outputs);
        for (bus, out) in Bus::ALL.iter().zip(outputs.iter()) {
            let (peak, rms) = block_levels(out);
            bus_levels[bus.index()].record(peak, rms);
            peaks[bus.index()].store(peak.to_bits(), Ordering::Relaxed);
        }
        scope.push(&outputs);
        let live: Vec<Arc<AudioTap>> = taps
            .lock()
            .map(|l| l.iter().filter_map(Weak::upgrade).collect())
            .unwrap_or_default();
        if !live.is_empty() {
            mix_where(
                &strips,
                &views,
                Bus::B2,
                |r| r == ChannelRole::Microphone,
                &mut mics,
            );
            interleave_tap(
                &outputs[Bus::B1.index()],
                &outputs[Bus::B2.index()],
                &mics,
                &mut tap_block,
            );
            for tap in &live {
                tap.push(&tap_block);
            }
        }
        let a1 = &outputs[Bus::A1.index()];
        if a1.is_empty() {
            monitor_ring.push(&[0.0; BLOCK_SAMPLES]);
        } else {
            monitor_ring.push(a1);
        }
        if monitor_ring.len() > MAX_BUFFERED_SAMPLES {
            monitor_ring.trim_to(PREFILL_SAMPLES + BLOCK_SAMPLES);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pistes_du_robinet() {
        let stream = vec![0.1f32; BLOCK_SAMPLES];
        let record = vec![0.5f32; BLOCK_SAMPLES];
        let mics = vec![0.2f32; BLOCK_SAMPLES];
        let mut out = Vec::new();
        interleave_tap(&stream, &record, &mics, &mut out);
        assert_eq!(out.len(), BLOCK_FRAMES * TAP_CHANNELS);
        assert_eq!(&out[..8], &[0.1, 0.1, 0.5, 0.5, 0.2, 0.2, 0.3, 0.3]);
        let tap = AudioTap::default();
        tap.push(&out);
        let mut drained = Vec::new();
        tap.drain_into(&mut drained);
        assert_eq!(drained.len(), out.len());
    }
    use crate::mixer::ChannelRole;

    #[test]
    fn le_micro_ne_sort_jamais_dans_le_casque() {
        let engine = MixEngine::start().unwrap();
        let mic = Arc::new(SampleRing::new(48_000));
        let line = Arc::new(SampleRing::new(48_000));
        let mut mic_strip = ChannelStrip::new("micro", ChannelRole::Microphone);
        let _ = mic_strip.set_route(Bus::A1, true);
        let mut line_strip = ChannelStrip::new("platine", ChannelRole::Line);
        line_strip.set_route(Bus::A1, false).unwrap();
        engine.set_routing(
            vec![
                EngineInput {
                    id: "micro".into(),
                    ring: mic.clone(),
                },
                EngineInput {
                    id: "platine".into(),
                    ring: line.clone(),
                },
            ],
            vec![mic_strip, line_strip],
        );
        for _ in 0..20 {
            mic.push(&[0.5; BLOCK_SAMPLES]);
            thread::sleep(TICK);
        }
        let levels = engine.bus_levels();
        assert!(levels[Bus::A1.index()].peak_db < -90.0);
        assert!(levels[Bus::B1.index()].peak_db > -10.0);
    }
}
