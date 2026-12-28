use std::collections::HashMap;
use std::path::{Path, PathBuf};

use directories::ProjectDirs;

use crate::character::sort_skins;
use crate::{
    AssetError, CharacterIcons, CharacterManifest, CharacterSummary, DEFAULT_CHARACTER_ID,
    LoadedCharacter, LoadedSkin, ResolvedCharacter, SkinManifest, SkinSummary, WardrobeSprites,
    builtin,
};

pub fn user_characters_dir() -> Option<PathBuf> {
    let dirs = ProjectDirs::from("eu", "wzium", "Whiskers")?;
    Some(dirs.data_dir().join("characters"))
}

pub fn user_sounds_dir() -> Option<PathBuf> {
    let dirs = ProjectDirs::from("eu", "wzium", "Whiskers")?;
    Some(dirs.data_dir().join("sounds"))
}

/// Ordered global `sounds/` search directories (user overrides first, then repo/installed paths).
pub fn default_sound_search_dirs() -> Vec<PathBuf> {
    let mut search_dirs = Vec::new();
    if let Some(user_dir) = user_sounds_dir() {
        search_dirs.push(user_dir);
    }
    search_dirs.push(PathBuf::from("assets/sounds"));
    if let Ok(exe) = std::env::current_exe()
        && let Some(parent) = exe.parent()
    {
        search_dirs.push(parent.join("assets/sounds"));
        search_dirs.push(parent.join("../share/Whiskers/assets/sounds"));
    }
    search_dirs.push(PathBuf::from("/app/share/Whiskers/assets/sounds"));
    search_dirs.push(PathBuf::from("/usr/share/Whiskers/assets/sounds"));
    search_dirs
}

pub(crate) fn default_character_search_dirs() -> Vec<PathBuf> {
    let mut search_dirs = vec![PathBuf::from("assets/characters")];
    if let Ok(exe) = std::env::current_exe() {
        if let Some(parent) = exe.parent() {
            search_dirs.push(parent.join("assets/characters"));
            search_dirs.push(parent.join("../share/Whiskers/assets/characters"));
        }
    }
    search_dirs.push(PathBuf::from("/app/share/Whiskers/assets/characters"));
    search_dirs.push(PathBuf::from("/usr/share/Whiskers/assets/characters"));
    search_dirs
}

/// Fast metadata-only discovery for UI selectors (reads manifests without decoding sprite-sheets).
pub fn discover_character_summaries() -> Vec<CharacterSummary> {
    let mut search_dirs = default_character_search_dirs();
    if let Some(user_dir) = user_characters_dir() {
        search_dirs.push(user_dir);
    }

    let mut by_id: HashMap<String, CharacterSummary> = HashMap::new();
    for (manifest, skins_toml) in [
        (
            builtin::builtin_catboy_manifest(),
            builtin::builtin_catboy_skin_manifests(),
        ),
        (
            builtin::builtin_kitten_manifest(),
            builtin::builtin_kitten_skin_manifests(),
        ),
    ] {
        let skins = skins_toml
            .into_iter()
            .map(|m| SkinSummary {
                id: m.skin.id,
                name: m.skin.name,
                name_pl: m.skin.name_pl,
                name_en: m.skin.name_en,
                names: m.skin.names,
                author: m.skin.author,
                has_sprites: true,
            })
            .collect();
        let id = manifest.character.id.clone();
        let shop_catalog = manifest.wardrobe.shop_catalog();
        let care_schema = manifest.resolved_care_schema();
        by_id.insert(
            id,
            CharacterSummary {
                id: manifest.character.id,
                name: manifest.character.name,
                name_pl: manifest.character.name_pl,
                name_en: manifest.character.name_en,
                names: manifest.character.names,
                category: manifest.character.category,
                category_pl: manifest.character.category_pl,
                category_en: manifest.character.category_en,
                author: manifest.character.author,
                default_skin: manifest.character.default_skin,
                skins,
                shop_catalog,
                care_schema,
                root_dir: None,
            },
        );
    }

    for root in &search_dirs {
        let Ok(entries) = std::fs::read_dir(root) else {
            continue;
        };
        for entry in entries.flatten() {
            let char_dir = entry.path();
            if !char_dir.is_dir() {
                continue;
            }
            if char_dir.join("character.toml").exists() {
                let Ok(manifest) = CharacterManifest::load_from_dir(&char_dir) else {
                    continue;
                };
                let mut skin_summaries: Vec<SkinSummary> = Vec::new();
                if let Ok(skin_entries) = std::fs::read_dir(char_dir.join("skins")) {
                    for se in skin_entries.flatten() {
                        let sdir = se.path();
                        if sdir.is_dir() && sdir.join("manifest.toml").exists() {
                            if let Ok(sm) = SkinManifest::load_from_dir(&sdir) {
                                skin_summaries.push(SkinSummary {
                                    id: sm.skin.id,
                                    name: sm.skin.name,
                                    name_pl: sm.skin.name_pl,
                                    name_en: sm.skin.name_en,
                                    names: sm.skin.names,
                                    author: sm.skin.author,
                                    has_sprites: true,
                                });
                            }
                        }
                    }
                }
                if skin_summaries.is_empty()
                    || (!manifest.animations.is_empty()
                        && !skin_summaries
                            .iter()
                            .any(|s| s.id == manifest.character.default_skin))
                {
                    skin_summaries.push(SkinSummary {
                        id: manifest.character.default_skin.clone(),
                        name: "Default".into(),
                        name_pl: Some("Domyślna".into()),
                        name_en: Some("Default".into()),
                        names: crate::manifest::default_skin_localized_names(),
                        author: manifest.character.author.clone(),
                        has_sprites: true,
                    });
                }
                let def_skin = manifest.character.default_skin.clone();
                let id = manifest.character.id.clone();
                let shop_catalog = manifest.wardrobe.shop_catalog();
                let care_schema = manifest.resolved_care_schema();
                let entry_ref = by_id.entry(id.clone()).or_insert_with(|| CharacterSummary {
                    id,
                    name: manifest.character.name.clone(),
                    name_pl: manifest.character.name_pl.clone(),
                    name_en: manifest.character.name_en.clone(),
                    names: manifest.character.names.clone(),
                    category: manifest.character.category.clone(),
                    category_pl: manifest.character.category_pl.clone(),
                    category_en: manifest.character.category_en.clone(),
                    author: manifest.character.author.clone(),
                    default_skin: def_skin.clone(),
                    skins: Vec::new(),
                    shop_catalog: shop_catalog.clone(),
                    care_schema: care_schema.clone(),
                    root_dir: Some(char_dir.clone()),
                });
                entry_ref.name = manifest.character.name.clone();
                entry_ref.name_pl = manifest.character.name_pl.clone();
                entry_ref.name_en = manifest.character.name_en.clone();
                entry_ref.names = manifest.character.names.clone();
                entry_ref.category = manifest.character.category.clone();
                entry_ref.category_pl = manifest.character.category_pl.clone();
                entry_ref.category_en = manifest.character.category_en.clone();
                entry_ref.shop_catalog = shop_catalog;
                entry_ref.care_schema = care_schema;
                entry_ref.root_dir = Some(char_dir.clone());
                for sk in skin_summaries {
                    if let Some(slot) = entry_ref.skins.iter_mut().find(|s| s.id == sk.id) {
                        *slot = sk;
                    } else {
                        entry_ref.skins.push(sk);
                    }
                }
                entry_ref.skins.sort_by(|a, b| {
                    let a_def = a.id == entry_ref.default_skin;
                    let b_def = b.id == entry_ref.default_skin;
                    b_def.cmp(&a_def).then_with(|| a.name.cmp(&b.name))
                });
            } else if let Some(dir_name) = char_dir.file_name().and_then(|n| n.to_str()) {
                if let Some(existing) = by_id.get_mut(dir_name) {
                    if let Ok(skin_entries) = std::fs::read_dir(char_dir.join("skins")) {
                        for se in skin_entries.flatten() {
                            let sdir = se.path();
                            if sdir.is_dir() && sdir.join("manifest.toml").exists() {
                                if let Ok(sm) = SkinManifest::load_from_dir(&sdir) {
                                    let sk = SkinSummary {
                                        id: sm.skin.id,
                                        name: sm.skin.name,
                                        name_pl: sm.skin.name_pl,
                                        name_en: sm.skin.name_en,
                                        names: sm.skin.names,
                                        author: sm.skin.author,
                                        has_sprites: true,
                                    };
                                    if let Some(slot) =
                                        existing.skins.iter_mut().find(|s| s.id == sk.id)
                                    {
                                        *slot = sk;
                                    } else {
                                        existing.skins.push(sk);
                                    }
                                }
                            }
                        }
                        let def_skin = existing.default_skin.clone();
                        existing.skins.sort_by(|a, b| {
                            let a_def = a.id == def_skin;
                            let b_def = b.id == def_skin;
                            b_def.cmp(&a_def).then_with(|| a.name.cmp(&b.name))
                        });
                    }
                }
            }
        }
    }

    let mut list: Vec<CharacterSummary> = by_id.into_values().collect();
    list.sort_by(|a, b| {
        let a_def = a.id == DEFAULT_CHARACTER_ID;
        let b_def = b.id == DEFAULT_CHARACTER_ID;
        b_def.cmp(&a_def).then_with(|| a.name.cmp(&b.name))
    });
    list
}

/// Discovers all available characters (built-in `catboy` + `kitten` + workspace/installed + user data dir).
pub fn discover_characters() -> Vec<LoadedCharacter> {
    let mut search_dirs = default_character_search_dirs();
    if let Some(user_dir) = user_characters_dir() {
        search_dirs.push(user_dir);
    }

    discover_characters_in(&search_dirs)
}

/// Discovers characters from the provided search directories, always including built-in `catboy` & `kitten`.
pub fn discover_characters_in(search_dirs: &[PathBuf]) -> Vec<LoadedCharacter> {
    let mut by_id: HashMap<String, LoadedCharacter> = HashMap::new();
    let mut extra_skin_dirs: Vec<(String, PathBuf)> = Vec::new();

    // 1. Scan candidate character directories first so disk packs avoid double-decoding embedded SVGs.
    for root in search_dirs {
        let Ok(entries) = std::fs::read_dir(root) else {
            continue;
        };
        for entry in entries.flatten() {
            let char_dir = entry.path();
            if !char_dir.is_dir() {
                continue;
            }
            if char_dir.join("character.toml").exists() {
                if let Ok(loaded) = LoadedCharacter::load_from_dir(&char_dir) {
                    let id = loaded.manifest.character.id.clone();
                    if let Some(existing) = by_id.get_mut(&id) {
                        merge_character(existing, loaded);
                    } else {
                        by_id.insert(id, loaded);
                    }
                }
            } else if let Some(dir_name) = char_dir.file_name().and_then(|n| n.to_str()) {
                extra_skin_dirs.push((dir_name.to_string(), char_dir));
            }
        }
    }

    // 2. Fall back to embedded built-in `catboy` and `kitten` only if not already loaded from disk.
    if !by_id.contains_key(DEFAULT_CHARACTER_ID) {
        let builtin_catboy = LoadedCharacter::builtin_catboy();
        by_id.insert(builtin_catboy.manifest.character.id.clone(), builtin_catboy);
    }
    if !by_id.contains_key("kitten") {
        let builtin_kitten = LoadedCharacter::builtin_kitten();
        by_id.insert(builtin_kitten.manifest.character.id.clone(), builtin_kitten);
    }

    // 3. Apply any skin-only user directories (e.g. `~/.local/share/whiskers/characters/catboy/skins/<custom>/`).
    for (dir_name, char_dir) in extra_skin_dirs {
        if let Some(existing) = by_id.get_mut(&dir_name) {
            let skins_root = char_dir.join("skins");
            if let Ok(skin_entries) = std::fs::read_dir(&skins_root) {
                for skin_entry in skin_entries.flatten() {
                    let skin_dir = skin_entry.path();
                    if skin_dir.is_dir() && skin_dir.join("manifest.toml").exists() {
                        if let Ok(loaded_skin) = LoadedSkin::load_from_dir(
                            &skin_dir,
                            &existing.manifest,
                            Some(&char_dir),
                        ) {
                            upsert_skin(existing, loaded_skin);
                        }
                    }
                }
            }
        }
    }

    let mut list: Vec<LoadedCharacter> = by_id.into_values().collect();
    list.sort_by(|a, b| {
        let a_def = a.manifest.character.id == DEFAULT_CHARACTER_ID;
        let b_def = b.manifest.character.id == DEFAULT_CHARACTER_ID;
        b_def
            .cmp(&a_def)
            .then_with(|| a.manifest.character.name.cmp(&b.manifest.character.name))
    });
    list
}

fn merge_character(target: &mut LoadedCharacter, incoming: LoadedCharacter) {
    target.manifest = incoming.manifest;
    target.root_dir = incoming.root_dir;
    for skin in incoming.skins {
        upsert_skin(target, skin);
    }
    target.wardrobe.merge_from(incoming.wardrobe);
    target.icons.merge_from(incoming.icons);
}

fn upsert_skin(character: &mut LoadedCharacter, skin: LoadedSkin) {
    if let Some(slot) = character
        .skins
        .iter_mut()
        .find(|s| s.manifest.skin.id == skin.manifest.skin.id)
    {
        *slot = skin;
    } else {
        character.skins.push(skin);
    }
    sort_skins(
        &mut character.skins,
        &character.manifest.character.default_skin,
    );
}

/// Resolves a `(character_id, skin_id)` pair, loading ONLY the requested character and skin.
/// Returns an error if the requested character or skin does not exist.
pub fn load_character_and_skin(
    character_id: &str,
    skin_id: &str,
) -> Result<ResolvedCharacter, AssetError> {
    let mut search_dirs = default_character_search_dirs();
    if let Some(user_dir) = user_characters_dir() {
        search_dirs.push(user_dir);
    }

    if let Some(result) = load_single_character_from_dirs(&search_dirs, character_id, skin_id) {
        return result;
    }

    if character_id == "kitten" {
        return builtin::builtin_kitten_resolved(skin_id);
    }
    if character_id == DEFAULT_CHARACTER_ID {
        return builtin::builtin_catboy_resolved(skin_id);
    }

    Err(AssetError::CharacterNotFound(character_id.to_string()))
}

fn load_single_character_from_dirs(
    search_dirs: &[PathBuf],
    character_id: &str,
    skin_id: &str,
) -> Option<Result<ResolvedCharacter, AssetError>> {
    let mut char_dirs: Vec<PathBuf> = Vec::new();
    let mut extra_skin_dirs: Vec<PathBuf> = Vec::new();

    for root in search_dirs {
        let Ok(entries) = std::fs::read_dir(root) else {
            continue;
        };
        for entry in entries.flatten() {
            let dir = entry.path();
            if !dir.is_dir() {
                continue;
            }
            if dir.join("character.toml").exists() {
                if let Ok(manifest) = CharacterManifest::load_from_dir(&dir)
                    && manifest.character.id == character_id
                {
                    char_dirs.push(dir);
                }
            } else if dir
                .file_name()
                .and_then(|n| n.to_str())
                .map(|n| n == character_id)
                .unwrap_or(false)
            {
                extra_skin_dirs.push(dir);
            }
        }
    }

    // Handle user skin-only overrides when built-in character wasn't on disk.
    if char_dirs.is_empty() {
        if !extra_skin_dirs.is_empty()
            && (character_id == DEFAULT_CHARACTER_ID || character_id == "kitten")
        {
            let builtin_manifest = if character_id == "kitten" {
                builtin::builtin_kitten_manifest()
            } else {
                builtin::builtin_catboy_manifest()
            };
            let mut override_skin = None;
            for extra in &extra_skin_dirs {
                if let Some(loaded_skin) =
                    find_and_load_skin_in_root(extra, &builtin_manifest, skin_id)
                {
                    override_skin = Some(loaded_skin);
                }
            }
            if let Some(loaded_skin) = override_skin {
                let mut base = if character_id == "kitten" {
                    builtin::builtin_kitten_resolved(&builtin_manifest.character.default_skin)
                } else {
                    builtin::builtin_catboy_resolved(&builtin_manifest.character.default_skin)
                };
                if let Ok(ref mut resolved) = base {
                    resolved.skin = loaded_skin;
                }
                return Some(base);
            }
            return Some(if character_id == "kitten" {
                builtin::builtin_kitten_resolved(skin_id)
            } else {
                builtin::builtin_catboy_resolved(skin_id)
            });
        }
        return None;
    }

    let primary_dir = char_dirs.last()?.clone();
    let manifest = match CharacterManifest::load_from_dir(&primary_dir) {
        Ok(m) => m,
        Err(err) => return Some(Err(err)),
    };

    let candidate_roots: Vec<&Path> = char_dirs
        .iter()
        .chain(extra_skin_dirs.iter())
        .map(PathBuf::as_path)
        .collect();

    let mut resolved_skin: Option<LoadedSkin> = None;
    if !skin_id.is_empty() {
        for &root in &candidate_roots {
            if let Some(loaded) = find_and_load_skin_in_root(root, &manifest, skin_id) {
                resolved_skin = Some(loaded);
            }
        }
    }

    let skin = match resolved_skin {
        Some(loaded) => loaded,
        None if skin_id == manifest.character.default_skin && !manifest.animations.is_empty() => {
            LoadedSkin::synthesized_default(&manifest, Some(&primary_dir))
        }
        None => {
            return Some(Err(AssetError::SkinNotFound {
                character_id: character_id.to_string(),
                skin_id: skin_id.to_string(),
            }));
        }
    };

    let mut wardrobe = WardrobeSprites::default();
    let care_schema = manifest.resolved_care_schema();
    let mut icons = CharacterIcons::default();
    for dir in &char_dirs {
        wardrobe.merge_from(WardrobeSprites::load_from_dir(dir, &manifest));
        icons.merge_from(CharacterIcons::load_from_dir(
            dir,
            skin.root_dir.as_deref(),
            &care_schema,
        ));
    }

    Some(Ok(ResolvedCharacter {
        manifest,
        character_root: Some(primary_dir),
        skin,
        wardrobe,
        icons,
    }))
}

fn find_and_load_skin_in_root(
    root: &Path,
    manifest: &CharacterManifest,
    want_skin_id: &str,
) -> Option<LoadedSkin> {
    let skins_root = root.join("skins");
    let entries = std::fs::read_dir(&skins_root).ok()?;
    for entry in entries.flatten() {
        let sdir = entry.path();
        if !sdir.is_dir() || !sdir.join("manifest.toml").exists() {
            continue;
        }
        if let Ok(sm) = SkinManifest::load_from_dir(&sdir)
            && sm.skin.id == want_skin_id
            && let Ok(loaded) = LoadedSkin::load_from_dir(&sdir, manifest, Some(root))
        {
            return Some(loaded);
        }
    }
    None
}

pub fn resolve_character_from_list(
    characters: &[LoadedCharacter],
    character_id: &str,
    skin_id: &str,
) -> Result<ResolvedCharacter, AssetError> {
    let ch = characters
        .iter()
        .find(|c| c.manifest.character.id == character_id)
        .ok_or_else(|| AssetError::CharacterNotFound(character_id.to_string()))?;

    Ok(ResolvedCharacter {
        manifest: ch.manifest.clone(),
        character_root: ch.root_dir.clone(),
        skin: ch.resolve_skin(skin_id)?,
        wardrobe: ch.wardrobe.clone(),
        icons: ch.icons.clone(),
    })
}
