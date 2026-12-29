use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use super::localized::{LocalizedText, SoundId, parse_hex_color_rgb};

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
