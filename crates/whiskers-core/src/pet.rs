mod input;
mod interactions;
mod perch;
mod state;
mod tick;

#[cfg(test)]
mod tests;

pub use interactions::{ActionTriggerResult, MinigameOutcome};
pub use state::{BubbleKind, CoinPopup, Facing, PetAnimationFrame, PetState};

use std::collections::HashMap;

use crate::care::{
    ActionCooldowns, CharacterNeedState, DEFAULT_CHARACTER_ID, PetSettings, SAVE_VERSION,
    SaveData, unix_now,
};
use crate::care_schema::{ActionSpec, CareSchema, SoundId};
use crate::economy::{EconomyState, ShopCategory, ShopItemInfo};
use crate::physics::{PhysicsConfig, ScreenBounds, Vec2};
use crate::pomodoro::PomodoroTimer;
use crate::toys::ToyState;

const COIN_POPUP_DURATION_SECS: f32 = 1.8;
/// Minimum logical-pixel gap kept between the pet window edges and the mouse cursor
/// while chasing the laser so the pet stops beside the dot instead of blocking clicks.
const LASER_CURSOR_PADDING: f32 = 10.0;

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct PendingMinigame {
    pub(super) session_token: u64,
    pub(super) action_id: String,
    pub(super) minigame_id: String,
}

/// Core 2D physics, declarative care needs, toys, Pomodoro & autonomous FSM simulation.
#[derive(Debug, Clone)]
pub struct PetSimulation {
    pub pos: Vec2,
    pub vel: Vec2,
    pub size: (u32, u32),
    pub bounds: ScreenBounds,
    pub physics: PhysicsConfig,
    pub state: PetState,
    pub facing: Facing,
    pub state_time: f32,
    pub total_time: f32,
    /// Cumulative active time spent running Whiskers across sessions (whole seconds).
    total_time_spent_secs: u64,
    /// Fractional second accumulator for `total_time_spent_secs`.
    total_time_spent_frac: f64,
    /// Authoritative declarative need values for the currently active character.
    pub need_values: CharacterNeedState,
    /// Authoritative per-action and per-reward cooldowns for the currently active character.
    pub action_cooldowns: ActionCooldowns,
    pub move_speed_multiplier: f32,
    pub opacity: f32,
    pub sit_on_windows: bool,
    pub active_window: Option<ScreenBounds>,
    pub pomodoro: PomodoroTimer,
    pub toys: ToyState,
    pub economy: EconomyState,

    // Character-driven geometry, care schema, frozen per-character needs & wardrobe catalog
    active_character_id: String,
    /// Character ID owning `self.need_values` and `self.care_schema`.
    /// Tracked independently from `active_character_id` so calling `set_character_catalog`
    /// before `set_character_care_schema` can never skip freezing outgoing needs.
    needs_character_id: String,
    care_schema: CareSchema,
    saved_character_needs: HashMap<String, CharacterNeedState>,
    active_catalog: Vec<ShopItemInfo>,
    base_size: (u32, u32),
    head_hitbox_norm: [f32; 4],
    perch_foot_offset: f32,
    /// Horizontal offset from the perched window's left edge (`pos.x - win.left()`).
    perch_rel_x: f32,
    /// True when the user manually dragged & latched the pet onto a window (no short auto-hop timer).
    perch_placed_by_user: bool,

    state_duration: f32,
    /// Monotonically integrated animation clock (scaled with movement speed during walk/run).
    anim_time: f32,
    /// Prevents back-to-back autonomous walks so the pet rests between strolls.
    last_grounded_was_walk: bool,
    /// Cooldown preventing twitchy left/right flipping while following the cursor in idle/sit.
    cursor_turn_cooldown: f32,
    rng_state: u64,
    sound_queue: Vec<SoundId>,
    laser_play_cooldown: f32,
    ambient_sound_cooldown: f32,
    vocal_reaction_cooldown: f32,

    // Active one-shot mini-game session validation
    pending_minigame: Option<PendingMinigame>,
    next_minigame_token: u64,

    // Drag & pendulum state
    dragging: bool,
    drag_moved_this_tick: bool,
    grab_offset: Vec2,
    drag_velocity: Vec2,
    /// Cooldown preventing rapid left/right facing flips while dragging.
    drag_turn_cooldown: f32,
    /// Accumulated horizontal drag displacement opposite to the current facing.
    drag_turn_accum: f32,
    dangle_angle: f32,
    dangle_vel: f32,
    last_drag_x: f32,

    // Head petting gesture detection & coin popup
    last_head_local_x: Option<f32>,
    pet_rub_accum: f32,
    coin_popup_amount: u32,
    coin_popup_elapsed: f32,

    // Squash/stretch & gaze
    squash_y: f32,
    last_cursor: Option<Vec2>,
    blink_timer: f32,
    blink_duration: f32,
    /// When `true` (e.g. while the anchored quick-menu bubble is open),
    /// the pet stays stationary so the popup never runs away from the cursor.
    anchored_for_menu: bool,
    /// When `true`, the active yarn ball bounces along the perched window's top edge
    /// so the pet runs smoothly across the window instead of hopping off.
    ball_on_window: bool,
    /// External OS media playback signal (`true` when music/media is playing and enabled).
    music_playing: bool,
    /// When `true`, the pet is listening to music while perched on a desktop window's top edge.
    music_on_window: bool,
    /// Last observed `(win.left(), win.top())` of the perched window so moving the window
    /// carries both the pet and the yarn ball smoothly along with it.
    last_perch_win_origin: Option<(f32, f32)>,
    /// Brief grace period after intentionally hopping off a window so gravity doesn't
    /// immediately re-latch onto the same window edge.
    window_latch_cooldown: f32,
}

impl PetSimulation {
    pub fn new(bounds: ScreenBounds, size: (u32, u32)) -> Self {
        let pet_w = size.0 as f32;
        let pet_h = size.1 as f32;
        let start_x = bounds.left() + ((bounds.width as f32 - pet_w) * 0.5).max(0.0);
        let start_y = (bounds.floor_y(pet_h) - 120.0).max(bounds.top());
        let care_schema = CareSchema::default();
        let need_values = CharacterNeedState::from_schema(&care_schema, unix_now());

        Self {
            pos: Vec2::new(start_x, start_y),
            vel: Vec2::ZERO,
            size,
            bounds,
            physics: PhysicsConfig::default(),
            state: PetState::Falling,
            facing: Facing::Right,
            state_time: 0.0,
            total_time: 0.0,
            total_time_spent_secs: 0,
            total_time_spent_frac: 0.0,
            need_values,
            action_cooldowns: ActionCooldowns::default(),
            move_speed_multiplier: 1.0,
            opacity: 1.0,
            sit_on_windows: true,
            active_window: None,
            pomodoro: PomodoroTimer::default(),
            toys: ToyState::default(),
            economy: EconomyState::default(),
            active_character_id: DEFAULT_CHARACTER_ID.to_string(),
            needs_character_id: DEFAULT_CHARACTER_ID.to_string(),
            care_schema,
            saved_character_needs: HashMap::new(),
            active_catalog: Vec::new(),
            base_size: (160, 160),
            head_hitbox_norm: [42.0 / 160.0, 20.0 / 160.0, 118.0 / 160.0, 84.0 / 160.0],
            perch_foot_offset: 14.0,
            perch_rel_x: 0.0,
            perch_placed_by_user: false,
            state_duration: 2.5,
            anim_time: 0.0,
            last_grounded_was_walk: false,
            cursor_turn_cooldown: 0.0,
            rng_state: 0x5EED_CAFE_1234_5678,
            sound_queue: Vec::new(),
            laser_play_cooldown: 0.0,
            ambient_sound_cooldown: 14.0,
            vocal_reaction_cooldown: 0.0,
            pending_minigame: None,
            next_minigame_token: 1,
            dragging: false,
            drag_moved_this_tick: false,
            grab_offset: Vec2::new(pet_w * 0.5, pet_h * 0.3),
            drag_velocity: Vec2::ZERO,
            drag_turn_cooldown: 0.0,
            drag_turn_accum: 0.0,
            dangle_angle: 0.0,
            dangle_vel: 0.0,
            last_drag_x: start_x,
            last_head_local_x: None,
            pet_rub_accum: 0.0,
            coin_popup_amount: 0,
            coin_popup_elapsed: 0.0,
            squash_y: 1.0,
            last_cursor: None,
            blink_timer: 2.8,
            blink_duration: 0.0,
            anchored_for_menu: false,
            ball_on_window: false,
            music_playing: false,
            music_on_window: false,
            last_perch_win_origin: None,
            window_latch_cooldown: 0.0,
        }
    }

    pub fn with_seed(mut self, seed: u64) -> Self {
        self.rng_state = seed.max(1);
        self
    }

    pub fn take_sound_ids(&mut self) -> Vec<SoundId> {
        std::mem::take(&mut self.sound_queue)
    }

    pub(super) fn push_sound(&mut self, sound: impl Into<SoundId>) {
        self.sound_queue.push(sound.into());
    }

    pub fn care_schema(&self) -> &CareSchema {
        &self.care_schema
    }

    pub fn active_character_id(&self) -> &str {
        &self.active_character_id
    }

    pub fn total_time_spent_secs(&self) -> u64 {
        self.total_time_spent_secs
    }

    pub fn need_value(&self, need_id: &str) -> f32 {
        self.need_values.get(need_id)
    }

    pub fn set_need_value(&mut self, need_id: &str, value: f32) {
        self.need_values.set(need_id, value);
    }

    pub fn overall_wellbeing(&self) -> f32 {
        self.need_values.overall_score(&self.care_schema)
    }

    pub fn active_sustained_action(&self) -> Option<&str> {
        match &self.state {
            PetState::SustainedAction { action_id, .. } => Some(action_id.as_str()),
            _ => None,
        }
    }

    pub(super) fn active_sustained_spec(&self) -> Option<&ActionSpec> {
        self.active_sustained_action()
            .and_then(|id| self.care_schema.find_action(id))
    }

    pub fn apply_settings(&mut self, settings: &PetSettings) {
        self.move_speed_multiplier = settings.move_speed.clamp(0.3, 2.5);
        self.opacity = settings.opacity.clamp(0.3, 1.0);
        self.sit_on_windows = settings.sit_on_windows;
        if !self.sit_on_windows && self.is_perched_on_window() {
            self.ball_on_window = false;
            self.music_on_window = false;
            self.perch_placed_by_user = false;
            self.enter_state(PetState::Falling, 0.0);
        }
        if !settings.react_to_music
            || (!settings.music_detect_players && !settings.music_detect_browsers)
        {
            self.set_music_playing(false);
        }
    }

    pub fn set_music_playing(&mut self, playing: bool) {
        self.music_playing = playing;
    }

    pub fn is_music_playing(&self) -> bool {
        self.music_playing
    }

    /// Configures character-specific logical size, normalized head hitbox `[x0, y0, x1, y1]`,
    /// and window perch foot offset (in base logical pixels).
    pub fn set_character_geometry(
        &mut self,
        base_size: (u32, u32),
        head_hitbox_norm: [f32; 4],
        perch_foot_offset: f32,
    ) {
        self.base_size = (base_size.0.max(16), base_size.1.max(16));
        let x0 = head_hitbox_norm[0].clamp(0.0, 1.0);
        let y0 = head_hitbox_norm[1].clamp(0.0, 1.0);
        let x1 = head_hitbox_norm[2].clamp(x0, 1.0);
        let y1 = head_hitbox_norm[3].clamp(y0, 1.0);
        self.head_hitbox_norm = [x0, y0, x1, y1];
        self.perch_foot_offset = perch_foot_offset.clamp(0.0, self.base_size.1 as f32 * 0.5);
    }

    fn scaled_perch_offset(&self) -> f32 {
        let scale_y = self.size.1 as f32 / (self.base_size.1.max(1) as f32);
        self.perch_foot_offset * scale_y
    }

    pub fn set_active_window(&mut self, rect: Option<ScreenBounds>) {
        self.active_window = rect.filter(|r| r.width >= 180 && r.height >= 120);
    }

    pub fn set_character_catalog(&mut self, character_id: &str, catalog: Vec<ShopItemInfo>) {
        self.active_character_id = character_id.to_string();
        self.active_catalog = catalog;
        self.economy
            .ensure_defaults_for(&self.active_character_id, &self.active_catalog);
    }

    /// Switches the active character's declarative `CareSchema`, freezing the outgoing
    /// character's needs in `saved_character_needs` and restoring (or initializing) the
    /// incoming character's needs without applying offline decay for inactive time.
    pub fn set_character_care_schema(&mut self, character_id: &str, schema: CareSchema) {
        let now = unix_now();
        let switching = self.needs_character_id != character_id;
        if switching {
            let mut frozen = self.need_values.clone();
            frozen.last_active_unix = now;
            self.saved_character_needs
                .insert(self.needs_character_id.clone(), frozen);

            self.active_character_id = character_id.to_string();
            self.needs_character_id = character_id.to_string();
            self.care_schema = schema;
            let mut next_needs = self
                .saved_character_needs
                .get(character_id)
                .cloned()
                .unwrap_or_else(|| CharacterNeedState::from_schema(&self.care_schema, now));
            next_needs.ensure_schema_defaults(&self.care_schema);
            next_needs.last_active_unix = now;
            self.need_values = next_needs;

            self.action_cooldowns.clear();
            self.pending_minigame = None;

            if matches!(
                self.state,
                PetState::ActionPlaying { .. } | PetState::SustainedAction { .. }
            ) {
                self.enter_state(PetState::Idle, 2.0);
            }
        } else {
            self.active_character_id = character_id.to_string();
            self.care_schema = schema;
            self.need_values.ensure_schema_defaults(&self.care_schema);
        }
    }

    /// Atomically switches the active character's care schema and wardrobe catalog.
    pub fn switch_character(
        &mut self,
        character_id: &str,
        schema: CareSchema,
        catalog: Vec<ShopItemInfo>,
    ) {
        self.set_character_care_schema(character_id, schema);
        self.set_character_catalog(character_id, catalog);
    }

    pub fn active_catalog(&self) -> &[ShopItemInfo] {
        &self.active_catalog
    }

    fn find_catalog_item(
        &self,
        category: Option<ShopCategory>,
        item_id: &str,
    ) -> Option<&ShopItemInfo> {
        self.active_catalog
            .iter()
            .find(|it| it.id == item_id && category.map(|c| it.category == c).unwrap_or(true))
    }

    /// Restores simulation state from a save file.
    /// Offline elapsed decay is applied ONLY to the character that was active in the save;
    /// all other characters remain frozen at their saved need values.
    pub fn restore_from_save(&mut self, save: &SaveData) {
        let mut sanitized = save.clone();
        sanitized.sanitize();

        self.active_character_id = sanitized.settings.character_id.clone();
        self.needs_character_id = sanitized.settings.character_id.clone();
        self.saved_character_needs = sanitized.character_needs.clone();
        self.pomodoro.completed_sessions = sanitized.pomodoro_completed;
        self.economy = sanitized.economy.clone();
        self.total_time_spent_secs = sanitized.total_time_spent_secs;
        self.total_time_spent_frac = 0.0;
        if !self.active_catalog.is_empty() {
            self.economy
                .ensure_defaults_for(&self.active_character_id, &self.active_catalog);
        }
        self.apply_settings(&sanitized.settings);

        let now = unix_now();
        let mut active_needs = self
            .saved_character_needs
            .get(&self.active_character_id)
            .cloned()
            .unwrap_or_else(|| CharacterNeedState::from_schema(&self.care_schema, now));
        active_needs.ensure_schema_defaults(&self.care_schema);
        if now > sanitized.last_saved_unix {
            active_needs.apply_offline_elapsed(now - sanitized.last_saved_unix, &self.care_schema);
        }
        active_needs.last_active_unix = now;
        self.need_values = active_needs;
    }

    pub fn to_save_data(&self, settings: &PetSettings) -> SaveData {
        let now = unix_now();
        let mut character_needs = self.saved_character_needs.clone();
        let mut active = self.need_values.clone();
        active.last_active_unix = now;
        character_needs.insert(self.needs_character_id.clone(), active);

        SaveData {
            version: SAVE_VERSION,
            character_needs,
            settings: settings.clone(),
            last_saved_unix: now,
            pomodoro_completed: self.pomodoro.completed_sessions,
            economy: self.economy.clone(),
            total_time_spent_secs: self.total_time_spent_secs,
        }
    }

    pub fn set_size(&mut self, size: (u32, u32)) {
        if self.size == size || size.0 == 0 || size.1 == 0 {
            return;
        }
        let old_center_x = self.pos.x + self.size.0 as f32 * 0.5;
        let old_bottom = self.pos.y + self.size.1 as f32;
        self.size = size;
        let pet_w = size.0 as f32;
        let pet_h = size.1 as f32;
        self.pos.x = (old_center_x - pet_w * 0.5)
            .clamp(self.bounds.left(), self.bounds.max_pet_x(pet_w));
        self.pos.y = (old_bottom - pet_h).clamp(self.bounds.top(), self.bounds.floor_y(pet_h));
        if self.is_perched_on_window() {
            if let Some(win) = self.active_window {
                self.perch_rel_x = self.pos.x - win.left();
            }
        }
    }

    pub fn last_cursor(&self) -> Option<Vec2> {
        self.last_cursor
    }

    pub fn set_position(&mut self, x: f32, y: f32) {
        let pet_w = self.size.0 as f32;
        let pet_h = self.size.1 as f32;
        self.pos.x = x.clamp(self.bounds.left(), self.bounds.max_pet_x(pet_w));
        self.pos.y = y.clamp(self.bounds.top(), self.bounds.floor_y(pet_h));
    }

    pub fn window_position(&self) -> (i32, i32) {
        (self.pos.x.round() as i32, self.pos.y.round() as i32)
    }

    pub fn is_dragging(&self) -> bool {
        self.dragging
    }

    pub fn is_in_sustained_action(&self) -> bool {
        self.state.is_sustained()
    }

    pub fn set_cursor_global(&mut self, x: f32, y: f32) {
        self.last_cursor = Some(Vec2::new(x, y));
    }

    pub fn has_active_coin_popup(&self) -> bool {
        self.coin_popup_amount > 0 && self.coin_popup_elapsed < COIN_POPUP_DURATION_SECS
    }

    fn active_need_bubbles(&self) -> Vec<(f32, BubbleKind)> {
        let mut alerts = Vec::with_capacity(self.care_schema.needs.len());
        for need in &self.care_schema.needs {
            let val = self.need_values.get(&need.id);
            if val < need.warn_below {
                let Some(text) = need.bubble.as_ref().filter(|t| !t.is_empty()) else {
                    continue;
                };
                // Normalize urgency relative to each need's warning threshold (aligned at 30%).
                let urgency = val - (need.warn_below - 30.0);
                alerts.push((
                    urgency,
                    BubbleKind::NeedAlert {
                        need_id: need.id.clone(),
                        text: text.clone(),
                        color_rgb: need.color_rgb(),
                    },
                ));
            }
        }
        alerts.sort_by(|a, b| a.0.total_cmp(&b.0));
        alerts
    }

    fn periodic_need_bubble(&self) -> Option<BubbleKind> {
        const CYCLE_SECS: f32 = 8.0;
        const SHOW_SECS: f32 = 3.2;
        let needs = self.active_need_bubbles();
        if needs.is_empty() {
            return None;
        }
        let phase = self.total_time.rem_euclid(CYCLE_SECS);
        if phase >= SHOW_SECS {
            return None;
        }
        let cycle_idx = (self.total_time.max(0.0) / CYCLE_SECS).floor() as usize;
        Some(needs[cycle_idx % needs.len()].1.clone())
    }

    fn sulking_need_bubble(&self) -> Option<BubbleKind> {
        self.active_need_bubbles()
            .into_iter()
            .next()
            .map(|(_, kind)| kind)
    }

    pub fn animation_frame(&self) -> PetAnimationFrame {
        let bubble = match &self.state {
            PetState::ActionPlaying {
                particle,
                particle_color,
                ..
            } => BubbleKind::from_particle(*particle, *particle_color),
            PetState::SustainedAction { particle, .. } => BubbleKind::from_particle(*particle, None),
            PetState::Sulking => self.sulking_need_bubble(),
            PetState::FocusWorking | PetState::ListeningMusic => Some(BubbleKind::MusicNotes),
            PetState::FocusBreak => Some(BubbleKind::WaterBreak),
            PetState::Dragged if self.is_hovering_perch_target() => Some(BubbleKind::Sparkle),
            PetState::Dragged | PetState::Falling => None,
            _ => self.periodic_need_bubble(),
        };

        let base_w = self.base_size.0 as f32;
        let base_h = self.base_size.1 as f32;
        let scale_x = base_w / (self.size.0.max(1) as f32);
        let scale_y = base_h / (self.size.1.max(1) as f32);

        let laser_dot_local = if self.toys.laser_active {
            self.last_cursor.map(|c| {
                let lx = ((c.x - self.pos.x) * scale_x).clamp(14.0, (base_w - 14.0).max(14.0));
                let ly = ((c.y - self.pos.y) * scale_y).clamp(14.0, (base_h - 12.0).max(14.0));
                Vec2::new(lx, ly)
            })
        } else {
            None
        };

        let yarn_ball_local = self.toys.ball.as_ref().map(|b| {
            let lx = ((b.pos.x - self.pos.x) * scale_x).clamp(16.0, (base_w - 16.0).max(16.0));
            let ly = ((b.pos.y - self.pos.y) * scale_y).clamp(18.0, (base_h - 16.0).max(16.0));
            (Vec2::new(lx, ly), b.spin)
        });

        let coin_popup = if self.has_active_coin_popup() {
            Some(CoinPopup {
                amount: self.coin_popup_amount,
                progress: (self.coin_popup_elapsed / COIN_POPUP_DURATION_SECS).clamp(0.0, 1.0),
            })
        } else {
            None
        };

        let loadout = self.economy.loadout(&self.active_character_id);
        PetAnimationFrame {
            state: self.state.clone(),
            facing: self.facing,
            state_time: self.anim_time,
            total_time: self.total_time,
            dangle_angle: self.dangle_angle,
            squash_y: self.squash_y,
            eye_look: self.compute_eye_look(),
            is_blinking: self.blink_duration > 0.0,
            grounded: self.is_grounded_state() && !self.is_above_floor(),
            opacity: self.opacity,
            bubble,
            coin_popup,
            laser_dot_local,
            yarn_ball_local,
            outfit: loadout.outfit,
            accessory: loadout.accessory,
            color_variant: loadout.color,
        }
    }

    fn is_grounded_state(&self) -> bool {
        !matches!(self.state, PetState::Dragged | PetState::Falling)
    }

    fn is_on_floor_state(&self) -> bool {
        self.is_grounded_state() && !self.is_perched_on_window()
    }

    fn is_above_floor(&self) -> bool {
        self.pos.y < self.bounds.floor_y(self.size.1 as f32) - 2.0
    }

    fn enter_state(&mut self, state: PetState, duration: f32) {
        self.state = state;
        self.state_time = 0.0;
        self.anim_time = 0.0;
        self.state_duration = duration;
    }

    fn update_blink(&mut self, dt: f32) {
        if self.blink_duration > 0.0 {
            self.blink_duration = (self.blink_duration - dt).max(0.0);
        } else {
            self.blink_timer -= dt;
            if self.blink_timer <= 0.0 {
                self.blink_duration = 0.13;
                self.blink_timer = self.rand_range(2.4, 5.8);
            }
        }
    }

    fn compute_eye_look(&self) -> Vec2 {
        let target = if let Some(ball) = &self.toys.ball {
            Some(ball.pos)
        } else {
            self.last_cursor
        };
        let Some(cursor) = target else {
            return Vec2::ZERO;
        };
        let [hx0, hy0, hx1, hy1] = self.head_hitbox_norm;
        let head_x = self.pos.x + self.size.0 as f32 * ((hx0 + hx1) * 0.5);
        let head_y = self.pos.y + self.size.1 as f32 * ((hy0 + hy1) * 0.5);
        let dx = (cursor.x - head_x) / 240.0;
        let dy = (cursor.y - head_y) / 240.0;
        Vec2::new(dx.clamp(-1.0, 1.0), dy.clamp(-1.0, 1.0))
    }

    fn next_u64(&mut self) -> u64 {
        self.rng_state = self.rng_state.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.rng_state;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    fn rand_f32(&mut self) -> f32 {
        ((self.next_u64() >> 40) as f32) / ((1u32 << 24) as f32)
    }

    fn rand_range(&mut self, min: f32, max: f32) -> f32 {
        min + (max - min) * self.rand_f32()
    }
}
