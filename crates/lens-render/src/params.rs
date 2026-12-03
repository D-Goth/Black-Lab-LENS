use lens_core::{Filter, FilterKind, SceneItem, Transform};

pub const ITEM_FLOATS: usize = 72;
pub const ITEM_BYTES: usize = ITEM_FLOATS * 4;

// [RND-01]
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Canvas {
    pub width: u32,
    pub height: u32,
}

fn value(f: &Filter, key: &str, default: f32) -> f32 {
    f.values
        .iter()
        .find(|(k, _)| k == key)
        .map_or(default, |(_, v)| *v)
}

// [RND-02]
pub fn uv_rect(t: &Transform, extra: [f32; 4], src_w: f32, src_h: f32) -> [f32; 4] {
    let w = src_w.max(1.0);
    let h = src_h.max(1.0);
    let left = (t.crop_left + extra[0]) / w;
    let top = (t.crop_top + extra[1]) / h;
    let right = 1.0 - (t.crop_right + extra[2]) / w;
    let bottom = 1.0 - (t.crop_bottom + extra[3]) / h;
    let clamp = |v: f32| v.clamp(0.0, 1.0);
    [
        clamp(left),
        clamp(top),
        clamp(right.max(left)),
        clamp(bottom.max(top)),
    ]
}

// [RND-03]
pub fn item_uniform(
    item: &SceneItem,
    filters: &[Filter],
    canvas: Canvas,
    source_size: (u32, u32),
    time: f32,
) -> [f32; ITEM_FLOATS] {
    let mut u = [0.0f32; ITEM_FLOATS];
    let t = &item.transform;
    let mut set = |vec: usize, values: [f32; 4]| {
        u[vec * 4..vec * 4 + 4].copy_from_slice(&values);
    };
    set(0, [t.x, t.y, t.width, t.height]);
    set(1, [canvas.width as f32, canvas.height as f32, time, 0.0]);
    let mut crop = [0.0f32; 4];
    let mut opacity = 1.0f32;
    let mut flags = [0.0f32; 4];
    let mut flags2 = [0.0f32; 4];
    let mut order = [0.0f32; 4];
    let mut sharp = [0.0f32; 4];
    let mut rank = 0.0f32;
    let mut place = |slot: usize, flag: f32| {
        if flag < 0.5 {
            order[slot] = rank;
            rank += 1.0;
        }
    };
    for f in filters.iter().filter(|f| f.enabled) {
        match f.kind {
            FilterKind::ColorCorrection => {
                place(1, flags[0]);
                flags[0] = 1.0;
                set(
                    4,
                    [
                        value(f, "brightness", 0.0),
                        value(f, "contrast", 0.0),
                        value(f, "saturation", 0.0),
                        value(f, "gamma", 0.0),
                    ],
                );
            }
            FilterKind::ChromaKey => {
                place(0, flags[1]);
                flags[1] = 1.0;
                set(
                    5,
                    [
                        value(f, "hue", 120.0),
                        value(f, "similarity", 400.0),
                        value(f, "smoothness", 80.0),
                        value(f, "spill", 100.0),
                    ],
                );
            }
            FilterKind::Look => {
                place(2, flags[2]);
                flags[2] = 1.0;
                set(
                    6,
                    [
                        value(f, "look", 1.0),
                        value(f, "strength", 80.0),
                        value(f, "vignette", 20.0),
                        value(f, "fade", 0.0),
                    ],
                );
                set(
                    7,
                    [value(f, "grain", 10.0), value(f, "warmth", 0.0), 0.0, 0.0],
                );
            }
            FilterKind::Slices => {
                flags[3] = 1.0;
                set(
                    8,
                    [
                        value(f, "count", 8.0),
                        value(f, "direction", 0.0),
                        value(f, "motion", 3.0),
                        value(f, "speed", 120.0),
                    ],
                );
                set(
                    9,
                    [
                        value(f, "offset", 60.0),
                        value(f, "random", 0.0),
                        value(f, "seed", 1.0),
                        value(f, "edges", 0.0),
                    ],
                );
                set(
                    10,
                    [
                        value(f, "look", 0.0),
                        value(f, "look_mode", 1.0),
                        value(f, "look_strength", 70.0),
                        value(f, "gap", 0.0),
                    ],
                );
            }
            FilterKind::Glitch => {
                flags2[0] = 1.0;
                set(
                    11,
                    [
                        value(f, "intensity", 40.0),
                        value(f, "frequency", 4.0),
                        value(f, "block", 32.0),
                        value(f, "rgb_shift", 6.0),
                    ],
                );
                set(
                    12,
                    [
                        value(f, "noise", 10.0),
                        value(f, "scanlines", 0.0),
                        value(f, "seed", 1.0),
                        0.0,
                    ],
                );
            }
            FilterKind::Scroll => {
                flags2[1] = 1.0;
                set(
                    15,
                    [value(f, "speed_x", 0.0), value(f, "speed_y", 0.0), 0.0, 0.0],
                );
            }
            FilterKind::Crop => {
                crop = [
                    crop[0] + value(f, "left", 0.0),
                    crop[1] + value(f, "top", 0.0),
                    crop[2] + value(f, "right", 0.0),
                    crop[3] + value(f, "bottom", 0.0),
                ];
            }
            FilterKind::Opacity => opacity *= value(f, "opacity", 100.0) / 100.0,
            FilterKind::Sharpen => {
                sharp = [value(f, "amount", 0.08).clamp(0.0, 1.0), 1.0, 0.0, 0.0];
            }
        }
    }
    set(
        2,
        uv_rect(t, crop, source_size.0 as f32, source_size.1 as f32),
    );
    set(
        3,
        [
            t.rotation,
            f32::from(u8::from(t.flip_h)),
            f32::from(u8::from(t.flip_v)),
            opacity.clamp(0.0, 1.0),
        ],
    );
    set(13, flags);
    set(14, flags2);
    set(16, order);
    set(17, sharp);
    u
}

pub fn to_bytes(u: &[f32; ITEM_FLOATS]) -> Vec<u8> {
    u.iter().flat_map(|v| v.to_le_bytes()).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use lens_core::{BlendMode, ScaleFilter};

    fn item() -> SceneItem {
        SceneItem {
            id: 1,
            source: 2,
            visible: true,
            locked: false,
            transform: Transform::default(),
            blend: BlendMode::Normal,
            scale_filter: ScaleFilter::Auto,
            group: None,
        }
    }

    #[test]
    fn rognage_cumule_transformation_et_filtre() {
        let t = Transform {
            crop_left: 100.0,
            ..Transform::default()
        };
        let uv = uv_rect(&t, [100.0, 0.0, 0.0, 540.0], 1000.0, 1080.0);
        assert_eq!(uv, [0.2, 0.0, 1.0, 0.5]);
    }

    #[test]
    fn filtres_desactives_ignores_et_opacite() {
        let filters = vec![
            Filter {
                id: 1,
                kind: FilterKind::Opacity,
                name: String::new(),
                enabled: true,
                values: vec![("opacity".into(), 50.0)],
            },
            Filter {
                id: 2,
                kind: FilterKind::Glitch,
                name: String::new(),
                enabled: false,
                values: Vec::new(),
            },
        ];
        let canvas = Canvas {
            width: 1920,
            height: 1080,
        };
        let u = item_uniform(&item(), &filters, canvas, (1920, 1080), 3.0);
        assert_eq!(u[15], 0.5);
        assert_eq!(u[56], 0.0);
        assert_eq!(u[6], 3.0);
        assert_eq!(to_bytes(&u).len(), ITEM_BYTES);
    }

    #[test]
    fn ordre_des_filtres_couleur_et_nettete() {
        let f = |id, kind| Filter {
            id,
            kind,
            name: String::new(),
            enabled: true,
            values: Vec::new(),
        };
        let canvas = Canvas {
            width: 1920,
            height: 1080,
        };
        let filters = vec![
            f(1, FilterKind::Look),
            f(2, FilterKind::Sharpen),
            f(3, FilterKind::ChromaKey),
            f(4, FilterKind::ColorCorrection),
        ];
        let u = item_uniform(&item(), &filters, canvas, (1920, 1080), 0.0);
        assert_eq!(&u[64..67], &[1.0, 2.0, 0.0]);
        assert_eq!(&u[68..70], &[0.08, 1.0]);
        let reversed: Vec<Filter> = filters.into_iter().rev().collect();
        let u = item_uniform(&item(), &reversed, canvas, (1920, 1080), 0.0);
        assert_eq!(&u[64..67], &[1.0, 0.0, 2.0]);
    }
}
