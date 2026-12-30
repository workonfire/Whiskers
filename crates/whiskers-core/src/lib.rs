pub mod care;
pub mod care_schema;
pub mod economy;
pub mod i18n;
pub mod pet;
pub mod physics;
pub mod pomodoro;
pub mod storage;
pub mod toys;

pub use care::{
    ActionCooldowns, BASE_RENDER_SCALE, CharacterNeedState, DEFAULT_CHARACTER_ID,
    DEFAULT_PET_SCALE, DEFAULT_SKIN_ID, MAX_CHARACTER_NAME_LEN, MAX_PET_SCALE, MIN_PET_SCALE,
    PetSettings, SAVE_VERSION, SaveData, sanitize_character_name, unix_now,
};
pub use care_schema::{
    ActionGroupSpec, ActionGroupStyle, ActionMode, ActionRewardSpec, ActionSpec,
    CURRENT_CHARACTER_SCHEMA_VERSION, CareSchema, CatchDropParams, CharacterHooks,
    CommandInputMode, CommandPromptSpec, CommandTypeParams, CupShuffleParams, EffectHook,
    HeadRubHook, LocalizedText, MemoryMatchParams, MinigameConfig, MinigameItemSpec, MinigameSpec,
    NeedSpec, NeedThresholdSpec, ParticleKind, PetZoneParams, SequencePadSpec,
    SequenceRepeatParams, SoundId, SustainedHook, TimingBarParams, WhackTargetsParams,
    is_need_full, parse_hex_color_rgb,
};
pub use economy::{CharacterLoadout, EconomyState, ShopCategory, ShopItemInfo, ShopTier};
pub use i18n::{Language, LanguagePreference, TextKey, detect_language_from_env, system_language, tr};
pub use pet::{
    ActionTriggerResult, BubbleKind, CoinPopup, Facing, MinigameOutcome, PetAnimationFrame,
    PetSimulation, PetState,
};
pub use physics::{
    MonitorInfo, PhysicsConfig, ScreenBounds, Vec2, monitor_at_point, select_monitor,
};
pub use pomodoro::{
    PomodoroEvent, PomodoroPhase, PomodoroSnapshot, PomodoroTimer, work_reward_coins,
};
pub use storage::{load_state, save_state, state_file_path};
pub use toys::{BallToy, ToySnapshot, ToyState};
