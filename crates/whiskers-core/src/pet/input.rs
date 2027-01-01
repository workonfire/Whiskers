use crate::care_schema::SoundId;
use crate::physics::Vec2;

use super::{Facing, PetSimulation, PetState};

impl PetSimulation {
    pub fn on_pointer_down(&mut self, local_x: f32, local_y: f32, global_x: f32, global_y: f32) {
        let was_sustained = self.state.is_sustained();
        self.dragging = true;
        self.drag_moved_this_tick = false;
        self.perch_placed_by_user = false;
        self.music_on_window = false;
        self.toys.box_active = false;
        self.grab_offset = Vec2::new(local_x, local_y);
        self.last_cursor = Some(Vec2::new(global_x, global_y));
        self.vel = Vec2::ZERO;
        self.drag_velocity = Vec2::ZERO;
        self.drag_turn_cooldown = 0.0;
        self.drag_turn_accum = 0.0;
        self.last_drag_x = self.pos.x;
        self.last_head_local_x = None;
        self.pet_rub_accum = 0.0;
        if was_sustained {
            self.push_sound(SoundId::SURPRISED);
        } else {
            self.push_sound(SoundId::VOCAL);
        }
        self.enter_state(PetState::Dragged, 0.0);
    }

    pub fn on_pointer_move(&mut self, global_x: f32, global_y: f32, dt: f32) {
        self.last_cursor = Some(Vec2::new(global_x, global_y));
        if !self.dragging {
            self.detect_head_petting(global_x, global_y);
            return;
        }

        let target_x = global_x - self.grab_offset.x;
        let target_y = global_y - self.grab_offset.y;
        let pet_w = self.size.0 as f32;
        let pet_h = self.size.1 as f32;

        let clamped_x = target_x.clamp(self.bounds.left(), self.bounds.max_pet_x(pet_w));
        let clamped_y = target_y.clamp(self.bounds.top(), self.bounds.floor_y(pet_h));

        let dx = clamped_x - self.pos.x;
        let dy = clamped_y - self.pos.y;
        let safe_dt = dt.max(1.0 / 240.0);
        let inst_vx = dx / safe_dt;
        let inst_vy = dy / safe_dt;

        let alpha = 0.35;
        self.drag_velocity.x = self.drag_velocity.x * (1.0 - alpha) + inst_vx * alpha;
        self.drag_velocity.y = self.drag_velocity.y * (1.0 - alpha) + inst_vy * alpha;
        self.drag_velocity = self
            .drag_velocity
            .clamp_magnitude(self.physics.max_throw_speed);
        self.drag_moved_this_tick = true;

        // Require sustained horizontal travel and smoothed velocity (plus a brief cooldown)
        // before flipping facing during a drag so micro-jitter or vertical drags never twitch.
        const DRAG_TURN_SPEED: f32 = 110.0;
        const DRAG_TURN_DISTANCE: f32 = 18.0;
        const DRAG_TURN_COOLDOWN: f32 = 0.22;

        let facing_sign = match self.facing {
            Facing::Right => 1.0,
            Facing::Left => -1.0,
        };
        let against_facing = -dx * facing_sign;
        self.drag_turn_accum =
            (self.drag_turn_accum + against_facing).clamp(0.0, DRAG_TURN_DISTANCE * 2.0);

        let desired_facing = if self.drag_velocity.x >= DRAG_TURN_SPEED {
            Some(Facing::Right)
        } else if self.drag_velocity.x <= -DRAG_TURN_SPEED {
            Some(Facing::Left)
        } else {
            None
        };
        if let Some(desired) = desired_facing
            && desired != self.facing
            && self.drag_turn_cooldown <= 0.0
            && self.drag_turn_accum >= DRAG_TURN_DISTANCE
        {
            self.facing = desired;
            self.drag_turn_accum = 0.0;
            self.drag_turn_cooldown = DRAG_TURN_COOLDOWN;
        }

        self.pos.x = clamped_x;
        self.pos.y = clamped_y;
    }

    fn detect_head_petting(&mut self, global_x: f32, global_y: f32) {
        if !self.is_grounded_state()
            || self.state.is_sustained()
            || matches!(self.state, PetState::FocusWorking | PetState::ChasingLaser)
        {
            self.last_head_local_x = None;
            return;
        }
        let Some(hook) = self.care_schema.hooks.head_rub.clone() else {
            self.last_head_local_x = None;
            return;
        };

        let pet_w = self.size.0 as f32;
        let pet_h = self.size.1 as f32;
        let lx = global_x - self.pos.x;
        let ly = global_y - self.pos.y;

        let [hx0, hy0, hx1, hy1] = self.head_hitbox_norm;
        let in_head = lx >= pet_w * hx0
            && lx <= pet_w * hx1
            && ly >= pet_h * hy0
            && ly <= pet_h * hy1;

        if in_head {
            if let Some(prev_x) = self.last_head_local_x {
                let delta = (lx - prev_x).abs();
                if delta > 1.5 && delta < pet_w * 0.6 {
                    self.pet_rub_accum += delta;
                    if self.pet_rub_accum >= pet_w * 0.38 {
                        self.pet_rub_accum = 0.0;
                        self.need_values.apply_effects(&hook.effects);
                        if let Some(sound) = hook.sound {
                            self.push_sound(sound);
                        }
                        if hook.reward_coins > 0
                            && self.action_cooldowns.reward_secs("head_rub") <= 0.0
                        {
                            self.grant_coin_reward(hook.reward_coins);
                            self.action_cooldowns
                                .set_reward_secs("head_rub", hook.reward_cooldown_secs);
                        }
                        let animation = hook.animation.unwrap_or_else(|| "petted".to_string());
                        self.music_on_window = false;
                        self.enter_state(
                            PetState::ActionPlaying {
                                action_id: "head_rub".to_string(),
                                animation,
                                fallback_animations: hook.fallback_animations,
                                particle: hook.particle,
                                particle_color: None,
                            },
                            hook.duration_secs.max(0.2),
                        );
                    }
                }
            }
            self.last_head_local_x = Some(lx);
        } else {
            self.last_head_local_x = None;
        }
    }

    pub fn on_pointer_up(&mut self) {
        if !self.dragging {
            return;
        }
        self.dragging = false;
        self.vel = self
            .drag_velocity
            .clamp_magnitude(self.physics.max_throw_speed);
        self.drag_velocity = Vec2::ZERO;

        // When laser is active, resume 2D laser chasing immediately on release rather than latching to a window.
        if self.toys.laser_active && !self.pomodoro.is_working() && !self.anchored_for_menu {
            self.vel = Vec2::ZERO;
            self.perch_placed_by_user = false;
            self.ball_on_window = false;
            self.enter_state(PetState::ChasingLaser, 0.0);
            return;
        }

        // If released gently near a valid desktop window's top edge, snap & perch onto it!
        if self.vel.y > -420.0 && self.vel.length() < 750.0 {
            if let Some(win) = self.active_window {
                if self.can_latch_window(win) {
                    self.latch_onto_window(win, true, 0.0);
                    if self.toys.ball.is_some() && !self.pomodoro.is_working() {
                        let wb = self.window_ball_bounds(win);
                        self.ball_on_window = true;
                        if let Some(ball) = self.toys.ball.as_mut() {
                            ball.pos.x = ball
                                .pos
                                .x
                                .clamp(wb.left() + 20.0, (wb.right() - 20.0).max(wb.left() + 20.0));
                            ball.pos.y = (wb.bottom() - ball.radius).max(wb.top() + ball.radius);
                            ball.vel.y = 0.0;
                        }
                        self.enter_state(PetState::ChasingBall, 0.0);
                    }
                    return;
                }
            }
        }

        self.ball_on_window = false;

        let floor = self.bounds.floor_y(self.size.1 as f32);
        if (self.pos.y - floor).abs() < 1.5 && self.vel.y >= 0.0 {
            self.pos.y = floor;
            self.vel.y = 0.0;
            self.enter_state(PetState::Landing { hard: false }, 0.25);
        } else {
            if self.vel.length() >= 680.0 && self.vocal_reaction_cooldown <= 0.0 {
                self.push_sound(SoundId::SURPRISED);
                self.vocal_reaction_cooldown = 1.4;
            }
            self.enter_state(PetState::Falling, 0.0);
        }
    }
}
