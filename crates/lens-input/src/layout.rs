use crate::state::{Key, MouseButton, PadButton};

// [INP-05]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Format {
    Arpg,
    Moba,
    Mmo,
    Full,
    Mouse,
    Pad,
}

impl Format {
    pub fn parse(s: &str) -> Self {
        match s {
            "moba" => Self::Moba,
            "mmo" => Self::Mmo,
            "full" => Self::Full,
            "mouse" => Self::Mouse,
            "pad" | "manette" => Self::Pad,
            _ => Self::Arpg,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Layout {
    Azerty,
    Qwerty,
}

impl Layout {
    pub fn parse(s: &str) -> Self {
        if s == "qwerty" {
            Self::Qwerty
        } else {
            Self::Azerty
        }
    }
}

// [INP-09]
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Cap {
    pub key: Option<Key>,
    pub label: &'static str,
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

type Seq = &'static [(Option<Key>, &'static str)];

const fn k(key: Key, label: &'static str) -> (Option<Key>, &'static str) {
    (Some(key), label)
}

const AZ_GRAVE: (Option<Key>, &str) = k(Key::Apostrophe, "²");
const QW_GRAVE: (Option<Key>, &str) = k(Key::Grave, "`");

const AZ_NUM: Seq = &[
    k(Key::Digit1, "1"),
    k(Key::Digit2, "2"),
    k(Key::Digit3, "3"),
    k(Key::Digit4, "4"),
    k(Key::Digit5, "5"),
    k(Key::Digit6, "6"),
    k(Key::Digit7, "7"),
    k(Key::Digit8, "8"),
    k(Key::Digit9, "9"),
    k(Key::Digit0, "0"),
    k(Key::LeftBracket, ")"),
    k(Key::Equal, "="),
];
const QW_NUM: Seq = &[
    k(Key::Digit1, "1"),
    k(Key::Digit2, "2"),
    k(Key::Digit3, "3"),
    k(Key::Digit4, "4"),
    k(Key::Digit5, "5"),
    k(Key::Digit6, "6"),
    k(Key::Digit7, "7"),
    k(Key::Digit8, "8"),
    k(Key::Digit9, "9"),
    k(Key::Digit0, "0"),
    k(Key::Minus, "-"),
    k(Key::Equal, "="),
];
const AZ_TOP: Seq = &[
    k(Key::A, "A"),
    k(Key::Z, "Z"),
    k(Key::E, "E"),
    k(Key::R, "R"),
    k(Key::T, "T"),
    k(Key::Y, "Y"),
    k(Key::U, "U"),
    k(Key::I, "I"),
    k(Key::O, "O"),
    k(Key::P, "P"),
    k(Key::RightBracket, "^"),
    k(Key::Semicolon, "$"),
];
const QW_TOP: Seq = &[
    k(Key::Q, "Q"),
    k(Key::W, "W"),
    k(Key::E, "E"),
    k(Key::R, "R"),
    k(Key::T, "T"),
    k(Key::Y, "Y"),
    k(Key::U, "U"),
    k(Key::I, "I"),
    k(Key::O, "O"),
    k(Key::P, "P"),
    k(Key::LeftBracket, "["),
    k(Key::RightBracket, "]"),
];
const AZ_HOME: Seq = &[
    k(Key::Q, "Q"),
    k(Key::S, "S"),
    k(Key::D, "D"),
    k(Key::F, "F"),
    k(Key::G, "G"),
    k(Key::H, "H"),
    k(Key::J, "J"),
    k(Key::K, "K"),
    k(Key::L, "L"),
    k(Key::M, "M"),
    k(Key::Grave, "ù"),
    k(Key::BackSlash, "*"),
];
const QW_HOME: Seq = &[
    k(Key::A, "A"),
    k(Key::S, "S"),
    k(Key::D, "D"),
    k(Key::F, "F"),
    k(Key::G, "G"),
    k(Key::H, "H"),
    k(Key::J, "J"),
    k(Key::K, "K"),
    k(Key::L, "L"),
    k(Key::Semicolon, ";"),
    k(Key::Apostrophe, "'"),
];
const AZ_LOW: Seq = &[
    k(Key::W, "W"),
    k(Key::X, "X"),
    k(Key::C, "C"),
    k(Key::V, "V"),
    k(Key::B, "B"),
    k(Key::N, "N"),
    k(Key::Comma, ","),
    k(Key::Dot, ";"),
    k(Key::Slash, ":"),
    (None, "!"),
];
const QW_LOW: Seq = &[
    k(Key::Z, "Z"),
    k(Key::X, "X"),
    k(Key::C, "C"),
    k(Key::V, "V"),
    k(Key::B, "B"),
    k(Key::N, "N"),
    k(Key::M, "M"),
    k(Key::Comma, ","),
    k(Key::Dot, "."),
    k(Key::Slash, "/"),
];

struct Builder {
    caps: Vec<Cap>,
}

impl Builder {
    fn put(&mut self, key: Option<Key>, label: &'static str, x: f32, y: f32, w: f32, h: f32) {
        self.caps.push(Cap {
            key,
            label,
            x,
            y,
            w,
            h,
        });
    }

    fn row(&mut self, x: f32, y: f32, items: &[(Option<Key>, &'static str, f32)]) -> f32 {
        let mut x = x;
        for (key, label, w) in items {
            self.put(*key, label, x, y, *w, 1.0);
            x += w;
        }
        x
    }

    fn seq(&mut self, x: f32, y: f32, seq: &[(Option<Key>, &'static str)]) -> f32 {
        let mut x = x;
        for (key, label) in seq {
            self.put(*key, label, x, y, 1.0, 1.0);
            x += 1.0;
        }
        x
    }
}

fn rows(layout: Layout) -> [Seq; 4] {
    match layout {
        Layout::Azerty => [AZ_NUM, AZ_TOP, AZ_HOME, AZ_LOW],
        Layout::Qwerty => [QW_NUM, QW_TOP, QW_HOME, QW_LOW],
    }
}

// [INP-10]
fn compact(layout: Layout, counts: [usize; 4]) -> Vec<Cap> {
    let [num, top, home, low] = rows(layout);
    let mut b = Builder { caps: Vec::new() };
    let mut widest: f32 = 0.0;
    let x = b.row(0.0, 0.0, &[(Some(Key::Escape), "Échap", 1.0)]);
    widest = widest.max(b.seq(x, 0.0, &num[..counts[0].min(num.len())]));
    let x = b.row(0.0, 1.0, &[(Some(Key::Tab), "Tab", 1.5)]);
    widest = widest.max(b.seq(x, 1.0, &top[..counts[1].min(top.len())]));
    let x = b.row(0.0, 2.0, &[(Some(Key::CapsLock), "Verr", 1.75)]);
    widest = widest.max(b.seq(x, 2.0, &home[..counts[2].min(home.len())]));
    let x = b.row(0.0, 3.0, &[(Some(Key::LShift), "Maj", 2.25)]);
    widest = widest.max(b.seq(x, 3.0, &low[..counts[3].min(low.len())]));
    let space = (widest - 2.5).max(3.0);
    b.row(
        0.0,
        4.0,
        &[
            (Some(Key::LControl), "Ctrl", 1.25),
            (Some(Key::LAlt), "Alt", 1.25),
            (Some(Key::Space), "Espace", space),
        ],
    );
    b.caps
}

// [INP-14]
fn main_block(b: &mut Builder, layout: Layout, y: f32, escape_corner: bool) {
    let [num, top, home, low] = rows(layout);
    let corner = match (escape_corner, layout) {
        (true, _) => (Some(Key::Escape), "Échap"),
        (false, Layout::Azerty) => AZ_GRAVE,
        (false, Layout::Qwerty) => QW_GRAVE,
    };
    let x = b.seq(0.0, y, &[corner]);
    let x = b.seq(x, y, num);
    b.put(Some(Key::Backspace), "⌫", x, y, 2.0, 1.0);
    let x = b.row(0.0, y + 1.0, &[(Some(Key::Tab), "Tab", 1.5)]);
    b.seq(x, y + 1.0, top);
    let x = b.row(0.0, y + 2.0, &[(Some(Key::CapsLock), "Verr", 1.75)]);
    let x2 = b.seq(x, y + 2.0, home);
    match layout {
        Layout::Azerty => {
            b.put(Some(Key::Enter), "Entrée", 13.5, y + 1.0, 1.5, 1.0);
            b.put(Some(Key::Enter), "", x2, y + 2.0, 15.0 - x2, 1.0);
            let x = b.row(
                0.0,
                y + 3.0,
                &[(Some(Key::LShift), "Maj", 1.25), (None, "<", 1.0)],
            );
            let x = b.seq(x, y + 3.0, low);
            b.put(Some(Key::RShift), "Maj", x, y + 3.0, 15.0 - x, 1.0);
        }
        Layout::Qwerty => {
            b.put(Some(Key::BackSlash), "\\", 13.5, y + 1.0, 1.5, 1.0);
            b.put(Some(Key::Enter), "Enter", x2, y + 2.0, 15.0 - x2, 1.0);
            let x = b.row(0.0, y + 3.0, &[(Some(Key::LShift), "Shift", 2.25)]);
            let x = b.seq(x, y + 3.0, low);
            b.put(Some(Key::RShift), "Shift", x, y + 3.0, 15.0 - x, 1.0);
        }
    }
    let altgr = if layout == Layout::Azerty {
        "Alt Gr"
    } else {
        "Alt"
    };
    let right_meta = if escape_corner {
        (None, "Fn", 1.25)
    } else {
        (Some(Key::RMeta), "Win", 1.25)
    };
    b.row(
        0.0,
        y + 4.0,
        &[
            (Some(Key::LControl), "Ctrl", 1.25),
            (Some(Key::LMeta), "Win", 1.25),
            (Some(Key::LAlt), "Alt", 1.25),
            (Some(Key::Space), "Espace", 6.25),
            (Some(Key::RAlt), altgr, 1.25),
            right_meta,
            (None, "Menu", 1.25),
            (Some(Key::RControl), "Ctrl", 1.25),
        ],
    );
}

// [INP-15]
fn moba(layout: Layout) -> Vec<Cap> {
    let [num, top, home, low] = rows(layout);
    let mut b = Builder { caps: Vec::new() };
    b.seq(0.0, 0.0, &num[..6]);
    b.seq(0.0, 1.0, &top[..4]);
    b.seq(0.0, 2.0, &home[..4]);
    b.seq(0.0, 3.0, &low[..4]);
    b.row(
        0.0,
        4.0,
        &[
            (Some(Key::Tab), "Tab", 1.3),
            (Some(Key::LAlt), "Alt", 1.3),
            (Some(Key::Space), "Espace", 4.0),
        ],
    );
    b.caps
}

fn mmo(layout: Layout) -> Vec<Cap> {
    let mut b = Builder { caps: Vec::new() };
    main_block(&mut b, layout, 0.0, true);
    b.caps
}

// [INP-11]
fn full(layout: Layout) -> Vec<Cap> {
    let mut b = Builder { caps: Vec::new() };
    b.put(Some(Key::Escape), "Échap", 0.0, 0.0, 1.0, 1.0);
    let f = [
        (Key::F1, "F1"),
        (Key::F2, "F2"),
        (Key::F3, "F3"),
        (Key::F4, "F4"),
        (Key::F5, "F5"),
        (Key::F6, "F6"),
        (Key::F7, "F7"),
        (Key::F8, "F8"),
        (Key::F9, "F9"),
        (Key::F10, "F10"),
        (Key::F11, "F11"),
        (Key::F12, "F12"),
    ];
    for (i, (key, label)) in f.into_iter().enumerate() {
        let x = 2.0 + i as f32 + (i / 4) as f32 * 0.5;
        b.put(Some(key), label, x, 0.0, 1.0, 1.0);
    }
    let y = 1.25;
    main_block(&mut b, layout, y, false);
    let nx = 15.25;
    b.row(
        nx,
        0.0,
        &[
            (None, "Impr", 1.0),
            (None, "Défil", 1.0),
            (None, "Pause", 1.0),
        ],
    );
    b.row(
        nx,
        y,
        &[
            (Some(Key::Insert), "Inser", 1.0),
            (Some(Key::Home), "Début", 1.0),
            (Some(Key::PageUp), "Pg↑", 1.0),
        ],
    );
    b.row(
        nx,
        y + 1.0,
        &[
            (Some(Key::Delete), "Suppr", 1.0),
            (Some(Key::End), "Fin", 1.0),
            (Some(Key::PageDown), "Pg↓", 1.0),
        ],
    );
    b.put(Some(Key::Up), "↑", nx + 1.0, y + 3.0, 1.0, 1.0);
    b.row(
        nx,
        y + 4.0,
        &[
            (Some(Key::Left), "←", 1.0),
            (Some(Key::Down), "↓", 1.0),
            (Some(Key::Right), "→", 1.0),
        ],
    );
    let px = 18.5;
    b.row(
        px,
        y,
        &[
            (None, "Num", 1.0),
            (Some(Key::NumpadDivide), "/", 1.0),
            (Some(Key::NumpadMultiply), "*", 1.0),
            (Some(Key::NumpadSubtract), "-", 1.0),
        ],
    );
    b.row(
        px,
        y + 1.0,
        &[
            (Some(Key::Numpad7), "7", 1.0),
            (Some(Key::Numpad8), "8", 1.0),
            (Some(Key::Numpad9), "9", 1.0),
        ],
    );
    b.put(Some(Key::NumpadAdd), "+", px + 3.0, y + 1.0, 1.0, 2.0);
    b.row(
        px,
        y + 2.0,
        &[
            (Some(Key::Numpad4), "4", 1.0),
            (Some(Key::Numpad5), "5", 1.0),
            (Some(Key::Numpad6), "6", 1.0),
        ],
    );
    b.row(
        px,
        y + 3.0,
        &[
            (Some(Key::Numpad1), "1", 1.0),
            (Some(Key::Numpad2), "2", 1.0),
            (Some(Key::Numpad3), "3", 1.0),
        ],
    );
    b.put(None, "Entrée", px + 3.0, y + 3.0, 1.0, 2.0);
    b.row(
        px,
        y + 4.0,
        &[
            (Some(Key::Numpad0), "0", 2.0),
            (Some(Key::NumpadDecimal), ".", 1.0),
        ],
    );
    b.caps
}

// [INP-12]
pub fn caps(format: Format, layout: Layout) -> Vec<Cap> {
    match format {
        Format::Arpg => compact(layout, [5, 5, 5, 5]),
        Format::Moba => moba(layout),
        Format::Mmo => mmo(layout),
        Format::Full => full(layout),
        Format::Mouse | Format::Pad => Vec::new(),
    }
}

pub fn bounds(caps: &[Cap]) -> (f32, f32) {
    caps.iter().fold((0.0f32, 0.0f32), |(w, h), c| {
        (w.max(c.x + c.w), h.max(c.y + c.h))
    })
}

// [INP-13]
pub fn targets(format: Format, layout: Layout, pad: PadStyle) -> Vec<(&'static str, &'static str)> {
    let mut out: Vec<(&'static str, &'static str)> = Vec::new();
    for cap in caps(format, layout) {
        if let Some(key) = cap.key
            && !cap.label.is_empty()
            && !out.iter().any(|(id, _)| *id == key.id())
        {
            out.push((key.id(), cap.label));
        }
    }
    match format {
        Format::Pad => out.extend(PadButton::ALL.iter().map(|b| (b.id(), pad_label(*b, pad)))),
        _ => out.extend(MouseButton::ALL.iter().map(|b| (b.id(), b.label()))),
    }
    out
}

// [INP-16]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PadStyle {
    Xbox,
    PlayStation,
    Switch,
}

impl PadStyle {
    pub fn parse(s: &str) -> Self {
        match s {
            "playstation" => Self::PlayStation,
            "switch" => Self::Switch,
            _ => Self::Xbox,
        }
    }
}

pub fn pad_label(button: PadButton, style: PadStyle) -> &'static str {
    use PadButton as B;
    use PadStyle as S;
    match (button, style) {
        (B::South, S::Xbox) => "A",
        (B::East, S::Xbox) => "B",
        (B::West, S::Xbox) => "X",
        (B::North, S::Xbox) => "Y",
        (B::South, S::PlayStation) => "×",
        (B::East, S::PlayStation) => "○",
        (B::West, S::PlayStation) => "□",
        (B::North, S::PlayStation) => "△",
        (B::South, S::Switch) => "B",
        (B::East, S::Switch) => "A",
        (B::West, S::Switch) => "Y",
        (B::North, S::Switch) => "X",
        (B::LeftBumper, S::Xbox) => "LB",
        (B::RightBumper, S::Xbox) => "RB",
        (B::LeftTrigger, S::Xbox) => "LT",
        (B::RightTrigger, S::Xbox) => "RT",
        (B::LeftBumper, S::PlayStation) => "L1",
        (B::RightBumper, S::PlayStation) => "R1",
        (B::LeftTrigger, S::PlayStation) => "L2",
        (B::RightTrigger, S::PlayStation) => "R2",
        (B::LeftBumper, S::Switch) => "L",
        (B::RightBumper, S::Switch) => "R",
        (B::LeftTrigger, S::Switch) => "ZL",
        (B::RightTrigger, S::Switch) => "ZR",
        (B::Select, S::Xbox) => "□",
        (B::Start, S::Xbox) => "≡",
        (B::Select, S::PlayStation) => "SH",
        (B::Start, S::PlayStation) => "OP",
        (B::Select, S::Switch) => "-",
        (B::Start, S::Switch) => "+",
        (B::LeftStick, S::Xbox) => "LS",
        (B::RightStick, S::Xbox) => "RS",
        (B::LeftStick, S::PlayStation) => "L3",
        (B::RightStick, S::PlayStation) => "R3",
        (B::LeftStick, S::Switch) => "L",
        (B::RightStick, S::Switch) => "R",
        (B::Up, _) => "▲",
        (B::Down, _) => "▼",
        (B::Left, _) => "◀",
        (B::Right, _) => "▶",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formats_et_dispositions() {
        let arpg = caps(Format::Arpg, Layout::Azerty);
        assert_eq!(arpg.len(), 27);
        assert!(arpg.iter().any(|c| c.key == Some(Key::A) && c.y == 1.0));
        let qw = caps(Format::Arpg, Layout::Qwerty);
        assert!(qw.iter().any(|c| c.key == Some(Key::Q) && c.y == 1.0));
        let moba = caps(Format::Moba, Layout::Qwerty);
        assert_eq!(moba.len(), 21);
        assert!(
            moba.iter()
                .any(|c| c.key == Some(Key::Z) && c.y == 3.0 && c.x == 0.0)
        );
        let mmo = caps(Format::Mmo, Layout::Azerty);
        assert_eq!(mmo[0].key, Some(Key::Escape));
        assert_eq!(bounds(&mmo), (15.0, 5.0));
        assert!(caps(Format::Pad, Layout::Azerty).is_empty());
        assert!(caps(Format::Mouse, Layout::Azerty).is_empty());
    }

    #[test]
    fn clavier_entier_aligne() {
        for layout in [Layout::Azerty, Layout::Qwerty] {
            let c = full(layout);
            let (w, h) = bounds(&c);
            assert_eq!((w, h), (22.5, 6.25));
            for row in 0..5 {
                let y = 1.25 + row as f32;
                let right = c
                    .iter()
                    .filter(|k| k.y == y && k.x < 15.0)
                    .map(|k| k.x + k.w)
                    .fold(0.0f32, f32::max);
                assert_eq!(right, 15.0, "{layout:?} ligne {row}");
            }
        }
    }

    #[test]
    fn touches_a_colorer() {
        let t = targets(Format::Arpg, Layout::Azerty, PadStyle::Xbox);
        assert!(t.contains(&("Z", "Z")));
        assert!(t.contains(&("MouseLeft", "Clic gauche")));
        let full = targets(Format::Full, Layout::Azerty, PadStyle::Xbox);
        assert_eq!(full.iter().filter(|(id, _)| *id == "Enter").count(), 1);
        let ps = targets(Format::Pad, Layout::Azerty, PadStyle::PlayStation);
        assert!(ps.contains(&("PadNorth", "△")));
        assert!(ps.contains(&("PadLeftTrigger", "L2")));
        let sw = targets(Format::Pad, Layout::Azerty, PadStyle::Switch);
        assert!(sw.contains(&("PadEast", "A")));
    }
}
