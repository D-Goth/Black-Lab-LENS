use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};
use std::time::Duration;

use crate::state::InputSnapshot;

const POLL: Duration = Duration::from_millis(15);

#[derive(Default)]
struct Shared {
    stop: AtomicBool,
    version: AtomicU64,
    snapshot: Mutex<InputSnapshot>,
    problem: Mutex<Option<String>>,
}

// [INP-06]
pub struct InputListener {
    shared: Arc<Shared>,
    worker: Option<JoinHandle<()>>,
}

impl InputListener {
    pub fn supported() -> bool {
        platform::SUPPORTED
    }

    pub fn start() -> Option<Self> {
        if !platform::SUPPORTED {
            return None;
        }
        let shared = Arc::new(Shared::default());
        let inner = shared.clone();
        let worker = thread::Builder::new()
            .name("lens-input".to_owned())
            .spawn(move || {
                let mut reader = platform::Reader::new();
                let mut last = InputSnapshot::default();
                let mut last_problem: Option<String> = None;
                while !inner.stop.load(Ordering::Relaxed) {
                    let now = reader.poll();
                    let problem = reader.problem();
                    if problem != last_problem {
                        if let Ok(mut p) = inner.problem.lock() {
                            p.clone_from(&problem);
                        }
                        inner.version.fetch_add(1, Ordering::Relaxed);
                        last_problem = problem;
                    }
                    if now != last {
                        if let Ok(mut s) = inner.snapshot.lock() {
                            *s = now;
                        }
                        inner.version.fetch_add(1, Ordering::Relaxed);
                        last = now;
                    }
                    thread::sleep(POLL);
                }
            })
            .ok()?;
        Some(Self {
            shared,
            worker: Some(worker),
        })
    }

    // [INP-17]
    pub fn problem(&self) -> Option<String> {
        self.shared.problem.lock().ok().and_then(|p| p.clone())
    }

    pub fn snapshot(&self) -> (u64, InputSnapshot) {
        let snap = self.shared.snapshot.lock().map(|s| *s).unwrap_or_default();
        (self.shared.version.load(Ordering::Relaxed), snap)
    }
}

impl Drop for InputListener {
    fn drop(&mut self) {
        self.shared.stop.store(true, Ordering::Relaxed);
        if let Some(w) = self.worker.take() {
            let _ = w.join();
        }
    }
}

#[cfg(windows)]
mod platform {
    use device_query::{DeviceQuery, DeviceState, Keycode};
    use gilrs::{Axis, Button, Gilrs};

    use crate::state::{InputSnapshot, Key, MouseButton, PadButton, PadState};

    pub const SUPPORTED: bool = true;

    // [INP-07]
    pub fn map_key(code: &Keycode) -> Option<Key> {
        Some(match code {
            Keycode::Key0 => Key::Digit0,
            Keycode::Key1 => Key::Digit1,
            Keycode::Key2 => Key::Digit2,
            Keycode::Key3 => Key::Digit3,
            Keycode::Key4 => Key::Digit4,
            Keycode::Key5 => Key::Digit5,
            Keycode::Key6 => Key::Digit6,
            Keycode::Key7 => Key::Digit7,
            Keycode::Key8 => Key::Digit8,
            Keycode::Key9 => Key::Digit9,
            Keycode::Escape => Key::Escape,
            Keycode::F1 => Key::F1,
            Keycode::F2 => Key::F2,
            Keycode::F3 => Key::F3,
            Keycode::F4 => Key::F4,
            Keycode::F5 => Key::F5,
            Keycode::F6 => Key::F6,
            Keycode::F7 => Key::F7,
            Keycode::F8 => Key::F8,
            Keycode::F9 => Key::F9,
            Keycode::F10 => Key::F10,
            Keycode::F11 => Key::F11,
            Keycode::F12 => Key::F12,
            Keycode::Grave => Key::Grave,
            Keycode::Minus => Key::Minus,
            Keycode::Equal => Key::Equal,
            Keycode::Backspace => Key::Backspace,
            Keycode::Tab => Key::Tab,
            Keycode::Q => Key::Q,
            Keycode::W => Key::W,
            Keycode::E => Key::E,
            Keycode::R => Key::R,
            Keycode::T => Key::T,
            Keycode::Y => Key::Y,
            Keycode::U => Key::U,
            Keycode::I => Key::I,
            Keycode::O => Key::O,
            Keycode::P => Key::P,
            Keycode::LeftBracket => Key::LeftBracket,
            Keycode::RightBracket => Key::RightBracket,
            Keycode::Enter => Key::Enter,
            Keycode::CapsLock => Key::CapsLock,
            Keycode::A => Key::A,
            Keycode::S => Key::S,
            Keycode::D => Key::D,
            Keycode::F => Key::F,
            Keycode::G => Key::G,
            Keycode::H => Key::H,
            Keycode::J => Key::J,
            Keycode::K => Key::K,
            Keycode::L => Key::L,
            Keycode::Semicolon => Key::Semicolon,
            Keycode::Apostrophe => Key::Apostrophe,
            Keycode::BackSlash => Key::BackSlash,
            Keycode::LShift => Key::LShift,
            Keycode::Z => Key::Z,
            Keycode::X => Key::X,
            Keycode::C => Key::C,
            Keycode::V => Key::V,
            Keycode::B => Key::B,
            Keycode::N => Key::N,
            Keycode::M => Key::M,
            Keycode::Comma => Key::Comma,
            Keycode::Dot => Key::Dot,
            Keycode::Slash => Key::Slash,
            Keycode::RShift => Key::RShift,
            Keycode::LControl => Key::LControl,
            Keycode::LMeta => Key::LMeta,
            Keycode::LAlt => Key::LAlt,
            Keycode::Space => Key::Space,
            Keycode::RAlt => Key::RAlt,
            Keycode::RMeta => Key::RMeta,
            Keycode::RControl => Key::RControl,
            Keycode::Insert => Key::Insert,
            Keycode::Home => Key::Home,
            Keycode::PageUp => Key::PageUp,
            Keycode::Delete => Key::Delete,
            Keycode::End => Key::End,
            Keycode::PageDown => Key::PageDown,
            Keycode::Up => Key::Up,
            Keycode::Down => Key::Down,
            Keycode::Left => Key::Left,
            Keycode::Right => Key::Right,
            Keycode::NumpadDivide => Key::NumpadDivide,
            Keycode::NumpadMultiply => Key::NumpadMultiply,
            Keycode::NumpadSubtract => Key::NumpadSubtract,
            Keycode::Numpad7 => Key::Numpad7,
            Keycode::Numpad8 => Key::Numpad8,
            Keycode::Numpad9 => Key::Numpad9,
            Keycode::NumpadAdd => Key::NumpadAdd,
            Keycode::Numpad4 => Key::Numpad4,
            Keycode::Numpad5 => Key::Numpad5,
            Keycode::Numpad6 => Key::Numpad6,
            Keycode::Numpad1 => Key::Numpad1,
            Keycode::Numpad2 => Key::Numpad2,
            Keycode::Numpad3 => Key::Numpad3,
            Keycode::Numpad0 => Key::Numpad0,
            Keycode::NumpadDecimal => Key::NumpadDecimal,
            _ => return None,
        })
    }

    pub struct Reader {
        device: DeviceState,
        pads: Option<Gilrs>,
    }

    impl Reader {
        pub fn new() -> Self {
            Self {
                device: DeviceState::new(),
                pads: Gilrs::new().ok(),
            }
        }

        pub fn poll(&mut self) -> InputSnapshot {
            let mut s = InputSnapshot::default();
            for code in self.device.get_keys() {
                if let Some(key) = map_key(&code) {
                    s.set_key(key, true);
                }
            }
            let mouse = self.device.get_mouse();
            let pressed = |i: usize| mouse.button_pressed.get(i).copied().unwrap_or(false);
            s.set_mouse(MouseButton::Left, pressed(1));
            s.set_mouse(MouseButton::Right, pressed(2));
            s.set_mouse(MouseButton::Middle, pressed(3));
            s.set_mouse(MouseButton::Back, pressed(4));
            s.set_mouse(MouseButton::Forward, pressed(5));
            s.pad = self.pads.as_mut().and_then(read_pad);
            s
        }

        pub fn problem(&self) -> Option<String> {
            None
        }
    }

    // [INP-08]
    fn read_pad(gilrs: &mut Gilrs) -> Option<PadState> {
        while gilrs.next_event().is_some() {}
        let (_, pad) = gilrs.gamepads().find(|(_, g)| g.is_connected())?;
        let mut p = PadState::default();
        for (button, ours) in [
            (Button::South, PadButton::South),
            (Button::East, PadButton::East),
            (Button::West, PadButton::West),
            (Button::North, PadButton::North),
            (Button::LeftTrigger, PadButton::LeftBumper),
            (Button::RightTrigger, PadButton::RightBumper),
            (Button::Select, PadButton::Select),
            (Button::Start, PadButton::Start),
            (Button::LeftThumb, PadButton::LeftStick),
            (Button::RightThumb, PadButton::RightStick),
            (Button::DPadUp, PadButton::Up),
            (Button::DPadDown, PadButton::Down),
            (Button::DPadLeft, PadButton::Left),
            (Button::DPadRight, PadButton::Right),
        ] {
            p.set(ours, pad.is_pressed(button));
        }
        p.left = (pad.value(Axis::LeftStickX), pad.value(Axis::LeftStickY));
        p.right = (pad.value(Axis::RightStickX), pad.value(Axis::RightStickY));
        let trigger = |b: Button| pad.button_data(b).map(|d| d.value()).unwrap_or(0.0);
        p.left_trigger = trigger(Button::LeftTrigger2);
        p.right_trigger = trigger(Button::RightTrigger2);
        p.set(PadButton::LeftTrigger, p.left_trigger > 0.5);
        p.set(PadButton::RightTrigger, p.right_trigger > 0.5);
        Some(p.quantized())
    }
}

#[cfg(target_os = "linux")]
#[path = "evdev.rs"]
mod platform;

#[cfg(not(any(windows, target_os = "linux")))]
mod platform {
    use crate::state::InputSnapshot;

    pub const SUPPORTED: bool = false;

    pub struct Reader;

    impl Reader {
        pub fn new() -> Self {
            Self
        }

        pub fn poll(&mut self) -> InputSnapshot {
            InputSnapshot::default()
        }

        pub fn problem(&self) -> Option<String> {
            None
        }
    }
}
