use lens_input::{InputSnapshot, Key, Layout, MouseButton, PadButton, PadState};

use crate::draw::{Canvas2D, measure};

const PANEL: [u8; 4] = [14, 16, 26, 200];
const IDLE: [u8; 4] = [44, 48, 66, 235];
const DOWN: [u8; 4] = [91, 124, 250, 255];
const TEXT: [u8; 4] = [236, 238, 246, 255];
const MUTED: [u8; 4] = [150, 156, 178, 255];
const FACE: [[u8; 4]; 4] = [
    [86, 190, 96, 255],
    [226, 72, 72, 255],
    [72, 130, 236, 255],
    [236, 196, 64, 255],
];

// [RND-28]
fn key_width(key: Key) -> f32 {
    match key {
        Key::Tab => 1.5,
        Key::CapsLock => 1.8,
        Key::Shift => 2.2,
        Key::Control | Key::Alt => 1.4,
        Key::Space => 4.0,
        _ => 1.0,
    }
}

fn cap(c: &mut Canvas2D, x: f32, y: f32, w: f32, h: f32, down: bool, label: &str) {
    c.round_rect(x, y, w, h, h * 0.18, if down { DOWN } else { IDLE });
    let mut size = h * 0.38;
    while size > 6.0 && measure(size, label) > w - h * 0.2 {
        size -= 1.0;
    }
    let tw = measure(size, label);
    c.text(
        x + (w - tw) / 2.0,
        y + h / 2.0 + size * 0.36,
        size,
        TEXT,
        label,
    );
}

// [RND-29]
pub fn render_input(width: u32, height: u32, s: &InputSnapshot, layout: Layout) -> Canvas2D {
    let mut c = Canvas2D::new(width, height);
    let w = c.width as f32;
    let h = c.height as f32;
    let pad = (h.min(w) * 0.05).max(4.0);
    c.round_rect(0.0, 0.0, w, h, pad * 1.5, PANEL);
    if layout == Layout::Pad {
        match &s.pad {
            Some(p) => draw_pad(&mut c, pad, w, h, p),
            None => {
                let size = (h * 0.12).clamp(10.0, 40.0);
                let msg = "Aucune manette détectée";
                let tw = measure(size, msg);
                c.text((w - tw) / 2.0, h / 2.0 + size * 0.36, size, MUTED, msg);
            }
        }
        return c;
    }
    let gap = 0.12;
    let unit =
        ((w * 0.72 - pad * 2.0) / (7.2 + 6.0 * gap)).min((h - pad * 2.0) / (5.0 + 4.0 * gap));
    let mut y = pad;
    for row in layout.rows() {
        let mut x = pad;
        for key in row {
            let kw = key_width(*key) * unit;
            cap(&mut c, x, y, kw, unit, s.key(*key), key.label());
            x += kw + gap * unit;
        }
        y += unit * (1.0 + gap);
    }
    draw_mouse(&mut c, w * 0.76, pad, w * 0.24 - pad, h - pad * 2.0, s);
    c
}

fn draw_mouse(c: &mut Canvas2D, x: f32, y: f32, w: f32, h: f32, s: &InputSnapshot) {
    let bw = w.min(h * 0.62);
    let bx = x + (w - bw) / 2.0;
    c.round_rect(bx, y, bw, h, bw * 0.45, IDLE);
    let top = h * 0.42;
    let half = bw / 2.0 - 2.0;
    let color = |b| if s.mouse(b) { DOWN } else { [60, 66, 88, 255] };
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

fn draw_pad(c: &mut Canvas2D, pad: f32, w: f32, h: f32, p: &PadState) {
    let u = ((w - pad * 2.0) / 10.0).min((h - pad * 2.0) / 5.0);
    let ox = (w - u * 10.0) / 2.0;
    let oy = (h - u * 5.0) / 2.0;
    let on = |b: PadButton, idle: [u8; 4], lit: [u8; 4]| if p.pressed(b) { lit } else { idle };

    let bar = |c: &mut Canvas2D, x: f32, value: f32| {
        c.round_rect(x, oy, u * 2.2, u * 0.35, u * 0.17, IDLE);
        if value > 0.0 {
            c.round_rect(x, oy, u * 2.2 * value, u * 0.35, u * 0.17, DOWN);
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
        on(PadButton::LeftBumper, IDLE, DOWN),
    );
    c.round_rect(
        ox + u * 7.8,
        oy + u * 0.5,
        u * 2.2,
        u * 0.4,
        u * 0.2,
        on(PadButton::RightBumper, IDLE, DOWN),
    );

    let stick = |c: &mut Canvas2D, cx: f32, cy: f32, v: (f32, f32), pressed: bool| {
        let r = u * 0.8;
        c.round_rect(
            cx - r,
            cy - r,
            r * 2.0,
            r * 2.0,
            r,
            if pressed { DOWN } else { IDLE },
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
        c.round_rect(x, y, d, d, d * 0.2, on(b, IDLE, DOWN));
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
        on(PadButton::Select, IDLE, DOWN),
    );
    c.round_rect(
        ox + u * 5.4,
        oy + u * 2.1,
        sw,
        u * 0.35,
        u * 0.17,
        on(PadButton::Start, IDLE, DOWN),
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lit(c: &Canvas2D) -> usize {
        c.rgba
            .chunks(4)
            .filter(|p| p[0] == DOWN[0] && p[1] == DOWN[1] && p[2] == DOWN[2])
            .count()
    }

    #[test]
    fn touche_appuyee_visible() {
        let idle = render_input(720, 300, &InputSnapshot::default(), Layout::Azerty);
        assert_eq!(lit(&idle), 0);
        let mut s = InputSnapshot::default();
        s.set_key(Key::Z, true);
        s.set_mouse(MouseButton::Left, true);
        let busy = render_input(720, 300, &s, Layout::Azerty);
        assert!(lit(&busy) > 200);
    }

    #[test]
    fn manette_et_absence() {
        let none = render_input(600, 300, &InputSnapshot::default(), Layout::Pad);
        assert_eq!(lit(&none), 0);
        let mut p = PadState::default();
        p.set(PadButton::LeftBumper, true);
        p.right_trigger = 0.5;
        let mut s = InputSnapshot::default();
        s.pad = Some(p);
        assert!(lit(&render_input(600, 300, &s, Layout::Pad)) > 100);
    }
}
