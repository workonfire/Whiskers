use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::i18n::Language;

/// Current `character.toml` manifest schema version supporting declarative needs,
/// named action groups, hooks, sounds, and mini-games.
pub const CURRENT_CHARACTER_SCHEMA_VERSION: u32 = 2;

/// Localized text field accepting either a plain string or a language-code map
/// (e.g. `name = "pacman -Syu"` or `name = { pl = "Aktualność", en = "Freshness" }`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum LocalizedText {
    Plain(String),
    Map(BTreeMap<String, String>),
}

impl Default for LocalizedText {
    fn default() -> Self {
        Self::Plain(String::new())
    }
}

impl LocalizedText {
    pub fn plain(text: impl Into<String>) -> Self {
        Self::Plain(text.into())
    }

    pub fn en_pl(en: impl Into<String>, pl: impl Into<String>) -> Self {
        let mut map = BTreeMap::new();
        map.insert("en".to_string(), en.into());
        map.insert("pl".to_string(), pl.into());
        Self::Map(map)
    }

    pub fn resolve(&self, lang: Language) -> &str {
        self.resolve_code(lang.code())
    }

    pub fn resolve_code(&self, lang_code: &str) -> &str {
        match self {
            Self::Plain(s) => s.as_str(),
            Self::Map(map) => map
                .get(lang_code)
                .or_else(|| map.get("en"))
                .or_else(|| map.values().next())
                .map(String::as_str)
                .unwrap_or(""),
        }
    }

    pub fn is_empty(&self) -> bool {
        match self {
            Self::Plain(s) => s.trim().is_empty(),
            Self::Map(map) => map.values().all(|v| v.trim().is_empty()),
        }
    }
}

/// Lightweight sound identifier covering both built-in lifecycle/system sounds
/// and arbitrary custom character action/mini-game sounds.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(transparent)]
pub struct SoundId(pub String);

impl SoundId {
    pub const HAPPY: &'static str = "happy";
    pub const VOCAL: &'static str = "vocal";
    pub const CHIRP: &'static str = "chirp";
    pub const YAWN: &'static str = "yawn";
    pub const SLEEP_AMBIENT: &'static str = "sleep_ambient";
    pub const SULKING: &'static str = "sulking";
    pub const SURPRISED: &'static str = "surprised";
    pub const MUNCH: &'static str = "munch";
    pub const SLURP: &'static str = "slurp";
    pub const SPLASH: &'static str = "splash";
    pub const BOUNCE: &'static str = "bounce";
    pub const COIN: &'static str = "coin";
    pub const POMODORO_BELL: &'static str = "pomodoro_bell";

    pub fn new(id: impl Into<String>) -> Self {
        Self(id.into())
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// Returns `true` for character voice sounds suppressed under `VoiceProfile::Silent`
    /// unless explicitly provided by the character pack.
    pub fn is_vocal(&self) -> bool {
        matches!(
            self.0.as_str(),
            Self::HAPPY
                | Self::VOCAL
                | Self::CHIRP
                | Self::YAWN
                | Self::SLEEP_AMBIENT
                | Self::SULKING
                | Self::SURPRISED
        )
    }
}

impl From<&str> for SoundId {
    fn from(value: &str) -> Self {
        Self(value.to_string())
    }
}

impl From<String> for SoundId {
    fn from(value: String) -> Self {
        Self(value)
    }
}

/// Parses `"#RRGGBB"` into `[r, g, b]`.
pub fn parse_hex_color_rgb(hex: &str) -> Option<[u8; 3]> {
    let s = hex.trim().strip_prefix('#').unwrap_or(hex.trim());
    if s.len() != 6 {
        return None;
    }
    let r = u8::from_str_radix(&s[0..2], 16).ok()?;
    let g = u8::from_str_radix(&s[2..4], 16).ok()?;
    let b = u8::from_str_radix(&s[4..6], 16).ok()?;
    Some([r, g, b])
}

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

// --- Declarative Mini-Games ---

fn default_minigame_accent() -> String {
    "#3584E4".to_string()
}

fn default_timing_rounds() -> u32 {
    3
}

fn default_timing_speed() -> f32 {
    1.15
}

fn default_timing_target_width() -> f32 {
    0.22
}

fn default_timing_shrink() -> f32 {
    0.03
}

fn default_whack_duration() -> f32 {
    15.0
}

fn default_whack_grid() -> u32 {
    3
}

fn default_whack_spawn_ms() -> u32 {
    750
}

fn default_whack_ttl_ms() -> u32 {
    1350
}

fn default_target_score() -> u32 {
    10
}

fn default_catch_duration() -> f32 {
    18.0
}

fn default_catch_fall_speed() -> f32 {
    190.0
}

fn default_catch_spawn_ms() -> u32 {
    650
}

fn default_command_rounds() -> u32 {
    4
}

fn default_command_time_secs() -> f32 {
    10.0
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TimingBarParams {
    #[serde(default = "default_timing_rounds")]
    pub rounds: u32,
    #[serde(default = "default_timing_speed")]
    pub speed: f32,
    #[serde(default = "default_timing_target_width")]
    pub target_width: f32,
    #[serde(default = "default_timing_shrink")]
    pub shrink_per_round: f32,
    #[serde(default)]
    pub labels: Vec<String>,
}

impl Default for TimingBarParams {
    fn default() -> Self {
        Self {
            rounds: default_timing_rounds(),
            speed: default_timing_speed(),
            target_width: default_timing_target_width(),
            shrink_per_round: default_timing_shrink(),
            labels: Vec::new(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MinigameItemSpec {
    pub label: LocalizedText,
    #[serde(default)]
    pub icon: Option<String>,
    #[serde(default)]
    pub emoji: Option<String>,
    #[serde(default)]
    pub color: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct WhackTargetsParams {
    #[serde(default = "default_whack_duration")]
    pub duration_secs: f32,
    #[serde(default = "default_whack_grid")]
    pub grid_cols: u32,
    #[serde(default = "default_whack_grid")]
    pub grid_rows: u32,
    #[serde(default = "default_whack_spawn_ms")]
    pub spawn_interval_ms: u32,
    #[serde(default = "default_whack_ttl_ms")]
    pub target_ttl_ms: u32,
    #[serde(default = "default_target_score")]
    pub target_score: u32,
    #[serde(default)]
    pub good_items: Vec<MinigameItemSpec>,
    #[serde(default)]
    pub bad_items: Vec<MinigameItemSpec>,
}

impl Default for WhackTargetsParams {
    fn default() -> Self {
        Self {
            duration_secs: default_whack_duration(),
            grid_cols: default_whack_grid(),
            grid_rows: default_whack_grid(),
            spawn_interval_ms: default_whack_spawn_ms(),
            target_ttl_ms: default_whack_ttl_ms(),
            target_score: default_target_score(),
            good_items: Vec::new(),
            bad_items: Vec::new(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CatchDropParams {
    #[serde(default = "default_catch_duration")]
    pub duration_secs: f32,
    #[serde(default)]
    pub player_label: Option<LocalizedText>,
    #[serde(default = "default_catch_fall_speed")]
    pub fall_speed: f32,
    #[serde(default = "default_catch_spawn_ms")]
    pub spawn_interval_ms: u32,
    #[serde(default = "default_target_score")]
    pub target_score: u32,
    #[serde(default)]
    pub good_items: Vec<MinigameItemSpec>,
    #[serde(default)]
    pub bad_items: Vec<MinigameItemSpec>,
}

impl Default for CatchDropParams {
    fn default() -> Self {
        Self {
            duration_secs: default_catch_duration(),
            player_label: None,
            fall_speed: default_catch_fall_speed(),
            spawn_interval_ms: default_catch_spawn_ms(),
            target_score: default_target_score(),
            good_items: Vec::new(),
            bad_items: Vec::new(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CommandInputMode {
    Type,
    Choice,
    #[default]
    TypeOrChoice,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CommandPromptSpec {
    pub prompt: LocalizedText,
    pub answer: String,
    #[serde(default)]
    pub distractors: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CommandTypeParams {
    #[serde(default)]
    pub mode: CommandInputMode,
    #[serde(default = "default_command_rounds")]
    pub rounds: u32,
    #[serde(default = "default_command_time_secs")]
    pub time_per_round_secs: f32,
    #[serde(default)]
    pub prompts: Vec<CommandPromptSpec>,
}

impl Default for CommandTypeParams {
    fn default() -> Self {
        Self {
            mode: CommandInputMode::default(),
            rounds: default_command_rounds(),
            time_per_round_secs: default_command_time_secs(),
            prompts: Vec::new(),
        }
    }
}

/// Template selector + strongly-typed parameters for a declarative mini-game.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "template", rename_all = "snake_case")]
pub enum MinigameConfig {
    TimingBar {
        #[serde(default)]
        params: TimingBarParams,
    },
    WhackTargets {
        #[serde(default)]
        params: WhackTargetsParams,
    },
    CatchDrop {
        #[serde(default)]
        params: CatchDropParams,
    },
    CommandType {
        #[serde(default)]
        params: CommandTypeParams,
    },
}

/// Complete declarative definition of a mini-game (`[[minigames]]`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MinigameSpec {
    pub id: String,
    pub title: LocalizedText,
    #[serde(default)]
    pub instruction: Option<LocalizedText>,
    #[serde(default = "default_minigame_accent")]
    pub accent_color: String,
    #[serde(default)]
    pub min_effects: BTreeMap<String, f32>,
    #[serde(default)]
    pub max_effects: BTreeMap<String, f32>,
    #[serde(default)]
    pub min_coins: u32,
    #[serde(default)]
    pub max_coins: u32,
    #[serde(default)]
    pub sound_win: Option<SoundId>,
    #[serde(default)]
    pub sound_fail: Option<SoundId>,
    #[serde(flatten)]
    pub config: MinigameConfig,
}

impl MinigameSpec {
    pub fn accent_color_rgb(&self) -> [u8; 3] {
        parse_hex_color_rgb(&self.accent_color).unwrap_or([53, 132, 228])
    }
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

    /// Validates cross-references and colors, returning human-readable warning messages.
    pub fn validate(&self) -> Vec<String> {
        use std::collections::HashSet;

        let mut warnings = Vec::new();

        let mut need_ids = HashSet::new();
        for n in &self.needs {
            if n.id.trim().is_empty() {
                warnings.push("need has empty id".to_string());
            } else if !need_ids.insert(n.id.as_str()) {
                warnings.push(format!("duplicate need id '{}'", n.id));
            }
            if parse_hex_color_rgb(&n.color).is_none() {
                warnings.push(format!("need '{}' has invalid hex color '{}'", n.id, n.color));
            }
        }

        let mut group_ids = HashSet::new();
        for g in &self.action_groups {
            if g.id.trim().is_empty() {
                warnings.push("action group has empty id".to_string());
            } else if !group_ids.insert(g.id.as_str()) {
                warnings.push(format!("duplicate action group id '{}'", g.id));
            }
        }

        let mut minigame_ids = HashSet::new();
        for m in &self.minigames {
            if m.id.trim().is_empty() {
                warnings.push("minigame has empty id".to_string());
            } else if !minigame_ids.insert(m.id.as_str()) {
                warnings.push(format!("duplicate minigame id '{}'", m.id));
            }
            if parse_hex_color_rgb(&m.accent_color).is_none() {
                warnings.push(format!(
                    "minigame '{}' has invalid accent_color '{}'",
                    m.id, m.accent_color
                ));
            }
            for need_id in m.min_effects.keys().chain(m.max_effects.keys()) {
                if !need_ids.contains(need_id.as_str()) {
                    warnings.push(format!(
                        "minigame '{}' references unknown need '{}'",
                        m.id, need_id
                    ));
                }
            }
        }

        let mut action_ids = HashSet::new();
        for a in &self.actions {
            if a.id.trim().is_empty() {
                warnings.push("action has empty id".to_string());
            } else if !action_ids.insert(a.id.as_str()) {
                warnings.push(format!("duplicate action id '{}'", a.id));
            }
            if !group_ids.contains(a.group.as_str()) {
                warnings.push(format!(
                    "action '{}' references unknown action group '{}'",
                    a.id, a.group
                ));
            }
            if a.mode == ActionMode::Minigame {
                match a.minigame.as_deref() {
                    Some(mg_id) if minigame_ids.contains(mg_id) => {}
                    Some(mg_id) => warnings.push(format!(
                        "action '{}' references unknown minigame '{}'",
                        a.id, mg_id
                    )),
                    None => warnings.push(format!(
                        "minigame action '{}' is missing 'minigame' id",
                        a.id
                    )),
                }
            }
            if let Some(col) = &a.particle_color
                && parse_hex_color_rgb(col).is_none()
            {
                warnings.push(format!(
                    "action '{}' has invalid particle_color '{}'",
                    a.id, col
                ));
            }
            for need_id in a.effects.keys().chain(a.per_sec_effects.keys()) {
                if !need_ids.contains(need_id.as_str()) {
                    warnings.push(format!(
                        "action '{}' references unknown need '{}'",
                        a.id, need_id
                    ));
                }
            }
            if let Some(reward) = &a.reward {
                for need_id in reward.if_any_below.keys() {
                    if !need_ids.contains(need_id.as_str()) {
                        warnings.push(format!(
                            "action '{}' reward references unknown need '{}'",
                            a.id, need_id
                        ));
                    }
                }
            }
            for (label, cond) in [
                ("auto_exit_when", &a.auto_exit_when),
                ("auto_enter_when", &a.auto_enter_when),
            ] {
                if let Some(c) = cond
                    && !need_ids.contains(c.need.as_str())
                {
                    warnings.push(format!(
                        "action '{}' {} references unknown need '{}'",
                        a.id, label, c.need
                    ));
                }
            }
        }

        let mut check_hook_effects = |hook_name: &str, effects: &BTreeMap<String, f32>| {
            for need_id in effects.keys() {
                if !need_ids.contains(need_id.as_str()) {
                    warnings.push(format!(
                        "hook '{}' references unknown need '{}'",
                        hook_name, need_id
                    ));
                }
            }
        };
        if let Some(h) = &self.hooks.head_rub {
            check_hook_effects("head_rub", &h.effects);
        }
        if let Some(h) = &self.hooks.laser_pounce {
            check_hook_effects("laser_pounce", &h.effects);
        }
        if let Some(h) = &self.hooks.ball_bat {
            check_hook_effects("ball_bat", &h.effects);
        }
        if let Some(h) = &self.hooks.in_box {
            check_hook_effects("in_box", &h.per_sec_effects);
        }
        if let Some(h) = &self.hooks.pomodoro_work_complete {
            check_hook_effects("pomodoro_work_complete", &h.effects);
        }

        warnings
    }

    /// Built-in classic pet care schema fallback for legacy `schema_version = 1` character packs
    /// that do not explicitly define `[[needs]]` and `[[actions]]`.
    pub fn classic_pet_default() -> Self {
        let effects = |pairs: &[(&str, f32)]| -> BTreeMap<String, f32> {
            pairs.iter().map(|&(k, v)| (k.to_string(), v)).collect()
        };

        let make_food = |id: &str,
                         en: &str,
                         pl: &str,
                         emoji: &str,
                         color: &str,
                         sound: &str,
                         deltas: &[(&str, f32)]|
         -> ActionSpec {
            ActionSpec {
                id: id.to_string(),
                group: "feeding".to_string(),
                mode: ActionMode::Instant,
                name: LocalizedText::en_pl(en, pl),
                short_name: None,
                active_name: None,
                active_short_name: None,
                subtitle: None,
                active_subtitle: None,
                tooltip: None,
                icon: Some(id.to_string()),
                active_icon: None,
                gtk_icon: None,
                active_gtk_icon: None,
                emoji: Some(emoji.to_string()),
                cooldown_secs: 30.0,
                duration_secs: 2.4,
                squash_y: Some(0.90),
                animation: Some("eat".to_string()),
                fallback_animations: vec!["idle".to_string()],
                exit_animation: None,
                exit_duration_secs: default_exit_duration(),
                state_label: Some(LocalizedText::en_pl("Eating", "Je smakołyk")),
                sound: Some(SoundId::from(sound)),
                exit_sound: None,
                ambient_sound: None,
                ambient_interval_secs: default_ambient_interval(),
                particle: ParticleKind::Badge,
                particle_color: Some(color.to_string()),
                effects: effects(deltas),
                per_sec_effects: BTreeMap::new(),
                decay_multiplier: default_decay_multiplier(),
                auto_exit_when: None,
                auto_enter_when: None,
                minigame: None,
                reward: Some(ActionRewardSpec {
                    coins: 5,
                    cooldown_secs: 60.0,
                    cooldown_group: Some("feeding".to_string()),
                    if_any_below: effects(&[("hunger", 85.0)]),
                }),
            }
        };

        Self {
            needs: vec![
                NeedSpec {
                    id: "hunger".to_string(),
                    name: LocalizedText::en_pl("Hunger", "Głód"),
                    short_name: None,
                    icon: Some("hunger".to_string()),
                    gtk_icon: Some("emoji-food-symbolic".to_string()),
                    emoji: Some("🍽".to_string()),
                    color: "#FFA348".to_string(),
                    initial: 82.0,
                    min_floor: 10.0,
                    decay_per_sec: 0.025,
                    focus_decay_scale: 0.5,
                    offline_decay_per_sec: 0.010,
                    offline_min_floor: 15.0,
                    warn_below: 30.0,
                    sulk_below: Some(18.0),
                    bubble: Some(LocalizedText::en_pl("Food!", "Jeść!")),
                    status_high: Some(LocalizedText::en_pl("Full", "Najedzony")),
                    status_mid: Some(LocalizedText::en_pl("Peckish", "Lekko głodny")),
                    status_low: Some(LocalizedText::en_pl("Hungry!", "Głodny!")),
                },
                NeedSpec {
                    id: "energy".to_string(),
                    name: LocalizedText::en_pl("Energy", "Energia"),
                    short_name: None,
                    icon: Some("energy".to_string()),
                    gtk_icon: Some("battery-full-symbolic".to_string()),
                    emoji: Some("⚡".to_string()),
                    color: "#F8E45C".to_string(),
                    initial: 86.0,
                    min_floor: 10.0,
                    decay_per_sec: 0.020,
                    focus_decay_scale: 0.5,
                    offline_decay_per_sec: -0.003,
                    offline_min_floor: 20.0,
                    warn_below: 35.0,
                    sulk_below: None,
                    bubble: Some(LocalizedText::en_pl("Sleep!", "Spać!")),
                    status_high: Some(LocalizedText::en_pl("Rested", "Wypoczęty")),
                    status_mid: Some(LocalizedText::en_pl("Tired", "Zmęczony")),
                    status_low: Some(LocalizedText::en_pl("Sleepy!", "Śpiący!")),
                },
                NeedSpec {
                    id: "mood".to_string(),
                    name: LocalizedText::en_pl("Mood", "Nastrój"),
                    short_name: None,
                    icon: Some("mood".to_string()),
                    gtk_icon: Some("emote-love-symbolic".to_string()),
                    emoji: Some("♥".to_string()),
                    color: "#FF78A8".to_string(),
                    initial: 84.0,
                    min_floor: 12.0,
                    decay_per_sec: 0.015,
                    focus_decay_scale: 0.5,
                    offline_decay_per_sec: 0.006,
                    offline_min_floor: 18.0,
                    warn_below: 30.0,
                    sulk_below: Some(18.0),
                    bubble: Some(LocalizedText::en_pl("Pet me!", "Głaszcz!")),
                    status_high: Some(LocalizedText::en_pl("Happy", "Zadowolony")),
                    status_mid: Some(LocalizedText::en_pl("Bored", "Znudzony")),
                    status_low: Some(LocalizedText::en_pl("Sad!", "Smutny!")),
                },
                NeedSpec {
                    id: "hygiene".to_string(),
                    name: LocalizedText::en_pl("Hygiene", "Czystość"),
                    short_name: None,
                    icon: Some("hygiene".to_string()),
                    gtk_icon: Some("starred-symbolic".to_string()),
                    emoji: Some("✨".to_string()),
                    color: "#62C4F0".to_string(),
                    initial: 90.0,
                    min_floor: 12.0,
                    decay_per_sec: 0.010,
                    focus_decay_scale: 0.5,
                    offline_decay_per_sec: 0.004,
                    offline_min_floor: 18.0,
                    warn_below: 30.0,
                    sulk_below: None,
                    bubble: Some(LocalizedText::en_pl("Bath!", "Kąpiel!")),
                    status_high: Some(LocalizedText::en_pl("Sparkling clean", "Czyściutki")),
                    status_mid: Some(LocalizedText::en_pl(
                        "Needs brushing",
                        "Przyda się czesanie",
                    )),
                    status_low: Some(LocalizedText::en_pl("Needs a bath!", "Pora na kąpiel!")),
                },
            ],
            action_groups: vec![
                ActionGroupSpec {
                    id: "feeding".to_string(),
                    title: LocalizedText::en_pl("Feeding", "Karmienie"),
                    style: ActionGroupStyle::Strip,
                    show_in_quick_menu: true,
                    quick_menu_max_items: Some(5),
                },
                ActionGroupSpec {
                    id: "care".to_string(),
                    title: LocalizedText::en_pl("Care", "Opieka"),
                    style: ActionGroupStyle::Tiles,
                    show_in_quick_menu: true,
                    quick_menu_max_items: Some(4),
                },
            ],
            actions: vec![
                make_food(
                    "milk",
                    "Milk",
                    "Mleczko",
                    "🥛",
                    "#DCF2FF",
                    SoundId::SLURP,
                    &[
                        ("hunger", 8.0),
                        ("mood", 3.0),
                        ("energy", 2.0),
                        ("hygiene", -1.0),
                    ],
                ),
                make_food(
                    "fish",
                    "Fish",
                    "Rybka",
                    "🐟",
                    "#78BEF5",
                    SoundId::MUNCH,
                    &[
                        ("hunger", 12.0),
                        ("mood", 6.0),
                        ("energy", 2.0),
                        ("hygiene", -2.0),
                    ],
                ),
                make_food(
                    "ramen",
                    "Ramen",
                    "Ramen",
                    "🍜",
                    "#FFC65C",
                    SoundId::MUNCH,
                    &[
                        ("hunger", 16.0),
                        ("mood", 5.0),
                        ("energy", 4.0),
                        ("hygiene", -2.0),
                    ],
                ),
                make_food(
                    "tuna",
                    "Tuna",
                    "Tuńczyk",
                    "🥫",
                    "#F58484",
                    SoundId::MUNCH,
                    &[
                        ("hunger", 14.0),
                        ("mood", 7.0),
                        ("energy", 3.0),
                        ("hygiene", -2.0),
                    ],
                ),
                make_food(
                    "treat",
                    "Treat",
                    "Smaczek",
                    "🍬",
                    "#FFAED4",
                    SoundId::MUNCH,
                    &[
                        ("hunger", 4.0),
                        ("mood", 8.0),
                        ("energy", 1.0),
                        ("hygiene", -1.0),
                    ],
                ),
                ActionSpec {
                    id: "pet".to_string(),
                    group: "care".to_string(),
                    mode: ActionMode::Instant,
                    name: LocalizedText::en_pl("Pet", "Pogłaszcz"),
                    short_name: Some(LocalizedText::en_pl("Pet", "Głaszcz")),
                    active_name: None,
                    active_short_name: None,
                    subtitle: Some(LocalizedText::en_pl("+mood", "+nastrój")),
                    active_subtitle: None,
                    tooltip: None,
                    icon: Some("heart".to_string()),
                    active_icon: None,
                    gtk_icon: Some("emote-love-symbolic".to_string()),
                    active_gtk_icon: None,
                    emoji: Some("♥".to_string()),
                    cooldown_secs: 30.0,
                    duration_secs: 1.8,
                    squash_y: Some(0.92),
                    animation: Some("petted".to_string()),
                    fallback_animations: vec!["idle".to_string()],
                    exit_animation: None,
                    exit_duration_secs: default_exit_duration(),
                    state_label: Some(LocalizedText::en_pl(
                        "Happy (petted!)",
                        "Zadowolony (głaskanie!)",
                    )),
                    sound: Some(SoundId::from(SoundId::HAPPY)),
                    exit_sound: None,
                    ambient_sound: None,
                    ambient_interval_secs: default_ambient_interval(),
                    particle: ParticleKind::Hearts,
                    particle_color: None,
                    effects: effects(&[("mood", 4.0)]),
                    per_sec_effects: BTreeMap::new(),
                    decay_multiplier: default_decay_multiplier(),
                    auto_exit_when: None,
                    auto_enter_when: None,
                    minigame: None,
                    reward: Some(ActionRewardSpec {
                        coins: 3,
                        cooldown_secs: 15.0,
                        cooldown_group: None,
                        if_any_below: BTreeMap::new(),
                    }),
                },
                ActionSpec {
                    id: "sleep".to_string(),
                    group: "care".to_string(),
                    mode: ActionMode::ToggleState,
                    name: LocalizedText::en_pl("Sleep", "Połóż spać"),
                    short_name: Some(LocalizedText::en_pl("Sleep", "Śpij")),
                    active_name: Some(LocalizedText::en_pl("Wake up", "Obudź")),
                    active_short_name: Some(LocalizedText::en_pl("Wake", "Obudź")),
                    subtitle: Some(LocalizedText::en_pl("+energy", "+energia")),
                    active_subtitle: Some(LocalizedText::en_pl("Sleeping", "Śpi teraz")),
                    tooltip: None,
                    icon: Some("moon".to_string()),
                    active_icon: Some("sun".to_string()),
                    gtk_icon: Some("weather-clear-night-symbolic".to_string()),
                    active_gtk_icon: Some("weather-clear-symbolic".to_string()),
                    emoji: Some("🌙".to_string()),
                    cooldown_secs: 30.0,
                    duration_secs: 0.0,
                    squash_y: None,
                    animation: Some("sleep".to_string()),
                    fallback_animations: vec!["sit".to_string(), "idle".to_string()],
                    exit_animation: Some("stretch".to_string()),
                    exit_duration_secs: 1.6,
                    state_label: Some(LocalizedText::en_pl("Sleeping (Zzz)", "Śpi (Zzz)")),
                    sound: Some(SoundId::from(SoundId::YAWN)),
                    exit_sound: Some(SoundId::from(SoundId::VOCAL)),
                    ambient_sound: Some(SoundId::from(SoundId::SLEEP_AMBIENT)),
                    ambient_interval_secs: [24.0, 42.0],
                    particle: ParticleKind::Zzz,
                    particle_color: None,
                    effects: BTreeMap::new(),
                    per_sec_effects: effects(&[("energy", 0.75), ("mood", 0.06)]),
                    decay_multiplier: 0.35,
                    auto_exit_when: Some(NeedThresholdSpec {
                        need: "energy".to_string(),
                        gte: Some(98.0),
                        lt: None,
                    }),
                    auto_enter_when: Some(NeedThresholdSpec {
                        need: "energy".to_string(),
                        gte: None,
                        lt: Some(25.0),
                    }),
                    minigame: None,
                    reward: None,
                },
                ActionSpec {
                    id: "brush".to_string(),
                    group: "care".to_string(),
                    mode: ActionMode::Instant,
                    name: LocalizedText::en_pl("Brush", "Uczesz"),
                    short_name: Some(LocalizedText::en_pl("Brush", "Uczesz")),
                    active_name: None,
                    active_short_name: None,
                    subtitle: Some(LocalizedText::en_pl(
                        "+hygiene · +mood",
                        "+czystość · +nastrój",
                    )),
                    active_subtitle: None,
                    tooltip: None,
                    icon: Some("brush".to_string()),
                    active_icon: None,
                    gtk_icon: Some("starred-symbolic".to_string()),
                    active_gtk_icon: None,
                    emoji: Some("✨".to_string()),
                    cooldown_secs: 30.0,
                    duration_secs: 2.2,
                    squash_y: Some(0.94),
                    animation: Some("groom".to_string()),
                    fallback_animations: vec!["idle".to_string()],
                    exit_animation: None,
                    exit_duration_secs: default_exit_duration(),
                    state_label: Some(LocalizedText::en_pl("Being brushed", "Czesany")),
                    sound: Some(SoundId::from(SoundId::HAPPY)),
                    exit_sound: None,
                    ambient_sound: None,
                    ambient_interval_secs: default_ambient_interval(),
                    particle: ParticleKind::Sparkle,
                    particle_color: None,
                    effects: effects(&[("hygiene", 9.0), ("mood", 3.0)]),
                    per_sec_effects: BTreeMap::new(),
                    decay_multiplier: default_decay_multiplier(),
                    auto_exit_when: None,
                    auto_enter_when: None,
                    minigame: None,
                    reward: Some(ActionRewardSpec {
                        coins: 4,
                        cooldown_secs: 60.0,
                        cooldown_group: Some("groom".to_string()),
                        if_any_below: effects(&[("hygiene", 85.0)]),
                    }),
                },
                ActionSpec {
                    id: "bath".to_string(),
                    group: "care".to_string(),
                    mode: ActionMode::Instant,
                    name: LocalizedText::en_pl("Bath", "Kąpiel"),
                    short_name: Some(LocalizedText::en_pl("Bath", "Kąpiel")),
                    active_name: None,
                    active_short_name: None,
                    subtitle: Some(LocalizedText::en_pl("++hygiene", "++czystość")),
                    active_subtitle: None,
                    tooltip: None,
                    icon: Some("bath".to_string()),
                    active_icon: None,
                    gtk_icon: Some("weather-showers-symbolic".to_string()),
                    active_gtk_icon: None,
                    emoji: Some("🛁".to_string()),
                    cooldown_secs: 30.0,
                    duration_secs: 2.2,
                    squash_y: Some(0.85),
                    animation: Some("groom".to_string()),
                    fallback_animations: vec!["idle".to_string()],
                    exit_animation: None,
                    exit_duration_secs: default_exit_duration(),
                    state_label: Some(LocalizedText::en_pl(
                        "Bath time! (>﹏<)",
                        "Kąpiel! (>﹏<)",
                    )),
                    sound: Some(SoundId::from(SoundId::SPLASH)),
                    exit_sound: None,
                    ambient_sound: None,
                    ambient_interval_secs: default_ambient_interval(),
                    particle: ParticleKind::Splash,
                    particle_color: None,
                    effects: effects(&[("hygiene", 18.0), ("mood", -3.0)]),
                    per_sec_effects: BTreeMap::new(),
                    decay_multiplier: default_decay_multiplier(),
                    auto_exit_when: None,
                    auto_enter_when: None,
                    minigame: None,
                    reward: Some(ActionRewardSpec {
                        coins: 4,
                        cooldown_secs: 60.0,
                        cooldown_group: Some("groom".to_string()),
                        if_any_below: effects(&[("hygiene", 85.0)]),
                    }),
                },
            ],
            hooks: CharacterHooks {
                head_rub: Some(HeadRubHook {
                    effects: effects(&[("mood", 2.0)]),
                    animation: Some("petted".to_string()),
                    fallback_animations: vec!["idle".to_string()],
                    duration_secs: 1.3,
                    sound: Some(SoundId::from(SoundId::HAPPY)),
                    particle: ParticleKind::Hearts,
                    reward_coins: 3,
                    reward_cooldown_secs: 20.0,
                }),
                laser_pounce: Some(EffectHook {
                    effects: effects(&[("mood", 1.5), ("energy", -0.6)]),
                }),
                ball_bat: Some(EffectHook {
                    effects: effects(&[("mood", 1.5), ("energy", -0.7)]),
                }),
                in_box: None,
                pomodoro_work_complete: Some(EffectHook {
                    effects: effects(&[("mood", 5.0)]),
                }),
            },
            minigames: Vec::new(),
        }
    }
}

#[cfg(test)]
mod tests;
