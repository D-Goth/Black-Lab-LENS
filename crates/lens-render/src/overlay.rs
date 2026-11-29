use crate::draw::{Canvas2D, measure, wrap};

const PANEL: [u8; 4] = [14, 16, 26, 215];
const TEXT: [u8; 4] = [236, 238, 246, 255];
const MUTED: [u8; 4] = [160, 166, 186, 255];
const LIVE: [u8; 4] = [226, 64, 72, 255];
const OFF: [u8; 4] = [80, 86, 104, 255];
const ACCENT: [u8; 4] = [91, 124, 250, 255];

// [RND-20]
#[derive(Debug, Clone, PartialEq)]
pub struct ChatLine {
    pub user: String,
    pub color: [u8; 3],
    pub text: String,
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
}

fn number(n: Option<u64>) -> String {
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

// [RND-23]
pub fn render_gamebar(width: u32, height: u32, d: &OverlayData) -> Canvas2D {
    let mut c = Canvas2D::new(width, height);
    let w = c.width as f32;
    let h = c.height as f32;
    let pad = h * 0.18;
    c.round_rect(0.0, 0.0, w, h, h * 0.3, PANEL);
    let size = h * 0.34;
    let base = h / 2.0 + size * 0.36;

    let label = if d.live { "EN DIRECT" } else { "HORS LIGNE" };
    let pill_w = measure(size * 0.8, label) + size * 1.2;
    c.round_rect(
        pad,
        h * 0.25,
        pill_w,
        h * 0.5,
        h * 0.25,
        if d.live { LIVE } else { OFF },
    );
    c.text(
        pad + size * 0.6,
        base - size * 0.05,
        size * 0.8,
        TEXT,
        label,
    );
    let mut x = pad + pill_w + size;
    if let Some(up) = d.uptime_s {
        x += c.text(x, base, size, TEXT, &uptime(up)) + size * 1.2;
    }
    for (label, value) in [("Spectateurs", d.viewers), ("Followers", d.followers)] {
        x += c.text(x, base, size * 0.75, MUTED, label) + size * 0.4;
        x += c.text(x, base, size, TEXT, &number(value)) + size * 1.2;
    }

    let clock_w = measure(size, &d.time).max(measure(size * 0.65, &d.date));
    let clock_x = w - pad - clock_w;
    c.text(clock_x, h / 2.0 - size * 0.1, size * 0.65, MUTED, &d.date);
    c.text(clock_x, h / 2.0 + size * 0.95, size, TEXT, &d.time);

    if let Some(last) = d.activity.first() {
        let room = clock_x - x - size;
        if room > size * 4.0 {
            c.round_rect(x, h * 0.3, size * 0.3, h * 0.4, size * 0.15, ACCENT);
            let mut text = last.clone();
            while measure(size * 0.8, &text) > room - size && text.chars().count() > 1 {
                text.pop();
            }
            c.text(x + size * 0.7, base, size * 0.8, TEXT, &text);
        }
    }
    c
}

// [RND-24]
pub fn render_chat(width: u32, height: u32, d: &OverlayData) -> Canvas2D {
    let mut c = Canvas2D::new(width, height);
    let w = c.width as f32;
    let size = (w / 22.0).clamp(14.0, 40.0);
    let line_h = size * 1.3;
    let pad = size * 0.6;
    let mut blocks: Vec<(f32, &ChatLine, Vec<String>)> = Vec::new();
    for line in d.chat.iter().take(30) {
        let lines = wrap(&line.text, size, w - pad * 3.0);
        let block_h = line_h * (lines.len() as f32 + 1.0) + pad;
        blocks.push((block_h, line, lines));
    }
    let mut y = c.height as f32;
    for (block_h, line, lines) in blocks {
        y -= block_h + size * 0.4;
        if y < 0.0 {
            break;
        }
        c.round_rect(0.0, y, w, block_h, size * 0.5, PANEL);
        let [r, g, b] = line.color;
        c.text(pad, y + pad + size, size, [r, g, b, 255], &line.user);
        let mut base = y + pad + size + line_h;
        for l in &lines {
            c.text(pad, base, size, TEXT, l);
            base += line_h;
        }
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

    #[test]
    fn gamebar_et_chat_dessines() {
        if crate::draw::system_font().is_none() {
            return;
        }
        let d = OverlayData {
            live: true,
            uptime_s: Some(65),
            viewers: Some(42),
            followers: Some(1200),
            activity: vec!["Nouveau follower : Loïc".into()],
            chat: vec![ChatLine {
                user: "dgoth".into(),
                color: [255, 120, 0],
                text: "Salut tout le monde".into(),
            }],
            date: "dim. 29 nov.".into(),
            time: "05:45".into(),
        };
        let g = render_gamebar(960, 48, &d);
        assert!(
            g.rgba
                .chunks(4)
                .any(|p| p[0] > 200 && p[1] < 100 && p[3] == 255)
        );
        let chat = render_chat(320, 360, &d);
        assert!(chat.rgba.chunks(4).any(|p| p[3] > 0));
    }
}
