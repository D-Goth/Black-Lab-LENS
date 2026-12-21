use std::collections::{HashMap, HashSet};
use std::fs::{self, File, OpenOptions};
use std::io::{ErrorKind, Read};
use std::os::unix::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use crate::state::{InputSnapshot, Key, MouseButton, PadButton, PadState};

pub const SUPPORTED: bool = true;

const O_NONBLOCK: i32 = 0o4000;
const EVENT_SIZE: usize = if cfg!(target_pointer_width = "64") {
    24
} else {
    16
};
const EV_KEY: u16 = 0x01;
const EV_ABS: u16 = 0x03;
const KEY_A: u32 = 30;
const BTN_LEFT: u32 = 0x110;
const BTN_SOUTH: u32 = 0x130;
const RESCAN: Duration = Duration::from_secs(2);

// [INP-18]
pub fn map_key(code: u16) -> Option<Key> {
    Some(match code {
        1 => Key::Escape,
        2 => Key::Digit1,
        3 => Key::Digit2,
        4 => Key::Digit3,
        5 => Key::Digit4,
        6 => Key::Digit5,
        7 => Key::Digit6,
        8 => Key::Digit7,
        9 => Key::Digit8,
        10 => Key::Digit9,
        11 => Key::Digit0,
        12 => Key::Minus,
        13 => Key::Equal,
        14 => Key::Backspace,
        15 => Key::Tab,
        16 => Key::Q,
        17 => Key::W,
        18 => Key::E,
        19 => Key::R,
        20 => Key::T,
        21 => Key::Y,
        22 => Key::U,
        23 => Key::I,
        24 => Key::O,
        25 => Key::P,
        26 => Key::LeftBracket,
        27 => Key::RightBracket,
        28 | 96 => Key::Enter,
        29 => Key::LControl,
        30 => Key::A,
        31 => Key::S,
        32 => Key::D,
        33 => Key::F,
        34 => Key::G,
        35 => Key::H,
        36 => Key::J,
        37 => Key::K,
        38 => Key::L,
        39 => Key::Semicolon,
        40 => Key::Apostrophe,
        41 => Key::Grave,
        42 => Key::LShift,
        43 => Key::BackSlash,
        44 => Key::Z,
        45 => Key::X,
        46 => Key::C,
        47 => Key::V,
        48 => Key::B,
        49 => Key::N,
        50 => Key::M,
        51 => Key::Comma,
        52 => Key::Dot,
        53 => Key::Slash,
        54 => Key::RShift,
        55 => Key::NumpadMultiply,
        56 => Key::LAlt,
        57 => Key::Space,
        58 => Key::CapsLock,
        59 => Key::F1,
        60 => Key::F2,
        61 => Key::F3,
        62 => Key::F4,
        63 => Key::F5,
        64 => Key::F6,
        65 => Key::F7,
        66 => Key::F8,
        67 => Key::F9,
        68 => Key::F10,
        71 => Key::Numpad7,
        72 => Key::Numpad8,
        73 => Key::Numpad9,
        74 => Key::NumpadSubtract,
        75 => Key::Numpad4,
        76 => Key::Numpad5,
        77 => Key::Numpad6,
        78 => Key::NumpadAdd,
        79 => Key::Numpad1,
        80 => Key::Numpad2,
        81 => Key::Numpad3,
        82 => Key::Numpad0,
        83 => Key::NumpadDecimal,
        87 => Key::F11,
        88 => Key::F12,
        97 => Key::RControl,
        98 => Key::NumpadDivide,
        100 => Key::RAlt,
        102 => Key::Home,
        103 => Key::Up,
        104 => Key::PageUp,
        105 => Key::Left,
        106 => Key::Right,
        107 => Key::End,
        108 => Key::Down,
        109 => Key::PageDown,
        110 => Key::Insert,
        111 => Key::Delete,
        125 => Key::LMeta,
        126 => Key::RMeta,
        _ => return None,
    })
}

fn map_mouse(code: u16) -> Option<MouseButton> {
    Some(match code {
        0x110 => MouseButton::Left,
        0x111 => MouseButton::Right,
        0x112 => MouseButton::Middle,
        0x113 => MouseButton::Back,
        0x114 => MouseButton::Forward,
        _ => return None,
    })
}

// [INP-19]
fn map_pad(code: u16, xbox: bool) -> Option<PadButton> {
    Some(match code {
        0x130 => PadButton::South,
        0x131 => PadButton::East,
        0x133 if xbox => PadButton::West,
        0x134 if xbox => PadButton::North,
        0x133 => PadButton::North,
        0x134 => PadButton::West,
        0x136 => PadButton::LeftBumper,
        0x137 => PadButton::RightBumper,
        0x138 => PadButton::LeftTrigger,
        0x139 => PadButton::RightTrigger,
        0x13a => PadButton::Select,
        0x13b => PadButton::Start,
        0x13d => PadButton::LeftStick,
        0x13e => PadButton::RightStick,
        0x220 => PadButton::Up,
        0x221 => PadButton::Down,
        0x222 => PadButton::Left,
        0x223 => PadButton::Right,
        _ => return None,
    })
}

// [INP-20]
fn has_bit(bitmap: &str, bit: u32) -> bool {
    let words: Vec<&str> = bitmap.split_whitespace().collect();
    let word_bits = if cfg!(target_pointer_width = "64") {
        64
    } else {
        32
    };
    let index = (bit / word_bits) as usize;
    let Some(word) = words
        .len()
        .checked_sub(index + 1)
        .and_then(|i| words.get(i))
    else {
        return false;
    };
    u64::from_str_radix(word, 16).is_ok_and(|w| w >> (bit % word_bits) & 1 == 1)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Kind {
    Keyboard,
    Mouse,
    Pad { xbox: bool },
}

fn classify(sys: &Path) -> Option<Kind> {
    let keys = fs::read_to_string(sys.join("device/capabilities/key")).ok()?;
    if has_bit(&keys, BTN_SOUTH) {
        let name = fs::read_to_string(sys.join("device/name")).unwrap_or_default();
        let lower = name.to_lowercase();
        let xbox = lower.contains("xbox") || lower.contains("x-box") || lower.contains("microsoft");
        return Some(Kind::Pad { xbox });
    }
    if has_bit(&keys, KEY_A) {
        return Some(Kind::Keyboard);
    }
    if has_bit(&keys, BTN_LEFT) {
        return Some(Kind::Mouse);
    }
    None
}

// [INP-21]
#[derive(Debug, Default, Clone, Copy)]
struct Axis {
    signed: bool,
    max: i32,
}

impl Axis {
    fn stick(&mut self, v: i32) -> f32 {
        if !(0..=255).contains(&v) {
            self.signed = true;
        }
        if self.signed {
            (v as f32 / 32767.0).clamp(-1.0, 1.0)
        } else {
            ((v as f32 - 128.0) / 127.0).clamp(-1.0, 1.0)
        }
    }

    fn trigger(&mut self, v: i32) -> f32 {
        self.max = self.max.max(255).max(v);
        (v.max(0) as f32 / self.max as f32).clamp(0.0, 1.0)
    }
}

struct Device {
    file: File,
    kind: Kind,
    keys: HashSet<Key>,
    mouse: HashSet<MouseButton>,
    pad: PadState,
    axes: HashMap<u16, Axis>,
}

impl Device {
    fn apply(&mut self, kind: u16, code: u16, value: i32) {
        match (kind, self.kind) {
            (EV_KEY, Kind::Keyboard | Kind::Mouse) => {
                if let Some(k) = map_key(code) {
                    if value == 0 {
                        self.keys.remove(&k);
                    } else {
                        self.keys.insert(k);
                    }
                } else if let Some(b) = map_mouse(code) {
                    if value == 0 {
                        self.mouse.remove(&b);
                    } else {
                        self.mouse.insert(b);
                    }
                }
            }
            (EV_KEY, Kind::Pad { xbox }) => {
                if let Some(b) = map_pad(code, xbox) {
                    self.pad.set(b, value != 0);
                }
            }
            (EV_ABS, Kind::Pad { .. }) => {
                let axis = self.axes.entry(code).or_default();
                match code {
                    0x00 => self.pad.left.0 = axis.stick(value),
                    0x01 => self.pad.left.1 = -axis.stick(value),
                    0x03 => self.pad.right.0 = axis.stick(value),
                    0x04 => self.pad.right.1 = -axis.stick(value),
                    0x02 => self.pad.left_trigger = axis.trigger(value),
                    0x05 => self.pad.right_trigger = axis.trigger(value),
                    0x10 => {
                        self.pad.set(PadButton::Left, value < 0);
                        self.pad.set(PadButton::Right, value > 0);
                    }
                    0x11 => {
                        self.pad.set(PadButton::Up, value < 0);
                        self.pad.set(PadButton::Down, value > 0);
                    }
                    _ => {}
                }
            }
            _ => {}
        }
    }

    fn drain(&mut self) -> bool {
        let mut buf = [0u8; EVENT_SIZE * 64];
        loop {
            match self.file.read(&mut buf) {
                Ok(0) => return false,
                Ok(n) => {
                    for ev in buf[..n].as_chunks::<EVENT_SIZE>().0 {
                        let (kind, code, value) = parse_event(ev);
                        self.apply(kind, code, value);
                    }
                }
                Err(e) if e.kind() == ErrorKind::WouldBlock => return true,
                Err(e) if e.kind() == ErrorKind::Interrupted => {}
                Err(_) => return false,
            }
        }
    }
}

// [INP-22]
fn parse_event(ev: &[u8]) -> (u16, u16, i32) {
    let at = EVENT_SIZE - 8;
    let u16_at = |i: usize| u16::from_ne_bytes([ev[i], ev[i + 1]]);
    let value = i32::from_ne_bytes([ev[at + 4], ev[at + 5], ev[at + 6], ev[at + 7]]);
    (u16_at(at), u16_at(at + 2), value)
}

// [INP-23]
pub struct Reader {
    devices: HashMap<PathBuf, Device>,
    denied: bool,
    found: bool,
    scanned: Option<Instant>,
}

impl Reader {
    pub fn new() -> Self {
        Self {
            devices: HashMap::new(),
            denied: false,
            found: false,
            scanned: None,
        }
    }

    fn scan(&mut self) {
        self.scanned = Some(Instant::now());
        let Ok(entries) = fs::read_dir("/dev/input") else {
            return;
        };
        let (mut denied, mut found) = (false, false);
        for entry in entries.flatten() {
            let path = entry.path();
            let name = entry.file_name();
            let Some(name) = name.to_str().filter(|n| n.starts_with("event")) else {
                continue;
            };
            let Some(kind) = classify(&Path::new("/sys/class/input").join(name)) else {
                continue;
            };
            found = true;
            if self.devices.contains_key(&path) {
                continue;
            }
            match OpenOptions::new()
                .read(true)
                .custom_flags(O_NONBLOCK)
                .open(&path)
            {
                Ok(file) => {
                    self.devices.insert(
                        path,
                        Device {
                            file,
                            kind,
                            keys: HashSet::new(),
                            mouse: HashSet::new(),
                            pad: PadState::default(),
                            axes: HashMap::new(),
                        },
                    );
                }
                Err(e) if e.kind() == ErrorKind::PermissionDenied => denied = true,
                Err(_) => {}
            }
        }
        self.denied = denied && self.devices.is_empty();
        self.found = found;
    }

    pub fn poll(&mut self) -> InputSnapshot {
        if self.scanned.is_none_or(|t| t.elapsed() >= RESCAN) {
            self.scan();
        }
        self.devices.retain(|_, d| d.drain());
        let mut s = InputSnapshot::default();
        for d in self.devices.values() {
            for k in &d.keys {
                s.set_key(*k, true);
            }
            for b in &d.mouse {
                s.set_mouse(*b, true);
            }
            if matches!(d.kind, Kind::Pad { .. }) && s.pad.is_none() {
                s.pad = Some(d.pad.quantized());
            }
        }
        s
    }

    // [INP-24]
    pub fn problem(&self) -> Option<String> {
        if self.denied {
            Some(
                "Accès aux touches refusé : sudo usermod -aG input $USER, puis reconnectez-vous"
                    .to_owned(),
            )
        } else if !self.found && self.scanned.is_some() {
            Some("Aucun clavier, souris ou manette trouvé dans /dev/input".to_owned())
        } else {
            None
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bits_des_capacites() {
        let keys = "ffff 0 0 0 4000000000000000 0";
        assert!(!has_bit(keys, 1));
        let kb = "0 0 0 fffffffffffffffe";
        assert!(has_bit(kb, KEY_A));
        assert!(!has_bit(kb, BTN_LEFT));
        let mouse = "1f0000 0 0 0 0";
        assert!(has_bit(mouse, BTN_LEFT));
        assert!(!has_bit(mouse, KEY_A));
        let pad = "7fdb000000000000 0 0 0 0";
        assert!(has_bit(pad, BTN_SOUTH));
        assert!(!has_bit("", KEY_A));
        assert!(!has_bit("zz", 3));
    }

    #[test]
    fn evenement_brut() {
        let mut ev = vec![0u8; EVENT_SIZE];
        let at = EVENT_SIZE - 8;
        ev[at..at + 2].copy_from_slice(&EV_KEY.to_ne_bytes());
        ev[at + 2..at + 4].copy_from_slice(&30u16.to_ne_bytes());
        ev[at + 4..at + 8].copy_from_slice(&1i32.to_ne_bytes());
        assert_eq!(parse_event(&ev), (EV_KEY, 30, 1));
        assert_eq!(map_key(30), Some(Key::A));
        assert_eq!(map_key(16), Some(Key::Q));
        assert_eq!(map_key(240), None);
    }

    #[test]
    fn manettes_et_axes() {
        assert_eq!(map_pad(0x133, true), Some(PadButton::West));
        assert_eq!(map_pad(0x133, false), Some(PadButton::North));
        let mut stick = Axis::default();
        assert!((stick.stick(128) - 0.0).abs() < 0.01);
        assert!((stick.stick(255) - 1.0).abs() < 0.01);
        assert!((stick.stick(-32768) + 1.0).abs() < 0.01);
        assert!((stick.stick(0) - 0.0).abs() < 0.01);
        let mut trig = Axis::default();
        assert!((trig.trigger(255) - 1.0).abs() < 0.01);
        assert!((trig.trigger(1023) - 1.0).abs() < 0.01);
        assert!((trig.trigger(511) - 0.5).abs() < 0.01);
    }
}
