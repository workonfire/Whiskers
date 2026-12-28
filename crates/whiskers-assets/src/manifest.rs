use std::collections::{BTreeMap, HashMap};
use std::path::Path;

use serde::{Deserialize, Serialize};
use whiskers_core::{
    ActionGroupSpec, ActionSpec, CURRENT_CHARACTER_SCHEMA_VERSION, CareSchema, CharacterHooks,
    Facing, Language, MinigameSpec, NeedSpec, ShopCategory, ShopItemInfo, ShopTier, TextKey,
    resolve_localized_name, tr,
};

use crate::{AssetError, builtin};

pub const DEFAULT_CHARACTER_ID: &str = "catboy";
pub const DEFAULT_SKIN_ID: &str = "default";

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
    pub name: String,
    #[serde(default)]
    pub name_pl: Option<String>,
    #[serde(default)]
    pub name_en: Option<String>,
    #[serde(default)]
    pub names: BTreeMap<String, String>,
    /// Logical category slug used to group characters in selectors (e.g. `"cats"`, `"linux_distros"`).
    #[serde(default)]
    pub category: Option<String>,
    /// Optional custom Polish display label for third-party categories.
    #[serde(default)]
    pub category_pl: Option<String>,
    /// Optional custom English display label for third-party categories.
    #[serde(default)]
    pub category_en: Option<String>,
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

/// Resolves a localized display title for a character category slug + optional explicit overrides.
pub fn resolve_category_display_name(
    category_id: &str,
    category_pl: Option<&str>,
    category_en: Option<&str>,
    lang_code: &str,
) -> String {
    let explicit = match lang_code {
        "pl" => category_pl.or(category_en),
        "en" => category_en.or(category_pl),
        _ => category_en.or(category_pl),
    };
    if let Some(label) = explicit.map(str::trim).filter(|s| !s.is_empty()) {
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
        resolve_localized_name(
            lang_code,
            &self.name,
            self.name_en.as_deref(),
            self.name_pl.as_deref(),
            &self.names,
        )
    }

    pub fn category_id(&self) -> &str {
        self.category
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .unwrap_or(DEFAULT_CHARACTER_CATEGORY)
    }

    pub fn display_category(&self, lang_code: &str) -> String {
        resolve_category_display_name(
            self.category_id(),
            self.category_pl.as_deref(),
            self.category_en.as_deref(),
            lang_code,
        )
    }
}

/// How a wardrobe outfit sprite is composited onto a character.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum OutfitMode {
    /// Transparent clothing layer composited cleanly on top of the active skin sprite.
    #[default]
    Overlay,
    /// Full replacement character sprite (applying the skin's `outfit_remap` if defined).
    Replace,
}

/// Per-animation `(ox, oy)` pixel offsets for an accessory anchor (`head`, `neck`, etc.).
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct WardrobeAnchorSpec {
    #[serde(default)]
    pub hidden: Vec<String>,
    #[serde(default)]
    pub offsets: HashMap<String, Vec<[i32; 2]>>,
}

impl WardrobeAnchorSpec {
    pub fn offset_for(&self, anim: &str, frame_idx: u32) -> Option<(i32, i32)> {
        if self.hidden.iter().any(|h| h == anim) {
            return None;
        }
        let Some(frames) = self.offsets.get(anim) else {
            return Some((0, 0));
        };
        if frames.is_empty() {
            return Some((0, 0));
        }
        let pair = frames[(frame_idx as usize) % frames.len()];
        Some((pair[0], pair[1]))
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct WardrobeOutfitSpec {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub name_pl: Option<String>,
    #[serde(default)]
    pub name_en: Option<String>,
    #[serde(default)]
    pub names: BTreeMap<String, String>,
    #[serde(default)]
    pub price: u32,
    #[serde(default)]
    pub tier: Option<ShopTier>,
    #[serde(default)]
    pub mode: OutfitMode,
    #[serde(default)]
    pub dir: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct WardrobeAccessorySpec {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub name_pl: Option<String>,
    #[serde(default)]
    pub name_en: Option<String>,
    #[serde(default)]
    pub names: BTreeMap<String, String>,
    #[serde(default)]
    pub price: u32,
    #[serde(default)]
    pub tier: Option<ShopTier>,
    #[serde(default)]
    pub anchor: Option<String>,
    #[serde(default)]
    pub hidden_animations: Vec<String>,
    #[serde(default)]
    pub sprite: Option<String>,
    /// Optional per-animation sprite overrides (e.g. `walk = "wardrobe/accessories/glasses_side.svg"`).
    #[serde(default)]
    pub animation_sprites: HashMap<String, String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct WardrobeColorSpec {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub name_pl: Option<String>,
    #[serde(default)]
    pub name_en: Option<String>,
    #[serde(default)]
    pub names: BTreeMap<String, String>,
    #[serde(default)]
    pub price: u32,
    #[serde(default)]
    pub tier: Option<ShopTier>,
    #[serde(default)]
    pub remap: HashMap<String, String>,
}

/// Complete data-driven wardrobe definition embedded inside `character.toml`.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct WardrobeManifest {
    #[serde(default)]
    pub anchors: HashMap<String, WardrobeAnchorSpec>,
    #[serde(default)]
    pub outfits: Vec<WardrobeOutfitSpec>,
    #[serde(default)]
    pub accessories: Vec<WardrobeAccessorySpec>,
    #[serde(default)]
    pub colors: Vec<WardrobeColorSpec>,
}

impl WardrobeManifest {
    pub fn is_empty(&self) -> bool {
        self.outfits.is_empty() && self.accessories.is_empty() && self.colors.is_empty()
    }

    pub fn shop_catalog(&self) -> Vec<ShopItemInfo> {
        let mut out =
            Vec::with_capacity(self.outfits.len() + self.accessories.len() + self.colors.len());
        for o in &self.outfits {
            out.push(ShopItemInfo {
                id: o.id.clone(),
                category: ShopCategory::Outfit,
                name: o.name.clone(),
                name_pl: o.name_pl.clone(),
                name_en: o.name_en.clone(),
                names: o.names.clone(),
                price: o.price,
                tier: o.tier,
            });
        }
        for a in &self.accessories {
            out.push(ShopItemInfo {
                id: a.id.clone(),
                category: ShopCategory::Accessory,
                name: a.name.clone(),
                name_pl: a.name_pl.clone(),
                name_en: a.name_en.clone(),
                names: a.names.clone(),
                price: a.price,
                tier: a.tier,
            });
        }
        for c in &self.colors {
            out.push(ShopItemInfo {
                id: c.id.clone(),
                category: ShopCategory::Color,
                name: c.name.clone(),
                name_pl: c.name_pl.clone(),
                name_en: c.name_en.clone(),
                names: c.names.clone(),
                price: c.price,
                tier: c.tier,
            });
        }
        out
    }

    pub fn find_outfit(&self, id: &str) -> Option<&WardrobeOutfitSpec> {
        self.outfits.iter().find(|o| o.id == id)
    }

    pub fn find_accessory(&self, id: &str) -> Option<&WardrobeAccessorySpec> {
        self.accessories.iter().find(|a| a.id == id)
    }

    pub fn find_color(&self, id: &str) -> Option<&WardrobeColorSpec> {
        self.colors.iter().find(|c| c.id == id)
    }

    pub fn outfit_tier(&self, id: &str) -> ShopTier {
        self.find_outfit(id)
            .map(|o| o.tier.unwrap_or_else(|| ShopTier::from_price(o.price)))
            .unwrap_or(ShopTier::Default)
    }

    pub fn accessory_tier(&self, id: &str) -> ShopTier {
        self.find_accessory(id)
            .map(|a| a.tier.unwrap_or_else(|| ShopTier::from_price(a.price)))
            .unwrap_or(ShopTier::Default)
    }

    pub fn color_tier(&self, id: &str) -> ShopTier {
        self.find_color(id)
            .map(|c| c.tier.unwrap_or_else(|| ShopTier::from_price(c.price)))
            .unwrap_or(ShopTier::Default)
    }
}

/// Parses `"#RRGGBB"` -> `[r, g, b]`.
pub fn parse_hex_rgb(hex: &str) -> Option<[u8; 3]> {
    let s = hex.trim().strip_prefix('#').unwrap_or(hex.trim());
    if s.len() != 6 {
        return None;
    }
    let r = u8::from_str_radix(&s[0..2], 16).ok()?;
    let g = u8::from_str_radix(&s[2..4], 16).ok()?;
    let b = u8::from_str_radix(&s[4..6], 16).ok()?;
    Some([r, g, b])
}

/// Converts a TOML hex color remap map into `(from_rgb, to_rgb)` pairs.
pub fn parse_hex_remap_table(map: &HashMap<String, String>) -> Vec<([u8; 3], [u8; 3])> {
    map.iter()
        .filter_map(|(k, v)| Some((parse_hex_rgb(k)?, parse_hex_rgb(v)?)))
        .collect()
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

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct SkinMeta {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub name_pl: Option<String>,
    #[serde(default)]
    pub name_en: Option<String>,
    #[serde(default)]
    pub names: BTreeMap<String, String>,
    #[serde(default)]
    pub author: String,
    #[serde(default)]
    pub version: String,
}

/// Localized display names for synthesized default skins (characters without explicit skin manifests).
pub fn default_skin_localized_names() -> BTreeMap<String, String> {
    [
        ("en", "Default"),
        ("pl", "Domyślna"),
        ("de", "Standard"),
        ("es", "Predeterminado"),
        ("fr", "Par défaut"),
        ("it", "Predefinita"),
        ("ja", "デフォルト"),
        ("ru", "По умолчанию"),
        ("zh_CN", "默认"),
    ]
    .into_iter()
    .map(|(k, v)| (k.to_string(), v.to_string()))
    .collect()
}

impl SkinMeta {
    pub fn display_name(&self, lang_code: &str) -> &str {
        resolve_localized_name(
            lang_code,
            &self.name,
            self.name_en.as_deref(),
            self.name_pl.as_deref(),
            &self.names,
        )
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct SkinManifest {
    pub skin: SkinMeta,
    #[serde(default)]
    pub palette: SkinPalette,
    #[serde(default)]
    pub animations: HashMap<String, AnimationSpec>,
    /// Optional hex color remap applied when wearing shared `replace`-mode outfits on this skin.
    #[serde(default)]
    pub outfit_remap: HashMap<String, String>,
}

impl SkinManifest {
    pub fn from_toml_str(src: &str) -> Result<Self, AssetError> {
        Ok(toml::from_str(src)?)
    }

    pub fn load_from_dir(dir: &Path) -> Result<Self, AssetError> {
        let content = std::fs::read_to_string(dir.join("manifest.toml"))?;
        Self::from_toml_str(&content)
    }

    /// Inherits any character-level animations that this skin did not explicitly override.
    pub(crate) fn inherit_animations(&mut self, character: &CharacterManifest) {
        for (anim_name, spec) in &character.animations {
            self.animations
                .entry(anim_name.clone())
                .or_insert_with(|| spec.clone());
        }
    }
}

/// Customizable RGBA color palette for procedural skins and recolors.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(default)]
pub struct SkinPalette {
    pub outline: [u8; 4],
    pub hair_main: [u8; 4],
    pub hair_shade: [u8; 4],
    pub ear_inner: [u8; 4],
    pub skin: [u8; 4],
    pub hoodie: [u8; 4],
    pub hoodie_accent: [u8; 4],
    pub shorts: [u8; 4],
    pub eye_iris: [u8; 4],
    pub eye_dark: [u8; 4],
}

impl Default for SkinPalette {
    fn default() -> Self {
        Self {
            outline: [44, 34, 66, 255],
            hair_main: [232, 228, 248, 255],
            hair_shade: [198, 192, 228, 255],
            ear_inner: [255, 174, 200, 255],
            skin: [255, 232, 214, 255],
            hoodie: [130, 114, 216, 255],
            hoodie_accent: [168, 156, 240, 255],
            shorts: [62, 54, 96, 255],
            eye_iris: [98, 176, 245, 255],
            eye_dark: [34, 46, 84, 255],
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct AnimationSpec {
    pub frames: u32,
    pub fps: f32,
    #[serde(default = "default_looping")]
    pub looping: bool,
    /// Optional relative path to a horizontal PNG sprite-sheet inside the skin or character directory.
    #[serde(default)]
    pub sprite_sheet: Option<String>,
    #[serde(default)]
    pub frame_width: Option<u32>,
    #[serde(default)]
    pub frame_height: Option<u32>,
}

fn default_looping() -> bool {
    true
}
