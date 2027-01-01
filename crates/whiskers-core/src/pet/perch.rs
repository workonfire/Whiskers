use crate::care_schema::SoundId;
use crate::physics::{ScreenBounds, Vec2};

use super::{LASER_CURSOR_PADDING, PetSimulation, PetState};

impl PetSimulation {
    pub fn set_bounds(&mut self, bounds: ScreenBounds) {
        if bounds.width <= 0 || bounds.height <= 0 {
            return;
        }
        let old_bounds = self.bounds;
        if old_bounds == bounds {
            return;
        }
        let switched_monitor = !old_bounds.intersects(bounds);
        if switched_monitor {
            self.move_to_bounds(bounds);
            return;
        }

        self.bounds = bounds;
        let pet_w = self.size.0 as f32;
        let pet_h = self.size.1 as f32;
        self.pos.x = self
            .pos
            .x
            .clamp(self.bounds.left(), self.bounds.max_pet_x(pet_w));
        let floor = self.bounds.floor_y(pet_h);
        if self.pos.y > floor {
            self.pos.y = floor;
        } else if self.is_grounded_state() && (floor - self.pos.y).abs() > 2.0 {
            self.enter_state(PetState::Falling, 0.0);
        }
    }

    /// Moves the pet onto a different monitor's bounds, preserving relative horizontal
    /// placement across the screen width and placing it cleanly on/above the new floor.
    pub fn move_to_bounds(&mut self, bounds: ScreenBounds) {
        if bounds.width <= 0 || bounds.height <= 0 {
            return;
        }
        let old_bounds = self.bounds;
        let pet_w = self.size.0 as f32;
        let pet_h = self.size.1 as f32;

        let old_usable_w = (old_bounds.width as f32 - pet_w).max(1.0);
        let rel_x = ((self.pos.x - old_bounds.left()) / old_usable_w).clamp(0.0, 1.0);
        let new_usable_w = (bounds.width as f32 - pet_w).max(0.0);

        self.bounds = bounds;
        self.pos.x = (bounds.left() + rel_x * new_usable_w)
            .clamp(bounds.left(), bounds.max_pet_x(pet_w));

        let new_floor = bounds.floor_y(pet_h);
        if self.is_perched_on_window() {
            self.perch_placed_by_user = false;
            self.ball_on_window = false;
            self.music_on_window = false;
            self.active_window = None;
            self.pos.y = (new_floor - 120.0).max(bounds.top());
            self.vel = Vec2::ZERO;
            self.enter_state(PetState::Falling, 0.0);
        } else if self.is_grounded_state() {
            self.pos.y = new_floor;
            self.vel = Vec2::ZERO;
        } else {
            self.pos.y = self.pos.y.clamp(bounds.top(), new_floor);
        }

        if let Some(ball) = self.toys.ball.as_mut() {
            ball.pos.x = ball.pos.x.clamp(bounds.left() + 24.0, bounds.right() - 24.0);
            ball.pos.y = ball.pos.y.clamp(bounds.top() + 24.0, bounds.bottom() - 24.0);
        }
    }

    /// Transitions the simulation onto `bounds` while keeping the pet anchored under a
    /// global cursor position `(global_x, global_y)` (used for dragging across monitors).
    pub fn transfer_drag_to_bounds(&mut self, bounds: ScreenBounds, global_x: f32, global_y: f32) {
        if bounds.width <= 0 || bounds.height <= 0 {
            return;
        }
        self.bounds = bounds;
        let pet_w = self.size.0 as f32;
        let pet_h = self.size.1 as f32;
        self.pos.x = (global_x - self.grab_offset.x)
            .clamp(bounds.left(), bounds.max_pet_x(pet_w));
        self.pos.y = (global_y - self.grab_offset.y)
            .clamp(bounds.top(), bounds.floor_y(pet_h));
        self.last_drag_x = self.pos.x;
        self.last_cursor = Some(Vec2::new(global_x, global_y));
    }

    /// When perched on the active window (sitting or chasing the yarn ball along its edge),
    /// returns the desired top-left offset `(dx, dy)` relative to the window's top-left corner.
    pub fn window_perch_offset(&self) -> Option<(i32, i32)> {
        if !self.is_perched_on_window() {
            return None;
        }
        let dy = self.scaled_perch_offset() - self.size.1 as f32;
        Some((self.perch_rel_x.round() as i32, dy.round() as i32))
    }

    /// Global bottom-center probe point `(x, y)` used to detect a window titlebar
    /// directly beneath the pet while dragging or falling.
    pub fn perch_probe_point(&self) -> (i32, i32) {
        let cx = self.pos.x + self.size.0 as f32 * 0.5;
        let by = self.pos.y + self.size.1 as f32;
        (cx.round() as i32, by.round() as i32)
    }

    /// Returns `true` when the pet is currently being dragged over a valid window top edge
    /// and releasing now will latch it onto that window.
    pub fn is_hovering_perch_target(&self) -> bool {
        if !self.dragging || !self.sit_on_windows {
            return false;
        }
        let Some(win) = self.active_window else {
            return false;
        };
        let vel = self
            .drag_velocity
            .clamp_magnitude(self.physics.max_throw_speed);
        vel.y > -420.0 && vel.length() < 750.0 && self.can_latch_window(win)
    }

    pub(super) fn perch_x_range(&self, win: ScreenBounds) -> (f32, f32) {
        let pet_w = self.size.0 as f32;
        let min_wx = (win.left() + 10.0).max(self.bounds.left());
        let max_wx = (win.right() - pet_w - 10.0).min(self.bounds.max_pet_x(pet_w));
        (min_wx, max_wx)
    }

    pub(super) fn perch_target_y(&self, win: ScreenBounds) -> f32 {
        let pet_h = self.size.1 as f32;
        (win.top() + self.scaled_perch_offset() - pet_h).max(self.bounds.top())
    }

    pub(super) fn has_perch_clearance(&self, win: ScreenBounds) -> bool {
        let pet_h = self.size.1 as f32;
        let perch_line = win.top() + self.scaled_perch_offset();
        let (min_wx, max_wx) = self.perch_x_range(win);
        (win.top() - self.bounds.top()) >= pet_h * 0.45
            && perch_line < self.bounds.bottom() - 40.0
            && max_wx >= min_wx
    }

    pub(super) fn can_latch_window(&self, win: ScreenBounds) -> bool {
        if !self.sit_on_windows || !self.has_perch_clearance(win) {
            return false;
        }
        let pet_w = self.size.0 as f32;
        let pet_h = self.size.1 as f32;
        let perch_line = win.top() + self.scaled_perch_offset();
        let center_x = self.pos.x + pet_w * 0.5;
        let bottom = self.pos.y + pet_h;
        let above_margin = (pet_h * 0.30).clamp(32.0, 72.0);
        let below_margin = (pet_h * 0.42).clamp(44.0, 96.0);
        center_x >= win.left() + 16.0
            && center_x <= win.right() - 16.0
            && bottom >= perch_line - above_margin
            && bottom <= perch_line + below_margin
    }

    pub(super) fn latch_onto_window(&mut self, win: ScreenBounds, placed_by_user: bool, duration: f32) {
        let (min_wx, max_wx) = self.perch_x_range(win);
        if max_wx >= min_wx {
            self.pos.x = self.pos.x.clamp(min_wx, max_wx);
        }
        self.pos.y = self.perch_target_y(win);
        self.perch_rel_x = self.pos.x - win.left();
        self.last_perch_win_origin = Some((win.left(), win.top()));
        self.perch_placed_by_user = placed_by_user;
        self.vel = Vec2::ZERO;
        self.dangle_angle = 0.0;
        self.dangle_vel = 0.0;
        self.squash_y = 0.82;
        if placed_by_user {
            self.push_sound(SoundId::CHIRP);
        } else {
            self.push_sound(SoundId::BOUNCE);
        }
        self.enter_state(PetState::PerchingOnWindow, duration);
    }

    /// Returns `true` when the pet is currently standing/running/listening on top of a desktop window.
    pub fn is_perched_on_window(&self) -> bool {
        matches!(self.state, PetState::PerchingOnWindow)
            || (matches!(self.state, PetState::ChasingBall) && self.ball_on_window)
            || (matches!(self.state, PetState::ListeningMusic) && self.music_on_window)
    }

    pub(super) fn valid_perch_window(&self) -> Option<ScreenBounds> {
        self.active_window
            .filter(|&w| self.sit_on_windows && self.has_perch_clearance(w))
    }

    pub(super) fn window_ball_bounds(&self, win: ScreenBounds) -> ScreenBounds {
        let perch_line = win.top() + self.scaled_perch_offset();
        let left = win.left().max(self.bounds.left()).round() as i32;
        let right = win.right().min(self.bounds.right()).round() as i32;
        let top = self.bounds.y;
        let bottom = perch_line
            .clamp(self.bounds.top() + 32.0, self.bounds.bottom())
            .round() as i32;
        ScreenBounds::new(left, top, (right - left).max(40), (bottom - top).max(32))
    }

    /// Freezes autonomous horizontal movement (walking, chasing laser/ball, mischief,
    /// hopping on/off windows) while the speech-bubble quick menu is open so the popup
    /// stays anchored under the user's cursor, and resumes active toys when closed.
    pub fn set_anchored_for_menu(&mut self, anchored: bool) {
        if self.anchored_for_menu == anchored {
            return;
        }
        self.anchored_for_menu = anchored;
        if anchored {
            if matches!(self.state, PetState::ChasingBall) && self.ball_on_window {
                self.vel = Vec2::ZERO;
                self.enter_state(PetState::PerchingOnWindow, 0.0);
            } else if matches!(
                self.state,
                PetState::Walking
                    | PetState::ChasingLaser
                    | PetState::ChasingBall
                    | PetState::Mischief
            ) {
                self.vel.x = 0.0;
                self.enter_state(PetState::Idle, 2.0);
            }
        } else if !self.pomodoro.is_working()
            && self.toys.laser_active
            && matches!(
                self.state,
                PetState::Idle
                    | PetState::Sitting
                    | PetState::PerchingOnWindow
                    | PetState::ListeningMusic
            )
        {
            self.perch_placed_by_user = false;
            self.ball_on_window = false;
            self.music_on_window = false;
            self.enter_state(PetState::ChasingLaser, 0.0);
        } else if !self.pomodoro.is_working()
            && self.toys.ball.is_some()
            && matches!(
                self.state,
                PetState::Idle
                    | PetState::Sitting
                    | PetState::PerchingOnWindow
                    | PetState::ListeningMusic
            )
        {
            let on_win = self.ball_on_window || self.music_on_window;
            self.music_on_window = false;
            if on_win && self.valid_perch_window().is_some() {
                self.ball_on_window = true;
                self.enter_state(PetState::ChasingBall, 0.0);
            } else if self.is_on_floor_state() && self.is_above_floor() {
                self.ball_on_window = false;
                self.vel = Vec2::ZERO;
                self.enter_state(PetState::Falling, 0.0);
            } else if self.is_on_floor_state() {
                self.ball_on_window = false;
                self.enter_state(PetState::ChasingBall, 0.0);
            }
        } else if self.is_on_floor_state() && self.is_above_floor() {
            self.vel = Vec2::ZERO;
            self.enter_state(PetState::Falling, 0.0);
        }
    }

    /// While chasing the laser toward a cursor located outside `self.bounds` (on another monitor),
    /// returns a global probe point `(probe_x, probe_y)` once the pet reaches the edge of its
    /// current monitor facing the cursor, signaling the platform layer to switch monitors.
    pub fn laser_monitor_crossing_probe(&self) -> Option<(f32, f32)> {
        if self.anchored_for_menu || !matches!(self.state, PetState::ChasingLaser) {
            return None;
        }
        let cursor = self.last_cursor?;
        if self.bounds.contains_point(cursor.x, cursor.y) {
            return None;
        }
        let pet_w = self.size.0 as f32;
        let pet_h = self.size.1 as f32;
        let eps = 2.0;

        let at_right = cursor.x >= self.bounds.right() + pet_w + LASER_CURSOR_PADDING
            && self.pos.x >= self.bounds.max_pet_x(pet_w) - eps;
        let at_left = cursor.x <= self.bounds.left() - pet_w - LASER_CURSOR_PADDING
            && self.pos.x <= self.bounds.left() + eps;
        let at_bottom = cursor.y >= self.bounds.bottom() + pet_h + LASER_CURSOR_PADDING
            && self.pos.y >= self.bounds.floor_y(pet_h) - eps;
        let at_top = cursor.y <= self.bounds.top() - pet_h - LASER_CURSOR_PADDING
            && self.pos.y <= self.bounds.top() + eps;

        let center_x = self.pos.x + pet_w * 0.5;
        let center_y = self.pos.y + pet_h * 0.5;

        if at_right {
            Some((self.bounds.right() + 4.0, center_y))
        } else if at_left {
            Some((self.bounds.left() - 4.0, center_y))
        } else if at_bottom {
            Some((center_x, self.bounds.bottom() + 4.0))
        } else if at_top {
            Some((center_x, self.bounds.top() - 4.0))
        } else {
            None
        }
    }

    /// Transitions the pet smoothly onto an adjacent monitor's `bounds` while keeping
    /// its position right at the shared boundary edge (used during 2D laser chase).
    pub fn cross_into_bounds_for_laser(&mut self, new_bounds: ScreenBounds) {
        if new_bounds.width <= 0 || new_bounds.height <= 0 || self.bounds == new_bounds {
            return;
        }
        let old_bounds = self.bounds;
        let pet_w = self.size.0 as f32;
        let pet_h = self.size.1 as f32;

        let mut next_x = self.pos.x;
        let mut next_y = self.pos.y;

        if new_bounds.left() >= old_bounds.right() - 4.0 {
            next_x = new_bounds.left();
        } else if new_bounds.right() <= old_bounds.left() + 4.0 {
            next_x = new_bounds.max_pet_x(pet_w);
        }

        if new_bounds.top() >= old_bounds.bottom() - 4.0 {
            next_y = new_bounds.top();
        } else if new_bounds.bottom() <= old_bounds.top() + 4.0 {
            next_y = new_bounds.floor_y(pet_h);
        }

        self.bounds = new_bounds;
        self.pos.x = next_x.clamp(new_bounds.left(), new_bounds.max_pet_x(pet_w));
        self.pos.y = next_y.clamp(new_bounds.top(), new_bounds.floor_y(pet_h));
        self.vel = Vec2::ZERO;
    }
}
