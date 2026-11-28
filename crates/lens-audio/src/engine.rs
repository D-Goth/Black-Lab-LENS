use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use crate::AudioError;
use crate::devices::OutputPlayback;
use crate::meter::{LevelReading, SharedLevels, block_levels};
use crate::mixer::{Bus, ChannelStrip, mix_block};
use crate::resample::{ENGINE_CHANNELS, ENGINE_RATE};
use crate::ring::SampleRing;

pub const BLOCK_FRAMES: usize = (ENGINE_RATE / 100) as usize;
pub const BLOCK_SAMPLES: usize = BLOCK_FRAMES * ENGINE_CHANNELS;
const TICK: Duration = Duration::from_millis(10);
pub const PREFILL_SAMPLES: usize = BLOCK_SAMPLES * 3;
const MAX_BUFFERED_SAMPLES: usize = BLOCK_SAMPLES * 12;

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
    stop: Arc<AtomicBool>,
    worker: Option<thread::JoinHandle<()>>,
}

impl MixEngine {
    pub fn start() -> Result<Self, AudioError> {
        let routing = Arc::new(Mutex::new(Routing::default()));
        let bus_levels: Arc<[SharedLevels; 4]> = Arc::new(Default::default());
        let monitor_ring = Arc::new(SampleRing::new(ENGINE_RATE as usize));
        let stop = Arc::new(AtomicBool::new(false));
        let worker = {
            let routing = routing.clone();
            let bus_levels = bus_levels.clone();
            let monitor_ring = monitor_ring.clone();
            let stop = stop.clone();
            thread::Builder::new()
                .name("lens-audio-mix".to_owned())
                .spawn(move || run(&routing, &bus_levels, &monitor_ring, &stop))
                .map_err(|e| AudioError::Device(e.to_string()))?
        };
        Ok(Self {
            routing,
            bus_levels,
            monitor_ring,
            monitor: None,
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
    bus_levels: &[SharedLevels; 4],
    monitor_ring: &SampleRing,
    stop: &AtomicBool,
) {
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
