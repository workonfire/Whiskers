mod handlers;
mod kde_output_order;
mod overlays;
mod state;

use std::time::{Duration, Instant};

use smithay_client_toolkit::{
    compositor::{CompositorState, Region},
    output::OutputState,
    registry::RegistryState,
    seat::SeatState,
    shell::{
        WaylandSurface,
        wlr_layer::{Anchor, KeyboardInteractivity, Layer, LayerShell},
        xdg::{
            XdgShell,
            window::{Window, WindowDecorations},
        },
    },
    shm::{
        Shm,
        slot::{Buffer as ShmBuffer, SlotPool},
    },
};
use smithay_client_toolkit::reexports::client::{
    Connection, EventQueue, QueueHandle, backend::ObjectId, globals::registry_queue_init,
    protocol::wl_shm,
};
use smithay_client_toolkit::reexports::protocols::wp::{
    fractional_scale::v1::client::wp_fractional_scale_manager_v1::WpFractionalScaleManagerV1,
    viewporter::client::wp_viewporter::WpViewporter,
};
use smithay_client_toolkit::reexports::protocols::xdg::toplevel_icon::v1::client::{
    xdg_toplevel_icon_manager_v1::XdgToplevelIconManagerV1,
    xdg_toplevel_icon_v1::XdgToplevelIconV1,
};
use whiskers_core::{MonitorInfo, ScreenBounds, monitor_at_point, select_monitor};

use crate::{
    APP_ICON_NAME, BackendKind, InputRect, PET_APP_ID, PET_WINDOW_TITLE, PetWindow, PlatformError,
    PlatformEvent, PopupConfig, WindowPerchAnchor, gnome_dbus::GnomeHelperClient,
    kwin_dbus::KWinHelperClient,
};

use self::kde_output_order::bind_kde_output_order;
use self::state::{
    FractionalScaleTarget, WaylandAppState, WaylandSurfaceMode, detect_primary_fallback_hint,
};

struct PendingToplevelIcon {
    icon: XdgToplevelIconV1,
    _buffer: Option<ShmBuffer>,
    _pool: Option<SlotPool>,
}

impl Drop for PendingToplevelIcon {
    fn drop(&mut self) {
        self.icon.destroy();
    }
}

pub struct WaylandPetWindow {
    conn: Connection,
    event_queue: EventQueue<WaylandAppState>,
    state: WaylandAppState,
    backend_kind: BackendKind,
    _kde_output_order_id: Option<ObjectId>,
}

impl WaylandPetWindow {
    pub fn new(
        width: u32,
        height: u32,
        prefer_gnome_xdg: bool,
        preferred_monitor: Option<String>,
        icon_rgba_premultiplied: Option<(u32, u32, Vec<u8>)>,
    ) -> Result<Self, PlatformError> {
        let conn = Connection::connect_to_env()
            .map_err(|e| PlatformError::Wayland(format!("connect_to_env failed: {e}")))?;
        let (globals, mut event_queue) = registry_queue_init(&conn)
            .map_err(|e| PlatformError::Wayland(format!("registry_queue_init failed: {e}")))?;
        let qh = event_queue.handle();

        let compositor_state = CompositorState::bind(&globals, &qh)
            .map_err(|e| PlatformError::Wayland(format!("wl_compositor unavailable: {e}")))?;
        let shm = Shm::bind(&globals, &qh)
            .map_err(|e| PlatformError::Wayland(format!("wl_shm unavailable: {e}")))?;
        let seat_state = SeatState::new(&globals, &qh);
        let output_state = OutputState::new(&globals, &qh);
        let registry_state = RegistryState::new(&globals);

        let xdg_shell_opt = XdgShell::bind(&globals, &qh).ok();
        let layer_shell_opt = if !prefer_gnome_xdg {
            LayerShell::bind(&globals, &qh).ok()
        } else {
            None
        };
        let viewporter = globals.bind::<WpViewporter, _, _>(&qh, 1..=1, ()).ok();
        let fractional_scale_manager = globals
            .bind::<WpFractionalScaleManagerV1, _, _>(&qh, 1..=1, ())
            .ok();
        let toplevel_icon_manager = globals
            .bind::<XdgToplevelIconManagerV1, _, _>(&qh, 1..=1, ())
            .ok();

        let (kde_output_order_id, kde_output_order) = match bind_kde_output_order(&conn, &globals) {
            Some((id, shared)) => (Some(id), Some(shared)),
            None => (None, None),
        };

        let use_layer_shell = layer_shell_opt.is_some();
        if !use_layer_shell && xdg_shell_opt.is_none() {
            return Err(PlatformError::Wayland("xdg_shell unavailable".into()));
        }

        let pool_bytes = (width * height * 4 * 3) as usize;
        let pool = SlotPool::new(pool_bytes.max(65_536), &shm)
            .map_err(|e| PlatformError::Wayland(format!("SlotPool init failed: {e}")))?;

        let primary_fallback_hint = if kde_output_order.is_none() {
            detect_primary_fallback_hint(prefer_gnome_xdg)
        } else {
            None
        };

        let mut state = WaylandAppState {
            registry_state,
            seat_state,
            output_state,
            compositor_state,
            shm,
            pool,
            layer_shell: layer_shell_opt,
            xdg_shell: xdg_shell_opt,
            viewporter,
            fractional_scale_manager,
            toplevel_icon_manager,
            icon_rgba_premultiplied,
            surface_mode: WaylandSurfaceMode::Pending,
            width,
            height,
            surface_scale: 1,
            main_fractional_scale: None,
            main_fractional_scale_obj: None,
            main_viewport: None,
            configured: false,
            frame_callback_pending: false,
            closed: false,
            position: (i32::MIN, i32::MIN),
            screen_bounds: ScreenBounds::default(),
            preferred_monitor,
            session_monitor_override: None,
            active_monitor_id: None,
            monitors: Vec::new(),
            output_handles: Vec::new(),
            kde_output_order,
            last_kde_order_gen: 0,
            outputs_dirty: false,
            primary_fallback_hint,
            last_input_rects: Vec::new(),
            pointer: None,
            keyboard: None,
            active_seat: None,
            last_right_press_serial: None,
            popup: None,
            laser: None,
            gnome_laser_visible: false,
            gnome_laser_pos: (i32::MIN, i32::MIN),
            gnome_helper: None,
            kwin_helper: None,
            gnome_registered: false,
            gnome_anchor: None,
            gnome_anchor_active: false,
            force_next_gnome_move: false,
            last_gnome_register_try: Instant::now() - Duration::from_secs(5),
            pending_events: Vec::new(),
        };

        // Roundtrip twice BEFORE creating the surface so all wl_output / xdg_output
        // geometries and kde_output_order_v1 primary ordering have arrived.
        let _ = event_queue.roundtrip(&mut state);
        let _ = event_queue.roundtrip(&mut state);

        if state.kde_order_snapshot().0.is_empty() && state.primary_fallback_hint.is_none() {
            state.primary_fallback_hint = detect_primary_fallback_hint(prefer_gnome_xdg);
        }

        let backend_kind = if use_layer_shell {
            state.kwin_helper = KWinHelperClient::try_connect();
            BackendKind::WaylandLayerShell
        } else {
            let helper = GnomeHelperClient::try_connect();
            if helper.is_some() {
                tracing::info!(
                    "Connected to GNOME Shell helper extension (eu.wzium.Whiskers.GnomeHelper)"
                );
            } else {
                tracing::warn!(
                    "GNOME Shell helper extension is not active yet; window will run without native MoveWindow/always-on-top until enabled."
                );
            }
            state.gnome_helper = helper;
            BackendKind::GnomeWayland
        };

        state.refresh_monitors();
        let target_monitor =
            select_monitor(&state.monitors, state.effective_target_monitor_id()).cloned();

        tracing::info!(
            monitors = ?state.monitors,
            selected = ?target_monitor.as_ref().map(|m| (&m.id, m.is_primary, m.bounds)),
            "Resolved Wayland monitors"
        );

        let mut win = Self {
            conn,
            event_queue,
            state,
            backend_kind,
            _kde_output_order_id: kde_output_order_id,
        };

        if use_layer_shell {
            win.create_layer_surface_for(target_monitor.as_ref())?;
        } else {
            win.create_xdg_window(target_monitor.as_ref())?;
        }

        let _ = win.event_queue.roundtrip(&mut win.state);
        win.state.outputs_dirty = false;

        Ok(win)
    }

    fn create_layer_surface_for(
        &mut self,
        target: Option<&MonitorInfo>,
    ) -> Result<(), PlatformError> {
        let Some(layer_shell) = self.state.layer_shell.as_ref() else {
            return Err(PlatformError::Wayland("layer_shell unavailable".into()));
        };
        if let Some(old_fs) = self.state.main_fractional_scale_obj.take() {
            old_fs.destroy();
        }
        if let Some(old_vp) = self.state.main_viewport.take() {
            old_vp.destroy();
        }
        self.state.main_fractional_scale = None;

        let qh = self.event_queue.handle();
        let wl_surface = self.state.compositor_state.create_surface(&qh);
        self.state.main_viewport = self
            .state
            .viewporter
            .as_ref()
            .map(|vp| vp.get_viewport(&wl_surface, &qh, ()));
        self.state.main_fractional_scale_obj = self
            .state
            .fractional_scale_manager
            .as_ref()
            .map(|mgr| mgr.get_fractional_scale(&wl_surface, &qh, FractionalScaleTarget::Main));
        let wl_output = target.and_then(|t| {
            self.state
                .output_handles
                .iter()
                .find(|(id, _)| id == &t.id)
                .map(|(_, out)| out)
        });
        let layer = layer_shell.create_layer_surface(
            &qh,
            wl_surface,
            Layer::Overlay,
            Some(PET_WINDOW_TITLE),
            wl_output,
        );
        layer.set_anchor(Anchor::TOP | Anchor::LEFT);
        layer.set_size(self.state.width, self.state.height);
        layer.set_exclusive_zone(-1);
        layer.set_keyboard_interactivity(KeyboardInteractivity::None);
        layer.commit();

        self.state.popup = None;
        self.state.surface_mode = WaylandSurfaceMode::Layer(layer);
        self.state.configured = false;
        self.state.frame_callback_pending = false;
        self.state.last_input_rects.clear();
        self.state.position = (i32::MIN, i32::MIN);
        if let Some(mon) = target {
            self.state.active_monitor_id = Some(mon.id.clone());
            self.state.screen_bounds = mon.bounds;
            self.state.surface_scale = mon.scale_factor.clamp(1, 4) as i32;
        }
        let _ = self.conn.flush();
        Ok(())
    }

    fn create_xdg_window(&mut self, target: Option<&MonitorInfo>) -> Result<(), PlatformError> {
        let Some(xdg_shell) = self.state.xdg_shell.as_ref() else {
            return Err(PlatformError::Wayland("xdg_shell unavailable".into()));
        };
        if let Some(old_fs) = self.state.main_fractional_scale_obj.take() {
            old_fs.destroy();
        }
        if let Some(old_vp) = self.state.main_viewport.take() {
            old_vp.destroy();
        }
        self.state.main_fractional_scale = None;

        let qh = self.event_queue.handle();
        let wl_surface = self.state.compositor_state.create_surface(&qh);
        self.state.main_viewport = self
            .state
            .viewporter
            .as_ref()
            .map(|vp| vp.get_viewport(&wl_surface, &qh, ()));
        self.state.main_fractional_scale_obj = self
            .state
            .fractional_scale_manager
            .as_ref()
            .map(|mgr| mgr.get_fractional_scale(&wl_surface, &qh, FractionalScaleTarget::Main));
        let window = xdg_shell.create_window(wl_surface, WindowDecorations::None, &qh);
        window.set_title(PET_WINDOW_TITLE);
        window.set_app_id(PET_APP_ID);
        window.set_min_size(Some((self.state.width, self.state.height)));
        window.set_max_size(Some((self.state.width, self.state.height)));
        let pending_icon = self.attach_xdg_toplevel_icon(&window, &qh);
        window.commit();
        drop(pending_icon);

        self.state.surface_mode = WaylandSurfaceMode::Xdg(window);
        if let Some(mon) = target {
            self.state.active_monitor_id = Some(mon.id.clone());
            self.state.screen_bounds = mon.bounds;
            self.state.surface_scale = mon.scale_factor.clamp(1, 4) as i32;
        }
        let _ = self.conn.flush();
        Ok(())
    }

    fn attach_xdg_toplevel_icon(
        &self,
        window: &Window,
        qh: &QueueHandle<WaylandAppState>,
    ) -> Option<PendingToplevelIcon> {
        let mgr = self.state.toplevel_icon_manager.as_ref()?;
        let icon = mgr.create_icon(qh, ());
        icon.set_name(APP_ICON_NAME.to_string());

        let mut buffer_guard = None;
        let mut pool_guard = None;
        if let Some((w, h, rgba)) = self.state.icon_rgba_premultiplied.as_ref() {
            if *w > 0 && *w == *h && rgba.len() == (*w as usize * *h as usize * 4) {
                let stride = (*w * 4) as i32;
                if let Ok(mut pool) = SlotPool::new(rgba.len(), &self.state.shm) {
                    if let Ok((buffer, canvas)) =
                        pool.create_buffer(*w as i32, *h as i32, stride, wl_shm::Format::Argb8888)
                    {
                        for (dst, src) in canvas.chunks_exact_mut(4).zip(rgba.chunks_exact(4)) {
                            dst[0] = src[2];
                            dst[1] = src[1];
                            dst[2] = src[0];
                            dst[3] = src[3];
                        }
                        icon.add_buffer(buffer.wl_buffer(), 1);
                        buffer_guard = Some(buffer);
                        pool_guard = Some(pool);
                    }
                }
            }
        }

        mgr.set_icon(window.xdg_toplevel(), Some(&icon));
        Some(PendingToplevelIcon {
            icon,
            _buffer: buffer_guard,
            _pool: pool_guard,
        })
    }

    fn apply_selected_monitor(&mut self, emit_event: bool) -> bool {
        let Some(target) =
            select_monitor(&self.state.monitors, self.state.effective_target_monitor_id()).cloned()
        else {
            return false;
        };

        let same_monitor = self.state.active_monitor_id.as_deref() == Some(target.id.as_str());
        let same_bounds = self.state.screen_bounds == target.bounds;

        if same_monitor && same_bounds {
            self.state.surface_scale = target.scale_factor.clamp(1, 4) as i32;
            return false;
        }

        match self.state.surface_mode {
            WaylandSurfaceMode::Layer(_) => {
                if !same_monitor {
                    tracing::info!(
                        from = ?self.state.active_monitor_id,
                        to = %target.id,
                        bounds = ?target.bounds,
                        "Rebinding Wayland layer surface to target monitor"
                    );
                    if self.create_layer_surface_for(Some(&target)).is_ok() {
                        let _ = self.event_queue.roundtrip(&mut self.state);
                    }
                } else {
                    self.state.screen_bounds = target.bounds;
                    self.state.surface_scale = target.scale_factor.clamp(1, 4) as i32;
                }
            }
            WaylandSurfaceMode::Xdg(_) => {
                self.state.active_monitor_id = Some(target.id.clone());
                self.state.screen_bounds = target.bounds;
                self.state.surface_scale = target.scale_factor.clamp(1, 4) as i32;
                self.state.force_next_gnome_move = true;
            }
            WaylandSurfaceMode::Pending => {}
        }

        if emit_event {
            self.state
                .pending_events
                .push(PlatformEvent::ScreenChanged(self.state.screen_bounds));
        }
        true
    }

    fn ensure_gnome_window_registered(&mut self) {
        if self.state.gnome_registered {
            return;
        }
        if self.state.last_gnome_register_try.elapsed() < Duration::from_millis(400) {
            return;
        }
        self.state.last_gnome_register_try = Instant::now();

        if let Some(helper) = self.state.gnome_helper.as_mut() {
            if helper.register_window(PET_APP_ID, PET_WINDOW_TITLE) {
                self.state.gnome_registered = true;
                let (x, y) = self.state.position;
                let _ = helper.move_window(x, y);
                self.sync_gnome_anchor();
                tracing::info!(
                    "Registered whiskers-pet with GNOME Shell helper (always-on-top + sticky)"
                );
            }
        }
    }

    fn sync_gnome_anchor(&mut self) {
        if !matches!(self.state.surface_mode, WaylandSurfaceMode::Xdg(_)) {
            return;
        }
        let Some(helper) = self.state.gnome_helper.as_mut() else {
            self.state.gnome_anchor_active = false;
            return;
        };

        match self.state.gnome_anchor {
            Some(anchor) => {
                if !self.state.gnome_registered {
                    return;
                }
                let ok = helper.set_window_anchor(
                    true,
                    anchor.offset_x,
                    anchor.offset_y,
                    anchor.pet_width as i32,
                    anchor.pet_height as i32,
                    Some(anchor.target_rect),
                );
                self.state.gnome_anchor_active = ok;
                if !ok {
                    self.state.force_next_gnome_move = true;
                }
            }
            None => {
                if self.state.gnome_anchor_active {
                    let _ = helper.set_window_anchor(false, 0, 0, 0, 0, None);
                    self.state.gnome_anchor_active = false;
                    self.state.force_next_gnome_move = true;
                }
            }
        }
    }
}

impl PetWindow for WaylandPetWindow {
    fn backend_kind(&self) -> BackendKind {
        self.backend_kind
    }

    fn gnome_helper_active(&self) -> bool {
        self.state
            .gnome_helper
            .as_ref()
            .map(|h| h.is_active())
            .unwrap_or(false)
    }

    fn screen_bounds(&self) -> ScreenBounds {
        self.state.screen_bounds
    }

    fn monitors(&self) -> Vec<MonitorInfo> {
        if self.state.monitors.is_empty() {
            let b = self.state.screen_bounds;
            vec![MonitorInfo {
                id: "default".into(),
                name: format!("{}×{}", b.width, b.height),
                bounds: b,
                is_primary: true,
                scale_factor: self.state.surface_scale.clamp(1, 4) as u32,
            }]
        } else {
            self.state.monitors.clone()
        }
    }

    fn active_monitor_id(&self) -> Option<String> {
        self.state.active_monitor_id.clone()
    }

    fn set_preferred_monitor(&mut self, monitor_id: Option<&str>) -> bool {
        let normalized = monitor_id.and_then(|raw| {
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
        self.state.preferred_monitor = normalized;
        self.state.session_monitor_override = None;
        self.state.refresh_monitors();
        self.apply_selected_monitor(false)
    }

    fn focus_monitor_at(&mut self, global_x: f32, global_y: f32) -> bool {
        let Some(target) = monitor_at_point(&self.state.monitors, global_x, global_y).cloned()
        else {
            return false;
        };
        if self.state.active_monitor_id.as_deref() == Some(target.id.as_str()) {
            return false;
        }
        self.state.session_monitor_override = Some(target.id);
        self.apply_selected_monitor(false)
    }

    fn can_drag_across_monitors_live(&self) -> bool {
        matches!(self.state.surface_mode, WaylandSurfaceMode::Xdg(_))
            && self.gnome_helper_active()
            && self.state.monitors.len() > 1
    }

    fn set_position(&mut self, x: i32, y: i32) {
        let pos_changed = self.state.position != (x, y);
        self.state.position = (x, y);
        match &self.state.surface_mode {
            WaylandSurfaceMode::Pending => {}
            WaylandSurfaceMode::Layer(layer) => {
                if !pos_changed {
                    return;
                }
                let local_x = x - self.state.screen_bounds.x;
                let local_y = y - self.state.screen_bounds.y;
                layer.set_margin(local_y, 0, 0, local_x);
                layer.wl_surface().commit();
                let _ = self.conn.flush();
            }
            WaylandSurfaceMode::Xdg(_) => {
                if !self.state.gnome_registered {
                    self.ensure_gnome_window_registered();
                    return;
                }
                if self.state.gnome_anchor_active {
                    return;
                }
                if !pos_changed && !self.state.force_next_gnome_move {
                    return;
                }
                if let Some(helper) = self.state.gnome_helper.as_mut() {
                    if helper.move_window(x, y) {
                        self.state.force_next_gnome_move = false;
                    } else {
                        self.state.gnome_registered = false;
                        self.state.gnome_anchor_active = false;
                    }
                }
            }
        }
    }

    fn resize(&mut self, width: u32, height: u32) {
        if self.state.width == width && self.state.height == height {
            return;
        }
        self.state.width = width;
        self.state.height = height;
        let needed = (width * height * 4 * 3) as usize;
        let _ = self.state.pool.resize(needed.max(65_536));
        match &self.state.surface_mode {
            WaylandSurfaceMode::Pending => {}
            WaylandSurfaceMode::Layer(layer) => {
                layer.set_size(width, height);
                layer.wl_surface().commit();
            }
            WaylandSurfaceMode::Xdg(window) => {
                window.set_min_size(Some((width, height)));
                window.set_max_size(Some((width, height)));
                window.commit();
            }
        }
        self.state.last_input_rects.clear();
        self.state.frame_callback_pending = false;
        let _ = self.conn.flush();
    }

    fn ready_to_present(&self) -> bool {
        self.state.configured && !self.state.frame_callback_pending
    }

    fn window_scale_factor(&self) -> f32 {
        let int_scale = self.state.surface_scale.clamp(1, 4) as f32;
        if self.state.main_viewport.is_some() {
            self.state
                .main_fractional_scale
                .unwrap_or(int_scale)
                .clamp(1.0, 4.0)
        } else {
            int_scale
        }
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
        if !self.state.configured {
            let _ = self.event_queue.dispatch_pending(&mut self.state);
            if !self.state.configured {
                return;
            }
        }

        let px_w = buffer_width.max(1);
        let px_h = buffer_height.max(1);
        let pixel_bytes = (px_w * px_h * 4) as usize;
        if rgba_premultiplied.len() < pixel_bytes {
            return;
        }
        let needed = pixel_bytes * 3;
        if self.state.pool.len() < needed {
            let _ = self.state.pool.resize(needed);
        }

        let stride = (px_w * 4) as i32;
        let Ok((buffer, canvas)) = self.state.pool.create_buffer(
            px_w as i32,
            px_h as i32,
            stride,
            wl_shm::Format::Argb8888,
        ) else {
            return;
        };

        let dst = &mut canvas[..pixel_bytes];
        for (src_px, dst_px) in rgba_premultiplied[..pixel_bytes]
            .chunks_exact(4)
            .zip(dst.chunks_exact_mut(4))
        {
            dst_px[0] = src_px[2]; // B
            dst_px[1] = src_px[1]; // G
            dst_px[2] = src_px[0]; // R
            dst_px[3] = src_px[3]; // A
        }

        if self.state.last_input_rects != input_rects {
            if let Ok(region) = Region::new(&self.state.compositor_state) {
                for r in input_rects {
                    region.add(r.x, r.y, r.width, r.height);
                }
                if let Some(surface) = self.state.wl_surface() {
                    surface.set_input_region(Some(region.wl_region()));
                }
            }
            self.state.last_input_rects.clear();
            self.state.last_input_rects.extend_from_slice(input_rects);
        }

        let qh = self.event_queue.handle();
        let request_frame = !input_rects.is_empty();
        if let Some(surface) = self.state.wl_surface() {
            if let Some(viewport) = self.state.main_viewport.as_ref() {
                surface.set_buffer_scale(1);
                viewport
                    .set_destination(logical_width.max(1) as i32, logical_height.max(1) as i32);
            } else {
                let int_scale = (px_w / logical_width.max(1)).clamp(1, 4);
                surface.set_buffer_scale(int_scale as i32);
            }
            let _ = buffer.attach_to(surface);
            surface.damage_buffer(0, 0, px_w as i32, px_h as i32);
            if request_frame {
                surface.frame(&qh, surface.clone());
            }
            surface.commit();
        }
        self.state.frame_callback_pending = request_frame;
        let _ = self.conn.flush();

        if matches!(self.state.surface_mode, WaylandSurfaceMode::Xdg(_)) {
            self.ensure_gnome_window_registered();
        }
    }

    fn poll_events(&mut self) -> Vec<PlatformEvent> {
        let _ = self.conn.flush();
        if let Some(guard) = self.conn.prepare_read() {
            let _ = guard.read();
        }
        let _ = self.event_queue.dispatch_pending(&mut self.state);

        let (_, kde_gen) = self.state.kde_order_snapshot();
        let kde_order_changed = kde_gen != self.state.last_kde_order_gen;
        if self.state.outputs_dirty || kde_order_changed {
            self.state.outputs_dirty = false;
            if kde_order_changed && self.state.preferred_monitor.is_none() {
                self.state.session_monitor_override = None;
            }
            self.state.refresh_monitors();
            self.apply_selected_monitor(true);
        }

        if self.state.closed {
            self.state.pending_events.push(PlatformEvent::CloseRequested);
        }

        std::mem::take(&mut self.state.pending_events)
    }

    fn global_cursor_position(&mut self) -> Option<(f32, f32)> {
        if let Some(helper) = self.state.gnome_helper.as_mut() {
            if let Some(pos) = helper.get_cursor_position() {
                return Some(pos);
            }
        }
        if let Some(kwin) = self.state.kwin_helper.as_ref() {
            if let Some(pos) = kwin.cursor_position() {
                return Some(pos);
            }
        }
        None
    }

    fn set_laser_overlay(&mut self, pos: Option<(i32, i32)>) {
        self.set_laser_overlay_impl(pos);
    }

    fn has_laser_overlay(&self) -> bool {
        self.state.laser.is_some() || self.state.gnome_laser_visible
    }

    fn is_fullscreen_active(&mut self) -> bool {
        if let Some(helper) = self.state.gnome_helper.as_mut() {
            return helper.is_fullscreen_active();
        }
        if let Some(kwin) = self.state.kwin_helper.as_ref() {
            return kwin.is_fullscreen_active(self.state.screen_bounds);
        }
        false
    }

    fn active_window_rect(&mut self) -> Option<ScreenBounds> {
        if let Some(helper) = self.state.gnome_helper.as_mut() {
            return helper.get_active_window_rect();
        }
        if let Some(kwin) = self.state.kwin_helper.as_mut() {
            return kwin.active_window_rect();
        }
        None
    }

    fn perch_window_near(
        &mut self,
        x: i32,
        y: i32,
        pet_width: u32,
        pet_height: u32,
    ) -> Option<ScreenBounds> {
        if let Some(helper) = self.state.gnome_helper.as_mut() {
            return helper.find_perch_window_at(x, y, pet_width as i32, pet_height as i32);
        }
        if let Some(kwin) = self.state.kwin_helper.as_mut() {
            return kwin.find_perch_window_at(
                x,
                y,
                pet_width,
                pet_height,
                self.state.screen_bounds,
            );
        }
        None
    }

    fn set_window_perch_anchor(&mut self, anchor: Option<WindowPerchAnchor>) {
        if let Some(kwin) = self.state.kwin_helper.as_mut() {
            kwin.set_window_perch_anchor(anchor);
            return;
        }
        let same_key = match (self.state.gnome_anchor, anchor) {
            (Some(a), Some(b)) => {
                a.offset_x == b.offset_x
                    && a.offset_y == b.offset_y
                    && a.pet_width == b.pet_width
                    && a.pet_height == b.pet_height
            }
            (None, None) => true,
            _ => false,
        };
        if same_key && (anchor.is_none() || self.state.gnome_anchor_active) {
            return;
        }
        self.state.gnome_anchor = anchor;
        if anchor.is_some() && !self.state.gnome_registered {
            self.ensure_gnome_window_registered();
        }
        self.sync_gnome_anchor();
    }

    fn open_popup(&mut self, config: PopupConfig) -> bool {
        self.open_popup_impl(config)
    }

    fn close_popup(&mut self) {
        if self.state.popup.take().is_some() {
            let _ = self.conn.flush();
        }
    }

    fn is_popup_open(&self) -> bool {
        self.state.popup.is_some()
    }

    fn popup_ready_to_present(&self) -> bool {
        self.state
            .popup
            .as_ref()
            .map(|p| p.configured && !p.frame_callback_pending)
            .unwrap_or(false)
    }

    fn popup_scale_factor(&self) -> f32 {
        self.popup_scale_factor_impl()
    }

    fn present_popup(
        &mut self,
        logical_width: u32,
        logical_height: u32,
        buffer_width: u32,
        buffer_height: u32,
        rgba_premultiplied: &[u8],
    ) {
        self.present_popup_impl(
            logical_width,
            logical_height,
            buffer_width,
            buffer_height,
            rgba_premultiplied,
        );
    }
}
