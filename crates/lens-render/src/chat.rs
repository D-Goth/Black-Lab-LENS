use lens_core::{ChatStyle, is_known_bot};

use crate::draw::{Canvas2D, measure};
use crate::fx::{RefletLook, glow, with_alpha};
use crate::overlay::{ChatLine, OverlayData};
use crate::sources::parse_hex_color;

const SLIDE_IN_S: f32 = 0.25;
const FADE_OUT_S: f32 = 0.4;
const GLOW_FROM_S: f32 = 0.05;
const GLOW_TO_S: f32 = 0.85;

// [RND-56]
#[derive(Debug, Clone, PartialEq)]
pub struct ChatLook {
    list: bool,
    top: bool,
    right: bool,
    brand: [u8; 3],
    bubble: [u8; 3],
    text: [u8; 3],
    panel: bool,
    fade_s: Option<f32>,
    max: usize,
    hide_bots: bool,
    glow: bool,
    reflet: RefletLook,
    timestamp: bool,
    hard_wrap: bool,
}

pub fn chat_look(s: &ChatStyle) -> ChatLook {
    let brand = parse_hex_color(&s.brand).unwrap_or([255, 22, 84]);
    ChatLook {
        list: s.layout == "list",
        top: s.anchor.starts_with("top"),
        right: s.anchor.ends_with("right"),
        brand,
        bubble: parse_hex_color(&s.bubble_color).unwrap_or([18, 18, 22]),
        text: parse_hex_color(&s.text_color).unwrap_or([244, 244, 245]),
        panel: s.panel,
        fade_s: s.fade.then_some(s.fade_delay.clamp(2, 120) as f32),
        max: s.max_messages.clamp(1, lens_core::CHAT_MAX_MESSAGES) as usize,
        hide_bots: s.hide_bots,
        glow: s.glow,
        reflet: RefletLook::parse(
            &s.reflet,
            &s.reflet_color,
            brand,
            s.reflet_int,
            s.reflet_speed,
        ),
        timestamp: s.timestamp,
        hard_wrap: s.prevent_clipping,
    }
}

fn age_s(d: &OverlayData, line: &ChatLine) -> f32 {
    d.now_ms.saturating_sub(line.at_ms) as f32 / 1000.0
}

// [RND-57]
fn visible<'a>(look: &ChatLook, d: &'a OverlayData) -> Vec<(&'a ChatLine, f32)> {
    d.chat
        .iter()
        .filter(|l| !(look.hide_bots && is_known_bot(&l.user)))
        .map(|l| (l, age_s(d, l)))
        .filter(|(_, age)| look.fade_s.is_none_or(|f| *age < f + FADE_OUT_S))
        .take(look.max)
        .collect()
}

// [RND-58]
pub fn chat_tick(look: &ChatLook, d: &OverlayData) -> u64 {
    let shown = visible(look, d);
    let moving = shown
        .iter()
        .any(|(_, age)| *age < GLOW_TO_S + 0.05 || look.fade_s.is_some_and(|f| *age >= f));
    if moving || (look.reflet.animated() && !shown.is_empty()) {
        d.now_ms / 33
    } else {
        shown.len() as u64 | 1 << 62
    }
}

// [RND-59]
fn wrap_after(prefix: f32, text: &str, size: f32, max: f32, hard: bool) -> Vec<String> {
    let mut words: Vec<String> = Vec::new();
    for word in text.split_whitespace() {
        if hard && measure(size, word) > max {
            let mut chunk = String::new();
            for ch in word.chars() {
                chunk.push(ch);
                if measure(size, &chunk) > max && chunk.chars().count() > 1 {
                    chunk.pop();
                    words.push(std::mem::take(&mut chunk));
                    chunk.push(ch);
                }
            }
            words.push(chunk);
        } else {
            words.push(word.to_owned());
        }
    }
    let mut lines = Vec::new();
    let mut line = String::new();
    let mut room = max - prefix;
    for word in words {
        let candidate = if line.is_empty() {
            word.clone()
        } else {
            format!("{line} {word}")
        };
        if measure(size, &candidate) <= room || (line.is_empty() && lines.is_empty() && room >= max)
        {
            line = candidate;
        } else if line.is_empty() && lines.is_empty() {
            lines.push(String::new());
            room = max;
            line = word;
        } else {
            lines.push(std::mem::take(&mut line));
            room = max;
            line = word;
        }
    }
    lines.push(line);
    lines
}

struct Block<'a> {
    line: &'a ChatLine,
    age: f32,
    rows: Vec<String>,
    stamp_row: bool,
    width: f32,
    height: f32,
}

// [RND-60]
pub fn render_chat(width: u32, height: u32, d: &OverlayData, look: &ChatLook) -> Canvas2D {
    let mut c = Canvas2D::new(width, height);
    let (w, h) = (c.width as f32, c.height as f32);
    let size = (w / 29.0).clamp(12.0, 48.0);
    let s = size / 13.0;
    let time_s = (d.now_ms % 3_600_000) as f32 / 1000.0;
    let margin = if look.glow || look.reflet.on() {
        size * 0.9
    } else {
        0.0
    };
    let (ppx, ppy) = if look.panel {
        (16.0 * s, 12.0 * s)
    } else {
        (0.0, 0.0)
    };
    let (bpx, bpy) = if look.list {
        (6.0 * s, 4.0 * s)
    } else {
        (12.0 * s, 6.0 * s)
    };
    let border = if look.list { 0.0 } else { 3.0 * s };
    let line_h = size * 1.4;
    let gap = if look.reflet.on() { 16.0 * s } else { 8.0 * s };
    let inner = (w - 2.0 * margin - 2.0 * ppx).max(size * 4.0);
    let text_max = inner - 2.0 * bpx - border;
    let stamp_size = size * 0.7;

    let mut blocks: Vec<Block> = Vec::new();
    let room = h - 2.0 * margin - 2.0 * ppy;
    let mut used = 0.0;
    for (line, age) in visible(look, d) {
        let author_w = measure(size, &line.user) + size * 0.3;
        let rows = wrap_after(author_w, &line.text, size, text_max, look.hard_wrap);
        let last_w = measure(size, rows.last().map_or("", String::as_str))
            + if rows.len() == 1 { author_w } else { 0.0 };
        let stamp_w = measure(stamp_size, &line.clock) + size * 0.4;
        let stamp_row = look.timestamp && last_w + stamp_w > text_max;
        let mut widest = rows
            .iter()
            .enumerate()
            .map(|(i, r)| measure(size, r) + if i == 0 { author_w } else { 0.0 })
            .fold(0.0f32, f32::max);
        if look.timestamp && !stamp_row {
            widest = widest.max(last_w + stamp_w);
        }
        let n_rows = rows.len() + usize::from(stamp_row);
        let height = n_rows as f32 * line_h + 2.0 * bpy;
        let width = if look.list {
            inner
        } else {
            (widest.min(text_max) + 2.0 * bpx + border).min(inner)
        };
        if !blocks.is_empty() && used + height + gap > room {
            break;
        }
        used += height + if blocks.is_empty() { 0.0 } else { gap };
        blocks.push(Block {
            line,
            age,
            rows,
            stamp_row,
            width,
            height,
        });
    }
    if blocks.is_empty() {
        return c;
    }
    blocks.reverse();

    let top = if look.top {
        margin + ppy
    } else {
        h - margin - ppy - used
    };
    if look.panel {
        c.round_rect(
            margin,
            top - ppy,
            w - 2.0 * margin,
            used + 2.0 * ppy,
            24.0 * s,
            [255, 255, 255, 15],
        );
        c.round_rect(
            margin + 1.0,
            top - ppy + 1.0,
            w - 2.0 * margin - 2.0,
            used + 2.0 * ppy - 2.0,
            23.0 * s,
            [0, 0, 0, 115],
        );
    }

    let mut y = top;
    for b in &blocks {
        let (alpha, dy) = phase(look, b.age, s);
        let x = if look.right {
            w - margin - ppx - b.width
        } else {
            margin + ppx
        };
        let by = y + dy;
        let rect = (x, by, b.width, b.height);
        look.reflet.halo_below(&mut c, rect, s, alpha, time_s);
        if look.glow && (GLOW_FROM_S..GLOW_TO_S).contains(&b.age) {
            let t = (b.age - GLOW_FROM_S) / (GLOW_TO_S - GLOW_FROM_S);
            let pulse = (t * std::f32::consts::PI).sin();
            glow(
                &mut c,
                rect,
                10.0 * s,
                look.brand,
                24.0 * s * (0.6 + 0.4 * pulse),
                0.75 * pulse * alpha,
            );
        }
        if look.list {
            c.round_rect(
                x,
                by + b.height - s,
                b.width,
                s.max(1.0),
                0.0,
                [255, 255, 255, (15.0 * alpha) as u8],
            );
        } else {
            c.round_rect(
                x,
                by,
                b.width,
                b.height,
                10.0 * s,
                with_alpha(look.brand, alpha),
            );
            c.round_rect(
                x + border,
                by,
                b.width - border,
                b.height,
                10.0 * s,
                with_alpha(look.bubble, 0.92 * alpha),
            );
        }
        let tx = x + border + bpx;
        let mut base = by + bpy + size * 1.05;
        let author = c.text(
            tx,
            base,
            size,
            with_alpha(b.line.color, alpha),
            &b.line.user,
        );
        let mut last_end = tx;
        for (i, row) in b.rows.iter().enumerate() {
            let start = if i == 0 { tx + author + size * 0.3 } else { tx };
            last_end = start + c.text(start, base, size, with_alpha(look.text, alpha), row);
            if i + 1 < b.rows.len() {
                base += line_h;
            }
        }
        if look.timestamp {
            let (sx, sy) = if b.stamp_row {
                (tx, base + line_h)
            } else {
                (last_end + size * 0.4, base)
            };
            c.text(
                sx,
                sy,
                stamp_size,
                with_alpha(look.text, 0.4 * alpha),
                &b.line.clock,
            );
        }
        look.reflet.edge(&mut c, rect, 12.0 * s, s, alpha, time_s);
        y += b.height + gap;
    }
    c
}

fn phase(look: &ChatLook, age: f32, s: f32) -> (f32, f32) {
    if let Some(f) = look.fade_s
        && age >= f
    {
        let t = ((age - f) / FADE_OUT_S).clamp(0.0, 1.0);
        return (1.0 - t, -10.0 * s * t);
    }
    if age < SLIDE_IN_S {
        let t = (age / SLIDE_IN_S).clamp(0.0, 1.0);
        return (t, 6.0 * s * (1.0 - t));
    }
    (1.0, 0.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn line(user: &str, at_ms: u64) -> ChatLine {
        ChatLine {
            user: user.into(),
            color: [255, 120, 0],
            text: "Salut tout le monde".into(),
            at_ms,
            clock: "21:30".into(),
        }
    }

    fn data(chat: Vec<ChatLine>, now_ms: u64) -> OverlayData {
        OverlayData {
            chat,
            now_ms,
            ..OverlayData::default()
        }
    }

    #[test]
    fn tri_des_messages() {
        let look = chat_look(&ChatStyle::default());
        let d = data(
            vec![
                line("dgoth", 99_000),
                line("Nightbot", 98_000),
                line("ancien", 95_000),
                line("vieux", 50_000),
            ],
            100_000,
        );
        let shown: Vec<&str> = visible(&look, &d)
            .iter()
            .map(|(l, _)| l.user.as_str())
            .collect();
        assert_eq!(shown, vec!["dgoth", "ancien"]);
        let mut keep = ChatStyle {
            fade: false,
            hide_bots: false,
            max_messages: 2,
            ..ChatStyle::default()
        };
        let shown = visible(&chat_look(&keep), &d);
        assert_eq!(shown.len(), 2);
        keep.max_messages = 30;
        assert_eq!(visible(&chat_look(&keep), &d).len(), 4);
    }

    #[test]
    fn rythme_de_redessin() {
        let look = chat_look(&ChatStyle::default());
        let fresh = data(vec![line("a", 100_000)], 100_300);
        assert_eq!(chat_tick(&look, &fresh), 100_300 / 33);
        let calm = data(vec![line("a", 100_000)], 105_000);
        let calm2 = data(vec![line("a", 100_000)], 106_000);
        assert_eq!(chat_tick(&look, &calm), chat_tick(&look, &calm2));
        let fading = data(vec![line("a", 100_000)], 112_100);
        assert_eq!(chat_tick(&look, &fading), 112_100 / 33);
        let rgb = chat_look(&ChatStyle {
            reflet: "rgb".into(),
            ..ChatStyle::default()
        });
        assert_eq!(chat_tick(&rgb, &calm), 105_000 / 33);
    }

    #[test]
    fn mots_trop_longs_coupes() {
        if crate::draw::system_font().is_none() {
            return;
        }
        let rows = wrap_after(0.0, &"a".repeat(200), 13.0, 100.0, true);
        assert!(rows.len() > 1);
        assert!(rows.iter().all(|r| measure(13.0, r) <= 100.0));
        let rows = wrap_after(0.0, &"a".repeat(200), 13.0, 100.0, false);
        assert_eq!(rows.len(), 1);
        let rows = wrap_after(90.0, "bonjour à tous", 13.0, 100.0, true);
        assert_eq!(rows[0], "");
    }

    #[test]
    fn chat_dessine_et_ancre() {
        if crate::draw::system_font().is_none() {
            return;
        }
        let d = data(vec![line("dgoth", 99_000)], 100_000);
        let style = ChatStyle {
            anchor: "top-right".into(),
            reflet: "rgb".into(),
            ..ChatStyle::default()
        };
        let c = render_chat(320, 360, &d, &chat_look(&style));
        let alpha = |x: u32, y: u32| c.rgba[((y * 320 + x) * 4 + 3) as usize];
        assert!(alpha(300, 40) > 0);
        assert_eq!(alpha(300, 350), 0);
        let low = render_chat(320, 360, &d, &chat_look(&ChatStyle::default()));
        assert!(low.rgba[((335 * 320 + 20) * 4 + 3) as usize] > 0);
        let empty = render_chat(320, 360, &data(vec![], 0), &chat_look(&style));
        assert!(empty.rgba.iter().all(|&v| v == 0));
    }
}
