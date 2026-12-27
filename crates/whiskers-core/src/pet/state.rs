use serde::{Deserialize, Serialize};

use crate::care::FoodKind;
use crate::care_schema::{CareSchema, LocalizedText, ParticleKind};
use crate::i18n::{Language, TextKey, tr};
use crate::physics::Vec2;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Facing {
    Left,
    Right,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum PetState {
    Idle,
    Walking,
    Sitting,
    Stretching,
    Dragged,
    Falling,
    Landing { hard: bool },
    Petted,
    Eating { food: FoodKind },
    Sleeping,
    Grooming { bath: bool },
    /// Declarative timed action state (replaces fixed Eating/Petted/Grooming states).
    ActionPlaying {
        action_id: String,
        animation: String,
        #[serde(default)]
        fallback_animations: Vec<String>,
        #[serde(default)]
        particle: ParticleKind,
        #[serde(default)]
        particle_color: Option<[u8; 3]>,
    },
    /// Declarative sustained toggleable state (replaces fixed Sleeping state).
    SustainedAction {
        action_id: String,
        animation: String,
        #[serde(default)]
        fallback_animations: Vec<String>,
        #[serde(default)]
        particle: ParticleKind,
    },
    Sulking,
    ChasingLaser,
    ChasingBall,
    InBox,
    FocusWorking,
    FocusBreak,
    Mischief,
    PerchingOnWindow,
}

impl PetState {
    pub fn is_sustained(&self) -> bool {
        matches!(self, Self::Sleeping | Self::SustainedAction { .. })
    }

    pub fn active_action_id(&self) -> Option<&str> {
        match self {
            Self::ActionPlaying { action_id, .. } | Self::SustainedAction { action_id, .. } => {
                Some(action_id.as_str())
            }
            Self::Sleeping => Some("sleep"),
            Self::Petted => Some("pet"),
            Self::Grooming { bath: false } => Some("brush"),
            Self::Grooming { bath: true } => Some("bath"),
            Self::Eating { food } => Some(match food {
                FoodKind::Milk => "milk",
                FoodKind::Fish => "fish",
                FoodKind::Ramen => "ramen",
                FoodKind::Tuna => "tuna",
                FoodKind::Treat => "treat",
            }),
            _ => None,
        }
    }

    pub fn label_key(&self) -> TextKey {
        match self {
            Self::Idle => TextKey::StateIdle,
            Self::Walking => TextKey::StateWalking,
            Self::Sitting => TextKey::StateSitting,
            Self::Stretching => TextKey::StateStretching,
            Self::Dragged => TextKey::StateDragged,
            Self::Falling => TextKey::StateFalling,
            Self::Landing { .. } => TextKey::StateLanding,
            Self::Petted => TextKey::StatePetted,
            Self::Eating { .. } => TextKey::StateEating,
            Self::Sleeping => TextKey::StateSleeping,
            Self::Grooming { bath: false } => TextKey::StateGrooming,
            Self::Grooming { bath: true } => TextKey::StateBath,
            Self::ActionPlaying { action_id, .. } => match action_id.as_str() {
                "pet" | "head_rub" => TextKey::StatePetted,
                "milk" | "fish" | "ramen" | "tuna" | "treat" => TextKey::StateEating,
                "brush" => TextKey::StateGrooming,
                "bath" => TextKey::StateBath,
                _ => TextKey::StateIdle,
            },
            Self::SustainedAction { action_id, .. } => match action_id.as_str() {
                "sleep" => TextKey::StateSleeping,
                _ => TextKey::StateIdle,
            },
            Self::Sulking => TextKey::StateSulking,
            Self::ChasingLaser => TextKey::StateChasingLaser,
            Self::ChasingBall => TextKey::StateChasingBall,
            Self::InBox => TextKey::StateInBox,
            Self::FocusWorking => TextKey::StateFocusWorking,
            Self::FocusBreak => TextKey::StateFocusBreak,
            Self::Mischief => TextKey::StateMischief,
            Self::PerchingOnWindow => TextKey::StatePerchingOnWindow,
        }
    }

    /// Resolves a localized display label for this state, preferring declarative `state_label`
    /// or `name` from `CareSchema` for custom `ActionPlaying` / `SustainedAction` states.
    pub fn display_label(&self, lang: Language, schema: &CareSchema) -> String {
        match self {
            Self::ActionPlaying { action_id, .. } | Self::SustainedAction { action_id, .. } => {
                if let Some(action) = schema.find_action(action_id) {
                    if let Some(lbl) = &action.state_label
                        && !lbl.is_empty()
                    {
                        return lbl.resolve(lang).to_string();
                    }
                    let name = action.name.resolve(lang);
                    if !name.is_empty() {
                        return name.to_string();
                    }
                }
                tr(lang, self.label_key()).to_string()
            }
            _ => tr(lang, self.label_key()).to_string(),
        }
    }

    pub fn animation_name(&self) -> &str {
        match self {
            Self::Idle => "idle",
            Self::Walking => "walk",
            Self::ChasingLaser | Self::ChasingBall => "run",
            Self::Sitting | Self::Sulking | Self::PerchingOnWindow => "sit",
            Self::InBox => "in_box",
            Self::Stretching | Self::FocusBreak => "stretch",
            Self::Dragged => "dragged",
            Self::Falling => "fall",
            Self::Landing { .. } => "land",
            Self::Petted => "petted",
            Self::Eating { .. } => "eat",
            Self::Sleeping => "sleep",
            Self::Grooming { .. } => "groom",
            Self::ActionPlaying { animation, .. } | Self::SustainedAction { animation, .. } => {
                animation.as_str()
            }
            Self::FocusWorking => "focus",
            Self::Mischief => "mischief",
        }
    }

    pub fn animation_fallbacks(&self) -> &[String] {
        match self {
            Self::ActionPlaying {
                fallback_animations,
                ..
            }
            | Self::SustainedAction {
                fallback_animations,
                ..
            } => fallback_animations.as_slice(),
            _ => &[],
        }
    }
}

/// Optional visual indicator/particle bubble rendered above or near the pet.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BubbleKind {
    Hearts,
    Zzz,
    Food(FoodKind),
    ActionBadge {
        color_rgb: [u8; 3],
    },
    Code,
    Sparkle,
    Splash,
    Hungry,
    Sleepy,
    Lonely,
    Dirty,
    NeedAlert {
        need_id: String,
        text: LocalizedText,
        color_rgb: [u8; 3],
    },
    MusicNotes,
    WaterBreak,
}

impl BubbleKind {
    /// Returns the localized message key for legacy care-need speech bubbles.
    pub fn need_message_key(&self) -> Option<TextKey> {
        match self {
            Self::Hungry => Some(TextKey::BubbleHungry),
            Self::Sleepy => Some(TextKey::BubbleSleepy),
            Self::Lonely => Some(TextKey::BubbleLonely),
            Self::Dirty => Some(TextKey::BubbleDirty),
            _ => None,
        }
    }

    /// Resolves localized speech-bubble text for both declarative `NeedAlert` and legacy need bubbles.
    pub fn need_message_text(&self, lang: Language) -> Option<&str> {
        match self {
            Self::NeedAlert { text, .. } => {
                let resolved = text.resolve(lang);
                (!resolved.is_empty()).then_some(resolved)
            }
            _ => self.need_message_key().map(|k| tr(lang, k)),
        }
    }

    pub fn is_need_bubble(&self) -> bool {
        matches!(
            self,
            Self::Hungry | Self::Sleepy | Self::Lonely | Self::Dirty | Self::NeedAlert { .. }
        )
    }

    pub fn from_particle(particle: ParticleKind, color_rgb: Option<[u8; 3]>) -> Option<Self> {
        match particle {
            ParticleKind::None => None,
            ParticleKind::Hearts => Some(Self::Hearts),
            ParticleKind::Zzz => Some(Self::Zzz),
            ParticleKind::Sparkle => Some(Self::Sparkle),
            ParticleKind::Splash => Some(Self::Splash),
            ParticleKind::Code => Some(Self::Code),
            ParticleKind::Badge => Some(Self::ActionBadge {
                color_rgb: color_rgb.unwrap_or([120, 190, 245]),
            }),
        }
    }
}

/// Floating `+N 🐟` feedback popup displayed briefly above the pet when Fish Coins are earned.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CoinPopup {
    pub amount: u32,
    /// Normalized lifetime progress in `0.0..=1.0`.
    pub progress: f32,
}

/// Visual parameters derived from the simulation for a single rendered frame.
#[derive(Debug, Clone, PartialEq)]
pub struct PetAnimationFrame {
    pub state: PetState,
    pub facing: Facing,
    pub state_time: f32,
    pub total_time: f32,
    pub dangle_angle: f32,
    pub squash_y: f32,
    pub eye_look: Vec2,
    pub is_blinking: bool,
    pub grounded: bool,
    pub opacity: f32,
    pub bubble: Option<BubbleKind>,
    /// Floating `+N` Fish Coins reward popup when coins were just earned.
    pub coin_popup: Option<CoinPopup>,
    /// Local coordinates for an in-window laser dot when laser mode is active.
    pub laser_dot_local: Option<Vec2>,
    /// Local coordinates + spin angle for the yarn ball when nearby.
    pub yarn_ball_local: Option<(Vec2, f32)>,
    pub outfit: String,
    pub accessory: String,
    pub color_variant: String,
}
