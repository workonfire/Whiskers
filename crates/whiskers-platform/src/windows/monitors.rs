use ::windows::Win32::Foundation::{BOOL, LPARAM, RECT};
use ::windows::Win32::Graphics::Gdi::{
    EnumDisplayMonitors, GetMonitorInfoW, HDC, HMONITOR, MONITORINFO, MONITORINFOEXW,
};
use ::windows::Win32::UI::WindowsAndMessaging::{
    MONITORINFOF_PRIMARY, SPI_GETWORKAREA, SystemParametersInfoW,
};
use whiskers_core::{MonitorInfo, ScreenBounds};

pub(super) fn enumerate_monitors() -> Vec<MonitorInfo> {
    unsafe extern "system" fn enum_monitor_cb(
        hmon: HMONITOR,
        _hdc: HDC,
        _rc: *mut RECT,
        lparam: LPARAM,
    ) -> BOOL {
        let list = unsafe { &mut *(lparam.0 as *mut Vec<MonitorInfo>) };
        let mut info = MONITORINFOEXW::default();
        info.monitorInfo.cbSize = std::mem::size_of::<MONITORINFOEXW>() as u32;
        if unsafe { GetMonitorInfoW(hmon, &mut info.monitorInfo as *mut MONITORINFO).as_bool() } {
            let work = info.monitorInfo.rcWork;
            let w = work.right - work.left;
            let h = work.bottom - work.top;
            if w > 0 && h > 0 {
                let nul_pos = info
                    .szDevice
                    .iter()
                    .position(|&c| c == 0)
                    .unwrap_or(info.szDevice.len());
                let raw_dev = String::from_utf16_lossy(&info.szDevice[..nul_pos]);
                let clean = raw_dev.trim_start_matches(r"\\.\").trim();
                let id = if clean.is_empty() {
                    format!("DISPLAY{}", list.len() + 1)
                } else {
                    clean.to_string()
                };
                let name = format!("{id} ({w}×{h})");
                let is_primary = (info.monitorInfo.dwFlags & MONITORINFOF_PRIMARY) != 0;
                list.push(MonitorInfo {
                    id,
                    name,
                    bounds: ScreenBounds::new(work.left, work.top, w, h),
                    is_primary,
                    scale_factor: 1,
                });
            }
        }
        BOOL(1)
    }

    let mut monitors: Vec<MonitorInfo> = Vec::new();
    unsafe {
        let _ = EnumDisplayMonitors(
            None,
            None,
            Some(enum_monitor_cb),
            LPARAM(&mut monitors as *mut Vec<MonitorInfo> as isize),
        );
    }

    if monitors.is_empty() {
        let area = query_work_area();
        monitors.push(MonitorInfo {
            id: "DISPLAY1".into(),
            name: format!("DISPLAY1 ({}×{})", area.width, area.height),
            bounds: area,
            is_primary: true,
            scale_factor: 1,
        });
    } else if !monitors.iter().any(|m| m.is_primary) {
        monitors[0].is_primary = true;
    }

    monitors.sort_by(|a, b| {
        b.is_primary
            .cmp(&a.is_primary)
            .then_with(|| a.bounds.x.cmp(&b.bounds.x))
            .then_with(|| a.bounds.y.cmp(&b.bounds.y))
            .then_with(|| a.id.cmp(&b.id))
    });

    monitors
}

pub(super) fn query_work_area() -> ScreenBounds {
    let mut rect = RECT::default();
    let ok = unsafe {
        SystemParametersInfoW(
            SPI_GETWORKAREA,
            0,
            Some(&mut rect as *mut RECT as *mut std::ffi::c_void),
            Default::default(),
        )
        .is_ok()
    };
    if ok {
        ScreenBounds::new(
            rect.left,
            rect.top,
            rect.right - rect.left,
            rect.bottom - rect.top,
        )
    } else {
        ScreenBounds::default()
    }
}
