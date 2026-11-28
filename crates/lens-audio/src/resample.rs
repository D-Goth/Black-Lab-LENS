pub const ENGINE_RATE: u32 = 48_000;
pub const ENGINE_CHANNELS: usize = 2;

// [AUD-30]
#[derive(Debug, Clone)]
pub struct Resampler {
    in_channels: usize,
    out_channels: usize,
    step: f64,
    pos: f64,
    last: [f32; 2],
    primed: bool,
}

impl Resampler {
    pub fn new(in_channels: usize, in_rate: u32, out_channels: usize, out_rate: u32) -> Self {
        Self {
            in_channels: in_channels.max(1),
            out_channels: out_channels.max(1),
            step: f64::from(in_rate.max(1)) / f64::from(out_rate.max(1)),
            pos: 0.0,
            last: [0.0; 2],
            primed: false,
        }
    }

    pub fn to_engine(in_channels: usize, in_rate: u32) -> Self {
        Self::new(in_channels, in_rate, ENGINE_CHANNELS, ENGINE_RATE)
    }

    pub fn from_engine(out_channels: usize, out_rate: u32) -> Self {
        Self::new(ENGINE_CHANNELS, ENGINE_RATE, out_channels, out_rate)
    }

    fn stereo(&self, frame: &[f32]) -> [f32; 2] {
        match frame {
            [] => [0.0, 0.0],
            [mono] => [*mono, *mono],
            [l, r, ..] => [*l, *r],
        }
    }

    fn emit(&self, out: &mut Vec<f32>, frame: [f32; 2]) {
        match self.out_channels {
            1 => out.push((frame[0] + frame[1]) * 0.5),
            n => {
                out.push(frame[0]);
                out.push(frame[1]);
                out.extend(std::iter::repeat_n(0.0, n - 2));
            }
        }
    }

    // [AUD-31]
    pub fn process(&mut self, input: &[f32], out: &mut Vec<f32>) {
        let ch = self.in_channels;
        let count = input.len() / ch;
        if count == 0 {
            return;
        }
        let frame = |i: usize| self.stereo(&input[i * ch..(i + 1) * ch]);
        let first = frame(0);
        let last_in = frame(count - 1);
        let previous = if self.primed { self.last } else { first };
        let total = count as f64;
        let mut pos = self.pos;
        while pos < total {
            let index = pos.floor();
            let frac = (pos - index) as f32;
            let i = index as usize;
            let a = if i == 0 { previous } else { frame(i - 1) };
            let b = frame(i);
            self.emit(
                out,
                [a[0] + (b[0] - a[0]) * frac, a[1] + (b[1] - a[1]) * frac],
            );
            pos += self.step;
        }
        self.pos = pos - total;
        self.last = last_in;
        self.primed = true;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn meme_frequence_mono_vers_stereo() {
        let mut r = Resampler::to_engine(1, 48_000);
        let mut out = Vec::new();
        r.process(&[0.1, 0.2, 0.3], &mut out);
        assert_eq!(out.len(), 6);
        assert!((out[2] - 0.1).abs() < 1e-6 && (out[3] - 0.1).abs() < 1e-6);
    }

    #[test]
    fn de_44100_vers_48000_garde_le_rythme() {
        let mut r = Resampler::to_engine(2, 44_100);
        let mut out = Vec::new();
        let block = vec![0.5f32; 441 * 2];
        for _ in 0..100 {
            r.process(&block, &mut out);
        }
        let frames = out.len() / 2;
        assert!((47_990..=48_010).contains(&frames), "{frames}");
        assert!(out.iter().all(|s| (s - 0.5).abs() < 1e-6));
    }

    #[test]
    fn vers_une_sortie_six_canaux() {
        let mut r = Resampler::from_engine(6, 48_000);
        let mut out = Vec::new();
        r.process(&[0.1, 0.2, 0.3, 0.4], &mut out);
        assert_eq!(out.len(), 12);
        assert_eq!(&out[6..12], &[0.1, 0.2, 0.0, 0.0, 0.0, 0.0]);
    }
}
