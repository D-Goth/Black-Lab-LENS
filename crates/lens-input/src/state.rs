// [INP-01]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Key {
    Escape,
    Digit1,
    Digit2,
    Digit3,
    Digit4,
    Digit5,
    Tab,
    CapsLock,
    Shift,
    Control,
    Alt,
    Space,
    A,
    B,
    C,
    D,
    E,
    F,
    G,
    Q,
    R,
    S,
    T,
    V,
    W,
    X,
    Z,
}

impl Key {
    pub const ALL: [Key; 27] = [
        Key::Escape,
        Key::Digit1,
        Key::Digit2,
        Key::Digit3,
        Key::Digit4,
        Key::Digit5,
        Key::Tab,
        Key::CapsLock,
        Key::Shift,
        Key::Control,
        Key::Alt,
        Key::Space,
        Key::A,
        Key::B,
        Key::C,
        Key::D,
        Key::E,
        Key::F,
        Key::G,
        Key::Q,
        Key::R,
        Key::S,
        Key::T,
        Key::V,
        Key::W,
        Key::X,
        Key::Z,
    ];

    fn bit(self) -> u64 {
        1 << (self as u32)
    }

    pub fn label(self) -> &'static str {
        match self {
            Key::Escape => "Échap",
            Key::Digit1 => "1",
            Key::Digit2 => "2",
            Key::Digit3 => "3",
            Key::Digit4 => "4",
            Key::Digit5 => "5",
            Key::Tab => "Tab",
            Key::CapsLock => "Verr",
            Key::Shift => "Maj",
            Key::Control => "Ctrl",
            Key::Alt => "Alt",
            Key::Space => "Espace",
            Key::A => "A",
            Key::B => "B",
            Key::C => "C",
            Key::D => "D",
            Key::E => "E",
            Key::F => "F",
            Key::G => "G",
            Key::Q => "Q",
            Key::R => "R",
            Key::S => "S",
            Key::T => "T",
            Key::V => "V",
            Key::W => "W",
            Key::X => "X",
            Key::Z => "Z",
        }
    }
}

// [INP-02]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MouseButton {
    Left,
    Middle,
    Right,
    Back,
    Forward,
}

impl MouseButton {
    fn bit(self) -> u8 {
        1 << (self as u8)
    }
}

// [INP-03]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PadButton {
    South,
    East,
    West,
    North,
    LeftBumper,
    RightBumper,
    Select,
    Start,
    LeftStick,
    RightStick,
    Up,
    Down,
    Left,
    Right,
}

impl PadButton {
    fn bit(self) -> u16 {
        1 << (self as u16)
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct PadState {
    buttons: u16,
    pub left: (f32, f32),
    pub right: (f32, f32),
    pub left_trigger: f32,
    pub right_trigger: f32,
}

impl PadState {
    pub fn set(&mut self, button: PadButton, down: bool) {
        if down {
            self.buttons |= button.bit();
        } else {
            self.buttons &= !button.bit();
        }
    }

    pub fn pressed(&self, button: PadButton) -> bool {
        self.buttons & button.bit() != 0
    }

    pub fn quantized(mut self) -> Self {
        let q = |v: f32| (v.clamp(-1.0, 1.0) * 20.0).round() / 20.0;
        self.left = (q(self.left.0), q(self.left.1));
        self.right = (q(self.right.0), q(self.right.1));
        self.left_trigger = q(self.left_trigger).max(0.0);
        self.right_trigger = q(self.right_trigger).max(0.0);
        self
    }
}

// [INP-04]
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct InputSnapshot {
    keys: u64,
    mouse: u8,
    pub pad: Option<PadState>,
}

impl InputSnapshot {
    pub fn set_key(&mut self, key: Key, down: bool) {
        if down {
            self.keys |= key.bit();
        } else {
            self.keys &= !key.bit();
        }
    }

    pub fn key(&self, key: Key) -> bool {
        self.keys & key.bit() != 0
    }

    pub fn set_mouse(&mut self, button: MouseButton, down: bool) {
        if down {
            self.mouse |= button.bit();
        } else {
            self.mouse &= !button.bit();
        }
    }

    pub fn mouse(&self, button: MouseButton) -> bool {
        self.mouse & button.bit() != 0
    }
}

// [INP-05]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Layout {
    Azerty,
    Qwerty,
    Pad,
}

impl Layout {
    pub fn parse(style: &str) -> Self {
        match style {
            "qwerty" => Self::Qwerty,
            "manette" => Self::Pad,
            _ => Self::Azerty,
        }
    }

    pub fn rows(self) -> [&'static [Key]; 5] {
        use Key::*;
        match self {
            Self::Azerty | Self::Pad => [
                &[Escape, Digit1, Digit2, Digit3, Digit4, Digit5],
                &[Tab, A, Z, E, R, T],
                &[CapsLock, Q, S, D, F, G],
                &[Shift, W, X, C, V, B],
                &[Control, Alt, Space],
            ],
            Self::Qwerty => [
                &[Escape, Digit1, Digit2, Digit3, Digit4, Digit5],
                &[Tab, Q, W, E, R, T],
                &[CapsLock, A, S, D, F, G],
                &[Shift, Z, X, C, V, B],
                &[Control, Alt, Space],
            ],
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn etat_seulement() {
        let mut s = InputSnapshot::default();
        s.set_key(Key::Z, true);
        s.set_key(Key::Space, true);
        s.set_key(Key::Z, false);
        assert!(!s.key(Key::Z));
        assert!(s.key(Key::Space));
        s.set_mouse(MouseButton::Right, true);
        assert!(s.mouse(MouseButton::Right));
        assert!(!s.mouse(MouseButton::Left));
        assert_eq!(Key::ALL.len(), 27);
        assert!((Key::Z as u32) < 64);
    }

    #[test]
    fn dispositions() {
        assert_eq!(Layout::parse("qwerty").rows()[1][1], Key::Q);
        assert_eq!(Layout::parse("").rows()[1][1], Key::A);
        for layout in [Layout::Azerty, Layout::Qwerty] {
            let n: usize = layout.rows().iter().map(|r| r.len()).sum();
            assert_eq!(n, 27);
        }
    }

    #[test]
    fn manette_arrondie() {
        let mut p = PadState::default();
        p.set(PadButton::South, true);
        p.left = (0.513, -1.4);
        p.left_trigger = -0.2;
        let q = p.quantized();
        assert!(q.pressed(PadButton::South));
        assert_eq!(q.left, (0.5, -1.0));
        assert_eq!(q.left_trigger, 0.0);
    }
}
