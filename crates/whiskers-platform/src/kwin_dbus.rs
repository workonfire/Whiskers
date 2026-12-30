use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use whiskers_core::ScreenBounds;
use zbus::blocking::Connection;

use crate::{
    PET_APP_ID, PET_WINDOW_TITLE,
    wayland_bridge::{
        BridgeCapabilities, DesktopSnapshot, DesktopWindowInfo, WaylandDesktopBridge,
    },
};

const KWIN_BUS_NAME: &str = "org.kde.KWin";
const KWIN_SCRIPTING_PATH: &str = "/Scripting";
const KWIN_SCRIPTING_IFACE: &str = "org.kde.kwin.Scripting";
const KWIN_SCRIPT_IFACE: &str = "org.kde.kwin.Script";
const KWIN_PLUGIN_NAME: &str = "whiskers_window_bridge";

const BRIDGE_OBJECT_PATH: &str = "/eu/wzium/Whiskers/KWinBridge";
const BRIDGE_IFACE_NAME: &str = "eu.wzium.Whiskers.KWinBridge";

/// Backwards-compatible alias for KWin window entries.
pub type KWinWindowInfo = DesktopWindowInfo;

struct KWinBridgeInterface {
    state: Arc<Mutex<Arc<DesktopSnapshot>>>,
    cursor_pos: Arc<Mutex<Option<(f32, f32)>>>,
}

#[zbus::interface(name = "eu.wzium.Whiskers.KWinBridge")]
impl KWinBridgeInterface {
    #[zbus(name = "UpdateState")]
    fn update_state(&self, payload: &str) {
        let parsed = Arc::new(parse_kwin_state_payload(payload));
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
    state: Arc<Mutex<Arc<DesktopSnapshot>>>,
    cursor_pos: Arc<Mutex<Option<(f32, f32)>>>,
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

        let state = Arc::new(Mutex::new(Arc::new(DesktopSnapshot::default())));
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
        })
    }

    /// Returns the most recently pushed global cursor coordinates from KWin (`workspace.cursorPos`).
    pub fn cursor_position(&self) -> Option<(f32, f32)> {
        self.cursor_pos.lock().ok().and_then(|g| *g)
    }

    /// Returns the latest desktop snapshot pushed by the KWin script.
    pub fn snapshot(&self) -> Arc<DesktopSnapshot> {
        self.state
            .lock()
            .map(|g| Arc::clone(&g))
            .unwrap_or_else(|_| Arc::new(DesktopSnapshot::default()))
    }
}

impl WaylandDesktopBridge for KWinHelperClient {
    fn name(&self) -> &'static str {
        "kwin"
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
        self.snapshot()
    }

    fn cursor_position(&mut self) -> Option<(f32, f32)> {
        KWinHelperClient::cursor_position(self)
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

pub(crate) fn parse_kwin_state_payload(payload: &str) -> DesktopSnapshot {
    let mut state = DesktopSnapshot::default();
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
        state.windows.push(DesktopWindowInfo {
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
