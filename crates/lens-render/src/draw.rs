use std::collections::HashMap;
use std::path::Path;
use std::sync::{Mutex, OnceLock};

const FONT_CANDIDATES: [&str; 9] = [
    "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf",
    "/usr/share/fonts/TTF/DejaVuSans.ttf",
    "/usr/share/fonts/dejavu/DejaVuSans.ttf",
    "/usr/share/fonts/truetype/noto/NotoSans-Regular.ttf",
    "/usr/share/fonts/noto/NotoSans-Regular.ttf",
    "/usr/share/fonts/truetype/liberation/LiberationSans-Regular.ttf",
    "C:\\Windows\\Fonts\\segoeui.ttf",
    "C:\\Windows\\Fonts\\arial.ttf",
    "/System/Library/Fonts/Supplemental/Arial.ttf",
];

// [RND-14]
pub fn system_font() -> Option<&'static fontdue::Font> {
    static FONT: OnceLock<Option<fontdue::Font>> = OnceLock::new();
    FONT.get_or_init(|| {
        FONT_CANDIDATES.iter().find_map(|p| {
            let bytes = std::fs::read(Path::new(p)).ok()?;
            fontdue::Font::from_bytes(bytes, fontdue::FontSettings::default()).ok()
        })
    })
    .as_ref()
}

type GlyphKey = (char, u32);
type Glyph = (fontdue::Metrics, Vec<u8>);

fn glyph(font: &fontdue::Font, c: char, size: f32) -> Glyph {
    static CACHE: OnceLock<Mutex<HashMap<GlyphKey, Glyph>>> = OnceLock::new();
    let key = (c, (size * 4.0) as u32);
    let cache = CACHE.get_or_init(|| Mutex::new(HashMap::new()));
    if let Ok(map) = cache.lock()
        && let Some(g) = map.get(&key)
    {
        return g.clone();
    }
    let g = font.rasterize(c, size);
    if let Ok(mut map) = cache.lock() {
        if map.len() > 4096 {
            map.clear();
        }
        map.insert(key, g.clone());
    }
    g
}

// [RND-15]
pub struct Canvas2D {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
}

impl Canvas2D {
    pub fn new(width: u32, height: u32) -> Self {
        let width = width.clamp(1, 8192);
        let height = height.clamp(1, 8192);
        Self {
            width,
            height,
            rgba: vec![0; (width * height * 4) as usize],
        }
    }

    pub(crate) fn blend(&mut self, x: i32, y: i32, color: [u8; 4], coverage: f32) {
        if x < 0 || y < 0 || x >= self.width as i32 || y >= self.height as i32 {
            return;
        }
        let a = (f32::from(color[3]) / 255.0) * coverage.clamp(0.0, 1.0);
        if a <= 0.0 {
            return;
        }
        let i = ((y as u32 * self.width + x as u32) * 4) as usize;
        let dst_a = f32::from(self.rgba[i + 3]) / 255.0;
        let out_a = a + dst_a * (1.0 - a);
        for (k, &channel) in color.iter().take(3).enumerate() {
            let src = f32::from(channel) / 255.0;
            let dst = f32::from(self.rgba[i + k]) / 255.0;
            let v = if out_a > 0.0 {
                (src * a + dst * dst_a * (1.0 - a)) / out_a
            } else {
                0.0
            };
            self.rgba[i + k] = (v * 255.0).round() as u8;
        }
        self.rgba[i + 3] = (out_a * 255.0).round() as u8;
    }

    // [RND-16]
    pub fn round_rect(&mut self, x: f32, y: f32, w: f32, h: f32, r: f32, color: [u8; 4]) {
        let r = r.min(w / 2.0).min(h / 2.0).max(0.0);
        let (x0, y0) = (x.floor() as i32, y.floor() as i32);
        let (x1, y1) = ((x + w).ceil() as i32, (y + h).ceil() as i32);
        for py in y0..y1 {
            for px in x0..x1 {
                let cx = px as f32 + 0.5;
                let cy = py as f32 + 0.5;
                let dx = (x + r - cx).max(cx - (x + w - r)).max(0.0);
                let dy = (y + r - cy).max(cy - (y + h - r)).max(0.0);
                let d = (dx * dx + dy * dy).sqrt() - r;
                let cov = (0.5 - d).clamp(0.0, 1.0);
                let inside_x = cx >= x && cx <= x + w;
                let inside_y = cy >= y && cy <= y + h;
                if inside_x && inside_y {
                    self.blend(px, py, color, cov);
                }
            }
        }
    }

    // [RND-17]
    pub fn text(&mut self, x: f32, baseline: f32, size: f32, color: [u8; 4], text: &str) -> f32 {
        let Some(font) = system_font() else {
            return 0.0;
        };
        let mut pen = x;
        for c in text.chars() {
            let (m, bitmap) = glyph(font, c, size);
            let gx = pen.round() as i32 + m.xmin;
            let gy = baseline.round() as i32 - m.height as i32 - m.ymin;
            for row in 0..m.height {
                for col in 0..m.width {
                    let cov = f32::from(bitmap[row * m.width + col]) / 255.0;
                    self.blend(gx + col as i32, gy + row as i32, color, cov);
                }
            }
            pen += m.advance_width;
        }
        pen - x
    }
}

// [RND-18]
pub fn measure(size: f32, text: &str) -> f32 {
    let Some(font) = system_font() else {
        return 0.0;
    };
    text.chars()
        .map(|c| font.metrics(c, size).advance_width)
        .sum()
}

// [RND-19]
pub fn wrap(text: &str, size: f32, max_width: f32) -> Vec<String> {
    let mut lines = Vec::new();
    for paragraph in text.split('\n') {
        let mut line = String::new();
        for word in paragraph.split_whitespace() {
            let candidate = if line.is_empty() {
                word.to_owned()
            } else {
                format!("{line} {word}")
            };
            if measure(size, &candidate) <= max_width || line.is_empty() {
                line = candidate;
            } else {
                lines.push(std::mem::take(&mut line));
                line = word.to_owned();
            }
        }
        lines.push(line);
    }
    lines
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rectangle_arrondi_et_bords() {
        let mut c = Canvas2D::new(20, 10);
        c.round_rect(0.0, 0.0, 20.0, 10.0, 4.0, [255, 0, 0, 255]);
        assert_eq!(
            &c.rgba[(5 * 20 + 10) * 4..(5 * 20 + 10) * 4 + 4],
            &[255, 0, 0, 255]
        );
        assert_eq!(c.rgba[3], 0);
    }

    #[test]
    fn retour_a_la_ligne() {
        if system_font().is_none() {
            return;
        }
        let lines = wrap("un deux trois quatre cinq", 20.0, measure(20.0, "un deux"));
        assert!(lines.len() >= 2);
        assert_eq!(lines[0], "un deux");
        let mut c = Canvas2D::new(200, 40);
        let w = c.text(2.0, 30.0, 24.0, [255, 255, 255, 255], "LENS");
        assert!(w > 20.0);
        assert!(c.rgba.chunks(4).any(|p| p[3] > 200));
    }
}
