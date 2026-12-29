macro_rules! embed_svg_anim_sheets {
    ($prefix:literal, $( ($name:literal, $frames:expr) ),* $(,)?) => {{
        let mut map = std::collections::HashMap::new();
        $(
            let bytes: &[u8] = include_bytes!(concat!(
                "../../../../assets/characters/",
                $prefix,
                "/",
                $name,
                ".svg"
            ));
            if let Ok(sheet) = crate::SpriteSheet::load_svg_bytes(bytes, 80, 80, $frames) {
                map.insert($name.to_string(), sheet);
            }
        )*
        map
    }};
}

mod catboy;
mod kitten;

use crate::{
    AssetError, CharacterManifest, CharacterPreviewAssets, LoadedCharacter, ResolvedCharacter,
    SkinManifest,
};

pub(crate) use catboy::{builtin_catboy, builtin_catboy_manifest};
pub(crate) use kitten::{builtin_kitten, builtin_kitten_manifest};

pub(crate) const BUILTIN_CHARACTER_IDS: &[&str] = &[crate::DEFAULT_CHARACTER_ID, "kitten"];

pub(crate) fn builtin_character(character_id: &str) -> Option<LoadedCharacter> {
    match character_id {
        crate::DEFAULT_CHARACTER_ID => Some(catboy::builtin_catboy()),
        "kitten" => Some(kitten::builtin_kitten()),
        _ => None,
    }
}

pub(crate) fn builtin_manifest(character_id: &str) -> Option<CharacterManifest> {
    match character_id {
        crate::DEFAULT_CHARACTER_ID => Some(catboy::builtin_catboy_manifest()),
        "kitten" => Some(kitten::builtin_kitten_manifest()),
        _ => None,
    }
}

pub(crate) fn builtin_summary_sources() -> Vec<(CharacterManifest, Vec<SkinManifest>)> {
    vec![
        (
            catboy::builtin_catboy_manifest(),
            catboy::builtin_catboy_skin_manifests(),
        ),
        (
            kitten::builtin_kitten_manifest(),
            kitten::builtin_kitten_skin_manifests(),
        ),
    ]
}

pub(crate) fn builtin_resolved(
    character_id: &str,
    skin_id: &str,
) -> Option<Result<ResolvedCharacter, AssetError>> {
    match character_id {
        crate::DEFAULT_CHARACTER_ID => Some(catboy::builtin_catboy_resolved(skin_id)),
        "kitten" => Some(kitten::builtin_kitten_resolved(skin_id)),
        _ => None,
    }
}

pub(crate) fn builtin_preview(
    character_id: &str,
    skin_id: &str,
) -> Option<CharacterPreviewAssets> {
    match character_id {
        crate::DEFAULT_CHARACTER_ID => Some(catboy::builtin_catboy_preview(skin_id)),
        "kitten" => Some(kitten::builtin_kitten_preview(skin_id)),
        _ => None,
    }
}
