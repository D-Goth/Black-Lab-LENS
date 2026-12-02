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
                while !inner.stop.load(Ordering::Relaxed) {
                    let now = reader.poll();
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
            Keycode::Escape => Key::Escape,
            Keycode::Key1 => Key::Digit1,
            Keycode::Key2 => Key::Digit2,
            Keycode::Key3 => Key::Digit3,
            Keycode::Key4 => Key::Digit4,
            Keycode::Key5 => Key::Digit5,
            Keycode::Tab => Key::Tab,
            Keycode::CapsLock => Key::CapsLock,
            Keycode::LShift | Keycode::RShift => Key::Shift,
            Keycode::LControl | Keycode::RControl => Key::Control,
            Keycode::LAlt | Keycode::RAlt => Key::Alt,
            Keycode::Space => Key::Space,
            Keycode::A => Key::A,
            Keycode::B => Key::B,
            Keycode::C => Key::C,
            Keycode::D => Key::D,
            Keycode::E => Key::E,
            Keycode::F => Key::F,
            Keycode::G => Key::G,
            Keycode::Q => Key::Q,
            Keycode::R => Key::R,
            Keycode::S => Key::S,
            Keycode::T => Key::T,
            Keycode::V => Key::V,
            Keycode::W => Key::W,
            Keycode::X => Key::X,
            Keycode::Z => Key::Z,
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
        Some(p.quantized())
    }
}

#[cfg(not(windows))]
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
    }
}
