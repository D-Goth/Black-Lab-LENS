use std::collections::VecDeque;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};

// [AUD-32]
#[derive(Debug)]
pub struct SampleRing {
    queue: Mutex<VecDeque<f32>>,
    capacity: usize,
    primed: AtomicBool,
    pub overruns: AtomicU64,
    pub underruns: AtomicU64,
}

impl SampleRing {
    pub fn new(capacity: usize) -> Self {
        Self {
            queue: Mutex::new(VecDeque::with_capacity(capacity)),
            capacity: capacity.max(2),
            primed: AtomicBool::new(false),
            overruns: AtomicU64::new(0),
            underruns: AtomicU64::new(0),
        }
    }

    // [AUD-33]
    pub fn push(&self, samples: &[f32]) {
        let Ok(mut q) = self.queue.lock() else {
            return;
        };
        q.extend(samples.iter().copied());
        if q.len() > self.capacity {
            let excess = q.len() - self.capacity;
            let excess = (excess + excess % 2).min(q.len());
            q.drain(..excess);
            self.overruns.fetch_add(1, Ordering::Relaxed);
        }
    }

    // [AUD-34]
    pub fn pull(&self, out: &mut [f32]) -> usize {
        let filled = match self.queue.lock() {
            Ok(mut q) => {
                let n = out.len().min(q.len());
                for (dst, src) in out.iter_mut().zip(q.drain(..n)) {
                    *dst = src;
                }
                n
            }
            Err(_) => 0,
        };
        if filled < out.len() {
            out[filled..].fill(0.0);
            self.underruns.fetch_add(1, Ordering::Relaxed);
        }
        filled
    }

    // [AUD-43]
    pub fn pull_buffered(&self, out: &mut [f32], prefill: usize) -> usize {
        let Ok(mut q) = self.queue.lock() else {
            out.fill(0.0);
            return 0;
        };
        if !self.primed.load(Ordering::Relaxed) {
            if q.len() < prefill + out.len() {
                out.fill(0.0);
                return 0;
            }
            self.primed.store(true, Ordering::Relaxed);
        }
        if q.len() < out.len() {
            self.primed.store(false, Ordering::Relaxed);
            self.underruns.fetch_add(1, Ordering::Relaxed);
            out.fill(0.0);
            return 0;
        }
        let n = out.len();
        for (dst, src) in out.iter_mut().zip(q.drain(..n)) {
            *dst = src;
        }
        n
    }

    pub fn len(&self) -> usize {
        self.queue.lock().map(|q| q.len()).unwrap_or(0)
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    // [AUD-35]
    pub fn trim_to(&self, keep: usize) {
        if let Ok(mut q) = self.queue.lock()
            && q.len() > keep
        {
            let excess = q.len() - keep;
            let excess = (excess + excess % 2).min(q.len());
            q.drain(..excess);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn manque_complete_par_du_silence() {
        let ring = SampleRing::new(16);
        ring.push(&[1.0, 2.0]);
        let mut out = [9.0; 4];
        assert_eq!(ring.pull(&mut out), 2);
        assert_eq!(out, [1.0, 2.0, 0.0, 0.0]);
        assert_eq!(ring.underruns.load(Ordering::Relaxed), 1);
    }

    #[test]
    fn debordement_jette_le_plus_ancien() {
        let ring = SampleRing::new(4);
        ring.push(&[1.0, 2.0, 3.0, 4.0, 5.0, 6.0]);
        let mut out = [0.0; 4];
        ring.pull(&mut out);
        assert_eq!(out, [3.0, 4.0, 5.0, 6.0]);
        assert_eq!(ring.overruns.load(Ordering::Relaxed), 1);
    }

    #[test]
    fn prechargement_avant_lecture() {
        let ring = SampleRing::new(100);
        let mut out = [1.0; 2];
        ring.push(&[0.5; 4]);
        assert_eq!(ring.pull_buffered(&mut out, 4), 0);
        assert_eq!(out, [0.0; 2]);
        ring.push(&[0.5; 2]);
        assert_eq!(ring.pull_buffered(&mut out, 4), 2);
        assert_eq!(ring.pull_buffered(&mut out, 4), 2);
        assert_eq!(ring.pull_buffered(&mut out, 4), 2);
        assert_eq!(ring.pull_buffered(&mut out, 4), 0);
        assert_eq!(ring.underruns.load(Ordering::Relaxed), 1);
    }

    #[test]
    fn rattrapage_de_latence() {
        let ring = SampleRing::new(100);
        ring.push(&[0.0; 40]);
        ring.trim_to(10);
        assert_eq!(ring.len(), 10);
    }
}
