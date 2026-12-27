use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use whiskers_core::ScreenBounds;
use zbus::blocking::Connection;

use crate::{PET_APP_ID, PET_WINDOW_TITLE, WindowPerchAnchor, is_perch_occluded_by};

const KWIN_BUS_NAME: &str = "org.kde.KWin";
const KWIN_SCRIPTING_PATH: &str = "/Scripting";
const KWIN_SCRIPTING_IFACE: &str = "org.kde.kwin.Scripting";
const KWIN_SCRIPT_IFACE: &str = "org.kde.kwin.Script";
const KWIN_PLUGIN_NAME: &str = "whiskers_window_bridge";

const BRIDGE_OBJECT_PATH: &str = "/eu/wzium/Whiskers/KWinBridge";
const BRIDGE_IFACE_NAME: &str = "eu.wzium.Whiskers.KWinBridge";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KWinWindowInfo {
    pub id: String,
    pub bounds: ScreenBounds,
    pub active: bool,
    pub fullscreen: bool,
}

#[derive(Debug, Clone, Default)]
struct CachedKWinDesktopState {
    /// Normal visible windows on the current desktop & activity, ordered front-to-back (topmost first).
    windows: Vec<KWinWindowInfo>,
    /// Bounds of fullscreen windows currently active on the current desktop & activity.
    fullscreen_rects: Vec<ScreenBounds>,
}

struct KWinBridgeInterface {
    state: Arc<Mutex<CachedKWinDesktopState>>,
    cursor_pos: Arc<Mutex<Option<(f32, f32)>>>,
}

#[zbus::interface(name = "eu.wzium.Whiskers.KWinBridge")]
impl KWinBridgeInterface {
    #[zbus(name = "UpdateState")]
    fn update_state(&self, payload: &str) {
        let parsed = parse_kwin_state_payload(payload);
        if let Ok(mut guard) = self.state.lock() {
            *guard = parsed;
        }
    }

    #[zbus(name = "UpdateCursor")]
    fn update_cursor(&self, x: i32, y: i32) {
        if let Ok(mut guard) = self.cursor_pos.lock() {
            *guard = Some((x as f32, y as f32));
        }
    }
}

/// Companion bridge for KDE Plasma Wayland (KWin 5 & 6) using KWin's built-in D-Bus Scripting API.
///
/// Loads a lightweight temporary KWin script that pushes live window stacking order, geometry,
/// focus, fullscreen state, and global cursor position back to `whiskers-pet` over session D-Bus
/// (`callDBus`), then cleanly unloads the script on drop.
pub struct KWinHelperClient {
    _server_conn: Connection,
    client_conn: Connection,
    script_id: i32,
    script_path: PathBuf,
    state: Arc<Mutex<CachedKWinDesktopState>>,
    cursor_pos: Arc<Mutex<Option<(f32, f32)>>>,
    candidate_perch_window: Option<(String, ScreenBounds)>,
    latched_window_id: Option<String>,
    latched_anchor: Option<WindowPerchAnchor>,
}

impl KWinHelperClient {
    pub fn try_connect() -> Option<Self> {
        let client_conn = Connection::session().ok()?;

        // Check quickly whether org.kde.KWin is running on the session bus so non-KDE compositors
        // skip setup without creating temporary files or logging errors.
        let has_kwin = client_conn
            .call_method(
                Some("org.freedesktop.DBus"),
                "/org/freedesktop/DBus",
                Some("org.freedesktop.DBus"),
                "NameHasOwner",
                &(KWIN_BUS_NAME,),
            )
            .ok()
            .and_then(|m| m.body().deserialize::<bool>().ok())
            .unwrap_or(false);
        if !has_kwin {
            return None;
        }

        let state = Arc::new(Mutex::new(CachedKWinDesktopState::default()));
        let cursor_pos = Arc::new(Mutex::new(None));
        let pid = std::process::id();
        let bus_name = format!("eu.wzium.Whiskers.KWinBridge.p{pid}");

        let server_conn = match zbus::blocking::connection::Builder::session()
            .and_then(|b| b.name(bus_name.as_str()))
            .and_then(|b| {
                b.serve_at(
                    BRIDGE_OBJECT_PATH,
                    KWinBridgeInterface {
                        state: Arc::clone(&state),
                        cursor_pos: Arc::clone(&cursor_pos),
                    },
                )
            })
            .and_then(|b| b.build())
        {
            Ok(c) => c,
            Err(err) => {
                tracing::warn!("Failed to start KWin D-Bus bridge service: {err}");
                return None;
            }
        };

        let script_path = kwin_script_temp_path(pid);
        let script_src = build_kwin_bridge_script(&bus_name, BRIDGE_OBJECT_PATH, BRIDGE_IFACE_NAME);
        if let Err(err) = std::fs::write(&script_path, script_src) {
            tracing::warn!(
                path = %script_path.display(),
                "Failed to write temporary KWin bridge script: {err}"
            );
            return None;
        }

        // Unload any stale script left over from a previous crashed session.
        let _ = client_conn.call_method(
            Some(KWIN_BUS_NAME),
            KWIN_SCRIPTING_PATH,
            Some(KWIN_SCRIPTING_IFACE),
            "unloadScript",
            &(KWIN_PLUGIN_NAME,),
        );

        let script_path_str = script_path.to_string_lossy().into_owned();
        let load_reply = client_conn.call_method(
            Some(KWIN_BUS_NAME),
            KWIN_SCRIPTING_PATH,
            Some(KWIN_SCRIPTING_IFACE),
            "loadScript",
            &(script_path_str.as_str(), KWIN_PLUGIN_NAME),
        );

        let script_id = match load_reply
            .ok()
            .and_then(|m| m.body().deserialize::<i32>().ok())
        {
            Some(id) if id >= 0 => id,
            other => {
                tracing::warn!(
                    reply = ?other,
                    "KWin /Scripting loadScript failed; window perching disabled on KDE"
                );
                let _ = std::fs::remove_file(&script_path);
                return None;
            }
        };

        // Start the loaded script: KWin 6 uses `/Scripting/Script<id>`, KWin 5 uses `/<id>`.
        let started = run_kwin_script(&client_conn, script_id);
        if !started {
            tracing::warn!(
                script_id,
                "Could not start KWin bridge script; unloading temporary script"
            );
            let _ = client_conn.call_method(
                Some(KWIN_BUS_NAME),
                KWIN_SCRIPTING_PATH,
                Some(KWIN_SCRIPTING_IFACE),
                "unloadScript",
                &(KWIN_PLUGIN_NAME,),
            );
            let _ = std::fs::remove_file(&script_path);
            return None;
        }

        tracing::info!(
            script_id,
            bus = %bus_name,
            "Connected to KDE KWin window bridge (window perching & fullscreen detection active)"
        );

        Some(Self {
            _server_conn: server_conn,
            client_conn,
            script_id,
            script_path,
            state,
            cursor_pos,
            candidate_perch_window: None,
            latched_window_id: None,
            latched_anchor: None,
        })
    }

    /// Returns the most recently pushed global cursor coordinates from KWin (`workspace.cursorPos`).
    pub fn cursor_position(&self) -> Option<(f32, f32)> {
        self.cursor_pos.lock().ok().and_then(|g| *g)
    }

    pub fn is_fullscreen_active(&self, monitor_bounds: ScreenBounds) -> bool {
        let Ok(guard) = self.state.lock() else {
            return false;
        };
        is_fullscreen_on_monitor(&guard, monitor_bounds)
    }

    pub fn active_window_rect(&mut self) -> Option<ScreenBounds> {
        let guard = self.state.lock().ok()?;
        resolve_active_window_rect(&guard, &mut self.latched_window_id, &mut self.latched_anchor)
    }

    pub fn find_perch_window_at(
        &mut self,
        x: i32,
        y: i32,
        pet_width: u32,
        pet_height: u32,
        monitor_bounds: ScreenBounds,
    ) -> Option<ScreenBounds> {
        let guard = self.state.lock().ok()?;
        find_perch_window_in_state(
            &guard,
            x,
            y,
            pet_width,
            pet_height,
            monitor_bounds,
            &mut self.candidate_perch_window,
            &mut self.latched_window_id,
            &mut self.latched_anchor,
        )
    }

    pub fn set_window_perch_anchor(&mut self, anchor: Option<WindowPerchAnchor>) {
        let Some(anchor) = anchor else {
            self.latched_window_id = None;
            self.latched_anchor = None;
            return;
        };
        let Ok(guard) = self.state.lock() else {
            return;
        };
        self.latched_anchor = Some(anchor);
        if let Some(existing_id) = self.latched_window_id.as_deref() {
            if guard
                .windows
                .iter()
                .any(|w| w.id == existing_id && !w.fullscreen)
            {
                return;
            }
        }
        latch_window_in_state(
            &guard,
            anchor.target_rect,
            &self.candidate_perch_window,
            &mut self.latched_window_id,
        );
    }
}

fn is_fullscreen_on_monitor(state: &CachedKWinDesktopState, monitor_bounds: ScreenBounds) -> bool {
    state
        .fullscreen_rects
        .iter()
        .any(|r| r.intersects(monitor_bounds))
}

fn resolve_active_window_rect(
    state: &CachedKWinDesktopState,
    latched_window_id: &mut Option<String>,
    latched_anchor: &mut Option<WindowPerchAnchor>,
) -> Option<ScreenBounds> {
    if let Some(latched_id) = latched_window_id.as_deref() {
        if let Some((idx, win)) = state
            .windows
            .iter()
            .enumerate()
            .find(|(_, w)| w.id == latched_id && !w.fullscreen)
        {
            // `state.windows` is ordered front-to-back: any window in `..idx` is stacked above `win`.
            let occluded = state.windows[..idx]
                .iter()
                .any(|above| is_perch_occluded_by(win.bounds, *latched_anchor, above.bounds));
            if occluded {
                *latched_window_id = None;
                *latched_anchor = None;
                return None;
            }
            return Some(win.bounds);
        }
        // The perched window disappeared (minimized/closed/fullscreened/moved desktop):
        // return None once so the pet cleanly hops off instead of teleporting to another window.
        *latched_window_id = None;
        *latched_anchor = None;
        return None;
    }

    state
        .windows
        .iter()
        .find(|w| w.active && !w.fullscreen)
        .map(|w| w.bounds)
}

#[allow(clippy::too_many_arguments)]
fn find_perch_window_in_state(
    state: &CachedKWinDesktopState,
    x: i32,
    y: i32,
    _pet_width: u32,
    pet_height: u32,
    monitor_bounds: ScreenBounds,
    candidate_perch_window: &mut Option<(String, ScreenBounds)>,
    latched_window_id: &mut Option<String>,
    latched_anchor: &mut Option<WindowPerchAnchor>,
) -> Option<ScreenBounds> {
    let pet_h = pet_height.max(1) as f32;
    let above_margin = (pet_h * 0.35).clamp(36.0, 120.0) as i32;
    let below_margin = (pet_h * 0.55).clamp(52.0, 180.0) as i32;
    let min_top = monitor_bounds.y + (pet_h * 0.45) as i32;
    let max_top = monitor_bounds.y + monitor_bounds.height - 40;

    let mut fallback_below: Option<(String, ScreenBounds, i32)> = None;

    // `windows` is already ordered front-to-back (topmost visible window first).
    for win in &state.windows {
        if win.fullscreen {
            continue;
        }
        let rect = win.bounds;
        if rect.width < 180 || rect.height < 120 {
            continue;
        }
        if !rect.intersects(monitor_bounds) {
            continue;
        }
        if rect.y < min_top || rect.y >= max_top {
            continue;
        }
        if x < rect.x + 16 || x > rect.x + rect.width - 16 {
            continue;
        }

        // Direct top-edge / titlebar latch band.
        if y >= rect.y - above_margin && y <= rect.y + below_margin {
            *candidate_perch_window = Some((win.id.clone(), rect));
            return Some(rect);
        }

        // Secondary match: closest perchable window below the pet for drop-landing.
        if rect.y >= y - 16 {
            let dist = rect.y - y;
            if fallback_below
                .as_ref()
                .map(|(_, _, d)| dist < *d)
                .unwrap_or(true)
            {
                fallback_below = Some((win.id.clone(), rect, dist));
            }
        }
    }

    if let Some((id, rect, _)) = fallback_below {
        *candidate_perch_window = Some((id, rect));
        return Some(rect);
    }

    *candidate_perch_window = None;
    resolve_active_window_rect(state, latched_window_id, latched_anchor)
}

fn latch_window_in_state(
    state: &CachedKWinDesktopState,
    target: ScreenBounds,
    candidate_perch_window: &Option<(String, ScreenBounds)>,
    latched_window_id: &mut Option<String>,
) {
    if let Some((id, rect)) = candidate_perch_window
        && rects_nearly_equal(*rect, target)
    {
        *latched_window_id = Some(id.clone());
        return;
    }
    if let Some(win) = state
        .windows
        .iter()
        .find(|w| !w.fullscreen && rects_nearly_equal(w.bounds, target))
    {
        *latched_window_id = Some(win.id.clone());
        return;
    }
    if let Some(active) = state.windows.iter().find(|w| w.active && !w.fullscreen) {
        *latched_window_id = Some(active.id.clone());
    }
}

impl Drop for KWinHelperClient {
    fn drop(&mut self) {
        let v6_path = format!("/Scripting/Script{}", self.script_id);
        let stopped_v6 = self
            .client_conn
            .call_method(
                Some(KWIN_BUS_NAME),
                v6_path.as_str(),
                Some(KWIN_SCRIPT_IFACE),
                "stop",
                &(),
            )
            .is_ok();
        if !stopped_v6 {
            let v5_path = format!("/{}", self.script_id);
            let _ = self.client_conn.call_method(
                Some(KWIN_BUS_NAME),
                v5_path.as_str(),
                Some(KWIN_SCRIPT_IFACE),
                "stop",
                &(),
            );
        }
        let _ = self.client_conn.call_method(
            Some(KWIN_BUS_NAME),
            KWIN_SCRIPTING_PATH,
            Some(KWIN_SCRIPTING_IFACE),
            "unloadScript",
            &(KWIN_PLUGIN_NAME,),
        );
        let _ = std::fs::remove_file(&self.script_path);
    }
}

fn run_kwin_script(conn: &Connection, script_id: i32) -> bool {
    let v6_path = format!("/Scripting/Script{script_id}");
    if conn
        .call_method(
            Some(KWIN_BUS_NAME),
            v6_path.as_str(),
            Some(KWIN_SCRIPT_IFACE),
            "run",
            &(),
        )
        .is_ok()
    {
        return true;
    }

    let v5_path = format!("/{script_id}");
    if conn
        .call_method(
            Some(KWIN_BUS_NAME),
            v5_path.as_str(),
            Some(KWIN_SCRIPT_IFACE),
            "run",
            &(),
        )
        .is_ok()
    {
        return true;
    }

    conn.call_method(
        Some(KWIN_BUS_NAME),
        KWIN_SCRIPTING_PATH,
        Some(KWIN_SCRIPTING_IFACE),
        "start",
        &(),
    )
    .is_ok()
}

fn kwin_script_temp_path(pid: u32) -> PathBuf {
    let base = std::env::var_os("XDG_RUNTIME_DIR")
        .map(PathBuf::from)
        .filter(|p| p.is_dir())
        .unwrap_or_else(std::env::temp_dir);
    base.join(format!("whiskers-kwin-bridge-{pid}.js"))
}

fn rects_nearly_equal(a: ScreenBounds, b: ScreenBounds) -> bool {
    (a.x - b.x).abs() <= 4
        && (a.y - b.y).abs() <= 4
        && (a.width - b.width).abs() <= 4
        && (a.height - b.height).abs() <= 4
}

fn parse_kwin_state_payload(payload: &str) -> CachedKWinDesktopState {
    let mut state = CachedKWinDesktopState::default();
    for line in payload.lines() {
        let mut parts = line.split('\t');
        if parts.next() != Some("W") {
            continue;
        }
        let Some(id) = parts.next().filter(|s| !s.is_empty()) else {
            continue;
        };
        let active = parts.next() == Some("1");
        let fullscreen = parts.next() == Some("1");
        let (Some(x), Some(y), Some(w), Some(h)) = (
            parts.next().and_then(|s| s.parse::<i32>().ok()),
            parts.next().and_then(|s| s.parse::<i32>().ok()),
            parts.next().and_then(|s| s.parse::<i32>().ok()),
            parts.next().and_then(|s| s.parse::<i32>().ok()),
        ) else {
            continue;
        };
        if w <= 0 || h <= 0 {
            continue;
        }
        let bounds = ScreenBounds::new(x, y, w, h);
        if fullscreen {
            state.fullscreen_rects.push(bounds);
        }
        state.windows.push(KWinWindowInfo {
            id: id.to_string(),
            bounds,
            active,
            fullscreen,
        });
    }
    state
}

const KWIN_BRIDGE_JS_TEMPLATE: &str = include_str!("kwin_dbus/kwin_bridge.js");

fn build_kwin_bridge_script(bus_name: &str, object_path: &str, iface_name: &str) -> String {
    KWIN_BRIDGE_JS_TEMPLATE
        .replace("__BUS_NAME__", bus_name)
        .replace("__OBJECT_PATH__", object_path)
        .replace("__IFACE_NAME__", iface_name)
        .replace("__PET_APP_ID__", PET_APP_ID)
        .replace("__PET_TITLE__", PET_WINDOW_TITLE)
}

#[cfg(test)]
mod tests;
