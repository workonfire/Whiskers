use std::collections::{BTreeMap, BTreeSet};

use crate::care_schema::{ActionMode, ActionSpec, SoundId};
use crate::economy::ShopCategory;
use crate::physics::Vec2;
use crate::toys::BallToy;

use super::{COIN_POPUP_DURATION_SECS, Facing, PendingMinigame, PetSimulation, PetState};

/// Outcome of calling [`PetSimulation::trigger_action`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ActionTriggerResult {
    Triggered,
    StoppedSustained,
    OnCooldown { remaining_secs: u32 },
    NeedFull { need_ids: Vec<String> },
    UnknownAction,
    LaunchMinigame {
        session_token: u64,
        action_id: String,
        minigame_id: String,
    },
}

/// Summary returned after completing a mini-game session via [`PetSimulation::complete_minigame`].
#[derive(Debug, Clone, PartialEq)]
pub struct MinigameOutcome {
    pub action_id: String,
    pub minigame_id: String,
    pub score: f32,
    pub coins_earned: u32,
    pub applied_effects: BTreeMap<String, f32>,
}

impl PetSimulation {
    // --- Wardrobe & Shop ---

    pub fn buy_item(
        &mut self,
        category: Option<ShopCategory>,
        item_id: &str,
    ) -> Result<(), &'static str> {
        let item = self
            .find_catalog_item(category, item_id)
            .ok_or("unknown item")?
            .clone();
        let already = self.economy.owns(&self.active_character_id, &item);
        self.economy
            .buy_and_equip(&self.active_character_id, &item)?;
        if !already {
            self.push_sound(SoundId::COIN);
        }
        Ok(())
    }

    pub fn equip_item(
        &mut self,
        category: Option<ShopCategory>,
        item_id: &str,
    ) -> Result<(), &'static str> {
        let item = self
            .find_catalog_item(category, item_id)
            .ok_or("unknown item")?
            .clone();
        self.economy.equip(&self.active_character_id, &item)?;
        self.push_sound(SoundId::HAPPY);
        Ok(())
    }

    // --- Declarative Care Interactions & Mini-Games ---

    pub(super) fn grant_coin_reward(&mut self, amount: u32) {
        if amount == 0 {
            return;
        }
        self.economy.earn(amount);
        if self.coin_popup_amount > 0 && self.coin_popup_elapsed < COIN_POPUP_DURATION_SECS {
            self.coin_popup_amount = self.coin_popup_amount.saturating_add(amount);
            self.coin_popup_elapsed = 0.0;
        } else {
            self.coin_popup_amount = amount;
            self.coin_popup_elapsed = 0.0;
        }
    }

    pub(super) fn enter_sustained_action(&mut self, action: &ActionSpec) {
        self.toys.laser_active = false;
        self.toys.ball = None;
        self.ball_on_window = false;
        self.music_on_window = false;
        self.toys.box_active = false;
        self.vel = Vec2::ZERO;
        if self.is_on_floor_state() && self.is_above_floor() {
            self.pos.y = self.bounds.floor_y(self.size.1 as f32);
        }
        let animation = action
            .animation
            .clone()
            .unwrap_or_else(|| "sleep".to_string());
        self.enter_state(
            PetState::SustainedAction {
                action_id: action.id.clone(),
                animation,
                fallback_animations: action.fallback_animations.clone(),
                particle: action.particle,
            },
            0.0,
        );
    }

    /// Exits any currently active `SustainedAction`, playing its exit animation and sound.
    pub fn stop_sustained_action(&mut self) -> bool {
        let Some(action_id) = self.active_sustained_action().map(str::to_string) else {
            return false;
        };
        let spec = self.care_schema.find_action(&action_id).cloned();
        if let Some(exit_sound) = spec.as_ref().and_then(|a| a.exit_sound.clone()) {
            self.push_sound(exit_sound);
        } else {
            self.push_sound(SoundId::VOCAL);
        }
        let exit_anim = spec
            .as_ref()
            .and_then(|a| a.exit_animation.clone())
            .unwrap_or_else(|| "stretch".to_string());
        let exit_dur = spec.as_ref().map(|a| a.exit_duration_secs).unwrap_or(1.6);
        if exit_anim == "stretch" {
            self.enter_state(PetState::Stretching, exit_dur);
        } else {
            self.enter_state(
                PetState::ActionPlaying {
                    action_id,
                    animation: exit_anim,
                    fallback_animations: vec!["stretch".to_string(), "idle".to_string()],
                    particle: crate::care_schema::ParticleKind::None,
                    particle_color: None,
                },
                exit_dur,
            );
        }
        true
    }

    /// Returns `true` when `action_id` cannot be triggered because its target need(s)
    /// are already at 100%. Active `ToggleState` actions return `false` so stopping them
    /// (e.g. waking up) remains available.
    pub fn is_action_need_full(&self, action_id: &str) -> bool {
        let Some(action) = self.care_schema.find_action(action_id) else {
            return false;
        };
        if action.mode == ActionMode::ToggleState
            && self.active_sustained_action() == Some(action.id.as_str())
        {
            return false;
        }
        self.care_schema
            .is_action_blocked_by_full_needs(action, &self.need_values.values)
    }

    fn blocking_full_need_ids(&self, action: &ActionSpec) -> Option<Vec<String>> {
        let blocking = self
            .care_schema
            .blocking_full_needs(action, &self.need_values.values);
        if blocking.is_empty() {
            None
        } else {
            Some(blocking.into_iter().map(|n| n.id.clone()).collect())
        }
    }

    /// Executes any declarative care action (`Instant`, `ToggleState`, or `Minigame`) by ID.
    ///
    /// For `Minigame` actions, cooldown starts immediately on launch and a one-shot
    /// `session_token` is returned for subsequent [`PetSimulation::complete_minigame`].
    pub fn trigger_action(&mut self, action_id: &str) -> ActionTriggerResult {
        let Some(action) = self.care_schema.find_action(action_id).cloned() else {
            return ActionTriggerResult::UnknownAction;
        };

        match action.mode {
            ActionMode::ToggleState => {
                if self.active_sustained_action() == Some(action.id.as_str()) {
                    self.stop_sustained_action();
                    return ActionTriggerResult::StoppedSustained;
                }
                let rem = self.action_cooldowns.remaining_secs(&action.id);
                if rem > 0 {
                    return ActionTriggerResult::OnCooldown { remaining_secs: rem };
                }
                if let Some(need_ids) = self.blocking_full_need_ids(&action) {
                    return ActionTriggerResult::NeedFull { need_ids };
                }
                self.action_cooldowns
                    .set_action_secs(&action.id, action.cooldown_secs);
                if let Some(sound) = &action.sound {
                    self.push_sound(sound.clone());
                }
                self.enter_sustained_action(&action);
                ActionTriggerResult::Triggered
            }
            ActionMode::Instant => {
                let rem = self.action_cooldowns.remaining_secs(&action.id);
                if rem > 0 {
                    return ActionTriggerResult::OnCooldown { remaining_secs: rem };
                }
                if let Some(need_ids) = self.blocking_full_need_ids(&action) {
                    return ActionTriggerResult::NeedFull { need_ids };
                }
                self.action_cooldowns
                    .set_action_secs(&action.id, action.cooldown_secs);

                // Evaluate reward threshold BEFORE applying effects so "needed" checks work identically.
                if let Some(reward) = &action.reward {
                    let threshold_met = reward.if_any_below.is_empty()
                        || reward
                            .if_any_below
                            .iter()
                            .any(|(need_id, &limit)| self.need_values.get(need_id) < limit);
                    let reward_key = reward
                        .cooldown_group
                        .as_deref()
                        .unwrap_or(action.id.as_str());
                    if threshold_met && self.action_cooldowns.reward_secs(reward_key) <= 0.0 {
                        self.grant_coin_reward(reward.coins);
                        self.action_cooldowns
                            .set_reward_secs(reward_key, reward.cooldown_secs);
                    }
                }

                self.need_values.apply_effects(&action.effects);
                self.toys.box_active = false;
                self.vel = Vec2::ZERO;
                if let Some(sq) = action.squash_y {
                    self.squash_y = sq;
                }
                if let Some(sound) = &action.sound {
                    self.push_sound(sound.clone());
                }
                if self.is_grounded_state() && !self.pomodoro.is_working() {
                    let animation = action
                        .animation
                        .clone()
                        .unwrap_or_else(|| "idle".to_string());
                    self.music_on_window = false;
                    self.enter_state(
                        PetState::ActionPlaying {
                            action_id: action.id.clone(),
                            animation,
                            fallback_animations: action.fallback_animations.clone(),
                            particle: action.particle,
                            particle_color: action.particle_color_rgb(),
                        },
                        action.duration_secs.max(0.2),
                    );
                }
                ActionTriggerResult::Triggered
            }
            ActionMode::Minigame => {
                let Some(minigame_id) = action.minigame.clone() else {
                    return ActionTriggerResult::UnknownAction;
                };
                if self.care_schema.find_minigame(&minigame_id).is_none() {
                    return ActionTriggerResult::UnknownAction;
                }
                let rem = self.action_cooldowns.remaining_secs(&action.id);
                if rem > 0 {
                    return ActionTriggerResult::OnCooldown { remaining_secs: rem };
                }
                if let Some(need_ids) = self.blocking_full_need_ids(&action) {
                    return ActionTriggerResult::NeedFull { need_ids };
                }
                // Cooldown starts immediately when the mini-game launches.
                self.action_cooldowns
                    .set_action_secs(&action.id, action.cooldown_secs);
                let session_token = self.next_minigame_token;
                self.next_minigame_token = self.next_minigame_token.wrapping_add(1).max(1);
                self.pending_minigame = Some(PendingMinigame {
                    session_token,
                    action_id: action.id.clone(),
                    minigame_id: minigame_id.clone(),
                });
                ActionTriggerResult::LaunchMinigame {
                    session_token,
                    action_id: action.id,
                    minigame_id,
                }
            }
        }
    }

    /// Completes an active mini-game session, validating the one-shot `session_token`
    /// and applying score-interpolated need effects and coin rewards.
    pub fn complete_minigame(
        &mut self,
        session_token: u64,
        action_id: &str,
        score: f32,
    ) -> Result<MinigameOutcome, &'static str> {
        let Some(pending) = self.pending_minigame.as_ref() else {
            return Err("no active minigame session");
        };
        if pending.session_token != session_token || pending.action_id != action_id {
            return Err("invalid minigame session token");
        }
        let pending = self.pending_minigame.take().unwrap();
        let score = score.clamp(0.0, 1.0);

        let mg = self
            .care_schema
            .find_minigame(&pending.minigame_id)
            .cloned()
            .ok_or("unknown minigame")?;
        let action = self.care_schema.find_action(&pending.action_id).cloned();

        let all_need_ids: BTreeSet<String> = mg
            .min_effects
            .keys()
            .chain(mg.max_effects.keys())
            .cloned()
            .collect();
        let mut applied_effects = BTreeMap::new();
        for need_id in all_need_ids {
            let min_val = mg.min_effects.get(&need_id).copied().unwrap_or(0.0);
            let max_val = mg.max_effects.get(&need_id).copied().unwrap_or(min_val);
            let delta = min_val + (max_val - min_val) * score;
            if delta.abs() > 1e-4 {
                self.need_values.add(&need_id, delta);
                applied_effects.insert(need_id, delta);
            }
        }

        let low_c = mg.min_coins.min(mg.max_coins);
        let high_c = mg.max_coins.max(mg.min_coins);
        let coins_earned = (low_c as f32 + (high_c - low_c) as f32 * score).round() as u32;
        if coins_earned > 0 {
            self.grant_coin_reward(coins_earned);
        }

        if score >= 0.5 {
            if let Some(sfx) = mg
                .sound_win
                .clone()
                .or_else(|| action.as_ref().and_then(|a| a.sound.clone()))
            {
                self.push_sound(sfx);
            } else {
                self.push_sound(SoundId::HAPPY);
            }
        } else if let Some(sfx) = mg.sound_fail.clone() {
            self.push_sound(sfx);
        }

        if let Some(act) = action
            && self.is_grounded_state()
            && !self.pomodoro.is_working()
        {
            let particle_color = act.particle_color_rgb();
            let animation = act.animation.unwrap_or_else(|| "idle".to_string());
            self.toys.box_active = false;
            self.music_on_window = false;
            self.vel = Vec2::ZERO;
            self.squash_y = act.squash_y.unwrap_or(0.92);
            self.enter_state(
                PetState::ActionPlaying {
                    action_id: act.id,
                    animation,
                    fallback_animations: act.fallback_animations,
                    particle: act.particle,
                    particle_color,
                },
                act.duration_secs.max(0.2),
            );
        }

        Ok(MinigameOutcome {
            action_id: pending.action_id,
            minigame_id: pending.minigame_id,
            score,
            coins_earned,
            applied_effects,
        })
    }

    // --- Desktop Toys (unchanged) ---

    pub fn toggle_laser(&mut self) {
        self.toys.laser_active = !self.toys.laser_active;
        if self.toys.laser_active {
            self.toys.ball = None;
            self.ball_on_window = false;
            self.music_on_window = false;
            self.toys.box_active = false;
            self.perch_placed_by_user = false;
            self.push_sound(SoundId::CHIRP);
            if self.is_grounded_state() && !self.pomodoro.is_working() && !self.anchored_for_menu {
                self.enter_state(PetState::ChasingLaser, 0.0);
            }
        } else if matches!(self.state, PetState::ChasingLaser) {
            if !self.anchored_for_menu && self.is_above_floor() {
                self.vel = Vec2::ZERO;
                self.enter_state(PetState::Falling, 0.0);
            } else {
                let dur = self.rand_range(1.5, 2.5);
                self.enter_state(PetState::Idle, dur);
            }
        } else if !self.anchored_for_menu && self.is_on_floor_state() && self.is_above_floor() {
            self.vel = Vec2::ZERO;
            self.enter_state(PetState::Falling, 0.0);
        }
    }

    pub fn toggle_ball(&mut self) {
        if self.toys.ball.is_some() {
            self.toys.ball = None;
            let was_on_window = self.ball_on_window;
            self.ball_on_window = false;
            if matches!(self.state, PetState::ChasingBall) {
                if was_on_window && self.valid_perch_window().is_some() {
                    self.perch_placed_by_user = true;
                    self.vel = Vec2::ZERO;
                    self.enter_state(PetState::PerchingOnWindow, 0.0);
                } else {
                    let dur = self.rand_range(1.5, 2.5);
                    self.enter_state(PetState::Idle, dur);
                }
            }
        } else {
            self.spawn_ball();
        }
    }

    pub fn spawn_ball(&mut self) {
        self.toys.laser_active = false;
        self.toys.box_active = false;
        let pet_w = self.size.0 as f32;
        let dir = match self.facing {
            Facing::Right => 1.0,
            Facing::Left => -1.0,
        };

        let on_window = self.is_perched_on_window();
        if on_window {
            if let Some(win) = self.valid_perch_window() {
                let wb = self.window_ball_bounds(win);
                let spawn_x = (self.pos.x + pet_w * 0.5 + dir * 70.0)
                    .clamp(wb.left() + 20.0, (wb.right() - 20.0).max(wb.left() + 20.0));
                let spawn_y = (wb.bottom() - 36.0).max(wb.top() + 20.0);
                self.music_on_window = false;
                self.ball_on_window = true;
                self.last_perch_win_origin = Some((win.left(), win.top()));
                self.toys.ball = Some(BallToy::spawn(
                    Vec2::new(spawn_x, spawn_y),
                    Vec2::new(dir * 260.0, -260.0),
                ));
                self.push_sound(SoundId::BOUNCE);
                if !self.pomodoro.is_working() && !self.anchored_for_menu {
                    self.enter_state(PetState::ChasingBall, 0.0);
                }
                return;
            }
        }

        self.ball_on_window = false;
        let spawn_x = (self.pos.x + pet_w * 0.5 + dir * 70.0)
            .clamp(self.bounds.left() + 24.0, self.bounds.right() - 24.0);
        let spawn_y = (self.pos.y + 20.0).max(self.bounds.top() + 24.0);
        self.toys.ball = Some(BallToy::spawn(
            Vec2::new(spawn_x, spawn_y),
            Vec2::new(dir * 320.0, -340.0),
        ));
        self.push_sound(SoundId::BOUNCE);
        if self.is_on_floor_state() && !self.pomodoro.is_working() {
            if self.is_above_floor() {
                self.vel = Vec2::ZERO;
                self.enter_state(PetState::Falling, 0.0);
            } else if !self.anchored_for_menu {
                self.enter_state(PetState::ChasingBall, 0.0);
            }
        }
    }

    pub fn toggle_box(&mut self) {
        self.toys.box_active = !self.toys.box_active;
        if self.toys.box_active {
            self.toys.laser_active = false;
            self.toys.ball = None;
            self.ball_on_window = false;
            self.music_on_window = false;
            self.vel = Vec2::ZERO;
            self.squash_y = 0.86;
            self.push_sound(SoundId::HAPPY);
            if self.is_on_floor_state() && !self.pomodoro.is_working() {
                if self.is_above_floor() {
                    self.enter_state(PetState::Falling, 0.0);
                } else {
                    self.enter_state(PetState::InBox, 0.0);
                }
            }
        } else if matches!(self.state, PetState::InBox) {
            let dur = self.rand_range(1.2, 2.2);
            self.enter_state(PetState::Idle, dur);
        }
    }

    // --- Pomodoro / Study Buddy ---

    pub fn start_pomodoro(&mut self, work_mins: u32, break_mins: u32) {
        self.toys.laser_active = false;
        self.toys.ball = None;
        self.ball_on_window = false;
        self.music_on_window = false;
        self.toys.box_active = false;
        self.pomodoro.start(work_mins, break_mins);
        self.push_sound(SoundId::POMODORO_BELL);
        if self.is_on_floor_state() {
            if self.is_above_floor() {
                self.vel = Vec2::ZERO;
                self.enter_state(PetState::Falling, 0.0);
            } else {
                self.enter_state(PetState::FocusWorking, 0.0);
            }
        }
    }

    pub fn pause_pomodoro(&mut self) {
        self.pomodoro.pause();
        if matches!(self.state, PetState::FocusWorking | PetState::FocusBreak) {
            let dur = self.rand_range(1.5, 3.0);
            self.enter_state(PetState::Sitting, dur);
        }
    }

    pub fn resume_pomodoro(&mut self) {
        self.pomodoro.resume();
        if self.is_grounded_state() {
            if self.pomodoro.is_working() {
                self.enter_state(PetState::FocusWorking, 0.0);
            } else if self.pomodoro.is_break() {
                self.enter_state(PetState::FocusBreak, 0.0);
            }
        }
    }

    pub fn reset_pomodoro(&mut self) {
        self.pomodoro.reset();
        if matches!(self.state, PetState::FocusWorking | PetState::FocusBreak) {
            let dur = self.rand_range(1.5, 2.5);
            self.enter_state(PetState::Idle, dur);
        }
    }
}
