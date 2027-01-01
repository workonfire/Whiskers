use crate::care_schema::{ActionMode, SoundId};
use crate::physics::Vec2;
use crate::pomodoro::{PomodoroEvent, work_reward_coins};

use super::{COIN_POPUP_DURATION_SECS, Facing, LASER_CURSOR_PADDING, PetSimulation, PetState};

impl PetSimulation {
    pub fn tick(&mut self, dt: f32) {
        let dt = dt.clamp(0.0, 0.05);
        if dt <= 0.0 {
            return;
        }

        self.tick_timers(dt);
        self.tick_pomodoro(dt);
        self.tick_yarn_ball(dt);

        // Update declarative character needs.
        let active_sustained = self.active_sustained_spec().cloned();
        let in_box = matches!(self.state, PetState::InBox);
        let focusing = self.pomodoro.is_working();
        self.need_values.tick(
            dt,
            &self.care_schema,
            active_sustained.as_ref(),
            in_box,
            focusing,
        );

        self.squash_y += (1.0 - self.squash_y) * (12.0 * dt).min(1.0);

        match self.state.clone() {
            PetState::Dragged => self.tick_dragged(dt),
            PetState::Falling => self.tick_falling(dt),
            PetState::Landing { .. } => self.tick_landing(dt),
            PetState::ChasingLaser => self.tick_chasing_laser(dt),
            PetState::ChasingBall => self.tick_chasing_ball(dt),
            PetState::PerchingOnWindow => self.tick_perching_on_window(),
            PetState::InBox => {
                self.vel = Vec2::ZERO;
                if !self.toys.box_active || self.pomodoro.is_working() {
                    let dur = self.rand_range(1.2, 2.4);
                    self.enter_state(PetState::Idle, dur);
                } else if !self.music_playing
                    && self.ambient_sound_cooldown <= 0.0
                    && self.state_time > 5.0
                {
                    self.push_sound(SoundId::HAPPY);
                    self.ambient_sound_cooldown = self.rand_range(28.0, 48.0);
                }
            }
            PetState::FocusWorking => self.tick_focus_working(dt),
            PetState::FocusBreak => {
                self.vel = Vec2::ZERO;
                if !self.pomodoro.is_break() {
                    let dur = self.rand_range(1.2, 2.4);
                    self.enter_state(PetState::Idle, dur);
                }
            }
            PetState::ListeningMusic => self.tick_listening_music(),
            PetState::Walking => self.tick_walking(dt),
            PetState::SustainedAction { .. } => {
                self.tick_sustained_action(active_sustained.as_ref());
            }
            PetState::ActionPlaying { .. } | PetState::Mischief => {
                self.dangle_angle = 0.0;
                self.vel = Vec2::ZERO;
                if self.state_time >= self.state_duration {
                    let dur = self.rand_range(1.5, 3.0);
                    self.enter_state(PetState::Idle, dur);
                }
            }
            PetState::Idle | PetState::Sitting | PetState::Stretching | PetState::Sulking => {
                self.tick_idle_or_resting();
            }
        }
    }

    fn tick_sustained_action(&mut self, spec: Option<&crate::care_schema::ActionSpec>) {
        self.dangle_angle = 0.0;
        self.vel = Vec2::ZERO;

        if !self.pomodoro.is_working()
            && !self.music_playing
            && self.ambient_sound_cooldown <= 0.0
            && self.state_time > 4.0
        {
            if let Some(ambient) = spec.and_then(|s| s.ambient_sound.clone()) {
                let [lo, hi] = spec.map(|s| s.ambient_interval_secs).unwrap_or([24.0, 42.0]);
                let min_s = lo.min(hi).max(2.0);
                let max_s = lo.max(hi).max(min_s);
                self.push_sound(ambient);
                self.ambient_sound_cooldown = self.rand_range(min_s, max_s);
            }
        }

        if self.state_time > 3.0 {
            let should_exit = spec
                .and_then(|s| s.auto_exit_when.as_ref())
                .map(|cond| cond.matches(self.need_values.get(&cond.need)))
                .unwrap_or(false);
            if should_exit {
                self.stop_sustained_action();
            }
        }
    }

    fn tick_timers(&mut self, dt: f32) {
        self.total_time += dt;
        self.total_time_spent_frac += dt as f64;
        if self.total_time_spent_frac >= 1.0 {
            let whole = self.total_time_spent_frac.floor() as u64;
            self.total_time_spent_secs = self.total_time_spent_secs.saturating_add(whole);
            self.total_time_spent_frac -= whole as f64;
        }
        self.state_time += dt;
        self.update_blink(dt);

        self.pet_rub_accum = (self.pet_rub_accum - 45.0 * dt).max(0.0);
        self.action_cooldowns.tick(dt);
        if self.coin_popup_amount > 0 {
            self.coin_popup_elapsed += dt;
            if self.coin_popup_elapsed >= COIN_POPUP_DURATION_SECS {
                self.coin_popup_amount = 0;
                self.coin_popup_elapsed = 0.0;
            }
        }
        self.laser_play_cooldown = (self.laser_play_cooldown - dt).max(0.0);
        self.ambient_sound_cooldown = (self.ambient_sound_cooldown - dt).max(0.0);
        self.vocal_reaction_cooldown = (self.vocal_reaction_cooldown - dt).max(0.0);
        self.cursor_turn_cooldown = (self.cursor_turn_cooldown - dt).max(0.0);
        self.drag_turn_cooldown = (self.drag_turn_cooldown - dt).max(0.0);
        self.window_latch_cooldown = (self.window_latch_cooldown - dt).max(0.0);

        if !matches!(
            self.state,
            PetState::Walking | PetState::ChasingLaser | PetState::ChasingBall
        ) {
            self.anim_time += dt;
        }
    }

    fn tick_pomodoro(&mut self, dt: f32) {
        if let Some(ev) = self.pomodoro.tick(dt) {
            self.push_sound(SoundId::POMODORO_BELL);
            match ev {
                PomodoroEvent::WorkCompleted => {
                    let reward = work_reward_coins(self.pomodoro.work_minutes);
                    self.grant_coin_reward(reward);
                    if let Some(hook) = self.care_schema.hooks.pomodoro_work_complete.clone() {
                        self.need_values.apply_effects(&hook.effects);
                    }
                    if self.is_grounded_state() {
                        self.enter_state(PetState::FocusBreak, 0.0);
                    }
                }
                PomodoroEvent::BreakCompleted => {
                    if matches!(self.state, PetState::FocusBreak) {
                        let dur = self.rand_range(1.5, 3.0);
                        self.enter_state(PetState::Idle, dur);
                    }
                }
            }
        }
    }

    fn tick_yarn_ball(&mut self, dt: f32) {
        let ball_bounds = if self.ball_on_window {
            match self.valid_perch_window() {
                Some(win) => {
                    if let Some((prev_wx, prev_wy)) = self.last_perch_win_origin {
                        let win_dx = win.left() - prev_wx;
                        let win_dy = win.top() - prev_wy;
                        if win_dx.abs() > 0.001 || win_dy.abs() > 0.001 {
                            if let Some(ball) = self.toys.ball.as_mut() {
                                ball.pos.x += win_dx;
                                ball.pos.y += win_dy;
                            }
                        }
                    }
                    self.last_perch_win_origin = Some((win.left(), win.top()));
                    self.window_ball_bounds(win)
                }
                None => {
                    self.ball_on_window = false;
                    self.last_perch_win_origin = None;
                    self.bounds
                }
            }
        } else {
            if !self.is_perched_on_window() {
                self.last_perch_win_origin = None;
            }
            self.bounds
        };

        let mut bounced = false;
        let mut expired = false;
        if let Some(ball) = self.toys.ball.as_mut() {
            if ball.tick(dt, ball_bounds) {
                bounced = true;
            }
            if ball.ttl <= 0.0 {
                expired = true;
            }
        }
        if bounced {
            self.push_sound(SoundId::BOUNCE);
        }
        if expired {
            self.toys.ball = None;
            self.ball_on_window = false;
        }
    }

    fn tick_dragged(&mut self, dt: f32) {
        if !self.drag_moved_this_tick {
            let decay = (1.0 - 16.0 * dt).max(0.0);
            self.drag_velocity.x *= decay;
            self.drag_velocity.y *= decay;
        }
        self.drag_moved_this_tick = false;
        let dx = self.pos.x - self.last_drag_x;
        self.last_drag_x = self.pos.x;
        let impulse = (-dx * 0.06).clamp(-0.6, 0.6);
        let stiffness = 42.0;
        let damping = 6.5;
        let acc = -stiffness * self.dangle_angle - damping * self.dangle_vel;
        self.dangle_vel += acc * dt + impulse * 18.0;
        self.dangle_angle = (self.dangle_angle + self.dangle_vel * dt).clamp(-0.55, 0.55);
        self.squash_y = 1.06;
    }

    fn tick_falling(&mut self, dt: f32) {
        self.dangle_angle *= (1.0 - 8.0 * dt).max(0.0);
        self.vel.y = (self.vel.y + self.physics.gravity * dt).min(self.physics.max_fall_speed);

        let prev_bottom = self.pos.y + self.size.1 as f32;
        self.pos.x += self.vel.x * dt;
        self.pos.y += self.vel.y * dt;

        let fall_factor = (self.vel.y.max(0.0) / self.physics.max_fall_speed).min(1.0);
        self.squash_y = 1.0 + 0.14 * fall_factor;

        let pet_w = self.size.0 as f32;
        let pet_h = self.size.1 as f32;
        let min_x = self.bounds.left();
        let max_x = self.bounds.max_pet_x(pet_w);
        let min_y = self.bounds.top();
        let floor_y = self.bounds.floor_y(pet_h);

        // Check landing on the top edge of an active desktop window!
        if self.sit_on_windows
            && self.vel.y > 0.0
            && self.window_latch_cooldown <= 0.0
            && !self.toys.laser_active
            && !self.toys.box_active
            && self.toys.ball.is_none()
            && !self.pomodoro.is_working()
        {
            if let Some(win) = self.active_window {
                let perch_line = win.top() + self.scaled_perch_offset();
                let new_bottom = self.pos.y + pet_h;
                let center_x = self.pos.x + pet_w * 0.5;
                let has_headroom = win.top() - self.bounds.top() >= pet_h * 0.45;
                let above_floor = perch_line < self.bounds.bottom() - 40.0;
                if has_headroom
                    && above_floor
                    && center_x >= win.left() + 16.0
                    && center_x <= win.right() - 16.0
                    && prev_bottom <= perch_line + 16.0
                    && new_bottom >= perch_line
                {
                    let dur = self.rand_range(12.0, 22.0);
                    self.latch_onto_window(win, false, dur);
                    return;
                }
            }
        }

        if self.pos.x < min_x {
            self.pos.x = min_x;
            self.vel.x = self.vel.x.abs() * self.physics.wall_bounce;
            self.facing = Facing::Right;
        } else if self.pos.x > max_x {
            self.pos.x = max_x;
            self.vel.x = -self.vel.x.abs() * self.physics.wall_bounce;
            self.facing = Facing::Left;
        }

        if self.pos.y < min_y {
            self.pos.y = min_y;
            self.vel.y = self.vel.y.abs() * 0.2;
        }

        if self.pos.y >= floor_y {
            self.pos.y = floor_y;
            let impact_speed = self.vel.y;
            if impact_speed >= self.physics.hard_landing_speed {
                self.vel.y = -impact_speed * self.physics.floor_bounce;
                self.vel.x *= 0.55;
                self.squash_y = 0.72;
                self.push_sound(SoundId::BOUNCE);
                if self.vel.y.abs() < 160.0 {
                    self.vel = Vec2::ZERO;
                    if self.vocal_reaction_cooldown <= 0.0 {
                        self.push_sound(SoundId::SURPRISED);
                        self.vocal_reaction_cooldown = 1.6;
                    }
                    self.enter_state(PetState::Landing { hard: true }, 0.45);
                }
            } else {
                self.vel.y = 0.0;
                self.vel.x *= 0.3;
                self.squash_y = 0.84;
                self.enter_state(PetState::Landing { hard: false }, 0.28);
            }
        }
    }

    fn tick_landing(&mut self, dt: f32) {
        self.dangle_angle *= (1.0 - 12.0 * dt).max(0.0);
        self.vel.x *= (1.0 - self.physics.ground_friction * dt).max(0.0);
        let pet_w = self.size.0 as f32;
        self.pos.x =
            (self.pos.x + self.vel.x * dt).clamp(self.bounds.left(), self.bounds.max_pet_x(pet_w));

        if self.state_time >= self.state_duration {
            self.vel = Vec2::ZERO;
            if self.pomodoro.is_working() {
                self.enter_state(PetState::FocusWorking, 0.0);
            } else if !self.anchored_for_menu && self.toys.laser_active {
                self.enter_state(PetState::ChasingLaser, 0.0);
            } else if !self.anchored_for_menu && self.toys.ball.is_some() {
                self.enter_state(PetState::ChasingBall, 0.0);
            } else if self.toys.box_active {
                self.enter_state(PetState::InBox, 0.0);
            } else if self.music_playing {
                self.music_on_window = false;
                self.enter_state(PetState::ListeningMusic, 0.0);
            } else {
                let dur = self.rand_range(1.2, 2.8);
                self.enter_state(PetState::Idle, dur);
            }
        }
    }

    fn tick_chasing_laser(&mut self, dt: f32) {
        if self.anchored_for_menu {
            let dur = self.rand_range(1.5, 3.0);
            self.enter_state(PetState::Idle, dur);
            return;
        }
        if !self.toys.laser_active || self.pomodoro.is_working() {
            if self.is_above_floor() {
                self.vel = Vec2::ZERO;
                self.enter_state(PetState::Falling, 0.0);
            } else {
                let dur = self.rand_range(1.5, 3.0);
                self.enter_state(PetState::Idle, dur);
            }
            return;
        }
        self.dangle_angle = 0.0;
        self.vel = Vec2::ZERO;
        if let Some(cursor) = self.last_cursor {
            let pet_w = self.size.0 as f32;
            let pet_h = self.size.1 as f32;
            let center_x = self.pos.x + pet_w * 0.5;
            let center_y = self.pos.y + pet_h * 0.5;
            let dx = cursor.x - center_x;
            let dy = cursor.y - center_y;
            let dist = dx.hypot(dy);
            if dx.abs() > 4.0 {
                self.facing = if dx > 0.0 {
                    Facing::Right
                } else {
                    Facing::Left
                };
            }
            // Stop just outside the pet's window rectangle so the cursor stays uncovered
            // and clicks pass straight to desktop controls instead of hitting the pet.
            const LASER_STOP_HYSTERESIS: f32 = 2.0;
            let stop_rx = pet_w * 0.5 + LASER_CURSOR_PADDING;
            let stop_ry = pet_h * 0.5 + LASER_CURSOR_PADDING;
            let box_ratio = (dx.abs() / stop_rx).max(dy.abs() / stop_ry);
            let remaining = if box_ratio > 1.0 {
                (dist - dist / box_ratio).max(0.0)
            } else {
                0.0
            };
            if remaining > LASER_STOP_HYSTERESIS {
                let sprint = self.physics.run_speed * self.move_speed_multiplier;
                let step = (sprint * dt).min(remaining);
                let ux = dx / dist;
                let uy = dy / dist;
                let prev = self.pos;
                self.pos.x = (self.pos.x + ux * step)
                    .clamp(self.bounds.left(), self.bounds.max_pet_x(pet_w));
                self.pos.y = (self.pos.y + uy * step)
                    .clamp(self.bounds.top(), self.bounds.floor_y(pet_h));
                let moved = (self.pos.x - prev.x).hypot(self.pos.y - prev.y);
                let actual_speed = moved / dt;
                let ratio = (actual_speed / self.physics.run_speed.max(1.0)).clamp(0.4, 2.0);
                self.anim_time += dt * ratio;
            } else {
                self.anim_time += dt * 0.45;
                if self.laser_play_cooldown <= 0.0 {
                    // Excited pounce!
                    self.squash_y = 0.84;
                    if let Some(hook) = self.care_schema.hooks.laser_pounce.clone() {
                        self.need_values.apply_effects(&hook.effects);
                    }
                    if self.vocal_reaction_cooldown <= 0.0 && self.rand_f32() < 0.45 {
                        self.push_sound(SoundId::CHIRP);
                        self.vocal_reaction_cooldown = 2.2;
                    } else {
                        self.push_sound(SoundId::BOUNCE);
                    }
                    self.laser_play_cooldown = 1.6;
                }
            }
        } else {
            self.anim_time += dt * 0.45;
        }
    }

    fn tick_chasing_ball(&mut self, dt: f32) {
        if self.anchored_for_menu {
            if self.ball_on_window && self.valid_perch_window().is_some() {
                self.vel = Vec2::ZERO;
                self.enter_state(PetState::PerchingOnWindow, 0.0);
            } else {
                let dur = self.rand_range(1.5, 3.0);
                self.enter_state(PetState::Idle, dur);
            }
            return;
        }
        if self.pomodoro.is_working() || self.toys.ball.is_none() {
            let was_on_window = self.ball_on_window;
            self.ball_on_window = false;
            if was_on_window && !self.pomodoro.is_working() && self.valid_perch_window().is_some() {
                self.perch_placed_by_user = true;
                self.vel = Vec2::ZERO;
                self.enter_state(PetState::PerchingOnWindow, 0.0);
            } else if self.is_above_floor() {
                self.vel = Vec2::ZERO;
                self.enter_state(PetState::Falling, 0.0);
            } else {
                let dur = self.rand_range(1.5, 3.0);
                self.enter_state(PetState::Idle, dur);
            }
            return;
        }

        let pet_w = self.size.0 as f32;
        let pet_h = self.size.1 as f32;

        // Determine horizontal movement bounds and surface Y (either perched window or screen floor).
        let (min_x, max_x, surface_center_x, active_win) = if self.ball_on_window {
            if let Some(win) = self.valid_perch_window() {
                let perch_off = self.scaled_perch_offset();
                let min_win_x = win.left() + 10.0;
                let max_win_x = win.right() - pet_w - 10.0;
                let min_wx = min_win_x.max(self.bounds.left());
                let max_wx = max_win_x.min(self.bounds.max_pet_x(pet_w));
                if max_win_x >= min_win_x {
                    let clamped_in_win =
                        (win.left() + self.perch_rel_x).clamp(min_win_x, max_win_x);
                    self.perch_rel_x = clamped_in_win - win.left();
                }
                self.pos.x = (win.left() + self.perch_rel_x).clamp(min_wx, max_wx);
                self.pos.y = (win.top() + perch_off - pet_h).max(self.bounds.top());
                let mid = (min_wx + max_wx + pet_w) * 0.5;
                (min_wx, max_wx, mid, Some(win))
            } else {
                self.ball_on_window = false;
                self.last_perch_win_origin = None;
                self.window_latch_cooldown = 0.6;
                self.vel = Vec2::ZERO;
                self.enter_state(PetState::Falling, 0.0);
                return;
            }
        } else {
            (
                self.bounds.left(),
                self.bounds.max_pet_x(pet_w),
                self.bounds.left() + self.bounds.width as f32 * 0.5,
                None,
            )
        };

        self.pos.x = self.pos.x.clamp(min_x, max_x);
        let center_x = self.pos.x + pet_w * 0.5;
        if let Some(ball) = self.toys.ball.as_mut() {
            let dx = ball.pos.x - center_x;
            if dx.abs() > 26.0 {
                let dir = dx.signum();
                self.facing = if dir > 0.0 {
                    Facing::Right
                } else {
                    Facing::Left
                };
                let sprint = self.physics.run_speed * 0.92 * self.move_speed_multiplier;
                let prev_x = self.pos.x;
                self.pos.x = (self.pos.x + dir * sprint * dt).clamp(min_x, max_x);
                let actual_speed = (self.pos.x - prev_x).abs() / dt;
                let ratio = (actual_speed / self.physics.run_speed.max(1.0)).clamp(0.4, 2.0);
                self.anim_time += dt * ratio;
            } else {
                self.anim_time += dt * 0.45;
                if ball.vel.y.abs() < 120.0 {
                    let kick_dir = if center_x < surface_center_x { 1.0 } else { -1.0 };
                    ball.bat(kick_dir);
                    if active_win.is_some() {
                        // Keep window bounces slightly gentler so the yarn stays lively on narrower windows.
                        ball.vel.x *= 0.72;
                        ball.vel.y *= 0.72;
                    }
                    self.facing = if kick_dir > 0.0 {
                        Facing::Right
                    } else {
                        Facing::Left
                    };
                    self.squash_y = 0.82;
                    if let Some(hook) = self.care_schema.hooks.ball_bat.clone() {
                        self.need_values.apply_effects(&hook.effects);
                    }
                    self.push_sound(SoundId::BOUNCE);
                    if self.vocal_reaction_cooldown <= 0.0 && self.rand_f32() < 0.28 {
                        self.push_sound(SoundId::CHIRP);
                        self.vocal_reaction_cooldown = 3.5;
                    }
                }
            }
        }
        if let Some(win) = active_win {
            self.perch_rel_x = self.pos.x - win.left();
        }
    }

    fn tick_perching_on_window(&mut self) {
        self.dangle_angle = 0.0;
        self.vel = Vec2::ZERO;
        let pet_w = self.size.0 as f32;
        let pet_h = self.size.1 as f32;

        // Laser detaches immediately from the window into free 2D laser chase!
        if !self.anchored_for_menu && self.toys.laser_active && !self.pomodoro.is_working() {
            self.perch_placed_by_user = false;
            self.ball_on_window = false;
            self.enter_state(PetState::ChasingLaser, 0.0);
            return;
        }

        if let Some(win) = self.valid_perch_window() {
            let target_y = self.perch_target_y(win);
            let min_win_x = win.left() + 10.0;
            let max_win_x = win.right() - pet_w - 10.0;
            let (min_wx, max_wx) = self.perch_x_range(win);
            if max_win_x >= min_win_x {
                let clamped_in_win = (win.left() + self.perch_rel_x).clamp(min_win_x, max_win_x);
                self.perch_rel_x = clamped_in_win - win.left();
            }
            self.pos.x = (win.left() + self.perch_rel_x).clamp(min_wx, max_wx);
            self.pos.y = target_y;
            self.last_perch_win_origin = Some((win.left(), win.top()));

            // Yarn ball plays smoothly right on top of the perched window!
            if !self.anchored_for_menu && self.toys.ball.is_some() && !self.pomodoro.is_working() {
                self.ball_on_window = true;
                self.enter_state(PetState::ChasingBall, 0.0);
                return;
            }

            // Music starts while perched on a window -> put on headphones right on the window!
            if self.music_playing && !self.pomodoro.is_working() && !self.toys.box_active {
                self.music_on_window = true;
                self.enter_state(PetState::ListeningMusic, 0.0);
                return;
            }

            if !self.pomodoro.is_working()
                && !self.music_playing
                && self.ambient_sound_cooldown <= 0.0
                && self.state_time > 5.0
            {
                let sfx = if self.rand_f32() < 0.65 {
                    SoundId::HAPPY
                } else {
                    SoundId::CHIRP
                };
                self.push_sound(sfx);
                self.ambient_sound_cooldown = self.rand_range(30.0, 52.0);
            }

            let timer_expired = !self.perch_placed_by_user
                && self.state_duration > 0.0
                && self.state_time >= self.state_duration;
            let wants_floor = self.pomodoro.is_working() || self.toys.box_active;
            if !self.anchored_for_menu && (timer_expired || wants_floor) {
                // Hop off the window gently back down to the floor without re-latching!
                self.perch_placed_by_user = false;
                self.window_latch_cooldown = 0.8;
                self.vel = Vec2::new(
                    match self.facing {
                        Facing::Right => 110.0,
                        Facing::Left => -110.0,
                    },
                    -220.0,
                );
                self.pos.y = (self.pos.y + 18.0).min(self.bounds.floor_y(pet_h));
                self.enter_state(PetState::Falling, 0.0);
            }
        } else {
            self.perch_placed_by_user = false;
            self.window_latch_cooldown = 0.6;
            self.enter_state(PetState::Falling, 0.0);
        }
    }

    fn tick_focus_working(&mut self, dt: f32) {
        // Smoothly walk over to the calm bottom-right study corner and sit with headphones.
        if !self.anchored_for_menu {
            let pet_w = self.size.0 as f32;
            let corner_x = (self.bounds.max_pet_x(pet_w) - 24.0).max(self.bounds.left());
            let dx = corner_x - self.pos.x;
            if dx.abs() > 4.0 {
                let step = dx.signum() * (self.physics.walk_speed * 2.2) * dt;
                if step.abs() >= dx.abs() {
                    self.pos.x = corner_x;
                } else {
                    self.pos.x += step;
                }
                self.facing = if dx > 0.0 {
                    Facing::Right
                } else {
                    Facing::Left
                };
            } else {
                self.facing = Facing::Left; // Face inward toward user's workspace!
            }
        }
        if !self.pomodoro.is_working() {
            let dur = self.rand_range(1.2, 2.4);
            self.enter_state(PetState::Idle, dur);
        }
    }

    fn tick_listening_music(&mut self) {
        self.dangle_angle = 0.0;
        self.vel = Vec2::ZERO;

        if self.music_on_window {
            let pet_w = self.size.0 as f32;
            let pet_h = self.size.1 as f32;

            if !self.anchored_for_menu && self.toys.laser_active && !self.pomodoro.is_working() {
                self.music_on_window = false;
                self.perch_placed_by_user = false;
                self.ball_on_window = false;
                self.enter_state(PetState::ChasingLaser, 0.0);
                return;
            }

            if let Some(win) = self.valid_perch_window() {
                let target_y = self.perch_target_y(win);
                let min_win_x = win.left() + 10.0;
                let max_win_x = win.right() - pet_w - 10.0;
                let (min_wx, max_wx) = self.perch_x_range(win);
                if max_win_x >= min_win_x {
                    let clamped_in_win =
                        (win.left() + self.perch_rel_x).clamp(min_win_x, max_win_x);
                    self.perch_rel_x = clamped_in_win - win.left();
                }
                self.pos.x = (win.left() + self.perch_rel_x).clamp(min_wx, max_wx);
                self.pos.y = target_y;
                self.last_perch_win_origin = Some((win.left(), win.top()));

                if !self.anchored_for_menu && self.toys.ball.is_some() && !self.pomodoro.is_working()
                {
                    self.music_on_window = false;
                    self.ball_on_window = true;
                    self.enter_state(PetState::ChasingBall, 0.0);
                    return;
                }

                let wants_floor = self.pomodoro.is_working() || self.toys.box_active;
                if !self.anchored_for_menu && wants_floor {
                    self.music_on_window = false;
                    self.perch_placed_by_user = false;
                    self.window_latch_cooldown = 0.8;
                    self.vel = Vec2::new(
                        match self.facing {
                            Facing::Right => 110.0,
                            Facing::Left => -110.0,
                        },
                        -220.0,
                    );
                    self.pos.y = (self.pos.y + 18.0).min(self.bounds.floor_y(pet_h));
                    self.enter_state(PetState::Falling, 0.0);
                    return;
                }

                if !self.music_playing {
                    self.music_on_window = false;
                    let dur = if self.perch_placed_by_user {
                        0.0
                    } else {
                        self.rand_range(6.0, 12.0)
                    };
                    self.enter_state(PetState::PerchingOnWindow, dur);
                }
            } else {
                self.music_on_window = false;
                self.perch_placed_by_user = false;
                self.window_latch_cooldown = 0.6;
                self.enter_state(PetState::Falling, 0.0);
            }
            return;
        }

        if self.pomodoro.is_working() {
            self.enter_state(PetState::FocusWorking, 0.0);
        } else if self.pomodoro.is_break() {
            self.enter_state(PetState::FocusBreak, 0.0);
        } else if !self.anchored_for_menu && self.toys.laser_active {
            self.enter_state(PetState::ChasingLaser, 0.0);
        } else if !self.anchored_for_menu && self.toys.ball.is_some() {
            self.enter_state(PetState::ChasingBall, 0.0);
        } else if self.toys.box_active {
            self.enter_state(PetState::InBox, 0.0);
        } else if !self.music_playing {
            let dur = self.rand_range(1.5, 3.0);
            self.enter_state(PetState::Idle, dur);
        }
    }

    fn tick_walking(&mut self, dt: f32) {
        if self.anchored_for_menu {
            self.vel.x = 0.0;
            self.enter_state(PetState::Idle, 2.0);
            return;
        }
        if self.music_playing
            && !self.pomodoro.is_working()
            && !self.pomodoro.is_break()
            && !self.toys.laser_active
            && self.toys.ball.is_none()
            && !self.toys.box_active
        {
            self.vel = Vec2::ZERO;
            self.music_on_window = false;
            self.enter_state(PetState::ListeningMusic, 0.0);
            return;
        }
        self.dangle_angle = 0.0;
        let dir = match self.facing {
            Facing::Left => -1.0,
            Facing::Right => 1.0,
        };

        // Gentle ease-in and ease-out so strolling starts and stops smoothly instead of snapping.
        const RAMP_SECS: f32 = 0.28;
        let ramp_in = (self.state_time / RAMP_SECS).clamp(0.0, 1.0);
        let remaining = (self.state_duration - self.state_time).max(0.0);
        let ramp_out = (remaining / RAMP_SECS).clamp(0.0, 1.0);
        let raw_t = ramp_in.min(ramp_out);
        let smooth_t = raw_t * raw_t * (3.0 - 2.0 * raw_t);
        let ease_factor = 0.28 + 0.72 * smooth_t;

        self.vel.x = dir * self.physics.walk_speed * self.move_speed_multiplier * ease_factor;
        self.pos.x += self.vel.x * dt;

        // Keep walk animation FPS synced to actual horizontal speed so feet never skate.
        let speed_ratio = (self.vel.x.abs() / self.physics.walk_speed.max(1.0)).clamp(0.35, 2.2);
        self.anim_time += dt * speed_ratio;

        let pet_w = self.size.0 as f32;
        let min_x = self.bounds.left();
        let max_x = self.bounds.max_pet_x(pet_w);

        // Reaching a screen edge gently stops and rests facing inward rather than ping-ponging.
        if self.pos.x <= min_x {
            self.pos.x = min_x;
            self.vel = Vec2::ZERO;
            self.facing = Facing::Right;
            self.last_grounded_was_walk = true;
            let dur = self.rand_range(4.0, 8.5);
            self.enter_state(PetState::Sitting, dur);
            return;
        } else if self.pos.x >= max_x {
            self.pos.x = max_x;
            self.vel = Vec2::ZERO;
            self.facing = Facing::Left;
            self.last_grounded_was_walk = true;
            let dur = self.rand_range(4.0, 8.5);
            self.enter_state(PetState::Sitting, dur);
            return;
        }

        if self.state_time >= self.state_duration {
            self.vel = Vec2::ZERO;
            self.last_grounded_was_walk = true;
            self.choose_next_grounded_state();
        }
    }

    fn tick_idle_or_resting(&mut self) {
        self.dangle_angle = 0.0;
        self.vel = Vec2::ZERO;

        if self.music_playing
            && !self.pomodoro.is_working()
            && !self.pomodoro.is_break()
            && !self.toys.laser_active
            && self.toys.ball.is_none()
            && !self.toys.box_active
            && matches!(self.state, PetState::Idle | PetState::Sitting | PetState::Stretching)
        {
            self.music_on_window = false;
            self.enter_state(PetState::ListeningMusic, 0.0);
            return;
        }

        if matches!(self.state, PetState::Idle | PetState::Sitting)
            && self.cursor_turn_cooldown <= 0.0
        {
            if let Some(cursor) = self.last_cursor {
                let center_x = self.pos.x + self.size.0 as f32 * 0.5;
                let center_y = self.pos.y + self.size.1 as f32 * 0.5;
                let dx = cursor.x - center_x;
                let dy = cursor.y - center_y;
                // Only turn toward a nearby cursor, with cooldown to avoid twitchy flipping.
                if dx.abs() > 95.0 && dx.abs() < 360.0 && dy.abs() < 320.0 {
                    let desired = if dx > 0.0 {
                        Facing::Right
                    } else {
                        Facing::Left
                    };
                    if desired != self.facing {
                        self.facing = desired;
                        self.cursor_turn_cooldown = 1.8;
                        if !self.pomodoro.is_working()
                            && !self.music_playing
                            && self.ambient_sound_cooldown <= 0.0
                            && self.rand_f32() < 0.22
                        {
                            let sfx = if self.overall_wellbeing() >= 50.0 {
                                SoundId::CHIRP
                            } else {
                                SoundId::VOCAL
                            };
                            self.push_sound(sfx);
                            self.ambient_sound_cooldown = self.rand_range(26.0, 44.0);
                        }
                    }
                }
            }
        }

        if self.state_time >= self.state_duration {
            self.choose_next_grounded_state();
        }
    }

    pub(super) fn choose_next_grounded_state(&mut self) {
        if self.pomodoro.is_working() {
            self.enter_state(PetState::FocusWorking, 0.0);
            return;
        }
        if self.pomodoro.is_break() {
            self.enter_state(PetState::FocusBreak, 0.0);
            return;
        }
        if self.anchored_for_menu {
            if self.toys.box_active {
                self.enter_state(PetState::InBox, 0.0);
            } else {
                self.enter_state(PetState::Idle, 2.0);
            }
            return;
        }
        if self.toys.laser_active {
            self.enter_state(PetState::ChasingLaser, 0.0);
            return;
        }
        if self.toys.ball.is_some() {
            self.enter_state(PetState::ChasingBall, 0.0);
            return;
        }
        if self.toys.box_active {
            self.enter_state(PetState::InBox, 0.0);
            return;
        }
        if self.music_playing {
            self.music_on_window = false;
            self.enter_state(PetState::ListeningMusic, 0.0);
            return;
        }

        // Check declarative auto-enter sustained action (e.g. sleepy -> sleep).
        let auto_enter = self
            .care_schema
            .actions
            .iter()
            .find(|a| {
                a.mode == ActionMode::ToggleState
                    && a.auto_enter_when
                        .as_ref()
                        .map(|cond| cond.matches(self.need_values.get(&cond.need)))
                        .unwrap_or(false)
            })
            .cloned();
        if let Some(action) = auto_enter {
            if self.ambient_sound_cooldown <= 0.0 {
                if let Some(sound) = &action.sound {
                    self.push_sound(sound.clone());
                } else {
                    self.push_sound(SoundId::YAWN);
                }
                self.ambient_sound_cooldown = self.rand_range(24.0, 40.0);
            }
            self.enter_sustained_action(&action);
            return;
        }

        if self.need_values.is_sulking(&self.care_schema) && self.rand_f32() < 0.65 {
            if self.ambient_sound_cooldown <= 0.0 {
                self.push_sound(SoundId::SULKING);
                self.ambient_sound_cooldown = self.rand_range(26.0, 45.0);
            }
            let dur = self.rand_range(3.0, 5.5);
            self.enter_state(PetState::Sulking, dur);
            return;
        }

        // Occasionally hop up onto the active window's top edge!
        if self.sit_on_windows && self.rand_f32() < 0.16 {
            if let Some(win) = self.active_window {
                let pet_w = self.size.0 as f32;
                let pet_h = self.size.1 as f32;
                let perch_off = self.scaled_perch_offset();
                let has_headroom = win.top() - self.bounds.top() >= pet_h * 0.55;
                let above_floor = (win.top() + perch_off) < self.bounds.bottom() - 80.0;
                if has_headroom && above_floor && win.width as f32 > pet_w + 40.0 {
                    let target_x = (win.left() + (win.width as f32 - pet_w) * 0.5)
                        .clamp(self.bounds.left(), self.bounds.max_pet_x(pet_w));
                    self.facing = if target_x >= self.pos.x {
                        Facing::Right
                    } else {
                        Facing::Left
                    };
                    self.pos.x = target_x;
                    let dur = self.rand_range(5.0, 9.0);
                    self.latch_onto_window(win, false, dur);
                    return;
                }
            }
        }

        // Occasionally play the playful `mischief` animation briefly on its own.
        if self.rand_f32() < 0.08 {
            if self.ambient_sound_cooldown <= 0.0 && self.rand_f32() < 0.72 {
                self.push_sound(SoundId::CHIRP);
                self.ambient_sound_cooldown = self.rand_range(20.0, 36.0);
            }
            let dur = self.rand_range(2.0, 3.0);
            self.enter_state(PetState::Mischief, dur);
            return;
        }

        let roll = self.rand_f32();
        if self.last_grounded_was_walk {
            // Always take a calm breather after walking so the pet never paces nonstop.
            self.last_grounded_was_walk = false;
            if roll < 0.62 {
                self.maybe_emit_idle_chatter();
                let dur = self.rand_range(6.0, 13.0);
                self.enter_state(PetState::Sitting, dur);
            } else if roll < 0.88 {
                self.maybe_emit_idle_chatter();
                let dur = self.rand_range(3.0, 6.0);
                self.enter_state(PetState::Idle, dur);
            } else {
                if self.ambient_sound_cooldown <= 0.0 && self.rand_f32() < 0.65 {
                    self.push_sound(SoundId::YAWN);
                    self.ambient_sound_cooldown = self.rand_range(22.0, 38.0);
                }
                let dur = self.rand_range(1.8, 2.6);
                self.enter_state(PetState::Stretching, dur);
            }
            return;
        }

        if roll < 0.30 {
            let pet_w = self.size.0 as f32;
            let near_left = self.pos.x - self.bounds.left() < 140.0;
            let near_right = self.bounds.max_pet_x(pet_w) - self.pos.x < 140.0;
            self.facing = if near_left {
                Facing::Right
            } else if near_right {
                Facing::Left
            } else if self.rand_f32() < 0.5 {
                Facing::Left
            } else {
                Facing::Right
            };
            let dur = self.rand_range(2.0, 4.2);
            self.last_grounded_was_walk = true;
            self.enter_state(PetState::Walking, dur);
        } else if roll < 0.72 {
            self.maybe_emit_idle_chatter();
            let dur = self.rand_range(6.0, 13.5);
            self.enter_state(PetState::Sitting, dur);
        } else if roll < 0.90 {
            self.maybe_emit_idle_chatter();
            let dur = self.rand_range(3.0, 6.5);
            self.enter_state(PetState::Idle, dur);
        } else {
            if self.ambient_sound_cooldown <= 0.0 && self.rand_f32() < 0.65 {
                self.push_sound(SoundId::YAWN);
                self.ambient_sound_cooldown = self.rand_range(22.0, 38.0);
            }
            let dur = self.rand_range(1.8, 2.6);
            self.enter_state(PetState::Stretching, dur);
        }
    }

    fn maybe_emit_idle_chatter(&mut self) {
        if self.ambient_sound_cooldown > 0.0 || self.pomodoro.is_working() || self.music_playing {
            return;
        }
        let any_low = self
            .care_schema
            .needs
            .iter()
            .any(|n| self.need_values.get(&n.id) < n.warn_below);
        if any_low {
            if self.rand_f32() < 0.40 {
                self.push_sound(SoundId::SULKING);
                self.ambient_sound_cooldown = self.rand_range(30.0, 50.0);
            }
            return;
        }
        if self.overall_wellbeing() >= 65.0 && self.rand_f32() < 0.28 {
            let pick = self.rand_f32();
            let sfx = if pick < 0.40 {
                SoundId::HAPPY
            } else if pick < 0.75 {
                SoundId::VOCAL
            } else {
                SoundId::CHIRP
            };
            self.push_sound(sfx);
            self.ambient_sound_cooldown = self.rand_range(30.0, 55.0);
        }
    }
}
