use lens_core::InputStyle;
use lens_input::{Format, InputSnapshot, Layout, MouseButton, PadButton, PadState, bounds, caps};

use crate::draw::{Canvas2D, measure};
use crate::sources::parse_hex_color;

const PANEL: [u8; 4] = [14, 16, 26, 200];
const IDLE: [u8; 4] = [44, 48, 66, 235];
const DOWN: [u8; 4] = [91, 124, 250, 255];
const TEXT: [u8; 4] = [236, 238, 246, 255];
const DARK: [u8; 4] = [16, 18, 28, 255];
const MUTED: [u8; 4] = [150, 156, 178, 255];
const FACE: [[u8; 4]; 4] = [
    [86, 190, 96, 255],
    [226, 72, 72, 255],
    [72, 130, 236, 255],
    [236, 196, 64, 255],
];

// [RND-30]
#[derive(Debug, Clone, PartialEq)]
pub struct InputLook {
    pub format: Format,
    pub layout: Layout,
    pub accent: [u8; 3],
    pub hide_mouse: bool,
    pub groups: Vec<([u8; 3], Vec<String>)>,
}

pub fn input_look(style: &InputStyle) -> InputLook {
    InputLook {
        format: Format::parse(&style.format),
        layout: Layout::parse(&style.layout),
        accent: parse_hex_color(&style.accent).unwrap_or([DOWN[0], DOWN[1], DOWN[2]]),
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
            ([r, g, b, 255], if light { DARK } else { TEXT })
        } else if let Some(c) = group {
            (mix(IDLE, c, 0.45), TEXT)
        } else {
            (IDLE, TEXT)
        }
    }
}

fn mix(a: [u8; 4], b: [u8; 3], t: f32) -> [u8; 4] {
    let m = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t).round() as u8;
    [m(a[0], b[0]), m(a[1], b[1]), m(a[2], b[2]), a[3]]
}

fn cap(c: &mut Canvas2D, x: f32, y: f32, w: f32, h: f32, colors: ([u8; 4], [u8; 4]), label: &str) {
    let r = w.min(h) * 0.18;
    c.round_rect(x, y, w, h, r, colors.0);
    if label.is_empty() {
        return;
    }
    let mut size = w.min(h) * 0.38;
    while size > 6.0 && measure(size, label) > w - w.min(h) * 0.2 {
        size -= 1.0;
    }
    let tw = measure(size, label);
    c.text(
        x + (w - tw) / 2.0,
        y + h / 2.0 + size * 0.36,
        size,
        colors.1,
        label,
    );
}

// [RND-29]
pub fn render_input(width: u32, height: u32, s: &InputSnapshot, look: &InputLook) -> Canvas2D {
    let mut c = Canvas2D::new(width, height);
    let w = c.width as f32;
    let h = c.height as f32;
    let pad = (h.min(w) * 0.05).max(4.0);
    if look.format == Format::Pad {
        c.round_rect(0.0, 0.0, w, h, pad * 1.5, PANEL);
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
    let keys = caps(look.format, look.layout);
    let (kw, kh) = bounds(&keys);
    let mouse_units = if look.hide_mouse {
        0.0
    } else {
        kh * 0.62 + 0.6
    };
    let total = kw + mouse_units;
    let unit = ((w - pad * 2.0) / total).min((h - pad * 2.0) / kh);
    let cw = total * unit + pad * 2.0;
    let ch = kh * unit + pad * 2.0;
    let ox = (w - cw) / 2.0;
    let oy = (h - ch) / 2.0;
    c.round_rect(ox, oy, cw, ch, pad * 1.5, PANEL);
    let gap = unit * 0.08;
    for k in &keys {
        let (id, down) = match k.key {
            Some(key) => (key.id(), s.key(key)),
            None => ("", false),
        };
        let colors = if k.key.is_some() {
            look.colors(id, down)
        } else {
            (mix(IDLE, [14, 16, 26], 0.5), MUTED)
        };
        cap(
            &mut c,
            ox + pad + k.x * unit + gap / 2.0,
            oy + pad + k.y * unit + gap / 2.0,
            k.w * unit - gap,
            k.h * unit - gap,
            colors,
            k.label,
        );
    }
    if !look.hide_mouse {
        let mx = ox + pad + (kw + 0.6) * unit;
        draw_mouse(
            &mut c,
            mx,
            oy + pad,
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
    c.round_rect(bx, y, bw, h, bw * 0.45, IDLE);
    let top = h * 0.42;
    let half = bw / 2.0 - 2.0;
    let color = |b: MouseButton| {
        let (fill, _) = look.colors(b.id(), s.mouse(b));
        if s.mouse(b) || look.group(b.id()).is_some() {
            fill
        } else {
            [60, 66, 88, 255]
        }
    };
    c.round_rect(
        bx + 3.0,
        y + 3.0,
        half - 3.0,
        top,
        bw * 0.3,
        color(MouseButton::Left),
    );
    c.round_rect(
        bx + bw / 2.0 + 2.0,
        y + 3.0,
        half - 3.0,
        top,
        bw * 0.3,
        color(MouseButton::Right),
    );
    let ww = bw * 0.14;
    c.round_rect(
        bx + (bw - ww) / 2.0,
        y + top * 0.3,
        ww,
        top * 0.45,
        ww / 2.0,
        color(MouseButton::Middle),
    );
    let side = bw * 0.1;
    c.round_rect(
        bx - side * 0.4,
        y + h * 0.5,
        side,
        h * 0.1,
        side / 2.0,
        color(MouseButton::Forward),
    );
    c.round_rect(
        bx - side * 0.4,
        y + h * 0.63,
        side,
        h * 0.1,
        side / 2.0,
        color(MouseButton::Back),
    );
}

fn draw_pad(c: &mut Canvas2D, pad: f32, w: f32, h: f32, p: &PadState, look: &InputLook) {
    let [ar, ag, ab] = look.accent;
    let down = [ar, ag, ab, 255];
    let u = ((w - pad * 2.0) / 10.0).min((h - pad * 2.0) / 5.0);
    let ox = (w - u * 10.0) / 2.0;
    let oy = (h - u * 5.0) / 2.0;
    let on = |b: PadButton, idle: [u8; 4], lit: [u8; 4]| if p.pressed(b) { lit } else { idle };

    let bar = |c: &mut Canvas2D, x: f32, value: f32| {
        c.round_rect(x, oy, u * 2.2, u * 0.35, u * 0.17, IDLE);
        if value > 0.0 {
            c.round_rect(x, oy, u * 2.2 * value, u * 0.35, u * 0.17, down);
        }
    };
    bar(c, ox, p.left_trigger);
    bar(c, ox + u * 7.8, p.right_trigger);
    c.round_rect(
        ox,
        oy + u * 0.5,
        u * 2.2,
        u * 0.4,
        u * 0.2,
        on(PadButton::LeftBumper, IDLE, down),
    );
    c.round_rect(
        ox + u * 7.8,
        oy + u * 0.5,
        u * 2.2,
        u * 0.4,
        u * 0.2,
        on(PadButton::RightBumper, IDLE, down),
    );

    let stick = |c: &mut Canvas2D, cx: f32, cy: f32, v: (f32, f32), pressed: bool| {
        let r = u * 0.8;
        c.round_rect(
            cx - r,
            cy - r,
            r * 2.0,
            r * 2.0,
            r,
            if pressed { down } else { IDLE },
        );
        let dot = u * 0.32;
        let dx = cx + v.0 * (r - dot);
        let dy = cy - v.1 * (r - dot);
        c.round_rect(dx - dot, dy - dot, dot * 2.0, dot * 2.0, dot, TEXT);
    };
    stick(
        c,
        ox + u * 1.6,
        oy + u * 2.3,
        p.left,
        p.pressed(PadButton::LeftStick),
    );
    stick(
        c,
        ox + u * 6.4,
        oy + u * 3.9,
        p.right,
        p.pressed(PadButton::RightStick),
    );

    let d = u * 0.5;
    let (dx, dy) = (ox + u * 3.6, oy + u * 3.9);
    for (b, x, y) in [
        (PadButton::Up, dx - d / 2.0, dy - d * 1.5),
        (PadButton::Down, dx - d / 2.0, dy + d * 0.5),
        (PadButton::Left, dx - d * 1.5, dy - d / 2.0),
        (PadButton::Right, dx + d * 0.5, dy - d / 2.0),
    ] {
        c.round_rect(x, y, d, d, d * 0.2, on(b, IDLE, down));
    }

    let r = u * 0.42;
    let (fx, fy) = (ox + u * 8.4, oy + u * 2.3);
    for (i, (b, x, y, label)) in [
        (PadButton::South, fx, fy + u * 0.7, "A"),
        (PadButton::East, fx + u * 0.7, fy, "B"),
        (PadButton::West, fx - u * 0.7, fy, "X"),
        (PadButton::North, fx, fy - u * 0.7, "Y"),
    ]
    .into_iter()
    .enumerate()
    {
        c.round_rect(x - r, y - r, r * 2.0, r * 2.0, r, on(b, IDLE, FACE[i]));
        let size = r;
        let tw = measure(size, label);
        c.text(x - tw / 2.0, y + size * 0.36, size, TEXT, label);
    }

    let sw = u * 0.6;
    c.round_rect(
        ox + u * 4.0,
        oy + u * 2.1,
        sw,
        u * 0.35,
        u * 0.17,
        on(PadButton::Select, IDLE, down),
    );
    c.round_rect(
        ox + u * 5.4,
        oy + u * 2.1,
        sw,
        u * 0.35,
        u * 0.17,
        on(PadButton::Start, IDLE, down),
    );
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
        assert_eq!(count(&none, blue), 0);
        let mut p = PadState::default();
        p.set(PadButton::LeftBumper, true);
        p.right_trigger = 0.5;
        let mut s = InputSnapshot::default();
        s.pad = Some(p);
        assert!(count(&render_input(600, 300, &s, &look("pad")), blue) > 100);
    }
}
