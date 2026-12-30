use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::Instant;

use smithay_client_toolkit::{
    compositor::CompositorState,
    output::OutputState,
    registry::RegistryState,
    seat::SeatState,
    shell::{
        WaylandSurface,
        wlr_layer::{LayerShell, LayerSurface},
        xdg::{XdgShell, window::Window},
    },
    shm::{Shm, slot::SlotPool},
};
use smithay_client_toolkit::reexports::client::Proxy;
use smithay_client_toolkit::reexports::client::protocol::{
    wl_keyboard, wl_output, wl_pointer, wl_seat, wl_surface,
};
use smithay_client_toolkit::reexports::protocols::wp::{
    fractional_scale::v1::client::{
        wp_fractional_scale_manager_v1::WpFractionalScaleManagerV1,
        wp_fractional_scale_v1::WpFractionalScaleV1,
    },
    viewporter::client::{wp_viewport::WpViewport, wp_viewporter::WpViewporter},
};
use smithay_client_toolkit::reexports::protocols::xdg::toplevel_icon::v1::client::xdg_toplevel_icon_manager_v1::XdgToplevelIconManagerV1;
use whiskers_core::{MonitorInfo, ScreenBounds};

use crate::{
    InputRect, PlatformEvent, WindowPerchAnchor,
    gnome_dbus::{GnomeHelperClient, query_mutter_primary_connector},
    wayland_bridge::WaylandBridgeHost,
};

use super::foreign_toplevel::WlrForeignToplevelState;
use super::kde_output_order::KdeOutputOrderShared;
use super::overlays::{ActiveWaylandLaser, ActiveWaylandPopup};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum FractionalScaleTarget {
    Main,
    Popup,
}

pub(super) enum WaylandSurfaceMode {
    Pending,
    Layer(LayerSurface),
    Xdg(Window),
}

pub(super) struct WaylandAppState {
    pub(super) registry_state: RegistryState,
    pub(super) seat_state: SeatState,
    pub(super) output_state: OutputState,
    pub(super) compositor_state: CompositorState,
    pub(super) shm: Shm,
    pub(super) pool: SlotPool,
    pub(super) layer_shell: Option<LayerShell>,
    pub(super) xdg_shell: Option<XdgShell>,
    pub(super) viewporter: Option<WpViewporter>,
    pub(super) fractional_scale_manager: Option<WpFractionalScaleManagerV1>,
    pub(super) toplevel_icon_manager: Option<XdgToplevelIconManagerV1>,
    pub(super) icon_rgba_premultiplied: Option<(u32, u32, Vec<u8>)>,

    pub(super) surface_mode: WaylandSurfaceMode,
    pub(super) width: u32,
    pub(super) height: u32,
    pub(super) surface_scale: i32,
    pub(super) main_fractional_scale: Option<f32>,
    pub(super) main_fractional_scale_obj: Option<WpFractionalScaleV1>,
    pub(super) main_viewport: Option<WpViewport>,
    pub(super) configured: bool,
    pub(super) frame_callback_pending: bool,
    pub(super) closed: bool,

    pub(super) position: (i32, i32),
    pub(super) screen_bounds: ScreenBounds,
    pub(super) preferred_monitor: Option<String>,
    pub(super) session_monitor_override: Option<String>,
    pub(super) active_monitor_id: Option<String>,
    pub(super) monitors: Vec<MonitorInfo>,
    pub(super) output_handles: Vec<(String, wl_output::WlOutput)>,
    pub(super) kde_output_order: Option<Arc<Mutex<KdeOutputOrderShared>>>,
    pub(super) last_kde_order_gen: u64,
    pub(super) outputs_dirty: bool,
    pub(super) primary_fallback_hint: Option<String>,
    pub(super) last_input_rects: Vec<InputRect>,
    pub(super) pointer: Option<wl_pointer::WlPointer>,
    pub(super) keyboard: Option<wl_keyboard::WlKeyboard>,
    pub(super) active_seat: Option<wl_seat::WlSeat>,
    pub(super) last_right_press_serial: Option<(u32, Instant)>,
    pub(super) popup: Option<ActiveWaylandPopup>,
    pub(super) laser: Option<ActiveWaylandLaser>,
    pub(super) gnome_laser_visible: bool,
    pub(super) gnome_laser_pos: (i32, i32),
    pub(super) gnome_helper: Option<GnomeHelperClient>,
    pub(super) desktop_bridge: Option<WaylandBridgeHost>,
    pub(super) wlr_foreign_toplevel: Option<WlrForeignToplevelState>,
    pub(super) gnome_registered: bool,
    pub(super) gnome_anchor: Option<WindowPerchAnchor>,
    pub(super) gnome_anchor_active: bool,
    pub(super) force_next_gnome_move: bool,
    pub(super) last_gnome_register_try: Instant,

    pub(super) pending_events: Vec<PlatformEvent>,
}

impl WaylandAppState {
    pub(super) fn wl_surface(&self) -> Option<&wl_surface::WlSurface> {
        match &self.surface_mode {
            WaylandSurfaceMode::Pending => None,
            WaylandSurfaceMode::Layer(layer) => Some(layer.wl_surface()),
            WaylandSurfaceMode::Xdg(window) => Some(window.wl_surface()),
        }
    }

    pub(super) fn kde_order_snapshot(&self) -> (Vec<String>, u64) {
        self.kde_output_order
            .as_ref()
            .and_then(|shared| {
                shared
                    .lock()
                    .ok()
                    .map(|g| (g.committed.clone(), g.generation))
            })
            .unwrap_or_default()
    }

    pub(super) fn refresh_monitors(&mut self) {
        let (kde_order, kde_gen) = self.kde_order_snapshot();
        self.last_kde_order_gen = kde_gen;

        // Collect Wayland wl_output entries first so we have handles & scale factors.
        let mut wl_entries: Vec<(MonitorInfo, wl_output::WlOutput)> = Vec::new();
        for (idx, output) in self.output_state.outputs().into_iter().enumerate() {
            let Some(info) = self.output_state.info(&output) else {
                continue;
            };
            let (x, y) = info.logical_position.unwrap_or(info.location);
            let scale = info.scale_factor.clamp(1, 4) as u32;
            let size = info.logical_size.or_else(|| {
                info.modes.iter().find(|m| m.current).map(|m| {
                    let s = scale as i32;
                    ((m.dimensions.0 / s).max(1), (m.dimensions.1 / s).max(1))
                })
            });
            let Some((w, h)) = size else {
                continue;
            };
            if w <= 0 || h <= 0 {
                continue;
            }
            let id = info
                .name
                .clone()
                .filter(|s| !s.trim().is_empty())
                .unwrap_or_else(|| format!("output-{}", idx + 1));
            let name = format!("{id} ({w}×{h})");
            wl_entries.push((
                MonitorInfo {
                    id,
                    name,
                    bounds: ScreenBounds::new(x, y, w, h),
                    is_primary: false,
                    scale_factor: scale,
                },
                output,
            ));
        }

        // In GNOME Wayland mode with helper v4, prefer GNOME Shell's work areas per monitor
        // (which exclude top bar / dock cleanly and carry GNOME's exact primaryIndex).
        if let Some(helper) = self.gnome_helper.as_mut() {
            if let Some(mut gnome_monitors) = helper.get_monitors() {
                for gm in &mut gnome_monitors {
                    if let Some((wl_m, _)) = wl_entries
                        .iter()
                        .find(|(m, _)| m.id.eq_ignore_ascii_case(&gm.id))
                    {
                        gm.scale_factor = wl_m.scale_factor;
                    }
                }
                self.output_handles = wl_entries
                    .into_iter()
                    .map(|(m, out)| (m.id, out))
                    .collect();
                self.monitors = gnome_monitors;
                return;
            }
        }

        // Determine primary output connector name from authoritative desktop sources:
        // 1) KDE Plasma's kde_output_order_v1 (live, first output is primary)
        // 2) Active compositor bridge (e.g. Hyprland/Niri/Sway focused/primary output)
        // 3) Cached Mutter DisplayConfig / XWayland XRandR primary connector hint
        let primary_name: Option<String> = kde_order
            .first()
            .cloned()
            .or_else(|| {
                self.desktop_bridge
                    .as_mut()
                    .and_then(|b| b.primary_output())
            })
            .or_else(|| self.primary_fallback_hint.clone());

        let mut matched_primary = false;
        if let Some(ref primary) = primary_name {
            for (mon, _) in &mut wl_entries {
                if mon.id.eq_ignore_ascii_case(primary) {
                    mon.is_primary = true;
                    matched_primary = true;
                    break;
                }
            }
        }

        // If running on GNOME helper v2/v3 (no GetMonitors, only primary GetWorkArea),
        // match or apply the primary work area.
        if let Some(helper) = self.gnome_helper.as_mut() {
            if let Some(area) = helper.get_work_area() {
                let target_idx = wl_entries
                    .iter()
                    .position(|(m, _)| m.is_primary)
                    .or_else(|| wl_entries.iter().position(|(m, _)| m.bounds.intersects(area)));
                if let Some(idx) = target_idx {
                    wl_entries[idx].0.bounds = area;
                    wl_entries[idx].0.is_primary = true;
                    matched_primary = true;
                } else if wl_entries.is_empty() {
                    self.output_handles.clear();
                    self.monitors = vec![MonitorInfo {
                        id: "primary".into(),
                        name: format!("Primary ({}×{})", area.width, area.height),
                        bounds: area,
                        is_primary: true,
                        scale_factor: self.surface_scale.clamp(1, 4) as u32,
                    }];
                    return;
                }
            }
        }

        // Fallback heuristic when compositor does not advertise primary metadata:
        // prefer the monitor at logical origin (0, 0), else closest to (0, 0).
        if !matched_primary && !wl_entries.is_empty() {
            let best_idx = wl_entries
                .iter()
                .position(|(m, _)| m.bounds.x == 0 && m.bounds.y == 0)
                .unwrap_or_else(|| {
                    wl_entries
                        .iter()
                        .enumerate()
                        .min_by_key(|(_, (m, _))| {
                            let x = m.bounds.x as i64;
                            let y = m.bounds.y as i64;
                            (x * x + y * y, m.id.as_str())
                        })
                        .map(|(i, _)| i)
                        .unwrap_or(0)
                });
            wl_entries[best_idx].0.is_primary = true;
        }

        // Sort monitors cleanly: primary first, then KDE priority order (if known), then left-to-right.
        wl_entries.sort_by(|(a, _), (b, _)| {
            let kde_rank = |id: &str| {
                kde_order
                    .iter()
                    .position(|name| name.eq_ignore_ascii_case(id))
                    .unwrap_or(usize::MAX)
            };
            b.is_primary
                .cmp(&a.is_primary)
                .then_with(|| kde_rank(&a.id).cmp(&kde_rank(&b.id)))
                .then_with(|| a.bounds.x.cmp(&b.bounds.x))
                .then_with(|| a.bounds.y.cmp(&b.bounds.y))
                .then_with(|| a.id.cmp(&b.id))
        });

        self.monitors = wl_entries.iter().map(|(m, _)| m.clone()).collect();
        if let Some(ft) = self.wlr_foreign_toplevel.as_mut() {
            let output_bounds: HashMap<_, _> = wl_entries
                .iter()
                .map(|(m, out)| (out.id(), m.bounds))
                .collect();
            ft.sync_outputs(output_bounds);
        }
        self.output_handles = wl_entries
            .into_iter()
            .map(|(m, out)| (m.id, out))
            .collect();
    }

    pub(super) fn effective_target_monitor_id(&self) -> Option<&str> {
        self.session_monitor_override
            .as_deref()
            .or(self.preferred_monitor.as_deref())
    }
}

impl Drop for WaylandAppState {
    fn drop(&mut self) {
        self.popup = None;
        if let Some(fs) = self.main_fractional_scale_obj.take() {
            fs.destroy();
        }
        if let Some(vp) = self.main_viewport.take() {
            vp.destroy();
        }
    }
}

pub(super) fn detect_primary_fallback_hint(prefer_gnome_xdg: bool) -> Option<String> {
    if (prefer_gnome_xdg || crate::is_gnome_wayland_session())
        && let Some(connector) = query_mutter_primary_connector()
    {
        return Some(connector);
    }
    if std::env::var_os("DISPLAY").is_some()
        && let Some(connector) = crate::x11::query_primary_output_name()
    {
        return Some(connector);
    }
    None
}
