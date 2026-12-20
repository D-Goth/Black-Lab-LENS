use crate::draw::{Canvas2D, wrap};

const PANEL: [u8; 4] = [14, 16, 26, 215];
const TEXT: [u8; 4] = [236, 238, 246, 255];
const MUTED: [u8; 4] = [160, 166, 186, 255];

// [RND-20]
#[derive(Debug, Clone, PartialEq)]
pub struct ChatLine {
    pub user: String,
    pub color: [u8; 3],
    pub text: String,
    pub at_ms: u64,
    pub clock: String,
}

// [RND-21]
#[derive(Debug, Clone, Default, PartialEq)]
pub struct OverlayData {
    pub live: bool,
    pub uptime_s: Option<u64>,
    pub viewers: Option<u64>,
    pub followers: Option<u64>,
    pub activity: Vec<String>,
    pub chat: Vec<ChatLine>,
    pub date: String,
    pub time: String,
    pub now_ms: u64,
}

pub(crate) fn number(n: Option<u64>) -> String {
    let Some(n) = n else {
        return "—".to_owned();
    };
    let digits = n.to_string();
    let mut out = String::new();
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i) % 3 == 0 {
            out.push('\u{202F}');
        }
        out.push(c);
    }
    out
}

pub fn uptime(s: u64) -> String {
    format!("{:02}:{:02}:{:02}", s / 3600, (s / 60) % 60, s % 60)
}

// [RND-22]
pub fn render_text(width: u32, height: u32, text: &str, size: f32, color: [u8; 3]) -> Canvas2D {
    let mut c = Canvas2D::new(width, height);
    let line_h = size * 1.25;
    let mut baseline = size;
    for line in wrap(text, size, width as f32 - 4.0) {
        if baseline > height as f32 + size {
            break;
        }
        c.text(
            2.0,
            baseline,
            size,
            [color[0], color[1], color[2], 255],
            &line,
        );
        baseline += line_h;
    }
    c
}

// [RND-25]
pub fn render_notice(width: u32, height: u32, title: &str, detail: &str) -> Canvas2D {
    let mut c = Canvas2D::new(width, height);
    let w = c.width as f32;
    let h = c.height as f32;
    let size = (h / 6.0).clamp(12.0, 48.0);
    c.round_rect(0.0, 0.0, w, h, size * 0.6, PANEL);
    c.text(size, h / 2.0 - size * 0.2, size, TEXT, title);
    let mut base = h / 2.0 + size * 1.0;
    for line in wrap(detail, size * 0.7, w - size * 2.0) {
        c.text(size, base, size * 0.7, MUTED, &line);
        base += size * 0.9;
    }
    c
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nombres_et_duree() {
        assert_eq!(number(Some(1234567)), "1\u{202F}234\u{202F}567");
        assert_eq!(number(Some(12)), "12");
        assert_eq!(number(None), "—");
        assert_eq!(uptime(3725), "01:02:05");
    }
}
