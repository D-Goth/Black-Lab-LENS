use std::sync::Mutex;
use std::sync::atomic::{AtomicU32, Ordering};

use ebur128::{EbuR128, Mode};

use crate::dsp::gain_to_db;

// [AUD-06]
pub fn block_levels(samples: &[f32]) -> (f32, f32) {
    if samples.is_empty() {
        return (0.0, 0.0);
    }
    let mut peak = 0f32;
    let mut sum = 0f64;
    for &s in samples {
        let s = if s.is_finite() { s } else { 0.0 };
        peak = peak.max(s.abs());
        sum += f64::from(s) * f64::from(s);
    }
    let rms = (sum / samples.len() as f64).sqrt() as f32;
    (peak, rms)
}

// [AUD-07]
#[derive(Debug, Default)]
pub struct SharedLevels {
    peak: AtomicU32,
    rms: AtomicU32,
}

// [AUD-08]
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LevelReading {
    pub peak_db: f32,
    pub rms_db: f32,
}

impl SharedLevels {
    // [AUD-09]
    pub fn record(&self, peak: f32, rms: f32) {
        self.peak
            .fetch_max(peak.max(0.0).to_bits(), Ordering::Relaxed);
        self.rms
            .fetch_max(rms.max(0.0).to_bits(), Ordering::Relaxed);
    }

    // [AUD-10]
    pub fn take(&self) -> LevelReading {
        let peak = f32::from_bits(self.peak.swap(0, Ordering::Relaxed));
        let rms = f32::from_bits(self.rms.swap(0, Ordering::Relaxed));
        LevelReading {
            peak_db: gain_to_db(peak),
            rms_db: gain_to_db(rms),
        }
    }
}

// [AUD-11]
pub struct Loudness {
    inner: Mutex<Option<EbuR128>>,
}

impl Loudness {
    pub fn new(channels: u32, sample_rate: u32) -> Self {
        Self {
            inner: Mutex::new(EbuR128::new(channels, sample_rate, Mode::M | Mode::S).ok()),
        }
    }

    // [AUD-12]
    pub fn feed(&self, interleaved: &[f32]) {
        if let Ok(mut guard) = self.inner.try_lock()
            && let Some(meter) = guard.as_mut()
        {
            let _ = meter.add_frames_f32(interleaved);
        }
    }

    // [AUD-13]
    pub fn momentary(&self) -> Option<f64> {
        let guard = self.inner.lock().ok()?;
        let value = guard.as_ref()?.loudness_momentary().ok()?;
        value.is_finite().then_some(value)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn silence() {
        assert_eq!(block_levels(&[0.0; 64]), (0.0, 0.0));
    }

    #[test]
    fn signal_carre() {
        let (peak, rms) = block_levels(&[0.5, -0.5, 0.5, -0.5]);
        assert!((peak - 0.5).abs() < 1e-6);
        assert!((rms - 0.5).abs() < 1e-6);
    }

    #[test]
    fn un_echantillon_corrompu_est_ignore() {
        let (peak, _) = block_levels(&[f32::NAN, 0.25, f32::INFINITY]);
        assert!((peak - 0.25).abs() < 1e-6);
    }

    #[test]
    fn la_lecture_garde_le_maximum_puis_remet_a_zero() {
        let levels = SharedLevels::default();
        levels.record(0.1, 0.05);
        levels.record(0.5, 0.2);
        levels.record(0.3, 0.1);
        let r = levels.take();
        assert!((r.peak_db - gain_to_db(0.5)).abs() < 1e-4);
        assert_eq!(levels.take().peak_db, -100.0);
    }

    #[test]
    fn loudness_d_un_sinus() {
        let rate = 48_000u32;
        let loud = Loudness::new(1, rate);
        let tone: Vec<f32> = (0..rate)
            .map(|i| 0.5 * (2.0 * std::f32::consts::PI * 1000.0 * i as f32 / rate as f32).sin())
            .collect();
        loud.feed(&tone);
        let lufs = loud.momentary().unwrap();
        assert!((-12.0..-6.0).contains(&lufs), "LUFS inattendu : {lufs}");
    }
}
