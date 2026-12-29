use tiny_skia::{
    Color, FillRule, LineCap, LineJoin, Paint, Path, PathBuilder, PixmapMut, Stroke, Transform,
};
use whiskers_core::ShopTier;

use crate::{
    CharacterManifest, ColorGroupTarget, SkinManifest, SpriteSheet, WardrobeColorSpec,
    WardrobeManifest, parse_hex_remap_table, parse_hex_rgb,
};

/// Per-pixel animated shader effect driven by an item's [`ShopTier`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SpriteTierEffect {
    None,
    Rainbow,
    Shiny,
}

impl SpriteTierEffect {
    pub fn from_tier(tier: ShopTier) -> Self {
        match tier {
            ShopTier::Rainbow => Self::Rainbow,
            ShopTier::Shiny => Self::Shiny,
            _ => Self::None,
        }
    }

    pub fn combine(self, other: Self) -> Self {
        match (self, other) {
            (Self::Shiny, _) | (_, Self::Shiny) => Self::Shiny,
            (Self::Rainbow, _) | (_, Self::Rainbow) => Self::Rainbow,
            _ => Self::None,
        }
    }
}

/// Exact RGB color-swap entry built from a skin's `[outfit_remap]` and a color variant's `remap`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PaletteRemapEntry {
    pub from: [u8; 3],
    /// RGB after active skin's `[outfit_remap]` (before any shop color variant), used to
    /// distinguish `Replace`-mode outfit pixels from the underlying character body.
    pub skin_mapped: [u8; 3],
    /// Final RGB after both `[outfit_remap]` and shop `[wardrobe.colors.remap]`.
    pub final_to: [u8; 3],
    pub from_color_variant: bool,
}

fn resolve_group_target_pairs(
    src_hexes: &[String],
    target: &ColorGroupTarget,
) -> Vec<([u8; 3], [u8; 3])> {
    match target {
        ColorGroupTarget::Flat(dst_hex) => {
            let Some(dst_rgb) = parse_hex_rgb(dst_hex) else {
                return Vec::new();
            };
            src_hexes
                .iter()
                .filter_map(|src| Some((parse_hex_rgb(src)?, dst_rgb)))
                .collect()
        }
        ColorGroupTarget::Ramp(dst_hexes) => {
            if src_hexes.len() != dst_hexes.len() {
                return Vec::new();
            }
            src_hexes
                .iter()
                .zip(dst_hexes.iter())
                .filter_map(|(src, dst)| Some((parse_hex_rgb(src)?, parse_hex_rgb(dst)?)))
                .collect()
        }
    }
}

/// Resolves a color variant's `[wardrobe.colors.palette]` (via `[wardrobe.color_groups]`, skin
/// `[color_groups]`, and skin `[outfit_remap]`) plus any raw `[wardrobe.colors.remap]` entries
/// into exact `(from_rgb, to_rgb)` pairs.
pub fn resolve_color_variant_pairs(
    wardrobe: &WardrobeManifest,
    skin_manifest: &SkinManifest,
    from_replace_outfit: bool,
    color_spec: &WardrobeColorSpec,
) -> Vec<([u8; 3], [u8; 3])> {
    let mut pairs: Vec<([u8; 3], [u8; 3])> = Vec::new();

    if !color_spec.palette.is_empty() {
        let skin_outfit_pairs = parse_hex_remap_table(&skin_manifest.outfit_remap);
        for (group_name, target) in &color_spec.palette {
            if !from_replace_outfit
                && let Some(skin_hexes) = skin_manifest.color_groups.get(group_name)
            {
                pairs.extend(resolve_group_target_pairs(skin_hexes, target));
                continue;
            }
            let Some(base_hexes) = wardrobe.color_groups.get(group_name) else {
                continue;
            };
            let base_pairs = resolve_group_target_pairs(base_hexes, target);
            if from_replace_outfit || skin_outfit_pairs.is_empty() {
                pairs.extend(base_pairs);
            } else {
                for (base_rgb, dst_rgb) in base_pairs {
                    if let Some(&(_, skin_rgb)) =
                        skin_outfit_pairs.iter().find(|(src, _)| *src == base_rgb)
                    {
                        pairs.push((skin_rgb, dst_rgb));
                        // Also keep `base_rgb` for animations inherited from the default skin,
                        // unless `base_rgb` is itself a target color of another `outfit_remap` entry.
                        if skin_rgb != base_rgb
                            && !skin_outfit_pairs.iter().any(|(_, dst)| *dst == base_rgb)
                        {
                            pairs.push((base_rgb, dst_rgb));
                        }
                    } else {
                        pairs.push((base_rgb, dst_rgb));
                    }
                }
            }
        }
    }

    if !color_spec.remap.is_empty() {
        for (src, dst) in parse_hex_remap_table(&color_spec.remap) {
            if let Some(slot) = pairs.iter_mut().find(|(k, _)| *k == src) {
                slot.1 = dst;
            } else {
                pairs.push((src, dst));
            }
        }
    }

    pairs
}

/// Builds the exact RGB color-swap table purely from manifest data:
/// 1. Active skin's `[outfit_remap]` (when wearing a shared `Replace`-mode outfit),
/// 2. Active color variant's `[wardrobe.colors.palette]` and `[wardrobe.colors.remap]` from `character.toml`.
pub fn build_palette_remap(
    manifest: &CharacterManifest,
    skin_manifest: &SkinManifest,
    from_replace_outfit: bool,
    color_variant_id: &str,
) -> Vec<PaletteRemapEntry> {
    let mut table: Vec<PaletteRemapEntry> = Vec::new();

    if from_replace_outfit && !skin_manifest.outfit_remap.is_empty() {
        table = parse_hex_remap_table(&skin_manifest.outfit_remap)
            .into_iter()
            .map(|(k, v)| PaletteRemapEntry {
                from: k,
                skin_mapped: v,
                final_to: v,
                from_color_variant: false,
            })
            .collect();
    }

    if let Some(color_spec) = manifest.wardrobe.find_color(color_variant_id) {
        let color_pairs = resolve_color_variant_pairs(
            &manifest.wardrobe,
            skin_manifest,
            from_replace_outfit,
            color_spec,
        );
        if !color_pairs.is_empty() {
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

/// Parameters controlling nearest-neighbor sprite-frame blitting with palette remap and tier shaders.
#[derive(Debug, Clone, Copy)]
pub struct SpriteBlitParams<'a> {
    pub frame_idx: u32,
    pub flip_x: bool,
    pub x_offset_src: i32,
    pub y_offset_src: i32,
    pub remap: &'a [PaletteRemapEntry],
    pub tier_effect: SpriteTierEffect,
    pub remap_tier_effect: SpriteTierEffect,
    pub outfit_diff_base: Option<&'a SpriteSheet>,
    pub total_time: f32,
}

impl Default for SpriteBlitParams<'_> {
    fn default() -> Self {
        Self {
            frame_idx: 0,
            flip_x: false,
            x_offset_src: 0,
            y_offset_src: 0,
            remap: &[],
            tier_effect: SpriteTierEffect::None,
            remap_tier_effect: SpriteTierEffect::None,
            outfit_diff_base: None,
            total_time: 0.0,
        }
    }
}

/// Blits a single frame from `sheet` into a premultiplied RGBA8 destination buffer (`dst_w` x `dst_h`)
/// using nearest-neighbor scaling, optional exact-RGB palette remap, and animated tier shaders.
pub fn blit_sprite_frame_rgba(
    dst: &mut [u8],
    (dst_w, dst_h): (usize, usize),
    sheet: &SpriteSheet,
    params: &SpriteBlitParams<'_>,
) {
    let fw = sheet.frame_width as usize;
    let fh = sheet.frame_height as usize;
    let sheet_w = sheet.width as usize;
    if fw == 0 || fh == 0 || dst_w == 0 || dst_h == 0 {
        return;
    }
    let src_x0 = (params.frame_idx * sheet.frame_width) as usize;
    let inv_fw = 1.0 / (fw as f32);
    let inv_fh = 1.0 / (fh as f32);
    let shiny_sweep = shiny_sweep_phase(params.total_time);

    for dy in 0..dst_h {
        let sy_i = (dy * fh / dst_h) as i32 - params.y_offset_src;
        if sy_i < 0 || sy_i >= fh as i32 {
            continue;
        }
        let sy = sy_i as usize;
        let y_norm = sy as f32 * inv_fh;
        for dx in 0..dst_w {
            let mut sx_i = (dx * fw / dst_w) as i32;
            if params.flip_x {
                sx_i = (fw as i32 - 1) - sx_i;
            }
            sx_i -= params.x_offset_src;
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
                if sa == 255 && !params.remap.is_empty() {
                    let key = [sr, sg, sb];
                    for entry in params.remap {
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
                let is_outfit_pixel = match params.outfit_diff_base {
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
                    params.tier_effect
                } else {
                    SpriteTierEffect::None
                };
                let active_fx = if color_remapped {
                    outfit_fx_here.combine(params.remap_tier_effect)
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
                        params.total_time,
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

/// Computes the diagonal gleam sweep position for [`SpriteTierEffect::Shiny`] at `total_time`.
pub fn shiny_sweep_phase(total_time: f32) -> f32 {
    ((total_time * 0.45).rem_euclid(1.0)) * 2.6 - 0.5
}

/// Applies the animated Rainbow or Shiny pixel shader to an opaque fill pixel while preserving
/// dark pixel-art outlines (`max(r, g, b) < 64`).
pub fn apply_tier_pixel_effect(
    rgb: [u8; 3],
    active_fx: SpriteTierEffect,
    color_remapped: bool,
    x_norm: f32,
    y_norm: f32,
    total_time: f32,
    shiny_sweep: f32,
) -> [u8; 3] {
    if active_fx == SpriteTierEffect::None {
        return rgb;
    }
    let [mut sr, mut sg, mut sb] = rgb;
    let max_ch = sr.max(sg).max(sb);
    // Preserve dark pixel-art outlines while tinting/gleaming fill pixels.
    if max_ch < 64 {
        return rgb;
    }
    match active_fx {
        SpriteTierEffect::Rainbow => {
            let hue = (x_norm * 240.0 + y_norm * 140.0 + total_time * 150.0).rem_euclid(360.0);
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
                let strength = ((1.0 - dist / 0.18).powi(2) * 0.72).clamp(0.0, 0.72);
                let inv = 1.0 - strength;
                sr = (sr as f32 * inv + 255.0 * strength).round().min(255.0) as u8;
                sg = (sg as f32 * inv + 250.0 * strength).round().min(255.0) as u8;
                sb = (sb as f32 * inv + 210.0 * strength).round().min(255.0) as u8;
            }
        }
        SpriteTierEffect::None => {}
    }
    [sr, sg, sb]
}

pub fn hsv_to_rgb(h_deg: f32, s: f32, v: f32) -> [u8; 3] {
    let h = h_deg.rem_euclid(360.0);
    let c = v * s;
    let x = c * (1.0 - ((h / 60.0) % 2.0 - 1.0).abs());
    let m = v - c;
    let (r1, g1, b1) = match h as u32 {
        0..=59 => (c, x, 0.0),
        60..=119 => (x, c, 0.0),
        120..=179 => (0.0, c, x),
        180..=239 => (0.0, x, c),
        240..=299 => (x, 0.0, c),
        _ => (c, 0.0, x),
    };
    [
        ((r1 + m) * 255.0).round().clamp(0.0, 255.0) as u8,
        ((g1 + m) * 255.0).round().clamp(0.0, 255.0) as u8,
        ((b1 + m) * 255.0).round().clamp(0.0, 255.0) as u8,
    ]
}

fn four_point_star_path(cx: f32, cy: f32, r: f32) -> Option<Path> {
    let inner = r * 0.30;
    let mut pb = PathBuilder::new();
    pb.move_to(cx, cy - r);
    pb.line_to(cx + inner, cy - inner);
    pb.line_to(cx + r, cy);
    pb.line_to(cx + inner, cy + inner);
    pb.line_to(cx, cy + r);
    pb.line_to(cx - inner, cy + inner);
    pb.line_to(cx - r, cy);
    pb.line_to(cx - inner, cy - inner);
    pb.close();
    pb.finish()
}

fn fill_path_mut(pixmap: &mut PixmapMut<'_>, path: &Path, color: Color, xf: Transform) {
    let mut paint = Paint::default();
    paint.set_color(color);
    paint.anti_alias = true;
    pixmap.fill_path(path, &paint, FillRule::Winding, xf, None);
}

fn stroke_path_mut(
    pixmap: &mut PixmapMut<'_>,
    path: &Path,
    color: Color,
    width: f32,
    xf: Transform,
) {
    let mut paint = Paint::default();
    paint.set_color(color);
    paint.anti_alias = true;
    let stroke = Stroke {
        width,
        line_cap: LineCap::Round,
        line_join: LineJoin::Round,
        ..Stroke::default()
    };
    pixmap.stroke_path(path, &paint, &stroke, xf, None);
}

/// Draws the animated Rainbow prism star aura in 160x160 virtual coordinates transformed by `xf`.
pub fn draw_rainbow_aura_into(
    pixmap: &mut PixmapMut<'_>,
    t: f32,
    xf: Transform,
    outline: [u8; 4],
) {
    let spots = [
        (36.0_f32, 62.0_f32, 0.0_f32),
        (126.0, 56.0, 90.0),
        (46.0, 118.0, 180.0),
        (120.0, 112.0, 270.0),
    ];
    for (i, (bx, by, hue_off)) in spots.iter().enumerate() {
        let phase = (t * 0.9 + i as f32 * 0.25).rem_euclid(1.0);
        let pulse = (phase * std::f32::consts::PI).sin();
        if pulse < 0.08 {
            continue;
        }
        let x = bx + (t * 2.1 + i as f32 * 1.7).sin() * 4.5;
        let y = by - phase * 10.0;
        let sz = 2.6 + pulse * 3.4;
        let [r, g, b] = hsv_to_rgb((t * 110.0 + hue_off).rem_euclid(360.0), 0.82, 1.0);
        let alpha = (pulse * 225.0).round() as u8;
        let fill = Color::from_rgba8(r, g, b, alpha);
        let stroke = Color::from_rgba8(
            outline[0],
            outline[1],
            outline[2],
            (pulse * 170.0).round() as u8,
        );
        if let Some(star) = four_point_star_path(x, y, sz) {
            fill_path_mut(pixmap, &star, fill, xf);
            stroke_path_mut(pixmap, &star, stroke, 0.9, xf);
        }
    }
}

/// Draws the animated Shiny golden sparkles in 160x160 virtual coordinates transformed by `xf`.
pub fn draw_shiny_sparkles_into(
    pixmap: &mut PixmapMut<'_>,
    t: f32,
    xf: Transform,
    outline: [u8; 4],
) {
    let spots = [
        (38.0_f32, 46.0_f32, 0.0_f32, 6.2_f32),
        (124.0, 42.0, 0.22, 7.0),
        (32.0, 102.0, 0.48, 5.4),
        (128.0, 96.0, 0.70, 5.8),
        (80.0, 26.0, 0.86, 5.5),
    ];
    for (x, y, phase_off, max_sz) in spots {
        let phase = (t * 0.85 + phase_off).rem_euclid(1.0);
        let pulse = if phase < 0.55 {
            (phase / 0.55 * std::f32::consts::PI).sin().powf(1.3)
        } else {
            0.0
        };
        if pulse < 0.06 {
            continue;
        }
        let sz = 1.8 + pulse * max_sz;
        let alpha = (pulse * 250.0).round() as u8;
        let gold = Color::from_rgba8(255, 232, 118, alpha);
        let core = Color::from_rgba8(255, 255, 244, alpha);
        let stroke = Color::from_rgba8(
            outline[0],
            outline[1],
            outline[2],
            (pulse * 185.0).round() as u8,
        );
        if let Some(star) = four_point_star_path(x, y, sz) {
            fill_path_mut(pixmap, &star, gold, xf);
            stroke_path_mut(pixmap, &star, stroke, 1.0, xf);
        }
        if let Some(inner) = four_point_star_path(x, y, sz * 0.45) {
            fill_path_mut(pixmap, &inner, core, xf);
        }
    }
}
