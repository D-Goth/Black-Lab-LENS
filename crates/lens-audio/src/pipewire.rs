use std::collections::HashSet;
use std::io::Read;
use std::process::{Child, Command, Stdio};
use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError};
use std::thread;
use std::time::{Duration, Instant};

use serde_json::Value;

use crate::system::PcmReader;

pub const NODE_NAME: &str = "lens_son_du_pc";
const LINK_EVERY: Duration = Duration::from_secs(1);
const WAIT: Duration = Duration::from_millis(100);

static BROKEN: AtomicBool = AtomicBool::new(false);

// [AUD-63]
pub fn available() -> bool {
    static FOUND: OnceLock<bool> = OnceLock::new();
    !BROKEN.load(Ordering::Relaxed)
        && *FOUND.get_or_init(|| {
            ["pw-record", "pw-link"].iter().all(|tool| {
                Command::new(tool)
                    .arg("--version")
                    .stdout(Stdio::null())
                    .stderr(Stdio::null())
                    .status()
                    .is_ok_and(|s| s.success())
            }) && Command::new("pw-dump")
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .status()
                .is_ok_and(|s| s.success())
        })
}

// [AUD-64]
pub fn record_args() -> Vec<String> {
    let props = format!(
        "{{ node.name = {NODE_NAME}, node.description = \"Black-Lab LENS · Son du PC\", \
         node.autoconnect = false, node.always-process = true, node.want-driver = true, \
         media.category = Capture, application.name = \"Black-Lab LENS\" }}"
    );
    [
        "--target",
        "0",
        "--rate",
        "48000",
        "--channels",
        "2",
        "--format",
        "f32",
        "--latency",
        "20ms",
        "-P",
        &props,
        "-",
    ]
    .iter()
    .map(|s| (*s).to_owned())
    .collect()
}

fn number(v: &Value) -> Option<u64> {
    v.as_u64()
        .or_else(|| v.as_str().and_then(|s| s.trim().parse().ok()))
}

fn wanted(channel: &str) -> &'static [&'static str] {
    match channel {
        "FL" | "RL" | "SL" => &["FL"],
        "FR" | "RR" | "SR" => &["FR"],
        "MONO" | "FC" => &["FL", "FR"],
        _ => &[],
    }
}

// [AUD-65]
pub fn plan_links(dump: &Value, own_pid: u64) -> Vec<(u64, u64)> {
    let Some(objects) = dump.as_array() else {
        return Vec::new();
    };
    let kind = |o: &Value, t: &str| o["type"].as_str().is_some_and(|k| k.ends_with(t));
    let props = |o: &Value| o["info"]["props"].clone();
    let own_clients: HashSet<u64> = objects
        .iter()
        .filter(|o| kind(o, "Client"))
        .filter(|o| number(&props(o)["application.process.id"]) == Some(own_pid))
        .filter_map(|o| o["id"].as_u64())
        .collect();
    let mut target = None;
    let mut sources: HashSet<u64> = HashSet::new();
    for o in objects.iter().filter(|o| kind(o, "Node")) {
        let p = props(o);
        let Some(id) = o["id"].as_u64() else {
            continue;
        };
        if p["node.name"].as_str() == Some(NODE_NAME) {
            target = Some(id);
            continue;
        }
        let output = p["media.class"].as_str() == Some("Stream/Output/Audio");
        let mine = number(&p["client.id"]).is_some_and(|c| own_clients.contains(&c))
            || number(&p["application.process.id"]) == Some(own_pid);
        if output && !mine {
            sources.insert(id);
        }
    }
    let Some(target) = target else {
        return Vec::new();
    };
    let mut ins: Vec<(String, u64)> = Vec::new();
    let mut outs: Vec<(u64, String)> = Vec::new();
    for o in objects.iter().filter(|o| kind(o, "Port")) {
        let p = props(o);
        let (Some(id), Some(node)) = (o["id"].as_u64(), number(&p["node.id"])) else {
            continue;
        };
        let channel = p["audio.channel"].as_str().unwrap_or_default().to_owned();
        match p["port.direction"].as_str() {
            Some("in") if node == target => ins.push((channel, id)),
            Some("out") if sources.contains(&node) && p["port.monitor"] != true => {
                outs.push((id, channel));
            }
            _ => {}
        }
    }
    let existing: HashSet<(u64, u64)> = objects
        .iter()
        .filter(|o| kind(o, "Link"))
        .filter_map(|o| {
            let i = &o["info"];
            Some((number(&i["output-port-id"])?, number(&i["input-port-id"])?))
        })
        .collect();
    let mut plan = Vec::new();
    for (out, channel) in outs {
        for want in wanted(&channel) {
            if let Some((_, input)) = ins.iter().find(|(c, _)| c == want) {
                let link = (out, *input);
                if !existing.contains(&link) && !plan.contains(&link) {
                    plan.push(link);
                }
            }
        }
    }
    plan
}

// [AUD-66]
pub fn skip_wav_header(head: &[u8]) -> Option<usize> {
    if head.len() < 4 {
        return None;
    }
    if &head[0..4] != b"RIFF" {
        return Some(0);
    }
    if head.len() < 12 {
        return None;
    }
    if &head[8..12] != b"WAVE" {
        return Some(0);
    }
    let mut at = 12;
    while at + 8 <= head.len() {
        let size = u32::from_le_bytes([head[at + 4], head[at + 5], head[at + 6], head[at + 7]]);
        if &head[at..at + 4] == b"data" {
            return Some(at + 8);
        }
        at += 8 + size as usize + (size as usize & 1);
    }
    None
}

// [AUD-67]
pub struct PwDesktop {
    child: Child,
    chunks: Receiver<Vec<u8>>,
    pending: Vec<u8>,
    header: bool,
    last_link: Option<Instant>,
    started: Instant,
}

impl PwDesktop {
    pub fn open() -> Result<Self, String> {
        let mut child = Command::new("pw-record")
            .args(record_args())
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|e| e.to_string())?;
        let mut out = child.stdout.take().ok_or("pw-record sans sortie")?;
        let (tx, chunks) = mpsc::channel();
        thread::Builder::new()
            .name("lens-pw-record".to_owned())
            .spawn(move || {
                let mut buf = vec![0u8; 16 * 1024];
                while let Ok(n) = out.read(&mut buf) {
                    if n == 0 || tx.send(buf[..n].to_vec()).is_err() {
                        break;
                    }
                }
            })
            .map_err(|e| e.to_string())?;
        Ok(Self {
            child,
            chunks,
            pending: Vec::new(),
            header: true,
            last_link: None,
            started: Instant::now(),
        })
    }

    fn link(&mut self) {
        if self.last_link.is_some_and(|t| t.elapsed() < LINK_EVERY) {
            return;
        }
        self.last_link = Some(Instant::now());
        let Ok(out) = Command::new("pw-dump")
            .stdin(Stdio::null())
            .stderr(Stdio::null())
            .output()
        else {
            return;
        };
        let Ok(dump) = serde_json::from_slice::<Value>(&out.stdout) else {
            return;
        };
        for (from, to) in plan_links(&dump, u64::from(std::process::id())) {
            let _ = Command::new("pw-link")
                .args([from.to_string(), to.to_string()])
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .status();
        }
    }
}

impl Drop for PwDesktop {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

impl PcmReader for PwDesktop {
    fn read(&mut self, out: &mut [f32]) -> Result<usize, String> {
        self.link();
        match self.chunks.recv_timeout(WAIT) {
            Ok(chunk) => self.pending.extend_from_slice(&chunk),
            Err(RecvTimeoutError::Timeout) => return Ok(0),
            Err(RecvTimeoutError::Disconnected) => {
                if self.started.elapsed() < Duration::from_secs(2) {
                    BROKEN.store(true, Ordering::Relaxed);
                }
                return Err("flux terminé".to_owned());
            }
        }
        if self.header {
            match skip_wav_header(&self.pending) {
                Some(start) => {
                    self.pending.drain(..start);
                    self.header = false;
                }
                None if self.pending.len() > 4096 => return Err("en-tête illisible".to_owned()),
                None => return Ok(0),
            }
        }
        let whole = (self.pending.len() / 4).min(out.len());
        let (words, _) = self.pending[..whole * 4].as_chunks::<4>();
        for (dst, src) in out.iter_mut().zip(words) {
            *dst = f32::from_le_bytes(*src);
        }
        self.pending.drain(..whole * 4);
        Ok(whole)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn arguments_de_capture() {
        let a = record_args().join(" ");
        assert!(a.starts_with("--target 0 --rate 48000 --channels 2 --format f32"));
        assert!(a.contains("node.autoconnect = false"));
        assert!(a.contains("node.always-process = true"));
        assert!(a.ends_with(" -"));
    }

    fn port(id: u64, node: u64, dir: &str, ch: &str) -> Value {
        json!({"id": id, "type": "PipeWire:Interface:Port", "info": {"props": {
            "node.id": node, "port.direction": dir, "audio.channel": ch}}})
    }

    #[test]
    fn branchements_sans_lens() {
        let dump = json!([
            {"id": 10, "type": "PipeWire:Interface:Client", "info": {"props": {"application.process.id": 4242}}},
            {"id": 11, "type": "PipeWire:Interface:Client", "info": {"props": {"application.process.id": "777"}}},
            {"id": 20, "type": "PipeWire:Interface:Node", "info": {"props": {"node.name": NODE_NAME, "media.class": "Stream/Input/Audio"}}},
            {"id": 21, "type": "PipeWire:Interface:Node", "info": {"props": {"node.name": "Firefox", "media.class": "Stream/Output/Audio", "client.id": 11}}},
            {"id": 22, "type": "PipeWire:Interface:Node", "info": {"props": {"node.name": "lens", "media.class": "Stream/Output/Audio", "client.id": 10}}},
            {"id": 23, "type": "PipeWire:Interface:Node", "info": {"props": {"node.name": "jeu", "media.class": "Stream/Output/Audio", "client.id": 11}}},
            {"id": 24, "type": "PipeWire:Interface:Node", "info": {"props": {"node.name": "micro", "media.class": "Audio/Source"}}},
            port(30, 20, "in", "FL"),
            port(31, 20, "in", "FR"),
            port(32, 21, "out", "FL"),
            port(33, 21, "out", "FR"),
            port(34, 22, "out", "FL"),
            port(35, 23, "out", "MONO"),
            port(36, 24, "out", "FL"),
            {"id": 40, "type": "PipeWire:Interface:Link", "info": {"output-port-id": 32, "input-port-id": 30}}
        ]);
        let plan = plan_links(&dump, 4242);
        assert_eq!(plan, vec![(33, 31), (35, 30), (35, 31)]);
        assert!(plan_links(&json!([]), 4242).is_empty());
        assert!(plan_links(&json!({"pas": "un tableau"}), 4242).is_empty());
    }

    #[test]
    fn en_tete_wav() {
        let mut wav = b"RIFF\xff\xff\xff\xffWAVEfmt \x10\x00\x00\x00".to_vec();
        wav.extend_from_slice(&[0u8; 16]);
        wav.extend_from_slice(b"data\xff\xff\xff\xff");
        wav.extend_from_slice(&1.0f32.to_le_bytes());
        assert_eq!(skip_wav_header(&wav), Some(44));
        assert_eq!(skip_wav_header(&wav[..30]), None);
        assert_eq!(skip_wav_header(&[0, 0, 128, 63, 0, 0, 0, 0]), Some(0));
        assert_eq!(skip_wav_header(b"RI"), None);
    }
}
