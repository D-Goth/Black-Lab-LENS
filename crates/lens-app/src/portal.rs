use std::sync::{Arc, Mutex};

use lens_output::CaptureFeed;

// [APP-167]
pub enum PortalState {
    Waiting,
    Ready(PortalCapture),
    Failed(String),
}

pub type PortalSlot = Arc<Mutex<PortalState>>;

// [APP-168]
#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
pub struct PortalCapture {
    pub feed: CaptureFeed,
    #[cfg(target_os = "linux")]
    _session: ashpd::desktop::Session<ashpd::desktop::screencast::Screencast>,
}

// [APP-169]
#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
pub fn gst_args(node: u32, width: u32, height: u32, fps: u32) -> Vec<String> {
    let caps = format!(
        "video/x-raw,format=RGBA,width={width},height={height},framerate={}/1",
        fps.max(1)
    );
    [
        "-q",
        "pipewiresrc",
        "fd=0",
        &format!("path={node}"),
        "do-timestamp=true",
        "keepalive-time=1000",
        "!",
        "videoconvert",
        "!",
        "videoscale",
        "!",
        "videorate",
        "!",
        &caps,
        "!",
        "fdsink",
        "fd=1",
        "sync=false",
    ]
    .iter()
    .map(|s| (*s).to_owned())
    .collect()
}

// [APP-170]
pub fn request(window: bool, width: u32, height: u32, fps: u32) -> PortalSlot {
    let slot: PortalSlot = Arc::new(Mutex::new(PortalState::Waiting));
    let target = slot.clone();
    let spawned = std::thread::Builder::new()
        .name("lens-portal".to_owned())
        .spawn(move || {
            let state = match open(window, width, height, fps) {
                Ok(capture) => PortalState::Ready(capture),
                Err(message) => PortalState::Failed(message),
            };
            if let Ok(mut s) = target.lock() {
                *s = state;
            }
        });
    if spawned.is_err()
        && let Ok(mut s) = slot.lock()
    {
        *s = PortalState::Failed("impossible de lancer la demande de capture".to_owned());
    }
    slot
}

#[cfg(target_os = "linux")]
fn open(window: bool, width: u32, height: u32, fps: u32) -> Result<PortalCapture, String> {
    use std::process::{Command, Stdio};

    use ashpd::desktop::PersistMode;
    use ashpd::desktop::screencast::{CursorMode, Screencast, SelectSourcesOptions, SourceType};

    let gst = which("gst-launch-1.0").ok_or_else(|| {
        "GStreamer absent : sudo apt install gstreamer1.0-tools gstreamer1.0-pipewire".to_owned()
    })?;
    tauri::async_runtime::block_on(async move {
        let proxy = Screencast::new()
            .await
            .map_err(|e| format!("portail de capture indisponible : {e}"))?;
        let session = proxy
            .create_session(Default::default())
            .await
            .map_err(|e| e.to_string())?;
        let kind = if window {
            SourceType::WINDOW
        } else {
            SourceType::MONITOR
        };
        let token = restore_token(window);
        proxy
            .select_sources(
                &session,
                SelectSourcesOptions::default()
                    .set_cursor_mode(CursorMode::EMBEDDED)
                    .set_sources(kind)
                    .set_multiple(false)
                    .set_persist_mode(PersistMode::Application)
                    .set_restore_token(token.as_deref()),
            )
            .await
            .map_err(|e| e.to_string())?;
        let streams = proxy
            .start(&session, None, Default::default())
            .await
            .map_err(|e| e.to_string())?
            .response()
            .map_err(|_| {
                remember_token(window, None);
                "capture refusée ou annulée".to_owned()
            })?;
        remember_token(window, streams.restore_token());
        let node = streams
            .streams()
            .first()
            .map(|s| s.pipe_wire_node_id())
            .ok_or_else(|| "aucun écran partagé".to_owned())?;
        let fd = proxy
            .open_pipe_wire_remote(&session, Default::default())
            .await
            .map_err(|e| e.to_string())?;
        let mut cmd = Command::new(gst);
        cmd.args(gst_args(node, width, height, fps))
            .stdin(Stdio::from(fd));
        let feed = CaptureFeed::spawn(cmd, width, height).map_err(|e| e.to_string())?;
        Ok(PortalCapture {
            feed,
            _session: session,
        })
    })
}

// [APP-288]
#[cfg(target_os = "linux")]
static TOKENS: Mutex<[Option<String>; 2]> = Mutex::new([None, None]);

#[cfg(target_os = "linux")]
fn restore_token(window: bool) -> Option<String> {
    TOKENS.lock().ok()?[usize::from(window)].take()
}

#[cfg(target_os = "linux")]
fn remember_token(window: bool, token: Option<&str>) {
    if let Ok(mut t) = TOKENS.lock() {
        t[usize::from(window)] = token.map(ToOwned::to_owned);
    }
}

#[cfg(not(target_os = "linux"))]
fn open(_window: bool, _width: u32, _height: u32, _fps: u32) -> Result<PortalCapture, String> {
    Err("capture par portail réservée à Linux".to_owned())
}

#[cfg(target_os = "linux")]
fn which(program: &str) -> Option<std::path::PathBuf> {
    std::env::var_os("PATH")?
        .to_string_lossy()
        .split(':')
        .map(|dir| std::path::Path::new(dir).join(program))
        .find(|p| p.is_file())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pipeline_gstreamer() {
        let a = gst_args(42, 1280, 720, 30).join(" ");
        assert!(a.starts_with("-q pipewiresrc fd=0 path=42"));
        assert!(a.contains("video/x-raw,format=RGBA,width=1280,height=720,framerate=30/1"));
        assert!(a.ends_with("fdsink fd=1 sync=false"));
    }
}
