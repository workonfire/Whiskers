use std::collections::{BTreeMap, HashMap};
use std::path::Path;

use serde::{Deserialize, Serialize};
use whiskers_core::LocalizedText;

use super::CharacterManifest;
use crate::AssetError;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct SkinMeta {
    pub id: String,
    pub name: LocalizedText,
    #[serde(default)]
    pub author: String,
    #[serde(default)]
    pub version: String,
}

/// Localized display name for synthesized default skins (characters without explicit skin manifests).
pub fn default_skin_localized_name() -> LocalizedText {
    LocalizedText::Map(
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
        .collect(),
    )
}

impl SkinMeta {
    pub fn display_name(&self, lang_code: &str) -> &str {
        self.name.resolve_code(lang_code)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct SkinManifest {
    pub skin: SkinMeta,
    #[serde(default)]
    pub palette: SkinPalette,
    #[serde(default)]
    pub animations: HashMap<String, AnimationSpec>,
    /// Optional per-skin overrides for `[wardrobe.color_groups]` source hexes.
    #[serde(default)]
    pub color_groups: BTreeMap<String, Vec<String>>,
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

/// Accent RGBA colors used for placeholder silhouettes and subtle desktop overlays.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(default)]
pub struct SkinPalette {
    pub outline: [u8; 4],
    pub skin: [u8; 4],
    pub hoodie: [u8; 4],
}

impl Default for SkinPalette {
    fn default() -> Self {
        Self {
            outline: [44, 34, 66, 255],
            skin: [255, 232, 214, 255],
            hoodie: [130, 114, 216, 255],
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
