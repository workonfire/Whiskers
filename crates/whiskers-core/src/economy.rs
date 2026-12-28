use std::collections::{BTreeMap, HashMap};

use serde::{Deserialize, Serialize};

use crate::care_schema::resolve_localized_name;
use crate::i18n::Language;

pub const STARTER_COINS: u32 = 50;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ShopCategory {
    Outfit,
    Accessory,
    Color,
}

/// Rarity / prestige tier for wardrobe shop items, ordered from default up to Shiny prestige.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ShopTier {
    Default,
    Common,
    Rare,
    Epic,
    Rainbow,
    Shiny,
}

impl ShopTier {
    /// Derives the default tier from an item's Fish Coin price when no explicit tier is set.
    pub fn from_price(price: u32) -> Self {
        match price {
            0 => Self::Default,
            1..=250 => Self::Common,
            251..=499 => Self::Rare,
            500..=799 => Self::Epic,
            800..=1499 => Self::Rainbow,
            _ => Self::Shiny,
        }
    }

    pub fn is_rainbow(self) -> bool {
        matches!(self, Self::Rainbow)
    }

    pub fn is_shiny(self) -> bool {
        matches!(self, Self::Shiny)
    }

    pub fn is_animated(self) -> bool {
        self.is_rainbow() || self.is_shiny()
    }
}

/// Data-driven wardrobe/shop item definition loaded from the active character's manifest.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ShopItemInfo {
    pub id: String,
    pub category: ShopCategory,
    pub name: String,
    #[serde(default)]
    pub name_pl: Option<String>,
    #[serde(default)]
    pub name_en: Option<String>,
    #[serde(default)]
    pub names: BTreeMap<String, String>,
    pub price: u32,
    #[serde(default)]
    pub tier: Option<ShopTier>,
}

impl ShopItemInfo {
    pub fn display_name(&self, lang: Language) -> &str {
        resolve_localized_name(
            lang.code(),
            &self.name,
            self.name_en.as_deref(),
            self.name_pl.as_deref(),
            &self.names,
        )
    }

    pub fn effective_tier(&self) -> ShopTier {
        self.tier.unwrap_or_else(|| ShopTier::from_price(self.price))
    }
}

/// Active equipped wardrobe item IDs for a single character.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct CharacterLoadout {
    pub outfit: String,
    pub accessory: String,
    pub color: String,
}

/// Shared wallet (`fish_coins`) + per-character owned items and equipped loadouts.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct EconomyState {
    pub fish_coins: u32,
    /// Owned item keys scoped by character: `"{character_id}:{category}:{item_id}"`.
    pub owned_items: Vec<String>,
    /// Equipped loadout stored independently per character ID.
    pub loadouts: HashMap<String, CharacterLoadout>,
}

impl Default for EconomyState {
    fn default() -> Self {
        Self {
            fish_coins: STARTER_COINS,
            owned_items: Vec::new(),
            loadouts: HashMap::new(),
        }
    }
}

impl EconomyState {
    pub fn scoped_key(character_id: &str, category: ShopCategory, item_id: &str) -> String {
        let cat = match category {
            ShopCategory::Outfit => "outfit",
            ShopCategory::Accessory => "accessory",
            ShopCategory::Color => "color",
        };
        format!("{character_id}:{cat}:{item_id}")
    }

    /// Ensures the character's active loadout points to valid defaults from `catalog`.
    /// When `catalog` is empty (e.g. before character assets are loaded or for characters
    /// without a wardrobe), existing saved loadouts are left untouched.
    pub fn ensure_defaults_for(&mut self, character_id: &str, catalog: &[ShopItemInfo]) {
        if catalog.is_empty() {
            return;
        }
        let loadout = self.loadouts.entry(character_id.to_string()).or_default();

        for category in [ShopCategory::Outfit, ShopCategory::Accessory, ShopCategory::Color] {
            let has_category = catalog.iter().any(|it| it.category == category);
            if !has_category {
                continue;
            }
            let slot = match category {
                ShopCategory::Outfit => &mut loadout.outfit,
                ShopCategory::Accessory => &mut loadout.accessory,
                ShopCategory::Color => &mut loadout.color,
            };
            let valid = !slot.is_empty()
                && catalog
                    .iter()
                    .any(|it| it.category == category && it.id == *slot);
            if !valid {
                if let Some(def) = catalog
                    .iter()
                    .find(|it| it.category == category && it.price == 0)
                    .or_else(|| catalog.iter().find(|it| it.category == category))
                {
                    *slot = def.id.clone();
                }
            }
        }
    }

    pub fn loadout(&self, character_id: &str) -> CharacterLoadout {
        self.loadouts.get(character_id).cloned().unwrap_or_default()
    }

    pub fn earn(&mut self, amount: u32) {
        self.fish_coins = self.fish_coins.saturating_add(amount);
    }

    pub fn owns(&self, character_id: &str, item: &ShopItemInfo) -> bool {
        if item.price == 0 {
            return true;
        }
        let key = Self::scoped_key(character_id, item.category, &item.id);
        self.owned_items.iter().any(|k| k == &key)
    }

    pub fn is_equipped(&self, character_id: &str, item: &ShopItemInfo) -> bool {
        let Some(loadout) = self.loadouts.get(character_id) else {
            return false;
        };
        match item.category {
            ShopCategory::Outfit => loadout.outfit == item.id,
            ShopCategory::Accessory => loadout.accessory == item.id,
            ShopCategory::Color => loadout.color == item.id,
        }
    }

    /// Purchases (if needed and affordable) and equips `item` for `character_id`.
    pub fn buy_and_equip(
        &mut self,
        character_id: &str,
        item: &ShopItemInfo,
    ) -> Result<(), &'static str> {
        if !self.owns(character_id, item) {
            if self.fish_coins < item.price {
                return Err("not enough fish coins");
            }
            self.fish_coins -= item.price;
            self.owned_items
                .push(Self::scoped_key(character_id, item.category, &item.id));
        }
        self.apply_equip(character_id, item);
        Ok(())
    }

    /// Equips an already-owned item for `character_id`.
    pub fn equip(&mut self, character_id: &str, item: &ShopItemInfo) -> Result<(), &'static str> {
        if !self.owns(character_id, item) {
            return Err("item not owned");
        }
        self.apply_equip(character_id, item);
        Ok(())
    }

    fn apply_equip(&mut self, character_id: &str, item: &ShopItemInfo) {
        let loadout = self.loadouts.entry(character_id.to_string()).or_default();
        match item.category {
            ShopCategory::Outfit => loadout.outfit = item.id.clone(),
            ShopCategory::Accessory => loadout.accessory = item.id.clone(),
            ShopCategory::Color => loadout.color = item.id.clone(),
        }
    }
}

#[cfg(test)]
mod tests;
