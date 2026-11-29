#![allow(clippy::unwrap_used, clippy::expect_used)]

use lens_core::{
    BlendMode, Filter, FilterKind, ScaleFilter, Scene, SceneItem, Source, SourceKind, Transform,
};
use lens_render::{Canvas, Compositor, RenderError, color_image};

fn compositor() -> Option<Compositor> {
    match Compositor::new(Canvas {
        width: 64,
        height: 32,
    }) {
        Ok(c) => Some(c),
        Err(RenderError::NoAdapter(_)) => {
            eprintln!("pas de carte graphique : test ignoré");
            None
        }
        Err(e) => panic!("{e}"),
    }
}

fn item(id: u32, source: u32, t: Transform, blend: BlendMode) -> SceneItem {
    SceneItem {
        id,
        source,
        visible: true,
        locked: false,
        transform: t,
        blend,
        scale_filter: ScaleFilter::Auto,
    }
}

fn source(id: u32, color: &str, filters: Vec<Filter>) -> Source {
    Source {
        id,
        name: format!("s{id}"),
        kind: SourceKind::Color {
            color: color.into(),
            width: 4,
            height: 4,
        },
        filters,
    }
}

fn px(rgba: &[u8], w: u32, x: u32, y: u32) -> [u8; 4] {
    let i = ((y * w + x) * 4) as usize;
    [rgba[i], rgba[i + 1], rgba[i + 2], rgba[i + 3]]
}

#[test]
fn position_ordre_et_opacite() {
    let Some(mut c) = compositor() else { return };
    let (w, h, red) = color_image("#ff0000").unwrap();
    let (_, _, blue) = color_image("#0000ff").unwrap();
    c.upload(1, w, h, &red).unwrap();
    c.upload(2, w, h, &blue).unwrap();
    let half = Transform {
        x: 0.0,
        y: 0.0,
        width: 960.0,
        height: 1080.0,
        ..Transform::default()
    };
    let full = Transform {
        x: 0.0,
        y: 0.0,
        width: 1920.0,
        height: 1080.0,
        ..Transform::default()
    };
    let opacity = Filter {
        id: 9,
        kind: FilterKind::Opacity,
        name: String::new(),
        enabled: true,
        values: vec![("opacity".into(), 50.0)],
    };
    let scene = Scene {
        id: 1,
        name: "A".into(),
        items: vec![
            item(10, 2, half, BlendMode::Normal),
            item(11, 1, full, BlendMode::Normal),
        ],
        filters: vec![],
    };
    let sources = vec![
        source(1, "#ff0000", vec![]),
        source(2, "#0000ff", vec![opacity]),
    ];
    let frame = c.render(&scene, &sources, 0.0).unwrap();
    assert_eq!(frame.rgba.len(), 64 * 32 * 4);
    let right = px(&frame.rgba, 64, 50, 16);
    assert_eq!(&right[..3], &[255, 0, 0]);
    let left = px(&frame.rgba, 64, 10, 16);
    assert!(
        (120..=135).contains(&left[0]) && (120..=135).contains(&left[2]),
        "{left:?}"
    );
}

#[test]
fn masque_et_addition() {
    let Some(mut c) = compositor() else { return };
    let (w, h, red) = color_image("#800000").unwrap();
    c.upload(1, w, h, &red).unwrap();
    let full = Transform {
        x: 0.0,
        y: 0.0,
        width: 1920.0,
        height: 1080.0,
        ..Transform::default()
    };
    let mut scene = Scene {
        id: 1,
        name: "A".into(),
        items: vec![
            item(10, 1, full, BlendMode::Additive),
            item(11, 1, full, BlendMode::Normal),
        ],
        filters: vec![],
    };
    let sources = vec![source(1, "#800000", vec![])];
    let frame = c.render(&scene, &sources, 0.0).unwrap();
    let p = px(&frame.rgba, 64, 5, 5);
    assert!(p[0] >= 254, "{p:?}");
    scene.items[0].visible = false;
    scene.items[1].visible = false;
    let frame = c.render(&scene, &sources, 0.0).unwrap();
    assert_eq!(&px(&frame.rgba, 64, 5, 5)[..3], &[0, 0, 0]);
}
