#![cfg(target_os = "windows")]

mod monitors;
mod overlays;
mod window_query;
mod wnd_proc;

use ::windows::Win32::Foundation::{HWND, POINT};
use ::windows::Win32::System::LibraryLoader::GetModuleHandleW;
use ::windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DestroyWindow, DispatchMessageW, GetCursorPos, MSG, PM_REMOVE, PeekMessageW,
    RegisterClassW, SW_SHOWNOACTIVATE, SWP_NOACTIVATE, SWP_NOSIZE, SWP_NOZORDER, SetWindowPos,
    ShowWindow, TranslateMessage, WNDCLASSW, WS_EX_LAYERED, WS_EX_TOOLWINDOW, WS_EX_TOPMOST,
    WS_POPUP,
};
use ::windows::core::PCWSTR;
use whiskers_core::{MonitorInfo, ScreenBounds, monitor_at_point, select_monitor};

use crate::{
    BackendKind, InputRect, PetWindow, PlatformError, PlatformEvent, PopupConfig, WindowPerchAnchor,
};

use self::monitors::{enumerate_monitors, query_work_area};
use self::overlays::{ActiveWinLaser, ActiveWinPopup, upload_layered_window};
use self::wnd_proc::{DISPLAY_CHANGED, MAIN_PET_HWND, PENDING_EVENTS, wnd_proc};

pub struct WindowsPetWindow {
    hwnd: HWND,
    width: u32,
    height: u32,
    position: (i32, i32),
    bounds: ScreenBounds,
    monitors: Vec<MonitorInfo>,
    preferred_monitor: Option<String>,
    session_monitor_override: Option<String>,
    active_monitor_id: Option<String>,
    popup: Option<ActiveWinPopup>,
    laser: Option<ActiveWinLaser>,
    last_active_hwnd: Option<HWND>,
    candidate_perch_hwnd: Option<(HWND, ScreenBounds)>,
    latched_hwnd: Option<HWND>,
    latched_anchor: Option<WindowPerchAnchor>,
}

impl WindowsPetWindow {
    pub fn new(
        width: u32,
        height: u32,
        preferred_monitor: Option<String>,
    ) -> Result<Self, PlatformError> {
        let class_name: Vec<u16> = "WhiskersPetWindowClass\0".encode_utf16().collect();
        let title: Vec<u16> = "whiskers-pet\0".encode_utf16().collect();

        let hinstance = unsafe { GetModuleHandleW(None) }
            .map_err(|e| PlatformError::Windows(e.to_string()))?;

        let wc = WNDCLASSW {
            lpfnWndProc: Some(wnd_proc),
            hInstance: hinstance.into(),
            lpszClassName: PCWSTR(class_name.as_ptr()),
            ..Default::default()
        };
        unsafe {
            RegisterClassW(&wc);
        }

        let monitors = enumerate_monitors();
        let selected = select_monitor(&monitors, preferred_monitor.as_deref());
        let bounds = selected.map(|m| m.bounds).unwrap_or_else(query_work_area);
        let active_monitor_id = selected.map(|m| m.id.clone());
        let init_x = bounds.x + 100;
        let init_y = bounds.y + 100;

        let hwnd = unsafe {
            CreateWindowExW(
                WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_LAYERED,
                PCWSTR(class_name.as_ptr()),
                PCWSTR(title.as_ptr()),
                WS_POPUP,
                init_x,
                init_y,
                width as i32,
                height as i32,
                None,
                None,
                hinstance,
                None,
            )
        }
        .map_err(|e| PlatformError::Windows(e.to_string()))?;

        MAIN_PET_HWND.with(|slot| *slot.borrow_mut() = Some(hwnd));

        unsafe {
            let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE);
        }

        Ok(Self {
            hwnd,
            width,
            height,
            position: (init_x, init_y),
            bounds,
            monitors,
            preferred_monitor,
            session_monitor_override: None,
            active_monitor_id,
            popup: None,
            laser: None,
            last_active_hwnd: None,
            candidate_perch_hwnd: None,
            latched_hwnd: None,
            latched_anchor: None,
        })
    }

    fn effective_target_monitor_id(&self) -> Option<&str> {
        self.session_monitor_override
            .as_deref()
            .or(self.preferred_monitor.as_deref())
    }

    fn refresh_monitors(&mut self) -> bool {
        self.monitors = enumerate_monitors();
        let Some(target) =
            select_monitor(&self.monitors, self.effective_target_monitor_id()).cloned()
        else {
            return false;
        };
        let changed = self.active_monitor_id.as_deref() != Some(target.id.as_str())
            || self.bounds != target.bounds;
        self.active_monitor_id = Some(target.id);
        self.bounds = target.bounds;
        changed
    }

    fn is_own_hwnd(&self, hwnd: HWND) -> bool {
        hwnd == self.hwnd
            || self.popup.as_ref().map(|p| p.hwnd == hwnd).unwrap_or(false)
            || self.laser.as_ref().map(|l| l.hwnd == hwnd).unwrap_or(false)
    }
}

impl Drop for WindowsPetWindow {
    fn drop(&mut self) {
        self.destroy_popup_inner();
        self.destroy_laser_inner();
        MAIN_PET_HWND.with(|slot| {
            if *slot.borrow() == Some(self.hwnd) {
                *slot.borrow_mut() = None;
            }
        });
        unsafe {
            let _ = DestroyWindow(self.hwnd);
        }
    }
}

impl PetWindow for WindowsPetWindow {
    fn backend_kind(&self) -> BackendKind {
        BackendKind::Windows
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
        self.refresh_monitors()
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
        if self.position == (x, y) {
            return;
        }
        self.position = (x, y);
        unsafe {
            let _ = SetWindowPos(
                self.hwnd,
                None,
                x,
                y,
                0,
                0,
                SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE,
            );
        }
    }

    fn present(
        &mut self,
        _logical_width: u32,
        _logical_height: u32,
        buffer_width: u32,
        buffer_height: u32,
        rgba_premultiplied: &[u8],
        _input_rects: &[InputRect],
    ) {
        // Layered per-pixel alpha windows automatically pass clicks through alpha=0 pixels.
        upload_layered_window(
            self.hwnd,
            self.position,
            buffer_width,
            buffer_height,
            rgba_premultiplied,
            true,
        );
        self.width = buffer_width;
        self.height = buffer_height;
    }

    fn poll_events(&mut self) -> Vec<PlatformEvent> {
        unsafe {
            let mut msg = MSG::default();
            while PeekMessageW(&mut msg, None, 0, 0, PM_REMOVE).as_bool() {
                let _ = TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
        }
        let mut events = PENDING_EVENTS.with(|q| std::mem::take(&mut *q.borrow_mut()));
        if DISPLAY_CHANGED.with(|f| f.replace(false)) && self.refresh_monitors() {
            events.push(PlatformEvent::ScreenChanged(self.bounds));
        }
        if events.iter().any(|e| matches!(e, PlatformEvent::PopupClosed)) {
            self.destroy_popup_inner();
        }
        events
    }

    fn global_cursor_position(&mut self) -> Option<(f32, f32)> {
        let mut pt = POINT::default();
        unsafe { GetCursorPos(&mut pt).ok()? };
        Some((pt.x as f32, pt.y as f32))
    }

    fn is_fullscreen_active(&mut self) -> bool {
        self.is_fullscreen_active_impl()
    }

    fn active_window_rect(&mut self) -> Option<ScreenBounds> {
        self.active_window_rect_impl()
    }

    fn perch_window_near(
        &mut self,
        x: i32,
        y: i32,
        _pet_width: u32,
        pet_height: u32,
    ) -> Option<ScreenBounds> {
        self.perch_window_near_impl(x, y, pet_height)
    }

    fn set_window_perch_anchor(&mut self, anchor: Option<WindowPerchAnchor>) {
        self.set_window_perch_anchor_impl(anchor);
    }

    fn open_popup(&mut self, config: PopupConfig) -> bool {
        self.open_popup_impl(config)
    }

    fn set_laser_overlay(&mut self, pos: Option<(i32, i32)>) {
        self.set_laser_overlay_impl(pos);
    }

    fn has_laser_overlay(&self) -> bool {
        self.laser.is_some()
    }

    fn close_popup(&mut self) {
        self.destroy_popup_inner();
    }

    fn is_popup_open(&self) -> bool {
        self.popup.is_some()
    }

    fn popup_ready_to_present(&self) -> bool {
        self.popup.is_some()
    }

    fn present_popup(
        &mut self,
        _logical_width: u32,
        _logical_height: u32,
        buffer_width: u32,
        buffer_height: u32,
        rgba_premultiplied: &[u8],
    ) {
        self.present_popup_impl(buffer_width, buffer_height, rgba_premultiplied);
    }
}
