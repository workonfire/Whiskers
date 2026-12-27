use std::collections::HashMap;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use whiskers_core::{CareSchema, ShopItemInfo};

use crate::{
    AnimationSpec, AssetError, CharacterIcons, CharacterManifest, DEFAULT_CHARACTER_CATEGORY,
    DEFAULT_SKIN_ID, RenderMode, SkinManifest, SkinMeta, SpriteSheet, builtin,
    resolve_category_display_name,
};

/// A loaded skin belonging to a character, with optional decoded PNG/SVG sprite-sheets.
#[derive(Debug, Clone)]
pub struct LoadedSkin {
    pub manifest: SkinManifest,
    pub root_dir: Option<PathBuf>,
    pub sheets: HashMap<String, SpriteSheet>,
}

impl LoadedSkin {
    pub fn from_manifest_only(manifest: SkinManifest) -> Self {
        Self {
            manifest,
            root_dir: None,
            sheets: HashMap::new(),
        }
    }

    pub fn load_from_dir(
        skin_dir: &Path,
        char_manifest: &CharacterManifest,
        char_dir: Option<&Path>,
    ) -> Result<Self, AssetError> {
        let mut manifest = SkinManifest::load_from_dir(skin_dir)?;
        manifest.inherit_animations(char_manifest);
        let sheets = decode_animation_sheets(
            &manifest.animations,
            char_manifest.base_size(),
            Some(skin_dir),
            char_dir,
        );
        Ok(Self {
            manifest,
            root_dir: Some(skin_dir.to_path_buf()),
            sheets,
        })
    }

    pub fn synthesized_default(
        char_manifest: &CharacterManifest,
        char_dir: Option<&Path>,
    ) -> Self {
        let manifest = SkinManifest {
            skin: SkinMeta {
                id: char_manifest.character.default_skin.clone(),
                name: "Default".to_string(),
                name_pl: Some("Domyślna".to_string()),
                name_en: Some("Default".to_string()),
                author: char_manifest.character.author.clone(),
                version: char_manifest.character.version.clone(),
            },
            palette: char_manifest.palette,
            animations: char_manifest.animations.clone(),
            outfit_remap: HashMap::new(),
        };
        let sheets = decode_animation_sheets(
            &manifest.animations,
            char_manifest.base_size(),
            None,
            char_dir,
        );
        Self {
            manifest,
            root_dir: char_dir.map(|p| p.to_path_buf()),
            sheets,
        }
    }

    pub fn summary(&self) -> SkinSummary {
        SkinSummary {
            id: self.manifest.skin.id.clone(),
            name: self.manifest.skin.name.clone(),
            name_pl: self.manifest.skin.name_pl.clone(),
            name_en: self.manifest.skin.name_en.clone(),
            author: self.manifest.skin.author.clone(),
            has_sprites: !self.sheets.is_empty(),
        }
    }
}

fn decode_animation_sheets(
    animations: &HashMap<String, AnimationSpec>,
    base_size: (u32, u32),
    skin_dir: Option<&Path>,
    char_dir: Option<&Path>,
) -> HashMap<String, SpriteSheet> {
    let mut sheets = HashMap::new();
    for (anim_name, spec) in animations {
        let Some(sheet_rel) = &spec.sprite_sheet else {
            continue;
        };
        let candidate = skin_dir
            .map(|d| d.join(sheet_rel))
            .filter(|p| p.exists())
            .or_else(|| char_dir.map(|d| d.join(sheet_rel)).filter(|p| p.exists()));
        let Some(sheet_path) = candidate else {
            continue;
        };
        let fw = spec.frame_width.unwrap_or(base_size.0);
        let fh = spec.frame_height.unwrap_or(base_size.1);
        if let Ok(sheet) = SpriteSheet::load_path(&sheet_path, fw, fh, spec.frames) {
            sheets.insert(anim_name.clone(), sheet);
        }
    }
    sheets
}

/// Optional pixel-art wardrobe sprite-sheets bundled by a character pack (`wardrobe/outfits/` & `wardrobe/accessories/`).
#[derive(Debug, Clone, Default)]
pub struct WardrobeSprites {
    /// `outfit_key` (`sweater`, `pajamas`, `apron`, `cape`) -> (`anim_name` -> `SpriteSheet`)
    pub outfits: HashMap<String, HashMap<String, SpriteSheet>>,
    /// `accessory_key` (`bell`, `glasses`, `ribbon`, `headphones`) -> 1-frame overlay `SpriteSheet`
    pub accessories: HashMap<String, SpriteSheet>,
    /// Optional per-animation accessory sprite overrides: `accessory_key` -> (`anim_name` -> `SpriteSheet`).
    pub accessory_animation_sprites: HashMap<String, HashMap<String, SpriteSheet>>,
}

impl WardrobeSprites {
    /// Resolves the accessory sprite sheet for `accessory_id`, preferring an animation-specific override if present.
    pub fn resolve_accessory(&self, accessory_id: &str, anim_name: &str) -> Option<&SpriteSheet> {
        self.accessory_animation_sprites
            .get(accessory_id)
            .and_then(|per_anim| per_anim.get(anim_name))
            .or_else(|| self.accessories.get(accessory_id))
    }

    pub fn load_from_dir(char_dir: &Path, manifest: &CharacterManifest) -> Self {
        let mut outfits = HashMap::new();

        // 1. Load declared outfits from `character.toml` (`[[wardrobe.outfits]]`).
        for spec in &manifest.wardrobe.outfits {
            let Some(rel_dir) = &spec.dir else {
                continue;
            };
            let outfit_dir = char_dir.join(rel_dir);
            if !outfit_dir.is_dir() {
                continue;
            }
            let anim_map = load_outfit_dir_sheets(&outfit_dir, manifest);
            if !anim_map.is_empty() {
                outfits.insert(spec.id.clone(), anim_map);
            }
        }

        // 2. Also scan `wardrobe/outfits/<id>/` for any convention-based directories not explicitly mapped.
        let outfits_dir = char_dir.join("wardrobe/outfits");
        if let Ok(entries) = std::fs::read_dir(&outfits_dir) {
            for entry in entries.flatten() {
                let outfit_dir = entry.path();
                if !outfit_dir.is_dir() {
                    continue;
                }
                let Some(outfit_key) = outfit_dir.file_name().and_then(|s| s.to_str()) else {
                    continue;
                };
                if outfits.contains_key(outfit_key) {
                    continue;
                }
                let anim_map = load_outfit_dir_sheets(&outfit_dir, manifest);
                if !anim_map.is_empty() {
                    outfits.insert(outfit_key.to_string(), anim_map);
                }
            }
        }

        let mut accessories = HashMap::new();
        let default_fw = manifest
            .animations
            .get("idle")
            .and_then(|a| a.frame_width)
            .unwrap_or(manifest.base_size().0);
        let default_fh = manifest
            .animations
            .get("idle")
            .and_then(|a| a.frame_height)
            .unwrap_or(manifest.base_size().1);

        // 1. Load declared accessories from `character.toml` (`[[wardrobe.accessories]]`).
        let mut accessory_animation_sprites: HashMap<String, HashMap<String, SpriteSheet>> =
            HashMap::new();
        for spec in &manifest.wardrobe.accessories {
            if let Some(rel_sprite) = &spec.sprite {
                let path = char_dir.join(rel_sprite);
                if path.exists() {
                    if let Ok(sheet) = SpriteSheet::load_path(&path, default_fw, default_fh, 1) {
                        accessories.insert(spec.id.clone(), sheet);
                    }
                }
            }
            if !spec.animation_sprites.is_empty() {
                let mut per_anim = HashMap::new();
                for (anim_name, rel_path) in &spec.animation_sprites {
                    let path = char_dir.join(rel_path);
                    if path.exists() {
                        if let Ok(sheet) = SpriteSheet::load_path(&path, default_fw, default_fh, 1)
                        {
                            per_anim.insert(anim_name.clone(), sheet);
                        }
                    }
                }
                if !per_anim.is_empty() {
                    accessory_animation_sprites.insert(spec.id.clone(), per_anim);
                }
            }
        }

        // 2. Also scan `wardrobe/accessories/` for convention-based sprites.
        let acc_dir = char_dir.join("wardrobe/accessories");
        if let Ok(entries) = std::fs::read_dir(&acc_dir) {
            for entry in entries.flatten() {
                let path = entry.path();
                let ext = path.extension().and_then(|e| e.to_str()).unwrap_or("");
                if !ext.eq_ignore_ascii_case("svg") && !ext.eq_ignore_ascii_case("png") {
                    continue;
                }
                let Some(stem) = path.file_stem().and_then(|s| s.to_str()) else {
                    continue;
                };
                if accessories.contains_key(stem) {
                    continue;
                }
                if let Ok(sheet) = SpriteSheet::load_path(&path, default_fw, default_fh, 1) {
                    if ext.eq_ignore_ascii_case("svg") || !accessories.contains_key(stem) {
                        accessories.insert(stem.to_string(), sheet);
                    }
                }
            }
        }

        Self {
            outfits,
            accessories,
            accessory_animation_sprites,
        }
    }

    pub fn merge_from(&mut self, other: WardrobeSprites) {
        for (k, v) in other.outfits {
            self.outfits.insert(k, v);
        }
        for (k, v) in other.accessories {
            self.accessories.insert(k, v);
        }
        for (acc_id, per_anim) in other.accessory_animation_sprites {
            let entry = self.accessory_animation_sprites.entry(acc_id).or_default();
            for (anim, sheet) in per_anim {
                entry.insert(anim, sheet);
            }
        }
    }
}

fn load_outfit_dir_sheets(
    outfit_dir: &Path,
    manifest: &CharacterManifest,
) -> HashMap<String, SpriteSheet> {
    let mut anim_map = HashMap::new();
    for (anim_name, spec) in &manifest.animations {
        let svg_path = outfit_dir.join(format!("{anim_name}.svg"));
        let png_path = outfit_dir.join(format!("{anim_name}.png"));
        let candidate = if svg_path.exists() {
            Some(svg_path)
        } else if png_path.exists() {
            Some(png_path)
        } else {
            None
        };
        if let Some(sheet_path) = candidate {
            let fw = spec.frame_width.unwrap_or(manifest.base_size().0);
            let fh = spec.frame_height.unwrap_or(manifest.base_size().1);
            if let Ok(sheet) = SpriteSheet::load_path(&sheet_path, fw, fh, spec.frames) {
                anim_map.insert(anim_name.clone(), sheet);
            }
        }
    }
    anim_map
}

/// A loaded character pack containing its manifest and all discovered skins.
#[derive(Debug, Clone)]
pub struct LoadedCharacter {
    pub manifest: CharacterManifest,
    pub root_dir: Option<PathBuf>,
    pub skins: Vec<LoadedSkin>,
    pub wardrobe: WardrobeSprites,
    pub icons: CharacterIcons,
}

impl LoadedCharacter {
    pub fn builtin_catboy() -> Self {
        builtin::builtin_catboy()
    }

    pub fn builtin_kitten() -> Self {
        builtin::builtin_kitten()
    }

    pub fn load_from_dir(dir: &Path) -> Result<Self, AssetError> {
        let manifest = CharacterManifest::load_from_dir(dir)?;
        let mut skins_by_id: HashMap<String, LoadedSkin> = HashMap::new();

        let skins_root = dir.join("skins");
        if let Ok(entries) = std::fs::read_dir(&skins_root) {
            for entry in entries.flatten() {
                let skin_dir = entry.path();
                if skin_dir.is_dir() && skin_dir.join("manifest.toml").exists() {
                    if let Ok(loaded) = LoadedSkin::load_from_dir(&skin_dir, &manifest, Some(dir)) {
                        skins_by_id.insert(loaded.manifest.skin.id.clone(), loaded);
                    }
                }
            }
        }

        if skins_by_id.is_empty()
            || (!manifest.animations.is_empty()
                && !skins_by_id.contains_key(&manifest.character.default_skin))
        {
            let synth = LoadedSkin::synthesized_default(&manifest, Some(dir));
            skins_by_id.insert(synth.manifest.skin.id.clone(), synth);
        }

        let mut skins: Vec<LoadedSkin> = skins_by_id.into_values().collect();
        sort_skins(&mut skins, &manifest.character.default_skin);
        let wardrobe = WardrobeSprites::load_from_dir(dir, &manifest);
        let care_schema = manifest.resolved_care_schema();
        let icons = CharacterIcons::load_from_dir(dir, None, &care_schema);

        Ok(Self {
            manifest,
            root_dir: Some(dir.to_path_buf()),
            skins,
            wardrobe,
            icons,
        })
    }

    pub fn resolve_skin(&self, skin_id: &str) -> LoadedSkin {
        self.skins
            .iter()
            .find(|s| s.manifest.skin.id == skin_id)
            .or_else(|| {
                self.skins
                    .iter()
                    .find(|s| s.manifest.skin.id == self.manifest.character.default_skin)
            })
            .or_else(|| self.skins.first())
            .cloned()
            .unwrap_or_else(|| {
                LoadedSkin::synthesized_default(&self.manifest, self.root_dir.as_deref())
            })
    }

    pub fn summary(&self) -> CharacterSummary {
        CharacterSummary {
            id: self.manifest.character.id.clone(),
            name: self.manifest.character.name.clone(),
            name_pl: self.manifest.character.name_pl.clone(),
            name_en: self.manifest.character.name_en.clone(),
            category: self.manifest.character.category.clone(),
            category_pl: self.manifest.character.category_pl.clone(),
            category_en: self.manifest.character.category_en.clone(),
            author: self.manifest.character.author.clone(),
            default_skin: self.manifest.character.default_skin.clone(),
            render_mode: self.manifest.character.render_mode,
            supports_wardrobe: !self.manifest.wardrobe.is_empty()
                || self.manifest.character.supports_wardrobe,
            skins: self.skins.iter().map(|s| s.summary()).collect(),
            shop_catalog: self.manifest.wardrobe.shop_catalog(),
            care_schema: self.manifest.resolved_care_schema(),
            root_dir: self.root_dir.clone(),
        }
    }
}

/// Active resolved `(Character, Skin)` pair consumed by `whiskers-pet` (renderer, audio, simulation).
#[derive(Debug, Clone)]
pub struct ResolvedCharacter {
    pub manifest: CharacterManifest,
    pub character_root: Option<PathBuf>,
    pub skin: LoadedSkin,
    pub wardrobe: WardrobeSprites,
    pub icons: CharacterIcons,
}

impl ResolvedCharacter {
    pub fn builtin_default() -> Self {
        let catboy = LoadedCharacter::builtin_catboy();
        let skin = catboy.resolve_skin(DEFAULT_SKIN_ID);
        Self {
            manifest: catboy.manifest,
            character_root: catboy.root_dir,
            skin,
            wardrobe: catboy.wardrobe,
            icons: catboy.icons,
        }
    }

    pub fn character_id(&self) -> &str {
        &self.manifest.character.id
    }

    pub fn skin_id(&self) -> &str {
        &self.skin.manifest.skin.id
    }

    pub fn base_size(&self) -> (u32, u32) {
        self.manifest.base_size()
    }

    pub fn shop_catalog(&self) -> Vec<ShopItemInfo> {
        self.manifest.wardrobe.shop_catalog()
    }

    /// Candidate per-skin and per-character root directories ordered by highest priority first.
    pub fn asset_roots(&self) -> Vec<PathBuf> {
        let mut dirs = Vec::new();
        if let Some(skin_root) = &self.skin.root_dir {
            dirs.push(skin_root.clone());
        }
        if let Some(char_root) = &self.character_root
            && !dirs.contains(char_root)
        {
            dirs.push(char_root.clone());
        }
        dirs
    }

    /// Candidate per-skin and per-character `sounds/` directories ordered by highest priority first.
    pub fn sound_dirs(&self) -> Vec<PathBuf> {
        let mut dirs = Vec::new();
        if let Some(skin_root) = &self.skin.root_dir {
            let p = skin_root.join("sounds");
            if p.is_dir() {
                dirs.push(p);
            }
        }
        if let Some(char_root) = &self.character_root {
            let p = char_root.join("sounds");
            if p.is_dir() && !dirs.contains(&p) {
                dirs.push(p);
            }
        }
        dirs
    }
}

/// Lightweight skin summary for UI selectors.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SkinSummary {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub name_pl: Option<String>,
    #[serde(default)]
    pub name_en: Option<String>,
    pub author: String,
    pub has_sprites: bool,
}

impl SkinSummary {
    pub fn display_name(&self, lang_code: &str) -> &str {
        match lang_code {
            "pl" => self.name_pl.as_deref().unwrap_or(&self.name),
            "en" => self.name_en.as_deref().unwrap_or(&self.name),
            _ => &self.name,
        }
    }
}

/// Lightweight character summary with its available skins, shop catalog, and care schema for UI selectors.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CharacterSummary {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub name_pl: Option<String>,
    #[serde(default)]
    pub name_en: Option<String>,
    #[serde(default)]
    pub category: Option<String>,
    #[serde(default)]
    pub category_pl: Option<String>,
    #[serde(default)]
    pub category_en: Option<String>,
    pub author: String,
    pub default_skin: String,
    pub render_mode: RenderMode,
    pub supports_wardrobe: bool,
    pub skins: Vec<SkinSummary>,
    #[serde(default)]
    pub shop_catalog: Vec<ShopItemInfo>,
    #[serde(default)]
    pub care_schema: CareSchema,
    #[serde(default)]
    pub root_dir: Option<PathBuf>,
}

impl CharacterSummary {
    pub fn display_name(&self, lang_code: &str) -> &str {
        match lang_code {
            "pl" => self.name_pl.as_deref().unwrap_or(&self.name),
            "en" => self.name_en.as_deref().unwrap_or(&self.name),
            _ => &self.name,
        }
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

pub(crate) fn sort_skins(skins: &mut [LoadedSkin], default_skin_id: &str) {
    skins.sort_by(|a, b| {
        let a_def = a.manifest.skin.id == default_skin_id;
        let b_def = b.manifest.skin.id == default_skin_id;
        b_def
            .cmp(&a_def)
            .then_with(|| a.manifest.skin.name.cmp(&b.manifest.skin.name))
    });
}

