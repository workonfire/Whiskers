use ::windows::Win32::Foundation::{BOOL, HWND, LPARAM, RECT};
use ::windows::Win32::Graphics::Gdi::{
    GetMonitorInfoW, MONITOR_DEFAULTTONEAREST, MONITORINFO, MonitorFromWindow,
};
use ::windows::Win32::UI::WindowsAndMessaging::{
    EnumWindows, GWL_EXSTYLE, GWL_STYLE, GetClassNameW, GetDesktopWindow, GetForegroundWindow,
    GetShellWindow, GetWindowLongW, GetWindowRect, IsIconic, IsWindow, IsWindowVisible, IsZoomed,
    WS_CAPTION, WS_CHILD, WS_EX_TOOLWINDOW,
};
use whiskers_core::ScreenBounds;

use crate::{WindowPerchAnchor, is_perch_occluded_by};

use super::WindowsPetWindow;

fn is_shell_or_desktop_window(hwnd: HWND) -> bool {
    unsafe {
        if hwnd == GetDesktopWindow() || hwnd == GetShellWindow() {
            return true;
        }
        let mut buf = [0u16; 64];
        let len = GetClassNameW(hwnd, &mut buf);
        if len <= 0 {
            return false;
        }
        let class_name = String::from_utf16_lossy(&buf[..len as usize]);
        matches!(
            class_name.as_str(),
            "Progman"
                | "WorkerW"
                | "Shell_TrayWnd"
                | "Shell_SecondaryTrayWnd"
                | "MultitaskingViewFrame"
                | "TaskListThumbnailWnd"
                | "NotifyIconOverflowWindow"
                | "XamlExplorerHostIslandWindow"
        )
    }
}

impl WindowsPetWindow {
    fn is_latched_hwnd_occluded(&self, latched: HWND, latched_rect: ScreenBounds) -> bool {
        struct OccludeCtx {
            pet_hwnd: HWND,
            popup_hwnd: Option<HWND>,
            laser_hwnd: Option<HWND>,
            latched: HWND,
            latched_rect: ScreenBounds,
            anchor: Option<WindowPerchAnchor>,
            occluded: bool,
        }

        unsafe extern "system" fn enum_cb(hwnd: HWND, lparam: LPARAM) -> BOOL {
            let ctx = unsafe { &mut *(lparam.0 as *mut OccludeCtx) };
            if hwnd == ctx.latched {
                return BOOL(0); // Reached the latched window; stop Z-order walk.
            }
            if hwnd == ctx.pet_hwnd
                || ctx.popup_hwnd == Some(hwnd)
                || ctx.laser_hwnd == Some(hwnd)
            {
                return BOOL(1);
            }
            unsafe {
                if !IsWindowVisible(hwnd).as_bool()
                    || IsIconic(hwnd).as_bool()
                    || is_shell_or_desktop_window(hwnd)
                {
                    return BOOL(1);
                }
                let ex_style = GetWindowLongW(hwnd, GWL_EXSTYLE) as u32;
                if (ex_style & WS_EX_TOOLWINDOW.0) != 0 {
                    return BOOL(1);
                }
                let mut rect = RECT::default();
                if GetWindowRect(hwnd, &mut rect).is_err() {
                    return BOOL(1);
                }
                let w = rect.right - rect.left;
                let h = rect.bottom - rect.top;
                if w < 120 || h < 80 {
                    return BOOL(1);
                }
                let above = ScreenBounds::new(rect.left, rect.top, w, h);
                if is_perch_occluded_by(ctx.latched_rect, ctx.anchor, above) {
                    ctx.occluded = true;
                    return BOOL(0);
                }
            }
            BOOL(1)
        }

        let mut ctx = OccludeCtx {
            pet_hwnd: self.hwnd,
            popup_hwnd: self.popup.as_ref().map(|p| p.hwnd),
            laser_hwnd: self.laser.as_ref().map(|l| l.hwnd),
            latched,
            latched_rect,
            anchor: self.latched_anchor,
            occluded: false,
        };
        unsafe {
            let _ = EnumWindows(Some(enum_cb), LPARAM(&mut ctx as *mut OccludeCtx as isize));
        }
        ctx.occluded
    }

    fn query_hwnd_rect(&self, hwnd: HWND) -> Option<ScreenBounds> {
        if hwnd.0.is_null() || self.is_own_hwnd(hwnd) {
            return None;
        }
        unsafe {
            if !IsWindow(hwnd).as_bool()
                || !IsWindowVisible(hwnd).as_bool()
                || IsIconic(hwnd).as_bool()
                || is_shell_or_desktop_window(hwnd)
            {
                return None;
            }
            let mut rect = RECT::default();
            GetWindowRect(hwnd, &mut rect).ok()?;
            let w = rect.right - rect.left;
            let h = rect.bottom - rect.top;
            if w > 0 && h > 0 {
                Some(ScreenBounds::new(rect.left, rect.top, w, h))
            } else {
                None
            }
        }
    }

    pub(super) fn is_fullscreen_active_impl(&mut self) -> bool {
        let fg = unsafe { GetForegroundWindow() };
        if fg.0.is_null() || self.is_own_hwnd(fg) || is_shell_or_desktop_window(fg) {
            return false;
        }
        unsafe {
            if !IsWindowVisible(fg).as_bool() || IsIconic(fg).as_bool() {
                return false;
            }
            let style = GetWindowLongW(fg, GWL_STYLE) as u32;
            let ex_style = GetWindowLongW(fg, GWL_EXSTYLE) as u32;
            if (style & WS_CHILD.0) != 0 || (ex_style & WS_EX_TOOLWINDOW.0) != 0 {
                return false;
            }
            // Normal maximized desktop windows (even with an auto-hidden taskbar) keep WS_CAPTION
            // and should not be treated as fullscreen apps.
            if IsZoomed(fg).as_bool() && (style & WS_CAPTION.0) == WS_CAPTION.0 {
                return false;
            }
        }
        let mut rect = RECT::default();
        if unsafe { GetWindowRect(fg, &mut rect).is_err() } {
            return false;
        }
        unsafe {
            let hmon = MonitorFromWindow(fg, MONITOR_DEFAULTTONEAREST);
            let mut mi = MONITORINFO {
                cbSize: std::mem::size_of::<MONITORINFO>() as u32,
                ..Default::default()
            };
            if GetMonitorInfoW(hmon, &mut mi).as_bool() {
                let mon_bounds = ScreenBounds::new(
                    mi.rcMonitor.left,
                    mi.rcMonitor.top,
                    mi.rcMonitor.right - mi.rcMonitor.left,
                    mi.rcMonitor.bottom - mi.rcMonitor.top,
                );
                if !mon_bounds.intersects(self.bounds) {
                    return false;
                }
                return rect.left <= mi.rcMonitor.left
                    && rect.top <= mi.rcMonitor.top
                    && rect.right >= mi.rcMonitor.right
                    && rect.bottom >= mi.rcMonitor.bottom;
            }
        }
        false
    }

    pub(super) fn active_window_rect_impl(&mut self) -> Option<ScreenBounds> {
        if let Some(latched) = self.latched_hwnd {
            if let Some(rect) = self.query_hwnd_rect(latched) {
                if self.is_latched_hwnd_occluded(latched, rect) {
                    self.latched_hwnd = None;
                    self.latched_anchor = None;
                    return None;
                }
                return Some(rect);
            }
            self.latched_hwnd = None;
            self.latched_anchor = None;
            return None;
        }
        let fg = unsafe { GetForegroundWindow() };
        if fg.0.is_null() {
            return None;
        }
        if self.is_own_hwnd(fg) {
            return self.last_active_hwnd.and_then(|h| self.query_hwnd_rect(h));
        }
        if let Some(rect) = self.query_hwnd_rect(fg) {
            self.last_active_hwnd = Some(fg);
            Some(rect)
        } else {
            None
        }
    }

    pub(super) fn perch_window_near_impl(
        &mut self,
        x: i32,
        y: i32,
        pet_height: u32,
    ) -> Option<ScreenBounds> {
        struct EnumCtx {
            pet_hwnd: HWND,
            popup_hwnd: Option<HWND>,
            x: i32,
            y: i32,
            above_margin: i32,
            below_margin: i32,
            min_top: i32,
            max_top: i32,
            direct: Option<(HWND, ScreenBounds)>,
            fallback_below: Option<(HWND, ScreenBounds, i32)>,
        }

        unsafe extern "system" fn enum_cb(hwnd: HWND, lparam: LPARAM) -> BOOL {
            let ctx = unsafe { &mut *(lparam.0 as *mut EnumCtx) };
            if hwnd == ctx.pet_hwnd || ctx.popup_hwnd == Some(hwnd) {
                return BOOL(1);
            }
            unsafe {
                if !IsWindowVisible(hwnd).as_bool()
                    || IsIconic(hwnd).as_bool()
                    || is_shell_or_desktop_window(hwnd)
                {
                    return BOOL(1);
                }
                let ex_style = GetWindowLongW(hwnd, GWL_EXSTYLE) as u32;
                if (ex_style & WS_EX_TOOLWINDOW.0) != 0 {
                    return BOOL(1);
                }
                let mut rect = RECT::default();
                if GetWindowRect(hwnd, &mut rect).is_err() {
                    return BOOL(1);
                }
                let w = rect.right - rect.left;
                let h = rect.bottom - rect.top;
                if w < 180 || h < 120 {
                    return BOOL(1);
                }
                if rect.top < ctx.min_top || rect.top >= ctx.max_top {
                    return BOOL(1);
                }
                if ctx.x < rect.left + 16 || ctx.x > rect.right - 16 {
                    return BOOL(1);
                }
                let bounds = ScreenBounds::new(rect.left, rect.top, w, h);
                if ctx.y >= rect.top - ctx.above_margin && ctx.y <= rect.top + ctx.below_margin {
                    ctx.direct = Some((hwnd, bounds));
                    return BOOL(0); // Stop enumeration; frontmost match found.
                }
                if rect.top >= ctx.y - 16 {
                    let dist = rect.top - ctx.y;
                    if ctx
                        .fallback_below
                        .map(|(_, _, d)| dist < d)
                        .unwrap_or(true)
                    {
                        ctx.fallback_below = Some((hwnd, bounds, dist));
                    }
                }
            }
            BOOL(1)
        }

        let pet_h = pet_height.max(1) as f32;
        let mut ctx = EnumCtx {
            pet_hwnd: self.hwnd,
            popup_hwnd: self.popup.as_ref().map(|p| p.hwnd),
            x,
            y,
            above_margin: (pet_h * 0.30).clamp(32.0, 72.0) as i32,
            below_margin: (pet_h * 0.42).clamp(44.0, 96.0) as i32,
            min_top: self.bounds.y + (pet_h * 0.45) as i32,
            max_top: self.bounds.y + self.bounds.height - 40,
            direct: None,
            fallback_below: None,
        };
        unsafe {
            let _ = EnumWindows(Some(enum_cb), LPARAM(&mut ctx as *mut EnumCtx as isize));
        }
        if let Some((hwnd, rect)) = ctx.direct {
            self.candidate_perch_hwnd = Some((hwnd, rect));
            return Some(rect);
        }
        if let Some((hwnd, rect, _)) = ctx.fallback_below {
            self.candidate_perch_hwnd = Some((hwnd, rect));
            return Some(rect);
        }
        self.candidate_perch_hwnd = None;
        self.active_window_rect_impl()
    }

    pub(super) fn set_window_perch_anchor_impl(&mut self, anchor: Option<WindowPerchAnchor>) {
        let Some(anchor) = anchor else {
            self.latched_hwnd = None;
            self.latched_anchor = None;
            return;
        };
        self.latched_anchor = Some(anchor);
        if self.latched_hwnd.is_some() {
            return;
        }
        let target = anchor.target_rect;
        if let Some((hwnd, rect)) = self.candidate_perch_hwnd
            && (rect.x - target.x).abs() <= 4
            && (rect.y - target.y).abs() <= 4
            && (rect.width - target.width).abs() <= 4
            && (rect.height - target.height).abs() <= 4
        {
            self.latched_hwnd = Some(hwnd);
            return;
        }
        if let Some(hwnd) = self.last_active_hwnd {
            self.latched_hwnd = Some(hwnd);
        }
    }
}
