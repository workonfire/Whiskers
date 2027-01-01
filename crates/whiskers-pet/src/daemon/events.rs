use std::time::{Duration, Instant};

use whiskers_core::PetState;
use whiskers_platform::{MouseButton, PlatformEvent};

use crate::cli::reap_finished_children;
use crate::ipc_server::{DaemonCommand, dispatch_quick_menu_action};
use crate::pacing::{
    DRAG_PERCH_PROBE_INTERVAL, active_window_poll_interval, cursor_poll_interval,
};

use super::DaemonApp;

impl DaemonApp {
    pub(super) fn poll_background_checks(&mut self) {
        if !self.ui_children.is_empty()
            && self.last_child_reap.elapsed() >= Duration::from_millis(500)
        {
            reap_finished_children(&mut self.ui_children);
            self.last_child_reap = Instant::now();
        }

        if self.settings.auto_hide_fullscreen
            && self.last_fs_check.elapsed() >= Duration::from_millis(500)
        {
            self.fullscreen_hidden = self.window.is_fullscreen_active();
            self.last_fs_check = Instant::now();
        } else if !self.settings.auto_hide_fullscreen {
            self.fullscreen_hidden = false;
        }

        let music_playing = self.settings.react_to_music && self.media_monitor.is_playing();
        if self.sim.is_music_playing() != music_playing {
            self.sim.set_music_playing(music_playing);
            self.tray_dirty = true;
        }

        let effectively_hidden = self.manual_hidden || self.fullscreen_hidden;
        if !self.settings.sit_on_windows {
            self.sim.set_active_window(None);
        } else if !self.sim.is_dragging() && !matches!(self.sim.state, PetState::Falling) {
            if let Some(interval) = active_window_poll_interval(
                &self.sim,
                self.settings.sit_on_windows,
                effectively_hidden,
            ) {
                if interval.is_zero() || self.last_win_check.elapsed() >= interval {
                    self.sim.set_active_window(self.window.active_window_rect());
                    self.last_win_check = Instant::now();
                }
            }
        }
    }

    pub(super) fn poll_platform_events(
        &mut self,
        pointer_dt: f32,
        effectively_hidden: bool,
    ) -> Option<(f32, f32)> {
        let mut pending_drag_move: Option<(f32, f32)> = None;
        for ev in self.window.poll_events() {
            match ev {
                PlatformEvent::PointerDown {
                    local_x,
                    local_y,
                    global_x,
                    global_y,
                    button: MouseButton::Left,
                } => {
                    if self.quick_menu.is_open() {
                        self.window.close_popup();
                        self.quick_menu.mark_closed();
                    }
                    if !effectively_hidden {
                        self.sim
                            .on_pointer_down(local_x, local_y, global_x, global_y);
                        pending_drag_move = None;
                    }
                }
                PlatformEvent::PointerDown {
                    button: MouseButton::Right,
                    ..
                } => {
                    if !effectively_hidden {
                        let _ = self.cmd_tx.send(DaemonCommand::OpenQuickMenu);
                    }
                }
                PlatformEvent::PopupConfigured {
                    x,
                    y,
                    width,
                    height,
                } => {
                    self.quick_menu.on_configured(x, y, width, height);
                }
                PlatformEvent::PopupPointerMove { local_x, local_y } => {
                    self.quick_menu.on_pointer_move(local_x, local_y);
                }
                PlatformEvent::PopupPointerLeave => {
                    self.quick_menu.on_pointer_leave();
                }
                PlatformEvent::PopupPointerDown {
                    local_x,
                    local_y,
                    button: MouseButton::Left,
                } => {
                    self.quick_menu.on_pointer_down(local_x, local_y);
                }
                PlatformEvent::PopupPointerDown {
                    button: MouseButton::Right,
                    ..
                } => {
                    self.window.close_popup();
                    self.quick_menu.mark_closed();
                }
                PlatformEvent::PopupPointerUp {
                    local_x,
                    local_y,
                    button: MouseButton::Left,
                } => {
                    if let Some(action) = self.quick_menu.on_pointer_up(local_x, local_y) {
                        if action.closes_menu() {
                            self.window.close_popup();
                            self.quick_menu.mark_closed();
                        }
                        dispatch_quick_menu_action(action, &self.cmd_tx);
                    }
                }
                PlatformEvent::PopupClosed => {
                    self.quick_menu.mark_closed();
                }
                PlatformEvent::PointerUp {
                    button: MouseButton::Left,
                } => {
                    if self.sim.is_dragging() {
                        let drop_pos = self
                            .window
                            .global_cursor_position()
                            .or(pending_drag_move)
                            .or_else(|| self.sim.last_cursor().map(|c| (c.x, c.y)));
                        if !effectively_hidden
                            && let Some((gx, gy)) = drop_pos
                        {
                            if !self.sim.bounds.contains_point(gx, gy)
                                && self.window.focus_monitor_at(gx, gy)
                            {
                                self.sim.transfer_drag_to_bounds(
                                    self.window.screen_bounds(),
                                    gx,
                                    gy,
                                );
                                let (wx, wy) = self.sim.window_position();
                                self.window.set_position(wx, wy);
                                self.last_render_at = None;
                                self.force_present = true;
                            } else {
                                self.sim.on_pointer_move(gx, gy, pointer_dt);
                            }
                        }
                        if self.settings.sit_on_windows && !effectively_hidden {
                            let (px, py) = self.sim.perch_probe_point();
                            self.sim.set_active_window(self.window.perch_window_near(
                                px,
                                py,
                                self.sim.size.0,
                                self.sim.size.1,
                            ));
                            self.last_perch_probe = Instant::now();
                        }
                        pending_drag_move = None;
                        self.sim.on_pointer_up();
                    }
                }
                PlatformEvent::PointerMove {
                    global_x, global_y, ..
                } => {
                    if !effectively_hidden {
                        if self.sim.is_dragging() {
                            pending_drag_move = Some((global_x, global_y));
                        } else {
                            self.sim.on_pointer_move(global_x, global_y, pointer_dt);
                        }
                    }
                }
                PlatformEvent::ScreenChanged(bounds) => {
                    self.sim.set_bounds(bounds);
                    let (wx, wy) = self.sim.window_position();
                    self.window.set_position(wx, wy);
                    self.last_render_at = None;
                    self.force_present = true;
                }
                PlatformEvent::CloseRequested => {
                    self.running.store(false, std::sync::atomic::Ordering::Relaxed);
                }
                _ => {}
            }
        }
        pending_drag_move
    }

    pub(super) fn update_cursor_and_perch_probe(
        &mut self,
        pointer_dt: f32,
        effectively_hidden: bool,
        pending_drag_move: Option<(f32, f32)>,
    ) {
        let mut applied_authoritative_drag = false;
        if let Some(interval) = cursor_poll_interval(&self.sim, effectively_hidden) {
            if interval.is_zero() || self.last_cursor_poll.elapsed() >= interval {
                if let Some((gx, gy)) = self.window.global_cursor_position() {
                    if self.sim.is_dragging() {
                        if self.window.can_drag_across_monitors_live()
                            && !self.sim.bounds.contains_point(gx, gy)
                            && self.window.focus_monitor_at(gx, gy)
                        {
                            self.sim
                                .transfer_drag_to_bounds(self.window.screen_bounds(), gx, gy);
                        } else {
                            self.sim.on_pointer_move(gx, gy, pointer_dt);
                        }
                        applied_authoritative_drag = true;
                    } else {
                        self.sim.set_cursor_global(gx, gy);
                    }
                }
                self.last_cursor_poll = Instant::now();
            }
        }
        if self.sim.is_dragging()
            && !applied_authoritative_drag
            && !effectively_hidden
            && let Some((gx, gy)) = pending_drag_move
        {
            if self.window.can_drag_across_monitors_live()
                && !self.sim.bounds.contains_point(gx, gy)
                && self.window.focus_monitor_at(gx, gy)
            {
                self.sim
                    .transfer_drag_to_bounds(self.window.screen_bounds(), gx, gy);
            } else {
                self.sim.on_pointer_move(gx, gy, pointer_dt);
            }
        }

        if self.settings.sit_on_windows
            && !effectively_hidden
            && (self.sim.is_dragging() || matches!(self.sim.state, PetState::Falling))
            && self.last_perch_probe.elapsed() >= DRAG_PERCH_PROBE_INTERVAL
        {
            let (px, py) = self.sim.perch_probe_point();
            self.sim.set_active_window(self.window.perch_window_near(
                px,
                py,
                self.sim.size.0,
                self.sim.size.1,
            ));
            self.last_perch_probe = Instant::now();
        }
    }
}
