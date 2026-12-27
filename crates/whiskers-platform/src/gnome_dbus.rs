use std::collections::HashMap;
use std::path::PathBuf;
use std::process::Command;
use std::sync::{
    Arc, Mutex,
    atomic::{AtomicBool, Ordering},
};

use whiskers_core::{MonitorInfo, ScreenBounds};
use zbus::blocking::{Connection, Proxy};

const BUS_NAME: &str = "eu.wzium.Whiskers.GnomeHelper";
const OBJECT_PATH: &str = "/eu/wzium/Whiskers/GnomeHelper";
const INTERFACE: &str = "eu.wzium.Whiskers.GnomeHelper";
const SIGNAL_HELPER_VERSION_V2: &str = "whiskers-gnome-helper-2";
const SIGNAL_HELPER_VERSION_V3: &str = "whiskers-gnome-helper-3";
const SIGNAL_HELPER_VERSION_V4: &str = "whiskers-gnome-helper-4";
const SIGNAL_HELPER_VERSION_V5: &str = "whiskers-gnome-helper-5";
pub const GNOME_EXTENSION_UUID: &str = "whiskers-helper@wzium.eu";

const EMBEDDED_EXTENSION_FILES: &[(&str, &str)] = &[
    (
        "metadata.json",
        include_str!("../../../gnome-extension/metadata.json"),
    ),
    (
        "extension.js",
        include_str!("../../../gnome-extension/extension.js"),
    ),
    (
        "dbusInterface.js",
        include_str!("../../../gnome-extension/dbusInterface.js"),
    ),
    (
        "monitors.js",
        include_str!("../../../gnome-extension/monitors.js"),
    ),
    (
        "laserOverlay.js",
        include_str!("../../../gnome-extension/laserOverlay.js"),
    ),
    (
        "windowTracker.js",
        include_str!("../../../gnome-extension/windowTracker.js"),
    ),
    (
        "anchorManager.js",
        include_str!("../../../gnome-extension/anchorManager.js"),
    ),
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GnomeExtensionStatus {
    Active,
    InstalledInactive,
    NotInstalled,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GnomeInstallOutcome {
    EnabledNow,
    InstalledNeedsRelogin,
}

pub fn gnome_extension_dir() -> Option<PathBuf> {
    let home = std::env::var("HOME").ok()?;
    Some(
        PathBuf::from(home)
            .join(".local/share/gnome-shell/extensions")
            .join(GNOME_EXTENSION_UUID),
    )
}

pub fn detect_gnome_extension_status() -> GnomeExtensionStatus {
    if GnomeHelperClient::ping_once() {
        return GnomeExtensionStatus::Active;
    }
    let installed = gnome_extension_dir()
        .map(|d| {
            EMBEDDED_EXTENSION_FILES
                .iter()
                .all(|(name, _)| d.join(name).exists())
        })
        .unwrap_or(false);
    if installed {
        GnomeExtensionStatus::InstalledInactive
    } else {
        GnomeExtensionStatus::NotInstalled
    }
}

/// Installs the bundled GNOME Shell Window Helper extension into the user's extensions directory
/// and attempts to enable it immediately if GNOME Shell already sees it.
pub fn install_or_enable_gnome_extension() -> std::io::Result<GnomeInstallOutcome> {
    let dir = gnome_extension_dir().ok_or_else(|| {
        std::io::Error::new(
            std::io::ErrorKind::NotFound,
            "HOME environment variable unset",
        )
    })?;
    std::fs::create_dir_all(&dir)?;
    for (name, content) in EMBEDDED_EXTENSION_FILES {
        std::fs::write(dir.join(name), content)?;
    }

    let known = Command::new("gnome-extensions")
        .args(["info", GNOME_EXTENSION_UUID])
        .output()
        .map(|o| o.status.success())
        .unwrap_or(false);

    if known {
        let enabled = Command::new("gnome-extensions")
            .args(["enable", GNOME_EXTENSION_UUID])
            .status()
            .map(|s| s.success())
            .unwrap_or(false);
        if enabled {
            return Ok(GnomeInstallOutcome::EnabledNow);
        }
    }

    Ok(GnomeInstallOutcome::InstalledNeedsRelogin)
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
struct CachedDesktopState {
    fullscreen: bool,
    active_window: Option<ScreenBounds>,
}

struct DesktopSignalCache {
    state: Mutex<CachedDesktopState>,
    alive: AtomicBool,
}

/// Blocking D-Bus client for the companion GNOME Shell Window Helper extension.
pub struct GnomeHelperClient {
    conn: Connection,
    active: bool,
    supports_window_anchor: bool,
    supports_monitors: bool,
    supports_laser_overlay: bool,
    signal_cache: Option<Arc<DesktopSignalCache>>,
}

impl GnomeHelperClient {
    /// Lightweight one-shot reachability check (spawns no background threads).
    pub fn ping_once() -> bool {
        let Ok(conn) = Connection::session() else {
            return false;
        };
        conn.call_method(Some(BUS_NAME), OBJECT_PATH, Some(INTERFACE), "Ping", &())
            .ok()
            .and_then(|msg| msg.body().deserialize::<String>().ok())
            .is_some()
    }

    pub fn try_connect() -> Option<Self> {
        let conn = Connection::session().ok()?;
        let mut client = Self {
            conn,
            active: false,
            supports_window_anchor: false,
            supports_monitors: false,
            supports_laser_overlay: false,
            signal_cache: None,
        };
        let version = client.ping_version()?;
        client.active = true;

        if version == SIGNAL_HELPER_VERSION_V5 {
            client.supports_window_anchor = true;
            client.supports_monitors = true;
            client.supports_laser_overlay = true;
            client.start_desktop_state_signals();
        } else if version == SIGNAL_HELPER_VERSION_V4 {
            client.supports_window_anchor = true;
            client.supports_monitors = true;
            client.start_desktop_state_signals();
        } else if version == SIGNAL_HELPER_VERSION_V3 {
            client.supports_window_anchor = true;
            client.start_desktop_state_signals();
        } else if version == SIGNAL_HELPER_VERSION_V2 {
            client.start_desktop_state_signals();
            tracing::info!(
                "GNOME Shell helper v2 active; reinstall/reload extension for v4 multi-monitor & compositor-synced window perching"
            );
        }
        Some(client)
    }

    pub fn is_active(&self) -> bool {
        self.active
    }

    pub fn supports_window_anchor(&self) -> bool {
        self.supports_window_anchor
    }

    pub fn ping(&mut self) -> bool {
        self.ping_version().is_some()
    }

    fn ping_version(&mut self) -> Option<String> {
        let msg = self
            .conn
            .call_method(Some(BUS_NAME), OBJECT_PATH, Some(INTERFACE), "Ping", &())
            .ok()?;
        msg.body().deserialize::<String>().ok()
    }

    fn start_desktop_state_signals(&mut self) {
        let initial = self.query_desktop_state().unwrap_or_default();
        let cache = Arc::new(DesktopSignalCache {
            state: Mutex::new(initial),
            alive: AtomicBool::new(true),
        });
        let conn_clone = self.conn.clone();
        let cache_clone = Arc::clone(&cache);

        let spawned = std::thread::Builder::new()
            .name("whiskers-gnome-dbus-signals".into())
            .spawn(move || {
                let proxy = match Proxy::new(&conn_clone, BUS_NAME, OBJECT_PATH, INTERFACE) {
                    Ok(p) => p,
                    Err(err) => {
                        tracing::debug!("GnomeHelper signal proxy init failed: {err}");
                        cache_clone.alive.store(false, Ordering::Relaxed);
                        return;
                    }
                };
                let signals = match proxy.receive_signal("DesktopStateChanged") {
                    Ok(s) => s,
                    Err(err) => {
                        tracing::debug!("GnomeHelper DesktopStateChanged subscribe failed: {err}");
                        cache_clone.alive.store(false, Ordering::Relaxed);
                        return;
                    }
                };

                for msg in signals {
                    if let Ok((fullscreen, found, x, y, width, height)) =
                        msg.body().deserialize::<(bool, bool, i32, i32, i32, i32)>()
                    {
                        let active_window = if found && width > 0 && height > 0 {
                            Some(ScreenBounds::new(x, y, width, height))
                        } else {
                            None
                        };
                        if let Ok(mut guard) = cache_clone.state.lock() {
                            guard.fullscreen = fullscreen;
                            guard.active_window = active_window;
                        }
                    }
                }
                cache_clone.alive.store(false, Ordering::Relaxed);
            });

        if spawned.is_ok() {
            tracing::info!(
                "Subscribed to GNOME Shell helper DesktopStateChanged signals (zero-poll mode)"
            );
            self.signal_cache = Some(cache);
        }
    }

    fn query_desktop_state(&mut self) -> Option<CachedDesktopState> {
        let msg = self
            .conn
            .call_method(
                Some(BUS_NAME),
                OBJECT_PATH,
                Some(INTERFACE),
                "GetDesktopState",
                &(),
            )
            .ok()?;
        let (fullscreen, found, x, y, width, height): (bool, bool, i32, i32, i32, i32) =
            msg.body().deserialize().ok()?;
        let active_window = if found && width > 0 && height > 0 {
            Some(ScreenBounds::new(x, y, width, height))
        } else {
            None
        };
        Some(CachedDesktopState {
            fullscreen,
            active_window,
        })
    }

    fn cached_desktop_state(&self) -> Option<CachedDesktopState> {
        let cache = self.signal_cache.as_ref()?;
        if !cache.alive.load(Ordering::Relaxed) {
            return None;
        }
        cache.state.lock().ok().map(|guard| *guard)
    }

    pub fn register_window(&mut self, app_id: &str, title: &str) -> bool {
        let reply = self.conn.call_method(
            Some(BUS_NAME),
            OBJECT_PATH,
            Some(INTERFACE),
            "RegisterWindow",
            &(app_id, title),
        );
        match reply {
            Ok(msg) => msg.body().deserialize::<bool>().unwrap_or(false),
            Err(err) => {
                tracing::debug!("GnomeHelper RegisterWindow failed: {err}");
                false
            }
        }
    }

    pub fn move_window(&mut self, x: i32, y: i32) -> bool {
        let reply = self.conn.call_method(
            Some(BUS_NAME),
            OBJECT_PATH,
            Some(INTERFACE),
            "MoveWindow",
            &(x, y),
        );
        match reply {
            Ok(msg) => msg.body().deserialize::<bool>().unwrap_or(false),
            Err(err) => {
                tracing::debug!("GnomeHelper MoveWindow failed: {err}");
                false
            }
        }
    }

    pub fn find_perch_window_at(
        &mut self,
        x: i32,
        y: i32,
        pet_width: i32,
        pet_height: i32,
    ) -> Option<ScreenBounds> {
        if !self.supports_window_anchor {
            return self.get_active_window_rect();
        }
        let msg = self
            .conn
            .call_method(
                Some(BUS_NAME),
                OBJECT_PATH,
                Some(INTERFACE),
                "FindPerchWindowAt",
                &(x, y, pet_width, pet_height),
            )
            .ok()?;
        let (found, wx, wy, ww, wh): (bool, i32, i32, i32, i32) =
            msg.body().deserialize().ok()?;
        if found && ww > 0 && wh > 0 {
            Some(ScreenBounds::new(wx, wy, ww, wh))
        } else {
            None
        }
    }

    pub fn set_window_anchor(
        &mut self,
        enabled: bool,
        offset_x: i32,
        offset_y: i32,
        pet_width: i32,
        pet_height: i32,
        target_rect: Option<ScreenBounds>,
    ) -> bool {
        if !self.supports_window_anchor {
            return false;
        }
        let target = target_rect.unwrap_or(ScreenBounds::new(0, 0, 0, 0));
        let reply = self.conn.call_method(
            Some(BUS_NAME),
            OBJECT_PATH,
            Some(INTERFACE),
            "SetWindowAnchor",
            &(
                enabled,
                offset_x,
                offset_y,
                pet_width,
                pet_height,
                target.x,
                target.y,
                target.width,
                target.height,
            ),
        );
        match reply {
            Ok(msg) => {
                let ok = msg.body().deserialize::<bool>().unwrap_or(false);
                // Seed the signal cache synchronously so the very next simulation tick sees the
                // latched window immediately before the async DesktopStateChanged signal arrives.
                if ok && enabled {
                    if let (Some(cache), Some(rect)) = (self.signal_cache.as_ref(), target_rect) {
                        if let Ok(mut guard) = cache.state.lock() {
                            guard.active_window = Some(rect);
                        }
                    }
                }
                ok
            }
            Err(err) => {
                tracing::debug!("GnomeHelper SetWindowAnchor failed: {err}");
                false
            }
        }
    }

    pub fn get_work_area(&mut self) -> Option<ScreenBounds> {
        let msg = self
            .conn
            .call_method(
                Some(BUS_NAME),
                OBJECT_PATH,
                Some(INTERFACE),
                "GetWorkArea",
                &(),
            )
            .ok()?;
        let (x, y, width, height): (i32, i32, i32, i32) = msg.body().deserialize().ok()?;
        if width > 0 && height > 0 {
            Some(ScreenBounds::new(x, y, width, height))
        } else {
            None
        }
    }

    pub fn get_monitors(&mut self) -> Option<Vec<MonitorInfo>> {
        if !self.supports_monitors {
            return None;
        }
        let msg = self
            .conn
            .call_method(
                Some(BUS_NAME),
                OBJECT_PATH,
                Some(INTERFACE),
                "GetMonitors",
                &(),
            )
            .ok()?;
        let raw: Vec<(String, String, i32, i32, i32, i32, bool)> =
            msg.body().deserialize().ok()?;
        let monitors: Vec<MonitorInfo> = raw
            .into_iter()
            .filter(|(_, _, _, _, w, h, _)| *w > 0 && *h > 0)
            .map(|(id, name, x, y, width, height, is_primary)| MonitorInfo {
                id,
                name,
                bounds: ScreenBounds::new(x, y, width, height),
                is_primary,
                scale_factor: 1,
            })
            .collect();
        if monitors.is_empty() {
            None
        } else {
            Some(monitors)
        }
    }

    pub fn get_cursor_position(&mut self) -> Option<(f32, f32)> {
        let msg = self
            .conn
            .call_method(
                Some(BUS_NAME),
                OBJECT_PATH,
                Some(INTERFACE),
                "GetCursorPosition",
                &(),
            )
            .ok()?;
        let (x, y): (i32, i32) = msg.body().deserialize().ok()?;
        Some((x as f32, y as f32))
    }

    pub fn set_laser_overlay(&mut self, visible: bool, x: i32, y: i32) -> bool {
        if !self.supports_laser_overlay {
            return false;
        }
        match self.conn.call_method(
            Some(BUS_NAME),
            OBJECT_PATH,
            Some(INTERFACE),
            "SetLaserOverlay",
            &(visible, x, y),
        ) {
            Ok(msg) => msg.body().deserialize::<bool>().unwrap_or(false),
            Err(err) => {
                tracing::debug!("GnomeHelper SetLaserOverlay failed: {err}");
                false
            }
        }
    }

    pub fn is_fullscreen_active(&mut self) -> bool {
        if let Some(cached) = self.cached_desktop_state() {
            return cached.fullscreen;
        }
        let Ok(msg) = self.conn.call_method(
            Some(BUS_NAME),
            OBJECT_PATH,
            Some(INTERFACE),
            "IsFullscreenActive",
            &(),
        ) else {
            return false;
        };
        msg.body().deserialize::<bool>().unwrap_or(false)
    }

    pub fn get_active_window_rect(&mut self) -> Option<ScreenBounds> {
        if let Some(cached) = self.cached_desktop_state() {
            return cached.active_window;
        }
        let msg = self
            .conn
            .call_method(
                Some(BUS_NAME),
                OBJECT_PATH,
                Some(INTERFACE),
                "GetActiveWindowRect",
                &(),
            )
            .ok()?;
        let (found, x, y, width, height): (bool, i32, i32, i32, i32) =
            msg.body().deserialize().ok()?;
        if found && width > 0 && height > 0 {
            Some(ScreenBounds::new(x, y, width, height))
        } else {
            None
        }
    }
}

/// Queries GNOME Mutter's `org.gnome.Mutter.DisplayConfig` over D-Bus to obtain the
/// primary monitor's connector name (e.g. `"DP-1"`). Returns `None` on non-GNOME desktops.
pub fn query_mutter_primary_connector() -> Option<String> {
    type MonitorSpec = (String, String, String, String);
    type Mode = (
        String,
        i32,
        i32,
        f64,
        f64,
        Vec<f64>,
        HashMap<String, zbus::zvariant::OwnedValue>,
    );
    type PhysicalMonitor = (
        MonitorSpec,
        Vec<Mode>,
        HashMap<String, zbus::zvariant::OwnedValue>,
    );
    type LogicalMonitor = (
        i32,
        i32,
        f64,
        u32,
        bool,
        Vec<MonitorSpec>,
        HashMap<String, zbus::zvariant::OwnedValue>,
    );
    type CurrentState = (
        u32,
        Vec<PhysicalMonitor>,
        Vec<LogicalMonitor>,
        HashMap<String, zbus::zvariant::OwnedValue>,
    );

    let conn = Connection::session().ok()?;
    let msg = conn
        .call_method(
            Some("org.gnome.Mutter.DisplayConfig"),
            "/org/gnome/Mutter/DisplayConfig",
            Some("org.gnome.Mutter.DisplayConfig"),
            "GetCurrentState",
            &(),
        )
        .ok()?;
    let (_serial, _physical, logical, _props): CurrentState = msg.body().deserialize().ok()?;
    for (_x, _y, _scale, _transform, is_primary, specs, _props) in logical {
        if is_primary {
            if let Some((connector, _, _, _)) = specs.into_iter().next() {
                if !connector.is_empty() {
                    return Some(connector);
                }
            }
        }
    }
    None
}

/// Sends a desktop notification over `org.freedesktop.Notifications` with an action button
/// and invokes `on_action` in a background thread when the user clicks the notification or button.
pub fn notify_desktop_with_action(
    title: String,
    body: String,
    action_label: String,
    on_action: impl FnOnce() + Send + 'static,
) {
    let _ = std::thread::Builder::new()
        .name("whiskers-notify".into())
        .spawn(move || {
            let Ok(conn) = Connection::session() else {
                return;
            };
            let Ok(proxy) = Proxy::new(
                &conn,
                "org.freedesktop.Notifications",
                "/org/freedesktop/Notifications",
                "org.freedesktop.Notifications",
            ) else {
                return;
            };
            let signals = proxy.receive_all_signals().ok();

            let actions: Vec<&str> = vec![
                "default",
                action_label.as_str(),
                "open-settings",
                action_label.as_str(),
            ];
            let mut hints: HashMap<&str, zbus::zvariant::Value<'_>> = HashMap::new();
            hints.insert(
                "desktop-entry",
                zbus::zvariant::Value::from("eu.wzium.Whiskers"),
            );
            hints.insert("urgency", zbus::zvariant::Value::from(1u8));

            let Ok(reply) = conn.call_method(
                Some("org.freedesktop.Notifications"),
                "/org/freedesktop/Notifications",
                Some("org.freedesktop.Notifications"),
                "Notify",
                &(
                    "Whiskers",
                    0u32,
                    crate::APP_ICON_NAME,
                    title.as_str(),
                    body.as_str(),
                    actions,
                    hints,
                    -1i32,
                ),
            ) else {
                tracing::debug!(
                    "Failed to send desktop notification via org.freedesktop.Notifications"
                );
                return;
            };
            let Ok(notif_id) = reply.body().deserialize::<u32>() else {
                return;
            };

            let Some(signals) = signals else {
                return;
            };
            let mut on_action = Some(on_action);
            for msg in signals {
                let member = msg.header().member().map(|m| m.as_str().to_owned());
                match member.as_deref() {
                    Some("ActionInvoked") => {
                        if let Ok((id, _action)) = msg.body().deserialize::<(u32, String)>() {
                            if id == notif_id {
                                if let Some(cb) = on_action.take() {
                                    cb();
                                }
                                break;
                            }
                        }
                    }
                    Some("NotificationClosed") => {
                        if let Ok((id, _reason)) = msg.body().deserialize::<(u32, u32)>() {
                            if id == notif_id {
                                break;
                            }
                        }
                    }
                    _ => {}
                }
            }
        });
}
