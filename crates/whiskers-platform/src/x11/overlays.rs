use x11rb::connection::Connection;
use x11rb::protocol::shape::{ConnectionExt as ShapeExt, SK, SO};
use x11rb::protocol::xproto::{
    ClipOrdering, ConfigureWindowAux, ConnectionExt, CreateGCAux, CreateWindowAux, EventMask,
    GrabMode, ImageFormat, WindowClass,
};

use crate::{LASER_OVERLAY_SIZE, PlatformEvent, PopupConfig, laser_dot_bgra_premultiplied};

use super::X11PetWindow;

pub(super) struct ActiveX11Popup {
    pub(super) window: u32,
    pub(super) gc: u32,
    pub(super) width: u32,
    pub(super) height: u32,
    pub(super) scratch_bgra: Vec<u8>,
}

pub(super) struct ActiveX11Laser {
    pub(super) window: u32,
    pub(super) gc: u32,
    pub(super) last_pos: (i32, i32),
}

impl X11PetWindow {
    pub(super) fn destroy_popup_inner(&mut self) {
        if let Some(p) = self.popup.take() {
            let _ = self.conn.ungrab_pointer(x11rb::CURRENT_TIME);
            let _ = self.conn.free_gc(p.gc);
            let _ = self.conn.destroy_window(p.window);
            let _ = self.conn.flush();
        }
    }

    pub(super) fn destroy_laser_inner(&mut self) {
        if let Some(l) = self.laser.take() {
            let _ = self.conn.free_gc(l.gc);
            let _ = self.conn.destroy_window(l.window);
            let _ = self.conn.flush();
        }
    }

    pub(super) fn open_popup_impl(&mut self, config: PopupConfig) -> bool {
        self.destroy_popup_inner();
        let Ok(popup_win) = self.conn.generate_id() else {
            return false;
        };
        let Ok(popup_gc) = self.conn.generate_id() else {
            return false;
        };

        let anchor_cx = self.position.0 + config.anchor_x + config.anchor_width / 2;
        let anchor_top = self.position.1 + config.anchor_y;
        let anchor_bottom = anchor_top + config.anchor_height;

        let min_x = self.bounds.x + 6;
        let max_x = (self.bounds.x + self.bounds.width - config.width as i32 - 6).max(min_x);
        let gx = (anchor_cx - (config.width as i32) / 2).clamp(min_x, max_x);

        let above_y = anchor_top - config.height as i32 + 4;
        let below_y = anchor_bottom - 4;
        let gy = if above_y >= self.bounds.y + 6 {
            above_y
        } else {
            let max_y = (self.bounds.y + self.bounds.height - config.height as i32 - 6)
                .max(self.bounds.y + 6);
            below_y.clamp(self.bounds.y + 6, max_y)
        };

        let event_mask = EventMask::EXPOSURE
            | EventMask::BUTTON_PRESS
            | EventMask::BUTTON_RELEASE
            | EventMask::POINTER_MOTION
            | EventMask::LEAVE_WINDOW
            | EventMask::KEY_PRESS;

        let aux = CreateWindowAux::new()
            .background_pixel(0)
            .border_pixel(0)
            .colormap(self.colormap)
            .override_redirect(1)
            .event_mask(event_mask);

        if self
            .conn
            .create_window(
                self.depth,
                popup_win,
                self.root,
                gx as i16,
                gy as i16,
                config.width as u16,
                config.height as u16,
                0,
                WindowClass::INPUT_OUTPUT,
                self.visual,
                &aux,
            )
            .is_err()
        {
            return false;
        }
        if self
            .conn
            .create_gc(popup_gc, popup_win, &CreateGCAux::new())
            .is_err()
        {
            let _ = self.conn.destroy_window(popup_win);
            return false;
        }

        let _ = self.conn.map_window(popup_win);
        let grab_mask = EventMask::BUTTON_PRESS
            | EventMask::BUTTON_RELEASE
            | EventMask::POINTER_MOTION
            | EventMask::LEAVE_WINDOW;
        let _ = self.conn.grab_pointer(
            true,
            popup_win,
            grab_mask,
            GrabMode::ASYNC,
            GrabMode::ASYNC,
            x11rb::NONE,
            x11rb::NONE,
            x11rb::CURRENT_TIME,
        );
        let _ = self.conn.flush();

        self.popup = Some(ActiveX11Popup {
            window: popup_win,
            gc: popup_gc,
            width: config.width,
            height: config.height,
            scratch_bgra: vec![0u8; (config.width * config.height * 4) as usize],
        });
        self.pending_events.push(PlatformEvent::PopupConfigured {
            x: gx - self.position.0,
            y: gy - self.position.1,
            width: config.width,
            height: config.height,
        });
        true
    }

    pub(super) fn set_laser_overlay_impl(&mut self, pos: Option<(i32, i32)>) {
        let Some((gx, gy)) = pos else {
            self.destroy_laser_inner();
            return;
        };
        let half = (LASER_OVERLAY_SIZE / 2) as i32;
        let wx = gx - half;
        let wy = gy - half;

        if let Some(l) = self.laser.as_mut() {
            if l.last_pos != (wx, wy) {
                l.last_pos = (wx, wy);
                let _ = self.conn.configure_window(
                    l.window,
                    &ConfigureWindowAux::new().x(wx).y(wy),
                );
                let _ = self.conn.flush();
            }
            return;
        }

        let Ok(laser_win) = self.conn.generate_id() else {
            return;
        };
        let Ok(laser_gc) = self.conn.generate_id() else {
            return;
        };
        let aux = CreateWindowAux::new()
            .background_pixel(0)
            .border_pixel(0)
            .colormap(self.colormap)
            .override_redirect(1);
        if self
            .conn
            .create_window(
                self.depth,
                laser_win,
                self.root,
                wx as i16,
                wy as i16,
                LASER_OVERLAY_SIZE as u16,
                LASER_OVERLAY_SIZE as u16,
                0,
                WindowClass::INPUT_OUTPUT,
                self.visual,
                &aux,
            )
            .is_err()
        {
            return;
        }
        if self
            .conn
            .create_gc(laser_gc, laser_win, &CreateGCAux::new())
            .is_err()
        {
            let _ = self.conn.destroy_window(laser_win);
            return;
        }
        // Empty input shape makes the laser dot 100% click-through.
        let _ = self.conn.shape_rectangles(
            SO::SET,
            SK::INPUT,
            ClipOrdering::UNSORTED,
            laser_win,
            0,
            0,
            &[],
        );
        let _ = self.conn.map_window(laser_win);
        let pixels = laser_dot_bgra_premultiplied(LASER_OVERLAY_SIZE);
        let _ = self.conn.put_image(
            ImageFormat::Z_PIXMAP,
            laser_win,
            laser_gc,
            LASER_OVERLAY_SIZE as u16,
            LASER_OVERLAY_SIZE as u16,
            0,
            0,
            0,
            self.depth,
            &pixels,
        );
        let _ = self.conn.flush();
        self.laser = Some(ActiveX11Laser {
            window: laser_win,
            gc: laser_gc,
            last_pos: (wx, wy),
        });
    }

    pub(super) fn present_popup_impl(
        &mut self,
        logical_width: u32,
        logical_height: u32,
        buffer_width: u32,
        buffer_height: u32,
        rgba_premultiplied: &[u8],
    ) {
        let Some(p) = self.popup.as_mut() else {
            return;
        };
        let w = buffer_width.min(logical_width).min(p.width);
        let h = buffer_height.min(logical_height).min(p.height);
        let pixel_bytes = (buffer_width * buffer_height * 4) as usize;
        if rgba_premultiplied.len() < pixel_bytes {
            return;
        }
        if p.scratch_bgra.len() != pixel_bytes {
            p.scratch_bgra.resize(pixel_bytes, 0);
        }
        for (src, dst) in rgba_premultiplied[..pixel_bytes]
            .chunks_exact(4)
            .zip(p.scratch_bgra.chunks_exact_mut(4))
        {
            dst[0] = src[2];
            dst[1] = src[1];
            dst[2] = src[0];
            dst[3] = src[3];
        }
        let _ = self.conn.put_image(
            ImageFormat::Z_PIXMAP,
            p.window,
            p.gc,
            w as u16,
            h as u16,
            0,
            0,
            0,
            self.depth,
            &p.scratch_bgra,
        );
        let _ = self.conn.flush();
    }
}
