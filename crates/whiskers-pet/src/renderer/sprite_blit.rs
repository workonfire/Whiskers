use tiny_skia::Pixmap;
use whiskers_assets::{
    PaletteRemapEntry, ResolvedCharacter, SpriteBlitParams, SpriteSheet, blit_sprite_frame_rgba,
    build_palette_remap as build_manifest_palette_remap,
};

pub(super) fn build_palette_remap(
    character: &ResolvedCharacter,
    from_replace_outfit: bool,
    color_variant_id: &str,
) -> Vec<PaletteRemapEntry> {
    build_manifest_palette_remap(
        &character.manifest,
        &character.skin.manifest,
        from_replace_outfit,
        color_variant_id,
    )
}

pub(super) fn animation_fallbacks(anim_name: &str) -> &'static [&'static str] {
    match anim_name {
        "walk" => &["walk", "idle"],
        "run" => &["run", "walk", "idle"],
        "sit" => &["sit", "idle"],
        "in_box" => &["in_box", "sit", "idle"],
        "perch" => &["perch", "sit", "idle"],
        "stretch" => &["stretch", "idle"],
        "dragged" => &["dragged", "fall", "idle"],
        "fall" => &["fall", "dragged", "idle"],
        "land" => &["land", "sit", "idle"],
        "petted" => &["petted", "sit", "idle"],
        "eat" => &["eat", "sit", "idle"],
        "sleep" => &["sleep", "sit", "idle"],
        "groom" => &["groom", "sit", "idle"],
        "focus" => &["focus", "sit", "idle"],
        "music" => &["music", "focus", "sit", "idle"],
        "mischief" => &["mischief", "walk", "idle"],
        _ => &["idle"],
    }
}

pub(super) fn blit_sprite_frame(
    pixmap: &mut Pixmap,
    sheet: &SpriteSheet,
    params: &SpriteBlitParams<'_>,
) {
    let dst_size = (pixmap.width() as usize, pixmap.height() as usize);
    blit_sprite_frame_rgba(pixmap.data_mut(), dst_size, sheet, params);
}
