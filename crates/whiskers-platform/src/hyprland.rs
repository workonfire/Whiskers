use std::collections::{HashMap, HashSet};
use std::io::{BufRead, BufReader, ErrorKind, Read, Write};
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

const CMD_IO_TIMEOUT: Duration = Duration::from_millis(200);
const CURSOR_IO_TIMEOUT: Duration = Duration::from_millis(60);
const CURSOR_MIN_POLL_INTERVAL: Duration = Duration::from_millis(12);
const EVENT_READ_TIMEOUT: Duration = Duration::from_millis(50);
const GEOMETRY_REFRESH_INTERVAL: Duration = Duration::from_millis(50);
const EVENT_RECONNECT_BACKOFF: Duration = Duration::from_millis(500);

#[derive(Debug, Clone)]
pub(crate) struct HyprlandSockets {
    pub(crate) cmd: PathBuf,
    pub(crate) events: PathBuf,
}

#[derive(Debug, Default, Deserialize)]
struct HyprWorkspaceRef {
    #[serde(default)]
    id: i32,
}

#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
struct HyprMonitor {
    #[serde(default)]
    id: i32,
    #[serde(default)]
    name: String,
    #[serde(default)]
    active_workspace: HyprWorkspaceRef,
    #[serde(default)]
    special_workspace: HyprWorkspaceRef,
    #[serde(default)]
    focused: bool,
    #[serde(default)]
    disabled: bool,
}

/// Hyprland changed `fullscreen` from a boolean (`< 0.42`) to an integer bitmask (`>= 0.42`):
/// `0` = none, `1` = maximize (bars visible), `2` = true fullscreen, `3` = both.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
enum HyprFullscreenField {
    #[default]
    None,
    LegacyBool(bool),
    Mode(i64),
}

impl<'de> Deserialize<'de> for HyprFullscreenField {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: serde::Deserializer<'de>,
    {
        struct Visitor;

        impl<'de> serde::de::Visitor<'de> for Visitor {
            type Value = HyprFullscreenField;

            fn expecting(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                formatter.write_str("a boolean or integer Hyprland fullscreen value")
            }

            fn visit_bool<E>(self, v: bool) -> Result<Self::Value, E> {
                Ok(HyprFullscreenField::LegacyBool(v))
            }

            fn visit_i64<E>(self, v: i64) -> Result<Self::Value, E> {
                Ok(HyprFullscreenField::Mode(v))
            }

            fn visit_u64<E>(self, v: u64) -> Result<Self::Value, E> {
                Ok(HyprFullscreenField::Mode(v as i64))
            }

            fn visit_unit<E>(self) -> Result<Self::Value, E> {
                Ok(HyprFullscreenField::None)
            }
        }

        deserializer.deserialize_any(Visitor)
    }
}

#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
struct HyprClient {
    #[serde(default)]
    address: String,
    #[serde(default)]
    mapped: bool,
    #[serde(default)]
    hidden: bool,
    #[serde(default)]
    at: [i32; 2],
    #[serde(default)]
    size: [i32; 2],
    #[serde(default)]
    workspace: HyprWorkspaceRef,
    #[serde(default)]
    floating: bool,
    #[serde(default)]
    monitor: i32,
    #[serde(default)]
    class: String,
    #[serde(default)]
    title: String,
    #[serde(default)]
    initial_class: String,
    #[serde(default)]
    initial_title: String,
    #[serde(default)]
    pinned: bool,
    #[serde(default)]
    fullscreen: HyprFullscreenField,
    /// Legacy Hyprland (`< 0.42`) fullscreen mode: `0` = true fullscreen, `1` = maximize.
    #[serde(default)]
    fullscreen_mode: Option<i64>,
    #[serde(default, rename = "focusHistoryID")]
    focus_history_id: Option<i32>,
}

impl HyprClient {
    fn is_own_pet(&self) -> bool {
        self.class == PET_APP_ID
            || self.initial_class == PET_APP_ID
            || self.title == PET_WINDOW_TITLE
            || self.initial_title == PET_WINDOW_TITLE
    }

    fn is_true_fullscreen(&self) -> bool {
        match self.fullscreen {
            HyprFullscreenField::None => false,
            HyprFullscreenField::LegacyBool(false) => false,
            HyprFullscreenField::LegacyBool(true) => self.fullscreen_mode != Some(1),
            HyprFullscreenField::Mode(mode) => (mode & 2) != 0,
        }
    }
}

#[derive(Debug, Deserialize)]
struct HyprCursorPos {
    x: f32,
    y: f32,
}

/// Companion bridge for Hyprland using its native Unix domain IPC sockets
/// (`.socket.sock` for JSON queries and `.socket2.sock` for event-driven updates).
pub struct HyprlandBridge {
    cmd_socket: PathBuf,
    state: Arc<Mutex<Arc<DesktopSnapshot>>>,
    last_refresh: Arc<Mutex<Instant>>,
    refresh_requested: Arc<AtomicBool>,
    stop: Arc<AtomicBool>,
    worker: Option<JoinHandle<()>>,
    cached_cursor: Option<(f32, f32)>,
    last_cursor_query: Instant,
}

impl HyprlandBridge {
    pub fn try_connect() -> Option<Self> {
        let sockets = discover_hyprland_sockets()?;
        Self::connect_with_sockets(sockets)
    }

    pub(crate) fn connect_with_sockets(sockets: HyprlandSockets) -> Option<Self> {
        let initial = match fetch_snapshot(&sockets.cmd) {
            Ok(snap) => snap,
            Err(err) => {
                tracing::warn!(
                    socket = %sockets.cmd.display(),
                    "Failed to query Hyprland IPC socket: {err}"
                );
                return None;
            }
        };

        let state = Arc::new(Mutex::new(Arc::new(initial)));
        let last_refresh = Arc::new(Mutex::new(Instant::now()));
        let refresh_requested = Arc::new(AtomicBool::new(false));
        let stop = Arc::new(AtomicBool::new(false));

        let worker = spawn_event_worker(
            sockets.clone(),
            Arc::clone(&state),
            Arc::clone(&last_refresh),
            Arc::clone(&refresh_requested),
            Arc::clone(&stop),
        );

        tracing::info!(
            socket = %sockets.cmd.display(),
            "Connected to Hyprland native IPC bridge (window perching, fullscreen & cursor active)"
        );

        Some(Self {
            cmd_socket: sockets.cmd,
            state,
            last_refresh,
            refresh_requested,
            stop,
            worker: Some(worker),
            cached_cursor: None,
            last_cursor_query: Instant::now() - CURSOR_MIN_POLL_INTERVAL,
        })
    }
}

impl WaylandDesktopBridge for HyprlandBridge {
    fn name(&self) -> &'static str {
        "hyprland"
    }

    fn capabilities(&self) -> BridgeCapabilities {
        BridgeCapabilities {
            window_geometry: true,
            fullscreen_detection: true,
            global_cursor: true,
            overview_detection: false,
        }
    }

    fn desktop_snapshot(&mut self) -> Arc<DesktopSnapshot> {
        // Hyprland's `.socket2.sock` pushes lifecycle/focus/workspace/fullscreen events,
        // but does not stream continuous geometry changes while dragging/resizing floating windows.
        // Request a throttled background refresh when the caller actively polls window geometry.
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

    fn cursor_position(&mut self) -> Option<(f32, f32)> {
        if self.last_cursor_query.elapsed() < CURSOR_MIN_POLL_INTERVAL {
            return self.cached_cursor;
        }
        self.last_cursor_query = Instant::now();
        if let Ok(pos) = query_cursor_pos(&self.cmd_socket) {
            self.cached_cursor = Some(pos);
        }
        self.cached_cursor
    }
}

impl Drop for HyprlandBridge {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        if let Some(handle) = self.worker.take() {
            let _ = handle.join();
        }
    }
}

fn spawn_event_worker(
    sockets: HyprlandSockets,
    state: Arc<Mutex<Arc<DesktopSnapshot>>>,
    last_refresh: Arc<Mutex<Instant>>,
    refresh_requested: Arc<AtomicBool>,
    stop: Arc<AtomicBool>,
) -> JoinHandle<()> {
    thread::Builder::new()
        .name("whiskers-hyprland-ipc".into())
        .spawn(move || {
            let refresh_now = |cmd_sock: &Path| {
                if let Ok(snap) = fetch_snapshot(cmd_sock) {
                    if let Ok(mut guard) = state.lock() {
                        *guard = Arc::new(snap);
                    }
                    if let Ok(mut ts) = last_refresh.lock() {
                        *ts = Instant::now();
                    }
                }
            };

            while !stop.load(Ordering::Relaxed) {
                let Ok(stream) = UnixStream::connect(&sockets.events) else {
                    // Even if `.socket2.sock` is unavailable, still honor explicit refresh requests.
                    if refresh_requested.swap(false, Ordering::Relaxed) {
                        refresh_now(&sockets.cmd);
                    }
                    sleep_interruptible(&stop, EVENT_RECONNECT_BACKOFF);
                    continue;
                };
                let _ = stream.set_read_timeout(Some(EVENT_READ_TIMEOUT));
                let mut reader = BufReader::new(stream);
                let mut line = String::new();

                while !stop.load(Ordering::Relaxed) {
                    line.clear();
                    match reader.read_line(&mut line) {
                        Ok(0) => break, // EOF — reconnect after brief backoff
                        Ok(_) => {
                            if is_relevant_hyprland_event(&line) {
                                refresh_requested.store(false, Ordering::Relaxed);
                                refresh_now(&sockets.cmd);
                            }
                        }
                        Err(err)
                            if matches!(err.kind(), ErrorKind::WouldBlock | ErrorKind::TimedOut) =>
                        {
                            if refresh_requested.swap(false, Ordering::Relaxed) {
                                refresh_now(&sockets.cmd);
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
        .expect("failed to spawn Hyprland IPC worker thread")
}

fn sleep_interruptible(stop: &AtomicBool, total: Duration) {
    let deadline = Instant::now() + total;
    while !stop.load(Ordering::Relaxed) && Instant::now() < deadline {
        thread::sleep(Duration::from_millis(25));
    }
}

pub(crate) fn discover_hyprland_sockets() -> Option<HyprlandSockets> {
    let sig = std::env::var("HYPRLAND_INSTANCE_SIGNATURE").ok()?;
    let xdg_runtime = std::env::var_os("XDG_RUNTIME_DIR").map(PathBuf::from);
    resolve_hyprland_sockets(&sig, xdg_runtime.as_deref())
}

pub(crate) fn resolve_hyprland_sockets(
    signature: &str,
    xdg_runtime_dir: Option<&Path>,
) -> Option<HyprlandSockets> {
    let sig = signature.trim();
    if sig.is_empty() {
        return None;
    }

    let mut candidates = Vec::with_capacity(2);
    if let Some(runtime_dir) = xdg_runtime_dir {
        candidates.push(runtime_dir.join("hypr").join(sig));
    }
    candidates.push(PathBuf::from("/tmp/hypr").join(sig));

    for base in candidates {
        let cmd = base.join(".socket.sock");
        if cmd.exists() {
            return Some(HyprlandSockets {
                cmd,
                events: base.join(".socket2.sock"),
            });
        }
    }
    None
}

pub(crate) fn is_relevant_hyprland_event(line: &str) -> bool {
    let Some((event, _)) = line.trim_end().split_once(">>") else {
        return false;
    };
    matches!(
        event,
        "workspace"
            | "workspacev2"
            | "focusedmon"
            | "focusedmonv2"
            | "activewindow"
            | "activewindowv2"
            | "fullscreen"
            | "monitorremoved"
            | "monitorremovedv2"
            | "monitoradded"
            | "monitoraddedv2"
            | "openwindow"
            | "closewindow"
            | "movewindow"
            | "movewindowv2"
            | "activespecial"
            | "activespecialv2"
            | "changefloatingmode"
            | "pin"
            | "minimized"
            | "moveintogroup"
            | "moveoutofgroup"
            | "changegroupactive"
            | "configreloaded"
    )
}

fn query_hyprland_json(cmd_socket: &Path, command: &str, timeout: Duration) -> std::io::Result<String> {
    let mut stream = UnixStream::connect(cmd_socket)?;
    stream.set_read_timeout(Some(timeout))?;
    stream.set_write_timeout(Some(timeout))?;
    stream.write_all(command.as_bytes())?;
    let _ = stream.shutdown(std::net::Shutdown::Write);
    let mut buf = String::new();
    stream.read_to_string(&mut buf)?;
    Ok(buf)
}

fn fetch_snapshot(cmd_socket: &Path) -> Result<DesktopSnapshot, String> {
    let monitors_raw = query_hyprland_json(cmd_socket, "j/monitors", CMD_IO_TIMEOUT)
        .map_err(|e| format!("j/monitors failed: {e}"))?;
    let clients_raw = query_hyprland_json(cmd_socket, "j/clients", CMD_IO_TIMEOUT)
        .map_err(|e| format!("j/clients failed: {e}"))?;
    parse_hyprland_snapshot(&monitors_raw, &clients_raw)
}

fn query_cursor_pos(cmd_socket: &Path) -> Result<(f32, f32), String> {
    let raw = query_hyprland_json(cmd_socket, "j/cursorpos", CURSOR_IO_TIMEOUT)
        .map_err(|e| format!("j/cursorpos failed: {e}"))?;
    parse_hyprland_cursor_pos(&raw)
}

pub(crate) fn parse_hyprland_cursor_pos(raw: &str) -> Result<(f32, f32), String> {
    let parsed: HyprCursorPos =
        serde_json::from_str(raw).map_err(|e| format!("invalid j/cursorpos json: {e}"))?;
    if !parsed.x.is_finite() || !parsed.y.is_finite() {
        return Err("non-finite cursor coordinates".into());
    }
    Ok((parsed.x, parsed.y))
}

pub(crate) fn parse_hyprland_snapshot(
    monitors_json: &str,
    clients_json: &str,
) -> Result<DesktopSnapshot, String> {
    let monitors: Vec<HyprMonitor> = serde_json::from_str(monitors_json)
        .map_err(|e| format!("invalid j/monitors json: {e}"))?;
    let clients: Vec<HyprClient> = serde_json::from_str(clients_json)
        .map_err(|e| format!("invalid j/clients json: {e}"))?;

    let mut active_workspaces = HashSet::new();
    let mut special_workspaces = HashSet::new();
    let mut enabled_monitors = HashMap::new();
    let mut focused_monitor_id: Option<i32> = None;
    let mut primary_output: Option<String> = None;

    for mon in &monitors {
        if mon.disabled {
            continue;
        }
        enabled_monitors.insert(mon.id, mon);
        if mon.active_workspace.id != 0 {
            active_workspaces.insert(mon.active_workspace.id);
        }
        if mon.special_workspace.id != 0 {
            special_workspaces.insert(mon.special_workspace.id);
        }
        if mon.focused {
            focused_monitor_id = Some(mon.id);
            if !mon.name.trim().is_empty() {
                primary_output = Some(mon.name.clone());
            }
        }
    }

    if primary_output.is_none() {
        primary_output = monitors
            .iter()
            .find(|m| !m.disabled && !m.name.trim().is_empty())
            .map(|m| m.name.clone());
    }

    #[derive(PartialEq, Eq, PartialOrd, Ord)]
    struct WindowStackKey {
        not_fullscreen: bool,
        not_special: bool,
        not_pinned: bool,
        not_floating: bool,
        focus_rank: i32,
    }

    let mut visible: Vec<(DesktopWindowInfo, WindowStackKey)> = Vec::new();
    let mut fullscreen_rects = Vec::new();

    for client in clients {
        if !client.mapped || client.hidden || client.is_own_pet() {
            continue;
        }
        if client.address.trim().is_empty() || client.size[0] <= 0 || client.size[1] <= 0 {
            continue;
        }

        let on_enabled_monitor =
            enabled_monitors.is_empty() || enabled_monitors.contains_key(&client.monitor);
        if !on_enabled_monitor {
            continue;
        }

        let on_special = special_workspaces.contains(&client.workspace.id);
        let on_active = active_workspaces.contains(&client.workspace.id);
        if !active_workspaces.is_empty() && !on_active && !on_special && !client.pinned {
            continue;
        }

        let bounds = ScreenBounds::new(client.at[0], client.at[1], client.size[0], client.size[1]);
        let fullscreen = client.is_true_fullscreen();
        if fullscreen {
            fullscreen_rects.push(bounds);
        }

        let focus_rank = match client.focus_history_id {
            Some(id) if id >= 0 => id,
            _ => i32::MAX,
        };
        let active = client.focus_history_id == Some(0)
            && focused_monitor_id.is_none_or(|fm| client.monitor == fm);

        // Sort key: front-to-back (topmost first).
        // True fullscreen windows sit on top, then special workspaces, pinned, floating, and tiled;
        // within the same layer, lower focusHistoryID (0 = active) is on top.
        let sort_key = WindowStackKey {
            not_fullscreen: !fullscreen,
            not_special: !on_special,
            not_pinned: !client.pinned,
            not_floating: !client.floating,
            focus_rank,
        };

        visible.push((
            DesktopWindowInfo {
                id: client.address,
                bounds,
                active,
                fullscreen,
            },
            sort_key,
        ));
    }

    visible.sort_by(|a, b| a.1.cmp(&b.1));

    Ok(DesktopSnapshot {
        windows: visible.into_iter().map(|(win, _)| win).collect(),
        fullscreen_rects,
        fullscreen_active_any: false,
        overview_active: false,
        primary_output,
    })
}

#[cfg(test)]
mod tests;
