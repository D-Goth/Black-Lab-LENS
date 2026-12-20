use crate::draw::Canvas2D;
use crate::sources::parse_hex_color;

const RAINBOW: [[u8; 3]; 7] = [
    [255, 0, 77],
    [255, 123, 0],
    [255, 238, 0],
    [0, 255, 136],
    [0, 195, 255],
    [123, 0, 255],
    [255, 0, 77],
];

// [RND-52]
pub(crate) fn rainbow(t: f32) -> [u8; 3] {
    let t = t.rem_euclid(1.0) * (RAINBOW.len() - 1) as f32;
    let i = (t.floor() as usize).min(RAINBOW.len() - 2);
    let f = t - i as f32;
    let (a, b) = (RAINBOW[i], RAINBOW[i + 1]);
    [0, 1, 2].map(|k| (f32::from(a[k]) + (f32::from(b[k]) - f32::from(a[k])) * f).round() as u8)
}

// [RND-53]
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Reflet {
    Off,
    Color([u8; 3]),
    Rgb { speed: f32 },
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RefletLook {
    pub kind: Reflet,
    pub intensity: f32,
}

impl RefletLook {
    pub fn parse(kind: &str, color: &str, fallback: [u8; 3], intensity: u32, speed: u32) -> Self {
        let kind = match kind {
            "color" => Reflet::Color(parse_hex_color(color).unwrap_or(fallback)),
            "rgb" => Reflet::Rgb {
                speed: speed.clamp(2, 12) as f32,
            },
            _ => Reflet::Off,
        };
        Self {
            kind,
            intensity: intensity.clamp(10, 100) as f32 / 100.0,
        }
    }

    pub fn on(&self) -> bool {
        self.kind != Reflet::Off
    }

    pub fn animated(&self) -> bool {
        matches!(self.kind, Reflet::Rgb { .. })
    }

    fn color_at(&self, u: f32, time_s: f32) -> [u8; 3] {
        match self.kind {
            Reflet::Color(c) => c,
            Reflet::Rgb { speed } => rainbow(u / 4.0 - time_s / speed),
            Reflet::Off => [0, 0, 0],
        }
    }

    // [RND-54]
    pub(crate) fn halo_below(
        &self,
        c: &mut Canvas2D,
        (x, y, w, h): (f32, f32, f32, f32),
        s: f32,
        alpha: f32,
        time_s: f32,
    ) {
        if !self.on() {
            return;
        }
        let blur = 10.0 * s;
        let cx = x + w / 2.0;
        let cy = y + h + 4.0 * s;
        let rx = w * 0.44 + blur;
        let ry = 8.0 * s + blur;
        let peak = 0.85 * self.intensity * alpha;
        let (x0, x1) = ((cx - rx).floor() as i32, (cx + rx).ceil() as i32);
        let (y0, y1) = ((cy - ry).floor() as i32, (cy + ry).ceil() as i32);
        for py in y0..y1 {
            for px in x0..x1 {
                let dx = (px as f32 + 0.5 - cx) / rx;
                let dy = (py as f32 + 0.5 - cy) / ry;
                let d2 = dx * dx + dy * dy;
                if d2 >= 1.0 {
                    continue;
                }
                let [r, g, b] = self.color_at((px as f32 - x) / w.max(1.0), time_s);
                let a = peak * (1.0 - d2) * (1.0 - d2);
                c.blend(px, py, [r, g, b, 255], a);
            }
        }
    }

    pub(crate) fn edge(
        &self,
        c: &mut Canvas2D,
        (x, y, w, h): (f32, f32, f32, f32),
        inset: f32,
        s: f32,
        alpha: f32,
        time_s: f32,
    ) {
        if !self.on() {
            return;
        }
        let a = (0.4 + self.intensity).min(1.0) * alpha;
        let thick = (2.0 * s).max(1.0);
        let (x0, x1) = ((x + inset).round() as i32, (x + w - inset).round() as i32);
        let (y0, y1) = ((y + h - thick).round() as i32, (y + h).round() as i32);
        for py in y0..y1.max(y0 + 1) {
            for px in x0..x1 {
                let [r, g, b] = self.color_at((px as f32 - x) / w.max(1.0), time_s);
                c.blend(px, py, [r, g, b, 255], a);
            }
        }
    }
}

// [RND-55]
pub(crate) fn glow(
    c: &mut Canvas2D,
    (x, y, w, h): (f32, f32, f32, f32),
    radius: f32,
    color: [u8; 3],
    spread: f32,
    alpha: f32,
) {
    if spread < 0.5 || alpha <= 0.0 {
        return;
    }
    let r = radius.min(w / 2.0).min(h / 2.0).max(0.0);
    let [cr, cg, cb] = color;
    let (x0, y0) = ((x - spread).floor() as i32, (y - spread).floor() as i32);
    let (x1, y1) = (
        (x + w + spread).ceil() as i32,
        (y + h + spread).ceil() as i32,
    );
    for py in y0..y1 {
        for px in x0..x1 {
            let (cx, cy) = (px as f32 + 0.5, py as f32 + 0.5);
            let dx = (x + r - cx).max(cx - (x + w - r)).max(0.0);
            let dy = (y + r - cy).max(cy - (y + h - r)).max(0.0);
            let d = (dx * dx + dy * dy).sqrt() - r;
            if d <= -0.5 || d >= spread {
                continue;
            }
            let t = 1.0 - (d.max(0.0) / spread);
            c.blend(px, py, [cr, cg, cb, 255], alpha * t * t);
        }
    }
}

pub(crate) fn with_alpha(c: [u8; 3], a: f32) -> [u8; 4] {
    [c[0], c[1], c[2], (a.clamp(0.0, 1.0) * 255.0).round() as u8]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn arc_en_ciel() {
        assert_eq!(rainbow(0.0), [255, 0, 77]);
        assert_eq!(rainbow(1.0), [255, 0, 77]);
        assert_eq!(rainbow(0.5), [0, 255, 136]);
        let r = RefletLook::parse("color", "#00ff00", [1, 2, 3], 70, 6);
        assert_eq!(r.kind, Reflet::Color([0, 255, 0]));
        assert!(!r.animated());
        assert_eq!(
            RefletLook::parse("color", "", [1, 2, 3], 70, 6).kind,
            Reflet::Color([1, 2, 3])
        );
        assert!(RefletLook::parse("rgb", "", [0; 3], 70, 6).animated());
        assert!(!RefletLook::parse("autre", "", [0; 3], 70, 6).on());
    }
}
