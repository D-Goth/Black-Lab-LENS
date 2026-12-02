macro_rules! keys {
    ($($name:ident),* $(,)?) => {
        // [INP-01]
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
        pub enum Key {
            $($name),*
        }

        impl Key {
            pub const ALL: &'static [Key] = &[$(Key::$name),*];

            pub fn id(self) -> &'static str {
                match self {
                    $(Key::$name => stringify!($name)),*
                }
            }
        }
    };
}

keys!(
    Escape,
    F1,
    F2,
    F3,
    F4,
    F5,
    F6,
    F7,
    F8,
    F9,
    F10,
    F11,
    F12,
    Grave,
    Digit1,
    Digit2,
    Digit3,
    Digit4,
    Digit5,
    Digit6,
    Digit7,
    Digit8,
    Digit9,
    Digit0,
    Minus,
    Equal,
    Backspace,
    Tab,
    Q,
    W,
    E,
    R,
    T,
    Y,
    U,
    I,
    O,
    P,
    LeftBracket,
    RightBracket,
    Enter,
    CapsLock,
    A,
    S,
    D,
    F,
    G,
    H,
    J,
    K,
    L,
    Semicolon,
    Apostrophe,
    BackSlash,
    LShift,
    Z,
    X,
    C,
    V,
    B,
    N,
    M,
    Comma,
    Dot,
    Slash,
    RShift,
    LControl,
    LMeta,
    LAlt,
    Space,
    RAlt,
    RMeta,
    RControl,
    Insert,
    Home,
    PageUp,
    Delete,
    End,
    PageDown,
    Up,
    Down,
    Left,
    Right,
    NumpadDivide,
    NumpadMultiply,
    NumpadSubtract,
    Numpad7,
    Numpad8,
    Numpad9,
    NumpadAdd,
    Numpad4,
    Numpad5,
    Numpad6,
    Numpad1,
    Numpad2,
    Numpad3,
    Numpad0,
    NumpadDecimal,
);

impl Key {
    pub fn from_id(id: &str) -> Option<Self> {
        Self::ALL.iter().copied().find(|k| k.id() == id)
    }

    fn bit(self) -> u128 {
        1 << (self as u32)
    }
}

// [INP-02]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum MouseButton {
    Left,
    Middle,
    Right,
    Back,
    Forward,
}

impl MouseButton {
    pub const ALL: [MouseButton; 5] = [
        MouseButton::Left,
        MouseButton::Middle,
        MouseButton::Right,
        MouseButton::Back,
        MouseButton::Forward,
    ];

    fn bit(self) -> u8 {
        1 << (self as u8)
    }

    pub fn id(self) -> &'static str {
        match self {
            Self::Left => "MouseLeft",
            Self::Middle => "MouseMiddle",
            Self::Right => "MouseRight",
            Self::Back => "MouseBack",
            Self::Forward => "MouseForward",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Left => "Clic gauche",
            Self::Middle => "Molette",
            Self::Right => "Clic droit",
            Self::Back => "Précédent",
            Self::Forward => "Suivant",
        }
    }

    pub fn from_id(id: &str) -> Option<Self> {
        Self::ALL.iter().copied().find(|b| b.id() == id)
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
    LeftTrigger,
    RightTrigger,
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
    pub const ALL: [PadButton; 16] = [
        PadButton::South,
        PadButton::East,
        PadButton::West,
        PadButton::North,
        PadButton::LeftBumper,
        PadButton::RightBumper,
        PadButton::LeftTrigger,
        PadButton::RightTrigger,
        PadButton::Select,
        PadButton::Start,
        PadButton::LeftStick,
        PadButton::RightStick,
        PadButton::Up,
        PadButton::Down,
        PadButton::Left,
        PadButton::Right,
    ];

    fn bit(self) -> u16 {
        1 << (self as u16)
    }

    pub fn id(self) -> &'static str {
        match self {
            Self::South => "PadSouth",
            Self::East => "PadEast",
            Self::West => "PadWest",
            Self::North => "PadNorth",
            Self::LeftBumper => "PadLeftBumper",
            Self::RightBumper => "PadRightBumper",
            Self::LeftTrigger => "PadLeftTrigger",
            Self::RightTrigger => "PadRightTrigger",
            Self::Select => "PadSelect",
            Self::Start => "PadStart",
            Self::LeftStick => "PadLeftStick",
            Self::RightStick => "PadRightStick",
            Self::Up => "PadUp",
            Self::Down => "PadDown",
            Self::Left => "PadLeft",
            Self::Right => "PadRight",
        }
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
    keys: u128,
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn etat_seulement() {
        let mut s = InputSnapshot::default();
        s.set_key(Key::Z, true);
        s.set_key(Key::NumpadDecimal, true);
        s.set_key(Key::Z, false);
        assert!(!s.key(Key::Z));
        assert!(s.key(Key::NumpadDecimal));
        s.set_mouse(MouseButton::Right, true);
        assert!(s.mouse(MouseButton::Right));
        assert!(!s.mouse(MouseButton::Left));
        assert!(Key::ALL.len() <= 128);
    }

    #[test]
    fn identifiants() {
        assert_eq!(Key::from_id("LShift"), Some(Key::LShift));
        assert_eq!(Key::from_id("Inconnu"), None);
        assert_eq!(MouseButton::from_id("MouseBack"), Some(MouseButton::Back));
        for k in Key::ALL {
            assert_eq!(Key::from_id(k.id()), Some(*k));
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
