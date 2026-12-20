use lens_core::GamebarStyle;

use crate::draw::{Canvas2D, measure};
use crate::fx::{RefletLook, glow, with_alpha};
use crate::overlay::{OverlayData, number, uptime};
use crate::sources::parse_hex_color;

const WHITE: [u8; 3] = [255, 255, 255];

// [RND-61]
#[derive(Debug, Clone, PartialEq)]
pub struct GamebarLook {
    vertical: bool,
    brand: [u8; 3],
    bg: [u8; 3],
    opacity: f32,
    radius: f32,
    live_badge: bool,
    clock: bool,
    glow: bool,
    reflet: RefletLook,
}

pub fn gamebar_look(s: &GamebarStyle) -> GamebarLook {
    let brand = parse_hex_color(&s.brand).unwrap_or([255, 22, 84]);
    GamebarLook {
        vertical: s.model == "vertical",
        brand,
        bg: parse_hex_color(&s.bg).unwrap_or([0, 0, 0]),
        opacity: s.opacity.min(100) as f32 / 100.0,
        radius: s.radius.min(50) as f32,
        live_badge: s.live_badge,
        clock: s.clock,
        glow: s.glow,
        reflet: RefletLook::parse(
            &s.reflet,
            &s.reflet_color,
            brand,
            s.reflet_int,
            s.reflet_speed,
        ),
    }
}

// [RND-62]
pub fn gamebar_tick(look: &GamebarLook, d: &OverlayData, glow_amount: f32) -> u64 {
    let pulse = look.live_badge && d.live;
    let mut tick = 0;
    if pulse || look.reflet.animated() {
        tick = d.now_ms / 66;
    }
    if look.glow {
        tick = tick.wrapping_mul(64) + (glow_amount * 10.0).round() as u64;
    }
    tick
}

struct Frame<'a> {
    look: &'a GamebarLook,
    s: f32,
    time_s: f32,
    glow_amount: f32,
}

impl Frame<'_> {
    fn glass(&self, c: &mut Canvas2D, rect: (f32, f32, f32, f32)) {
        let (x, y, w, h) = rect;
        let r = (self.look.radius * self.s).min(h / 2.0).min(w / 2.0);
        self.look
            .reflet
            .halo_below(c, rect, self.s * 1.6, 1.0, self.time_s);
        if self.look.glow && self.glow_amount > 0.0 {
            glow(
                c,
                rect,
                r,
                self.look.brand,
                self.glow_amount * 20.0 * self.s,
                (self.glow_amount * 0.8).min(1.0),
            );
        }
        c.round_rect(x, y, w, h, r, [255, 255, 255, 26]);
        c.round_rect(
            x + 1.0,
            y + 1.0,
            w - 2.0,
            h - 2.0,
            (r - 1.0).max(0.0),
            with_alpha(self.look.bg, self.look.opacity),
        );
        self.look
            .reflet
            .edge(c, rect, 22.0 * self.s, self.s, 1.0, self.time_s);
    }

    fn live_badge(&self, c: &mut Canvas2D, x: f32, base: f32, size: f32) -> f32 {
        let s = size;
        let label = "LIVE";
        let w = s * 1.6 + measure(s, label) + s * 1.2;
        let h = s * 1.7;
        let top = base - s * 1.25;
        c.round_rect(x, top, w, h, h / 2.0, with_alpha(self.look.brand, 0.12));
        let pulse = 0.65 + 0.35 * (self.time_s * std::f32::consts::TAU / 1.6).cos();
        let r = s * 0.45 * (0.85 + 0.15 * pulse);
        let (cx, cy) = (x + s * 1.0, top + h / 2.0);
        c.round_rect(
            cx - r,
            cy - r,
            r * 2.0,
            r * 2.0,
            r,
            with_alpha(self.look.brand, 0.3 + 0.7 * pulse),
        );
        c.text(
            x + s * 1.75,
            base,
            s,
            with_alpha(self.look.brand, 1.0),
            label,
        );
        w
    }
}

fn fit(text: &str, size: f32, room: f32) -> String {
    let mut t = text.to_owned();
    while measure(size, &t) > room && t.chars().count() > 1 {
        t.pop();
    }
    if t.len() < text.len() {
        t.pop();
        t.push('…');
    }
    t
}

// [RND-63]
pub fn render_gamebar(
    width: u32,
    height: u32,
    d: &OverlayData,
    look: &GamebarLook,
    glow_amount: f32,
) -> Canvas2D {
    let mut c = Canvas2D::new(width, height);
    let (w, h) = (c.width as f32, c.height as f32);
    let time_s = (d.now_ms % 3_600_000) as f32 / 1000.0;
    if look.vertical {
        vertical(&mut c, w, h, d, look, glow_amount, time_s);
    } else {
        horizontal(&mut c, w, h, d, look, glow_amount, time_s);
    }
    c
}

fn horizontal(
    c: &mut Canvas2D,
    w: f32,
    h: f32,
    d: &OverlayData,
    look: &GamebarLook,
    glow_amount: f32,
    time_s: f32,
) {
    let fx = look.glow || look.reflet.on();
    let margin = if fx { (h * 0.18).min(w * 0.05) } else { 0.0 };
    let bar = (margin, margin * 0.6, w - margin * 2.0, h - margin * 1.6);
    let s = bar.3 / 46.0;
    let f = Frame {
        look,
        s,
        time_s,
        glow_amount,
    };
    f.glass(c, bar);
    let (bx, by, bw, bh) = bar;
    let value = bh * 0.44;
    let label = bh * 0.24;
    let base = by + bh / 2.0 + value * 0.36;
    let gap = 16.0 * s;
    let sep = |c: &mut Canvas2D, x: f32| {
        c.round_rect(
            x,
            by + bh * 0.24,
            s.max(1.0),
            bh * 0.52,
            0.0,
            [255, 255, 255, 20],
        );
    };
    let mut x = bx + 24.0 * s;
    let right_end = bx + bw - 24.0 * s;

    if look.clock {
        x += c.text(x, base, label, with_alpha(WHITE, 0.3), &d.date) + 6.0 * s;
        x += c.text(x, base, label, with_alpha(WHITE, 0.15), "|") + 6.0 * s;
        x += c.text(x, base, value * 0.78, with_alpha(WHITE, 0.7), &d.time) + gap;
        sep(c, x);
        x += gap;
    }
    for (v, l) in [(d.viewers, "VIEWERS"), (d.followers, "FOLLOWERS")] {
        x += c.text(x, base, value, with_alpha(look.brand, 1.0), &number(v)) + 6.0 * s;
        x += c.text(x, base, label, with_alpha(WHITE, 0.4), l) + gap;
        sep(c, x);
        x += gap;
    }

    let timer = uptime(d.uptime_s.unwrap_or(0));
    let timer_w = measure(value * 0.85, &timer);
    let badge_w = if look.live_badge && d.live {
        label * 1.6 + measure(label, "LIVE") + label * 1.2 + 8.0 * s
    } else {
        0.0
    };
    let tail = timer_w + badge_w + gap;
    let room = right_end - tail - x - gap;
    if room > label * 4.0 {
        let events: Vec<&String> = d.activity.iter().take(3).collect();
        if events.is_empty() {
            c.text(x, base, label, with_alpha(WHITE, 0.15), "En attente…");
        } else {
            let mut ex = x;
            for e in events {
                let left = x + room - ex;
                if left < label * 4.0 {
                    break;
                }
                let t = fit(e, label * 1.15, left);
                ex += c.text(ex, base, label * 1.15, with_alpha(WHITE, 0.6), &t) + 12.0 * s;
            }
        }
        sep(c, x + room + gap * 0.5);
    }
    let mut tx = right_end - tail + gap;
    if badge_w > 0.0 {
        tx += f.live_badge(c, tx, base, label) + 8.0 * s;
    }
    c.text(tx, base, value * 0.85, with_alpha(look.brand, 1.0), &timer);
}

fn vertical(
    c: &mut Canvas2D,
    w: f32,
    h: f32,
    d: &OverlayData,
    look: &GamebarLook,
    glow_amount: f32,
    time_s: f32,
) {
    let fx = look.glow || look.reflet.on();
    let margin = if fx { w * 0.06 } else { 0.0 };
    let s = (w - margin * 2.0) / 280.0;
    let gap = if look.reflet.on() { 30.0 * s } else { 12.0 * s };
    let inner_h = h - margin * 2.0 - gap * 2.0;
    let heights = [inner_h * 0.42, inner_h * 0.36, inner_h * 0.22];
    let f = Frame {
        look,
        s,
        time_s,
        glow_amount,
    };
    let x = margin;
    let cw = w - margin * 2.0;
    let mut y = margin;
    let center = |c: &mut Canvas2D, text: &str, size: f32, base: f32, color: [u8; 4]| {
        let tw = measure(size, text);
        c.text(x + (cw - tw) / 2.0, base, size, color, text)
    };
    let title_size = 10.0 * s;
    let titles = ["EN DIRECT", "ACTIVITÉ RÉCENTE", "DURÉE DU STREAM"];
    for (i, ch) in heights.iter().enumerate() {
        let rect = (x, y, cw, *ch);
        f.glass(c, rect);
        let title_base = y + 18.0 * s + title_size;
        center(c, titles[i], title_size, title_base, with_alpha(WHITE, 0.3));
        c.round_rect(
            x + 22.0 * s,
            title_base + 6.0 * s,
            cw - 44.0 * s,
            s.max(1.0),
            0.0,
            [255, 255, 255, 15],
        );
        let body = title_base + 6.0 * s;
        let room = y + ch - body;
        match i {
            0 => {
                let big = (52.0 * s).min(room * 0.4);
                let mut base = body + big * 1.05;
                center(
                    c,
                    &number(d.viewers),
                    big,
                    base,
                    with_alpha(look.brand, 1.0),
                );
                base += 14.0 * s + big * 0.2;
                let follow = format!("{} followers", number(d.followers));
                center(c, &follow, 14.0 * s, base, with_alpha(look.brand, 0.9));
                if look.clock {
                    base += 22.0 * s;
                    let clock = format!("{}  |  {}", d.date, d.time);
                    center(c, &clock, 13.0 * s, base, with_alpha(WHITE, 0.6));
                }
                if look.live_badge && d.live {
                    base += 26.0 * s;
                    let bw = 10.0 * s * 1.6 + measure(10.0 * s, "LIVE") + 12.0 * s;
                    f.live_badge(c, x + (cw - bw) / 2.0, base, 10.0 * s);
                }
            }
            1 => {
                let size = 13.0 * s;
                let mut base = body + size * 1.6;
                if d.activity.is_empty() {
                    center(
                        c,
                        "En attente d'événements…",
                        12.0 * s,
                        base,
                        with_alpha(WHITE, 0.15),
                    );
                }
                for e in &d.activity {
                    if base > y + ch - 10.0 * s {
                        break;
                    }
                    let t = fit(e, size, cw - 44.0 * s);
                    c.text(x + 22.0 * s, base, size, with_alpha(WHITE, 0.7), &t);
                    base += size * 1.7;
                }
            }
            _ => {
                let size = (29.0 * s).min(room * 0.6);
                let timer = uptime(d.uptime_s.unwrap_or(0));
                center(
                    c,
                    &timer,
                    size,
                    body + (room + size * 0.7) / 2.0,
                    with_alpha(look.brand, 1.0),
                );
            }
        }
        y += ch + gap;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn data(now_ms: u64, live: bool) -> OverlayData {
        OverlayData {
            live,
            uptime_s: Some(65),
            viewers: Some(42),
            followers: Some(1200),
            activity: vec!["Nouveau follower : Loïc".into()],
            now_ms,
            date: "21/12/2026".into(),
            time: "21:30".into(),
            ..OverlayData::default()
        }
    }

    #[test]
    fn rythme_de_la_gamebar() {
        let calm = gamebar_look(&GamebarStyle {
            live_badge: false,
            ..GamebarStyle::default()
        });
        assert_eq!(gamebar_tick(&calm, &data(1000, true), 0.0), 0);
        let live = gamebar_look(&GamebarStyle::default());
        assert_ne!(
            gamebar_tick(&live, &data(1000, true), 0.0),
            gamebar_tick(&live, &data(1100, true), 0.0)
        );
        let glow = gamebar_look(&GamebarStyle {
            live_badge: false,
            glow: true,
            ..GamebarStyle::default()
        });
        assert_ne!(
            gamebar_tick(&glow, &data(0, false), 0.5),
            gamebar_tick(&glow, &data(0, false), 1.5)
        );
    }

    #[test]
    fn deux_modeles_dessines() {
        if crate::draw::system_font().is_none() {
            return;
        }
        let brand_on = |c: &Canvas2D| {
            c.rgba
                .chunks(4)
                .any(|p| p[0] > 200 && p[1] < 80 && p[2] > 40 && p[3] > 200)
        };
        let h = render_gamebar(
            1280,
            64,
            &data(0, true),
            &gamebar_look(&GamebarStyle::default()),
            0.0,
        );
        assert!(brand_on(&h));
        let v = render_gamebar(
            280,
            560,
            &data(0, true),
            &gamebar_look(&GamebarStyle {
                model: "vertical".into(),
                reflet: "rgb".into(),
                glow: true,
                ..GamebarStyle::default()
            }),
            1.5,
        );
        assert!(brand_on(&v));
        assert_eq!(v.rgba[3], 0);
    }
}
