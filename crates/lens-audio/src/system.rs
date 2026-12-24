use std::sync::Arc;
use std::sync::mpsc::{self, TryRecvError};
use std::thread;
use std::time::Duration;

use crate::AudioError;
use crate::devices::{DeviceInfo, INPUT_RING_SAMPLES, InputCapture};
use crate::meter::{Loudness, SharedLevels, block_levels};
use crate::resample::{ENGINE_CHANNELS, ENGINE_RATE};
use crate::ring::SampleRing;

const DESKTOP_ID: &str = "systeme:bureau";
const APP_PREFIX: &str = "systeme:app:";
const AURA_ID: &str = "systeme:aura";
const AURA_PREFIX: &str = "systeme:aura:";
const MAX_EXE_CHARS: usize = 128;
const RETRY: Duration = Duration::from_millis(1000);
const CHUNK: usize = 960;

// [AUD-44]
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SystemSource {
    Desktop,
    App(String),
    Aura { host: String, port: u16 },
}

impl SystemSource {
    pub fn parse(id: &str) -> Option<Self> {
        if id == DESKTOP_ID {
            return Some(Self::Desktop);
        }
        if id == AURA_ID {
            return Some(Self::aura_local());
        }
        if let Some(rest) = id.strip_prefix(AURA_PREFIX) {
            let (host, port) = rest.rsplit_once(':')?;
            let port: u16 = port.parse().ok().filter(|p| *p > 0)?;
            return crate::aura::valid_host(host).then(|| Self::Aura {
                host: host.to_owned(),
                port,
            });
        }
        let exe = id.strip_prefix(APP_PREFIX)?;
        (exe_name(exe).as_deref() == Some(exe)).then(|| Self::App(exe.to_owned()))
    }

    pub fn desktop_id() -> &'static str {
        DESKTOP_ID
    }

    // [AUD-77]
    pub fn aura_local() -> Self {
        Self::Aura {
            host: "127.0.0.1".to_owned(),
            port: crate::aura::AURA_AUDIO_PORT,
        }
    }

    pub fn aura_id(host: Option<&str>, port: u16) -> Option<String> {
        match host.map(str::trim).filter(|h| !h.is_empty()) {
            None if port == crate::aura::AURA_AUDIO_PORT => Some(AURA_ID.to_owned()),
            None => Some(format!("{AURA_PREFIX}127.0.0.1:{port}")),
            Some(h) if crate::aura::valid_host(h) && port > 0 => {
                Some(format!("{AURA_PREFIX}{h}:{port}"))
            }
            Some(_) => None,
        }
    }

    pub fn app_id(raw: &str) -> Option<String> {
        exe_name(raw).map(|exe| format!("{APP_PREFIX}{exe}"))
    }

    pub fn label(&self) -> String {
        match self {
            Self::Desktop => "Son du PC".to_owned(),
            Self::App(exe) => format!("Appli : {}", display_name(exe)),
            Self::Aura { host, .. } if host == "127.0.0.1" => "BLAST (Aura)".to_owned(),
            Self::Aura { host, .. } => format!("BLAST (Aura) — {host}"),
        }
    }
}

// [AUD-45]
pub fn exe_name(raw: &str) -> Option<String> {
    let name = raw
        .rsplit(['/', '\\'])
        .next()
        .unwrap_or_default()
        .trim()
        .to_owned();
    let ok = !name.is_empty()
        && name.chars().count() <= MAX_EXE_CHARS
        && !name.chars().any(char::is_control)
        && name != "."
        && name != "..";
    ok.then_some(name)
}

fn display_name(exe: &str) -> &str {
    let lower = exe.to_ascii_lowercase();
    if lower.ends_with(".exe") {
        &exe[..exe.len() - 4]
    } else {
        exe
    }
}

pub fn same_exe(a: &str, b: &str) -> bool {
    display_name(a).eq_ignore_ascii_case(display_name(b))
}

// [AUD-46]
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RunningApp {
    pub exe: String,
    pub name: String,
}

pub fn running_apps() -> Vec<RunningApp> {
    let mut apps = platform::running_apps();
    apps.sort_by_key(|a| a.name.to_lowercase());
    apps.dedup_by(|a, b| same_exe(&a.exe, &b.exe));
    apps
}

// [AUD-55]
pub const BLAST_EXE: &str = if cfg!(windows) {
    "BLAST Broadcaster.exe"
} else {
    "blast-broadcaster"
};

pub fn blast_exe(running: &[RunningApp]) -> String {
    running
        .iter()
        .find(|a| {
            let n = display_name(&a.exe).to_ascii_lowercase();
            n == "blast-broadcaster" || n == "blast broadcaster"
        })
        .map_or_else(|| BLAST_EXE.to_owned(), |a| a.exe.clone())
}

// [AUD-68]
pub fn desktop_excludes_self() -> bool {
    #[cfg(target_os = "linux")]
    {
        crate::pipewire::available()
    }
    #[cfg(not(target_os = "linux"))]
    {
        cfg!(windows)
    }
}

pub(crate) trait PcmReader {
    fn read(&mut self, out: &mut [f32]) -> Result<usize, String>;
}

impl InputCapture {
    // [AUD-47]
    pub fn system(source: &SystemSource) -> Result<Self, AudioError> {
        if !matches!(source, SystemSource::Aura { .. }) {
            platform::check(source)?;
        }
        let levels = Arc::new(SharedLevels::default());
        let loudness = Arc::new(Loudness::new(ENGINE_CHANNELS as u32, ENGINE_RATE));
        let ring = Arc::new(SampleRing::new(INPUT_RING_SAMPLES));
        let (stop_tx, stop_rx) = mpsc::channel::<()>();
        let worker = {
            let source = source.clone();
            let levels = levels.clone();
            let loudness = loudness.clone();
            let ring = ring.clone();
            thread::Builder::new()
                .name("lens-audio-system".to_owned())
                .spawn(move || pump(&source, &ring, &levels, &loudness, &stop_rx))
                .map_err(|e| AudioError::Device(e.to_string()))?
        };
        Ok(Self {
            stop: Some(stop_tx),
            worker: Some(worker),
            levels,
            loudness,
            ring,
            device: DeviceInfo {
                name: source.label(),
                channels: ENGINE_CHANNELS as u16,
                sample_rate: ENGINE_RATE,
                is_default: false,
            },
        })
    }
}

// [AUD-78]
fn open_reader(source: &SystemSource) -> Result<Box<dyn PcmReader>, String> {
    match source {
        SystemSource::Aura { host, port } => {
            crate::aura::AuraReader::connect(host, *port).map(|r| Box::new(r) as Box<dyn PcmReader>)
        }
        _ => platform::open(source),
    }
}

fn stopped(stop: &mpsc::Receiver<()>) -> bool {
    !matches!(stop.try_recv(), Err(TryRecvError::Empty))
}

fn pump(
    source: &SystemSource,
    ring: &SampleRing,
    levels: &SharedLevels,
    loudness: &Loudness,
    stop: &mpsc::Receiver<()>,
) {
    platform::init_thread();
    let mut buffer = vec![0.0f32; CHUNK];
    while !stopped(stop) {
        let Ok(mut reader) = open_reader(source) else {
            thread::sleep(RETRY);
            continue;
        };
        while !stopped(stop) {
            match reader.read(&mut buffer) {
                Ok(0) => {}
                Ok(n) => {
                    let n = n - n % ENGINE_CHANNELS;
                    let block = &buffer[..n];
                    let (peak, rms) = block_levels(block);
                    levels.record(peak, rms);
                    loudness.feed(block);
                    ring.push(block);
                }
                Err(_) => break,
            }
        }
    }
}

#[cfg(target_os = "linux")]
mod platform {
    use std::io::Read;
    use std::process::{Child, ChildStdout, Command, Stdio};
    use std::time::Instant;

    use super::{PcmReader, RunningApp, SystemSource, same_exe};
    use crate::AudioError;

    const MOVE_EVERY: std::time::Duration = std::time::Duration::from_secs(2);

    pub fn init_thread() {}

    pub fn check(_source: &SystemSource) -> Result<(), AudioError> {
        let found = Command::new("parec")
            .arg("--version")
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .is_ok_and(|s| s.success());
        if found {
            Ok(())
        } else {
            Err(AudioError::Device(
                "parec absent : sudo apt install pulseaudio-utils".to_owned(),
            ))
        }
    }

    // [AUD-48]
    pub fn parec_args(device: &str) -> Vec<String> {
        [
            "--device",
            device,
            "--format=float32le",
            "--rate=48000",
            "--channels=2",
            "--latency-msec=20",
            "--raw",
            "--client-name=Black-Lab LENS",
        ]
        .iter()
        .map(|s| (*s).to_owned())
        .collect()
    }

    struct Parec {
        child: Child,
        out: ChildStdout,
        bytes: Vec<u8>,
        route: Option<AppRoute>,
    }

    impl Drop for Parec {
        fn drop(&mut self) {
            let _ = self.child.kill();
            let _ = self.child.wait();
        }
    }

    impl PcmReader for Parec {
        fn read(&mut self, out: &mut [f32]) -> Result<usize, String> {
            if let Some(route) = self.route.as_mut() {
                route.follow();
            }
            self.bytes.resize(out.len() * 4, 0);
            let n = self.out.read(&mut self.bytes).map_err(|e| e.to_string())?;
            if n == 0 {
                return Err("flux terminé".to_owned());
            }
            let whole = n - n % 4;
            if whole < n {
                let mut rest = vec![0u8; 4 - (n - whole)];
                self.out.read_exact(&mut rest).map_err(|e| e.to_string())?;
                self.bytes[n..n + rest.len()].copy_from_slice(&rest);
            }
            let count = n.div_ceil(4);
            let (words, _) = self.bytes[..count * 4].as_chunks::<4>();
            for (dst, src) in out.iter_mut().zip(words) {
                *dst = f32::from_le_bytes(*src);
            }
            Ok(count)
        }
    }

    fn pactl(args: &[&str]) -> Option<String> {
        let out = Command::new("pactl")
            .args(args)
            .stdin(Stdio::null())
            .stderr(Stdio::null())
            .output()
            .ok()?;
        out.status
            .success()
            .then(|| String::from_utf8_lossy(&out.stdout).into_owned())
    }

    // [AUD-49]
    pub fn sink_name(exe: &str) -> String {
        let clean: String = super::display_name(exe)
            .chars()
            .map(|c| {
                if c.is_ascii_alphanumeric() {
                    c.to_ascii_lowercase()
                } else {
                    '_'
                }
            })
            .take(40)
            .collect();
        format!("lens_app_{clean}")
    }

    struct AppRoute {
        exe: String,
        sink: String,
        modules: Vec<String>,
        last: Option<Instant>,
    }

    impl AppRoute {
        fn open(exe: &str) -> Result<Self, String> {
            let sink = sink_name(exe);
            unload_leftovers(&sink);
            let description = format!(
                "sink_properties=device.description=LENS-{}",
                sink.trim_start_matches("lens_app_")
            );
            let null = pactl(&[
                "load-module",
                "module-null-sink",
                &format!("sink_name={sink}"),
                &description,
            ])
            .ok_or("pactl : impossible de créer la sortie virtuelle")?;
            let mut route = Self {
                exe: exe.to_owned(),
                sink: sink.clone(),
                modules: vec![null.trim().to_owned()],
                last: None,
            };
            let loopback = pactl(&[
                "load-module",
                "module-loopback",
                &format!("source={sink}.monitor"),
                "sink=@DEFAULT_SINK@",
                "latency_msec=30",
            ])
            .ok_or("pactl : impossible de renvoyer le son vers vos enceintes")?;
            route.modules.push(loopback.trim().to_owned());
            route.follow();
            Ok(route)
        }

        fn follow(&mut self) {
            if self.last.is_some_and(|t| t.elapsed() < MOVE_EVERY) {
                return;
            }
            self.last = Some(Instant::now());
            for (index, names, sink) in sink_inputs() {
                if names.iter().any(|n| same_exe(n, &self.exe)) && sink != self.sink {
                    let _ = pactl(&["move-sink-input", &index, &self.sink]);
                }
            }
        }
    }

    impl Drop for AppRoute {
        fn drop(&mut self) {
            for module in self.modules.iter().rev() {
                let _ = pactl(&["unload-module", module]);
            }
        }
    }

    fn unload_leftovers(sink: &str) {
        let Some(json) = pactl(&["-f", "json", "list", "modules"]) else {
            return;
        };
        let Ok(serde_json::Value::Array(list)) = serde_json::from_str::<serde_json::Value>(&json)
        else {
            return;
        };
        for m in list {
            let argument = m["argument"].as_str().unwrap_or_default();
            if (argument.contains(&format!("sink_name={sink}"))
                || argument.contains(&format!("source={sink}.monitor")))
                && let Some(index) = m["index"].as_u64()
            {
                let _ = pactl(&["unload-module", &index.to_string()]);
            }
        }
    }

    fn sink_names() -> Vec<(u64, String)> {
        let Some(json) = pactl(&["-f", "json", "list", "sinks"]) else {
            return Vec::new();
        };
        let Ok(serde_json::Value::Array(list)) = serde_json::from_str::<serde_json::Value>(&json)
        else {
            return Vec::new();
        };
        list.iter()
            .filter_map(|s| Some((s["index"].as_u64()?, s["name"].as_str()?.to_owned())))
            .collect()
    }

    fn sink_inputs() -> Vec<(String, Vec<String>, String)> {
        let Some(json) = pactl(&["-f", "json", "list", "sink-inputs"]) else {
            return Vec::new();
        };
        let Ok(serde_json::Value::Array(list)) = serde_json::from_str::<serde_json::Value>(&json)
        else {
            return Vec::new();
        };
        let sinks = sink_names();
        list.iter()
            .filter_map(|i| {
                let index = i["index"].as_u64()?.to_string();
                let props = &i["properties"];
                let names: Vec<String> = ["application.process.binary", "application.name"]
                    .iter()
                    .filter_map(|k| props[*k].as_str().map(str::to_owned))
                    .collect();
                if names.is_empty() {
                    return None;
                }
                let sink_index = i["sink"].as_u64();
                let sink = sinks
                    .iter()
                    .find(|(n, _)| Some(*n) == sink_index)
                    .map(|(_, name)| name.clone())
                    .unwrap_or_default();
                Some((index, names, sink))
            })
            .collect()
    }

    pub fn running_apps() -> Vec<RunningApp> {
        let Some(json) = pactl(&["-f", "json", "list", "sink-inputs"]) else {
            return Vec::new();
        };
        let Ok(serde_json::Value::Array(list)) = serde_json::from_str::<serde_json::Value>(&json)
        else {
            return Vec::new();
        };
        let own = std::env::current_exe()
            .ok()
            .and_then(|p| p.file_name().map(|n| n.to_string_lossy().into_owned()))
            .unwrap_or_default();
        list.iter()
            .filter_map(|i| {
                let props = &i["properties"];
                let exe = props["application.process.binary"].as_str()?.to_owned();
                if same_exe(&exe, &own) || exe.starts_with("pipewire") {
                    return None;
                }
                let name = props["application.name"]
                    .as_str()
                    .filter(|n| !n.trim().is_empty())
                    .unwrap_or(&exe)
                    .to_owned();
                Some(RunningApp { exe, name })
            })
            .collect()
    }

    pub fn open(source: &SystemSource) -> Result<Box<dyn PcmReader>, String> {
        if *source == SystemSource::Desktop
            && crate::pipewire::available()
            && let Ok(reader) = crate::pipewire::PwDesktop::open()
        {
            return Ok(Box::new(reader));
        }
        let (device, route) = match source {
            SystemSource::Desktop => ("@DEFAULT_MONITOR@".to_owned(), None),
            SystemSource::App(exe) => {
                let route = AppRoute::open(exe)?;
                (format!("{}.monitor", route.sink), Some(route))
            }
            SystemSource::Aura { .. } => return Err("source Aura".to_owned()),
        };
        let mut child = Command::new("parec")
            .args(parec_args(&device))
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|e| e.to_string())?;
        let out = child.stdout.take().ok_or("parec sans sortie")?;
        Ok(Box::new(Parec {
            child,
            out,
            bytes: Vec::new(),
            route,
        }))
    }
}

#[cfg(windows)]
mod platform {
    use std::collections::VecDeque;

    use sysinfo::{Pid, ProcessesToUpdate, System};
    use wasapi::{
        AudioCaptureClient, AudioClient, DeviceEnumerator, Direction, Handle, SampleType,
        StreamMode, WaveFormat,
    };

    use super::{PcmReader, RunningApp, SystemSource, same_exe};
    use crate::AudioError;

    pub fn init_thread() {
        let _ = wasapi::initialize_mta();
    }

    pub fn check(_source: &SystemSource) -> Result<(), AudioError> {
        Ok(())
    }

    struct Loopback {
        _client: AudioClient,
        capture: AudioCaptureClient,
        event: Handle,
        queue: VecDeque<u8>,
        pid: u32,
        system: System,
        watch: bool,
    }

    impl PcmReader for Loopback {
        fn read(&mut self, out: &mut [f32]) -> Result<usize, String> {
            if self.queue.len() < out.len() * 4 {
                if self.event.wait_for_event(100).is_err() {
                    if self.watch && !alive(&mut self.system, self.pid) {
                        return Err("application fermée".to_owned());
                    }
                    return Ok(0);
                }
                self.capture
                    .read_from_device_to_deque(&mut self.queue)
                    .map_err(|e| e.to_string())?;
            }
            let frames = (self.queue.len() / 4).min(out.len());
            for dst in out.iter_mut().take(frames) {
                let mut b = [0u8; 4];
                for byte in &mut b {
                    *byte = self.queue.pop_front().unwrap_or(0);
                }
                *dst = f32::from_le_bytes(b);
            }
            Ok(frames)
        }
    }

    fn alive(system: &mut System, pid: u32) -> bool {
        let pid = Pid::from_u32(pid);
        system.refresh_processes(ProcessesToUpdate::Some(&[pid]), true);
        system.process(pid).is_some()
    }

    // [AUD-50]
    fn find_root(system: &System, exe: &str) -> Option<u32> {
        let matches: Vec<_> = system
            .processes()
            .values()
            .filter(|p| same_exe(&p.name().to_string_lossy(), exe))
            .collect();
        matches
            .iter()
            .find(|p| {
                p.parent()
                    .and_then(|parent| system.process(parent))
                    .is_none_or(|parent| !same_exe(&parent.name().to_string_lossy(), exe))
            })
            .or(matches.first())
            .map(|p| p.pid().as_u32())
    }

    pub fn open(source: &SystemSource) -> Result<Box<dyn PcmReader>, String> {
        let mut system = System::new().map_err(|e| e.to_string())?;
        system.refresh_processes(ProcessesToUpdate::All, true);
        let (pid, include, watch) = match source {
            SystemSource::Desktop => (std::process::id(), false, false),
            SystemSource::App(exe) => (
                find_root(&system, exe).ok_or("application pas lancée")?,
                true,
                true,
            ),
            SystemSource::Aura { .. } => return Err("source Aura".to_owned()),
        };
        let format = WaveFormat::new(32, 32, SampleType::Float, 48_000, 2, None);
        let mut client = AudioClient::new_application_loopback_client(pid, include)
            .map_err(|e| e.to_string())?;
        client
            .initialize_client(
                &format,
                Direction::Capture,
                StreamMode::EventsShared {
                    autoconvert: true,
                    buffer_duration_hns: 0,
                },
                None,
            )
            .map_err(|e| e.to_string())?;
        let event = client.set_get_eventhandle().map_err(|e| e.to_string())?;
        let capture = client.get_audiocaptureclient().map_err(|e| e.to_string())?;
        client.start_stream().map_err(|e| e.to_string())?;
        Ok(Box::new(Loopback {
            _client: client,
            capture,
            event,
            queue: VecDeque::new(),
            pid,
            system,
            watch,
        }))
    }

    pub fn running_apps() -> Vec<RunningApp> {
        let _ = wasapi::initialize_mta();
        let Ok(mut system) = System::new() else {
            return Vec::new();
        };
        system.refresh_processes(ProcessesToUpdate::All, true);
        let own = std::process::id();
        let mut pids = Vec::new();
        if let Ok(enumerator) = DeviceEnumerator::new()
            && let Ok(devices) = enumerator.get_device_collection(Direction::Render)
        {
            for device in (&devices).into_iter().flatten() {
                let Ok(manager) = device.get_iaudiosessionmanager() else {
                    continue;
                };
                let Ok(sessions) = manager.get_audiosessionenumerator() else {
                    continue;
                };
                for control in (&sessions).into_iter().flatten() {
                    if let Ok(pid) = control.get_process_id()
                        && pid != 0
                        && pid != own
                    {
                        pids.push(pid);
                    }
                }
            }
        }
        pids.into_iter()
            .filter_map(|pid| system.process(Pid::from_u32(pid)))
            .map(|p| {
                let exe = p.name().to_string_lossy().into_owned();
                RunningApp {
                    name: super::display_name(&exe).to_owned(),
                    exe,
                }
            })
            .collect()
    }
}

#[cfg(not(any(target_os = "linux", windows)))]
mod platform {
    use super::{PcmReader, RunningApp, SystemSource};
    use crate::AudioError;

    pub fn init_thread() {}

    pub fn check(_source: &SystemSource) -> Result<(), AudioError> {
        Err(AudioError::Device(
            "capture du son système non prise en charge ici".to_owned(),
        ))
    }

    pub fn running_apps() -> Vec<RunningApp> {
        Vec::new()
    }

    pub fn open(_source: &SystemSource) -> Result<Box<dyn PcmReader>, String> {
        Err("non pris en charge".to_owned())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn blast_trouve_ou_par_defaut() {
        let app = |exe: &str| RunningApp {
            exe: exe.to_owned(),
            name: exe.to_owned(),
        };
        assert_eq!(blast_exe(&[app("firefox")]), BLAST_EXE);
        assert_eq!(
            blast_exe(&[app("firefox"), app("BLAST Broadcaster.EXE")]),
            "BLAST Broadcaster.EXE"
        );
        assert_eq!(blast_exe(&[app("blast-broadcaster")]), "blast-broadcaster");
        assert_eq!(blast_exe(&[app("blaster")]), BLAST_EXE);
    }

    #[test]
    fn identifiants_et_noms() {
        assert_eq!(
            SystemSource::parse("systeme:bureau"),
            Some(SystemSource::Desktop)
        );
        let id = SystemSource::app_id(r"C:\Program Files\Spotify\Spotify.exe").unwrap();
        assert_eq!(id, "systeme:app:Spotify.exe");
        let src = SystemSource::parse(&id).unwrap();
        assert_eq!(src.label(), "Appli : Spotify");
        assert!(same_exe("spotify", "Spotify.exe"));
        assert!(!same_exe("foobar2000.exe", "spotify"));
        assert_eq!(SystemSource::parse("systeme:app:"), None);
        assert_eq!(
            SystemSource::parse("systeme:aura"),
            Some(SystemSource::aura_local())
        );
        assert_eq!(
            SystemSource::parse("systeme:aura:studio.local:4461"),
            Some(SystemSource::Aura {
                host: "studio.local".into(),
                port: 4461
            })
        );
        assert_eq!(SystemSource::parse("systeme:aura:a b:4460"), None);
        assert_eq!(SystemSource::parse("systeme:aura:h:0"), None);
        assert_eq!(
            SystemSource::aura_id(None, 4460).as_deref(),
            Some("systeme:aura")
        );
        assert_eq!(
            SystemSource::aura_id(Some("192.168.1.9"), 4460).as_deref(),
            Some("systeme:aura:192.168.1.9:4460")
        );
        assert_eq!(SystemSource::parse("systeme:app:a/b"), None);
        assert_eq!(
            SystemSource::app_id("/usr/bin/foobar2000").unwrap(),
            "systeme:app:foobar2000"
        );
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn parec_et_sortie_virtuelle() {
        let a = platform::parec_args("@DEFAULT_MONITOR@").join(" ");
        assert!(a.contains("--format=float32le --rate=48000 --channels=2"));
        assert_eq!(
            platform::sink_name("Foobar 2000.exe"),
            "lens_app_foobar_2000"
        );
    }
}
