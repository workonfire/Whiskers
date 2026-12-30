use std::collections::HashMap;
use std::io::{BufRead, BufReader, ErrorKind, Write};
use std::os::unix::net::UnixStream;
use std::path::{Path, PathBuf};
use std::sync::{
    Arc, Mutex,
    atomic::{AtomicBool, Ordering},
};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use serde::Deserialize;
use serde_json::Value;
use whiskers_core::ScreenBounds;

use crate::{
    PET_APP_ID, PET_WINDOW_TITLE,
    wayland_bridge::{
        BridgeCapabilities, DesktopSnapshot, DesktopWindowInfo, WaylandDesktopBridge,
    },
};

const CMD_IO_TIMEOUT: Duration = Duration::from_millis(250);
const EVENT_READ_TIMEOUT: Duration = Duration::from_millis(50);
const EVENT_RECONNECT_BACKOFF: Duration = Duration::from_millis(500);
const FULLSCREEN_SIZE_TOLERANCE_PX: i32 = 2;

#[derive(Debug, Clone, Default, Deserialize)]
pub(crate) struct NiriLogicalOutput {
    #[serde(default)]
    pub(crate) x: i32,
    #[serde(default)]
    pub(crate) y: i32,
    #[serde(default)]
    pub(crate) width: u32,
    #[serde(default)]
    pub(crate) height: u32,
}

#[derive(Debug, Clone, Default, Deserialize)]
pub(crate) struct NiriOutput {
    #[serde(default)]
    pub(crate) name: String,
    #[serde(default)]
    pub(crate) logical: Option<NiriLogicalOutput>,
}

#[derive(Debug, Clone, Default, Deserialize)]
pub(crate) struct NiriWorkspace {
    #[serde(default)]
    pub(crate) id: u64,
    #[serde(default)]
    pub(crate) output: Option<String>,
    #[serde(default)]
    pub(crate) is_active: bool,
    #[serde(default)]
    pub(crate) is_focused: bool,
    #[serde(default)]
    pub(crate) active_window_id: Option<u64>,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord, Deserialize)]
pub(crate) struct NiriTimestamp {
    #[serde(default)]
    pub(crate) secs: u64,
    #[serde(default)]
    pub(crate) nanos: u32,
}

#[derive(Debug, Clone, Default, Deserialize)]
pub(crate) struct NiriWindowLayout {
    #[serde(default)]
    pub(crate) tile_size: (f64, f64),
    #[serde(default)]
    pub(crate) window_size: (i32, i32),
    #[serde(default)]
    pub(crate) tile_pos_in_workspace_view: Option<(f64, f64)>,
    #[serde(default)]
    pub(crate) window_offset_in_tile: (f64, f64),
}

#[derive(Debug, Clone, Default, Deserialize)]
pub(crate) struct NiriWindow {
    #[serde(default)]
    pub(crate) id: u64,
    #[serde(default)]
    pub(crate) title: Option<String>,
    #[serde(default)]
    pub(crate) app_id: Option<String>,
    #[serde(default)]
    pub(crate) workspace_id: Option<u64>,
    #[serde(default)]
    pub(crate) is_focused: bool,
    #[serde(default)]
    pub(crate) is_floating: bool,
    /// Optional explicit fullscreen flag if exposed by newer Niri builds.
    #[serde(default)]
    pub(crate) is_fullscreen: Option<bool>,
    #[serde(default)]
    pub(crate) focus_timestamp: Option<NiriTimestamp>,
    #[serde(default)]
    pub(crate) layout: NiriWindowLayout,
}

impl NiriWindow {
    fn is_own_pet(&self) -> bool {
        self.app_id.as_deref() == Some(PET_APP_ID)
            || self.title.as_deref() == Some(PET_WINDOW_TITLE)
    }
}

#[derive(Debug, Default)]
pub(crate) struct NiriModel {
    pub(crate) outputs: HashMap<String, NiriOutput>,
    pub(crate) workspaces: HashMap<u64, NiriWorkspace>,
    pub(crate) windows: HashMap<u64, NiriWindow>,
    pub(crate) overview_open: bool,
}

impl NiriModel {
    pub(crate) fn has_unknown_workspace_output(&self) -> bool {
        self.workspaces.values().any(|ws| {
            ws.output
                .as_deref()
                .is_some_and(|name| !name.is_empty() && !self.outputs.contains_key(name))
        })
    }

    /// Applies a single JSON-encoded `niri_ipc::Event` line.
    /// Returns `true` when the desktop snapshot needs to be rebuilt.
    pub(crate) fn apply_event_line(&mut self, line: &str) -> bool {
        let Ok(Value::Object(map)) = serde_json::from_str::<Value>(line) else {
            return false;
        };
        let Some((variant, payload)) = map.into_iter().next() else {
            return false;
        };

        match variant.as_str() {
            "WorkspacesChanged" => {
                #[derive(Deserialize)]
                struct Payload {
                    workspaces: Vec<NiriWorkspace>,
                }
                if let Ok(p) = serde_json::from_value::<Payload>(payload) {
                    self.workspaces = p.workspaces.into_iter().map(|w| (w.id, w)).collect();
                    return true;
                }
            }
            "WorkspaceActivated" => {
                #[derive(Deserialize)]
                struct Payload {
                    id: u64,
                    #[serde(default)]
                    focused: bool,
                }
                if let Ok(p) = serde_json::from_value::<Payload>(payload) {
                    let target_output = self
                        .workspaces
                        .get(&p.id)
                        .and_then(|w| w.output.clone());
                    for ws in self.workspaces.values_mut() {
                        if ws.id == p.id {
                            ws.is_active = true;
                            if p.focused {
                                ws.is_focused = true;
                            }
                        } else {
                            if target_output.is_some() && ws.output == target_output {
                                ws.is_active = false;
                            }
                            if p.focused {
                                ws.is_focused = false;
                            }
                        }
                    }
                    return true;
                }
            }
            "WorkspaceActiveWindowChanged" => {
                #[derive(Deserialize)]
                struct Payload {
                    workspace_id: u64,
                    active_window_id: Option<u64>,
                }
                if let Ok(p) = serde_json::from_value::<Payload>(payload)
                    && let Some(ws) = self.workspaces.get_mut(&p.workspace_id)
                {
                    ws.active_window_id = p.active_window_id;
                    return true;
                }
            }
            "WindowsChanged" => {
                #[derive(Deserialize)]
                struct Payload {
                    windows: Vec<NiriWindow>,
                }
                if let Ok(p) = serde_json::from_value::<Payload>(payload) {
                    self.windows = p.windows.into_iter().map(|w| (w.id, w)).collect();
                    return true;
                }
            }
            "WindowOpenedOrChanged" => {
                #[derive(Deserialize)]
                struct Payload {
                    window: NiriWindow,
                }
                if let Ok(p) = serde_json::from_value::<Payload>(payload) {
                    if p.window.is_focused {
                        for existing in self.windows.values_mut() {
                            existing.is_focused = false;
                        }
                    }
                    self.windows.insert(p.window.id, p.window);
                    return true;
                }
            }
            "WindowClosed" => {
                #[derive(Deserialize)]
                struct Payload {
                    id: u64,
                }
                if let Ok(p) = serde_json::from_value::<Payload>(payload) {
                    return self.windows.remove(&p.id).is_some();
                }
            }
            "WindowFocusChanged" => {
                #[derive(Deserialize)]
                struct Payload {
                    id: Option<u64>,
                }
                if let Ok(p) = serde_json::from_value::<Payload>(payload) {
                    for win in self.windows.values_mut() {
                        win.is_focused = p.id == Some(win.id);
                    }
                    return true;
                }
            }
            "WindowFocusTimestampChanged" => {
                #[derive(Deserialize)]
                struct Payload {
                    id: u64,
                    focus_timestamp: Option<NiriTimestamp>,
                }
                if let Ok(p) = serde_json::from_value::<Payload>(payload)
                    && let Some(win) = self.windows.get_mut(&p.id)
                {
                    win.focus_timestamp = p.focus_timestamp;
                    return true;
                }
            }
            "WindowLayoutsChanged" => {
                #[derive(Deserialize)]
                struct Payload {
                    changes: Vec<(u64, NiriWindowLayout)>,
                }
                if let Ok(p) = serde_json::from_value::<Payload>(payload) {
                    let mut changed = false;
                    for (id, layout) in p.changes {
                        if let Some(win) = self.windows.get_mut(&id) {
                            win.layout = layout;
                            changed = true;
                        }
                    }
                    return changed;
                }
            }
            "OverviewOpenedOrClosed" => {
                #[derive(Deserialize)]
                struct Payload {
                    is_open: bool,
                }
                if let Ok(p) = serde_json::from_value::<Payload>(payload) {
                    self.overview_open = p.is_open;
                    return true;
                }
            }
            _ => {}
        }

        false
    }

    pub(crate) fn build_snapshot(&self) -> DesktopSnapshot {
        let primary_output = self
            .workspaces
            .values()
            .find(|ws| ws.is_focused)
            .and_then(|ws| ws.output.clone())
            .or_else(|| {
                self.workspaces
                    .values()
                    .find(|ws| ws.is_active)
                    .and_then(|ws| ws.output.clone())
            })
            .or_else(|| {
                self.outputs
                    .values()
                    .find(|o| o.logical.is_some() && !o.name.trim().is_empty())
                    .map(|o| o.name.clone())
            });

        #[derive(PartialEq, Eq, PartialOrd, Ord)]
        struct StackKey {
            not_fullscreen: bool,
            not_floating: bool,
            not_focused: bool,
            rev_timestamp: std::cmp::Reverse<NiriTimestamp>,
            id: u64,
        }

        let mut visible: Vec<(DesktopWindowInfo, StackKey)> = Vec::new();
        let mut fullscreen_rects = Vec::new();

        for win in self.windows.values() {
            if win.is_own_pet() {
                continue;
            }
            let Some(ws_id) = win.workspace_id else {
                continue;
            };
            let Some(ws) = self.workspaces.get(&ws_id) else {
                continue;
            };
            if !ws.is_active {
                continue;
            }

            let out_bounds = ws
                .output
                .as_deref()
                .and_then(|name| self.outputs.get(name))
                .and_then(|o| o.logical.as_ref())
                .filter(|l| l.width > 0 && l.height > 0)
                .map(|l| ScreenBounds::new(l.x, l.y, l.width as i32, l.height as i32));

            let is_ws_active_window = ws.active_window_id == Some(win.id) || win.is_focused;
            let fullscreen = is_niri_window_fullscreen(win, out_bounds, is_ws_active_window);

            if fullscreen {
                if let Some(ob) = out_bounds {
                    fullscreen_rects.push(ob);
                    visible.push((
                        DesktopWindowInfo {
                            id: win.id.to_string(),
                            bounds: ob,
                            active: win.is_focused,
                            fullscreen: true,
                        },
                        StackKey {
                            not_fullscreen: false,
                            not_floating: !win.is_floating,
                            not_focused: !win.is_focused,
                            rev_timestamp: std::cmp::Reverse(
                                win.focus_timestamp.unwrap_or_default(),
                            ),
                            id: win.id,
                        },
                    ));
                }
                continue;
            }

            // Use exact screen coordinates when Niri provides `tile_pos_in_workspace_view`
            // (floating windows and any visible tiles exposing viewport-relative coordinates).
            let Some((tx, ty)) = win.layout.tile_pos_in_workspace_view else {
                continue;
            };
            let Some(ob) = out_bounds else {
                continue;
            };

            let (w, h) = if win.layout.window_size.0 > 0 && win.layout.window_size.1 > 0 {
                (win.layout.window_size.0, win.layout.window_size.1)
            } else {
                (
                    win.layout.tile_size.0.round() as i32,
                    win.layout.tile_size.1.round() as i32,
                )
            };
            if w <= 0 || h <= 0 {
                continue;
            }

            let gx = ob.x + (tx + win.layout.window_offset_in_tile.0).round() as i32;
            let gy = ob.y + (ty + win.layout.window_offset_in_tile.1).round() as i32;
            let bounds = ScreenBounds::new(gx, gy, w, h);

            if !bounds.intersects(ob) {
                continue;
            }

            visible.push((
                DesktopWindowInfo {
                    id: win.id.to_string(),
                    bounds,
                    active: win.is_focused,
                    fullscreen: false,
                },
                StackKey {
                    not_fullscreen: true,
                    not_floating: !win.is_floating,
                    not_focused: !win.is_focused,
                    rev_timestamp: std::cmp::Reverse(win.focus_timestamp.unwrap_or_default()),
                    id: win.id,
                },
            ));
        }

        visible.sort_by(|a, b| a.1.cmp(&b.1));

        DesktopSnapshot {
            windows: visible.into_iter().map(|(w, _)| w).collect(),
            fullscreen_rects,
            fullscreen_active_any: false,
            overview_active: self.overview_open,
            primary_output,
        }
    }
}

fn is_niri_window_fullscreen(
    win: &NiriWindow,
    output_bounds: Option<ScreenBounds>,
    is_ws_active_window: bool,
) -> bool {
    if let Some(explicit) = win.is_fullscreen {
        return explicit && is_ws_active_window;
    }
    if win.is_floating || !is_ws_active_window {
        return false;
    }
    let Some(ob) = output_bounds else {
        return false;
    };
    let tile_w = win.layout.tile_size.0.round() as i32;
    let tile_h = win.layout.tile_size.1.round() as i32;
    let win_w = win.layout.window_size.0;
    let win_h = win.layout.window_size.1;
    let matches_tile = (tile_w - ob.width).abs() <= FULLSCREEN_SIZE_TOLERANCE_PX
        && (tile_h - ob.height).abs() <= FULLSCREEN_SIZE_TOLERANCE_PX;
    let matches_win = (win_w - ob.width).abs() <= FULLSCREEN_SIZE_TOLERANCE_PX
        && (win_h - ob.height).abs() <= FULLSCREEN_SIZE_TOLERANCE_PX;
    let zero_offset = win.layout.window_offset_in_tile.0.abs() <= 1.5
        && win.layout.window_offset_in_tile.1.abs() <= 1.5;

    (matches_tile || matches_win) && zero_offset
}

/// Companion bridge for the Niri scrollable-tiling Wayland compositor using `$NIRI_SOCKET`
/// JSON IPC (`Outputs`, `Workspaces`, `Windows`, and live `EventStream`).
pub struct NiriBridge {
    state: Arc<Mutex<Arc<DesktopSnapshot>>>,
    stop: Arc<AtomicBool>,
    worker: Option<JoinHandle<()>>,
}

impl NiriBridge {
    pub fn try_connect() -> Option<Self> {
        let socket_path = discover_niri_socket()?;
        Self::connect_with_socket(socket_path)
    }

    pub(crate) fn connect_with_socket(socket_path: PathBuf) -> Option<Self> {
        let mut initial_model = NiriModel::default();
        match query_outputs(&socket_path) {
            Ok(outputs) => initial_model.outputs = outputs,
            Err(err) => {
                tracing::warn!(
                    socket = %socket_path.display(),
                    "Failed to query Niri IPC socket: {err}"
                );
                return None;
            }
        }
        if let Ok(workspaces) = query_workspaces(&socket_path) {
            initial_model.workspaces = workspaces.into_iter().map(|w| (w.id, w)).collect();
        }
        if let Ok(windows) = query_windows(&socket_path) {
            initial_model.windows = windows.into_iter().map(|w| (w.id, w)).collect();
        }

        let initial_snap = initial_model.build_snapshot();
        let state = Arc::new(Mutex::new(Arc::new(initial_snap)));
        let stop = Arc::new(AtomicBool::new(false));
        let worker = spawn_event_worker(
            socket_path.clone(),
            initial_model,
            Arc::clone(&state),
            Arc::clone(&stop),
        );

        tracing::info!(
            socket = %socket_path.display(),
            "Connected to Niri native JSON IPC bridge (perching, fullscreen & overview active)"
        );

        Some(Self {
            state,
            stop,
            worker: Some(worker),
        })
    }
}

impl WaylandDesktopBridge for NiriBridge {
    fn name(&self) -> &'static str {
        "niri"
    }

    fn capabilities(&self) -> BridgeCapabilities {
        BridgeCapabilities {
            window_geometry: true,
            fullscreen_detection: true,
            global_cursor: false,
            overview_detection: true,
        }
    }

    fn desktop_snapshot(&mut self) -> Arc<DesktopSnapshot> {
        self.state
            .lock()
            .map(|g| Arc::clone(&g))
            .unwrap_or_else(|_| Arc::new(DesktopSnapshot::default()))
    }
}

impl Drop for NiriBridge {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        if let Some(handle) = self.worker.take() {
            let _ = handle.join();
        }
    }
}

fn spawn_event_worker(
    socket_path: PathBuf,
    mut model: NiriModel,
    state: Arc<Mutex<Arc<DesktopSnapshot>>>,
    stop: Arc<AtomicBool>,
) -> JoinHandle<()> {
    thread::Builder::new()
        .name("whiskers-niri-ipc".into())
        .spawn(move || {
            let publish = |m: &NiriModel| {
                let snap = Arc::new(m.build_snapshot());
                if let Ok(mut guard) = state.lock() {
                    *guard = snap;
                }
            };

            while !stop.load(Ordering::Relaxed) {
                let Ok(mut stream) = UnixStream::connect(&socket_path) else {
                    sleep_interruptible(&stop, EVENT_RECONNECT_BACKOFF);
                    continue;
                };
                let _ = stream.set_read_timeout(Some(CMD_IO_TIMEOUT));
                let _ = stream.set_write_timeout(Some(CMD_IO_TIMEOUT));

                if stream.write_all(b"\"EventStream\"\n").is_err() {
                    sleep_interruptible(&stop, EVENT_RECONNECT_BACKOFF);
                    continue;
                }

                let mut reader = BufReader::new(stream);
                let mut reply_line = String::new();
                if reader.read_line(&mut reply_line).unwrap_or(0) == 0
                    || !is_ok_handled_reply(&reply_line)
                {
                    sleep_interruptible(&stop, EVENT_RECONNECT_BACKOFF);
                    continue;
                }

                let _ = reader
                    .get_ref()
                    .set_read_timeout(Some(EVENT_READ_TIMEOUT));

                if let Ok(outputs) = query_outputs(&socket_path) {
                    model.outputs = outputs;
                }

                let mut line = String::new();
                while !stop.load(Ordering::Relaxed) {
                    line.clear();
                    match reader.read_line(&mut line) {
                        Ok(0) => break,
                        Ok(_) => {
                            if model.apply_event_line(&line) {
                                if model.has_unknown_workspace_output()
                                    && let Ok(outputs) = query_outputs(&socket_path)
                                {
                                    model.outputs = outputs;
                                }
                                publish(&model);
                            }
                        }
                        Err(err)
                            if matches!(err.kind(), ErrorKind::WouldBlock | ErrorKind::TimedOut) =>
                        {
                            continue;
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
        .expect("failed to spawn Niri IPC worker thread")
}

fn sleep_interruptible(stop: &AtomicBool, total: Duration) {
    let deadline = Instant::now() + total;
    while !stop.load(Ordering::Relaxed) && Instant::now() < deadline {
        thread::sleep(Duration::from_millis(25));
    }
}

pub(crate) fn discover_niri_socket() -> Option<PathBuf> {
    let raw = std::env::var("NIRI_SOCKET").ok()?;
    resolve_niri_socket(&raw)
}

pub(crate) fn resolve_niri_socket(raw: &str) -> Option<PathBuf> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return None;
    }
    let path = PathBuf::from(trimmed);
    path.exists().then_some(path)
}

fn send_niri_request(socket_path: &Path, request_json: &str) -> Result<Value, String> {
    let mut stream = UnixStream::connect(socket_path).map_err(|e| e.to_string())?;
    stream
        .set_read_timeout(Some(CMD_IO_TIMEOUT))
        .map_err(|e| e.to_string())?;
    stream
        .set_write_timeout(Some(CMD_IO_TIMEOUT))
        .map_err(|e| e.to_string())?;

    stream
        .write_all(request_json.as_bytes())
        .map_err(|e| e.to_string())?;
    stream.write_all(b"\n").map_err(|e| e.to_string())?;

    let mut reader = BufReader::new(stream);
    let mut line = String::new();
    let n = reader.read_line(&mut line).map_err(|e| e.to_string())?;
    if n == 0 {
        return Err("empty Niri IPC reply".into());
    }

    let reply: Value =
        serde_json::from_str(&line).map_err(|e| format!("invalid Niri IPC JSON reply: {e}"))?;
    if let Some(ok) = reply.get("Ok") {
        Ok(ok.clone())
    } else if let Some(err) = reply.get("Err") {
        Err(format!("Niri IPC error: {err}"))
    } else {
        Err("unexpected Niri IPC reply envelope".into())
    }
}

fn is_ok_handled_reply(line: &str) -> bool {
    let Ok(val) = serde_json::from_str::<Value>(line) else {
        return false;
    };
    val.get("Ok").is_some()
}

fn query_outputs(socket_path: &Path) -> Result<HashMap<String, NiriOutput>, String> {
    let ok = send_niri_request(socket_path, "\"Outputs\"")?;
    let Some(outputs_val) = ok.get("Outputs") else {
        return Err("missing Outputs field in Niri reply".into());
    };
    serde_json::from_value::<HashMap<String, NiriOutput>>(outputs_val.clone())
        .map_err(|e| format!("invalid Outputs payload: {e}"))
}

fn query_workspaces(socket_path: &Path) -> Result<Vec<NiriWorkspace>, String> {
    let ok = send_niri_request(socket_path, "\"Workspaces\"")?;
    let Some(ws_val) = ok.get("Workspaces") else {
        return Err("missing Workspaces field in Niri reply".into());
    };
    serde_json::from_value::<Vec<NiriWorkspace>>(ws_val.clone())
        .map_err(|e| format!("invalid Workspaces payload: {e}"))
}

fn query_windows(socket_path: &Path) -> Result<Vec<NiriWindow>, String> {
    let ok = send_niri_request(socket_path, "\"Windows\"")?;
    let Some(win_val) = ok.get("Windows") else {
        return Err("missing Windows field in Niri reply".into());
    };
    serde_json::from_value::<Vec<NiriWindow>>(win_val.clone())
        .map_err(|e| format!("invalid Windows payload: {e}"))
}

#[cfg(test)]
mod tests;
