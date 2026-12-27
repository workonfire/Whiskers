use tiny_skia::Pixmap;
use whiskers_assets::{
    PaletteRemapEntry, ResolvedCharacter, SpriteSheet, SpriteTierEffect, apply_tier_pixel_effect,
    build_palette_remap as build_manifest_palette_remap, shiny_sweep_phase,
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
        "mischief" => &["mischief", "walk", "idle"],
        _ => &["idle"],
    }
}

#[allow(clippy::too_many_arguments)]
pub(super) fn blit_sprite_frame(
    pixmap: &mut Pixmap,
    sheet: &SpriteSheet,
    frame_idx: u32,
    flip_x: bool,
    x_offset_src: i32,
    y_offset_src: i32,
    remap: &[PaletteRemapEntry],
    tier_effect: SpriteTierEffect,
    remap_tier_effect: SpriteTierEffect,
    outfit_diff_base: Option<&SpriteSheet>,
    total_time: f32,
) {
    let dst_w = pixmap.width() as usize;
    let dst_h = pixmap.height() as usize;
    let src_x0 = (frame_idx * sheet.frame_width) as usize;
    let fw = sheet.frame_width as usize;
    let fh = sheet.frame_height as usize;
    let sheet_w = sheet.width as usize;
    let dst = pixmap.data_mut();
    let inv_fw = 1.0 / (fw.max(1) as f32);
    let inv_fh = 1.0 / (fh.max(1) as f32);
    let shiny_sweep = shiny_sweep_phase(total_time);

    for dy in 0..dst_h {
        let sy_i = (dy * fh / dst_h) as i32 - y_offset_src;
        if sy_i < 0 || sy_i >= fh as i32 {
            continue;
        }
        let sy = sy_i as usize;
        let y_norm = sy as f32 * inv_fh;
        for dx in 0..dst_w {
            let mut sx_i = (dx * fw / dst_w) as i32;
            if flip_x {
                sx_i = (fw as i32 - 1) - sx_i;
            }
            sx_i -= x_offset_src;
            if sx_i < 0 || sx_i >= fw as i32 {
                continue;
            }
            let sx = src_x0 + sx_i as usize;
            let src_off = (sy * sheet_w + sx) * 4;
            let dst_off = (dy * dst_w + dx) * 4;
            if src_off + 4 <= sheet.rgba_premultiplied.len() && dst_off + 4 <= dst.len() {
                let mut sr = sheet.rgba_premultiplied[src_off];
                let mut sg = sheet.rgba_premultiplied[src_off + 1];
                let mut sb = sheet.rgba_premultiplied[src_off + 2];
                let sa = sheet.rgba_premultiplied[src_off + 3];
                if sa == 0 {
                    continue;
                }
                let mut skin_rgb = [sr, sg, sb];
                let mut color_remapped = false;
                if sa == 255 && !remap.is_empty() {
                    let key = [sr, sg, sb];
                    for entry in remap {
                        if key == entry.from {
                            skin_rgb = entry.skin_mapped;
                            sr = entry.final_to[0];
                            sg = entry.final_to[1];
                            sb = entry.final_to[2];
                            color_remapped = entry.from_color_variant;
                            break;
                        }
                    }
                }
                let is_outfit_pixel = match outfit_diff_base {
                    Some(base)
                        if base.width == sheet.width
                            && base.height == sheet.height
                            && src_off + 4 <= base.rgba_premultiplied.len() =>
                    {
                        let ba = base.rgba_premultiplied[src_off + 3];
                        if ba == 0 {
                            true
                        } else {
                            let dr =
                                (skin_rgb[0] as i16 - base.rgba_premultiplied[src_off] as i16)
                                    .abs();
                            let dg =
                                (skin_rgb[1] as i16 - base.rgba_premultiplied[src_off + 1] as i16)
                                    .abs();
                            let db =
                                (skin_rgb[2] as i16 - base.rgba_premultiplied[src_off + 2] as i16)
                                    .abs();
                            dr.max(dg).max(db) > 20
                        }
                    }
                    _ => true,
                };
                let outfit_fx_here = if is_outfit_pixel {
                    tier_effect
                } else {
                    SpriteTierEffect::None
                };
                let active_fx = if color_remapped {
                    outfit_fx_here.combine(remap_tier_effect)
                } else {
                    outfit_fx_here
                };
                if sa == 255 && active_fx != SpriteTierEffect::None {
                    [sr, sg, sb] = apply_tier_pixel_effect(
                        [sr, sg, sb],
                        active_fx,
                        color_remapped,
                        sx_i as f32 * inv_fw,
                        y_norm,
                        total_time,
                        shiny_sweep,
                    );
                }
                if sa == 255 {
                    dst[dst_off] = sr;
                    dst[dst_off + 1] = sg;
                    dst[dst_off + 2] = sb;
                    dst[dst_off + 3] = 255;
                } else {
                    let inv_a = 255 - sa as u16;
                    dst[dst_off] =
                        (sr as u16 + (dst[dst_off] as u16 * inv_a + 127) / 255).min(255) as u8;
                    dst[dst_off + 1] =
                        (sg as u16 + (dst[dst_off + 1] as u16 * inv_a + 127) / 255).min(255) as u8;
                    dst[dst_off + 2] =
                        (sb as u16 + (dst[dst_off + 2] as u16 * inv_a + 127) / 255).min(255) as u8;
                    dst[dst_off + 3] =
                        (sa as u16 + (dst[dst_off + 3] as u16 * inv_a + 127) / 255).min(255) as u8;
                }
            }
        }
    }
}
