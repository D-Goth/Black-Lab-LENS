use std::io::Read;
use std::net::{Ipv4Addr, SocketAddr, TcpListener, TcpStream};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use crate::OutputError;

pub const PREVIEW_WIDTH: u32 = 640;
pub const PREVIEW_FPS: u32 = 10;
const MAX_FRAME: usize = 2 * 1024 * 1024;
const ACCEPT_TIMEOUT: Duration = Duration::from_secs(20);

#[derive(Default)]
struct Latest {
    frame: Mutex<Option<Arc<Vec<u8>>>>,
    count: AtomicU64,
    stop: AtomicBool,
}

// [OUT-49]
pub struct PreviewServer {
    url: String,
    latest: Arc<Latest>,
    worker: Option<JoinHandle<()>>,
}

impl PreviewServer {
    pub fn start() -> Result<Self, OutputError> {
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0))
            .map_err(|e| OutputError::Ffmpeg(e.to_string()))?;
        let port = listener
            .local_addr()
            .map_err(|e| OutputError::Ffmpeg(e.to_string()))?
            .port();
        listener
            .set_nonblocking(true)
            .map_err(|e| OutputError::Ffmpeg(e.to_string()))?;
        let latest = Arc::new(Latest::default());
        let worker_latest = latest.clone();
        let worker = thread::Builder::new()
            .name("lens-preview".to_owned())
            .spawn(move || {
                if let Some(stream) = accept_local(&listener, &worker_latest.stop) {
                    drop(listener);
                    read_frames(stream, &worker_latest);
                }
            })
            .map_err(|e| OutputError::Ffmpeg(e.to_string()))?;
        Ok(Self {
            url: format!("tcp://127.0.0.1:{port}"),
            latest,
            worker: Some(worker),
        })
    }

    pub fn url(&self) -> &str {
        &self.url
    }

    pub fn frame(&self) -> Option<(u64, Arc<Vec<u8>>)> {
        let frame = self.latest.frame.lock().ok()?.clone()?;
        Some((self.latest.count.load(Ordering::Relaxed), frame))
    }
}

impl Drop for PreviewServer {
    fn drop(&mut self) {
        self.latest.stop.store(true, Ordering::Relaxed);
        if let Some(w) = self.worker.take() {
            let _ = w.join();
        }
    }
}

// [OUT-50]
fn accept_local(listener: &TcpListener, stop: &AtomicBool) -> Option<TcpStream> {
    let deadline = Instant::now() + ACCEPT_TIMEOUT;
    while !stop.load(Ordering::Relaxed) && Instant::now() < deadline {
        match listener.accept() {
            Ok((stream, SocketAddr::V4(peer))) if peer.ip().is_loopback() => {
                let _ = stream.set_nonblocking(false);
                let _ = stream.set_read_timeout(Some(Duration::from_millis(250)));
                return Some(stream);
            }
            Ok(_) => continue,
            Err(_) => thread::sleep(Duration::from_millis(50)),
        }
    }
    None
}

fn read_frames(mut stream: TcpStream, latest: &Latest) {
    let mut splitter = JpegSplitter::default();
    let mut buf = [0u8; 64 * 1024];
    while !latest.stop.load(Ordering::Relaxed) {
        match stream.read(&mut buf) {
            Ok(0) => return,
            Ok(n) => {
                for frame in splitter.feed(&buf[..n]) {
                    if let Ok(mut slot) = latest.frame.lock() {
                        *slot = Some(Arc::new(frame));
                    }
                    latest.count.fetch_add(1, Ordering::Relaxed);
                }
            }
            Err(e)
                if matches!(
                    e.kind(),
                    std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut
                ) => {}
            Err(_) => return,
        }
    }
}

// [OUT-51]
#[derive(Default)]
pub struct JpegSplitter {
    buf: Vec<u8>,
}

impl JpegSplitter {
    pub fn feed(&mut self, data: &[u8]) -> Vec<Vec<u8>> {
        self.buf.extend_from_slice(data);
        let mut frames = Vec::new();
        loop {
            let Some(start) = find(&self.buf, &[0xFF, 0xD8], 0) else {
                self.buf.clear();
                break;
            };
            let Some(end) = find(&self.buf, &[0xFF, 0xD9], start + 2) else {
                if start > 0 {
                    self.buf.drain(..start);
                }
                if self.buf.len() > MAX_FRAME {
                    self.buf.clear();
                }
                break;
            };
            frames.push(self.buf[start..end + 2].to_vec());
            self.buf.drain(..end + 2);
        }
        frames
    }
}

fn find(hay: &[u8], needle: &[u8; 2], from: usize) -> Option<usize> {
    hay.get(from..)?
        .windows(2)
        .position(|w| w == needle)
        .map(|p| p + from)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decoupe_des_images_en_plusieurs_morceaux() {
        let mut s = JpegSplitter::default();
        let a = [0xFF, 0xD8, 1, 2, 3, 0xFF, 0xD9];
        let b = [0xFF, 0xD8, 4, 0xFF, 0xD9];
        assert!(s.feed(&a[..4]).is_empty());
        let mut rest = a[4..].to_vec();
        rest.extend_from_slice(&b[..2]);
        let frames = s.feed(&rest);
        assert_eq!(frames, vec![a.to_vec()]);
        assert_eq!(s.feed(&b[2..]), vec![b.to_vec()]);
    }

    #[test]
    fn ignore_les_octets_avant_une_image() {
        let mut s = JpegSplitter::default();
        let frames = s.feed(&[9, 9, 0xFF, 0xD8, 7, 0xFF, 0xD9]);
        assert_eq!(frames, vec![vec![0xFF, 0xD8, 7, 0xFF, 0xD9]]);
    }

    #[test]
    fn recoit_une_image_par_tcp_local() {
        let server = PreviewServer::start().unwrap();
        let addr = server.url().trim_start_matches("tcp://").to_owned();
        let mut c = TcpStream::connect(addr).unwrap();
        std::io::Write::write_all(&mut c, &[0xFF, 0xD8, 1, 0xFF, 0xD9]).unwrap();
        let deadline = Instant::now() + Duration::from_secs(3);
        while server.frame().is_none() && Instant::now() < deadline {
            thread::sleep(Duration::from_millis(20));
        }
        assert_eq!(
            server.frame().unwrap().1.as_slice(),
            &[0xFF, 0xD8, 1, 0xFF, 0xD9]
        );
    }
}
