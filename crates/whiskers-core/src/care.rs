use std::collections::{BTreeMap, HashMap};
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

use crate::care_schema::{ActionSpec, CareSchema, SoundId};
use crate::economy::EconomyState;
use crate::i18n::Language;

pub const SAVE_VERSION: u32 = 6;
pub const DEFAULT_CHARACTER_ID: &str = "catboy";
pub const DEFAULT_SKIN_ID: &str = "default";
pub const MAX_CHARACTER_NAME_LEN: usize = 32;
pub const MIN_PET_SCALE: f32 = 0.5;
pub const MAX_PET_SCALE: f32 = 4.0;
pub const DEFAULT_PET_SCALE: f32 = 1.0;
/// Base render multiplier applied to character `base_size` (typically 160×160),
/// so default `1.0x` renders at half the legacy size (80×80 logical px, 1:1 native sprites).
pub const BASE_RENDER_SCALE: f32 = 0.5;
/// Per-action cooldown duration (in seconds) for each Care action (feed, pet, sleep, brush, bath).
pub const CARE_ACTION_COOLDOWN_SECS: f32 = 30.0;

/// Remaining per-action cooldown durations (in seconds) for each food item and the four Care actions.
#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct CareCooldowns {
    pub food_secs: [f32; 5],
    pub pet_secs: f32,
    pub sleep_secs: f32,
    pub brush_secs: f32,
    pub bath_secs: f32,
}

impl CareCooldowns {
    pub fn tick(&mut self, dt: f32) {
        for secs in &mut self.food_secs {
            *secs = (*secs - dt).max(0.0);
        }
        self.pet_secs = (self.pet_secs - dt).max(0.0);
        self.sleep_secs = (self.sleep_secs - dt).max(0.0);
        self.brush_secs = (self.brush_secs - dt).max(0.0);
        self.bath_secs = (self.bath_secs - dt).max(0.0);
    }

    pub fn food_secs(&self, food: FoodKind) -> f32 {
        self.food_secs[food.index()]
    }

    pub fn set_food_secs(&mut self, food: FoodKind, secs: f32) {
        self.food_secs[food.index()] = secs.max(0.0);
    }

    pub fn food_remaining_secs(&self, food: FoodKind) -> u32 {
        Self::ceil_secs(self.food_secs[food.index()])
    }

    pub fn food_remaining_array(&self) -> [u32; 5] {
        [
            Self::ceil_secs(self.food_secs[0]),
            Self::ceil_secs(self.food_secs[1]),
            Self::ceil_secs(self.food_secs[2]),
            Self::ceil_secs(self.food_secs[3]),
            Self::ceil_secs(self.food_secs[4]),
        ]
    }

    pub fn food_on_cooldown_array(&self) -> [bool; 5] {
        [
            self.food_secs[0] > 0.0,
            self.food_secs[1] > 0.0,
            self.food_secs[2] > 0.0,
            self.food_secs[3] > 0.0,
            self.food_secs[4] > 0.0,
        ]
    }

    pub fn pet_remaining_secs(&self) -> u32 {
        Self::ceil_secs(self.pet_secs)
    }

    pub fn sleep_remaining_secs(&self) -> u32 {
        Self::ceil_secs(self.sleep_secs)
    }

    pub fn brush_remaining_secs(&self) -> u32 {
        Self::ceil_secs(self.brush_secs)
    }

    pub fn bath_remaining_secs(&self) -> u32 {
        Self::ceil_secs(self.bath_secs)
    }

    fn ceil_secs(secs: f32) -> u32 {
        if secs <= 0.0 {
            0
        } else {
            secs.ceil() as u32
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SoundEvent {
    /// Warm happy purr / affectionate vocalization (petting, brushing, box, equip).
    Happy,
    /// Expressive meow / greeting vocalization (pickup, wake-up, friendly chatter).
    Vocal,
    /// Playful trill / chirrup ("mrrp!" / "prrt!") for mischief, laser, pouncing, perching.
    Chirp,
    /// Soft sleepy yawn / stretch sigh (stretching, going to sleep).
    Yawn,
    /// Ultra-gentle low sleeping purr / snooze while asleep.
    SleepPurr,
    /// Plaintive hungry / sulking meow.
    SadMeow,
    /// Quick startled squeak / "mrow!" (fast toss, hard landing, startled awake).
    Surprised,
    /// Crunchy eating sound for solid foods.
    Munch,
    /// Gentle liquid lapping sound for milk.
    Slurp,
    /// Bubbly water splash for baths.
    Splash,
    /// Soft playful bounce / thump for toys and hops.
    Bounce,
    /// Crisp cheerful coin chime for shop purchases.
    Coin,
    /// Clear two-tone Pomodoro study timer bell.
    PomodoroBell,
}

impl SoundEvent {
    pub const COUNT: usize = 13;

    pub const ALL: [Self; Self::COUNT] = [
        Self::Happy,
        Self::Vocal,
        Self::Chirp,
        Self::Yawn,
        Self::SleepPurr,
        Self::SadMeow,
        Self::Surprised,
        Self::Munch,
        Self::Slurp,
        Self::Splash,
        Self::Bounce,
        Self::Coin,
        Self::PomodoroBell,
    ];

    pub const fn index(self) -> usize {
        match self {
            Self::Happy => 0,
            Self::Vocal => 1,
            Self::Chirp => 2,
            Self::Yawn => 3,
            Self::SleepPurr => 4,
            Self::SadMeow => 5,
            Self::Surprised => 6,
            Self::Munch => 7,
            Self::Slurp => 8,
            Self::Splash => 9,
            Self::Bounce => 10,
            Self::Coin => 11,
            Self::PomodoroBell => 12,
        }
    }

    /// Returns `true` for character voice sounds (suppressed under `VoiceProfile::Silent`
    /// unless overridden by a custom character audio file).
    pub const fn is_vocal(self) -> bool {
        matches!(
            self,
            Self::Happy
                | Self::Vocal
                | Self::Chirp
                | Self::Yawn
                | Self::SleepPurr
                | Self::SadMeow
                | Self::Surprised
        )
    }

    pub fn to_sound_id(self) -> SoundId {
        SoundId::from(match self {
            Self::Happy => SoundId::HAPPY,
            Self::Vocal => SoundId::VOCAL,
            Self::Chirp => SoundId::CHIRP,
            Self::Yawn => SoundId::YAWN,
            Self::SleepPurr => SoundId::SLEEP_AMBIENT,
            Self::SadMeow => SoundId::SULKING,
            Self::Surprised => SoundId::SURPRISED,
            Self::Munch => SoundId::MUNCH,
            Self::Slurp => SoundId::SLURP,
            Self::Splash => SoundId::SPLASH,
            Self::Bounce => SoundId::BOUNCE,
            Self::Coin => SoundId::COIN,
            Self::PomodoroBell => SoundId::POMODORO_BELL,
        })
    }

    pub fn from_sound_id(id: &SoundId) -> Option<Self> {
        match id.as_str() {
            SoundId::HAPPY | "purr" => Some(Self::Happy),
            SoundId::VOCAL | "meow" => Some(Self::Vocal),
            SoundId::CHIRP => Some(Self::Chirp),
            SoundId::YAWN => Some(Self::Yawn),
            SoundId::SLEEP_AMBIENT | "sleep_purr" | "sleep" => Some(Self::SleepPurr),
            SoundId::SULKING | "sad_meow" | "sad" => Some(Self::SadMeow),
            SoundId::SURPRISED => Some(Self::Surprised),
            SoundId::MUNCH => Some(Self::Munch),
            SoundId::SLURP => Some(Self::Slurp),
            SoundId::SPLASH => Some(Self::Splash),
            SoundId::BOUNCE => Some(Self::Bounce),
            SoundId::COIN => Some(Self::Coin),
            SoundId::POMODORO_BELL | "bell" => Some(Self::PomodoroBell),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FoodKind {
    Milk,
    Fish,
    Ramen,
    Tuna,
    Treat,
}

impl FoodKind {
    pub const ALL: [Self; 5] = [
        Self::Milk,
        Self::Fish,
        Self::Ramen,
        Self::Tuna,
        Self::Treat,
    ];

    pub const fn index(self) -> usize {
        match self {
            Self::Milk => 0,
            Self::Fish => 1,
            Self::Ramen => 2,
            Self::Tuna => 3,
            Self::Treat => 4,
        }
    }

    pub fn label_key(self) -> crate::i18n::TextKey {
        use crate::i18n::TextKey;
        match self {
            Self::Milk => TextKey::FoodMilk,
            Self::Fish => TextKey::FoodFish,
            Self::Ramen => TextKey::FoodRamen,
            Self::Tuna => TextKey::FoodTuna,
            Self::Treat => TextKey::FoodTreat,
        }
    }

    /// Returns `(hunger_gain, mood_gain, energy_gain, hygiene_delta)`.
    pub fn effects(self) -> (f32, f32, f32, f32) {
        match self {
            Self::Milk => (8.0, 3.0, 2.0, -1.0),
            Self::Fish => (12.0, 6.0, 2.0, -2.0),
            Self::Ramen => (16.0, 5.0, 4.0, -2.0),
            Self::Tuna => (14.0, 7.0, 3.0, -2.0),
            Self::Treat => (4.0, 8.0, 1.0, -1.0),
        }
    }
}

/// Four core Tamagotchi care metrics, each in `0.0..=100.0`.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct CareStats {
    pub hunger: f32,
    pub energy: f32,
    pub mood: f32,
    pub hygiene: f32,
}

impl Default for CareStats {
    fn default() -> Self {
        Self {
            hunger: 82.0,
            energy: 86.0,
            mood: 84.0,
            hygiene: 90.0,
        }
    }
}

impl CareStats {
    pub fn clamp_all(&mut self) {
        self.hunger = self.hunger.clamp(0.0, 100.0);
        self.energy = self.energy.clamp(0.0, 100.0);
        self.mood = self.mood.clamp(0.0, 100.0);
        self.hygiene = self.hygiene.clamp(0.0, 100.0);
    }

    pub fn overall_score(&self) -> f32 {
        (self.hunger + self.energy + self.mood + self.hygiene) * 0.25
    }

    pub fn is_hungry(&self) -> bool {
        self.hunger < 30.0
    }

    pub fn is_sleepy(&self) -> bool {
        self.energy < 25.0
    }

    pub fn is_lonely(&self) -> bool {
        self.mood < 30.0
    }

    pub fn is_dirty(&self) -> bool {
        self.hygiene < 30.0
    }

    pub fn is_sulking(&self) -> bool {
        self.hunger < 18.0 || self.mood < 18.0
    }

    /// Advances stat decay / recovery by `dt` seconds in stress-free cozy care mode.
    pub fn tick(&mut self, dt: f32, is_sleeping: bool, is_focusing: bool) {
        let calm_scale = if is_focusing { 0.5 } else { 1.0 };

        let hunger_decay = if is_sleeping { 0.008 } else { 0.025 } * calm_scale;
        let mood_decay = if self.hunger < 25.0 || self.hygiene < 25.0 {
            0.032
        } else {
            0.015 * calm_scale
        };
        let hygiene_decay = if is_sleeping { 0.004 } else { 0.010 } * calm_scale;

        self.hunger -= hunger_decay * dt;
        self.mood -= mood_decay * dt;
        self.hygiene -= hygiene_decay * dt;

        if is_sleeping {
            self.energy += 0.75 * dt;
            self.mood += 0.06 * dt;
        } else {
            self.energy -= 0.020 * calm_scale * dt;
        }

        self.hunger = self.hunger.max(10.0);
        self.energy = self.energy.max(10.0);
        self.mood = self.mood.max(12.0);
        self.hygiene = self.hygiene.max(12.0);

        self.clamp_all();
    }

    /// Applies gentle offline decay when loading an older save file.
    pub fn apply_offline_elapsed(&mut self, elapsed_secs: u64) {
        let capped = (elapsed_secs.min(8 * 3600) as f32) * 0.25;
        self.hunger -= capped * 0.010;
        self.energy += capped * 0.003;
        self.mood -= capped * 0.006;
        self.hygiene -= capped * 0.004;

        self.hunger = self.hunger.max(15.0);
        self.energy = self.energy.max(20.0);
        self.mood = self.mood.max(18.0);
        self.hygiene = self.hygiene.max(18.0);
        self.clamp_all();
    }

    pub fn apply_food(&mut self, food: FoodKind) {
        let (h, m, e, hyg) = food.effects();
        self.hunger += h;
        self.mood += m;
        self.energy += e;
        self.hygiene += hyg;
        self.clamp_all();
    }

    pub fn apply_petting(&mut self, amount: f32) {
        self.mood += amount;
        self.clamp_all();
    }

    pub fn apply_play(&mut self, mood_gain: f32, energy_cost: f32) {
        self.mood += mood_gain;
        self.energy -= energy_cost;
        self.clamp_all();
    }

    pub fn apply_groom(&mut self, bath: bool) {
        if bath {
            self.hygiene += 18.0;
            self.mood -= 3.0;
        } else {
            self.hygiene += 9.0;
            self.mood += 3.0;
        }
        self.clamp_all();
    }
}

/// Dynamic per-character declarative need state (`0.0..=100.0` per need ID).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct CharacterNeedState {
    pub values: BTreeMap<String, f32>,
    pub last_active_unix: u64,
}

impl CharacterNeedState {
    pub fn from_schema(schema: &CareSchema, now_unix: u64) -> Self {
        let mut values = BTreeMap::new();
        for need in &schema.needs {
            values.insert(need.id.clone(), need.initial.clamp(0.0, 100.0));
        }
        Self {
            values,
            last_active_unix: now_unix,
        }
    }

    pub fn from_legacy_stats(stats: CareStats, now_unix: u64) -> Self {
        let mut values = BTreeMap::new();
        values.insert("hunger".to_string(), stats.hunger.clamp(0.0, 100.0));
        values.insert("energy".to_string(), stats.energy.clamp(0.0, 100.0));
        values.insert("mood".to_string(), stats.mood.clamp(0.0, 100.0));
        values.insert("hygiene".to_string(), stats.hygiene.clamp(0.0, 100.0));
        Self {
            values,
            last_active_unix: now_unix,
        }
    }

    /// Ensures every need defined in `schema` has an entry (preserving any already saved values).
    pub fn ensure_schema_defaults(&mut self, schema: &CareSchema) {
        for need in &schema.needs {
            self.values
                .entry(need.id.clone())
                .or_insert_with(|| need.initial.clamp(0.0, 100.0));
        }
        self.clamp_all();
    }

    pub fn clamp_all(&mut self) {
        for val in self.values.values_mut() {
            *val = val.clamp(0.0, 100.0);
        }
    }

    pub fn get(&self, id: &str) -> f32 {
        self.values.get(id).copied().unwrap_or(0.0)
    }

    pub fn set(&mut self, id: &str, value: f32) {
        self.values.insert(id.to_string(), value.clamp(0.0, 100.0));
    }

    pub fn add(&mut self, id: &str, delta: f32) {
        let next = (self.get(id) + delta).clamp(0.0, 100.0);
        self.values.insert(id.to_string(), next);
    }

    pub fn apply_effects(&mut self, effects: &BTreeMap<String, f32>) {
        for (need_id, &delta) in effects {
            if let Some(slot) = self.values.get_mut(need_id) {
                *slot = (*slot + delta).clamp(0.0, 100.0);
            }
        }
    }

    pub fn overall_score(&self, schema: &CareSchema) -> f32 {
        if schema.needs.is_empty() {
            return 100.0;
        }
        let sum: f32 = schema
            .needs
            .iter()
            .map(|n| self.values.get(&n.id).copied().unwrap_or(n.initial))
            .sum();
        (sum / schema.needs.len() as f32).clamp(0.0, 100.0)
    }

    pub fn is_sulking(&self, schema: &CareSchema) -> bool {
        schema.needs.iter().any(|n| {
            n.sulk_below
                .map(|threshold| self.get(&n.id) < threshold)
                .unwrap_or(false)
        })
    }

    /// Advances all needs declared in `schema` by `dt` seconds in stress-free cozy mode.
    pub fn tick(
        &mut self,
        dt: f32,
        schema: &CareSchema,
        active_sustained: Option<&ActionSpec>,
        in_box: bool,
        is_focusing: bool,
    ) {
        let sust_decay_mult = active_sustained
            .map(|a| a.decay_multiplier.clamp(0.0, 2.0))
            .unwrap_or(1.0);

        for need in &schema.needs {
            let cur = self
                .values
                .get(&need.id)
                .copied()
                .unwrap_or(need.initial);
            let sustained_delta = active_sustained
                .and_then(|a| a.per_sec_effects.get(&need.id).copied())
                .unwrap_or(0.0);
            let box_delta = if in_box {
                schema
                    .hooks
                    .in_box
                    .as_ref()
                    .and_then(|h| h.per_sec_effects.get(&need.id).copied())
                    .unwrap_or(0.0)
            } else {
                0.0
            };

            let mut next = cur;
            // When a sustained action actively recovers a need (positive per_sec_effects),
            // pause its passive decay so recovery matches expected rates.
            if sustained_delta > 0.0 {
                next += sustained_delta * dt;
            } else {
                let focus_scale = if is_focusing {
                    need.focus_decay_scale.clamp(0.0, 2.0)
                } else {
                    1.0
                };
                next -= need.decay_per_sec * focus_scale * sust_decay_mult * dt;
                if sustained_delta < 0.0 {
                    next += sustained_delta * dt;
                }
            }

            if box_delta != 0.0 {
                next += box_delta * dt;
            }

            let floor = need.min_floor.clamp(0.0, 100.0);
            // Cozy floor: never decay below `min_floor` (while still allowing explicit negative
            // initial/manual values below floor to recover upward).
            if cur >= floor {
                next = next.max(floor);
            }
            self.values.insert(need.id.clone(), next.clamp(0.0, 100.0));
        }
    }

    /// Applies gentle offline elapsed decay (capped to 8h × 0.25) for the active character.
    pub fn apply_offline_elapsed(&mut self, elapsed_secs: u64, schema: &CareSchema) {
        let capped = (elapsed_secs.min(8 * 3600) as f32) * 0.25;
        if capped <= 0.0 {
            return;
        }
        for need in &schema.needs {
            let cur = self
                .values
                .get(&need.id)
                .copied()
                .unwrap_or(need.initial);
            let mut next = cur - capped * need.offline_decay_per_sec;
            let floor = need.offline_min_floor.clamp(0.0, 100.0);
            if cur >= floor {
                next = next.max(floor);
            }
            self.values.insert(need.id.clone(), next.clamp(0.0, 100.0));
        }
    }

    /// Projects classic pet need IDs (`hunger`, `energy`, `mood`, `hygiene`) into `CareStats`.
    pub fn to_legacy_stats(&self) -> CareStats {
        let defaults = CareStats::default();
        let mut s = CareStats {
            hunger: self.values.get("hunger").copied().unwrap_or(defaults.hunger),
            energy: self.values.get("energy").copied().unwrap_or(defaults.energy),
            mood: self.values.get("mood").copied().unwrap_or(defaults.mood),
            hygiene: self
                .values
                .get("hygiene")
                .copied()
                .unwrap_or(defaults.hygiene),
        };
        s.clamp_all();
        s
    }
}

/// Dynamic per-action and per-reward cooldown tracker keyed by action/group ID.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ActionCooldowns {
    pub action_secs: BTreeMap<String, f32>,
    pub reward_secs: BTreeMap<String, f32>,
}

impl ActionCooldowns {
    pub fn tick(&mut self, dt: f32) {
        self.action_secs.retain(|_, secs| {
            *secs = (*secs - dt).max(0.0);
            *secs > 0.0
        });
        self.reward_secs.retain(|_, secs| {
            *secs = (*secs - dt).max(0.0);
            *secs > 0.0
        });
    }

    pub fn action_secs(&self, action_id: &str) -> f32 {
        self.action_secs.get(action_id).copied().unwrap_or(0.0)
    }

    pub fn set_action_secs(&mut self, action_id: &str, secs: f32) {
        if secs > 0.0 {
            self.action_secs.insert(action_id.to_string(), secs);
        } else {
            self.action_secs.remove(action_id);
        }
    }

    pub fn remaining_secs(&self, action_id: &str) -> u32 {
        let secs = self.action_secs(action_id);
        if secs <= 0.0 { 0 } else { secs.ceil() as u32 }
    }

    pub fn remaining_map(&self) -> BTreeMap<String, u32> {
        self.action_secs
            .iter()
            .filter_map(|(k, &v)| {
                if v > 0.0 {
                    Some((k.clone(), v.ceil() as u32))
                } else {
                    None
                }
            })
            .collect()
    }

    pub fn reward_secs(&self, key: &str) -> f32 {
        self.reward_secs.get(key).copied().unwrap_or(0.0)
    }

    pub fn set_reward_secs(&mut self, key: &str, secs: f32) {
        if secs > 0.0 {
            self.reward_secs.insert(key.to_string(), secs);
        } else {
            self.reward_secs.remove(key);
        }
    }

    pub fn clear(&mut self) {
        self.action_secs.clear();
        self.reward_secs.clear();
    }

    pub fn to_legacy_cooldowns(&self) -> CareCooldowns {
        CareCooldowns {
            food_secs: [
                self.action_secs("milk"),
                self.action_secs("fish"),
                self.action_secs("ramen"),
                self.action_secs("tuna"),
                self.action_secs("treat"),
            ],
            pet_secs: self.action_secs("pet"),
            sleep_secs: self.action_secs("sleep"),
            brush_secs: self.action_secs("brush"),
            bath_secs: self.action_secs("bath"),
        }
    }
}

fn default_character_id() -> String {
    DEFAULT_CHARACTER_ID.to_string()
}

fn default_skin_id() -> String {
    DEFAULT_SKIN_ID.to_string()
}

fn default_true() -> bool {
    true
}

/// Sanitizes a user-provided custom character name by stripping control
/// characters, trimming outer whitespace, and clamping to [`MAX_CHARACTER_NAME_LEN`]
/// Unicode scalar values. Returns `None` if the resulting name is empty.
pub fn sanitize_character_name(raw: &str) -> Option<String> {
    let filtered: String = raw.chars().filter(|c| !c.is_control()).collect();
    let trimmed = filtered.trim();
    if trimmed.is_empty() {
        return None;
    }
    let truncated: String = trimmed.chars().take(MAX_CHARACTER_NAME_LEN).collect();
    let final_trimmed = truncated.trim();
    if final_trimmed.is_empty() {
        None
    } else {
        Some(final_trimmed.to_string())
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct PetSettings {
    pub language: Language,
    pub scale: f32,
    pub move_speed: f32,
    pub opacity: f32,
    pub volume: f32,
    pub muted: bool,
    #[serde(default = "default_true")]
    pub auto_hide_fullscreen: bool,
    #[serde(default = "default_true")]
    pub sit_on_windows: bool,
    #[serde(default = "default_character_id")]
    pub character_id: String,
    #[serde(default = "default_skin_id")]
    pub skin_id: String,
    /// Last selected skin ID remembered per character ID.
    #[serde(default)]
    pub character_skins: HashMap<String, String>,
    /// Custom display name remembered per character ID.
    #[serde(default)]
    pub character_names: HashMap<String, String>,
    /// Selected monitor ID/connector, or `None` to automatically use the primary monitor.
    #[serde(default)]
    pub monitor: Option<String>,
}

impl Default for PetSettings {
    fn default() -> Self {
        Self {
            language: Language::default(),
            scale: DEFAULT_PET_SCALE,
            move_speed: 1.0,
            opacity: 1.0,
            volume: 0.7,
            muted: false,
            auto_hide_fullscreen: true,
            sit_on_windows: true,
            character_id: default_character_id(),
            skin_id: default_skin_id(),
            character_skins: HashMap::new(),
            character_names: HashMap::new(),
            monitor: None,
        }
    }
}

impl PetSettings {
    /// Returns the effective scale factor applied to a character's `base_size`
    /// when sizing the window and renderer pixmap.
    pub fn effective_render_scale(&self) -> f32 {
        self.scale.clamp(MIN_PET_SCALE, MAX_PET_SCALE) * BASE_RENDER_SCALE
    }

    /// Remembers `skin_id` as the preferred skin for `character_id`.
    pub fn remember_skin(&mut self, character_id: &str, skin_id: &str) {
        let ch = character_id.trim();
        let sk = skin_id.trim();
        if !ch.is_empty() && !sk.is_empty() {
            self.character_skins.insert(ch.to_string(), sk.to_string());
        }
    }

    /// Returns the last remembered skin ID for `character_id`, if any.
    pub fn remembered_skin(&self, character_id: &str) -> Option<&str> {
        self.character_skins
            .get(character_id)
            .map(String::as_str)
            .filter(|s| !s.trim().is_empty())
    }

    /// Sets the active character + skin and records the skin in `character_skins`.
    pub fn set_active_character_skin(
        &mut self,
        character_id: impl Into<String>,
        skin_id: impl Into<String>,
    ) {
        let character_id = character_id.into();
        let skin_id = skin_id.into();
        self.remember_skin(&character_id, &skin_id);
        self.character_id = character_id;
        self.skin_id = skin_id;
    }

    /// Returns the custom name set for `character_id`, if any.
    pub fn custom_name(&self, character_id: &str) -> Option<&str> {
        self.character_names
            .get(character_id)
            .map(String::as_str)
            .filter(|s| !s.trim().is_empty())
    }

    /// Sets or clears (when `None` or blank) the custom name for `character_id`.
    pub fn set_custom_name(&mut self, character_id: &str, name: Option<&str>) {
        let ch = character_id.trim();
        if ch.is_empty() {
            return;
        }
        match name.and_then(sanitize_character_name) {
            Some(clean) => {
                self.character_names.insert(ch.to_string(), clean);
            }
            None => {
                self.character_names.remove(ch);
            }
        }
    }

    /// Returns the custom name for `character_id` when set, otherwise `default_name`.
    pub fn resolved_character_name<'a>(
        &'a self,
        character_id: &str,
        default_name: &'a str,
    ) -> &'a str {
        self.custom_name(character_id).unwrap_or(default_name)
    }

    pub fn sanitized(mut self) -> Self {
        self.scale = self.scale.clamp(MIN_PET_SCALE, MAX_PET_SCALE);
        self.move_speed = self.move_speed.clamp(0.3, 2.5);
        self.opacity = self.opacity.clamp(0.3, 1.0);
        self.volume = self.volume.clamp(0.0, 1.0);
        if self.character_id.trim().is_empty() {
            self.character_id = default_character_id();
        }
        if self.skin_id.trim().is_empty() {
            self.skin_id = default_skin_id();
        }
        self.character_skins
            .retain(|k, v| !k.trim().is_empty() && !v.trim().is_empty());
        let mut clean_names = HashMap::with_capacity(self.character_names.len());
        for (k, v) in std::mem::take(&mut self.character_names) {
            let key = k.trim();
            if !key.is_empty()
                && let Some(clean_val) = sanitize_character_name(&v)
            {
                clean_names.insert(key.to_string(), clean_val);
            }
        }
        self.character_names = clean_names;
        let active_char = self.character_id.clone();
        let active_skin = self.skin_id.clone();
        self.remember_skin(&active_char, &active_skin);
        self.monitor = self.monitor.and_then(|m| {
            let trimmed = m.trim();
            if trimmed.is_empty()
                || trimmed.eq_ignore_ascii_case("primary")
                || trimmed.eq_ignore_ascii_case("auto")
            {
                None
            } else {
                Some(trimmed.to_string())
            }
        });
        self
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SaveData {
    pub version: u32,
    #[serde(default)]
    pub stats: CareStats,
    /// Per-character declarative need states (SAVE_VERSION >= 6).
    /// Inactive characters remain frozen at their saved values.
    #[serde(default)]
    pub character_needs: HashMap<String, CharacterNeedState>,
    pub settings: PetSettings,
    pub last_saved_unix: u64,
    #[serde(default)]
    pub pomodoro_completed: u32,
    #[serde(default)]
    pub economy: EconomyState,
}

impl Default for SaveData {
    fn default() -> Self {
        Self {
            version: SAVE_VERSION,
            stats: CareStats::default(),
            character_needs: HashMap::new(),
            settings: PetSettings::default(),
            last_saved_unix: unix_now(),
            pomodoro_completed: 0,
            economy: EconomyState::default(),
        }
    }
}

impl SaveData {
    /// Migrates legacy v5 (or earlier) saves into v6 per-character `character_needs`
    /// and clamps all need values cleanly.
    pub fn migrate_if_needed(&mut self) {
        self.stats.clamp_all();
        self.settings = self.settings.clone().sanitized();
        if self.version < SAVE_VERSION && self.character_needs.is_empty() {
            self.character_needs.insert(
                self.settings.character_id.clone(),
                CharacterNeedState::from_legacy_stats(self.stats, self.last_saved_unix),
            );
        }
        for state in self.character_needs.values_mut() {
            state.clamp_all();
        }
        self.version = SAVE_VERSION;
    }
}

pub fn unix_now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

#[cfg(test)]
mod tests;
