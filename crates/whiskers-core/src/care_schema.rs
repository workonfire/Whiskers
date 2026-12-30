mod localized;
mod minigame;
mod validation;

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::i18n::Language;

pub use localized::{LocalizedText, SoundId, is_need_full, parse_hex_color_rgb};
pub use minigame::{
    CatchDropParams, CommandInputMode, CommandPromptSpec, CommandTypeParams, CupShuffleParams,
    MemoryMatchParams, MinigameConfig, MinigameItemSpec, MinigameSpec, PetZoneParams,
    SequencePadSpec, SequenceRepeatParams, TimingBarParams, WhackTargetsParams,
};

/// Current `character.toml` manifest schema version supporting declarative needs,
/// named action groups, hooks, sounds, and mini-games.
pub const CURRENT_CHARACTER_SCHEMA_VERSION: u32 = 1;

fn default_need_color() -> String {
    "#3584E4".to_string()
}

fn default_initial_value() -> f32 {
    85.0
}

fn default_min_floor() -> f32 {
    10.0
}

fn default_decay_per_sec() -> f32 {
    0.015
}

fn default_focus_decay_scale() -> f32 {
    0.5
}

fn default_offline_decay_per_sec() -> f32 {
    0.006
}

fn default_offline_min_floor() -> f32 {
    15.0
}

fn default_warn_below() -> f32 {
    30.0
}

fn default_true() -> bool {
    true
}

fn default_action_cooldown() -> f32 {
    30.0
}

fn default_action_duration() -> f32 {
    2.0
}

fn default_exit_duration() -> f32 {
    1.6
}

fn default_decay_multiplier() -> f32 {
    0.4
}

fn default_ambient_interval() -> [f32; 2] {
    [24.0, 42.0]
}

/// Declarative definition of a single character care need (`0.0..=100.0`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct NeedSpec {
    pub id: String,
    pub name: LocalizedText,
    #[serde(default)]
    pub short_name: Option<LocalizedText>,
    /// Either a built-in vector icon name (e.g. `"hunger"`, `"update"`) or a relative
    /// path to an SVG/PNG icon inside the character pack (e.g. `"icons/pacman.svg"`).
    #[serde(default)]
    pub icon: Option<String>,
    /// Optional GTK4 symbolic icon name override for `whiskers-ui`.
    #[serde(default)]
    pub gtk_icon: Option<String>,
    /// Optional emoji fallback for compact labels/tooltips.
    #[serde(default)]
    pub emoji: Option<String>,
    #[serde(default = "default_need_color")]
    pub color: String,
    #[serde(default = "default_initial_value")]
    pub initial: f32,
    #[serde(default = "default_min_floor")]
    pub min_floor: f32,
    #[serde(default = "default_decay_per_sec")]
    pub decay_per_sec: f32,
    #[serde(default = "default_focus_decay_scale")]
    pub focus_decay_scale: f32,
    #[serde(default = "default_offline_decay_per_sec")]
    pub offline_decay_per_sec: f32,
    #[serde(default = "default_offline_min_floor")]
    pub offline_min_floor: f32,
    #[serde(default = "default_warn_below")]
    pub warn_below: f32,
    #[serde(default)]
    pub sulk_below: Option<f32>,
    #[serde(default)]
    pub bubble: Option<LocalizedText>,
    #[serde(default)]
    pub status_high: Option<LocalizedText>,
    #[serde(default)]
    pub status_mid: Option<LocalizedText>,
    #[serde(default)]
    pub status_low: Option<LocalizedText>,
}

impl NeedSpec {
    pub fn display_short_name(&self, lang: Language) -> &str {
        self.short_name
            .as_ref()
            .filter(|t| !t.is_empty())
            .unwrap_or(&self.name)
            .resolve(lang)
    }

    pub fn color_rgb(&self) -> [u8; 3] {
        parse_hex_color_rgb(&self.color).unwrap_or([53, 132, 228])
    }
}

/// Visual layout style of a named action group in `QuickMenuBubble` and `CareTab`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ActionGroupStyle {
    /// Compact 1-click icon strip (like classic food items).
    Strip,
    /// Full action tiles with icon, title, and subtitle/cooldown.
    #[default]
    Tiles,
}

/// Named action group declared via `[[action_groups]]`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ActionGroupSpec {
    pub id: String,
    pub title: LocalizedText,
    #[serde(default)]
    pub style: ActionGroupStyle,
    #[serde(default = "default_true")]
    pub show_in_quick_menu: bool,
    #[serde(default)]
    pub quick_menu_max_items: Option<usize>,
}

/// Execution mode of a declarative character action.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ActionMode {
    /// One-shot timed animation + immediate need deltas.
    #[default]
    Instant,
    /// Sustained toggleable state (e.g. sleeping, reading wiki, compiling).
    ToggleState,
    /// Launches a parameterized mini-game in `whiskers-ui` (cooldown starts immediately).
    Minigame,
}

/// Visual particle/effect cue rendered above the pet while an action or state is active.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ParticleKind {
    #[default]
    None,
    Hearts,
    Zzz,
    Sparkle,
    Splash,
    Code,
    Badge,
}

/// Coin reward configuration for an action.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ActionRewardSpec {
    pub coins: u32,
    #[serde(default)]
    pub cooldown_secs: f32,
    /// Optional shared reward cooldown group key (e.g. `"feeding"` or `"groom"`).
    /// When omitted, the reward cooldown is tracked per action ID.
    #[serde(default)]
    pub cooldown_group: Option<String>,
    /// Optional need thresholds: reward is granted only if at least one listed need is strictly below its threshold.
    #[serde(default)]
    pub if_any_below: BTreeMap<String, f32>,
}

/// Threshold condition used for `auto_exit_when` and `auto_enter_when` on sustained actions.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct NeedThresholdSpec {
    pub need: String,
    #[serde(default)]
    pub gte: Option<f32>,
    #[serde(default)]
    pub lt: Option<f32>,
}

impl NeedThresholdSpec {
    pub fn matches(&self, value: f32) -> bool {
        let gte_ok = self.gte.map(|t| value >= t).unwrap_or(true);
        let lt_ok = self.lt.map(|t| value < t).unwrap_or(true);
        (self.gte.is_some() || self.lt.is_some()) && gte_ok && lt_ok
    }
}

/// Declarative character care action (`[[actions]]`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ActionSpec {
    pub id: String,
    pub group: String,
    #[serde(default)]
    pub mode: ActionMode,
    pub name: LocalizedText,
    /// Optional shorter label for compact tiles (e.g. `QuickMenuBubble`).
    #[serde(default)]
    pub short_name: Option<LocalizedText>,
    /// Label used when a `ToggleState` action is currently active (e.g. "Wake up").
    #[serde(default)]
    pub active_name: Option<LocalizedText>,
    #[serde(default)]
    pub active_short_name: Option<LocalizedText>,
    #[serde(default)]
    pub subtitle: Option<LocalizedText>,
    #[serde(default)]
    pub active_subtitle: Option<LocalizedText>,
    #[serde(default)]
    pub tooltip: Option<LocalizedText>,
    /// Built-in vector icon name or relative SVG/PNG path inside the character pack.
    #[serde(default)]
    pub icon: Option<String>,
    #[serde(default)]
    pub active_icon: Option<String>,
    #[serde(default)]
    pub gtk_icon: Option<String>,
    #[serde(default)]
    pub active_gtk_icon: Option<String>,
    #[serde(default)]
    pub emoji: Option<String>,
    #[serde(default = "default_action_cooldown")]
    pub cooldown_secs: f32,
    #[serde(default = "default_action_duration")]
    pub duration_secs: f32,
    #[serde(default)]
    pub squash_y: Option<f32>,
    /// Primary animation sheet name played during this action.
    #[serde(default)]
    pub animation: Option<String>,
    /// Ordered animation fallback chain before falling back to `"idle"`.
    #[serde(default)]
    pub fallback_animations: Vec<String>,
    /// Optional animation played when exiting a `ToggleState` action.
    #[serde(default)]
    pub exit_animation: Option<String>,
    #[serde(default = "default_exit_duration")]
    pub exit_duration_secs: f32,
    /// Optional state label shown in hero status pill while active.
    #[serde(default)]
    pub state_label: Option<LocalizedText>,
    #[serde(default)]
    pub sound: Option<SoundId>,
    #[serde(default)]
    pub exit_sound: Option<SoundId>,
    #[serde(default)]
    pub ambient_sound: Option<SoundId>,
    #[serde(default = "default_ambient_interval")]
    pub ambient_interval_secs: [f32; 2],
    #[serde(default)]
    pub particle: ParticleKind,
    #[serde(default)]
    pub particle_color: Option<String>,
    /// Immediate need deltas applied when triggered (`Instant` mode).
    #[serde(default)]
    pub effects: BTreeMap<String, f32>,
    /// Continuous per-second need deltas applied while a `ToggleState` is active.
    #[serde(default)]
    pub per_sec_effects: BTreeMap<String, f32>,
    /// Multiplier applied to decay of unaffected needs during a `ToggleState`.
    #[serde(default = "default_decay_multiplier")]
    pub decay_multiplier: f32,
    #[serde(default)]
    pub auto_exit_when: Option<NeedThresholdSpec>,
    #[serde(default)]
    pub auto_enter_when: Option<NeedThresholdSpec>,
    /// Referenced mini-game ID when `mode = "minigame"`.
    #[serde(default)]
    pub minigame: Option<String>,
    #[serde(default)]
    pub reward: Option<ActionRewardSpec>,
}

impl ActionSpec {
    pub fn display_short_name(&self, lang: Language) -> &str {
        self.short_name
            .as_ref()
            .filter(|t| !t.is_empty())
            .unwrap_or(&self.name)
            .resolve(lang)
    }

    pub fn display_active_name(&self, lang: Language) -> &str {
        self.active_name
            .as_ref()
            .filter(|t| !t.is_empty())
            .unwrap_or(&self.name)
            .resolve(lang)
    }

    pub fn display_active_short_name(&self, lang: Language) -> &str {
        self.active_short_name
            .as_ref()
            .filter(|t| !t.is_empty())
            .or_else(|| self.active_name.as_ref().filter(|t| !t.is_empty()))
            .unwrap_or(&self.name)
            .resolve(lang)
    }

    pub fn particle_color_rgb(&self) -> Option<[u8; 3]> {
        self.particle_color.as_deref().and_then(parse_hex_color_rgb)
    }
}

fn default_head_rub_duration() -> f32 {
    1.3
}

fn default_head_rub_reward_cooldown() -> f32 {
    20.0
}

/// Declarative reaction to rubbing the pet's head hitbox with the cursor.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct HeadRubHook {
    #[serde(default)]
    pub effects: BTreeMap<String, f32>,
    #[serde(default)]
    pub animation: Option<String>,
    #[serde(default)]
    pub fallback_animations: Vec<String>,
    #[serde(default = "default_head_rub_duration")]
    pub duration_secs: f32,
    #[serde(default)]
    pub sound: Option<SoundId>,
    #[serde(default)]
    pub particle: ParticleKind,
    #[serde(default)]
    pub reward_coins: u32,
    #[serde(default = "default_head_rub_reward_cooldown")]
    pub reward_cooldown_secs: f32,
}

/// Declarative need deltas applied on discrete engine gameplay events (toys, Pomodoro).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct EffectHook {
    #[serde(default)]
    pub effects: BTreeMap<String, f32>,
}

/// Declarative per-second need deltas applied while sitting in the cardboard box.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct SustainedHook {
    #[serde(default)]
    pub per_sec_effects: BTreeMap<String, f32>,
}

/// Declarative gameplay hooks linking fixed engine systems (toys, Pomodoro, head-rub gesture)
/// to this character's custom needs.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct CharacterHooks {
    #[serde(default)]
    pub head_rub: Option<HeadRubHook>,
    #[serde(default)]
    pub laser_pounce: Option<EffectHook>,
    #[serde(default)]
    pub ball_bat: Option<EffectHook>,
    #[serde(default)]
    pub in_box: Option<SustainedHook>,
    #[serde(default)]
    pub pomodoro_work_complete: Option<EffectHook>,
}

/// Complete declarative care schema for a character, shared across core simulation,
/// IPC snapshots, `whiskers-pet`, and `whiskers-ui`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct CareSchema {
    #[serde(default)]
    pub needs: Vec<NeedSpec>,
    #[serde(default)]
    pub action_groups: Vec<ActionGroupSpec>,
    #[serde(default)]
    pub actions: Vec<ActionSpec>,
    #[serde(default)]
    pub hooks: CharacterHooks,
    #[serde(default)]
    pub minigames: Vec<MinigameSpec>,
}

impl CareSchema {
    pub fn is_empty(&self) -> bool {
        self.needs.is_empty() && self.actions.is_empty()
    }

    pub fn find_need(&self, id: &str) -> Option<&NeedSpec> {
        self.needs.iter().find(|n| n.id == id)
    }

    pub fn find_group(&self, id: &str) -> Option<&ActionGroupSpec> {
        self.action_groups.iter().find(|g| g.id == id)
    }

    pub fn find_action(&self, id: &str) -> Option<&ActionSpec> {
        self.actions.iter().find(|a| a.id == id)
    }

    pub fn find_minigame(&self, id: &str) -> Option<&MinigameSpec> {
        self.minigames.iter().find(|m| m.id == id)
    }

    pub fn actions_in_group<'a>(&'a self, group_id: &'a str) -> impl Iterator<Item = &'a ActionSpec> {
        self.actions.iter().filter(move |a| a.group == group_id)
    }
}

#[cfg(test)]
mod tests;
