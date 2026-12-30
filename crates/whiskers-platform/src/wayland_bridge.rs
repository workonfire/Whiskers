use std::sync::Arc;

use whiskers_core::ScreenBounds;

use crate::{WindowPerchAnchor, is_perch_occluded_by};

/// Feature capabilities reported by a Wayland compositor desktop bridge.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct BridgeCapabilities {
    /// Can report visible normal window rectangles in desktop coordinates (enables window perching).
    pub window_geometry: bool,
    /// Can detect fullscreen windows (enables fullscreen auto-hide).
    pub fullscreen_detection: bool,
    /// Can report global desktop cursor coordinates (enables gaze tracking and global laser).
    pub global_cursor: bool,
    /// Can report compositor overview/expose mode (e.g. Niri Overview).
    pub overview_detection: bool,
}

/// Geometry and state of a single normal visible desktop window.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DesktopWindowInfo {
    pub id: String,
    pub bounds: ScreenBounds,
    pub active: bool,
    pub fullscreen: bool,
}

/// Point-in-time snapshot of desktop windows and compositor state on the active workspace(s).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct DesktopSnapshot {
    /// Normal visible windows on the current workspace/desktop, ordered front-to-back (topmost first).
    pub windows: Vec<DesktopWindowInfo>,
    /// Bounds of fullscreen windows currently active on the current workspace/desktop.
    pub fullscreen_rects: Vec<ScreenBounds>,
    /// Fallback fullscreen indicator for compositors that can detect fullscreen state without geometry.
    pub fullscreen_active_any: bool,
    /// Whether the compositor is currently displaying an overview/expose UI.
    pub overview_active: bool,
    /// Optional authoritative primary/focused output connector name reported by the compositor.
    pub primary_output: Option<String>,
}

/// Compositor-specific bridge supplying window geometry, fullscreen/overview state, and optional
/// global cursor coordinates for Wayland `layer-shell` sessions.
pub trait WaylandDesktopBridge {
    /// Short identifier of the active compositor bridge (e.g. `"kwin"`, `"hyprland"`, `"niri"`).
    fn name(&self) -> &'static str;

    /// Feature capabilities supported by this compositor bridge.
    fn capabilities(&self) -> BridgeCapabilities;

    /// Returns the latest desktop state snapshot in O(1) via shared `Arc`.
    fn desktop_snapshot(&mut self) -> Arc<DesktopSnapshot>;

    /// Returns the latest global desktop cursor position `(x, y)` in logical coordinates, if supported.
    fn cursor_position(&mut self) -> Option<(f32, f32)> {
        None
    }
}

/// Shared compositor-agnostic window perching, latching, occlusion, and fullscreen tracker.
#[derive(Debug, Default)]
pub struct WindowPerchTracker {
    candidate_perch_window: Option<(String, ScreenBounds)>,
    latched_window_id: Option<String>,
    latched_anchor: Option<WindowPerchAnchor>,
}

impl WindowPerchTracker {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn is_fullscreen_active(
        &self,
        snapshot: &DesktopSnapshot,
        monitor_bounds: ScreenBounds,
    ) -> bool {
        snapshot.overview_active
            || snapshot.fullscreen_active_any
            || snapshot
                .fullscreen_rects
                .iter()
                .any(|r| r.intersects(monitor_bounds))
    }

    pub fn active_window_rect(&mut self, snapshot: &DesktopSnapshot) -> Option<ScreenBounds> {
        if let Some(latched_id) = self.latched_window_id.as_deref() {
            if let Some((idx, win)) = snapshot
                .windows
                .iter()
                .enumerate()
                .find(|(_, w)| w.id == latched_id && !w.fullscreen)
            {
                // `snapshot.windows` is ordered front-to-back: any window in `..idx` is stacked above `win`.
                let occluded = snapshot.windows[..idx].iter().any(|above| {
                    is_perch_occluded_by(win.bounds, self.latched_anchor, above.bounds)
                });
                if occluded {
                    self.clear_latch();
                    return None;
                }
                return Some(win.bounds);
            }
            // The perched window disappeared (minimized/closed/fullscreened/moved workspace):
            // return None once so the pet cleanly hops off instead of teleporting to another window.
            self.clear_latch();
            return None;
        }

        snapshot
            .windows
            .iter()
            .find(|w| w.active && !w.fullscreen)
            .map(|w| w.bounds)
    }

    pub fn find_perch_window_at(
        &mut self,
        snapshot: &DesktopSnapshot,
        x: i32,
        y: i32,
        _pet_width: u32,
        pet_height: u32,
        monitor_bounds: ScreenBounds,
    ) -> Option<ScreenBounds> {
        // `windows` is already ordered front-to-back (topmost visible window first).
        let candidates = snapshot
            .windows
            .iter()
            .filter(|w| !w.fullscreen)
            .map(|w| (w.id.clone(), w.bounds));

        if let Some((id, rect)) =
            crate::find_perch_candidate(candidates, x, y, pet_height, monitor_bounds, true)
        {
            self.candidate_perch_window = Some((id, rect));
            return Some(rect);
        }

        self.candidate_perch_window = None;
        self.active_window_rect(snapshot)
    }

    pub fn set_window_perch_anchor(
        &mut self,
        snapshot: &DesktopSnapshot,
        anchor: Option<WindowPerchAnchor>,
    ) {
        let Some(anchor) = anchor else {
            self.clear_latch();
            return;
        };
        self.latched_anchor = Some(anchor);
        if let Some(existing_id) = self.latched_window_id.as_deref()
            && snapshot
                .windows
                .iter()
                .any(|w| w.id == existing_id && !w.fullscreen)
        {
            return;
        }
        self.latch_window(snapshot, anchor.target_rect);
    }

    fn latch_window(&mut self, snapshot: &DesktopSnapshot, target: ScreenBounds) {
        if let Some((id, rect)) = &self.candidate_perch_window
            && crate::rects_nearly_equal(*rect, target)
        {
            self.latched_window_id = Some(id.clone());
            return;
        }
        if let Some(win) = snapshot
            .windows
            .iter()
            .find(|w| !w.fullscreen && crate::rects_nearly_equal(w.bounds, target))
        {
            self.latched_window_id = Some(win.id.clone());
            return;
        }
        if let Some(active) = snapshot.windows.iter().find(|w| w.active && !w.fullscreen) {
            self.latched_window_id = Some(active.id.clone());
        }
    }

    fn clear_latch(&mut self) {
        self.latched_window_id = None;
        self.latched_anchor = None;
    }

    #[cfg(test)]
    pub(crate) fn latched_window_id(&self) -> Option<&str> {
        self.latched_window_id.as_deref()
    }

    #[cfg(test)]
    pub(crate) fn latched_anchor(&self) -> Option<WindowPerchAnchor> {
        self.latched_anchor
    }
}

/// Combines an active [`WaylandDesktopBridge`] implementation with a [`WindowPerchTracker`].
pub struct WaylandBridgeHost {
    bridge: Box<dyn WaylandDesktopBridge>,
    tracker: WindowPerchTracker,
}

impl WaylandBridgeHost {
    pub fn new(bridge: Box<dyn WaylandDesktopBridge>) -> Self {
        Self {
            bridge,
            tracker: WindowPerchTracker::new(),
        }
    }

    /// Probes available Wayland compositor bridges for the current session in priority order.
    pub fn try_detect() -> Option<Self> {
        if let Some(hyprland) = crate::hyprland::HyprlandBridge::try_connect() {
            return Some(Self::new(Box::new(hyprland)));
        }
        if let Some(niri) = crate::niri::NiriBridge::try_connect() {
            return Some(Self::new(Box::new(niri)));
        }
        if let Some(sway) = crate::sway::SwayBridge::try_connect() {
            return Some(Self::new(Box::new(sway)));
        }
        if let Some(kwin) = crate::kwin_dbus::KWinHelperClient::try_connect() {
            return Some(Self::new(Box::new(kwin)));
        }
        None
    }

    pub fn name(&self) -> &'static str {
        self.bridge.name()
    }

    pub fn capabilities(&self) -> BridgeCapabilities {
        self.bridge.capabilities()
    }

    pub fn cursor_position(&mut self) -> Option<(f32, f32)> {
        self.bridge.cursor_position()
    }

    pub fn primary_output(&mut self) -> Option<String> {
        self.bridge.desktop_snapshot().primary_output.clone()
    }

    pub fn is_fullscreen_active(&mut self, monitor_bounds: ScreenBounds) -> bool {
        let snapshot = self.bridge.desktop_snapshot();
        self.tracker.is_fullscreen_active(&snapshot, monitor_bounds)
    }

    pub fn active_window_rect(&mut self) -> Option<ScreenBounds> {
        let snapshot = self.bridge.desktop_snapshot();
        self.tracker.active_window_rect(&snapshot)
    }

    pub fn find_perch_window_at(
        &mut self,
        x: i32,
        y: i32,
        pet_width: u32,
        pet_height: u32,
        monitor_bounds: ScreenBounds,
    ) -> Option<ScreenBounds> {
        let snapshot = self.bridge.desktop_snapshot();
        self.tracker
            .find_perch_window_at(&snapshot, x, y, pet_width, pet_height, monitor_bounds)
    }

    pub fn set_window_perch_anchor(&mut self, anchor: Option<WindowPerchAnchor>) {
        let snapshot = self.bridge.desktop_snapshot();
        self.tracker.set_window_perch_anchor(&snapshot, anchor);
    }
}

#[cfg(test)]
mod tests;
