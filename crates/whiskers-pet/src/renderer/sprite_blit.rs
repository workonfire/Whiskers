use tiny_skia::Pixmap;
use whiskers_assets::{ResolvedCharacter, SpriteSheet, parse_hex_remap_table};
use whiskers_core::ShopTier;

use crate::gfx::hsv_to_rgb;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum SpriteTierEffect {
    None,
    Rainbow,
    Shiny,
}

impl SpriteTierEffect {
    pub(super) fn from_tier(tier: ShopTier) -> Self {
        match tier {
            ShopTier::Rainbow => Self::Rainbow,
            ShopTier::Shiny => Self::Shiny,
            _ => Self::None,
        }
    }

    pub(super) fn combine(self, other: Self) -> Self {
        match (self, other) {
            (Self::Shiny, _) | (_, Self::Shiny) => Self::Shiny,
            (Self::Rainbow, _) | (_, Self::Rainbow) => Self::Rainbow,
            _ => Self::None,
        }
    }
}

pub(super) struct PaletteRemapEntry {
    from: [u8; 3],
    /// RGB after active skin's `[outfit_remap]` (before any shop color variant), used to
    /// distinguish `Replace`-mode outfit pixels from the underlying character body.
    skin_mapped: [u8; 3],
    /// Final RGB after both `[outfit_remap]` and shop `[wardrobe.colors.remap]`.
    final_to: [u8; 3],
    from_color_variant: bool,
}

/// Builds the exact RGB color-swap table purely from manifest data:
/// 1. Active skin's `[outfit_remap]` (when wearing a shared `Replace`-mode outfit),
/// 2. Active color variant's `[wardrobe.colors.remap]` from `character.toml`.
pub(super) fn build_palette_remap(
    character: &ResolvedCharacter,
    from_replace_outfit: bool,
    color_variant_id: &str,
) -> Vec<PaletteRemapEntry> {
    let mut table: Vec<PaletteRemapEntry> = Vec::new();

    if from_replace_outfit && !character.skin.manifest.outfit_remap.is_empty() {
        table = parse_hex_remap_table(&character.skin.manifest.outfit_remap)
            .into_iter()
            .map(|(k, v)| PaletteRemapEntry {
                from: k,
                skin_mapped: v,
                final_to: v,
                from_color_variant: false,
            })
            .collect();
    }

    if let Some(color_spec) = character.manifest.wardrobe.find_color(color_variant_id) {
        if !color_spec.remap.is_empty() {
            let color_pairs = parse_hex_remap_table(&color_spec.remap);
            // If an entry in `table` maps `A -> B` and `color_pairs` maps `B -> C`, chain to `A -> C`.
            for entry in &mut table {
                if let Some(&(_, final_dst)) =
                    color_pairs.iter().find(|(src, _)| *src == entry.final_to)
                {
                    entry.final_to = final_dst;
                    entry.from_color_variant = true;
                }
            }
            for (k, v) in color_pairs {
                if let Some(slot) = table.iter_mut().find(|e| e.from == k) {
                    slot.final_to = v;
                    slot.from_color_variant = true;
                } else {
                    table.push(PaletteRemapEntry {
                        from: k,
                        skin_mapped: k,
                        final_to: v,
                        from_color_variant: true,
                    });
                }
            }
        }
    }

    table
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
    let shiny_sweep = ((total_time * 0.45) % 1.0) * 2.6 - 0.5;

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
                    let max_ch = sr.max(sg).max(sb);
                    // Preserve dark pixel-art outlines while tinting/gleaming fill pixels.
                    if max_ch >= 64 {
                        let x_norm = sx_i as f32 * inv_fw;
                        match active_fx {
                            SpriteTierEffect::Rainbow => {
                                let hue =
                                    (x_norm * 240.0 + y_norm * 140.0 + total_time * 150.0) % 360.0;
                                let [rr, rg, rb] = hsv_to_rgb(hue, 0.80, 1.0);
                                let mix = if color_remapped { 52u16 } else { 32u16 };
                                let keep = 100 - mix;
                                sr = ((sr as u16 * keep + rr as u16 * mix) / 100) as u8;
                                sg = ((sg as u16 * keep + rg as u16 * mix) / 100) as u8;
                                sb = ((sb as u16 * keep + rb as u16 * mix) / 100) as u8;
                            }
                            SpriteTierEffect::Shiny => {
                                let diag = x_norm + y_norm * 0.75;
                                let dist = (diag - shiny_sweep).abs();
                                if dist < 0.18 {
                                    let strength =
                                        ((1.0 - dist / 0.18).powi(2) * 0.72).clamp(0.0, 0.72);
                                    let inv = 1.0 - strength;
                                    sr = (sr as f32 * inv + 255.0 * strength).round().min(255.0)
                                        as u8;
                                    sg = (sg as f32 * inv + 250.0 * strength).round().min(255.0)
                                        as u8;
                                    sb = (sb as f32 * inv + 210.0 * strength).round().min(255.0)
                                        as u8;
                                }
                            }
                            SpriteTierEffect::None => {}
                        }
                    }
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
