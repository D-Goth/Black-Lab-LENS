#![allow(clippy::unwrap_used, clippy::expect_used)]

use lens_core::{
    BlendMode, Filter, FilterKind, ScaleFilter, Scene, SceneCollection, SceneItem, Source,
    SourceKind, Transform,
};
use lens_render::{Canvas, Compositor, ProgramView, RenderError, Transition, color_image};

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
        group: None,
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

fn coll(scenes: Vec<Scene>, sources: Vec<Source>) -> SceneCollection {
    SceneCollection {
        scenes,
        sources,
        active: 1,
        next_id: 100,
        ..SceneCollection::default()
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
        groups: vec![],
    };
    let sources = vec![
        source(1, "#ff0000", vec![]),
        source(2, "#0000ff", vec![opacity]),
    ];
    let frame = c.render(&coll(vec![scene], sources), 1, 0.0).unwrap();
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
        groups: vec![],
    };
    let sources = vec![source(1, "#800000", vec![])];
    let frame = c
        .render(&coll(vec![scene.clone()], sources.clone()), 1, 0.0)
        .unwrap();
    let p = px(&frame.rgba, 64, 5, 5);
    assert!(p[0] >= 254, "{p:?}");
    scene.items[0].visible = false;
    scene.items[1].visible = false;
    let frame = c.render(&coll(vec![scene], sources), 1, 0.0).unwrap();
    assert_eq!(&px(&frame.rgba, 64, 5, 5)[..3], &[0, 0, 0]);
}

#[test]
fn scene_dans_une_scene() {
    let Some(mut c) = compositor() else { return };
    let (w, h, red) = color_image("#ff0000").unwrap();
    c.upload(1, w, h, &red).unwrap();
    let half = Transform {
        x: 0.0,
        y: 0.0,
        width: 960.0,
        height: 1080.0,
        ..Transform::default()
    };
    let camera = Scene {
        id: 2,
        name: "Caméra".into(),
        items: vec![item(20, 1, half, BlendMode::Normal)],
        filters: vec![],
        groups: vec![],
    };
    let main = Scene {
        id: 1,
        name: "Principale".into(),
        items: vec![item(10, 5, Transform::default(), BlendMode::Normal)],
        filters: vec![],
        groups: vec![],
    };
    let nested = Source {
        id: 5,
        name: "Caméra".into(),
        kind: SourceKind::Scene { scene: 2 },
        filters: vec![],
    };
    let frame = c
        .render(
            &coll(
                vec![main, camera],
                vec![source(1, "#ff0000", vec![]), nested],
            ),
            1,
            0.0,
        )
        .unwrap();
    assert_eq!(&px(&frame.rgba, 64, 10, 16)[..3], &[255, 0, 0]);
    assert_eq!(&px(&frame.rgba, 64, 50, 16)[..3], &[0, 0, 0]);
}

#[test]
fn video_i420_convertie_sur_la_carte() {
    let Some(mut c) = compositor() else { return };
    let (w, h) = (8u32, 4u32);
    let mut data = vec![63u8; (w * h) as usize];
    data.extend(vec![102u8; (w * h / 4) as usize]);
    data.extend(vec![240u8; (w * h / 4) as usize]);
    c.upload_i420(1, w, h, &data).unwrap();
    assert!(c.upload_i420(1, 7, 4, &data).is_err());
    let scene = Scene {
        id: 1,
        name: "A".into(),
        items: vec![item(10, 1, Transform::default(), BlendMode::Normal)],
        filters: vec![],
        groups: vec![],
    };
    let frame = c
        .render(
            &coll(vec![scene], vec![source(1, "#000000", vec![])]),
            1,
            0.0,
        )
        .unwrap();
    let p = px(&frame.rgba, 64, 30, 16);
    assert!(p[0] > 245 && p[1] < 10 && p[2] < 10, "{p:?}");
}

#[test]
fn transitions_et_apercu_studio() {
    let Some(mut c) = compositor() else { return };
    let (w, h, red) = color_image("#ff0000").unwrap();
    c.upload(1, w, h, &red).unwrap();
    let (w, h, blue) = color_image("#0000ff").unwrap();
    c.upload(2, w, h, &blue).unwrap();
    let a = Scene {
        id: 1,
        name: "A".into(),
        items: vec![item(10, 1, Transform::default(), BlendMode::Normal)],
        filters: vec![],
        groups: vec![],
    };
    let b = Scene {
        id: 2,
        name: "B".into(),
        items: vec![item(11, 2, Transform::default(), BlendMode::Normal)],
        filters: vec![],
        groups: vec![],
    };
    let all = coll(
        vec![a, b],
        vec![source(1, "#ff0000", vec![]), source(2, "#0000ff", vec![])],
    );
    let fade = c
        .render_transition(&all, 1, 2, Transition::Fade, 0.5, 0.0)
        .unwrap();
    let p = px(&fade.rgba, 64, 32, 16);
    assert!(
        p[0] > 100 && p[0] < 160 && p[2] > 100 && p[2] < 160,
        "{p:?}"
    );
    let black = c
        .render_transition(&all, 1, 2, Transition::Black, 0.5, 0.0)
        .unwrap();
    assert!(px(&black.rgba, 64, 32, 16)[..3].iter().all(|v| *v < 10));
    let slide = c
        .render_transition(&all, 1, 2, Transition::Slide, 0.5, 0.0)
        .unwrap();
    assert_eq!(&px(&slide.rgba, 64, 8, 16)[..3], &[255, 0, 0]);
    assert_eq!(&px(&slide.rgba, 64, 56, 16)[..3], &[0, 0, 255]);
    let small = c.render_preview(&all, 2, 0.0).unwrap();
    assert_eq!((small.width, small.height), (640, 360));
    assert_eq!(&px(&small.rgba, 640, 320, 180)[..3], &[0, 0, 255]);
    let normal = c.render(&all, 1, 0.0).unwrap();
    assert_eq!(&px(&normal.rgba, 64, 32, 16)[..3], &[255, 0, 0]);
}

#[test]
fn filtres_de_scene_et_scene_imbriquee() {
    let Some(mut c) = compositor() else { return };
    let (w, h, red) = color_image("#ff0000").unwrap();
    c.upload(1, w, h, &red).unwrap();
    let half = Filter {
        id: 50,
        kind: FilterKind::Opacity,
        name: String::new(),
        enabled: true,
        values: vec![("opacity".into(), 50.0)],
    };
    let inner = Scene {
        id: 2,
        name: "Caméra".into(),
        items: vec![item(20, 1, Transform::default(), BlendMode::Normal)],
        filters: vec![half.clone()],
        groups: vec![],
    };
    let main = Scene {
        id: 1,
        name: "Principale".into(),
        items: vec![item(10, 5, Transform::default(), BlendMode::Normal)],
        filters: vec![],
        groups: vec![],
    };
    let nested = Source {
        id: 5,
        name: "Caméra".into(),
        kind: SourceKind::Scene { scene: 2 },
        filters: vec![],
    };
    let all = coll(
        vec![main, inner.clone()],
        vec![source(1, "#ff0000", vec![]), nested],
    );
    let frame = c.render(&all, 1, 0.0).unwrap();
    let p = px(&frame.rgba, 64, 32, 16);
    assert!(p[0] > 110 && p[0] < 145, "{p:?}");
    let alone = coll(vec![inner], vec![source(1, "#ff0000", vec![])]);
    let frame = c.render(&alone, 2, 0.0).unwrap();
    let p = px(&frame.rgba, 64, 32, 16);
    assert!(p[0] > 110 && p[0] < 145, "{p:?}");
}

#[test]
fn sortie_nv12_et_apercu_reduit() {
    let Some(mut c) = compositor() else { return };
    let (w, h, red) = color_image("#ff0000").unwrap();
    let (_, _, white) = color_image("#ffffff").unwrap();
    c.upload(1, w, h, &red).unwrap();
    c.upload(2, w, h, &white).unwrap();
    let left = Transform {
        x: 0.0,
        y: 0.0,
        width: 960.0,
        height: 1080.0,
        ..Transform::default()
    };
    let right = Transform { x: 960.0, ..left };
    let scene = Scene {
        id: 1,
        name: "A".into(),
        items: vec![
            item(10, 1, left, BlendMode::Normal),
            item(11, 2, right, BlendMode::Normal),
        ],
        filters: vec![],
        groups: vec![],
    };
    let all = coll(
        vec![scene],
        vec![source(1, "#ff0000", vec![]), source(2, "#ffffff", vec![])],
    );
    let (nv12, small) = c
        .program(&all, ProgramView::Scene(1), 0.0, true, Some((16, 8)))
        .unwrap();
    let nv12 = nv12.unwrap();
    assert_eq!((nv12.width, nv12.height), (64, 32));
    assert_eq!(nv12.data.len(), 64 * 32 * 3 / 2);
    let near = |a: u8, b: u8| a.abs_diff(b) <= 2;
    let y_red = nv12.data[(16 * 64 + 10) as usize];
    let y_white = nv12.data[(16 * 64 + 50) as usize];
    assert!(near(y_red, 63), "{y_red}");
    assert!(near(y_white, 235), "{y_white}");
    let uv = (64 * 32) as usize;
    let at = |x: usize, y: usize| uv + y * 64 + x * 2;
    let (u_red, v_red) = (nv12.data[at(5, 8)], nv12.data[at(5, 8) + 1]);
    let (u_white, v_white) = (nv12.data[at(25, 8)], nv12.data[at(25, 8) + 1]);
    assert!(near(u_red, 102) && near(v_red, 240), "{u_red} {v_red}");
    assert!(
        near(u_white, 128) && near(v_white, 128),
        "{u_white} {v_white}"
    );
    let small = small.unwrap();
    assert_eq!((small.width, small.height), (16, 8));
    assert_eq!(&px(&small.rgba, 16, 2, 4)[..3], &[255, 0, 0]);
    assert_eq!(&px(&small.rgba, 16, 13, 4)[..3], &[255, 255, 255]);
    let (none, only) = c
        .program(&all, ProgramView::Scene(1), 0.0, false, None)
        .unwrap();
    assert!(none.is_none() && only.is_none());
}

#[test]
fn dessin_par_dessus_le_programme() {
    let Some(mut c) = compositor() else { return };
    let (w, h, blue) = color_image("#0000ff").unwrap();
    c.upload(1, w, h, &blue).unwrap();
    let scene = Scene {
        id: 1,
        name: "A".into(),
        items: vec![item(10, 1, Transform::default(), BlendMode::Normal)],
        filters: vec![],
        groups: vec![],
    };
    let all = coll(vec![scene], vec![source(1, "#0000ff", vec![])]);
    let strokes = vec![lens_core::Stroke {
        id: 1,
        tool: lens_core::DrawTool::Line,
        color: [255, 0, 0],
        width: 64.0,
        points: vec![[0.0, 540.0], [960.0, 540.0]],
        text: String::new(),
    }];
    let layer = lens_render::render_drawing(64, 32, &strokes);
    c.set_overlay(Some(&layer)).unwrap();
    let frame = c.render(&all, 1, 0.0).unwrap();
    assert_eq!(&px(&frame.rgba, 64, 10, 17)[..3], &[255, 0, 0]);
    assert_eq!(&px(&frame.rgba, 64, 50, 17)[..3], &[0, 0, 255]);
    c.set_overlay(None).unwrap();
    let frame = c.render(&all, 1, 0.0).unwrap();
    assert_eq!(&px(&frame.rgba, 64, 10, 17)[..3], &[0, 0, 255]);
}

#[test]
fn lecture_en_double_tampon() {
    let Some(mut c) = compositor() else { return };
    for (id, hex) in [(1, "#ff0000"), (2, "#0000ff")] {
        let (w, h, rgba) = color_image(hex).unwrap();
        c.upload(id, w, h, &rgba).unwrap();
    }
    let scene = |id: u32, source: u32| Scene {
        id,
        name: String::new(),
        items: vec![item(
            id * 10,
            source,
            Transform::default(),
            BlendMode::Normal,
        )],
        filters: vec![],
        groups: vec![],
    };
    let all = coll(
        vec![scene(1, 1), scene(2, 2)],
        vec![source(1, "#ff0000", vec![]), source(2, "#0000ff", vec![])],
    );
    c.set_pipelined(true);
    let (first, thumb) = c
        .program(&all, ProgramView::Scene(1), 0.0, true, Some((16, 8)))
        .unwrap();
    assert!(first.is_none() && thumb.is_none());
    let (second, thumb) = c
        .program(&all, ProgramView::Scene(2), 0.0, true, Some((16, 8)))
        .unwrap();
    let y = second.unwrap().data[(16 * 64 + 10) as usize];
    assert!(
        y.abs_diff(63) <= 2,
        "image précédente (rouge) attendue : {y}"
    );
    assert_eq!(&px(&thumb.unwrap().rgba, 16, 2, 4)[..3], &[255, 0, 0]);
    for _ in 0..3 {
        c.program(&all, ProgramView::Scene(2), 0.0, false, None)
            .unwrap();
    }
    let (third, _) = c
        .program(&all, ProgramView::Scene(1), 0.0, true, None)
        .unwrap();
    let y = third.unwrap().data[(16 * 64 + 10) as usize];
    assert!(y.abs_diff(32) <= 2, "image bleue attendue : {y}");
    c.set_pipelined(false);
    let (now, _) = c
        .program(&all, ProgramView::Scene(1), 0.0, true, None)
        .unwrap();
    let y = now.unwrap().data[(16 * 64 + 10) as usize];
    assert!(y.abs_diff(63) <= 2, "{y}");
}
