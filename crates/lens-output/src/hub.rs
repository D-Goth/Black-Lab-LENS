use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{self, Receiver, SyncSender, TrySendError};
use std::sync::{Arc, Mutex};

use crate::flv::FlvTag;

pub const DEFAULT_CAPACITY: usize = 600;

// [OUT-39]
pub struct Subscription {
    pub headers: Vec<Arc<FlvTag>>,
    pub rx: Receiver<Arc<FlvTag>>,
    pub dropped: Arc<AtomicU64>,
}

struct Subscriber {
    tx: SyncSender<Arc<FlvTag>>,
    dropped: Arc<AtomicU64>,
}

#[derive(Default)]
struct Inner {
    video_header: Option<Arc<FlvTag>>,
    audio_header: Option<Arc<FlvTag>>,
    subscribers: Vec<Subscriber>,
    closed: bool,
}

// [OUT-40]
#[derive(Default)]
pub struct TagHub {
    inner: Mutex<Inner>,
}

impl TagHub {
    // [OUT-41]
    pub fn push(&self, tag: FlvTag) {
        let tag = Arc::new(tag);
        let Ok(mut inner) = self.inner.lock() else {
            return;
        };
        if tag.is_sequence_header() {
            if tag.kind == FlvTag::VIDEO {
                inner.video_header = Some(tag.clone());
            } else {
                inner.audio_header = Some(tag.clone());
            }
        }
        inner
            .subscribers
            .retain(|s| match s.tx.try_send(tag.clone()) {
                Ok(()) => true,
                Err(TrySendError::Full(_)) => {
                    s.dropped.fetch_add(1, Ordering::Relaxed);
                    true
                }
                Err(TrySendError::Disconnected(_)) => false,
            });
    }

    // [OUT-42]
    pub fn subscribe(&self, capacity: usize) -> Option<Subscription> {
        let mut inner = self.inner.lock().ok()?;
        if inner.closed {
            return None;
        }
        let (tx, rx) = mpsc::sync_channel(capacity.max(1));
        let dropped = Arc::new(AtomicU64::new(0));
        inner.subscribers.push(Subscriber {
            tx,
            dropped: dropped.clone(),
        });
        let headers = [inner.video_header.clone(), inner.audio_header.clone()]
            .into_iter()
            .flatten()
            .collect();
        Some(Subscription {
            headers,
            rx,
            dropped,
        })
    }

    // [OUT-43]
    pub fn close(&self) {
        if let Ok(mut inner) = self.inner.lock() {
            inner.closed = true;
            inner.subscribers.clear();
        }
    }

    pub fn is_closed(&self) -> bool {
        self.inner.lock().map(|i| i.closed).unwrap_or(true)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tag(kind: u8, ts: u32, data: &[u8]) -> FlvTag {
        FlvTag {
            kind,
            timestamp: ts,
            data: data.to_vec(),
        }
    }

    #[test]
    fn un_abonne_tardif_recoit_les_en_tetes() {
        let hub = TagHub::default();
        hub.push(tag(FlvTag::VIDEO, 0, &[0x17, 0, 1]));
        hub.push(tag(FlvTag::AUDIO, 0, &[0xaf, 0, 2]));
        hub.push(tag(FlvTag::VIDEO, 33, &[0x27, 1, 3]));
        let sub = hub.subscribe(8).unwrap();
        assert_eq!(sub.headers.len(), 2);
        assert!(sub.headers.iter().all(|h| h.is_sequence_header()));
        hub.push(tag(FlvTag::VIDEO, 66, &[0x17, 1, 4]));
        assert_eq!(sub.rx.recv().unwrap().timestamp, 66);
    }

    #[test]
    fn un_abonne_lent_perd_des_blocs_sans_bloquer_les_autres() {
        let hub = TagHub::default();
        let slow = hub.subscribe(1).unwrap();
        let fast = hub.subscribe(10).unwrap();
        for i in 0..5 {
            hub.push(tag(FlvTag::VIDEO, i, &[0x27, 1]));
        }
        assert_eq!(slow.dropped.load(Ordering::Relaxed), 4);
        assert_eq!(fast.rx.try_iter().count(), 5);
    }

    #[test]
    fn fermeture_et_desabonnement() {
        let hub = TagHub::default();
        let sub = hub.subscribe(4).unwrap();
        drop(sub);
        hub.push(tag(FlvTag::AUDIO, 0, &[0xaf, 1]));
        hub.close();
        assert!(hub.subscribe(4).is_none());
    }
}
