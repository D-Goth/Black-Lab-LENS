use std::sync::Arc;
use std::sync::mpsc;
use std::thread;

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{FromSample, SampleFormat, SizedSample};

use crate::AudioError;
use crate::meter::{Loudness, SharedLevels, block_levels};
use crate::resample::{ENGINE_RATE, Resampler};
use crate::ring::SampleRing;

pub const INPUT_RING_SAMPLES: usize = ENGINE_RATE as usize;

// [AUD-22]
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeviceInfo {
    pub name: String,
    pub channels: u16,
    pub sample_rate: u32,
    pub is_default: bool,
}

// [AUD-23]
pub fn list_inputs() -> Vec<DeviceInfo> {
    let host = cpal::default_host();
    let default = host.default_input_device().and_then(|d| d.name().ok());
    let Ok(devices) = host.input_devices() else {
        return Vec::new();
    };
    devices
        .filter_map(|d| {
            let name = d.name().ok()?;
            let config = d.default_input_config().ok()?;
            Some(DeviceInfo {
                is_default: default.as_deref() == Some(name.as_str()),
                channels: config.channels(),
                sample_rate: config.sample_rate().0,
                name,
            })
        })
        .collect()
}

// [AUD-24]
pub fn list_outputs() -> Vec<DeviceInfo> {
    let host = cpal::default_host();
    let default = host.default_output_device().and_then(|d| d.name().ok());
    let Ok(devices) = host.output_devices() else {
        return Vec::new();
    };
    devices
        .filter_map(|d| {
            let name = d.name().ok()?;
            let config = d.default_output_config().ok()?;
            Some(DeviceInfo {
                is_default: default.as_deref() == Some(name.as_str()),
                channels: config.channels(),
                sample_rate: config.sample_rate().0,
                name,
            })
        })
        .collect()
}

// [AUD-25]
pub struct InputCapture {
    pub(crate) stop: Option<mpsc::Sender<()>>,
    pub(crate) worker: Option<thread::JoinHandle<()>>,
    pub levels: Arc<SharedLevels>,
    pub loudness: Arc<Loudness>,
    pub ring: Arc<SampleRing>,
    pub device: DeviceInfo,
}

impl InputCapture {
    // [AUD-26]
    pub fn start(name: Option<&str>) -> Result<Self, AudioError> {
        let host = cpal::default_host();
        let device = match name {
            None => host
                .default_input_device()
                .ok_or_else(|| AudioError::NotFound("entrée par défaut".to_owned()))?,
            Some(wanted) => host
                .input_devices()
                .map_err(|e| AudioError::Device(e.to_string()))?
                .find(|d| d.name().ok().as_deref() == Some(wanted))
                .ok_or_else(|| AudioError::NotFound(wanted.to_owned()))?,
        };
        let supported = device
            .default_input_config()
            .map_err(|e| AudioError::Device(e.to_string()))?;
        let info = DeviceInfo {
            name: device
                .name()
                .map_err(|e| AudioError::Device(e.to_string()))?,
            channels: supported.channels(),
            sample_rate: supported.sample_rate().0,
            is_default: name.is_none(),
        };

        let levels = Arc::new(SharedLevels::default());
        let loudness = Arc::new(Loudness::new(u32::from(info.channels), info.sample_rate));
        let (stop_tx, stop_rx) = mpsc::channel::<()>();
        let (ready_tx, ready_rx) = mpsc::channel::<Result<(), AudioError>>();

        let ring = Arc::new(SampleRing::new(INPUT_RING_SAMPLES));
        let worker_levels = levels.clone();
        let worker_loudness = loudness.clone();
        let feed = Feed {
            ring: ring.clone(),
            resampler: Resampler::to_engine(usize::from(info.channels), info.sample_rate),
        };
        let worker = thread::Builder::new()
            .name("lens-audio-capture".to_owned())
            .spawn(move || {
                let config = supported.config();
                let format = supported.sample_format();
                let stream = match format {
                    SampleFormat::F32 => {
                        build::<f32>(&device, &config, worker_levels, worker_loudness, feed)
                    }
                    SampleFormat::I16 => {
                        build::<i16>(&device, &config, worker_levels, worker_loudness, feed)
                    }
                    SampleFormat::U16 => {
                        build::<u16>(&device, &config, worker_levels, worker_loudness, feed)
                    }
                    SampleFormat::I32 => {
                        build::<i32>(&device, &config, worker_levels, worker_loudness, feed)
                    }
                    other => Err(AudioError::Device(format!(
                        "format {other} non pris en charge"
                    ))),
                };
                let stream = match stream.and_then(|s| {
                    s.play().map_err(|e| AudioError::Device(e.to_string()))?;
                    Ok(s)
                }) {
                    Ok(s) => {
                        let _ = ready_tx.send(Ok(()));
                        s
                    }
                    Err(err) => {
                        let _ = ready_tx.send(Err(err));
                        return;
                    }
                };
                let _ = stop_rx.recv();
                drop(stream);
            })
            .map_err(|e| AudioError::Device(e.to_string()))?;

        match ready_rx.recv() {
            Ok(Ok(())) => Ok(Self {
                stop: Some(stop_tx),
                worker: Some(worker),
                levels,
                loudness,
                ring,
                device: info,
            }),
            Ok(Err(err)) => {
                let _ = worker.join();
                Err(err)
            }
            Err(_) => Err(AudioError::Device(
                "le flux audio n'a pas démarré".to_owned(),
            )),
        }
    }
}

impl Drop for InputCapture {
    fn drop(&mut self) {
        self.stop.take();
        if let Some(worker) = self.worker.take() {
            let _ = worker.join();
        }
    }
}

struct Feed {
    ring: Arc<SampleRing>,
    resampler: Resampler,
}

// [AUD-27]
fn build<T>(
    device: &cpal::Device,
    config: &cpal::StreamConfig,
    levels: Arc<SharedLevels>,
    loudness: Arc<Loudness>,
    mut feed: Feed,
) -> Result<cpal::Stream, AudioError>
where
    T: SizedSample,
    f32: FromSample<T>,
{
    let mut buffer: Vec<f32> = Vec::with_capacity(4096);
    let mut converted: Vec<f32> = Vec::with_capacity(8192);
    device
        .build_input_stream(
            config,
            move |data: &[T], _| {
                buffer.clear();
                buffer.extend(data.iter().map(|s| s.to_sample::<f32>()));
                let (peak, rms) = block_levels(&buffer);
                levels.record(peak, rms);
                loudness.feed(&buffer);
                converted.clear();
                feed.resampler.process(&buffer, &mut converted);
                feed.ring.push(&converted);
            },
            |_err| {},
            None,
        )
        .map_err(|e| AudioError::Device(e.to_string()))
}

// [AUD-36]
pub struct OutputPlayback {
    stop: Option<mpsc::Sender<()>>,
    worker: Option<thread::JoinHandle<()>>,
    pub device: DeviceInfo,
}

impl OutputPlayback {
    pub fn start(name: Option<&str>, source: Arc<SampleRing>) -> Result<Self, AudioError> {
        let host = cpal::default_host();
        let device = match name {
            None => host
                .default_output_device()
                .ok_or_else(|| AudioError::NotFound("sortie par défaut".to_owned()))?,
            Some(wanted) => host
                .output_devices()
                .map_err(|e| AudioError::Device(e.to_string()))?
                .find(|d| d.name().ok().as_deref() == Some(wanted))
                .ok_or_else(|| AudioError::NotFound(wanted.to_owned()))?,
        };
        let supported = device
            .default_output_config()
            .map_err(|e| AudioError::Device(e.to_string()))?;
        let info = DeviceInfo {
            name: device
                .name()
                .map_err(|e| AudioError::Device(e.to_string()))?,
            channels: supported.channels(),
            sample_rate: supported.sample_rate().0,
            is_default: name.is_none(),
        };
        let resampler = Resampler::from_engine(usize::from(info.channels), info.sample_rate);
        let (stop_tx, stop_rx) = mpsc::channel::<()>();
        let (ready_tx, ready_rx) = mpsc::channel::<Result<(), AudioError>>();
        let worker = thread::Builder::new()
            .name("lens-audio-monitor".to_owned())
            .spawn(move || {
                let config = supported.config();
                let pump = Pump {
                    source,
                    resampler,
                    scratch: vec![0.0; crate::engine::BLOCK_SAMPLES],
                    carry: Vec::with_capacity(16_384),
                };
                let stream = match supported.sample_format() {
                    SampleFormat::F32 => play::<f32>(&device, &config, pump),
                    SampleFormat::I16 => play::<i16>(&device, &config, pump),
                    SampleFormat::U16 => play::<u16>(&device, &config, pump),
                    SampleFormat::I32 => play::<i32>(&device, &config, pump),
                    other => Err(AudioError::Device(format!(
                        "format {other} non pris en charge"
                    ))),
                };
                let stream = match stream.and_then(|s| {
                    s.play().map_err(|e| AudioError::Device(e.to_string()))?;
                    Ok(s)
                }) {
                    Ok(s) => {
                        let _ = ready_tx.send(Ok(()));
                        s
                    }
                    Err(err) => {
                        let _ = ready_tx.send(Err(err));
                        return;
                    }
                };
                let _ = stop_rx.recv();
                drop(stream);
            })
            .map_err(|e| AudioError::Device(e.to_string()))?;
        match ready_rx.recv() {
            Ok(Ok(())) => Ok(Self {
                stop: Some(stop_tx),
                worker: Some(worker),
                device: info,
            }),
            Ok(Err(err)) => {
                let _ = worker.join();
                Err(err)
            }
            Err(_) => Err(AudioError::Device(
                "la sortie audio n'a pas démarré".to_owned(),
            )),
        }
    }
}

impl Drop for OutputPlayback {
    fn drop(&mut self) {
        self.stop.take();
        if let Some(worker) = self.worker.take() {
            let _ = worker.join();
        }
    }
}

struct Pump {
    source: Arc<SampleRing>,
    resampler: Resampler,
    scratch: Vec<f32>,
    carry: Vec<f32>,
}

impl Pump {
    // [AUD-37]
    fn fill(&mut self, needed: usize) -> &[f32] {
        while self.carry.len() < needed {
            self.source
                .pull_buffered(&mut self.scratch, crate::engine::PREFILL_SAMPLES);
            self.resampler.process(&self.scratch, &mut self.carry);
        }
        &self.carry[..needed]
    }

    fn consume(&mut self, used: usize) {
        self.carry.drain(..used);
    }
}

fn play<T>(
    device: &cpal::Device,
    config: &cpal::StreamConfig,
    mut pump: Pump,
) -> Result<cpal::Stream, AudioError>
where
    T: SizedSample + FromSample<f32>,
{
    device
        .build_output_stream(
            config,
            move |data: &mut [T], _| {
                let n = data.len();
                for (dst, src) in data.iter_mut().zip(pump.fill(n)) {
                    *dst = T::from_sample(src.clamp(-1.0, 1.0));
                }
                pump.consume(n);
            },
            |_err| {},
            None,
        )
        .map_err(|e| AudioError::Device(e.to_string()))
}
