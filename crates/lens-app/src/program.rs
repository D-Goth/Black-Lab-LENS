use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, mpsc};
use std::thread;
use std::time::{Duration, Instant};

use lens_core::{SceneCollection, Source, SourceKind};
use lens_input::{InputListener, InputSnapshot};
use lens_output::{
    CaptureFeed, CaptureSpec, FrameFormat, FrameSink, TargetOs, capture_args, capture_format,
};
use lens_render::{
    Canvas, Canvas2D, Compositor, Transition, color_image, decode_image, input_look,
    parse_hex_color, render_chat, render_gamebar, render_input, render_notice, render_text,
};
use tauri::{AppHandle, Emitter, Manager};

use crate::portal::{PortalSlot, PortalState};
use crate::state::AppState;

type AppShared = Mutex<AppState>;

const ERROR_CHANNEL: &str = "lens://program-error";
const RELOAD_EVERY: Duration = Duration::from_millis(250);
const MAX_CATCH_UP: u32 = 5;

// [APP-146]
#[derive(Debug, Clone, PartialEq)]
pub struct ProgramSettings {
    pub width: u32,
    pub height: u32,
    pub fps: u32,
    pub ffmpeg: PathBuf,
    pub desktop_duplication: bool,
    pub display: String,
}

// [APP-147]
#[derive(Default)]
pub struct Program {
    sinks: Arc<Mutex<Vec<FrameSink>>>,
    running: Arc<AtomicBool>,
    shots: Arc<Mutex<Vec<Shot>>>,
}

// [APP-202]
pub struct Shot {
    scene: u32,
    path: PathBuf,
    since: Instant,
    reply: mpsc::Sender<Result<PathBuf, String>>,
}

const SHOT_WARMUP: Duration = Duration::from_millis(400);

pub type SharedProgram = Mutex<Program>;

impl Program {
    pub fn request_shot(
        &self,
        scene: u32,
        path: PathBuf,
    ) -> Result<mpsc::Receiver<Result<PathBuf, String>>, String> {
        if !self.running.load(Ordering::SeqCst) {
            return Err(
                "active l'Aperçu (ou lance un stream ou un enregistrement) pour faire une capture"
                    .to_owned(),
            );
        }
        let (reply, rx) = mpsc::channel();
        self.shots
            .lock()
            .map_err(|_| "moteur indisponible".to_owned())?
            .push(Shot {
                scene,
                path,
                since: Instant::now(),
                reply,
            });
        Ok(rx)
    }

    // [APP-148]
    pub fn attach(&mut self, app: &AppHandle, sink: FrameSink, settings: ProgramSettings) {
        if let Ok(mut sinks) = self.sinks.lock() {
            sinks.retain(FrameSink::is_open);
            sinks.push(sink);
        }
        if self.running.swap(true, Ordering::SeqCst) {
            return;
        }
        let sinks = self.sinks.clone();
        let running = self.running.clone();
        let shots = self.shots.clone();
        let app = app.clone();
        let spawned = thread::Builder::new()
            .name("lens-program".to_owned())
            .spawn(move || {
                if let Err(message) = run(&app, &sinks, &settings, &shots) {
                    let _ = app.emit(ERROR_CHANNEL, message);
                    if let Ok(list) = sinks.lock() {
                        for s in list.iter() {
                            s.close();
                        }
                    }
                }
                let _ = app.emit("lens://input-listening", false);
                running.store(false, Ordering::SeqCst);
                if let Ok(mut list) = shots.lock() {
                    for shot in list.drain(..) {
                        let _ = shot.reply.send(Err("le moteur s'est arrêté".to_owned()));
                    }
                }
            });
        if spawned.is_err() {
            self.running.store(false, Ordering::SeqCst);
        }
    }
}

// [APP-171]
enum Feed {
    Idle,
    Capture(CaptureFeed),
    Portal { slot: PortalSlot, notified: bool },
}

struct Loaded {
    key: String,
    feed: Feed,
    last_count: u64,
}

fn scenes(app: &AppHandle) -> Option<SceneCollection> {
    let shared = app.try_state::<AppShared>()?;
    let state = shared.lock().ok()?;
    Some(state.scenes())
}

// [APP-149]
fn source_key(src: &Source) -> String {
    format!("{:?}", src.kind)
}

fn capture_spec(kind: &SourceKind) -> Option<CaptureSpec> {
    match kind {
        SourceKind::Screen { monitor } => Some(CaptureSpec::Screen { monitor: *monitor }),
        SourceKind::Window { title } => Some(CaptureSpec::Window {
            title: title.clone(),
        }),
        SourceKind::Webcam { device } => Some(CaptureSpec::Webcam {
            device: device.clone(),
        }),
        SourceKind::Media { path, looped } => Some(CaptureSpec::Media {
            path: path.clone(),
            looped: *looped,
        }),
        _ => None,
    }
}

// [APP-163]
fn wayland() -> bool {
    cfg!(target_os = "linux")
        && (std::env::var_os("WAYLAND_DISPLAY").is_some()
            || std::env::var("XDG_SESSION_TYPE").is_ok_and(|v| v == "wayland"))
}

// [APP-164]
fn placeholder(comp: &mut Compositor, src: &Source, detail: &str) {
    let c = render_notice(960, 540, &src.name, detail);
    let _ = comp.upload(src.id, c.width, c.height, &c.rgba);
}

// [APP-150]
fn load_source(comp: &mut Compositor, src: &Source, settings: &ProgramSettings) -> Feed {
    match &src.kind {
        SourceKind::Color { color, .. } => {
            if let Some((w, h, px)) = color_image(color) {
                let _ = comp.upload(src.id, w, h, &px);
            }
            Feed::Idle
        }
        SourceKind::Text { .. } | SourceKind::Module { .. } | SourceKind::Scene { .. } => {
            Feed::Idle
        }
        SourceKind::Image { path } => {
            match decode_image(Path::new(path)) {
                Ok((w, h, px)) => {
                    let _ = comp.upload(src.id, w, h, &px);
                }
                Err(_) => placeholder(comp, src, "Image à choisir : Propriétés › Parcourir…"),
            }
            Feed::Idle
        }
        SourceKind::Screen { .. } | SourceKind::Window { .. } if wayland() => {
            placeholder(
                comp,
                src,
                "En attente d'autorisation : choisis l'écran dans la fenêtre du système",
            );
            let window = matches!(src.kind, SourceKind::Window { .. });
            Feed::Portal {
                slot: crate::portal::request(window, settings.width, settings.height, settings.fps),
                notified: false,
            }
        }
        kind => {
            let Some(mut spec) = capture_spec(kind) else {
                return Feed::Idle;
            };
            // [APP-187]
            if let CaptureSpec::Webcam { device } = &mut spec
                && device.is_empty()
                && let Some(first) =
                    lens_output::list_video_devices(&settings.ffmpeg, TargetOs::current())
                        .into_iter()
                        .next()
            {
                *device = first.id;
            }
            let (w, h) = (settings.width, settings.height);
            let Some(args) = capture_args(
                &spec,
                TargetOs::current(),
                w,
                h,
                settings.fps,
                &settings.display,
                settings.desktop_duplication,
            ) else {
                placeholder(
                    comp,
                    src,
                    "Source non prise en charge ici : vérifie ses propriétés",
                );
                return Feed::Idle;
            };
            match CaptureFeed::start_as(&settings.ffmpeg, &args, w, h, capture_format(&spec)) {
                Ok(feed) => Feed::Capture(feed),
                Err(_) => {
                    placeholder(
                        comp,
                        src,
                        "Capture impossible : vérifie les propriétés de la source",
                    );
                    Feed::Idle
                }
            }
        }
    }
}

// [APP-172]
fn pump_feed(comp: &mut Compositor, id: u32, l: &mut Loaded, collection: &SceneCollection) {
    match &mut l.feed {
        Feed::Idle => {}
        Feed::Capture(feed) => {
            if let Some((count, frame)) = feed.frame()
                && count != l.last_count
            {
                l.last_count = count;
                let _ = match feed.format {
                    FrameFormat::I420 => comp.upload_i420(id, feed.width, feed.height, &frame),
                    FrameFormat::Rgba => comp.upload(id, feed.width, feed.height, &frame),
                };
            }
        }
        Feed::Portal { slot, notified } => {
            let Ok(state) = slot.lock() else {
                return;
            };
            match &*state {
                PortalState::Waiting => {}
                PortalState::Ready(cap) => {
                    if let Some((count, frame)) = cap.feed.frame()
                        && count != l.last_count
                    {
                        l.last_count = count;
                        let _ = comp.upload(id, cap.feed.width, cap.feed.height, &frame);
                    }
                }
                PortalState::Failed(message) => {
                    if !*notified && let Some(src) = collection.source(id) {
                        placeholder(comp, src, message);
                        *notified = true;
                    }
                }
            }
        }
    }
}

fn module_loaded(app: &AppHandle, id: &str) -> bool {
    app.try_state::<AppShared>()
        .and_then(|s| s.lock().ok().map(|s| s.is_loaded(id)))
        .unwrap_or(false)
}

fn stream_uptime(app: &AppHandle) -> Option<u64> {
    crate::output::stream_uptime(app)
}

// [APP-161]
fn dynamic_key(
    app: &AppHandle,
    kind: &SourceKind,
    size: (u32, u32),
    overlay: &(u64, lens_render::OverlayData),
    input: u64,
) -> Option<String> {
    let (w, h) = size;
    let (version, data) = overlay;
    match kind {
        SourceKind::Text { .. } => Some(format!("{kind:?}|{w}x{h}")),
        SourceKind::Module {
            module,
            input: style,
            ..
        } if module == "input-display" => Some(format!(
            "{module}|{style:?}|{w}x{h}|{input}|{}",
            module_loaded(app, module)
        )),
        SourceKind::Module { module, .. } => Some(format!(
            "{module}|{w}x{h}|{version}|{}|{:?}|{}",
            data.time,
            data.uptime_s,
            module_loaded(app, module_catalog_id(module))
        )),
        _ => None,
    }
}

fn draw_dynamic(
    app: &AppHandle,
    kind: &SourceKind,
    size: (u32, u32),
    data: &lens_render::OverlayData,
    scale: f32,
    input: Option<&InputSnapshot>,
) -> Option<Canvas2D> {
    let (w, h) = size;
    match kind {
        SourceKind::Text { text, size, color } => {
            let rgb = parse_hex_color(color).unwrap_or([255, 255, 255]);
            Some(render_text(w, h, text, *size as f32 * scale, rgb))
        }
        SourceKind::Module {
            module,
            input: style,
            ..
        } => {
            if !module_loaded(app, module_catalog_id(module)) {
                return Some(render_notice(
                    w,
                    h,
                    module_label(module),
                    "Module déchargé : à charger dans le Catalogue",
                ));
            }
            Some(match module.as_str() {
                "gamebar" => render_gamebar(w, h, data),
                "chat-overlay" => render_chat(w, h, data),
                _ => match input {
                    Some(snapshot) => render_input(w, h, snapshot, &input_look(style)),
                    None => render_notice(
                        w,
                        h,
                        "Input Display",
                        "Linux : arrive avec la passe Linux (Windows d'abord)",
                    ),
                },
            })
        }
        _ => None,
    }
}

fn module_catalog_id(module: &str) -> &str {
    match module {
        "chat-overlay" => "chat",
        other => other,
    }
}

fn module_label(module: &str) -> &'static str {
    match module {
        "gamebar" => "Gamebar",
        "chat-overlay" => "Chat à l'écran",
        _ => "Input Display",
    }
}

const STUDIO_CHANNEL: &str = "lens://studio-preview";
const STUDIO_EVERY: Duration = Duration::from_millis(66);
const MULTIVIEW_CHANNEL: &str = "lens://multiview";
const MULTIVIEW_EVERY: Duration = Duration::from_millis(80);
const MULTIVIEW_MAX: usize = 8;

#[derive(Clone, serde::Serialize)]
struct Thumb {
    scene: u32,
    image: String,
}

// [APP-189]
struct Fade {
    from: u32,
    to: u32,
    kind: Transition,
    start: Instant,
    duration: Duration,
}

fn encode_jpeg(frame: &lens_render::Frame) -> Option<String> {
    let rgb: Vec<u8> = frame
        .rgba
        .as_chunks::<4>()
        .0
        .iter()
        .flat_map(|p| [p[0], p[1], p[2]])
        .collect();
    let mut out = Vec::new();
    image::codecs::jpeg::JpegEncoder::new_with_quality(&mut out, 80)
        .encode(
            &rgb,
            frame.width,
            frame.height,
            image::ExtendedColorType::Rgb8,
        )
        .ok()?;
    Some(crate::base64::encode(&out))
}

// [APP-203]
fn take_shots(
    comp: &mut Compositor,
    collection: &SceneCollection,
    shots: &Mutex<Vec<Shot>>,
    time: f32,
) {
    let ready: Vec<Shot> = match shots.lock() {
        Ok(mut list) => {
            let (ready, wait): (Vec<Shot>, Vec<Shot>) = list
                .drain(..)
                .partition(|s| s.since.elapsed() >= SHOT_WARMUP);
            *list = wait;
            ready
        }
        Err(_) => return,
    };
    for shot in ready {
        let result = if collection.scene(shot.scene).is_none() {
            Err("scène introuvable".to_owned())
        } else {
            comp.render(collection, shot.scene, time)
                .map_err(|e| e.to_string())
        };
        match result {
            Ok(frame) => {
                let _ = thread::Builder::new()
                    .name("lens-shot".to_owned())
                    .spawn(move || {
                        let saved = save_png(&frame, &shot.path).map(|()| shot.path.clone());
                        let _ = shot.reply.send(saved);
                    });
            }
            Err(e) => {
                let _ = shot.reply.send(Err(e));
            }
        }
    }
}

fn save_png(frame: &lens_render::Frame, path: &Path) -> Result<(), String> {
    let rgb: Vec<u8> = frame
        .rgba
        .as_chunks::<4>()
        .0
        .iter()
        .flat_map(|p| [p[0], p[1], p[2]])
        .collect();
    image::save_buffer(
        path,
        &rgb,
        frame.width,
        frame.height,
        image::ExtendedColorType::Rgb8,
    )
    .map_err(|e| format!("capture non enregistrée : {e}"))
}

// [APP-151]
fn run(
    app: &AppHandle,
    sinks: &Mutex<Vec<FrameSink>>,
    settings: &ProgramSettings,
    shots: &Mutex<Vec<Shot>>,
) -> Result<(), String> {
    let mut comp = Compositor::new(Canvas {
        width: settings.width,
        height: settings.height,
    })
    .map_err(|e| e.to_string())?;
    let started = Instant::now();
    let frame_time = Duration::from_secs_f64(1.0 / f64::from(settings.fps.max(1)));
    let mut loaded: HashMap<u32, Loaded> = HashMap::new();
    let mut collection = scenes(app).unwrap_or_default();
    let mut last_reload = Instant::now();
    let mut sent: u64 = 0;
    let mut drawn: HashMap<u32, String> = HashMap::new();
    let mut input: Option<InputListener> = None;
    let mut shown = collection.active;
    let mut fade: Option<Fade> = None;
    let mut last_studio = Instant::now();
    let mut studio_was_on = false;
    let mut last_multi = Instant::now();
    let mut multi_next: usize = 0;

    loop {
        let open: Vec<FrameSink> = match sinks.lock() {
            Ok(mut list) => {
                list.retain(FrameSink::is_open);
                list.clone()
            }
            Err(_) => return Ok(()),
        };
        if open.is_empty() {
            return Ok(());
        }
        if last_reload.elapsed() >= RELOAD_EVERY {
            if let Some(c) = scenes(app) {
                collection = c;
            }
            last_reload = Instant::now();
        }
        let root = collection.active;
        if root != shown {
            let t = &collection.transition;
            fade = (t.kind != "cut" && t.duration_ms > 0 && collection.scene(shown).is_some())
                .then(|| Fade {
                    from: shown,
                    to: root,
                    kind: Transition::parse(&t.kind),
                    start: Instant::now(),
                    duration: Duration::from_millis(u64::from(t.duration_ms)),
                });
            shown = root;
        }
        if fade
            .as_ref()
            .is_some_and(|f| f.start.elapsed() >= f.duration || f.to != root)
        {
            fade = None;
        }
        let studio_scene =
            (collection.studio && collection.preview != root).then_some(collection.preview);
        let multiview = app
            .try_state::<crate::projector::Views>()
            .is_some_and(|v| v.multiview_open());
        let mut roots = vec![root];
        roots.extend(fade.as_ref().map(|f| f.from));
        roots.extend(studio_scene);
        if multiview {
            roots.extend(collection.scenes.iter().take(MULTIVIEW_MAX).map(|s| s.id));
        }
        let pending: Vec<u32> = shots
            .lock()
            .map(|l| l.iter().map(|s| s.scene).collect())
            .unwrap_or_default();
        roots.extend(pending);
        let mut items: Vec<lens_core::SceneItem> = Vec::new();
        for r in roots {
            for item in collection.visible_items(r) {
                if !items.iter().any(|i| i.id == item.id) {
                    items.push(item.clone());
                }
            }
        }
        let wanted: Vec<u32> = items.iter().map(|i| i.source).collect();
        loaded.retain(|id, l| {
            wanted.contains(id)
                && collection
                    .source(*id)
                    .is_some_and(|s| source_key(s) == l.key)
        });
        comp.retain(&loaded.keys().copied().collect::<Vec<_>>());
        for id in &wanted {
            if loaded.contains_key(id) {
                continue;
            }
            let Some(src) = collection.source(*id) else {
                continue;
            };
            let feed = load_source(&mut comp, src, settings);
            loaded.insert(
                *id,
                Loaded {
                    key: source_key(src),
                    feed,
                    last_count: 0,
                },
            );
        }
        for (id, l) in &mut loaded {
            pump_feed(&mut comp, *id, l, &collection);
        }

        // [APP-182]
        let wants_input = module_loaded(app, "input-display")
            && items.iter().any(|i| {
                collection.source(i.source).is_some_and(|s| {
                    matches!(&s.kind, SourceKind::Module { module, .. } if module == "input-display")
                })
            });
        if wants_input != input.is_some() {
            input = if wants_input {
                InputListener::start()
            } else {
                None
            };
            let _ = app.emit("lens://input-listening", input.is_some());
        }
        let (input_version, input_state) = input
            .as_ref()
            .map(|l| l.snapshot())
            .map_or((0, None), |(v, s)| (v, Some(s)));

        let overlay = crate::overlay::snapshot(stream_uptime(app));
        for item in &items {
            let Some(src) = collection.source(item.source) else {
                continue;
            };
            let scale = settings.width as f32 / lens_core::CANVAS_W;
            let w = ((item.transform.width * scale).round() as u32).clamp(1, 4096);
            let h = ((item.transform.height * scale).round() as u32).clamp(1, 4096);
            let Some(key) = dynamic_key(app, &src.kind, (w, h), &overlay, input_version) else {
                continue;
            };
            if drawn.get(&item.source) == Some(&key) {
                continue;
            }
            let Some(canvas) = draw_dynamic(
                app,
                &src.kind,
                (w, h),
                &overlay.1,
                scale,
                input_state.as_ref(),
            ) else {
                continue;
            };
            let _ = comp.upload(item.source, canvas.width, canvas.height, &canvas.rgba);
            drawn.insert(item.source, key);
        }
        drawn.retain(|id, _| loaded.contains_key(id));

        let elapsed = started.elapsed();
        let due = (elapsed.as_secs_f64() * f64::from(settings.fps)) as u64 + 1;
        if sent < due {
            let frame = match &fade {
                Some(f) => comp.render_transition(
                    &collection,
                    f.from,
                    f.to,
                    f.kind,
                    f.start.elapsed().as_secs_f32() / f.duration.as_secs_f32().max(0.001),
                    elapsed.as_secs_f32(),
                ),
                None => comp.render(&collection, root, elapsed.as_secs_f32()),
            }
            .map_err(|e| e.to_string())?;
            // [APP-190]
            match studio_scene {
                Some(scene) if last_studio.elapsed() >= STUDIO_EVERY => {
                    last_studio = Instant::now();
                    studio_was_on = true;
                    if let Ok(small) =
                        comp.render_preview(&collection, scene, elapsed.as_secs_f32())
                        && let Some(jpeg) = encode_jpeg(&small)
                    {
                        let _ = app.emit(STUDIO_CHANNEL, jpeg);
                    }
                }
                None if studio_was_on => {
                    studio_was_on = false;
                    let _ = app.emit(STUDIO_CHANNEL, String::new());
                }
                _ => {}
            }
            // [APP-196]
            let count = collection.scenes.len().min(MULTIVIEW_MAX);
            if multiview && count > 0 && last_multi.elapsed() >= MULTIVIEW_EVERY {
                last_multi = Instant::now();
                let scene = collection.scenes[multi_next % count].id;
                multi_next = (multi_next + 1) % count;
                if let Ok(small) = comp.render_preview(&collection, scene, elapsed.as_secs_f32())
                    && let Some(image) = encode_jpeg(&small)
                {
                    let _ = app.emit(MULTIVIEW_CHANNEL, Thumb { scene, image });
                }
            }
            take_shots(&mut comp, &collection, shots, elapsed.as_secs_f32());
            let copies = (due - sent).min(u64::from(settings.fps.max(1)) * u64::from(MAX_CATCH_UP));
            for _ in 0..copies {
                for s in &open {
                    s.write(&frame.rgba);
                }
            }
            sent += copies;
        }
        let next = frame_time.mul_f64((sent) as f64);
        let now = started.elapsed();
        if next > now {
            thread::sleep((next - now).min(frame_time));
        }
    }
}
