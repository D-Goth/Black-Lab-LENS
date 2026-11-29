use std::sync::Mutex;
use std::thread;
use std::time::Duration;

use nvml_wrapper::Nvml;
use serde::Serialize;
use sysinfo::{Pid, ProcessRefreshKind, ProcessesToUpdate, System};
use tauri::{AppHandle, Emitter, Manager};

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

// [APP-96]
fn gpu_usage(nvml: Option<&Nvml>) -> Option<u32> {
    let nvml = nvml?;
    let count = nvml.device_count().ok()?;
    (0..count)
        .filter_map(|i| {
            nvml.device_by_index(i)
                .ok()?
                .utilization_rates()
                .ok()
                .map(|u| u.gpu)
        })
        .max()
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
            let mut nvml: Option<Option<Nvml>> = None;
            loop {
                thread::sleep(EVERY);
                if !wanted(&app) {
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
                let gpu = nvml.get_or_insert_with(|| Nvml::init().ok());
                let load = SystemLoad {
                    cpu_pct,
                    ram_mb: mem / (1024 * 1024),
                    ram_pct: mem as f32 * 100.0 / total as f32,
                    gpu_pct: gpu_usage(gpu.as_ref()),
                };
                let _ = app.emit(CHANNEL, load);
            }
        });
}
