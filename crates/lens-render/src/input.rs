use lens_core::InputStyle;
use lens_input::{
    Format, InputSnapshot, Layout, MouseButton, PadButton, PadState, PadStyle, bounds, caps,
    pad_label,
};

use crate::draw::{Canvas2D, measure};
use crate::sources::parse_hex_color;

const IDLE: [u8; 4] = [30, 31, 38, 235];
const DOWN: [u8; 4] = [91, 124, 250, 255];
const TEXT: [u8; 4] = [236, 238, 246, 255];
const DARK: [u8; 4] = [16, 18, 28, 255];
const MUTED: [u8; 4] = [150, 156, 178, 255];

// [RND-30]
#[derive(Debug, Clone, PartialEq)]
pub struct InputLook {
    pub format: Format,
    pub layout: Layout,
    pub pad: PadStyle,
    pub accent: [u8; 3],
    pub key: [u8; 4],
    pub text: [u8; 4],
    pub hide_mouse: bool,
    pub groups: Vec<([u8; 3], Vec<String>)>,
}

fn rgba(hex: &str, default: [u8; 4]) -> [u8; 4] {
    parse_hex_color(hex).map_or(default, |[r, g, b]| [r, g, b, default[3]])
}

pub fn input_look(style: &InputStyle) -> InputLook {
    InputLook {
        format: Format::parse(&style.format),
        layout: Layout::parse(&style.layout),
        pad: PadStyle::parse(&style.pad),
        accent: parse_hex_color(&style.accent).unwrap_or([DOWN[0], DOWN[1], DOWN[2]]),
        key: rgba(&style.key_color, IDLE),
        text: rgba(&style.text_color, TEXT),
        hide_mouse: style.hide_mouse,
        groups: style
            .groups
            .iter()
            .filter_map(|g| Some((parse_hex_color(&g.color)?, g.keys.clone())))
            .collect(),
    }
}

impl InputLook {
    fn group(&self, id: &str) -> Option<[u8; 3]> {
        self.groups
            .iter()
            .rev()
            .find(|(_, keys)| keys.iter().any(|k| k == id))
            .map(|(c, _)| *c)
    }

    fn colors(&self, id: &str, down: bool) -> ([u8; 4], [u8; 4]) {
        let group = self.group(id);
        let lit = group.unwrap_or(self.accent);
        if down {
            let [r, g, b] = lit;
            let light = 0.299 * r as f32 + 0.587 * g as f32 + 0.114 * b as f32 > 170.0;
            ([r, g, b, 255], if light { DARK } else { self.text })
        } else if let Some(c) = group {
            (mix(self.key, c, 0.45), self.text)
        } else {
            (self.key, self.text)
        }
    }
}

fn mix(a: [u8; 4], b: [u8; 3], t: f32) -> [u8; 4] {
    let m = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t).round() as u8;
    [m(a[0], b[0]), m(a[1], b[1]), m(a[2], b[2]), a[3]]
}

fn edge(fill: [u8; 4]) -> [u8; 4] {
    mix(fill, [255, 255, 255], 0.12)
}

fn label(c: &mut Canvas2D, x: f32, y: f32, w: f32, h: f32, color: [u8; 4], text: &str) {
    if text.is_empty() {
        return;
    }
    let mut size = w.min(h) * 0.38;
    while size > 6.0 && measure(size, text) > w - w.min(h) * 0.2 {
        size -= 1.0;
    }
    let tw = measure(size, text);
    c.text(
        x + (w - tw) / 2.0,
        y + h / 2.0 + size * 0.36,
        size,
        color,
        text,
    );
}

fn cap(c: &mut Canvas2D, x: f32, y: f32, w: f32, h: f32, colors: ([u8; 4], [u8; 4]), text: &str) {
    let r = w.min(h) * 0.16;
    let line = (w.min(h) * 0.025).max(1.0);
    c.round_rect(x, y, w, h, r, edge(colors.0));
    c.round_rect(
        x + line,
        y + line,
        w - line * 2.0,
        h - line * 2.0,
        r,
        colors.0,
    );
    label(c, x, y, w, h, colors.1, text);
}

// [RND-29]
pub fn render_input(width: u32, height: u32, s: &InputSnapshot, look: &InputLook) -> Canvas2D {
    let mut c = Canvas2D::new(width, height);
    let w = c.width as f32;
    let h = c.height as f32;
    let pad = (h.min(w) * 0.03).max(2.0);
    match look.format {
        Format::Pad => {
            match &s.pad {
                Some(p) => draw_pad(&mut c, pad, w, h, p, look),
                None => {
                    let size = (h * 0.12).clamp(10.0, 40.0);
                    let msg = "Aucune manette détectée";
                    let tw = measure(size, msg);
                    c.text((w - tw) / 2.0, h / 2.0 + size * 0.36, size, MUTED, msg);
                }
            }
            return c;
        }
        Format::Mouse => {
            let mh = h - pad * 2.0;
            let mw = (mh * 0.62).min(w - pad * 2.0);
            draw_mouse(&mut c, (w - mw) / 2.0, pad, mw, mh, s, look);
            return c;
        }
        _ => {}
    }
    let keys = caps(look.format, look.layout);
    let (kw, kh) = bounds(&keys);
    let mouse_units = if look.hide_mouse {
        0.0
    } else {
        kh * 0.62 + 0.6
    };
    let total = kw + mouse_units;
    let unit = ((w - pad * 2.0) / total).min((h - pad * 2.0) / kh);
    let ox = (w - total * unit) / 2.0;
    let oy = (h - kh * unit) / 2.0;
    let gap = unit * 0.06;
    for k in &keys {
        let colors = match k.key {
            Some(key) => look.colors(key.id(), s.key(key)),
            None => (look.key, mix(look.text, [120, 120, 130], 0.6)),
        };
        cap(
            &mut c,
            ox + k.x * unit + gap / 2.0,
            oy + k.y * unit + gap / 2.0,
            k.w * unit - gap,
            k.h * unit - gap,
            colors,
            k.label,
        );
    }
    if !look.hide_mouse {
        let mx = ox + (kw + 0.6) * unit;
        draw_mouse(
            &mut c,
            mx,
            oy,
            (mouse_units - 0.6) * unit,
            kh * unit,
            s,
            look,
        );
    }
    c
}

fn draw_mouse(
    c: &mut Canvas2D,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    s: &InputSnapshot,
    look: &InputLook,
) {
    let bw = w.min(h * 0.62);
    let bx = x + (w - bw) / 2.0;
    c.round_rect(bx, y, bw, h, bw * 0.45, edge(look.key));
    c.round_rect(bx + 1.5, y + 1.5, bw - 3.0, h - 3.0, bw * 0.45, look.key);
    let top = h * 0.42;
    let half = bw / 2.0 - 3.0;
    let fill = |b: MouseButton| {
        let (fill, _) = look.colors(b.id(), s.mouse(b));
        if s.mouse(b) || look.group(b.id()).is_some() {
            fill
        } else {
            edge(look.key)
        }
    };
    c.round_rect(
        bx + 4.0,
        y + 4.0,
        half - 2.0,
        top,
        bw * 0.3,
        fill(MouseButton::Left),
    );
    c.round_rect(
        bx + bw / 2.0 + 1.0,
        y + 4.0,
        half - 2.0,
        top,
        bw * 0.3,
        fill(MouseButton::Right),
    );
    let ww = bw * 0.12;
    c.round_rect(
        bx + (bw - ww) / 2.0,
        y + top * 0.3,
        ww,
        top * 0.45,
        ww / 2.0,
        fill(MouseButton::Middle),
    );
    let side = bw * 0.1;
    c.round_rect(
        bx - side * 0.4,
        y + h * 0.5,
        side,
        h * 0.1,
        side / 2.0,
        fill(MouseButton::Forward),
    );
    c.round_rect(
        bx - side * 0.4,
        y + h * 0.63,
        side,
        h * 0.1,
        side / 2.0,
        fill(MouseButton::Back),
    );
}

fn face_color(button: PadButton, style: PadStyle) -> [u8; 4] {
    const GREEN: [u8; 4] = [60, 200, 110, 255];
    const RED: [u8; 4] = [236, 72, 80, 255];
    const BLUE: [u8; 4] = [76, 140, 246, 255];
    const YELLOW: [u8; 4] = [240, 170, 50, 255];
    const PINK: [u8; 4] = [236, 110, 170, 255];
    match (style, button) {
        (PadStyle::Xbox, PadButton::South) => GREEN,
        (PadStyle::Xbox, PadButton::East) => RED,
        (PadStyle::Xbox, PadButton::West) => BLUE,
        (PadStyle::Xbox, PadButton::North) => YELLOW,
        (PadStyle::PlayStation, PadButton::South) => BLUE,
        (PadStyle::PlayStation, PadButton::East) => RED,
        (PadStyle::PlayStation, PadButton::West) => PINK,
        (PadStyle::PlayStation, PadButton::North) => GREEN,
        (PadStyle::Switch, PadButton::South) => YELLOW,
        (PadStyle::Switch, PadButton::East) => RED,
        (PadStyle::Switch, PadButton::West) => GREEN,
        (PadStyle::Switch, PadButton::North) => BLUE,
        _ => TEXT,
    }
}

// [RND-31]
fn draw_pad(c: &mut Canvas2D, pad: f32, w: f32, h: f32, p: &PadState, look: &InputLook) {
    let u = ((w - pad * 2.0) / 9.0).min((h - pad * 2.0) / 6.6);
    let ox = (w - u * 9.0) / 2.0;
    let oy = (h - u * 6.6) / 2.0;
    let style = look.pad;
    let button = |c: &mut Canvas2D, b: PadButton, x: f32, y: f32, bw: f32, bh: f32, round: bool| {
        let down = p.pressed(b);
        let (fill, mut text) = look.colors(b.id(), down);
        if !down
            && matches!(
                b,
                PadButton::South | PadButton::East | PadButton::West | PadButton::North
            )
        {
            text = face_color(b, style);
        }
        let (x, y, bw, bh) = (ox + x * u, oy + y * u, bw * u, bh * u);
        let r = if round {
            bw.min(bh) / 2.0
        } else {
            bw.min(bh) * 0.2
        };
        c.round_rect(x, y, bw, bh, r, edge(fill));
        c.round_rect(x + 1.5, y + 1.5, bw - 3.0, bh - 3.0, r, fill);
        label(c, x, y, bw, bh, text, pad_label(b, style));
    };
    let trigger = |c: &mut Canvas2D, x: f32, value: f32| {
        if value > 0.05 {
            let [r, g, b] = look.accent;
            let fw = 1.6 * u * value.min(1.0);
            c.round_rect(
                ox + x * u + 2.0,
                oy + 0.72 * u,
                (fw - 4.0).max(0.0),
                0.08 * u,
                0.04 * u,
                [r, g, b, 255],
            );
        }
    };
    button(c, PadButton::LeftTrigger, 0.9, 0.0, 1.6, 0.8, false);
    button(c, PadButton::RightTrigger, 6.5, 0.0, 1.6, 0.8, false);
    trigger(c, 0.9, p.left_trigger);
    trigger(c, 6.5, p.right_trigger);
    button(c, PadButton::LeftBumper, 0.9, 1.0, 1.6, 0.55, false);
    button(c, PadButton::RightBumper, 6.5, 1.0, 1.6, 0.55, false);
    let d = 0.6;
    let (dx, dy) = (1.7, 3.1);
    button(c, PadButton::Up, dx - d / 2.0, dy - d * 1.5, d, d, false);
    button(c, PadButton::Down, dx - d / 2.0, dy + d * 0.5, d, d, false);
    button(c, PadButton::Left, dx - d * 1.5, dy - d / 2.0, d, d, false);
    button(c, PadButton::Right, dx + d * 0.5, dy - d / 2.0, d, d, false);
    button(c, PadButton::Select, 3.6, 2.6, 0.65, 0.45, false);
    button(c, PadButton::Start, 4.75, 2.6, 0.65, 0.45, false);
    let r = 0.42;
    let (fx, fy) = (7.3, 3.0);
    for (b, x, y) in [
        (PadButton::North, fx, fy - 0.82),
        (PadButton::East, fx + 0.82, fy),
        (PadButton::South, fx, fy + 0.82),
        (PadButton::West, fx - 0.82, fy),
    ] {
        button(c, b, x - r, y - r, r * 2.0, r * 2.0, true);
    }
    let stick = |c: &mut Canvas2D, b: PadButton, cx: f32, cy: f32, v: (f32, f32)| {
        let sr = 0.6;
        let ring = [look.key[0], look.key[1], look.key[2], 120];
        c.round_rect(
            ox + (cx - 0.95) * u,
            oy + (cy - 0.95) * u,
            1.9 * u,
            1.9 * u,
            0.95 * u,
            ring,
        );
        let x = cx + v.0 * 0.35 - sr;
        let y = cy - v.1 * 0.35 - sr;
        button(c, b, x, y, sr * 2.0, sr * 2.0, true);
    };
    stick(c, PadButton::LeftStick, 2.9, 5.4, p.left);
    stick(c, PadButton::RightStick, 6.1, 5.4, p.right);
}

#[cfg(test)]
mod tests {
    use super::*;
    use lens_core::KeyGroup;
    use lens_input::Key;

    fn count(c: &Canvas2D, rgb: [u8; 3]) -> usize {
        c.rgba
            .chunks(4)
            .filter(|p| p[0] == rgb[0] && p[1] == rgb[1] && p[2] == rgb[2])
            .count()
    }

    fn look(format: &str) -> InputLook {
        input_look(&InputStyle {
            format: format.into(),
            ..InputStyle::default()
        })
    }

    #[test]
    fn touche_appuyee_visible() {
        let blue = [DOWN[0], DOWN[1], DOWN[2]];
        let idle = render_input(720, 300, &InputSnapshot::default(), &look("arpg"));
        assert_eq!(count(&idle, blue), 0);
        let mut s = InputSnapshot::default();
        s.set_key(Key::Z, true);
        s.set_mouse(MouseButton::Left, true);
        assert!(count(&render_input(720, 300, &s, &look("arpg")), blue) > 200);
        s.set_key(Key::NumpadAdd, true);
        assert!(count(&render_input(1200, 340, &s, &look("full")), blue) > 200);
    }

    #[test]
    fn couleurs_personnalisees() {
        let style = InputStyle {
            format: "moba".into(),
            accent: "#ff8800".into(),
            groups: vec![KeyGroup {
                color: "#00ff00".into(),
                keys: vec!["E".into()],
            }],
            ..InputStyle::default()
        };
        let l = input_look(&style);
        let mut s = InputSnapshot::default();
        s.set_key(Key::E, true);
        s.set_key(Key::R, true);
        let c = render_input(720, 300, &s, &l);
        assert!(count(&c, [0, 255, 0]) > 100);
        assert!(count(&c, [255, 136, 0]) > 100);
        assert_eq!(count(&c, [DOWN[0], DOWN[1], DOWN[2]]), 0);
    }

    #[test]
    fn manette_et_absence() {
        let blue = [DOWN[0], DOWN[1], DOWN[2]];
        let none = render_input(600, 300, &InputSnapshot::default(), &look("pad"));
        assert_eq!(
            count(
                &render_input(300, 300, &InputSnapshot::default(), &look("mouse")),
                blue
            ),
            0
        );
        assert_eq!(count(&none, blue), 0);
        let mut p = PadState::default();
        p.set(PadButton::LeftBumper, true);
        p.right_trigger = 0.5;
        let mut s = InputSnapshot::default();
        s.pad = Some(p);
        assert!(count(&render_input(600, 300, &s, &look("pad")), blue) > 100);
    }
}
