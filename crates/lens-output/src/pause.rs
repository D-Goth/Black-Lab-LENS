use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

// [OUT-75]
#[derive(Default)]
pub struct PauseClock {
    paused: AtomicBool,
    state: Mutex<PauseState>,
}

#[derive(Default)]
struct PauseState {
    total: Duration,
    since: Option<Instant>,
}

impl PauseClock {
    pub fn is_paused(&self) -> bool {
        self.paused.load(Ordering::Relaxed)
    }

    // [OUT-76]
    pub fn set(&self, on: bool, now: Instant) -> bool {
        let Ok(mut s) = self.state.lock() else {
            return false;
        };
        match (on, s.since) {
            (true, None) => s.since = Some(now),
            (false, Some(start)) => {
                s.total += now.saturating_duration_since(start);
                s.since = None;
            }
            _ => return false,
        }
        self.paused.store(on, Ordering::Relaxed);
        true
    }

    // [OUT-77]
    pub fn paused_for(&self, now: Instant) -> Duration {
        let Ok(s) = self.state.lock() else {
            return Duration::ZERO;
        };
        s.total
            + s.since
                .map(|start| now.saturating_duration_since(start))
                .unwrap_or_default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn la_pause_ne_compte_pas() {
        let c = PauseClock::default();
        let t0 = Instant::now();
        assert!(!c.is_paused());
        assert!(c.set(true, t0 + Duration::from_secs(10)));
        assert!(!c.set(true, t0 + Duration::from_secs(11)));
        assert!(c.is_paused());
        assert_eq!(
            c.paused_for(t0 + Duration::from_secs(13)),
            Duration::from_secs(3)
        );
        assert!(c.set(false, t0 + Duration::from_secs(15)));
        assert!(!c.set(false, t0 + Duration::from_secs(16)));
        assert_eq!(
            c.paused_for(t0 + Duration::from_secs(40)),
            Duration::from_secs(5)
        );
        assert!(c.set(true, t0 + Duration::from_secs(50)));
        assert!(c.set(false, t0 + Duration::from_secs(52)));
        assert_eq!(
            c.paused_for(t0 + Duration::from_secs(60)),
            Duration::from_secs(7)
        );
    }
}
