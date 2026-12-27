use x11rb::connection::Connection;
use x11rb::protocol::randr::ConnectionExt as RandrExt;
use x11rb::protocol::xproto::ConnectionExt;
use x11rb::rust_connection::RustConnection;
use whiskers_core::{MonitorInfo, ScreenBounds};

/// Queries XRandR for the primary output name (e.g. `"DP-1"`).
/// Also useful as a fallback on Wayland compositors running XWayland.
pub(crate) fn query_primary_output_name() -> Option<String> {
    let (conn, screen_num) = x11rb::connect(None).ok()?;
    let root = conn.setup().roots.get(screen_num)?.root;

    if let Ok(cookie) = conn.randr_get_monitors(root, true)
        && let Ok(reply) = cookie.reply()
    {
        if let Some(primary) = reply.monitors.iter().find(|m| m.primary) {
            if let Some(name) = atom_name(&conn, primary.name) {
                return Some(name);
            }
        }
    }

    if let Ok(cookie) = conn.randr_get_output_primary(root)
        && let Ok(reply) = cookie.reply()
        && reply.output != 0
        && let Ok(info_cookie) = conn.randr_get_output_info(reply.output, x11rb::CURRENT_TIME)
        && let Ok(info) = info_cookie.reply()
    {
        let name = String::from_utf8_lossy(&info.name).trim().to_string();
        if !name.is_empty() {
            return Some(name);
        }
    }
    None
}

fn atom_name(conn: &RustConnection, atom: u32) -> Option<String> {
    if atom == 0 {
        return None;
    }
    let reply = conn.get_atom_name(atom).ok()?.reply().ok()?;
    let name = String::from_utf8_lossy(&reply.name).trim().to_string();
    if name.is_empty() {
        None
    } else {
        Some(name)
    }
}

pub(super) fn query_x11_monitors(
    conn: &RustConnection,
    root: u32,
    fallback_size: (i32, i32),
) -> Vec<MonitorInfo> {
    let mut monitors: Vec<MonitorInfo> = Vec::new();

    // 1. Prefer RandR 1.5 GetMonitors (gives exact monitor rectangles + primary flag + names).
    if let Ok(cookie) = conn.randr_get_monitors(root, true)
        && let Ok(reply) = cookie.reply()
    {
        for (idx, m) in reply.monitors.iter().enumerate() {
            let w = m.width as i32;
            let h = m.height as i32;
            if w <= 0 || h <= 0 {
                continue;
            }
            let id = atom_name(conn, m.name).unwrap_or_else(|| format!("monitor-{}", idx + 1));
            let name = format!("{id} ({w}×{h})");
            monitors.push(MonitorInfo {
                id,
                name,
                bounds: ScreenBounds::new(m.x as i32, m.y as i32, w, h),
                is_primary: m.primary,
                scale_factor: 1,
            });
        }
    }

    // 2. Fallback to RandR 1.2 outputs + CRTCs.
    if monitors.is_empty()
        && let Ok(res_cookie) = conn.randr_get_screen_resources_current(root)
        && let Ok(res) = res_cookie.reply()
    {
        let primary_output = conn
            .randr_get_output_primary(root)
            .ok()
            .and_then(|c| c.reply().ok())
            .map(|r| r.output)
            .unwrap_or(0);

        for (idx, &output) in res.outputs.iter().enumerate() {
            let Ok(info_cookie) = conn.randr_get_output_info(output, res.config_timestamp) else {
                continue;
            };
            let Ok(info) = info_cookie.reply() else {
                continue;
            };
            if info.crtc == 0 {
                continue;
            }
            let Ok(crtc_cookie) = conn.randr_get_crtc_info(info.crtc, res.config_timestamp) else {
                continue;
            };
            let Ok(crtc) = crtc_cookie.reply() else {
                continue;
            };
            let w = crtc.width as i32;
            let h = crtc.height as i32;
            if w <= 0 || h <= 0 {
                continue;
            }
            let raw_name = String::from_utf8_lossy(&info.name).trim().to_string();
            let id = if raw_name.is_empty() {
                format!("monitor-{}", idx + 1)
            } else {
                raw_name
            };
            let name = format!("{id} ({w}×{h})");
            monitors.push(MonitorInfo {
                id,
                name,
                bounds: ScreenBounds::new(crtc.x as i32, crtc.y as i32, w, h),
                is_primary: output == primary_output,
                scale_factor: 1,
            });
        }
    }

    if monitors.is_empty() {
        let (w, h) = fallback_size;
        monitors.push(MonitorInfo {
            id: "default".into(),
            name: format!("Monitor 1 ({w}×{h})"),
            bounds: ScreenBounds::new(0, 0, w.max(1), h.max(1)),
            is_primary: true,
            scale_factor: 1,
        });
    } else if !monitors.iter().any(|m| m.is_primary) {
        let best_idx = monitors
            .iter()
            .position(|m| m.bounds.x == 0 && m.bounds.y == 0)
            .unwrap_or(0);
        monitors[best_idx].is_primary = true;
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
