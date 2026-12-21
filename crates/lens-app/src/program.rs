use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, mpsc};
use std::thread;
use std::time::{Duration, Instant};

use lens_core::{SceneCollection, Source, SourceKind};
use lens_input::{InputListener, InputSnapshot};
use lens_output::{
    CaptureFeed, CaptureSpec, FrameFormat, FrameSink, TargetOs, capture_args, capture_format,
};
use lens_render::{
    Canvas, Canvas2D, Compositor, ProgramView, Transition, chat_look, chat_tick, color_image,
    decode_image, gamebar_look, gamebar_tick, input_look, parse_hex_color, render_chat,
    render_gamebar, render_input, render_notice, render_text,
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
    pub ddagrab_changes_only: bool,
    pub display: String,
}

// [APP-147]
#[derive(Default)]
pub struct Program {
    sinks: Arc<Mutex<Vec<FrameSink>>>,
    running: Arc<AtomicBool>,
    shots: Arc<Mutex<Vec<Shot>>>,
    wanted: Arc<Mutex<Option<ProgramSettings>>>,
    preview: Arc<PreviewFlags>,
    stats: Arc<EngineStats>,
}

// [APP-217]
#[derive(Default)]
pub struct EngineStats {
    pub frames: AtomicU64,
    pub render_us: AtomicU64,
    pub repeated: AtomicU64,
    pub fps: AtomicU32,
}

// [APP-211]
#[derive(Default)]
pub struct PreviewFlags {
    on: AtomicBool,
    fps: AtomicU32,
    width: AtomicU32,
}

impl PreviewFlags {
    fn interval(&self) -> Duration {
        Duration::from_secs_f64(1.0 / f64::from(self.fps.load(Ordering::Relaxed).clamp(1, 60)))
    }

    fn size(&self, canvas: (u32, u32)) -> (u32, u32) {
        let w = self
            .width
            .load(Ordering::Relaxed)
            .clamp(320, 1280)
            .min(canvas.0);
        let h = (u64::from(w) * u64::from(canvas.1) / u64::from(canvas.0.max(1))) as u32;
        (w & !1, (h & !1).max(2))
    }
}

enum Exit {
    Stop,
    Restart,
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
                "activez l'Aperçu (ou lancez un stream ou un enregistrement) pour faire une capture"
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
        self.start(app, settings);
    }

    pub fn stats(&self) -> Arc<EngineStats> {
        self.stats.clone()
    }

    pub fn running(&self) -> bool {
        self.running.load(Ordering::SeqCst)
    }

    pub fn previewing(&self) -> bool {
        self.preview.on.load(Ordering::SeqCst)
    }

    // [APP-212]
    pub fn set_preview(
        &mut self,
        app: &AppHandle,
        on: bool,
        (fps, width): (u32, u32),
        settings: ProgramSettings,
    ) {
        self.preview.fps.store(fps, Ordering::Relaxed);
        self.preview.width.store(width, Ordering::Relaxed);
        self.preview.on.store(on, Ordering::SeqCst);
        if on {
            let streaming = self
                .sinks
                .lock()
                .map(|l| l.iter().any(FrameSink::is_open))
                .unwrap_or(false);
            if !streaming {
                self.start(app, settings);
            }
        }
    }

    fn start(&mut self, app: &AppHandle, settings: ProgramSettings) {
        if let Ok(mut wanted) = self.wanted.lock() {
            *wanted = Some(settings);
        }
        if self.running.swap(true, Ordering::SeqCst) {
            return;
        }
        let sinks = self.sinks.clone();
        let running = self.running.clone();
        let shots = self.shots.clone();
        let wanted = self.wanted.clone();
        let preview = self.preview.clone();
        let stats = self.stats.clone();
        let app = app.clone();
        let spawned = thread::Builder::new()
            .name("lens-program".to_owned())
            .spawn(move || {
                loop {
                    let result = loop {
                        let Some(settings) = wanted.lock().ok().and_then(|w| w.clone()) else {
                            break Ok(());
                        };
                        match run(&app, &sinks, &settings, &shots, (&wanted, &preview, &stats)) {
                            Ok(Exit::Restart) => continue,
                            Ok(Exit::Stop) => break Ok(()),
                            Err(e) => break Err(e),
                        }
                    };
                    let failed = result.is_err();
                    if let Err(message) = result {
                        let _ = app.emit(ERROR_CHANNEL, message);
                        preview.on.store(false, Ordering::SeqCst);
                        if let Ok(list) = sinks.lock() {
                            for s in list.iter() {
                                s.close();
                            }
                        }
                    }
                    let _ = app.emit("lens://input-listening", false);
                    if let Ok(mut list) = shots.lock() {
                        for shot in list.drain(..) {
                            let _ = shot.reply.send(Err("le moteur s'est arrêté".to_owned()));
                        }
                    }
                    running.store(false, Ordering::SeqCst);
                    let busy = preview.on.load(Ordering::SeqCst)
                        || sinks
                            .lock()
                            .map(|l| l.iter().any(FrameSink::is_open))
                            .unwrap_or(false);
                    if failed || !busy || running.swap(true, Ordering::SeqCst) {
                        break;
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
    fraction: f32,
    pending: Option<(f32, Instant)>,
}

// [APP-216]
const RESIZE_AFTER: Duration = Duration::from_millis(1500);

fn sized_capture(kind: &SourceKind) -> bool {
    matches!(kind, SourceKind::Screen { .. } | SourceKind::Window { .. })
}

fn capture_fraction(items: &[lens_core::SceneItem], source: u32) -> f32 {
    let mut largest: f32 = 0.0;
    for item in items.iter().filter(|i| i.source == source) {
        let t = &item.transform;
        if t.crop_left != 0.0 || t.crop_top != 0.0 || t.crop_right != 0.0 || t.crop_bottom != 0.0 {
            return 1.0;
        }
        let f = (t.width.abs() / lens_core::CANVAS_W).max(t.height.abs() / lens_core::CANVAS_H);
        largest = largest.max(f);
    }
    ((largest * 4.0).ceil() / 4.0).clamp(0.25, 1.0)
}

fn scaled(settings: &ProgramSettings, fraction: f32) -> (u32, u32) {
    let w = ((settings.width as f32 * fraction).round() as u32).max(2) & !1;
    let h = ((settings.height as f32 * fraction).round() as u32).max(2) & !1;
    (w, h)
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
fn load_source(
    comp: &mut Compositor,
    src: &Source,
    settings: &ProgramSettings,
    fraction: f32,
) -> Feed {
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
                "En attente d'autorisation : choisissez l'écran dans la fenêtre du système",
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
            let (w, h) = if sized_capture(&src.kind) {
                scaled(settings, fraction)
            } else {
                (settings.width, settings.height)
            };
            let Some(args) = capture_args(
                &spec,
                TargetOs::current(),
                w,
                h,
                settings.fps,
                &settings.display,
                lens_output::ScreenGrab::detect(
                    settings.desktop_duplication,
                    settings.ddagrab_changes_only,
                ),
            ) else {
                placeholder(
                    comp,
                    src,
                    "Source non prise en charge ici : vérifiez ses propriétés",
                );
                return Feed::Idle;
            };
            match CaptureFeed::start_as(&settings.ffmpeg, &args, w, h, capture_format(&spec)) {
                Ok(feed) => Feed::Capture(feed),
                Err(_) => {
                    placeholder(
                        comp,
                        src,
                        "Capture impossible : vérifiez les propriétés de la source",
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

// [APP-287]
const INPUT_UNSUPPORTED: &str = "Lecture des touches non disponible sur ce système";

// [APP-161]
fn dynamic_key(
    app: &AppHandle,
    kind: &SourceKind,
    size: (u32, u32),
    overlay: &(u64, lens_render::OverlayData),
    (input, glow): (u64, f32),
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
        // [APP-280]
        SourceKind::Module { module, chat, .. } if module == "chat-overlay" => {
            let look = chat_look(chat);
            Some(format!(
                "{module}|{w}x{h}|{version}|{chat:?}|{}|{}",
                chat_tick(&look, data),
                module_loaded(app, module_catalog_id(module))
            ))
        }
        SourceKind::Module {
            module, gamebar, ..
        } => {
            let look = gamebar_look(gamebar);
            Some(format!(
                "{module}|{w}x{h}|{version}|{}|{}|{:?}|{gamebar:?}|{}|{}",
                data.date,
                data.time,
                data.uptime_s,
                gamebar_tick(&look, data, glow),
                module_loaded(app, module_catalog_id(module))
            ))
        }
        _ => None,
    }
}

fn draw_dynamic(
    app: &AppHandle,
    kind: &SourceKind,
    size: (u32, u32),
    data: &lens_render::OverlayData,
    scale: f32,
    (input, glow): (Result<&InputSnapshot, &str>, f32),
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
            chat,
            gamebar,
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
                "gamebar" => render_gamebar(w, h, data, &gamebar_look(gamebar), glow),
                "chat-overlay" => render_chat(w, h, data, &chat_look(chat)),
                _ => match input {
                    Ok(snapshot) => render_input(w, h, snapshot, &input_look(style)),
                    Err(problem) => render_notice(w, h, "Input Display", problem),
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
const PREVIEW_CHANNEL: &str = "lens://preview";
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

// [APP-214]
fn spawn_jpeg(app: AppHandle) -> mpsc::SyncSender<lens_render::Frame> {
    let (tx, rx) = mpsc::sync_channel::<lens_render::Frame>(1);
    let _ = thread::Builder::new()
        .name("lens-preview-jpeg".to_owned())
        .spawn(move || {
            while let Ok(frame) = rx.recv() {
                if let Some(b64) = encode_jpeg(&frame) {
                    let _ = app.emit(PREVIEW_CHANNEL, format!("data:image/jpeg;base64,{b64}"));
                }
            }
        });
    tx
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
    (wanted, preview, stats): (&Mutex<Option<ProgramSettings>>, &PreviewFlags, &EngineStats),
) -> Result<Exit, String> {
    stats.fps.store(settings.fps, Ordering::Relaxed);
    let mut comp = Compositor::new(Canvas {
        width: settings.width,
        height: settings.height,
    })
    .map_err(|e| e.to_string())?;
    // [APP-272]
    comp.set_pipelined(true);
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
    let nv12 = settings.width.is_multiple_of(2) && settings.height.is_multiple_of(2);
    let jpeg = spawn_jpeg(app.clone());
    let mut last_preview: Option<Instant> = None;
    let mut drawing_version: u64 = 0;
    let mut glows: HashMap<u32, lens_core::GlowFollower> = HashMap::new();

    loop {
        if wanted.lock().ok().and_then(|w| w.clone()).as_ref() != Some(settings) {
            return Ok(Exit::Restart);
        }
        let open: Vec<FrameSink> = match sinks.lock() {
            Ok(mut list) => {
                list.retain(FrameSink::is_open);
                list.clone()
            }
            Err(_) => return Ok(Exit::Stop),
        };
        let previewing = preview.on.load(Ordering::SeqCst);
        if open.is_empty() && !previewing {
            return Ok(Exit::Stop);
        }
        if last_reload.elapsed() >= RELOAD_EVERY {
            if let Some(c) = scenes(app) {
                collection = c;
            }
            last_reload = Instant::now();
        }
        // [APP-267]
        if let Some((version, strokes)) = crate::drawing::snapshot(app, drawing_version) {
            drawing_version = version;
            let layer = (!strokes.is_empty())
                .then(|| lens_render::render_drawing(settings.width, settings.height, &strokes));
            let _ = comp.set_overlay(layer.as_ref());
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
            let Some(src) = collection.source(*id) else {
                return false;
            };
            if !wanted.contains(id) || source_key(src) != l.key {
                return false;
            }
            if !sized_capture(&src.kind) {
                return true;
            }
            let want = capture_fraction(&items, *id);
            if want == l.fraction {
                l.pending = None;
                return true;
            }
            match l.pending {
                Some((f, since)) if f == want => since.elapsed() < RESIZE_AFTER,
                _ => {
                    l.pending = Some((want, Instant::now()));
                    true
                }
            }
        });
        comp.retain(&wanted);
        for id in &wanted {
            if loaded.contains_key(id) {
                continue;
            }
            let Some(src) = collection.source(*id) else {
                continue;
            };
            let fraction = capture_fraction(&items, *id);
            let feed = load_source(&mut comp, src, settings, fraction);
            loaded.insert(
                *id,
                Loaded {
                    key: source_key(src),
                    feed,
                    last_count: 0,
                    fraction,
                    pending: None,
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
        let (input_version, input_state) = match input.as_ref() {
            Some(l) => {
                let (v, snap) = l.snapshot();
                (v, l.problem().map_or(Ok(snap), Err))
            }
            None => (0, Err(INPUT_UNSUPPORTED.to_owned())),
        };

        let overlay = crate::overlay::snapshot(stream_uptime(app));
        // [APP-281]
        let mut glow_now: HashMap<u32, f32> = HashMap::new();
        for item in &items {
            if let Some(Source {
                kind: SourceKind::Module {
                    module, gamebar, ..
                },
                ..
            }) = collection.source(item.source)
                && module == "gamebar"
                && gamebar.glow
                && !glow_now.contains_key(&item.source)
            {
                let peak = crate::audio::bus_peak(app, &gamebar.glow_bus);
                let amount = glows.entry(item.source).or_default().step(
                    peak,
                    gamebar.glow_strength,
                    gamebar.beat,
                );
                glow_now.insert(item.source, amount);
            }
        }
        glows.retain(|id, _| glow_now.contains_key(id));
        for item in &items {
            let Some(src) = collection.source(item.source) else {
                continue;
            };
            let scale = settings.width as f32 / lens_core::CANVAS_W;
            let w = ((item.transform.width * scale).round() as u32).clamp(1, 4096);
            let h = ((item.transform.height * scale).round() as u32).clamp(1, 4096);
            let glow = glow_now.get(&item.source).copied().unwrap_or(0.0);
            let Some(key) = dynamic_key(app, &src.kind, (w, h), &overlay, (input_version, glow))
            else {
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
                (input_state.as_ref().map_err(String::as_str), glow),
            ) else {
                continue;
            };
            let _ = comp.upload(item.source, canvas.width, canvas.height, &canvas.rgba);
            drawn.insert(item.source, key);
        }
        drawn.retain(|id, _| loaded.contains_key(id));

        // [APP-213]
        let elapsed = started.elapsed();
        let due = (elapsed.as_secs_f64() * f64::from(settings.fps)) as u64 + 1;
        if open.is_empty() {
            sent = due;
        }
        let sink_due = sent < due;
        let preview_due =
            previewing && last_preview.is_none_or(|t| t.elapsed() >= preview.interval());
        if sink_due || preview_due {
            let view = match &fade {
                Some(f) => ProgramView::Transition {
                    from: f.from,
                    to: f.to,
                    kind: f.kind,
                    progress: f.start.elapsed().as_secs_f32() / f.duration.as_secs_f32().max(0.001),
                },
                None => ProgramView::Scene(root),
            };
            let small = preview_due.then(|| preview.size((settings.width, settings.height)));
            let render_start = Instant::now();
            let (planar, thumb) = comp
                .program(
                    &collection,
                    view,
                    elapsed.as_secs_f32(),
                    sink_due && nv12,
                    small,
                )
                .map_err(|e| e.to_string())?;
            stats.frames.fetch_add(1, Ordering::Relaxed);
            stats
                .render_us
                .fetch_add(render_start.elapsed().as_micros() as u64, Ordering::Relaxed);
            if preview_due {
                last_preview = Some(Instant::now());
                if let Some(frame) = thumb {
                    let _ = jpeg.try_send(frame);
                }
            }
            let data = match planar {
                Some(p) => Some(p.data),
                None if sink_due && !nv12 => Some(
                    match &fade {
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
                    .map_err(|e| e.to_string())?
                    .rgba,
                ),
                None => None,
            };
            // [APP-190]
            match studio_scene {
                Some(scene) if previewing && last_studio.elapsed() >= STUDIO_EVERY => {
                    last_studio = Instant::now();
                    studio_was_on = true;
                    if let Ok(small) =
                        comp.render_preview(&collection, scene, elapsed.as_secs_f32())
                        && let Some(jpeg) = encode_jpeg(&small)
                    {
                        let _ = app.emit(STUDIO_CHANNEL, jpeg);
                    }
                }
                Some(_) if previewing => {}
                _ if studio_was_on => {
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
            if let Some(data) = data {
                let copies =
                    (due - sent).min(u64::from(settings.fps.max(1)) * u64::from(MAX_CATCH_UP));
                for _ in 0..copies {
                    for s in &open {
                        s.write(&data);
                    }
                }
                sent += copies;
                stats
                    .repeated
                    .fetch_add(copies.saturating_sub(1), Ordering::Relaxed);
            }
        }
        let now = started.elapsed();
        let mut wait = frame_time;
        if !open.is_empty() {
            wait = frame_time.mul_f64(sent as f64).saturating_sub(now);
        }
        if previewing {
            let left = last_preview
                .map(|t| preview.interval().saturating_sub(t.elapsed()))
                .unwrap_or_default();
            wait = wait.min(left);
        }
        if !wait.is_zero() {
            thread::sleep(wait.min(frame_time));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn item(source: u32, width: f32, height: f32) -> lens_core::SceneItem {
        lens_core::SceneItem {
            id: source * 10,
            source,
            visible: true,
            locked: false,
            transform: lens_core::Transform {
                width,
                height,
                ..lens_core::Transform::default()
            },
            blend: lens_core::BlendMode::Normal,
            scale_filter: lens_core::ScaleFilter::Auto,
            group: None,
        }
    }

    #[test]
    fn capture_a_la_taille_affichee() {
        let items = vec![
            item(1, 960.0, 540.0),
            item(2, 400.0, 200.0),
            item(1, 500.0, 900.0),
        ];
        assert_eq!(capture_fraction(&items, 1), 1.0);
        assert_eq!(capture_fraction(&items[..1], 1), 0.5);
        assert_eq!(capture_fraction(&items, 2), 0.25);
        let mut cropped = item(3, 100.0, 100.0);
        cropped.transform.crop_left = 10.0;
        assert_eq!(capture_fraction(&[cropped], 3), 1.0);
        let settings = ProgramSettings {
            width: 1920,
            height: 1080,
            fps: 60,
            ffmpeg: PathBuf::new(),
            desktop_duplication: true,
            ddagrab_changes_only: true,
            display: String::new(),
        };
        assert_eq!(scaled(&settings, 0.25), (480, 270));
        assert_eq!(scaled(&settings, 0.75), (1440, 810));
    }

    #[test]
    fn taille_de_l_apercu() {
        let flags = PreviewFlags::default();
        flags.width.store(960, Ordering::Relaxed);
        assert_eq!(flags.size((1920, 1080)), (960, 540));
        flags.width.store(5000, Ordering::Relaxed);
        assert_eq!(flags.size((1280, 720)), (1280, 720));
        flags.fps.store(0, Ordering::Relaxed);
        assert_eq!(flags.interval(), Duration::from_secs(1));
    }
}
