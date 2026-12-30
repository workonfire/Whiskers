use std::collections::HashMap;
use std::io::{ErrorKind, Read, Write};
use std::os::unix::net::UnixStream;
use std::path::{Path, PathBuf};
use std::sync::{
    Arc, Mutex,
    atomic::{AtomicBool, Ordering},
};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use serde::Deserialize;
use whiskers_core::ScreenBounds;

use crate::{
    PET_APP_ID, PET_WINDOW_TITLE,
    wayland_bridge::{
        BridgeCapabilities, DesktopSnapshot, DesktopWindowInfo, WaylandDesktopBridge,
    },
};

const SWAY_IPC_MAGIC: &[u8; 6] = b"i3-ipc";
const IPC_SUBSCRIBE: u32 = 2;
const IPC_GET_TREE: u32 = 4;
const MAX_IPC_PAYLOAD_BYTES: usize = 32 * 1024 * 1024;

const CMD_IO_TIMEOUT: Duration = Duration::from_millis(250);
const EVENT_READ_TIMEOUT: Duration = Duration::from_millis(50);
const GEOMETRY_REFRESH_INTERVAL: Duration = Duration::from_millis(50);
const EVENT_RECONNECT_BACKOFF: Duration = Duration::from_millis(500);

#[derive(Debug, Default, Deserialize)]
struct SwayRect {
    #[serde(default)]
    x: i32,
    #[serde(default)]
    y: i32,
    #[serde(default)]
    width: i32,
    #[serde(default)]
    height: i32,
}

#[derive(Debug, Default, Deserialize)]
struct SwayNode {
    #[serde(default)]
    id: i64,
    #[serde(default, rename = "type")]
    node_type: String,
    #[serde(default)]
    name: Option<String>,
    #[serde(default)]
    app_id: Option<String>,
    #[serde(default)]
    pid: Option<i64>,
    #[serde(default)]
    window: Option<i64>,
    #[serde(default)]
    layout: String,
    #[serde(default)]
    focused: bool,
    #[serde(default)]
    active: Option<bool>,
    #[serde(default)]
    visible: Option<bool>,
    #[serde(default)]
    fullscreen_mode: u8,
    #[serde(default)]
    rect: SwayRect,
    #[serde(default)]
    focus: Vec<i64>,
    #[serde(default)]
    nodes: Vec<SwayNode>,
    #[serde(default)]
    floating_nodes: Vec<SwayNode>,
}

impl SwayNode {
    fn is_own_pet(&self) -> bool {
        self.app_id.as_deref() == Some(PET_APP_ID)
            || self.name.as_deref() == Some(PET_WINDOW_TITLE)
    }

    fn is_leaf_window(&self) -> bool {
        self.nodes.is_empty()
            && self.floating_nodes.is_empty()
            && (self.node_type == "con" || self.node_type == "floating_con")
            && (self.pid.is_some() || self.app_id.is_some() || self.window.is_some())
    }
}

/// Companion bridge for Sway (and Sway-IPC compatible compositors such as Scroll)
/// using the native `$SWAYSOCK` binary IPC protocol (`SUBSCRIBE` + `GET_TREE`).
pub struct SwayBridge {
    state: Arc<Mutex<Arc<DesktopSnapshot>>>,
    last_refresh: Arc<Mutex<Instant>>,
    refresh_requested: Arc<AtomicBool>,
    stop: Arc<AtomicBool>,
    worker: Option<JoinHandle<()>>,
}

impl SwayBridge {
    pub fn try_connect() -> Option<Self> {
        let socket_path = discover_sway_socket()?;
        Self::connect_with_socket(socket_path)
    }

    pub(crate) fn connect_with_socket(socket_path: PathBuf) -> Option<Self> {
        let initial = match fetch_snapshot(&socket_path) {
            Ok(snap) => snap,
            Err(err) => {
                tracing::warn!(
                    socket = %socket_path.display(),
                    "Failed to query Sway IPC socket: {err}"
                );
                return None;
            }
        };

        let state = Arc::new(Mutex::new(Arc::new(initial)));
        let last_refresh = Arc::new(Mutex::new(Instant::now()));
        let refresh_requested = Arc::new(AtomicBool::new(false));
        let stop = Arc::new(AtomicBool::new(false));

        let worker = spawn_event_worker(
            socket_path.clone(),
            Arc::clone(&state),
            Arc::clone(&last_refresh),
            Arc::clone(&refresh_requested),
            Arc::clone(&stop),
        );

        tracing::info!(
            socket = %socket_path.display(),
            "Connected to Sway native IPC bridge (window perching & fullscreen active)"
        );

        Some(Self {
            state,
            last_refresh,
            refresh_requested,
            stop,
            worker: Some(worker),
        })
    }
}

impl WaylandDesktopBridge for SwayBridge {
    fn name(&self) -> &'static str {
        "sway"
    }

    fn capabilities(&self) -> BridgeCapabilities {
        BridgeCapabilities {
            window_geometry: true,
            fullscreen_detection: true,
            global_cursor: false,
            overview_detection: false,
        }
    }

    fn desktop_snapshot(&mut self) -> Arc<DesktopSnapshot> {
        // Like Hyprland, Sway's `window` event fires on move/resize completion rather than
        // every drag pixel; request a throttled background refresh during active polling.
        if let Ok(last) = self.last_refresh.lock()
            && last.elapsed() >= GEOMETRY_REFRESH_INTERVAL
        {
            self.refresh_requested.store(true, Ordering::Relaxed);
        }
        self.state
            .lock()
            .map(|g| Arc::clone(&g))
            .unwrap_or_else(|_| Arc::new(DesktopSnapshot::default()))
    }
}

impl Drop for SwayBridge {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        if let Some(handle) = self.worker.take() {
            let _ = handle.join();
        }
    }
}

fn spawn_event_worker(
    socket_path: PathBuf,
    state: Arc<Mutex<Arc<DesktopSnapshot>>>,
    last_refresh: Arc<Mutex<Instant>>,
    refresh_requested: Arc<AtomicBool>,
    stop: Arc<AtomicBool>,
) -> JoinHandle<()> {
    thread::Builder::new()
        .name("whiskers-sway-ipc".into())
        .spawn(move || {
            let refresh_now = |sock: &Path| {
                if let Ok(snap) = fetch_snapshot(sock) {
                    if let Ok(mut guard) = state.lock() {
                        *guard = Arc::new(snap);
                    }
                    if let Ok(mut ts) = last_refresh.lock() {
                        *ts = Instant::now();
                    }
                }
            };

            while !stop.load(Ordering::Relaxed) {
                let Ok(mut stream) = UnixStream::connect(&socket_path) else {
                    if refresh_requested.swap(false, Ordering::Relaxed) {
                        refresh_now(&socket_path);
                    }
                    sleep_interruptible(&stop, EVENT_RECONNECT_BACKOFF);
                    continue;
                };
                let _ = stream.set_read_timeout(Some(CMD_IO_TIMEOUT));
                let _ = stream.set_write_timeout(Some(CMD_IO_TIMEOUT));

                let sub_payload = br#"["window","workspace","output"]"#;
                if write_ipc_message(&mut stream, IPC_SUBSCRIBE, sub_payload).is_err() {
                    sleep_interruptible(&stop, EVENT_RECONNECT_BACKOFF);
                    continue;
                }
                // Consume subscribe reply (`{"success": true}`).
                if read_ipc_message(&mut stream).is_err() {
                    sleep_interruptible(&stop, EVENT_RECONNECT_BACKOFF);
                    continue;
                }

                let _ = stream.set_read_timeout(Some(EVENT_READ_TIMEOUT));

                while !stop.load(Ordering::Relaxed) {
                    match read_ipc_message(&mut stream) {
                        Ok((_msg_type, _payload)) => {
                            refresh_requested.store(false, Ordering::Relaxed);
                            refresh_now(&socket_path);
                        }
                        Err(err)
                            if matches!(err.kind(), ErrorKind::WouldBlock | ErrorKind::TimedOut) =>
                        {
                            if refresh_requested.swap(false, Ordering::Relaxed) {
                                refresh_now(&socket_path);
                            }
                        }
                        Err(err) if err.kind() == ErrorKind::Interrupted => continue,
                        Err(_) => break,
                    }
                }

                if !stop.load(Ordering::Relaxed) {
                    sleep_interruptible(&stop, EVENT_RECONNECT_BACKOFF);
                }
            }
        })
        .expect("failed to spawn Sway IPC worker thread")
}

fn sleep_interruptible(stop: &AtomicBool, total: Duration) {
    let deadline = Instant::now() + total;
    while !stop.load(Ordering::Relaxed) && Instant::now() < deadline {
        thread::sleep(Duration::from_millis(25));
    }
}

pub(crate) fn discover_sway_socket() -> Option<PathBuf> {
    let raw = std::env::var("SWAYSOCK").ok()?;
    resolve_sway_socket(&raw)
}

pub(crate) fn resolve_sway_socket(raw: &str) -> Option<PathBuf> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return None;
    }
    let path = PathBuf::from(trimmed);
    path.exists().then_some(path)
}

pub(crate) fn write_ipc_message<W: Write>(
    writer: &mut W,
    msg_type: u32,
    payload: &[u8],
) -> std::io::Result<()> {
    let mut header = [0u8; 14];
    header[..6].copy_from_slice(SWAY_IPC_MAGIC);
    header[6..10].copy_from_slice(&(payload.len() as u32).to_ne_bytes());
    header[10..14].copy_from_slice(&msg_type.to_ne_bytes());
    writer.write_all(&header)?;
    if !payload.is_empty() {
        writer.write_all(payload)?;
    }
    writer.flush()
}

pub(crate) fn read_ipc_message<R: Read>(reader: &mut R) -> std::io::Result<(u32, Vec<u8>)> {
    let mut header = [0u8; 14];
    reader.read_exact(&mut header)?;
    if &header[..6] != SWAY_IPC_MAGIC {
        return Err(std::io::Error::new(
            ErrorKind::InvalidData,
            "invalid Sway IPC magic header",
        ));
    }
    let len = u32::from_ne_bytes([header[6], header[7], header[8], header[9]]) as usize;
    let msg_type = u32::from_ne_bytes([header[10], header[11], header[12], header[13]]);
    if len > MAX_IPC_PAYLOAD_BYTES {
        return Err(std::io::Error::new(
            ErrorKind::InvalidData,
            "Sway IPC payload exceeds safety limit",
        ));
    }
    let mut payload = vec![0u8; len];
    if len > 0 {
        reader.read_exact(&mut payload)?;
    }
    Ok((msg_type, payload))
}

fn fetch_snapshot(socket_path: &Path) -> Result<DesktopSnapshot, String> {
    let mut stream = UnixStream::connect(socket_path).map_err(|e| e.to_string())?;
    stream
        .set_read_timeout(Some(CMD_IO_TIMEOUT))
        .map_err(|e| e.to_string())?;
    stream
        .set_write_timeout(Some(CMD_IO_TIMEOUT))
        .map_err(|e| e.to_string())?;

    write_ipc_message(&mut stream, IPC_GET_TREE, &[])
        .map_err(|e| format!("GET_TREE write failed: {e}"))?;
    let (_msg_type, payload) =
        read_ipc_message(&mut stream).map_err(|e| format!("GET_TREE read failed: {e}"))?;
    let raw = String::from_utf8(payload).map_err(|e| format!("invalid UTF-8 GET_TREE: {e}"))?;
    parse_sway_tree(&raw)
}

#[derive(PartialEq, Eq, PartialOrd, Ord)]
struct SwayStackKey {
    not_fullscreen: bool,
    not_floating: bool,
    focus_rank: usize,
    not_focused: bool,
    id: i64,
}

pub(crate) fn parse_sway_tree(tree_json: &str) -> Result<DesktopSnapshot, String> {
    let root: SwayNode =
        serde_json::from_str(tree_json).map_err(|e| format!("invalid Sway GET_TREE json: {e}"))?;

    let mut primary_output: Option<String> = None;
    let mut fallback_output: Option<String> = None;
    let mut collected: Vec<(DesktopWindowInfo, SwayStackKey)> = Vec::new();
    let mut fullscreen_rects = Vec::new();
    let mut fullscreen_active_any = false;

    for output in &root.nodes {
        if output.node_type != "output" {
            continue;
        }
        let Some(out_name) = output.name.as_deref() else {
            continue;
        };
        if out_name == "__i3" || output.active == Some(false) {
            continue;
        }
        if fallback_output.is_none() && !out_name.trim().is_empty() {
            fallback_output = Some(out_name.to_string());
        }
        if output.focused && primary_output.is_none() {
            primary_output = Some(out_name.to_string());
        }

        for ws in &output.nodes {
            if ws.node_type != "workspace" {
                continue;
            }
            if ws.visible == Some(false) {
                continue;
            }
            // If `visible` is absent (older/minimal JSON), treat only focused workspaces as visible.
            if ws.visible.is_none() && !ws.focused {
                continue;
            }
            if ws.focused && primary_output.is_none() {
                primary_output = Some(out_name.to_string());
            }

            let focus_ranks: HashMap<i64, usize> = ws
                .focus
                .iter()
                .enumerate()
                .map(|(idx, &id)| (id, idx))
                .collect();

            for floating in &ws.floating_nodes {
                let rank = focus_ranks.get(&floating.id).copied().unwrap_or(usize::MAX);
                collect_windows(
                    floating,
                    true,
                    rank,
                    &mut collected,
                    &mut fullscreen_rects,
                    &mut fullscreen_active_any,
                );
            }
            for tiled in &ws.nodes {
                let rank = focus_ranks.get(&tiled.id).copied().unwrap_or(usize::MAX);
                collect_windows(
                    tiled,
                    false,
                    rank,
                    &mut collected,
                    &mut fullscreen_rects,
                    &mut fullscreen_active_any,
                );
            }
        }
    }

    collected.sort_by(|a, b| a.1.cmp(&b.1));

    Ok(DesktopSnapshot {
        windows: collected.into_iter().map(|(w, _)| w).collect(),
        fullscreen_rects,
        fullscreen_active_any,
        overview_active: false,
        primary_output: primary_output.or(fallback_output),
    })
}

fn collect_windows(
    node: &SwayNode,
    is_floating: bool,
    branch_rank: usize,
    out: &mut Vec<(DesktopWindowInfo, SwayStackKey)>,
    fullscreen_rects: &mut Vec<ScreenBounds>,
    fullscreen_active_any: &mut bool,
) {
    if node.is_leaf_window() {
        if node.is_own_pet() || node.visible == Some(false) {
            return;
        }
        if node.rect.width <= 0 || node.rect.height <= 0 {
            return;
        }
        let bounds = ScreenBounds::new(
            node.rect.x,
            node.rect.y,
            node.rect.width,
            node.rect.height,
        );
        let fullscreen = node.fullscreen_mode > 0;
        if fullscreen {
            fullscreen_rects.push(bounds);
            if node.fullscreen_mode >= 2 {
                *fullscreen_active_any = true;
            }
        }
        out.push((
            DesktopWindowInfo {
                id: node.id.to_string(),
                bounds,
                active: node.focused,
                fullscreen,
            },
            SwayStackKey {
                not_fullscreen: !fullscreen,
                not_floating: !is_floating,
                focus_rank: branch_rank,
                not_focused: !node.focused,
                id: node.id,
            },
        ));
        return;
    }

    let is_tabbed_or_stacked = node.layout == "tabbed" || node.layout == "stacked";
    let active_child_id = if is_tabbed_or_stacked {
        node.focus.first().copied()
    } else {
        None
    };

    for child in &node.nodes {
        if let Some(active_id) = active_child_id
            && child.id != active_id
        {
            continue;
        }
        collect_windows(
            child,
            is_floating,
            branch_rank,
            out,
            fullscreen_rects,
            fullscreen_active_any,
        );
    }

    for child in &node.floating_nodes {
        collect_windows(
            child,
            true,
            branch_rank,
            out,
            fullscreen_rects,
            fullscreen_active_any,
        );
    }
}

#[cfg(test)]
mod tests;
