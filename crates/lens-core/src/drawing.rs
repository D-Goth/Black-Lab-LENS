use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::scenes::{CANVAS_H, CANVAS_W};

pub const DRAW_MAX_STROKES: usize = 400;
pub const DRAW_MAX_POINTS: usize = 4096;
pub const DRAW_MAX_TEXT: usize = 200;
const MARGIN: f32 = 200.0;

// [COR-62]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum DrawTool {
    Pen,
    Highlighter,
    Line,
    Arrow,
    Rect,
    Text,
}

// [COR-63]
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Stroke {
    #[serde(default)]
    pub id: u32,
    pub tool: DrawTool,
    pub color: [u8; 3],
    pub width: f32,
    pub points: Vec<[f32; 2]>,
    #[serde(default)]
    pub text: String,
}

#[derive(Debug, Error, PartialEq, Eq)]
pub enum DrawError {
    #[error("tracé vide ou trop long")]
    Points,
    #[error("épaisseur invalide")]
    Width,
    #[error("texte vide ou trop long")]
    Text,
}

impl Stroke {
    // [COR-64]
    fn check(&mut self) -> Result<(), DrawError> {
        let needed = match self.tool {
            DrawTool::Pen | DrawTool::Highlighter | DrawTool::Text => 1,
            DrawTool::Line | DrawTool::Arrow | DrawTool::Rect => 2,
        };
        if self.points.len() < needed || self.points.len() > DRAW_MAX_POINTS {
            return Err(DrawError::Points);
        }
        if !self.width.is_finite() || !(1.0..=64.0).contains(&self.width) {
            return Err(DrawError::Width);
        }
        for p in &mut self.points {
            if !p[0].is_finite() || !p[1].is_finite() {
                return Err(DrawError::Points);
            }
            p[0] = p[0].clamp(-MARGIN, CANVAS_W + MARGIN);
            p[1] = p[1].clamp(-MARGIN, CANVAS_H + MARGIN);
        }
        if matches!(self.tool, DrawTool::Line | DrawTool::Arrow | DrawTool::Rect) {
            let last = self.points[self.points.len() - 1];
            self.points = vec![self.points[0], last];
        }
        if self.tool == DrawTool::Text {
            let text = self.text.trim();
            if text.is_empty() || text.chars().count() > DRAW_MAX_TEXT {
                return Err(DrawError::Text);
            }
            self.text = text.chars().filter(|c| !c.is_control()).collect();
            self.points.truncate(1);
        } else {
            self.text.clear();
        }
        Ok(())
    }

    // [COR-65]
    pub fn segments(&self) -> Vec<([f32; 2], [f32; 2])> {
        let p = &self.points;
        match self.tool {
            DrawTool::Text => Vec::new(),
            DrawTool::Rect if p.len() >= 2 => {
                let (a, b) = (p[0], p[1]);
                let (c, d) = ([b[0], a[1]], [a[0], b[1]]);
                vec![(a, c), (c, b), (b, d), (d, a)]
            }
            DrawTool::Arrow if p.len() >= 2 => {
                let (a, b) = (p[0], p[1]);
                let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
                let len = (dx * dx + dy * dy).sqrt().max(1e-3);
                let head = (self.width * 4.0).max(16.0).min(len * 0.6);
                let (ux, uy) = (dx / len, dy / len);
                let side = |s: f32| {
                    [
                        b[0] - head * (ux * 0.866 - s * uy * 0.5),
                        b[1] - head * (uy * 0.866 + s * ux * 0.5),
                    ]
                };
                vec![(a, b), (b, side(1.0)), (b, side(-1.0))]
            }
            _ if p.len() == 1 => vec![(p[0], p[0])],
            _ => p.windows(2).map(|w| (w[0], w[1])).collect(),
        }
    }

    // [COR-66]
    pub fn text_size(&self) -> f32 {
        (self.width * 6.0).clamp(18.0, 160.0)
    }

    fn hit(&self, at: [f32; 2], radius: f32) -> bool {
        if self.tool == DrawTool::Text {
            let p = self.points[0];
            let size = self.text_size();
            let w = size * 0.6 * self.text.chars().count() as f32;
            return at[0] >= p[0] - radius
                && at[0] <= p[0] + w + radius
                && at[1] >= p[1] - size - radius
                && at[1] <= p[1] + radius;
        }
        let reach = radius + self.width / 2.0;
        self.segments()
            .iter()
            .any(|(a, b)| distance_to_segment(at, *a, *b) <= reach)
    }
}

// [COR-67]
pub fn distance_to_segment(p: [f32; 2], a: [f32; 2], b: [f32; 2]) -> f32 {
    let (vx, vy) = (b[0] - a[0], b[1] - a[1]);
    let (wx, wy) = (p[0] - a[0], p[1] - a[1]);
    let len2 = vx * vx + vy * vy;
    let t = if len2 > 0.0 {
        ((wx * vx + wy * vy) / len2).clamp(0.0, 1.0)
    } else {
        0.0
    };
    let (dx, dy) = (wx - t * vx, wy - t * vy);
    (dx * dx + dy * dy).sqrt()
}

// [COR-68]
#[derive(Debug, Clone, Default, Serialize)]
pub struct Drawing {
    pub strokes: Vec<Stroke>,
    pub version: u64,
    #[serde(skip)]
    next_id: u32,
}

impl Drawing {
    pub fn add(&mut self, mut stroke: Stroke) -> Result<u32, DrawError> {
        stroke.check()?;
        self.next_id = self.next_id.wrapping_add(1).max(1);
        stroke.id = self.next_id;
        if self.strokes.len() >= DRAW_MAX_STROKES {
            self.strokes.remove(0);
        }
        self.strokes.push(stroke);
        self.version += 1;
        Ok(self.next_id)
    }

    pub fn undo(&mut self) -> bool {
        let done = self.strokes.pop().is_some();
        if done {
            self.version += 1;
        }
        done
    }

    pub fn clear(&mut self) -> bool {
        let done = !self.strokes.is_empty();
        self.strokes.clear();
        if done {
            self.version += 1;
        }
        done
    }

    // [COR-69]
    pub fn erase_at(&mut self, at: [f32; 2], radius: f32) -> usize {
        let before = self.strokes.len();
        let radius = radius.clamp(1.0, 200.0);
        self.strokes.retain(|s| !s.hit(at, radius));
        let removed = before - self.strokes.len();
        if removed > 0 {
            self.version += 1;
        }
        removed
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn stroke(tool: DrawTool, points: Vec<[f32; 2]>) -> Stroke {
        Stroke {
            id: 0,
            tool,
            color: [255, 0, 0],
            width: 6.0,
            points,
            text: String::new(),
        }
    }

    #[test]
    fn traces_controles() {
        let mut d = Drawing::default();
        assert_eq!(d.add(stroke(DrawTool::Pen, vec![])), Err(DrawError::Points));
        assert_eq!(
            d.add(stroke(DrawTool::Line, vec![[0.0, 0.0]])),
            Err(DrawError::Points)
        );
        let mut s = stroke(DrawTool::Pen, vec![[0.0, 0.0]]);
        s.width = 0.0;
        assert_eq!(d.add(s), Err(DrawError::Width));
        assert_eq!(
            d.add(stroke(DrawTool::Pen, vec![[f32::NAN, 0.0]])),
            Err(DrawError::Points)
        );
        assert_eq!(
            d.add(stroke(DrawTool::Text, vec![[10.0, 10.0]])),
            Err(DrawError::Text)
        );
        let id = d
            .add(stroke(
                DrawTool::Line,
                vec![[-900.0, 5.0], [50.0, 50.0], [9000.0, 40.0]],
            ))
            .unwrap();
        assert_eq!(id, 1);
        assert_eq!(d.strokes[0].points, vec![[-200.0, 5.0], [2120.0, 40.0]]);
        assert_eq!(d.version, 1);
    }

    #[test]
    fn annuler_effacer() {
        let mut d = Drawing::default();
        for _ in 0..3 {
            d.add(stroke(DrawTool::Pen, vec![[0.0, 0.0], [10.0, 0.0]]))
                .unwrap();
        }
        assert!(d.undo());
        assert_eq!(d.strokes.len(), 2);
        assert!(d.clear());
        assert!(!d.clear());
        assert!(!d.undo());
        assert_eq!(d.version, 5);
    }

    #[test]
    fn gomme() {
        let mut d = Drawing::default();
        d.add(stroke(DrawTool::Line, vec![[0.0, 0.0], [100.0, 0.0]]))
            .unwrap();
        d.add(stroke(DrawTool::Rect, vec![[200.0, 200.0], [300.0, 300.0]]))
            .unwrap();
        let mut t = stroke(DrawTool::Text, vec![[500.0, 500.0]]);
        t.text = "  Salut\u{7}  ".to_owned();
        d.add(t).unwrap();
        assert_eq!(d.strokes[2].text, "Salut");
        assert_eq!(d.erase_at([250.0, 250.0], 10.0), 0);
        assert_eq!(d.erase_at([50.0, 8.0], 6.0), 1);
        assert_eq!(d.erase_at([300.0, 250.0], 4.0), 1);
        assert_eq!(d.erase_at([520.0, 480.0], 4.0), 1);
        assert!(d.strokes.is_empty());
    }

    #[test]
    fn fleche_et_limite() {
        let a = stroke(DrawTool::Arrow, vec![[0.0, 0.0], [100.0, 0.0]]);
        let segs = a.segments();
        assert_eq!(segs.len(), 3);
        assert!(segs[1].1[0] < 100.0 && segs[1].1[1] != segs[2].1[1]);
        let mut d = Drawing::default();
        for _ in 0..DRAW_MAX_STROKES + 5 {
            d.add(stroke(DrawTool::Pen, vec![[0.0, 0.0]])).unwrap();
        }
        assert_eq!(d.strokes.len(), DRAW_MAX_STROKES);
        assert_eq!(d.strokes[0].id, 6);
        assert!((distance_to_segment([5.0, 5.0], [0.0, 0.0], [10.0, 0.0]) - 5.0).abs() < 1e-4);
    }
}
