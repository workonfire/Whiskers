mod skin;
mod wardrobe;

use std::collections::{BTreeMap, HashMap};
use std::path::Path;

use serde::{Deserialize, Serialize};
use whiskers_core::{
    ActionGroupSpec, ActionSpec, CURRENT_CHARACTER_SCHEMA_VERSION, CareSchema, CharacterHooks,
    Facing, Language, LocalizedText, MinigameSpec, NeedSpec, TextKey, tr,
};

use crate::{AssetError, builtin};

pub use skin::{AnimationSpec, SkinManifest, SkinMeta, SkinPalette, default_skin_localized_name};
pub use wardrobe::{
    ColorGroupTarget, OutfitMode, WardrobeAccessorySpec, WardrobeAnchorSpec, WardrobeColorSpec,
    WardrobeManifest, WardrobeOutfitSpec, parse_hex_remap_table, parse_hex_rgb,
};

pub use whiskers_core::{DEFAULT_CHARACTER_ID, DEFAULT_SKIN_ID};

/// Voice sound-pack profile selecting the default subdirectory under `assets/sounds/`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum VoiceProfile {
    Cat,
    #[default]
    Cute,
    Dog,
    Bird,
    Silent,
}

impl VoiceProfile {
    /// Subdirectory name under `assets/sounds/` for this voice profile, or `None` for `Silent`.
    pub const fn dir_name(self) -> Option<&'static str> {
        match self {
            Self::Cat => Some("cat"),
            Self::Cute => Some("cute"),
            Self::Dog => Some("dog"),
            Self::Bird => Some("bird"),
            Self::Silent => None,
        }
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
pub struct HitboxRect {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
pub struct CharacterHitboxes {
    pub head: HitboxRect,
    pub body: HitboxRect,
}

#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct PartialHitboxes {
    #[serde(default)]
    pub head: Option<HitboxRect>,
    #[serde(default)]
    pub body: Option<HitboxRect>,
}

impl CharacterHitboxes {
    pub fn default_for_size(width: u32, height: u32) -> Self {
        let w = width.max(1) as f32;
        let h = height.max(1) as f32;
        Self {
            head: HitboxRect {
                x: (w * 0.25).round() as i32,
                y: (h * 0.12).round() as i32,
                width: (w * 0.50).round() as i32,
                height: (h * 0.42).round() as i32,
            },
            body: HitboxRect {
                x: (w * 0.28).round() as i32,
                y: (h * 0.50).round() as i32,
                width: (w * 0.44).round() as i32,
                height: (h * 0.42).round() as i32,
            },
        }
    }
}

/// Logical anchor points in base character coordinates (`0..base_width`, `0..base_height`).
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
pub struct CharacterAnchors {
    pub bubble_x: i32,
    pub bubble_y: i32,
    /// Pixels from the bottom of the character sprite to the perched window edge.
    pub perch_foot_offset: i32,
}

#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct PartialAnchors {
    #[serde(default)]
    pub bubble_x: Option<i32>,
    #[serde(default)]
    pub bubble_y: Option<i32>,
    #[serde(default)]
    pub perch_foot_offset: Option<i32>,
}

impl CharacterAnchors {
    pub fn default_for_size(width: u32, height: u32) -> Self {
        Self {
            bubble_x: (width / 2) as i32,
            bubble_y: ((height as f32) * 0.15).round() as i32,
            perch_foot_offset: ((height as f32) * 0.09).round().max(4.0) as i32,
        }
    }
}

fn default_skin_field() -> String {
    DEFAULT_SKIN_ID.to_string()
}

fn default_base_dim() -> u32 {
    160
}

fn default_facing_right() -> Facing {
    Facing::Right
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct CharacterMeta {
    pub id: String,
    pub name: LocalizedText,
    /// Logical category slug used to group characters in selectors (e.g. `"cats"`, `"linux_distros"`).
    #[serde(default)]
    pub category: Option<String>,
    /// Optional custom localized display label for third-party categories.
    #[serde(default)]
    pub category_label: Option<LocalizedText>,
    #[serde(default)]
    pub author: String,
    #[serde(default)]
    pub version: String,
    pub schema_version: u32,
    #[serde(default = "default_skin_field")]
    pub default_skin: String,
    #[serde(default = "default_base_dim")]
    pub base_width: u32,
    #[serde(default = "default_base_dim")]
    pub base_height: u32,
    #[serde(default)]
    pub pixel_art: bool,
    #[serde(default)]
    pub voice_profile: VoiceProfile,
    /// Direction the character's unflipped base sprite sheets face (`"right"` by default, or `"left"`).
    #[serde(default = "default_facing_right")]
    pub default_facing: Facing,
}

/// Default fallback category slug for packs that omit `category` in `character.toml`.
pub const DEFAULT_CHARACTER_CATEGORY: &str = "other";

/// Resolves a localized display title for a character category slug + optional explicit label.
pub fn resolve_category_display_name(
    category_id: &str,
    category_label: Option<&LocalizedText>,
    lang_code: &str,
) -> String {
    if let Some(label) = category_label
        .map(|l| l.resolve_code(lang_code).trim())
        .filter(|s| !s.is_empty())
    {
        return label.to_string();
    }
    let resolved_lang = Language::from_code(lang_code).unwrap_or(Language::EN);
    match category_id {
        "cats" => tr(resolved_lang, TextKey::CategoryCats).to_string(),
        "linux_distros" => tr(resolved_lang, TextKey::CategoryLinuxDistros).to_string(),
        "other" => tr(resolved_lang, TextKey::CategoryOther).to_string(),
        custom => custom.to_string(),
    }
}

/// Canonical display ordering for built-in and custom character categories.
pub fn category_sort_key(category_id: &str) -> (u8, &str) {
    match category_id {
        "cats" => (0, category_id),
        "linux_distros" => (1, category_id),
        "other" => (3, category_id),
        _ => (2, category_id),
    }
}

impl CharacterMeta {
    pub fn display_name(&self, lang_code: &str) -> &str {
        self.name.resolve_code(lang_code)
    }

    pub fn category_id(&self) -> &str {
        self.category
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .unwrap_or(DEFAULT_CHARACTER_CATEGORY)
    }

    pub fn display_category(&self, lang_code: &str) -> String {
        resolve_category_display_name(self.category_id(), self.category_label.as_ref(), lang_code)
    }
}

/// Relative sound file path(s) or wildcard patterns declared under `[sounds]` in `character.toml`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum SoundSourceSpec {
    Single(String),
    Multiple(Vec<String>),
}

impl SoundSourceSpec {
    pub fn patterns(&self) -> Vec<&str> {
        match self {
            Self::Single(s) => vec![s.as_str()],
            Self::Multiple(list) => list.iter().map(String::as_str).collect(),
        }
    }
}

/// Declarative per-character sound mapping (`[sounds]` in `character.toml`).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct SoundsManifest {
    #[serde(flatten)]
    pub entries: BTreeMap<String, SoundSourceSpec>,
}

/// Top-level `character.toml` manifest defining a character species/archetype.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct CharacterManifest {
    pub character: CharacterMeta,
    #[serde(default)]
    pub hitboxes: Option<PartialHitboxes>,
    #[serde(default)]
    pub anchors: Option<PartialAnchors>,
    #[serde(default)]
    pub palette: SkinPalette,
    /// Optional default animations (inherited by skins that omit them, or used directly for single-skin characters).
    #[serde(default)]
    pub animations: HashMap<String, AnimationSpec>,
    /// Optional data-driven wardrobe catalog (outfits, accessories, colors & pose anchors).
    #[serde(default)]
    pub wardrobe: WardrobeManifest,
    /// Declarative care needs (`[[needs]]`).
    #[serde(default)]
    pub needs: Vec<NeedSpec>,
    /// Named action groups (`[[action_groups]]`).
    #[serde(default)]
    pub action_groups: Vec<ActionGroupSpec>,
    /// Declarative care actions (`[[actions]]`).
    #[serde(default)]
    pub actions: Vec<ActionSpec>,
    /// Gameplay hooks mapping toys, Pomodoro, and gestures to custom needs (`[hooks]`).
    #[serde(default)]
    pub hooks: CharacterHooks,
    /// Declarative sound mappings (`[sounds]`).
    #[serde(default)]
    pub sounds: SoundsManifest,
    /// Declarative mini-games (`[[minigames]]`).
    #[serde(default)]
    pub minigames: Vec<MinigameSpec>,
}

impl CharacterManifest {
    pub fn from_toml_str(src: &str) -> Result<Self, AssetError> {
        let manifest: Self = toml::from_str(src)?;
        if manifest.character.schema_version != CURRENT_CHARACTER_SCHEMA_VERSION {
            return Err(AssetError::UnsupportedSchemaVersion {
                found: manifest.character.schema_version,
                expected: CURRENT_CHARACTER_SCHEMA_VERSION,
            });
        }
        Ok(manifest)
    }

    pub fn load_from_dir(dir: &Path) -> Result<Self, AssetError> {
        let content = std::fs::read_to_string(dir.join("character.toml"))?;
        Self::from_toml_str(&content)
    }

    /// Returns the declarative `CareSchema` defined in this character's manifest.
    pub fn resolved_care_schema(&self) -> CareSchema {
        CareSchema {
            needs: self.needs.clone(),
            action_groups: self.action_groups.clone(),
            actions: self.actions.clone(),
            hooks: self.hooks.clone(),
            minigames: self.minigames.clone(),
        }
    }

    /// Validates the character's resolved `CareSchema` and returns any warning messages.
    pub fn validate_care_schema(&self) -> Vec<String> {
        self.resolved_care_schema().validate()
    }

    pub fn builtin_catboy() -> Self {
        builtin::builtin_catboy_manifest()
    }

    pub fn builtin_kitten() -> Self {
        builtin::builtin_kitten_manifest()
    }

    pub fn base_size(&self) -> (u32, u32) {
        (
            self.character.base_width.max(16),
            self.character.base_height.max(16),
        )
    }

    pub fn effective_hitboxes(&self) -> CharacterHitboxes {
        let (w, h) = self.base_size();
        let defaults = CharacterHitboxes::default_for_size(w, h);
        match self.hitboxes {
            Some(partial) => CharacterHitboxes {
                head: partial.head.unwrap_or(defaults.head),
                body: partial.body.unwrap_or(defaults.body),
            },
            None => defaults,
        }
    }

    /// Head hitbox normalized to `0.0..=1.0` fractions `[x_min, y_min, x_max, y_max]`.
    pub fn normalized_head_hitbox(&self) -> [f32; 4] {
        let (w, h) = self.base_size();
        let head = self.effective_hitboxes().head;
        let wf = w as f32;
        let hf = h as f32;
        let x0 = (head.x as f32 / wf).clamp(0.0, 1.0);
        let y0 = (head.y as f32 / hf).clamp(0.0, 1.0);
        let x1 = ((head.x + head.width) as f32 / wf).clamp(x0, 1.0);
        let y1 = ((head.y + head.height) as f32 / hf).clamp(y0, 1.0);
        [x0, y0, x1, y1]
    }

    pub fn effective_anchors(&self) -> CharacterAnchors {
        let (w, h) = self.base_size();
        let defaults = CharacterAnchors::default_for_size(w, h);
        match self.anchors {
            Some(partial) => CharacterAnchors {
                bubble_x: partial.bubble_x.unwrap_or(defaults.bubble_x),
                bubble_y: partial.bubble_y.unwrap_or(defaults.bubble_y),
                perch_foot_offset: partial
                    .perch_foot_offset
                    .unwrap_or(defaults.perch_foot_offset),
            },
            None => defaults,
        }
    }
}
