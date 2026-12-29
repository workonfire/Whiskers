use x11rb::protocol::xproto::{AtomEnum, ConnectionExt, MapState};
use whiskers_core::ScreenBounds;

use crate::{WindowPerchAnchor, is_perch_occluded_by};

use super::{X11PetWindow, intern};

impl X11PetWindow {
    fn is_latched_window_occluded(&self, latched: u32, latched_rect: ScreenBounds) -> bool {
        if self.net_client_list_stacking == 0 {
            return false;
        }
        let Ok(cookie) = self.conn.get_property(
            false,
            self.root,
            self.net_client_list_stacking,
            AtomEnum::WINDOW,
            0,
            256,
        ) else {
            return false;
        };
        let Ok(reply) = cookie.reply() else {
            return false;
        };
        let Some(vals) = reply.value32() else {
            return false;
        };
        // `_NET_CLIENT_LIST_STACKING` is bottom-to-top; windows after `latched` are stacked above it.
        let mut seen_latched = false;
        for win in vals {
            if win == latched {
                seen_latched = true;
                continue;
            }
            if !seen_latched || self.is_own_window(win) {
                continue;
            }
            if let Some(above_rect) = self.query_window_rect(win) {
                if is_perch_occluded_by(latched_rect, self.latched_anchor, above_rect) {
                    return true;
                }
            }
        }
        false
    }

    fn query_window_rect(&self, win: u32) -> Option<ScreenBounds> {
        if win == 0 || self.is_own_window(win) {
            return None;
        }
        let attrs = self.conn.get_window_attributes(win).ok()?.reply().ok()?;
        if attrs.map_state != MapState::VIEWABLE {
            return None;
        }
        let geom = self.conn.get_geometry(win).ok()?.reply().ok()?;
        let trans = self
            .conn
            .translate_coordinates(win, self.root, 0, 0)
            .ok()?
            .reply()
            .ok()?;
        let w = geom.width as i32;
        let h = geom.height as i32;
        if w > 0 && h > 0 {
            Some(ScreenBounds::new(trans.dst_x as i32, trans.dst_y as i32, w, h))
        } else {
            None
        }
    }

    pub(super) fn is_fullscreen_active_impl(&mut self) -> bool {
        let active_atom = intern(&self.conn, b"_NET_ACTIVE_WINDOW");
        let wm_state_atom = intern(&self.conn, b"_NET_WM_STATE");
        let fs_atom = intern(&self.conn, b"_NET_WM_STATE_FULLSCREEN");
        if active_atom == 0 || wm_state_atom == 0 || fs_atom == 0 {
            return false;
        }
        let Ok(cookie) =
            self.conn
                .get_property(false, self.root, active_atom, AtomEnum::WINDOW, 0, 1)
        else {
            return false;
        };
        let Ok(reply) = cookie.reply() else {
            return false;
        };
        let Some(active_win) = reply.value32().and_then(|mut it| it.next()) else {
            return false;
        };
        if active_win == 0 || active_win == self.window {
            return false;
        }
        let Ok(st_cookie) =
            self.conn
                .get_property(false, active_win, wm_state_atom, AtomEnum::ATOM, 0, 16)
        else {
            return false;
        };
        let Ok(st_reply) = st_cookie.reply() else {
            return false;
        };
        st_reply
            .value32()
            .map(|mut it| it.any(|a| a == fs_atom))
            .unwrap_or(false)
    }

    pub(super) fn active_window_rect_impl(&mut self) -> Option<ScreenBounds> {
        if let Some(latched) = self.latched_window {
            if let Some(rect) = self.query_window_rect(latched) {
                if self.is_latched_window_occluded(latched, rect) {
                    self.latched_window = None;
                    self.latched_anchor = None;
                    return None;
                }
                return Some(rect);
            }
            self.latched_window = None;
            self.latched_anchor = None;
            return None;
        }
        let active_atom = self.net_active_window;
        if active_atom == 0 {
            return None;
        }
        let reply = self
            .conn
            .get_property(false, self.root, active_atom, AtomEnum::WINDOW, 0, 1)
            .ok()?
            .reply()
            .ok()?;
        let active_win = reply.value32()?.next()?;
        if active_win == 0 {
            self.last_active_window = None;
            return None;
        }
        if self.is_own_window(active_win) {
            return self
                .last_active_window
                .and_then(|win| self.query_window_rect(win));
        }
        self.last_active_window = Some(active_win);
        self.query_window_rect(active_win)
    }

    pub(super) fn perch_window_near_impl(
        &mut self,
        x: i32,
        y: i32,
        pet_height: u32,
    ) -> Option<ScreenBounds> {
        if self.net_client_list_stacking != 0
            && let Ok(cookie) = self.conn.get_property(
                false,
                self.root,
                self.net_client_list_stacking,
                AtomEnum::WINDOW,
                0,
                256,
            )
            && let Ok(reply) = cookie.reply()
            && let Some(vals) = reply.value32()
        {
            let windows: Vec<u32> = vals.collect();
            let candidates = windows
                .into_iter()
                .rev()
                .filter_map(|win| self.query_window_rect(win).map(|rect| (win, rect)));
            if let Some((win, rect)) =
                crate::find_perch_candidate(candidates, x, y, pet_height, self.bounds, false)
            {
                self.candidate_perch_window = Some((win, rect));
                return Some(rect);
            }
        }
        self.candidate_perch_window = None;
        self.active_window_rect_impl()
    }

    pub(super) fn set_window_perch_anchor_impl(&mut self, anchor: Option<WindowPerchAnchor>) {
        let Some(anchor) = anchor else {
            self.latched_window = None;
            self.latched_anchor = None;
            return;
        };
        self.latched_anchor = Some(anchor);
        if self.latched_window.is_some() {
            return;
        }
        let target = anchor.target_rect;
        if let Some((win, rect)) = self.candidate_perch_window
            && crate::rects_nearly_equal(rect, target)
        {
            self.latched_window = Some(win);
            return;
        }
        if let Some(win) = self.last_active_window {
            self.latched_window = Some(win);
        }
    }
}
