use std::sync::atomic::Ordering;
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;

use serde::Serialize;
use sysinfo::{Pid, ProcessRefreshKind, ProcessesToUpdate, System};
use tauri::{AppHandle, Emitter, Manager};

use crate::gpumon::{GpuLoad, Probe};
use crate::program::{EngineStats, SharedProgram};
use crate::state::AppState;

pub const CHANNEL: &str = "lens://system";
const EVERY: Duration = Duration::from_secs(1);
const MODULE: &str = "status-bar";

// [APP-94]
#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct SystemLoad {
    pub cpu_pct: f32,
    pub ram_mb: u64,
    pub ram_pct: f32,
    pub gpu_pct: Option<u32>,
    #[serde(flatten)]
    pub gpu: GpuLoad,
    pub render_ms: Option<f32>,
    pub budget_ms: f32,
    pub repeated: u64,
}

#[derive(Default)]
pub struct LastLoad(pub Mutex<Option<SystemLoad>>);

// [APP-222]
#[derive(Default)]
struct EngineDelta {
    frames: u64,
    render_us: u64,
    repeated: u64,
}

impl EngineDelta {
    fn step(&mut self, stats: &EngineStats) -> (Option<f32>, f32, u64) {
        let frames = stats.frames.load(Ordering::Relaxed);
        let render_us = stats.render_us.load(Ordering::Relaxed);
        let repeated = stats.repeated.load(Ordering::Relaxed);
        let fps = stats.fps.load(Ordering::Relaxed).max(1);
        let df = frames.saturating_sub(self.frames);
        let dr = render_us.saturating_sub(self.render_us);
        let dp = repeated.saturating_sub(self.repeated);
        self.frames = frames;
        self.render_us = render_us;
        self.repeated = repeated;
        let render = (df > 0).then(|| dr as f32 / df as f32 / 1000.0);
        (render, 1000.0 / fps as f32, dp)
    }
}

// [APP-95]
pub fn family_load(sys: &System, me: Pid, cpus: usize) -> (f32, u64) {
    let cpus = cpus.max(1) as f32;
    let (cpu, mem) = sys
        .processes()
        .iter()
        .filter(|(pid, p)| p.thread_kind().is_none() && (**pid == me || p.parent() == Some(me)))
        .fold((0f32, 0u64), |(c, m), (_, p)| {
            (c + p.cpu_usage(), m + p.memory())
        });
    ((cpu / cpus).clamp(0.0, 100.0), mem)
}

fn family(sys: &System, me: Pid) -> Vec<u32> {
    sys.processes()
        .iter()
        .filter(|(pid, p)| p.thread_kind().is_none() && (**pid == me || p.parent() == Some(me)))
        .map(|(pid, _)| pid.as_u32())
        .collect()
}

fn engine(app: &AppHandle) -> Option<(bool, Arc<EngineStats>)> {
    let program = app.try_state::<SharedProgram>()?;
    let p = program.lock().ok()?;
    Some((p.running(), p.stats()))
}

fn wanted(app: &AppHandle) -> bool {
    app.try_state::<Mutex<AppState>>()
        .and_then(|s| s.lock().ok().map(|s| s.is_loaded(MODULE)))
        .unwrap_or(false)
}

// [APP-97]
pub fn spawn(app: AppHandle) {
    let _ = thread::Builder::new()
        .name("lens-sysmon".to_owned())
        .spawn(move || {
            let Ok(me) = sysinfo::get_current_pid() else {
                return;
            };
            let Ok(mut sys) = System::new() else {
                return;
            };
            let cpus = thread::available_parallelism()
                .map(|n| n.get())
                .unwrap_or(1);
            let mut probe: Option<Probe> = None;
            let mut delta = EngineDelta::default();
            loop {
                thread::sleep(EVERY);
                let (engine_running, stats) = engine(&app).unwrap_or_default();
                let (render_ms, budget_ms, repeated) = delta.step(&stats);
                if !wanted(&app) {
                    if let Some(last) = app.try_state::<LastLoad>()
                        && let Ok(mut l) = last.0.lock()
                    {
                        *l = None;
                    }
                    probe = None;
                    continue;
                }
                sys.refresh_processes_specifics(
                    ProcessesToUpdate::All,
                    true,
                    ProcessRefreshKind::nothing().with_cpu().with_memory(),
                );
                sys.refresh_memory();
                let (cpu_pct, mem) = family_load(&sys, me, cpus);
                let total = sys.total_memory().max(1);
                let gpu = probe
                    .get_or_insert_with(Probe::open)
                    .read(&family(&sys, me));
                let load = SystemLoad {
                    cpu_pct,
                    ram_mb: mem / (1024 * 1024),
                    ram_pct: mem as f32 * 100.0 / total as f32,
                    gpu_pct: gpu.busy_pct,
                    gpu,
                    render_ms: if engine_running { render_ms } else { None },
                    budget_ms,
                    repeated,
                };
                if let Some(last) = app.try_state::<LastLoad>()
                    && let Ok(mut l) = last.0.lock()
                {
                    *l = Some(load.clone());
                }
                let _ = app.emit(CHANNEL, load);
            }
        });
}
