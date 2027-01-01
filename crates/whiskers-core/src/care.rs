use std::collections::{BTreeMap, HashMap};
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

use crate::care_schema::{ActionSpec, CareSchema};
use crate::economy::EconomyState;
use crate::i18n::{Language, LanguagePreference};

pub const SAVE_VERSION: u32 = 1;
pub const DEFAULT_CHARACTER_ID: &str = "catboy";
pub const DEFAULT_SKIN_ID: &str = "default";
pub const MAX_CHARACTER_NAME_LEN: usize = 32;
pub const MIN_PET_SCALE: f32 = 0.5;
pub const MAX_PET_SCALE: f32 = 4.0;
pub const DEFAULT_PET_SCALE: f32 = 1.0;
/// Base render multiplier applied to character `base_size` (typically 160×160),
/// so default `1.0x` renders at 80×80 logical px (1:1 native sprites).
pub const BASE_RENDER_SCALE: f32 = 0.5;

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
    pub language: LanguagePreference,
    pub scale: f32,
    pub move_speed: f32,
    pub opacity: f32,
    pub volume: f32,
    pub muted: bool,
    #[serde(default = "default_true")]
    pub auto_hide_fullscreen: bool,
    #[serde(default = "default_true")]
    pub sit_on_windows: bool,
    #[serde(default = "default_true")]
    pub react_to_music: bool,
    #[serde(default = "default_true")]
    pub music_detect_players: bool,
    #[serde(default = "default_true")]
    pub music_detect_browsers: bool,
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
            language: LanguagePreference::default(),
            scale: DEFAULT_PET_SCALE,
            move_speed: 1.0,
            opacity: 1.0,
            volume: 0.7,
            muted: false,
            auto_hide_fullscreen: true,
            sit_on_windows: true,
            react_to_music: true,
            music_detect_players: true,
            music_detect_browsers: true,
            character_id: default_character_id(),
            skin_id: default_skin_id(),
            character_skins: HashMap::new(),
            character_names: HashMap::new(),
            monitor: None,
        }
    }
}

impl PetSettings {
    /// Returns the effective UI/notification language, resolving
    /// [`LanguagePreference::Auto`] against the detected system language.
    pub fn resolved_language(&self) -> Language {
        self.language.resolve()
    }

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
        self.monitor = self.monitor.and_then(|m| {
            let trimmed = m.trim();
            if trimmed.is_empty() {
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
    /// Per-character declarative need states.
    /// Inactive characters remain frozen at their saved values.
    #[serde(default)]
    pub character_needs: HashMap<String, CharacterNeedState>,
    #[serde(default)]
    pub settings: PetSettings,
    #[serde(default)]
    pub last_saved_unix: u64,
    #[serde(default)]
    pub pomodoro_completed: u32,
    #[serde(default)]
    pub economy: EconomyState,
    /// Cumulative active time spent running Whiskers across sessions (in whole seconds).
    #[serde(default)]
    pub total_time_spent_secs: u64,
}

impl Default for SaveData {
    fn default() -> Self {
        Self {
            version: SAVE_VERSION,
            character_needs: HashMap::new(),
            settings: PetSettings::default(),
            last_saved_unix: unix_now(),
            pomodoro_completed: 0,
            economy: EconomyState::default(),
            total_time_spent_secs: 0,
        }
    }
}

impl SaveData {
    /// Clamps need values and sanitizes loaded settings.
    pub fn sanitize(&mut self) {
        self.settings = self.settings.clone().sanitized();
        for state in self.character_needs.values_mut() {
            state.clamp_all();
        }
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
