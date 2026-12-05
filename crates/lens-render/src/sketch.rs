use lens_core::{CANVAS_W, DrawTool, Stroke};

use crate::draw::Canvas2D;

const HIGHLIGHT_ALPHA: u8 = 100;

// [RND-45]
pub fn render_drawing(width: u32, height: u32, strokes: &[Stroke]) -> Canvas2D {
    let mut canvas = Canvas2D::new(width, height);
    let k = canvas.width as f32 / CANVAS_W;
    for s in strokes {
        let [r, g, b] = s.color;
        if s.tool == DrawTool::Text {
            let size = s.text_size() * k;
            let p = s.points.first().copied().unwrap_or_default();
            let shadow = [0, 0, 0, 140];
            canvas.text(p[0] * k + 2.0, p[1] * k + 2.0, size, shadow, &s.text);
            canvas.text(p[0] * k, p[1] * k, size, [r, g, b, 255], &s.text);
            continue;
        }
        let (alpha, width) = if s.tool == DrawTool::Highlighter {
            (HIGHLIGHT_ALPHA, s.width * 3.0)
        } else {
            (255, s.width)
        };
        let segments: Vec<([f32; 2], [f32; 2])> = s
            .segments()
            .into_iter()
            .map(|(a, b)| ([a[0] * k, a[1] * k], [b[0] * k, b[1] * k]))
            .collect();
        stroke_segments(
            &mut canvas,
            &segments,
            (width * k).max(1.0),
            [r, g, b, alpha],
        );
    }
    canvas
}

// [RND-46]
fn stroke_segments(
    canvas: &mut Canvas2D,
    segments: &[([f32; 2], [f32; 2])],
    width: f32,
    color: [u8; 4],
) {
    let radius = width / 2.0;
    let pad = radius + 1.0;
    let (mut x0, mut y0, mut x1, mut y1) = (f32::MAX, f32::MAX, f32::MIN, f32::MIN);
    for (a, b) in segments {
        x0 = x0.min(a[0]).min(b[0]);
        y0 = y0.min(a[1]).min(b[1]);
        x1 = x1.max(a[0]).max(b[0]);
        y1 = y1.max(a[1]).max(b[1]);
    }
    let bx0 = ((x0 - pad).floor() as i32).max(0);
    let by0 = ((y0 - pad).floor() as i32).max(0);
    let bx1 = ((x1 + pad).ceil() as i32).min(canvas.width as i32);
    let by1 = ((y1 + pad).ceil() as i32).min(canvas.height as i32);
    if bx1 <= bx0 || by1 <= by0 {
        return;
    }
    let bw = (bx1 - bx0) as usize;
    let mut mask = vec![0.0f32; bw * (by1 - by0) as usize];
    for (a, b) in segments {
        let sx0 = ((a[0].min(b[0]) - pad).floor() as i32).max(bx0);
        let sy0 = ((a[1].min(b[1]) - pad).floor() as i32).max(by0);
        let sx1 = ((a[0].max(b[0]) + pad).ceil() as i32).min(bx1);
        let sy1 = ((a[1].max(b[1]) + pad).ceil() as i32).min(by1);
        for py in sy0..sy1 {
            for px in sx0..sx1 {
                let c = [px as f32 + 0.5, py as f32 + 0.5];
                let d = lens_core::distance_to_segment(c, *a, *b);
                let cov = (radius + 0.5 - d).clamp(0.0, 1.0);
                if cov > 0.0 {
                    let i = (py - by0) as usize * bw + (px - bx0) as usize;
                    if cov > mask[i] {
                        mask[i] = cov;
                    }
                }
            }
        }
    }
    for (i, &cov) in mask.iter().enumerate() {
        if cov > 0.0 {
            let x = bx0 + (i % bw) as i32;
            let y = by0 + (i / bw) as i32;
            canvas.blend(x, y, color, cov);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pixel(c: &Canvas2D, x: u32, y: u32) -> [u8; 4] {
        let i = ((y * c.width + x) * 4) as usize;
        [c.rgba[i], c.rgba[i + 1], c.rgba[i + 2], c.rgba[i + 3]]
    }

    fn stroke(tool: DrawTool, points: Vec<[f32; 2]>) -> Stroke {
        Stroke {
            id: 1,
            tool,
            color: [255, 0, 0],
            width: 8.0,
            points,
            text: String::new(),
        }
    }

    #[test]
    fn trait_a_la_bonne_place() {
        let c = render_drawing(
            960,
            540,
            &[stroke(
                DrawTool::Pen,
                vec![[100.0, 100.0], [300.0, 100.0], [300.0, 300.0]],
            )],
        );
        assert_eq!(pixel(&c, 100, 50), [255, 0, 0, 255]);
        assert_eq!(pixel(&c, 150, 100), [255, 0, 0, 255]);
        assert_eq!(pixel(&c, 100, 100)[3], 0);
        assert_eq!(pixel(&c, 100, 60)[3], 0);
    }

    #[test]
    fn surligneur_sans_double_couche() {
        let c = render_drawing(
            1920,
            1080,
            &[stroke(
                DrawTool::Highlighter,
                vec![
                    [100.0, 100.0],
                    [200.0, 100.0],
                    [100.0, 100.0],
                    [200.0, 100.0],
                ],
            )],
        );
        assert_eq!(pixel(&c, 150, 100), [255, 0, 0, HIGHLIGHT_ALPHA]);
    }

    #[test]
    fn rectangle_vide_au_centre() {
        let c = render_drawing(
            1920,
            1080,
            &[stroke(DrawTool::Rect, vec![[100.0, 100.0], [400.0, 300.0]])],
        );
        assert_eq!(pixel(&c, 250, 100)[3], 255);
        assert_eq!(pixel(&c, 400, 200)[3], 255);
        assert_eq!(pixel(&c, 250, 200)[3], 0);
    }
}
