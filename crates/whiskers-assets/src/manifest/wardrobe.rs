use std::collections::{BTreeMap, HashMap};

use serde::{Deserialize, Serialize};
use whiskers_core::{LocalizedText, ShopCategory, ShopItemInfo, ShopTier};

/// Parses `"#RRGGBB"` -> `[r, g, b]`.
pub use whiskers_core::parse_hex_color_rgb as parse_hex_rgb;

/// Converts a TOML hex color remap map into `(from_rgb, to_rgb)` pairs.
pub fn parse_hex_remap_table(map: &HashMap<String, String>) -> Vec<([u8; 3], [u8; 3])> {
    map.iter()
        .filter_map(|(k, v)| Some((parse_hex_rgb(k)?, parse_hex_rgb(v)?)))
        .collect()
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
    pub name: LocalizedText,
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
    pub name: LocalizedText,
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

/// Target color specification for a named `[wardrobe.color_groups]` entry.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum ColorGroupTarget {
    /// Flat replacement: every source color in the group maps to this single `#RRGGBB` color.
    Flat(String),
    /// Exact 1-to-1 ramp replacement: must match the length of the group's source color list.
    Ramp(Vec<String>),
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct WardrobeColorSpec {
    pub id: String,
    pub name: LocalizedText,
    #[serde(default)]
    pub price: u32,
    #[serde(default)]
    pub tier: Option<ShopTier>,
    /// Named color-group targets referencing `[wardrobe.color_groups]`.
    #[serde(default)]
    pub palette: BTreeMap<String, ColorGroupTarget>,
    /// Optional raw hex-to-hex remap overrides (`"#SRC" = "#DST"`).
    #[serde(default)]
    pub remap: HashMap<String, String>,
}

/// Complete data-driven wardrobe definition embedded inside `character.toml`.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct WardrobeManifest {
    #[serde(default)]
    pub anchors: HashMap<String, WardrobeAnchorSpec>,
    /// Named source color groups/ramps in the character's default skin (e.g. `hair = ["#...", ...]`).
    #[serde(default)]
    pub color_groups: BTreeMap<String, Vec<String>>,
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
        let push_item = |out: &mut Vec<ShopItemInfo>,
                         id: &str,
                         category: ShopCategory,
                         name: &LocalizedText,
                         price: u32,
                         tier: Option<ShopTier>| {
            out.push(ShopItemInfo {
                id: id.to_string(),
                category,
                name: name.clone(),
                price,
                tier,
            });
        };
        for o in &self.outfits {
            push_item(&mut out, &o.id, ShopCategory::Outfit, &o.name, o.price, o.tier);
        }
        for a in &self.accessories {
            push_item(
                &mut out,
                &a.id,
                ShopCategory::Accessory,
                &a.name,
                a.price,
                a.tier,
            );
        }
        for c in &self.colors {
            push_item(&mut out, &c.id, ShopCategory::Color, &c.name, c.price, c.tier);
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
            .map(|o| resolve_item_tier(o.tier, o.price))
            .unwrap_or(ShopTier::Default)
    }

    pub fn accessory_tier(&self, id: &str) -> ShopTier {
        self.find_accessory(id)
            .map(|a| resolve_item_tier(a.tier, a.price))
            .unwrap_or(ShopTier::Default)
    }

    pub fn color_tier(&self, id: &str) -> ShopTier {
        self.find_color(id)
            .map(|c| resolve_item_tier(c.tier, c.price))
            .unwrap_or(ShopTier::Default)
    }

    /// Validates `[wardrobe.color_groups]`, `[wardrobe.colors.palette]`, and `[wardrobe.colors.remap]`,
    /// returning human-readable warning messages for any invalid hex, unknown group, or length mismatch.
    pub fn validate_colors(&self) -> Vec<String> {
        let mut warnings = Vec::new();
        for (group, hexes) in &self.color_groups {
            if hexes.is_empty() {
                warnings.push(format!("color group '{group}' is empty"));
            }
            for hex in hexes {
                if parse_hex_rgb(hex).is_none() {
                    warnings.push(format!("color group '{group}' has invalid hex '{hex}'"));
                }
            }
        }
        for color in &self.colors {
            for (group, target) in &color.palette {
                let Some(src_hexes) = self.color_groups.get(group) else {
                    warnings.push(format!(
                        "color '{}' references unknown color group '{group}'",
                        color.id
                    ));
                    continue;
                };
                match target {
                    ColorGroupTarget::Flat(hex) => {
                        if parse_hex_rgb(hex).is_none() {
                            warnings.push(format!(
                                "color '{}' group '{group}' has invalid hex '{hex}'",
                                color.id
                            ));
                        }
                    }
                    ColorGroupTarget::Ramp(dst_hexes) => {
                        if dst_hexes.len() != src_hexes.len() {
                            warnings.push(format!(
                                "color '{}' group '{group}' ramp length {} does not match source group length {}",
                                color.id,
                                dst_hexes.len(),
                                src_hexes.len()
                            ));
                        }
                        for hex in dst_hexes {
                            if parse_hex_rgb(hex).is_none() {
                                warnings.push(format!(
                                    "color '{}' group '{group}' has invalid hex '{hex}'",
                                    color.id
                                ));
                            }
                        }
                    }
                }
            }
            for (src, dst) in &color.remap {
                if parse_hex_rgb(src).is_none() {
                    warnings.push(format!(
                        "color '{}' remap has invalid source hex '{src}'",
                        color.id
                    ));
                }
                if parse_hex_rgb(dst).is_none() {
                    warnings.push(format!(
                        "color '{}' remap has invalid target hex '{dst}'",
                        color.id
                    ));
                }
            }
        }
        warnings
    }
}

fn resolve_item_tier(tier: Option<ShopTier>, price: u32) -> ShopTier {
    tier.unwrap_or_else(|| ShopTier::from_price(price))
}
