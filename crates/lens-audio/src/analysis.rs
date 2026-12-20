use std::collections::VecDeque;
use std::f32::consts::{FRAC_1_SQRT_2, PI};
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};

use crate::mixer::Bus;
use crate::resample::{ENGINE_CHANNELS, ENGINE_RATE};

pub const SCOPE_FRAMES: usize = 2048;
pub const SPECTRUM_BANDS: usize = 48;
pub const GONIO_POINTS: usize = 512;
const LOW_HZ: f32 = 20.0;
const HIGH_HZ: f32 = 20_000.0;
const FLOOR_DB: f32 = -90.0;
const OFF: usize = usize::MAX;

// [AUD-56]
pub struct Scope {
    bus: AtomicUsize,
    samples: Mutex<VecDeque<f32>>,
}

impl Default for Scope {
    fn default() -> Self {
        Self {
            bus: AtomicUsize::new(OFF),
            samples: Mutex::new(VecDeque::with_capacity(SCOPE_FRAMES * ENGINE_CHANNELS)),
        }
    }
}

impl Scope {
    pub fn watch(&self, bus: Option<Bus>) {
        let index = bus.map_or(OFF, Bus::index);
        if self.bus.swap(index, Ordering::Relaxed) != index
            && let Ok(mut s) = self.samples.lock()
        {
            s.clear();
        }
    }

    pub fn watched(&self) -> Option<Bus> {
        let index = self.bus.load(Ordering::Relaxed);
        Bus::ALL.into_iter().find(|b| b.index() == index)
    }

    // [AUD-57]
    pub fn push(&self, outputs: &[Vec<f32>; 4]) {
        let index = self.bus.load(Ordering::Relaxed);
        let Some(block) = outputs.get(index) else {
            return;
        };
        let Ok(mut s) = self.samples.lock() else {
            return;
        };
        if block.is_empty() {
            s.extend(std::iter::repeat_n(0.0, crate::engine::BLOCK_SAMPLES));
        } else {
            s.extend(block.iter().copied());
        }
        let max = SCOPE_FRAMES * ENGINE_CHANNELS;
        if s.len() > max {
            let extra = s.len() - max;
            s.drain(..extra);
        }
    }

    pub fn snapshot(&self) -> Vec<f32> {
        self.samples
            .lock()
            .map(|s| s.iter().copied().collect())
            .unwrap_or_default()
    }
}

// [AUD-58]
fn fft(re: &mut [f32], im: &mut [f32]) {
    let n = re.len();
    let mut j = 0;
    for i in 1..n {
        let mut bit = n >> 1;
        while j & bit != 0 {
            j ^= bit;
            bit >>= 1;
        }
        j |= bit;
        if i < j {
            re.swap(i, j);
            im.swap(i, j);
        }
    }
    let mut len = 2;
    while len <= n {
        let angle = -2.0 * PI / len as f32;
        let (wr, wi) = (angle.cos(), angle.sin());
        for start in (0..n).step_by(len) {
            let (mut cr, mut ci) = (1.0f32, 0.0f32);
            for k in 0..len / 2 {
                let (a, b) = (start + k, start + k + len / 2);
                let tr = re[b] * cr - im[b] * ci;
                let ti = re[b] * ci + im[b] * cr;
                re[b] = re[a] - tr;
                im[b] = im[a] - ti;
                re[a] += tr;
                im[a] += ti;
                let next = cr * wr - ci * wi;
                ci = cr * wi + ci * wr;
                cr = next;
            }
        }
        len <<= 1;
    }
}

// [AUD-59]
pub fn spectrum(interleaved: &[f32]) -> Vec<f32> {
    let frames = interleaved.len() / ENGINE_CHANNELS;
    let n = if frames >= 2 {
        1usize << (usize::BITS - 1 - frames.leading_zeros())
    } else {
        return vec![FLOOR_DB; SPECTRUM_BANDS];
    };
    let n = n.min(SCOPE_FRAMES);
    let start = frames - n;
    let mut re: Vec<f32> = (0..n)
        .map(|i| {
            let f = (start + i) * ENGINE_CHANNELS;
            let mono = (interleaved[f] + interleaved[f + 1]) * 0.5;
            let hann = 0.5 - 0.5 * (2.0 * PI * i as f32 / (n - 1) as f32).cos();
            mono * hann
        })
        .collect();
    let mut im = vec![0.0f32; n];
    fft(&mut re, &mut im);
    let bin_hz = ENGINE_RATE as f32 / n as f32;
    let norm = 4.0 / n as f32;
    let power: Vec<f32> = (0..n / 2)
        .map(|k| {
            let m = (re[k] * re[k] + im[k] * im[k]).sqrt() * norm;
            m * m
        })
        .collect();
    let ratio = (HIGH_HZ / LOW_HZ).ln();
    (0..SPECTRUM_BANDS)
        .map(|b| {
            let lo = LOW_HZ * (ratio * b as f32 / SPECTRUM_BANDS as f32).exp();
            let hi = LOW_HZ * (ratio * (b + 1) as f32 / SPECTRUM_BANDS as f32).exp();
            let k0 = ((lo / bin_hz).floor() as usize).min(power.len() - 1);
            let k1 = ((hi / bin_hz).ceil() as usize).clamp(k0 + 1, power.len());
            let peak = power[k0..k1].iter().copied().fold(0.0f32, f32::max);
            if peak > 0.0 {
                (10.0 * peak.log10()).max(FLOOR_DB)
            } else {
                FLOOR_DB
            }
        })
        .collect()
}

// [AUD-60]
pub fn goniometer(interleaved: &[f32]) -> Vec<[f32; 2]> {
    let frames = interleaved.len() / ENGINE_CHANNELS;
    let step = frames.div_ceil(GONIO_POINTS).max(1);
    (0..frames)
        .step_by(step)
        .map(|f| {
            let (l, r) = (interleaved[f * 2], interleaved[f * 2 + 1]);
            [
                ((l - r) * FRAC_1_SQRT_2).clamp(-1.0, 1.0),
                ((l + r) * FRAC_1_SQRT_2).clamp(-1.0, 1.0),
            ]
        })
        .collect()
}

// [AUD-61]
pub fn correlation(interleaved: &[f32]) -> f32 {
    let (mut lr, mut ll, mut rr) = (0.0f64, 0.0f64, 0.0f64);
    for f in interleaved.as_chunks::<ENGINE_CHANNELS>().0 {
        let (l, r) = (f64::from(f[0]), f64::from(f[1]));
        lr += l * r;
        ll += l * l;
        rr += r * r;
    }
    let denom = (ll * rr).sqrt();
    if denom < 1e-12 {
        0.0
    } else {
        (lr / denom).clamp(-1.0, 1.0) as f32
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tone(hz: f32, frames: usize, right: f32) -> Vec<f32> {
        (0..frames)
            .flat_map(|i| {
                let v = (2.0 * PI * hz * i as f32 / ENGINE_RATE as f32).sin() * 0.5;
                [v, v * right]
            })
            .collect()
    }

    #[test]
    fn spectre_d_un_la() {
        let bands = spectrum(&tone(440.0, SCOPE_FRAMES, 1.0));
        assert_eq!(bands.len(), SPECTRUM_BANDS);
        let top = bands
            .iter()
            .enumerate()
            .fold((0, f32::MIN), |m, (i, &v)| if v > m.1 { (i, v) } else { m });
        let ratio = (HIGH_HZ / LOW_HZ).ln();
        let lo = LOW_HZ * (ratio * top.0 as f32 / SPECTRUM_BANDS as f32).exp();
        let hi = LOW_HZ * (ratio * (top.0 + 1) as f32 / SPECTRUM_BANDS as f32).exp();
        assert!(lo <= 460.0 && hi >= 420.0, "bande {lo}-{hi}");
        assert!(top.1 > -12.0 && top.1 < 0.0, "{}", top.1);
        assert!(bands[SPECTRUM_BANDS - 1] < -60.0);
        assert!(spectrum(&[]).iter().all(|&b| b == FLOOR_DB));
        assert!(spectrum(&vec![0.0; 4096]).iter().all(|&b| b == FLOOR_DB));
    }

    #[test]
    fn phase_et_goniometre() {
        let mono = tone(1000.0, 2048, 1.0);
        assert!(correlation(&mono) > 0.99);
        let inverted = tone(1000.0, 2048, -1.0);
        assert!(correlation(&inverted) < -0.99);
        assert_eq!(correlation(&[0.0; 64]), 0.0);
        let points = goniometer(&mono);
        assert!(points.len() <= GONIO_POINTS);
        assert!(points.iter().all(|p| p[0].abs() < 1e-6));
        assert!(goniometer(&inverted).iter().all(|p| p[1].abs() < 1e-6));
    }

    #[test]
    fn la_lunette_suit_le_bus_choisi() {
        let scope = Scope::default();
        let mut outputs: [Vec<f32>; 4] = Default::default();
        outputs[Bus::B1.index()] = vec![0.25; 960];
        scope.push(&outputs);
        assert!(scope.snapshot().is_empty());
        scope.watch(Some(Bus::B1));
        assert_eq!(scope.watched(), Some(Bus::B1));
        for _ in 0..10 {
            scope.push(&outputs);
        }
        let s = scope.snapshot();
        assert_eq!(s.len(), SCOPE_FRAMES * ENGINE_CHANNELS);
        assert!(s.iter().all(|&v| v == 0.25));
        scope.watch(Some(Bus::A1));
        scope.push(&outputs);
        assert!(scope.snapshot().iter().all(|&v| v == 0.0));
        scope.watch(None);
        assert_eq!(scope.watched(), None);
    }
}
