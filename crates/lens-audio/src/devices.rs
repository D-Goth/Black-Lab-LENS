use std::sync::Arc;
use std::sync::mpsc;
use std::thread;

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{FromSample, SampleFormat, SizedSample};

use crate::AudioError;
use crate::meter::{Loudness, SharedLevels, block_levels};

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
    stop: Option<mpsc::Sender<()>>,
    worker: Option<thread::JoinHandle<()>>,
    pub levels: Arc<SharedLevels>,
    pub loudness: Arc<Loudness>,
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

        let worker_levels = levels.clone();
        let worker_loudness = loudness.clone();
        let worker = thread::Builder::new()
            .name("lens-audio-capture".to_owned())
            .spawn(move || {
                let config = supported.config();
                let format = supported.sample_format();
                let stream = match format {
                    SampleFormat::F32 => {
                        build::<f32>(&device, &config, worker_levels, worker_loudness)
                    }
                    SampleFormat::I16 => {
                        build::<i16>(&device, &config, worker_levels, worker_loudness)
                    }
                    SampleFormat::U16 => {
                        build::<u16>(&device, &config, worker_levels, worker_loudness)
                    }
                    SampleFormat::I32 => {
                        build::<i32>(&device, &config, worker_levels, worker_loudness)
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

// [AUD-27]
fn build<T>(
    device: &cpal::Device,
    config: &cpal::StreamConfig,
    levels: Arc<SharedLevels>,
    loudness: Arc<Loudness>,
) -> Result<cpal::Stream, AudioError>
where
    T: SizedSample,
    f32: FromSample<T>,
{
    let mut buffer: Vec<f32> = Vec::with_capacity(4096);
    device
        .build_input_stream(
            config,
            move |data: &[T], _| {
                buffer.clear();
                buffer.extend(data.iter().map(|s| s.to_sample::<f32>()));
                let (peak, rms) = block_levels(&buffer);
                levels.record(peak, rms);
                loudness.feed(&buffer);
            },
            |_err| {},
            None,
        )
        .map_err(|e| AudioError::Device(e.to_string()))
}
