pub mod headless;
pub mod media;

pub use media::{MediaMonitor, MediaMonitorConfig, MediaPlaybackState, MediaSourceKind};

#[cfg(target_os = "linux")]
pub mod gnome_dbus;
#[cfg(target_os = "linux")]
pub mod hyprland;
#[cfg(target_os = "linux")]
pub mod kwin_dbus;
#[cfg(target_os = "linux")]
pub mod niri;
#[cfg(target_os = "linux")]
pub mod sway;
#[cfg(target_os = "linux")]
pub mod wayland;
#[cfg(target_os = "linux")]
pub mod wayland_bridge;
#[cfg(target_os = "linux")]
pub mod x11;

#[cfg(target_os = "windows")]
pub mod windows;

use thiserror::Error;
use whiskers_core::{MonitorInfo, ScreenBounds};

pub const APP_ICON_NAME: &str = "eu.wzium.Whiskers";
pub const PET_APP_ID: &str = "eu.wzium.Whiskers.Pet";
pub const PET_WINDOW_TITLE: &str = "whiskers-pet";
/// Logical pixel size of the global click-through laser dot overlay surface.
pub const LASER_OVERLAY_SIZE: u32 = 24;

/// Renders a crisp glowing red laser pointer dot into premultiplied BGRA8 pixels
/// (`size × size × 4`) suitable for Wayland `ARGB8888`, X11 `Z_PIXMAP`, and Win32 DIBs.
pub fn laser_dot_bgra_premultiplied(size: u32) -> Vec<u8> {
    let n = size.max(1) as usize;
    let mut out = vec![0u8; n * n * 4];
    let center = (n as f32 - 1.0) * 0.5;
    let max_r = (n as f32 * 0.5).max(1.0);

    for y in 0..n {
        for x in 0..n {
            let dx = x as f32 - center;
            let dy = y as f32 - center;
            let d = dx.hypot(dy) / max_r;
            if d >= 1.0 {
                continue;
            }

            // Soft outer red halo + vivid bright core + crisp white glint near center.
            let halo = (1.0 - d).powf(2.2) * 0.55;
            let core = if d < 0.42 {
                1.0
            } else if d < 0.56 {
                1.0 - (d - 0.42) / 0.14
            } else {
                0.0
            };
            let alpha = (halo + core).clamp(0.0, 1.0);

            let glint_d = (x as f32 - (center - max_r * 0.12))
                .hypot(y as f32 - (center - max_r * 0.12))
                / max_r;
            let white = if glint_d < 0.22 {
                (1.0 - glint_d / 0.22).powf(1.4) * 0.92
            } else {
                0.0
            };

            let r = 1.0f32;
            let g = (0.12 + 0.14 * core + white * 0.88).clamp(0.0, 1.0);
            let b = (0.20 + 0.10 * core + white * 0.80).clamp(0.0, 1.0);

            let off = (y * n + x) * 4;
            out[off] = (b * alpha * 255.0).round() as u8;
            out[off + 1] = (g * alpha * 255.0).round() as u8;
            out[off + 2] = (r * alpha * 255.0).round() as u8;
            out[off + 3] = (alpha * 255.0).round() as u8;
        }
    }
    out
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BackendKind {
    WaylandLayerShell,
    GnomeWayland,
    X11,
    Windows,
    Headless,
}

impl BackendKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::WaylandLayerShell => "wayland-layer-shell",
            Self::GnomeWayland => "gnome-wayland",
            Self::X11 => "x11",
            Self::Windows => "windows",
            Self::Headless => "headless",
        }
    }

    pub fn parse_override(raw: &str) -> Option<Self> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "wayland" | "wayland-layer" | "wayland-layer-shell" | "layer-shell" => {
                Some(Self::WaylandLayerShell)
            }
            "gnome" | "gnome-wayland" => Some(Self::GnomeWayland),
            "x11" => Some(Self::X11),
            "windows" | "win32" => Some(Self::Windows),
            "headless" => Some(Self::Headless),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MouseButton {
    Left,
    Right,
    Middle,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum PlatformEvent {
    PointerDown {
        local_x: f32,
        local_y: f32,
        global_x: f32,
        global_y: f32,
        button: MouseButton,
    },
    PointerUp {
        button: MouseButton,
    },
    PointerMove {
        local_x: f32,
        local_y: f32,
        global_x: f32,
        global_y: f32,
    },
    PopupConfigured {
        /// Popup top-left position relative to the pet window origin `(0, 0)`.
        x: i32,
        y: i32,
        width: u32,
        height: u32,
    },
    PopupPointerMove {
        local_x: f32,
        local_y: f32,
    },
    PopupPointerLeave,
    PopupPointerDown {
        local_x: f32,
        local_y: f32,
        button: MouseButton,
    },
    PopupPointerUp {
        local_x: f32,
        local_y: f32,
        button: MouseButton,
    },
    PopupClosed,
    ScreenChanged(ScreenBounds),
    CloseRequested,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PopupConfig {
    /// Logical width of the popup surface.
    pub width: u32,
    /// Logical height of the popup surface.
    pub height: u32,
    /// Anchor rectangle in parent pet-window local coordinates (e.g. around the pet's head).
    pub anchor_x: i32,
    pub anchor_y: i32,
    pub anchor_width: i32,
    pub anchor_height: i32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct InputRect {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WindowPerchAnchor {
    pub offset_x: i32,
    pub offset_y: i32,
    pub pet_width: u32,
    pub pet_height: u32,
    pub target_rect: ScreenBounds,
}

/// Normalizes a user/CLI monitor selector (`"primary"`, `"auto"`, or blank -> `None`).
pub fn normalize_monitor_id(monitor_id: Option<&str>) -> Option<String> {
    monitor_id.and_then(|raw| {
        let trimmed = raw.trim();
        if trimmed.is_empty()
            || trimmed.eq_ignore_ascii_case("primary")
            || trimmed.eq_ignore_ascii_case("auto")
        {
            None
        } else {
            Some(trimmed.to_string())
        }
    })
}

#[cfg(any(target_os = "linux", target_os = "windows", test))]
pub(crate) fn sort_monitors(monitors: &mut [MonitorInfo]) {
    monitors.sort_by(|a, b| {
        b.is_primary
            .cmp(&a.is_primary)
            .then_with(|| a.bounds.x.cmp(&b.bounds.x))
            .then_with(|| a.bounds.y.cmp(&b.bounds.y))
            .then_with(|| a.id.cmp(&b.id))
    });
}

/// Copies premultiplied RGBA8 pixels into a BGRA8 / ARGB8888 destination buffer by swapping R and B.
#[cfg(any(target_os = "linux", target_os = "windows", test))]
pub(crate) fn rgba_to_bgra_into(src_rgba: &[u8], dst_bgra: &mut [u8]) {
    for (src, dst) in src_rgba
        .as_chunks::<4>()
        .0
        .iter()
        .zip(dst_bgra.as_chunks_mut::<4>().0.iter_mut())
    {
        dst[0] = src[2];
        dst[1] = src[1];
        dst[2] = src[0];
        dst[3] = src[3];
    }
}

/// Computes the clamped global `(x, y)` origin for a popup anchored near the pet window.
#[cfg(any(target_os = "linux", target_os = "windows", test))]
pub(crate) fn compute_popup_position(
    bounds: ScreenBounds,
    pet_pos: (i32, i32),
    config: PopupConfig,
) -> (i32, i32) {
    let anchor_cx = pet_pos.0 + config.anchor_x + config.anchor_width / 2;
    let anchor_top = pet_pos.1 + config.anchor_y;
    let anchor_bottom = anchor_top + config.anchor_height;

    let min_x = bounds.x + 6;
    let max_x = (bounds.x + bounds.width - config.width as i32 - 6).max(min_x);
    let gx = (anchor_cx - (config.width as i32) / 2).clamp(min_x, max_x);

    let above_y = anchor_top - config.height as i32 + 4;
    let below_y = anchor_bottom - 4;
    let gy = if above_y >= bounds.y + 6 {
        above_y
    } else {
        let max_y = (bounds.y + bounds.height - config.height as i32 - 6).max(bounds.y + 6);
        below_y.clamp(bounds.y + 6, max_y)
    };
    (gx, gy)
}

#[cfg(any(target_os = "linux", target_os = "windows", test))]
pub(crate) fn rects_nearly_equal(a: ScreenBounds, b: ScreenBounds) -> bool {
    (a.x - b.x).abs() <= 4
        && (a.y - b.y).abs() <= 4
        && (a.width - b.width).abs() <= 4
        && (a.height - b.height).abs() <= 4
}

#[cfg(any(target_os = "linux", target_os = "windows", test))]
#[derive(Debug, Clone, Copy)]
pub(crate) struct PerchBand {
    pub above_margin: i32,
    pub below_margin: i32,
    pub min_top: i32,
    pub max_top: i32,
}

#[cfg(any(target_os = "linux", target_os = "windows", test))]
impl PerchBand {
    pub(crate) fn for_pet(pet_height: u32, monitor_bounds: ScreenBounds) -> Self {
        let pet_h = pet_height.max(1) as f32;
        Self {
            above_margin: (pet_h * 0.30).clamp(32.0, 72.0) as i32,
            below_margin: (pet_h * 0.42).clamp(44.0, 96.0) as i32,
            min_top: monitor_bounds.y + (pet_h * 0.45) as i32,
            max_top: monitor_bounds.y + monitor_bounds.height - 40,
        }
    }

    pub(crate) fn accepts_window(self, rect: ScreenBounds, x: i32) -> bool {
        rect.width >= 180
            && rect.height >= 120
            && rect.y >= self.min_top
            && rect.y < self.max_top
            && x >= rect.x + 16
            && x <= rect.x + rect.width - 16
    }

    pub(crate) fn is_direct_match(self, rect: ScreenBounds, y: i32) -> bool {
        y >= rect.y - self.above_margin && y <= rect.y + self.below_margin
    }
}

/// Scans front-to-back window candidates and selects the best perch target near `(x, y)`.
#[cfg(any(target_os = "linux", target_os = "windows", test))]
pub(crate) fn find_perch_candidate<Id, I>(
    windows: I,
    x: i32,
    y: i32,
    pet_height: u32,
    monitor_bounds: ScreenBounds,
    require_monitor_intersect: bool,
) -> Option<(Id, ScreenBounds)>
where
    I: IntoIterator<Item = (Id, ScreenBounds)>,
{
    let band = PerchBand::for_pet(pet_height, monitor_bounds);
    let mut fallback_below: Option<(Id, ScreenBounds, i32)> = None;

    for (id, rect) in windows {
        if require_monitor_intersect && !rect.intersects(monitor_bounds) {
            continue;
        }
        if !band.accepts_window(rect, x) {
            continue;
        }
        if band.is_direct_match(rect, y) {
            return Some((id, rect));
        }
        if rect.y >= y - 16 {
            let dist = rect.y - y;
            if fallback_below.as_ref().map(|(_, _, d)| dist < *d).unwrap_or(true) {
                fallback_below = Some((id, rect, dist));
            }
        }
    }

    fallback_below.map(|(id, rect, _)| (id, rect))
}

/// Returns `true` when `covering` (a visible normal window stacked above `perch_win`)
/// occludes the character's perch spot on `perch_win`'s top edge or covers at least half
/// of `perch_win`'s area.
pub fn is_perch_occluded_by(
    perch_win: ScreenBounds,
    anchor: Option<WindowPerchAnchor>,
    covering: ScreenBounds,
) -> bool {
    if perch_win.width <= 0 || perch_win.height <= 0 || covering.width <= 0 || covering.height <= 0
    {
        return false;
    }

    let cov_left = covering.x;
    let cov_right = covering.x + covering.width;
    let cov_top = covering.y;
    let cov_bottom = covering.y + covering.height;

    // 1. Direct occlusion of the titlebar strip directly beneath the perched pet.
    if let Some(a) = anchor {
        let pet_w = (a.pet_width as i32).max(1);
        let margin = (pet_w / 6).clamp(4, 14).min(pet_w / 3);
        let strip_left = perch_win.x + a.offset_x + margin;
        let strip_right = (perch_win.x + a.offset_x + pet_w - margin).max(strip_left + 1);
        let strip_top = perch_win.y;
        let strip_bottom = perch_win.y + 24;

        if cov_left < strip_right
            && cov_right > strip_left
            && cov_top < strip_bottom
            && cov_bottom > strip_top
        {
            return true;
        }
    }

    // 2. Substantial occlusion (>= 50% area overlap) of the perched window itself.
    let ix0 = perch_win.x.max(cov_left);
    let iy0 = perch_win.y.max(cov_top);
    let ix1 = (perch_win.x + perch_win.width).min(cov_right);
    let iy1 = (perch_win.y + perch_win.height).min(cov_bottom);
    if ix1 > ix0 && iy1 > iy0 {
        let inter_area = (ix1 - ix0) as i64 * (iy1 - iy0) as i64;
        let perch_area = perch_win.width as i64 * perch_win.height as i64;
        if inter_area * 2 >= perch_area {
            return true;
        }
    }

    false
}

#[derive(Debug, Error)]
pub enum PlatformError {
    #[error("No suitable display backend available: {0}")]
    NoBackend(String),
    #[error("Wayland backend error: {0}")]
    Wayland(String),
    #[error("X11 backend error: {0}")]
    X11(String),
    #[error("Windows backend error: {0}")]
    Windows(String),
}

pub struct WindowConfig {
    pub width: u32,
    pub height: u32,
    pub preferred_backend: Option<BackendKind>,
    pub preferred_monitor: Option<String>,
    pub icon_rgba_premultiplied: Option<(u32, u32, Vec<u8>)>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct WindowBridgeInfo {
    /// Short identifier of the active compositor/desktop integration bridge
    /// (e.g. `"hyprland"`, `"niri"`, `"sway"`, `"kwin"`, `"wlr-foreign-toplevel"`,
    /// `"gnome-helper"`, `"x11-ewmh"`, `"win32"`), or `None` when none is active.
    pub name: Option<String>,
    pub window_geometry: bool,
    pub fullscreen_detection: bool,
    pub global_cursor: bool,
    pub overview_detection: bool,
}

/// Platform-agnostic interface for the small transparent desktop pet window.
pub trait PetWindow {
    fn backend_kind(&self) -> BackendKind;
    fn gnome_helper_active(&self) -> bool {
        false
    }
    /// Reports the active compositor/desktop integration bridge and its supported capabilities.
    fn bridge_info(&self) -> WindowBridgeInfo {
        WindowBridgeInfo::default()
    }
    fn screen_bounds(&self) -> ScreenBounds;
    /// Returns all currently connected monitors with primary monitor metadata.
    fn monitors(&self) -> Vec<MonitorInfo> {
        let b = self.screen_bounds();
        vec![MonitorInfo {
            id: "default".into(),
            name: format!("{}×{}", b.width, b.height),
            bounds: b,
            is_primary: true,
            scale_factor: 1,
        }]
    }
    /// Returns the ID of the monitor the pet window is currently bound to / located on.
    fn active_monitor_id(&self) -> Option<String> {
        None
    }
    /// Updates the preferred target monitor (`None` selects the primary monitor).
    /// Returns `true` if the active monitor or screen bounds changed.
    fn set_preferred_monitor(&mut self, _monitor_id: Option<&str>) -> bool {
        false
    }
    /// Switches the active monitor to whichever monitor contains the global point `(global_x, global_y)`.
    /// Returns `true` if the active monitor changed.
    fn focus_monitor_at(&mut self, _global_x: f32, _global_y: f32) -> bool {
        false
    }
    /// Returns `true` when the backend places the pet window in a unified global desktop
    /// coordinate space and can cross monitor edges mid-drag without recreating surfaces.
    fn can_drag_across_monitors_live(&self) -> bool {
        false
    }
    fn set_position(&mut self, x: i32, y: i32);
    fn resize(&mut self, _width: u32, _height: u32) {}
    /// Returns `true` when the backend/compositor is ready for a new rendered frame.
    /// Backends with frame-callback pacing (e.g. Wayland `wl_surface::frame`) return `false`
    /// while waiting for the previous commit to be presented (including when occluded/locked).
    fn ready_to_present(&self) -> bool {
        true
    }
    /// Scale factor (integer or fractional, e.g. `1.25`, `1.5`, `2.0`) recommended for
    /// rendering sharp HiDPI content into the main pet window surface.
    fn window_scale_factor(&self) -> f32 {
        1.0
    }
    /// Presents an RGBA8 premultiplied pixel buffer and updates the click-through input mask.
    /// `logical_width` and `logical_height` are surface-local logical pixels; the buffer itself
    /// must contain `buffer_width * buffer_height * 4` bytes, and `input_rects` are specified
    /// in logical surface coordinates.
    fn present(
        &mut self,
        logical_width: u32,
        logical_height: u32,
        buffer_width: u32,
        buffer_height: u32,
        rgba_premultiplied: &[u8],
        input_rects: &[InputRect],
    );
    fn poll_events(&mut self) -> Vec<PlatformEvent>;
    fn global_cursor_position(&mut self) -> Option<(f32, f32)> {
        None
    }
    /// Returns `true` when another application currently owns a fullscreen window.
    fn is_fullscreen_active(&mut self) -> bool {
        false
    }
    /// Returns the frame rectangle of the currently focused (or latched) normal desktop window.
    fn active_window_rect(&mut self) -> Option<ScreenBounds> {
        None
    }
    /// Finds the topmost normal visible desktop window near the pet's bottom-center `(x, y)`
    /// for drag-and-drop latching onto any visible window (including unfocused ones).
    fn perch_window_near(
        &mut self,
        _x: i32,
        _y: i32,
        _pet_width: u32,
        _pet_height: u32,
    ) -> Option<ScreenBounds> {
        self.active_window_rect()
    }
    /// Anchors the pet window to the active desktop window at the given relative offset so
    /// compositor-level backends (such as the GNOME Shell helper) can move it synchronously
    /// in the same compositor frame. Pass `None` to release the anchor.
    fn set_window_perch_anchor(&mut self, _anchor: Option<WindowPerchAnchor>) {}
    /// Positions (or hides when `None`) a tiny click-through glowing red laser dot overlay
    /// centered at global desktop coordinates `(global_x, global_y)`.
    fn set_laser_overlay(&mut self, _pos: Option<(i32, i32)>) {}
    /// Returns `true` when the backend is actively rendering the global laser dot overlay.
    fn has_laser_overlay(&self) -> bool {
        false
    }
    /// Opens a native borderless transparent popup anchored to the pet window.
    /// Returns `true` if the backend supports native popups and initiated creation.
    fn open_popup(&mut self, _config: PopupConfig) -> bool {
        false
    }
    /// Closes the active native popup, if any.
    fn close_popup(&mut self) {}
    /// Returns `true` when a native popup is currently open.
    fn is_popup_open(&self) -> bool {
        false
    }
    /// Returns `true` when the popup is configured and ready to receive a rendered frame.
    fn popup_ready_to_present(&self) -> bool {
        false
    }
    /// Scale factor (integer or fractional, e.g. `1.25`, `1.5`, `2.0`) recommended for
    /// rendering sharp HiDPI popup content.
    fn popup_scale_factor(&self) -> f32 {
        1.0
    }
    /// Presents a premultiplied RGBA8 buffer to the active native popup.
    /// `logical_width` and `logical_height` are logical surface pixels; the buffer itself
    /// must contain `buffer_width * buffer_height * 4` bytes.
    fn present_popup(
        &mut self,
        _logical_width: u32,
        _logical_height: u32,
        _buffer_width: u32,
        _buffer_height: u32,
        _rgba_premultiplied: &[u8],
    ) {
    }
}

/// Creates the best matching desktop pet window backend for the current environment.
pub fn create_pet_window(config: WindowConfig) -> Result<Box<dyn PetWindow>, PlatformError> {
    let preferred = config.preferred_backend.or_else(|| {
        std::env::var("WHISKERS_BACKEND")
            .ok()
            .and_then(|v| BackendKind::parse_override(&v))
    });

    if matches!(preferred, Some(BackendKind::Headless)) {
        return Ok(Box::new(headless::HeadlessWindow::new(
            config.width,
            config.height,
        )));
    }

    #[cfg(target_os = "linux")]
    {
        match preferred {
            Some(BackendKind::X11) => {
                let win = x11::X11PetWindow::new(
                    config.width,
                    config.height,
                    config.preferred_monitor,
                    config.icon_rgba_premultiplied,
                )?;
                return Ok(Box::new(win));
            }
            Some(BackendKind::GnomeWayland) => {
                let win = wayland::WaylandPetWindow::new(
                    config.width,
                    config.height,
                    true,
                    config.preferred_monitor,
                    config.icon_rgba_premultiplied,
                )?;
                return Ok(Box::new(win));
            }
            Some(BackendKind::WaylandLayerShell) => {
                let win = wayland::WaylandPetWindow::new(
                    config.width,
                    config.height,
                    false,
                    config.preferred_monitor,
                    config.icon_rgba_premultiplied,
                )?;
                return Ok(Box::new(win));
            }
            Some(BackendKind::Windows) => {
                return Err(PlatformError::NoBackend(
                    "Windows backend is only available on Windows".into(),
                ));
            }
            None => {
                if std::env::var_os("WAYLAND_DISPLAY").is_some() {
                    let is_gnome = is_gnome_wayland_session();
                    match wayland::WaylandPetWindow::new(
                        config.width,
                        config.height,
                        is_gnome,
                        config.preferred_monitor.clone(),
                        config.icon_rgba_premultiplied.clone(),
                    ) {
                        Ok(win) => return Ok(Box::new(win)),
                        Err(err) => {
                            tracing::warn!(
                                "Wayland backend failed ({err}); falling back to X11 if available"
                            );
                        }
                    }
                }
                if std::env::var_os("DISPLAY").is_some() {
                    let win = x11::X11PetWindow::new(
                        config.width,
                        config.height,
                        config.preferred_monitor,
                        config.icon_rgba_premultiplied,
                    )?;
                    return Ok(Box::new(win));
                }
                Err(PlatformError::NoBackend(
                    "Neither WAYLAND_DISPLAY nor DISPLAY is set (use --backend headless for tests)"
                        .into(),
                ))
            }
            Some(BackendKind::Headless) => unreachable!(),
        }
    }

    #[cfg(target_os = "windows")]
    {
        let win = windows::WindowsPetWindow::new(
            config.width,
            config.height,
            config.preferred_monitor,
        )?;
        Ok(Box::new(win))
    }

    #[cfg(not(any(target_os = "linux", target_os = "windows")))]
    {
        Err(PlatformError::NoBackend("Unsupported operating system".into()))
    }
}

/// Returns `true` when the given Linux session environment variables indicate GNOME on Wayland.
#[cfg(any(target_os = "linux", test))]
fn is_gnome_wayland_env(
    wayland_display: Option<&str>,
    session_type: Option<&str>,
    current_desktop: Option<&str>,
    desktop_session: Option<&str>,
) -> bool {
    let is_wayland = match session_type.map(str::trim).filter(|s| !s.is_empty()) {
        Some(st) if st.eq_ignore_ascii_case("wayland") => true,
        Some(st) if st.eq_ignore_ascii_case("x11") => false,
        _ => wayland_display.is_some_and(|v| !v.trim().is_empty()),
    };
    if !is_wayland {
        return false;
    }

    if let Some(desktop) = current_desktop.map(str::trim).filter(|s| !s.is_empty()) {
        let mut has_gnome = false;
        for part in desktop.split(':').map(str::trim) {
            if part.eq_ignore_ascii_case("budgie")
                || part.eq_ignore_ascii_case("phosh")
                || part.eq_ignore_ascii_case("gnome-flashback")
            {
                return false;
            }
            if part.eq_ignore_ascii_case("gnome")
                || part.to_ascii_uppercase().starts_with("GNOME-")
            {
                has_gnome = true;
            }
        }
        return has_gnome;
    }

    desktop_session
        .map(str::trim)
        .is_some_and(|s| s.to_ascii_lowercase().contains("gnome"))
}

/// Returns `true` when the current desktop session is GNOME on Wayland.
pub fn is_gnome_wayland_session() -> bool {
    #[cfg(target_os = "linux")]
    {
        let wayland_display = std::env::var("WAYLAND_DISPLAY").ok();
        let session_type = std::env::var("XDG_SESSION_TYPE").ok();
        let current_desktop = std::env::var("XDG_CURRENT_DESKTOP").ok();
        let desktop_session = std::env::var("DESKTOP_SESSION").ok();
        is_gnome_wayland_env(
            wayland_display.as_deref(),
            session_type.as_deref(),
            current_desktop.as_deref(),
            desktop_session.as_deref(),
        )
    }
    #[cfg(not(target_os = "linux"))]
    {
        false
    }
}

/// Resolves a companion binary (`whiskers-pet` or `whiskers-ui`) next to the current executable,
/// falling back to the binary name on `PATH`.
pub fn resolve_sibling_binary(name: &str) -> std::path::PathBuf {
    #[cfg(windows)]
    let bin_name = format!("{name}.exe");
    #[cfg(not(windows))]
    let bin_name = name.to_string();

    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            let candidate = dir.join(&bin_name);
            if candidate.exists() {
                return candidate;
            }
        }
    }
    std::path::PathBuf::from(bin_name)
}

#[cfg(test)]
mod tests;
