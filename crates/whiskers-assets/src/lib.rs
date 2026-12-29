mod builtin;
mod character;
mod discovery;
mod error;
mod icons;
mod image_decode;
mod manifest;
mod preview;
mod sprite;
mod tier_effects;
mod tray_icon;

#[cfg(test)]
mod tests;

pub(crate) use discovery::{collect_character_dirs, default_character_search_dirs};

pub use character::{
    CharacterSummary, LoadedCharacter, LoadedSkin, ResolvedCharacter, SkinSummary, WardrobeSprites,
};
pub use discovery::{
    default_sound_search_dirs, discover_character_summaries, discover_characters,
    discover_characters_in, load_character_and_skin, resolve_character_from_list,
    user_characters_dir, user_sounds_dir,
};
pub use error::AssetError;
pub use icons::{CharacterIcons, DEFAULT_ICON_PX, LoadedIcon};
pub use manifest::{
    AnimationSpec, CharacterAnchors, CharacterHitboxes, CharacterManifest, CharacterMeta,
    ColorGroupTarget, DEFAULT_CHARACTER_CATEGORY, DEFAULT_CHARACTER_ID, DEFAULT_SKIN_ID,
    HitboxRect, OutfitMode, PartialAnchors, PartialHitboxes, SkinManifest, SkinMeta, SkinPalette,
    SoundSourceSpec, SoundsManifest, VoiceProfile, WardrobeAccessorySpec, WardrobeAnchorSpec,
    WardrobeColorSpec, WardrobeManifest, WardrobeOutfitSpec, category_sort_key,
    parse_hex_remap_table, parse_hex_rgb, resolve_category_display_name,
};
pub use preview::{CharacterPreviewAssets, load_character_preview_assets};
pub use sprite::SpriteSheet;
pub use tier_effects::{
    PaletteRemapEntry, SpriteBlitParams, SpriteTierEffect, apply_tier_pixel_effect,
    blit_sprite_frame_rgba, build_palette_remap, draw_rainbow_aura_into, draw_shiny_sparkles_into,
    hsv_to_rgb, resolve_color_variant_pairs, shiny_sweep_phase,
};
pub use tray_icon::{
    APP_ICON_NAME, APP_ICON_SYMBOLIC_NAME, embedded_app_icon_rgba_premultiplied,
    embedded_tray_icons_argb32, icon_theme_search_dirs, tray_icon_theme_path,
};
