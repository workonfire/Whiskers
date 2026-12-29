use std::time::Duration;

use smithay_client_toolkit::{
    compositor::{CompositorState, Region},
    shell::{
        WaylandSurface,
        wlr_layer::{Anchor, KeyboardInteractivity, Layer, LayerSurface},
        xdg::{XdgPositioner, XdgSurface, popup::Popup},
    },
    shm::slot::SlotPool,
};
use smithay_client_toolkit::reexports::client::QueueHandle;
use smithay_client_toolkit::reexports::client::protocol::{wl_shm, wl_surface::WlSurface};
use smithay_client_toolkit::reexports::protocols::wp::{
    fractional_scale::v1::client::wp_fractional_scale_v1::WpFractionalScaleV1,
    viewporter::client::wp_viewport::WpViewport,
};
use smithay_client_toolkit::reexports::protocols::xdg::shell::client::xdg_positioner::{
    Anchor as XdgAnchor, ConstraintAdjustment, Gravity as XdgGravity,
};
use whiskers_core::{ScreenBounds, monitor_at_point, select_monitor};

use crate::{LASER_OVERLAY_SIZE, PopupConfig, laser_dot_bgra_premultiplied};

use super::WaylandPetWindow;
use super::state::{FractionalScaleTarget, WaylandAppState, WaylandSurfaceMode};

pub(super) fn present_shm_surface(
    pool: &mut SlotPool,
    pool_multiplier: usize,
    surface: &WlSurface,
    viewport: Option<&WpViewport>,
    qh: &QueueHandle<WaylandAppState>,
    logical_size: (u32, u32),
    buffer_size: (u32, u32),
    rgba_premultiplied: &[u8],
    request_frame: bool,
) -> bool {
    let px_w = buffer_size.0.max(1);
    let px_h = buffer_size.1.max(1);
    let pixel_bytes = (px_w * px_h * 4) as usize;
    if rgba_premultiplied.len() < pixel_bytes {
        return false;
    }
    let needed = pixel_bytes * pool_multiplier;
    if pool.len() < needed {
        let _ = pool.resize(needed);
    }

    let stride = (px_w * 4) as i32;
    let Ok((buffer, canvas)) =
        pool.create_buffer(px_w as i32, px_h as i32, stride, wl_shm::Format::Argb8888)
    else {
        return false;
    };

    crate::rgba_to_bgra_into(&rgba_premultiplied[..pixel_bytes], &mut canvas[..pixel_bytes]);

    if let Some(vp) = viewport {
        surface.set_buffer_scale(1);
        vp.set_destination(logical_size.0.max(1) as i32, logical_size.1.max(1) as i32);
    } else {
        let int_scale = (px_w / logical_size.0.max(1)).clamp(1, 4);
        surface.set_buffer_scale(int_scale as i32);
    }
    let _ = buffer.attach_to(surface);
    surface.damage_buffer(0, 0, px_w as i32, px_h as i32);
    if request_frame {
        surface.frame(qh, surface.clone());
    }
    surface.commit();
    true
}

pub(super) struct ActiveWaylandPopup {
    pub(super) fractional_scale_obj: Option<WpFractionalScaleV1>,
    pub(super) viewport: Option<WpViewport>,
    pub(super) popup: Popup,
    pub(super) pool: SlotPool,
    pub(super) width: u32,
    pub(super) height: u32,
    pub(super) integer_scale: Option<i32>,
    pub(super) fractional_scale: Option<f32>,
    pub(super) configured: bool,
    pub(super) frame_callback_pending: bool,
}

impl Drop for ActiveWaylandPopup {
    fn drop(&mut self) {
        if let Some(fs) = self.fractional_scale_obj.take() {
            fs.destroy();
        }
        if let Some(vp) = self.viewport.take() {
            vp.destroy();
        }
    }
}

pub(super) struct ActiveWaylandLaser {
    pub(super) layer: LayerSurface,
    pub(super) pool: SlotPool,
    pub(super) monitor_id: String,
    pub(super) monitor_bounds: ScreenBounds,
    pub(super) configured: bool,
    pub(super) presented: bool,
    pub(super) last_local_pos: (i32, i32),
}

pub(super) fn present_laser_buffer(laser: &mut ActiveWaylandLaser, compositor: &CompositorState) {
    let size = LASER_OVERLAY_SIZE;
    let stride = (size * 4) as i32;
    let Ok((buffer, canvas)) = laser.pool.create_buffer(
        size as i32,
        size as i32,
        stride,
        wl_shm::Format::Argb8888,
    ) else {
        return;
    };
    let pixels = laser_dot_bgra_premultiplied(size);
    let len = pixels.len().min(canvas.len());
    canvas[..len].copy_from_slice(&pixels[..len]);

    let surface = laser.layer.wl_surface();
    if let Ok(empty_region) = Region::new(compositor) {
        surface.set_input_region(Some(empty_region.wl_region()));
    }
    let _ = buffer.attach_to(surface);
    surface.damage_buffer(0, 0, size as i32, size as i32);
    surface.commit();
    laser.presented = true;
}

impl WaylandPetWindow {
    pub(super) fn set_laser_overlay_impl(&mut self, pos: Option<(i32, i32)>) {
        if let Some(layer_shell) = self.state.layer_shell.as_ref() {
            let Some((gx, gy)) = pos else {
                if self.state.laser.take().is_some() {
                    let _ = self.conn.flush();
                }
                return;
            };

            let target = monitor_at_point(&self.state.monitors, gx as f32, gy as f32)
                .or_else(|| {
                    select_monitor(&self.state.monitors, self.state.active_monitor_id.as_deref())
                })
                .cloned();
            let (mon_id, mon_bounds) = match &target {
                Some(m) => (m.id.clone(), m.bounds),
                None => ("default".to_string(), self.state.screen_bounds),
            };
            let local_x = gx - mon_bounds.x;
            let local_y = gy - mon_bounds.y;
            let half = (LASER_OVERLAY_SIZE / 2) as i32;

            let needs_recreate = self
                .state
                .laser
                .as_ref()
                .map(|l| l.monitor_id != mon_id || l.monitor_bounds != mon_bounds)
                .unwrap_or(true);

            if needs_recreate {
                let qh = self.event_queue.handle();
                let wl_surface = self.state.compositor_state.create_surface(&qh);
                let wl_output = self
                    .state
                    .output_handles
                    .iter()
                    .find(|(id, _)| id == &mon_id)
                    .map(|(_, out)| out);
                let layer = layer_shell.create_layer_surface(
                    &qh,
                    wl_surface,
                    Layer::Overlay,
                    Some("whiskers-laser"),
                    wl_output,
                );
                layer.set_anchor(Anchor::TOP | Anchor::LEFT);
                layer.set_size(LASER_OVERLAY_SIZE, LASER_OVERLAY_SIZE);
                layer.set_exclusive_zone(-1);
                layer.set_keyboard_interactivity(KeyboardInteractivity::None);
                layer.set_margin(local_y - half, 0, 0, local_x - half);
                if let Ok(empty_region) = Region::new(&self.state.compositor_state) {
                    layer
                        .wl_surface()
                        .set_input_region(Some(empty_region.wl_region()));
                }
                layer.commit();

                let pool_bytes = (LASER_OVERLAY_SIZE * LASER_OVERLAY_SIZE * 4 * 2) as usize;
                let Ok(pool) = SlotPool::new(pool_bytes.max(16_384), &self.state.shm) else {
                    return;
                };
                self.state.laser = Some(ActiveWaylandLaser {
                    layer,
                    pool,
                    monitor_id: mon_id,
                    monitor_bounds: mon_bounds,
                    configured: false,
                    presented: false,
                    last_local_pos: (local_x, local_y),
                });
                let _ = self.event_queue.roundtrip(&mut self.state);
                let _ = self.conn.flush();
                return;
            }

            if let Some(laser) = self.state.laser.as_mut() {
                if laser.last_local_pos != (local_x, local_y) {
                    laser.last_local_pos = (local_x, local_y);
                    laser.layer.set_margin(local_y - half, 0, 0, local_x - half);
                    if laser.configured && !laser.presented {
                        present_laser_buffer(laser, &self.state.compositor_state);
                    } else {
                        laser.layer.wl_surface().commit();
                    }
                    let _ = self.conn.flush();
                } else if laser.configured && !laser.presented {
                    present_laser_buffer(laser, &self.state.compositor_state);
                    let _ = self.conn.flush();
                }
            }
            return;
        }

        if let Some(helper) = self.state.gnome_helper.as_mut() {
            match pos {
                Some((gx, gy)) => {
                    if !self.state.gnome_laser_visible || self.state.gnome_laser_pos != (gx, gy) {
                        if helper.set_laser_overlay(true, gx, gy) {
                            self.state.gnome_laser_visible = true;
                            self.state.gnome_laser_pos = (gx, gy);
                        }
                    }
                }
                None => {
                    if self.state.gnome_laser_visible {
                        let _ = helper.set_laser_overlay(false, 0, 0);
                        self.state.gnome_laser_visible = false;
                        self.state.gnome_laser_pos = (i32::MIN, i32::MIN);
                    }
                }
            }
        }
    }

    pub(super) fn popup_scale_factor_impl(&self) -> f32 {
        let int_scale = self
            .state
            .popup
            .as_ref()
            .and_then(|p| p.integer_scale)
            .unwrap_or(self.state.surface_scale)
            .clamp(1, 4) as f32;
        if self.state.viewporter.is_some() {
            self.state
                .popup
                .as_ref()
                .and_then(|p| p.fractional_scale)
                .or(self.state.main_fractional_scale)
                .unwrap_or(int_scale)
                .clamp(1.0, 4.0)
        } else {
            int_scale
        }
    }

    pub(super) fn open_popup_impl(&mut self, config: PopupConfig) -> bool {
        let Some(xdg_shell) = self.state.xdg_shell.as_ref() else {
            return false;
        };

        self.state.popup = None;

        let Ok(positioner) = XdgPositioner::new(xdg_shell) else {
            return false;
        };
        positioner.set_size(config.width.max(1) as i32, config.height.max(1) as i32);
        positioner.set_anchor_rect(
            config.anchor_x,
            config.anchor_y,
            config.anchor_width.max(1),
            config.anchor_height.max(1),
        );
        positioner.set_anchor(XdgAnchor::Top);
        positioner.set_gravity(XdgGravity::Top);
        positioner.set_offset(0, 4);
        positioner.set_constraint_adjustment(
            ConstraintAdjustment::FlipY
                | ConstraintAdjustment::FlipX
                | ConstraintAdjustment::SlideX
                | ConstraintAdjustment::SlideY,
        );

        let qh = self.event_queue.handle();
        let wl_surface = self.state.compositor_state.create_surface(&qh);
        let viewport = self
            .state
            .viewporter
            .as_ref()
            .map(|vp| vp.get_viewport(&wl_surface, &qh, ()));
        let fractional_scale_obj = self
            .state
            .fractional_scale_manager
            .as_ref()
            .map(|mgr| mgr.get_fractional_scale(&wl_surface, &qh, FractionalScaleTarget::Popup));
        let parent_xdg = match &self.state.surface_mode {
            WaylandSurfaceMode::Xdg(win) => Some(win.xdg_surface()),
            WaylandSurfaceMode::Layer(_) | WaylandSurfaceMode::Pending => None,
        };

        let Ok(popup) = Popup::from_surface(parent_xdg, &positioner, &qh, wl_surface, xdg_shell)
        else {
            if let Some(fs) = fractional_scale_obj {
                fs.destroy();
            }
            if let Some(vp) = viewport {
                vp.destroy();
            }
            return false;
        };

        if let WaylandSurfaceMode::Layer(layer) = &self.state.surface_mode {
            layer.get_popup(popup.xdg_popup());
        }

        if let (Some(seat), Some((serial, at))) = (
            self.state.active_seat.as_ref(),
            self.state.last_right_press_serial,
        ) {
            if at.elapsed() < Duration::from_secs(2) {
                popup.xdg_popup().grab(seat, serial);
            }
        }

        let initial_scale = self.popup_scale_factor_impl();
        let est_w = (config.width as f32 * initial_scale).ceil().max(1.0) as usize;
        let est_h = (config.height as f32 * initial_scale).ceil().max(1.0) as usize;
        let pool_bytes = est_w * est_h * 4 * 2;
        let Ok(pool) = SlotPool::new(pool_bytes.max(131_072), &self.state.shm) else {
            if let Some(fs) = fractional_scale_obj {
                fs.destroy();
            }
            if let Some(vp) = viewport {
                vp.destroy();
            }
            return false;
        };

        popup.wl_surface().commit();

        self.state.popup = Some(ActiveWaylandPopup {
            fractional_scale_obj,
            viewport,
            popup,
            pool,
            width: config.width,
            height: config.height,
            integer_scale: None,
            fractional_scale: None,
            configured: false,
            frame_callback_pending: false,
        });
        let _ = self.conn.flush();
        true
    }

    pub(super) fn present_popup_impl(
        &mut self,
        logical_width: u32,
        logical_height: u32,
        buffer_width: u32,
        buffer_height: u32,
        rgba_premultiplied: &[u8],
    ) {
        let Some(popup_state) = self.state.popup.as_mut() else {
            return;
        };
        if !popup_state.configured {
            return;
        }
        let qh = self.event_queue.handle();
        let surface = popup_state.popup.wl_surface();
        if !present_shm_surface(
            &mut popup_state.pool,
            2,
            surface,
            popup_state.viewport.as_ref(),
            &qh,
            (logical_width, logical_height),
            (buffer_width, buffer_height),
            rgba_premultiplied,
            true,
        ) {
            return;
        }
        popup_state.frame_callback_pending = true;
        popup_state.width = logical_width;
        popup_state.height = logical_height;
        let _ = self.conn.flush();
    }
}
