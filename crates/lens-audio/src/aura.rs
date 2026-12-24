use std::io::{Read, Write};
use std::net::{SocketAddr, TcpStream, ToSocketAddrs};
use std::sync::Mutex;
use std::time::Duration;

use sha2::{Digest, Sha256};

use crate::resample::Resampler;
use crate::system::PcmReader;

// [AUD-69]
pub const AURA_AUDIO_PORT: u16 = 4460;
const MAGIC_SERVER: &[u8; 4] = b"BLAU";
const MAGIC_CLIENT: &[u8; 4] = b"BLAC";
const VERSION: u8 = 1;
const FORMAT_S16: u8 = 2;
const FRAME_AUDIO: u8 = 1;
const FRAME_TITLE: u8 = 2;
const MAX_FRAME: usize = 4 * 1024 * 1024;
const MAX_TITLE_CHARS: usize = 200;
const TIMEOUT: Duration = Duration::from_secs(3);

// [AUD-70]
static PASSWORD: Mutex<String> = Mutex::new(String::new());
static NOW_PLAYING: Mutex<String> = Mutex::new(String::new());

// [AUD-71]
pub fn set_aura_password(password: Option<&str>) {
    if let Ok(mut p) = PASSWORD.lock() {
        *p = password.unwrap_or_default().to_owned();
    }
}

// [AUD-72]
pub fn aura_now_playing() -> String {
    NOW_PLAYING.lock().map(|t| t.clone()).unwrap_or_default()
}

fn set_now_playing(raw: &str) {
    let clean: String = raw
        .chars()
        .map(|c| if c.is_control() { ' ' } else { c })
        .take(MAX_TITLE_CHARS)
        .collect();
    if let Ok(mut t) = NOW_PLAYING.lock() {
        *t = clean.trim().to_owned();
    }
}

// [AUD-73]
pub fn valid_host(host: &str) -> bool {
    !host.is_empty()
        && host.len() <= 253
        && host
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '.' || c == '-' || c == ':')
}

// [AUD-74]
pub struct AuraReader {
    stream: TcpStream,
    s16: bool,
    channels: usize,
    resampler: Resampler,
    pending: Vec<f32>,
    raw: Vec<f32>,
}

impl AuraReader {
    // [AUD-75]
    pub fn connect(host: &str, port: u16) -> Result<Self, String> {
        let addr: SocketAddr = (host, port)
            .to_socket_addrs()
            .map_err(|e| e.to_string())?
            .next()
            .ok_or("adresse introuvable")?;
        let mut stream = TcpStream::connect_timeout(&addr, TIMEOUT).map_err(|e| e.to_string())?;
        stream
            .set_read_timeout(Some(TIMEOUT))
            .map_err(|e| e.to_string())?;
        let _ = stream.set_nodelay(true);
        let mut hello = [0u8; 28];
        stream.read_exact(&mut hello).map_err(|e| e.to_string())?;
        if &hello[..4] != MAGIC_SERVER || hello[4] != VERSION {
            return Err("ce service n'est pas BLAST".to_owned());
        }
        let channels = usize::from(hello[6].clamp(1, 2));
        let rate = u32::from_le_bytes([hello[8], hello[9], hello[10], hello[11]]);
        if !(8_000..=192_000).contains(&rate) {
            return Err("fréquence annoncée invalide".to_owned());
        }
        let password = PASSWORD.lock().map(|p| p.clone()).unwrap_or_default();
        let mut h = Sha256::new();
        h.update(&hello[12..28]);
        h.update(password.as_bytes());
        let mut answer = Vec::with_capacity(37);
        answer.extend_from_slice(MAGIC_CLIENT);
        answer.push(VERSION);
        answer.extend_from_slice(&h.finalize());
        stream.write_all(&answer).map_err(|e| e.to_string())?;
        let mut status = [0u8; 1];
        stream.read_exact(&mut status).map_err(|e| e.to_string())?;
        if status[0] != 0 {
            return Err("BLAST refuse la connexion : vérifiez le mot de passe Aura".to_owned());
        }
        Ok(Self {
            stream,
            s16: hello[5] == FORMAT_S16,
            channels,
            resampler: Resampler::to_engine(channels, rate),
            pending: Vec::new(),
            raw: Vec::new(),
        })
    }

    fn frame(&mut self) -> Result<(), String> {
        let mut head = [0u8; 5];
        self.stream
            .read_exact(&mut head)
            .map_err(|e| e.to_string())?;
        let len = u32::from_le_bytes([head[1], head[2], head[3], head[4]]) as usize;
        if len > MAX_FRAME {
            return Err("trame trop longue".to_owned());
        }
        let mut body = vec![0u8; len];
        self.stream
            .read_exact(&mut body)
            .map_err(|e| e.to_string())?;
        match head[0] {
            FRAME_AUDIO => {
                self.raw.clear();
                if self.s16 {
                    self.raw.extend(
                        body.as_chunks::<2>()
                            .0
                            .iter()
                            .map(|b| f32::from(i16::from_le_bytes(*b)) / f32::from(i16::MAX)),
                    );
                } else {
                    self.raw.extend(
                        body.as_chunks::<4>()
                            .0
                            .iter()
                            .map(|b| f32::from_le_bytes(*b))
                            .filter(|s| s.is_finite()),
                    );
                }
                let whole = self.raw.len() - self.raw.len() % self.channels;
                self.resampler
                    .process(&self.raw[..whole], &mut self.pending);
            }
            FRAME_TITLE => set_now_playing(&String::from_utf8_lossy(&body)),
            _ => return Err("trame inconnue".to_owned()),
        }
        Ok(())
    }
}

// [AUD-76]
impl PcmReader for AuraReader {
    fn read(&mut self, out: &mut [f32]) -> Result<usize, String> {
        while self.pending.is_empty() {
            self.frame()?;
        }
        let n = self.pending.len().min(out.len());
        out[..n].copy_from_slice(&self.pending[..n]);
        self.pending.drain(..n);
        Ok(n)
    }
}

impl Drop for AuraReader {
    fn drop(&mut self) {
        set_now_playing("");
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::TcpListener;
    use std::thread;

    fn fake_blast(password: &'static str, format: u8) -> u16 {
        let l = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = l.local_addr().unwrap().port();
        thread::spawn(move || {
            let (mut s, _) = l.accept().unwrap();
            let nonce = [7u8; 16];
            let mut hello = Vec::new();
            hello.extend_from_slice(MAGIC_SERVER);
            hello.extend_from_slice(&[VERSION, format, 2, 1]);
            hello.extend_from_slice(&48_000u32.to_le_bytes());
            hello.extend_from_slice(&nonce);
            s.write_all(&hello).unwrap();
            let mut answer = [0u8; 37];
            s.read_exact(&mut answer).unwrap();
            let mut h = Sha256::new();
            h.update(nonce);
            h.update(password.as_bytes());
            let ok = answer[5..] == h.finalize()[..];
            s.write_all(&[u8::from(!ok)]).unwrap();
            if !ok {
                return;
            }
            let title = "Ghost — Mary on a Cross\u{7}";
            let mut t = vec![FRAME_TITLE];
            t.extend_from_slice(&(title.len() as u32).to_le_bytes());
            t.extend_from_slice(title.as_bytes());
            s.write_all(&t).unwrap();
            let mut a = vec![FRAME_AUDIO];
            let samples: Vec<f32> = (0..96)
                .map(|i| if i % 2 == 0 { 0.5 } else { -0.5 })
                .collect();
            let per = if format == FORMAT_S16 { 2 } else { 4 };
            a.extend_from_slice(&((samples.len() * per) as u32).to_le_bytes());
            for v in samples {
                if format == FORMAT_S16 {
                    a.extend_from_slice(&((v * f32::from(i16::MAX)) as i16).to_le_bytes());
                } else {
                    a.extend_from_slice(&v.to_le_bytes());
                }
            }
            s.write_all(&a).unwrap();
            thread::sleep(Duration::from_millis(200));
        });
        port
    }

    #[test]
    fn reads_title_and_sound_from_blast() {
        set_aura_password(Some("secret"));
        let port = fake_blast("secret", 1);
        let mut r = AuraReader::connect("127.0.0.1", port).unwrap();
        let mut out = [0.0f32; 400];
        let n = r.read(&mut out).unwrap();
        assert!(n >= 80, "{n}");
        assert!(
            out[20..n]
                .as_chunks::<2>()
                .0
                .iter()
                .all(|f| f[0] > 0.4 && f[1] < -0.4)
        );
        assert_eq!(aura_now_playing(), "Ghost — Mary on a Cross");
        drop(r);
        assert_eq!(aura_now_playing(), "");
        set_aura_password(Some("faux"));
        let port = fake_blast("bon", 2);
        assert!(AuraReader::connect("127.0.0.1", port).is_err());
    }

    #[test]
    fn host_validation() {
        assert!(valid_host("192.168.1.20") && valid_host("studio.local") && valid_host("::1"));
        assert!(!valid_host("") && !valid_host("a b") && !valid_host("x;rm"));
    }
}
