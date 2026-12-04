use std::collections::HashMap;

use nvml_wrapper::Nvml;
use serde::Serialize;

// [APP-218]
#[derive(Debug, Clone, Copy, Default, Serialize, PartialEq)]
pub struct GpuLoad {
    pub busy_pct: Option<u32>,
    pub vram_lens_mb: Option<u64>,
    pub vram_used_mb: Option<u64>,
    pub vram_total_mb: Option<u64>,
}

// [APP-219]
#[cfg_attr(not(windows), allow(dead_code))]
pub fn engine_busy<'a>(rows: impl Iterator<Item = (&'a str, u64)>) -> Option<u32> {
    let mut per_engine: HashMap<(String, String), u64> = HashMap::new();
    for (name, pct) in rows {
        let luid = field(name, "luid_");
        let kind = name
            .split("engtype_")
            .nth(1)
            .map(str::to_owned)
            .unwrap_or_default();
        *per_engine.entry((luid, kind)).or_default() += pct;
    }
    per_engine.values().max().map(|v| (*v).min(100) as u32)
}

#[cfg_attr(not(windows), allow(dead_code))]
fn field(name: &str, key: &str) -> String {
    name.split(key)
        .nth(1)
        .map(|rest| {
            let mut parts = rest.split('_');
            let a = parts.next().unwrap_or_default();
            let b = parts.next().unwrap_or_default();
            format!("{a}_{b}")
        })
        .unwrap_or_default()
}

#[cfg_attr(not(windows), allow(dead_code))]
pub fn process_of(name: &str) -> Option<u32> {
    name.strip_prefix("pid_")?.split('_').next()?.parse().ok()
}

pub enum Probe {
    #[cfg(windows)]
    Wmi(wmi::WMIConnection),
    Nvml(Box<Nvml>),
    Sysfs(Vec<std::path::PathBuf>),
    None,
}

impl Probe {
    // [APP-220]
    pub fn open() -> Self {
        if let Some(probe) = platform() {
            return probe;
        }
        if let Ok(nvml) = Nvml::init() {
            return Self::Nvml(Box::new(nvml));
        }
        let cards = sysfs_cards();
        if cards.is_empty() {
            Self::None
        } else {
            Self::Sysfs(cards)
        }
    }

    pub fn read(&mut self, family: &[u32]) -> GpuLoad {
        match self {
            #[cfg(windows)]
            Self::Wmi(con) => windows::read(con, family),
            Self::Nvml(nvml) => read_nvml(nvml),
            Self::Sysfs(cards) => read_sysfs(cards),
            Self::None => {
                let _ = family;
                GpuLoad::default()
            }
        }
    }
}

#[cfg(windows)]
fn platform() -> Option<Probe> {
    wmi::WMIConnection::new().ok().map(Probe::Wmi)
}

#[cfg(not(windows))]
fn platform() -> Option<Probe> {
    None
}

fn read_nvml(nvml: &Nvml) -> GpuLoad {
    let Ok(device) = nvml.device_by_index(0) else {
        return GpuLoad::default();
    };
    let mem = device.memory_info().ok();
    GpuLoad {
        busy_pct: device.utilization_rates().ok().map(|u| u.gpu),
        vram_lens_mb: None,
        vram_used_mb: mem.as_ref().map(|m| m.used / (1024 * 1024)),
        vram_total_mb: mem.as_ref().map(|m| m.total / (1024 * 1024)),
    }
}

fn sysfs_cards() -> Vec<std::path::PathBuf> {
    let Ok(entries) = std::fs::read_dir("/sys/class/drm") else {
        return Vec::new();
    };
    let mut cards: Vec<_> = entries
        .flatten()
        .map(|e| e.path().join("device"))
        .filter(|d| d.join("gpu_busy_percent").is_file())
        .collect();
    cards.sort();
    cards.dedup();
    cards
}

fn number(path: std::path::PathBuf) -> Option<u64> {
    std::fs::read_to_string(path).ok()?.trim().parse().ok()
}

fn read_sysfs(cards: &[std::path::PathBuf]) -> GpuLoad {
    let Some(card) = cards.first() else {
        return GpuLoad::default();
    };
    GpuLoad {
        busy_pct: number(card.join("gpu_busy_percent")).map(|v| v.min(100) as u32),
        vram_lens_mb: None,
        vram_used_mb: number(card.join("mem_info_vram_used")).map(|b| b / (1024 * 1024)),
        vram_total_mb: number(card.join("mem_info_vram_total")).map(|b| b / (1024 * 1024)),
    }
}

#[cfg(windows)]
mod windows {
    use serde::Deserialize;

    use super::{GpuLoad, engine_busy, process_of};

    #[derive(Deserialize)]
    #[serde(untagged)]
    enum Num {
        N(u64),
        S(String),
    }

    impl Num {
        fn get(&self) -> u64 {
            match self {
                Self::N(n) => *n,
                Self::S(s) => s.trim().parse().unwrap_or(0),
            }
        }
    }

    #[derive(Deserialize)]
    #[serde(rename_all = "PascalCase")]
    struct Engine {
        name: String,
        utilization_percentage: Num,
    }

    #[derive(Deserialize)]
    #[serde(rename_all = "PascalCase")]
    struct ProcessMemory {
        name: String,
        dedicated_usage: Num,
    }

    #[derive(Deserialize)]
    #[serde(rename_all = "PascalCase")]
    struct AdapterMemory {
        dedicated_usage: Num,
    }

    // [APP-221]
    pub fn read(con: &wmi::WMIConnection, family: &[u32]) -> GpuLoad {
        let engines: Vec<Engine> = con
            .raw_query("SELECT Name, UtilizationPercentage FROM Win32_PerfFormattedData_GPUPerformanceCounters_GPUEngine")
            .unwrap_or_default();
        let busy = engine_busy(
            engines
                .iter()
                .map(|e| (e.name.as_str(), e.utilization_percentage.get())),
        );
        let processes: Vec<ProcessMemory> = con
            .raw_query("SELECT Name, DedicatedUsage FROM Win32_PerfFormattedData_GPUPerformanceCounters_GPUProcessMemory")
            .unwrap_or_default();
        let lens: u64 = processes
            .iter()
            .filter(|p| process_of(&p.name).is_some_and(|pid| family.contains(&pid)))
            .map(|p| p.dedicated_usage.get())
            .sum();
        let adapters: Vec<AdapterMemory> = con
            .raw_query("SELECT DedicatedUsage FROM Win32_PerfFormattedData_GPUPerformanceCounters_GPUAdapterMemory")
            .unwrap_or_default();
        let total_used = adapters.iter().map(|a| a.dedicated_usage.get()).max();
        GpuLoad {
            busy_pct: busy,
            vram_lens_mb: (!processes.is_empty()).then_some(lens / (1024 * 1024)),
            vram_used_mb: total_used.map(|b| b / (1024 * 1024)),
            vram_total_mb: None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn charge_du_moteur_le_plus_occupe() {
        let rows = [
            (
                "pid_100_luid_0x00000000_0x0000D1A2_phys_0_eng_0_engtype_3D",
                30,
            ),
            (
                "pid_200_luid_0x00000000_0x0000D1A2_phys_0_eng_0_engtype_3D",
                25,
            ),
            (
                "pid_100_luid_0x00000000_0x0000D1A2_phys_0_eng_4_engtype_VideoEncode",
                40,
            ),
            (
                "pid_300_luid_0x00000000_0x0000AAAA_phys_0_eng_0_engtype_3D",
                90,
            ),
        ];
        assert_eq!(engine_busy(rows.iter().copied()), Some(90));
        assert_eq!(engine_busy(rows[..3].iter().copied()), Some(55));
        assert_eq!(engine_busy(std::iter::empty()), None);
        assert_eq!(process_of("pid_4120_luid_0x0_0x1_phys_0"), Some(4120));
        assert_eq!(process_of("total"), None);
    }
}
