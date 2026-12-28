use whiskers_core::{MonitorInfo, ScreenBounds, monitor_at_point, select_monitor};

use crate::{BackendKind, InputRect, PetWindow, PlatformEvent, PopupConfig};

/// Off-screen backend used for automated tests and CI smoke checks.
pub struct HeadlessWindow {
    pub width: u32,
    pub height: u32,
    pub position: (i32, i32),
    pub bounds: ScreenBounds,
    pub monitors: Vec<MonitorInfo>,
    pub preferred_monitor: Option<String>,
    pub session_monitor_override: Option<String>,
    pub active_monitor_id: Option<String>,
    pub presented_frames: u64,
    pub last_input_rects: Vec<InputRect>,
    pub queued_events: Vec<PlatformEvent>,
    pub popup_open: bool,
    pub popup_config: Option<PopupConfig>,
    pub popup_presented_frames: u64,
    pub laser_overlay: Option<(i32, i32)>,
}

impl HeadlessWindow {
    pub fn new(width: u32, height: u32) -> Self {
        let default_bounds = ScreenBounds::new(0, 0, 1920, 1080);
        Self::with_monitors(
            width,
            height,
            vec![MonitorInfo {
                id: "headless-1".into(),
                name: "Headless 1 (1920×1080)".into(),
                bounds: default_bounds,
                is_primary: true,
                scale_factor: 1,
            }],
            None,
        )
    }

    pub fn with_monitors(
        width: u32,
        height: u32,
        monitors: Vec<MonitorInfo>,
        preferred_monitor: Option<String>,
    ) -> Self {
        let selected = select_monitor(&monitors, preferred_monitor.as_deref());
        let bounds = selected
            .map(|m| m.bounds)
            .unwrap_or_else(|| ScreenBounds::new(0, 0, 1920, 1080));
        let active_monitor_id = selected.map(|m| m.id.clone());
        Self {
            width,
            height,
            position: (bounds.x, bounds.y),
            bounds,
            monitors,
            preferred_monitor,
            session_monitor_override: None,
            active_monitor_id,
            presented_frames: 0,
            last_input_rects: Vec::new(),
            queued_events: Vec::new(),
            popup_open: false,
            popup_config: None,
            popup_presented_frames: 0,
            laser_overlay: None,
        }
    }
}

impl PetWindow for HeadlessWindow {
    fn backend_kind(&self) -> BackendKind {
        BackendKind::Headless
    }

    fn screen_bounds(&self) -> ScreenBounds {
        self.bounds
    }

    fn monitors(&self) -> Vec<MonitorInfo> {
        self.monitors.clone()
    }

    fn active_monitor_id(&self) -> Option<String> {
        self.active_monitor_id.clone()
    }

    fn set_preferred_monitor(&mut self, monitor_id: Option<&str>) -> bool {
        self.preferred_monitor = monitor_id.and_then(|raw| {
            let trimmed = raw.trim();
            if trimmed.is_empty()
                || trimmed.eq_ignore_ascii_case("primary")
                || trimmed.eq_ignore_ascii_case("auto")
            {
                None
            } else {
                Some(trimmed.to_string())
            }
        });
        self.session_monitor_override = None;
        let Some(target) =
            select_monitor(&self.monitors, self.preferred_monitor.as_deref()).cloned()
        else {
            return false;
        };
        let changed = self.active_monitor_id.as_deref() != Some(target.id.as_str())
            || self.bounds != target.bounds;
        self.active_monitor_id = Some(target.id);
        self.bounds = target.bounds;
        changed
    }

    fn focus_monitor_at(&mut self, global_x: f32, global_y: f32) -> bool {
        let Some(target) = monitor_at_point(&self.monitors, global_x, global_y).cloned() else {
            return false;
        };
        if self.active_monitor_id.as_deref() == Some(target.id.as_str())
            && self.bounds == target.bounds
        {
            return false;
        }
        self.session_monitor_override = Some(target.id);
        self.active_monitor_id = self.session_monitor_override.clone();
        self.bounds = target.bounds;
        true
    }

    fn can_drag_across_monitors_live(&self) -> bool {
        self.monitors.len() > 1
    }

    fn set_position(&mut self, x: i32, y: i32) {
        self.position = (x, y);
    }

    fn present(
        &mut self,
        logical_width: u32,
        logical_height: u32,
        buffer_width: u32,
        buffer_height: u32,
        rgba_premultiplied: &[u8],
        input_rects: &[InputRect],
    ) {
        debug_assert_eq!(
            rgba_premultiplied.len(),
            (buffer_width * buffer_height * 4) as usize
        );
        self.width = logical_width;
        self.height = logical_height;
        self.presented_frames += 1;
        self.last_input_rects.clear();
        self.last_input_rects.extend_from_slice(input_rects);
    }

    fn poll_events(&mut self) -> Vec<PlatformEvent> {
        std::mem::take(&mut self.queued_events)
    }

    fn set_laser_overlay(&mut self, pos: Option<(i32, i32)>) {
        self.laser_overlay = pos;
    }

    fn has_laser_overlay(&self) -> bool {
        self.laser_overlay.is_some()
    }

    fn open_popup(&mut self, config: PopupConfig) -> bool {
        self.popup_open = true;
        self.popup_config = Some(config);
        let rel_x = config.anchor_x + config.anchor_width / 2 - (config.width as i32) / 2;
        let rel_y = config.anchor_y - config.height as i32;
        self.queued_events.push(PlatformEvent::PopupConfigured {
            x: rel_x,
            y: rel_y,
            width: config.width,
            height: config.height,
        });
        true
    }

    fn close_popup(&mut self) {
        self.popup_open = false;
        self.popup_config = None;
    }

    fn is_popup_open(&self) -> bool {
        self.popup_open
    }

    fn popup_ready_to_present(&self) -> bool {
        self.popup_open
    }

    fn present_popup(
        &mut self,
        _logical_width: u32,
        _logical_height: u32,
        buffer_width: u32,
        buffer_height: u32,
        rgba_premultiplied: &[u8],
    ) {
        debug_assert_eq!(
            rgba_premultiplied.len(),
            (buffer_width * buffer_height * 4) as usize
        );
        self.popup_presented_frames += 1;
    }
}

#[cfg(test)]
mod tests;
