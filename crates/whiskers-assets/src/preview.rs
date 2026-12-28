use std::collections::HashMap;
use std::path::Path;

use tiny_skia::{PixmapMut, Transform};

use crate::{
    CharacterManifest, DEFAULT_CHARACTER_ID, OutfitMode, PaletteRemapEntry, SkinManifest,
    SpriteSheet, SpriteTierEffect, apply_tier_pixel_effect, build_palette_remap, builtin,
    default_character_search_dirs, draw_rainbow_aura_into, draw_shiny_sparkles_into,
    parse_hex_remap_table, shiny_sweep_phase, user_characters_dir,
};

const VIRTUAL_AURA_SIZE: f32 = 160.0;

/// Lightweight idle-only character assets loaded on demand by the UI for crisp pixel-art previews.
#[derive(Debug, Clone)]
pub struct CharacterPreviewAssets {
    pub manifest: CharacterManifest,
    pub skin_manifest: SkinManifest,
    pub base_idle: Option<SpriteSheet>,
    pub outfit_idles: HashMap<String, SpriteSheet>,
    pub accessories: HashMap<String, SpriteSheet>,
}

impl CharacterPreviewAssets {
    /// Returns `(has_rainbow, has_shiny)` across the given wardrobe loadout.
    pub fn loadout_tier_effects(
        &self,
        outfit_id: &str,
        accessory_id: &str,
        color_id: &str,
    ) -> (bool, bool) {
        let w = &self.manifest.wardrobe;
        let tiers = [
            w.outfit_tier(outfit_id),
            w.accessory_tier(accessory_id),
            w.color_tier(color_id),
        ];
        (
            tiers.iter().any(|t| t.is_rainbow()),
            tiers.iter().any(|t| t.is_shiny()),
        )
    }

    /// Returns `true` if any item in the loadout has an animated prestige tier (`Rainbow` or `Shiny`).
    pub fn loadout_has_animated_tier(
        &self,
        outfit_id: &str,
        accessory_id: &str,
        color_id: &str,
    ) -> bool {
        let (has_rainbow, has_shiny) = self.loadout_tier_effects(outfit_id, accessory_id, color_id);
        has_rainbow || has_shiny
    }

    /// Returns `true` if the given accessory has an animated prestige tier (`Rainbow` or `Shiny`).
    pub fn accessory_is_animated(&self, accessory_id: &str) -> bool {
        self.manifest
            .wardrobe
            .accessory_tier(accessory_id)
            .is_animated()
    }

    /// Renders frame 0 of the character's `idle` animation with the specified wardrobe loadout
    /// into a premultiplied RGBA8 buffer of size `out_w x out_h` using nearest-neighbor scaling.
    pub fn render_idle_rgba(
        &self,
        outfit_id: &str,
        accessory_id: &str,
        color_id: &str,
        out_w: u32,
        out_h: u32,
    ) -> Vec<u8> {
        self.render_idle_rgba_at(outfit_id, accessory_id, color_id, out_w, out_h, 0.0)
    }

    /// Renders frame 0 of the character's `idle` animation at animation timestamp `total_time`,
    /// including animated Rainbow/Shiny pixel shaders and prestige aura particles.
    pub fn render_idle_rgba_at(
        &self,
        outfit_id: &str,
        accessory_id: &str,
        color_id: &str,
        out_w: u32,
        out_h: u32,
        total_time: f32,
    ) -> Vec<u8> {
        let w = out_w.max(1) as usize;
        let h = out_h.max(1) as usize;
        let mut dst = vec![0u8; w * h * 4];

        let wardrobe = &self.manifest.wardrobe;
        let outfit_spec = wardrobe.find_outfit(outfit_id);
        let replace_sheet = outfit_spec
            .filter(|o| o.mode == OutfitMode::Replace)
            .and_then(|o| self.outfit_idles.get(&o.id));

        let (base_sheet, from_replace_outfit) = match replace_sheet {
            Some(sheet) => (Some(sheet), true),
            None => (self.base_idle.as_ref(), false),
        };

        let Some(sheet) = base_sheet else {
            return dst;
        };

        let remap = build_palette_remap(
            &self.manifest,
            &self.skin_manifest,
            from_replace_outfit,
            color_id,
        );
        let color_fx = SpriteTierEffect::from_tier(wardrobe.color_tier(color_id));
        let outfit_fx = SpriteTierEffect::from_tier(wardrobe.outfit_tier(outfit_id));
        let base_fx = if from_replace_outfit {
            outfit_fx
        } else {
            SpriteTierEffect::None
        };
        let outfit_diff_base = if from_replace_outfit && base_fx != SpriteTierEffect::None {
            self.base_idle.as_ref()
        } else {
            None
        };
        blit_frame_nearest(
            &mut dst,
            (w, h),
            sheet,
            (0, 0),
            &remap,
            base_fx,
            color_fx,
            outfit_diff_base,
            total_time,
        );

        // Composite Overlay-mode outfit on top of the active skin sprite.
        if let Some(spec) = outfit_spec.filter(|o| o.mode == OutfitMode::Overlay)
            && let Some(overlay_sheet) = self.outfit_idles.get(&spec.id)
        {
            blit_frame_nearest(
                &mut dst,
                (w, h),
                overlay_sheet,
                (0, 0),
                &[],
                outfit_fx,
                SpriteTierEffect::None,
                None,
                total_time,
            );
        }

        // Composite wardrobe accessory using its `idle` frame-0 anchor offset.
        if let Some(acc_spec) = wardrobe.find_accessory(accessory_id) {
            let hidden = acc_spec.hidden_animations.iter().any(|a| a == "idle");
            if !hidden {
                let anchor_offset = match acc_spec.anchor.as_deref() {
                    Some(anchor_name) => wardrobe
                        .anchors
                        .get(anchor_name)
                        .map(|a| a.offset_for("idle", 0))
                        .unwrap_or(Some((0, 0))),
                    None => Some((0, 0)),
                };
                if let Some(offset) = anchor_offset
                    && let Some(acc_sheet) = self.accessories.get(&acc_spec.id)
                {
                    let acc_fx = SpriteTierEffect::from_tier(wardrobe.accessory_tier(&acc_spec.id));
                    blit_frame_nearest(
                        &mut dst,
                        (w, h),
                        acc_sheet,
                        offset,
                        &[],
                        acc_fx,
                        SpriteTierEffect::None,
                        None,
                        total_time,
                    );
                }
            }
        }

        let (has_rainbow, has_shiny) = self.loadout_tier_effects(outfit_id, accessory_id, color_id);
        if (has_rainbow || has_shiny)
            && let Some(mut pm) = PixmapMut::from_bytes(&mut dst, w as u32, h as u32)
        {
            let xf = Transform::from_scale(
                w as f32 / VIRTUAL_AURA_SIZE,
                h as f32 / VIRTUAL_AURA_SIZE,
            );
            let outline = self.skin_manifest.palette.outline;
            if has_rainbow {
                draw_rainbow_aura_into(&mut pm, total_time, xf, outline);
            }
            if has_shiny {
                draw_shiny_sparkles_into(&mut pm, total_time, xf, outline);
            }
        }

        dst
    }

    /// Renders a zoomed, centered nearest-neighbor thumbnail of a single accessory sprite
    /// cropped tightly around its non-transparent pixels.
    pub fn render_accessory_thumbnail_rgba(
        &self,
        accessory_id: &str,
        out_size: u32,
    ) -> Option<Vec<u8>> {
        self.render_accessory_thumbnail_rgba_at(accessory_id, out_size, 0.0)
    }

    /// Renders a zoomed, centered nearest-neighbor thumbnail of a single accessory sprite at
    /// animation timestamp `total_time`, including Rainbow/Shiny shaders and aura sparkles.
    pub fn render_accessory_thumbnail_rgba_at(
        &self,
        accessory_id: &str,
        out_size: u32,
        total_time: f32,
    ) -> Option<Vec<u8>> {
        let sheet = self.accessories.get(accessory_id)?;
        let fw = sheet.frame_width as usize;
        let fh = sheet.frame_height as usize;
        let sheet_w = sheet.width as usize;
        if fw == 0 || fh == 0 {
            return None;
        }

        let mut min_x = fw;
        let mut min_y = fh;
        let mut max_x = 0usize;
        let mut max_y = 0usize;
        for sy in 0..fh {
            for sx in 0..fw {
                let off = (sy * sheet_w + sx) * 4;
                if off + 3 < sheet.rgba_premultiplied.len()
                    && sheet.rgba_premultiplied[off + 3] > 0
                {
                    min_x = min_x.min(sx);
                    min_y = min_y.min(sy);
                    max_x = max_x.max(sx);
                    max_y = max_y.max(sy);
                }
            }
        }
        if min_x > max_x || min_y > max_y {
            return None;
        }

        let bbox_w = max_x - min_x + 1;
        let bbox_h = max_y - min_y + 1;
        let side = bbox_w.max(bbox_h);
        let pad = (side / 5).max(2);
        let crop_side = side + pad * 2;
        let cx = min_x as f32 + bbox_w as f32 * 0.5;
        let cy = min_y as f32 + bbox_h as f32 * 0.5;
        let crop_x0 = (cx - crop_side as f32 * 0.5).round() as i32;
        let crop_y0 = (cy - crop_side as f32 * 0.5).round() as i32;

        let tier = self.manifest.wardrobe.accessory_tier(accessory_id);
        let acc_fx = SpriteTierEffect::from_tier(tier);
        let shiny_sweep = shiny_sweep_phase(total_time);

        let out = out_size.max(1) as usize;
        let inv_out = 1.0 / (out as f32);
        let mut dst = vec![0u8; out * out * 4];
        for dy in 0..out {
            let sy_i = crop_y0 + (dy * crop_side / out) as i32;
            if sy_i < 0 || sy_i >= fh as i32 {
                continue;
            }
            let sy = sy_i as usize;
            let y_norm = dy as f32 * inv_out;
            for dx in 0..out {
                let sx_i = crop_x0 + (dx * crop_side / out) as i32;
                if sx_i < 0 || sx_i >= fw as i32 {
                    continue;
                }
                let src_off = (sy * sheet_w + sx_i as usize) * 4;
                let dst_off = (dy * out + dx) * 4;
                if src_off + 4 <= sheet.rgba_premultiplied.len() {
                    let mut sr = sheet.rgba_premultiplied[src_off];
                    let mut sg = sheet.rgba_premultiplied[src_off + 1];
                    let mut sb = sheet.rgba_premultiplied[src_off + 2];
                    let sa = sheet.rgba_premultiplied[src_off + 3];
                    if sa == 255 && acc_fx != SpriteTierEffect::None {
                        [sr, sg, sb] = apply_tier_pixel_effect(
                            [sr, sg, sb],
                            acc_fx,
                            false,
                            dx as f32 * inv_out,
                            y_norm,
                            total_time,
                            shiny_sweep,
                        );
                    }
                    dst[dst_off] = sr;
                    dst[dst_off + 1] = sg;
                    dst[dst_off + 2] = sb;
                    dst[dst_off + 3] = sa;
                }
            }
        }

        if tier.is_animated()
            && let Some(mut pm) = PixmapMut::from_bytes(&mut dst, out as u32, out as u32)
        {
            let xf = Transform::from_scale(
                out as f32 / VIRTUAL_AURA_SIZE,
                out as f32 / VIRTUAL_AURA_SIZE,
            );
            let outline = self.skin_manifest.palette.outline;
            if tier.is_rainbow() {
                draw_rainbow_aura_into(&mut pm, total_time, xf, outline);
            }
            if tier.is_shiny() {
                draw_shiny_sparkles_into(&mut pm, total_time, xf, outline);
            }
        }

        Some(dst)
    }

    /// Returns up to 2 representative RGB swatch colors for a color variant (deterministic).
    pub fn color_swatch_rgbs(&self, color_id: &str) -> Vec<[u8; 3]> {
        let Some(spec) = self.manifest.wardrobe.find_color(color_id) else {
            return Vec::new();
        };
        if spec.remap.is_empty() {
            return Vec::new();
        }
        let mut targets: Vec<[u8; 3]> = parse_hex_remap_table(&spec.remap)
            .into_iter()
            .map(|(_, dst)| dst)
            .collect();
        targets.sort_unstable();
        targets.dedup();
        if targets.len() <= 2 {
            return targets;
        }
        // Pick the most vivid/saturated color first, then the most distinct second color.
        let saturation = |c: [u8; 3]| -> i32 {
            let max = c[0].max(c[1]).max(c[2]) as i32;
            let min = c[0].min(c[1]).min(c[2]) as i32;
            let lum = (c[0] as i32 + c[1] as i32 + c[2] as i32) / 3;
            // Prefer vibrant mid-bright tones over near-black outlines.
            (max - min) * 2 + lum.min(200)
        };
        targets.sort_by(|a, b| saturation(*b).cmp(&saturation(*a)).then_with(|| a.cmp(b)));
        let primary = targets[0];
        let secondary = targets[1..]
            .iter()
            .copied()
            .max_by_key(|c| {
                let dr = c[0] as i32 - primary[0] as i32;
                let dg = c[1] as i32 - primary[1] as i32;
                let db = c[2] as i32 - primary[2] as i32;
                dr * dr + dg * dg + db * db
            });
        match secondary {
            Some(sec) => vec![primary, sec],
            None => vec![primary],
        }
    }
}

/// Fast loader that decodes only frame-0 `idle` sprites and wardrobe previews for `(character_id, skin_id)`.
pub fn load_character_preview_assets(character_id: &str, skin_id: &str) -> CharacterPreviewAssets {
    let mut search_dirs = default_character_search_dirs();
    if let Some(user_dir) = user_characters_dir() {
        search_dirs.push(user_dir);
    }

    if let Some(assets) = load_preview_from_dirs(&search_dirs, character_id, skin_id) {
        return assets;
    }

    if character_id == "kitten" {
        return builtin::builtin_kitten_preview(skin_id);
    }
    if character_id == DEFAULT_CHARACTER_ID {
        return builtin::builtin_catboy_preview(skin_id);
    }

    // Fallback to default character if requested ID was not found.
    load_preview_from_dirs(&search_dirs, DEFAULT_CHARACTER_ID, skin_id)
        .unwrap_or_else(|| builtin::builtin_catboy_preview(skin_id))
}

fn load_preview_from_dirs(
    search_dirs: &[std::path::PathBuf],
    character_id: &str,
    skin_id: &str,
) -> Option<CharacterPreviewAssets> {
    let mut char_dirs: Vec<std::path::PathBuf> = Vec::new();
    let mut extra_skin_dirs: Vec<std::path::PathBuf> = Vec::new();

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

    // Start from the latest matching full character directory, or built-in manifest for skin-only user overrides.
    let (manifest, primary_char_dir) = if let Some(last_dir) = char_dirs.last() {
        let manifest = CharacterManifest::load_from_dir(last_dir).ok()?;
        (manifest, Some(last_dir.clone()))
    } else if !extra_skin_dirs.is_empty()
        && (character_id == DEFAULT_CHARACTER_ID || character_id == "kitten")
    {
        let mut base = if character_id == "kitten" {
            builtin::builtin_kitten_preview(skin_id)
        } else {
            builtin::builtin_catboy_preview(skin_id)
        };
        for extra in &extra_skin_dirs {
            let sdir = extra.join("skins").join(skin_id);
            if sdir.is_dir()
                && sdir.join("manifest.toml").exists()
                && let Ok(mut sm) = SkinManifest::load_from_dir(&sdir)
            {
                sm.inherit_animations(&base.manifest);
                if let Some(sheet) =
                    load_idle_sheet_for_skin(&sm, &base.manifest, Some(&sdir), Some(extra))
                {
                    base.base_idle = Some(sheet);
                }
                base.skin_manifest = sm;
            }
        }
        return Some(base);
    } else {
        return None;
    };

    // Resolve requested skin directory across all matching character & skin-only dirs (later overrides earlier).
    let mut resolved_skin: Option<(SkinManifest, std::path::PathBuf, Option<std::path::PathBuf>)> =
        None;
    let candidate_roots: Vec<&Path> = char_dirs
        .iter()
        .chain(extra_skin_dirs.iter())
        .map(|p| p.as_path())
        .collect();

    for want_id in [skin_id, manifest.character.default_skin.as_str()] {
        for &root in &candidate_roots {
            let skins_root = root.join("skins");
            let Ok(entries) = std::fs::read_dir(&skins_root) else {
                continue;
            };
            for entry in entries.flatten() {
                let sdir = entry.path();
                if !sdir.is_dir() || !sdir.join("manifest.toml").exists() {
                    continue;
                }
                if let Ok(mut sm) = SkinManifest::load_from_dir(&sdir)
                    && sm.skin.id == want_id
                {
                    sm.inherit_animations(&manifest);
                    resolved_skin = Some((sm, sdir, Some(root.to_path_buf())));
                }
            }
        }
        if resolved_skin.is_some() {
            break;
        }
    }

    let (skin_manifest, base_idle) = if let Some((sm, sdir, owner_dir)) = resolved_skin {
        let idle = load_idle_sheet_for_skin(
            &sm,
            &manifest,
            Some(&sdir),
            owner_dir.as_deref().or(primary_char_dir.as_deref()),
        );
        (sm, idle)
    } else {
        let sm = SkinManifest {
            skin: crate::SkinMeta {
                id: manifest.character.default_skin.clone(),
                name: "Default".to_string(),
                name_pl: Some("Domyślna".to_string()),
                name_en: Some("Default".to_string()),
                names: crate::manifest::default_skin_localized_names(),
                author: manifest.character.author.clone(),
                version: manifest.character.version.clone(),
            },
            palette: manifest.palette,
            animations: manifest.animations.clone(),
            outfit_remap: HashMap::new(),
        };
        let idle = load_idle_sheet_for_skin(&sm, &manifest, None, primary_char_dir.as_deref());
        (sm, idle)
    };

    // Load idle sheet for each wardrobe outfit and base sprite for each wardrobe accessory.
    let mut outfit_idles = HashMap::new();
    let mut accessories = HashMap::new();
    let (default_fw, default_fh) = idle_frame_size(&manifest);

    for char_dir in &char_dirs {
        for spec in &manifest.wardrobe.outfits {
            let Some(rel_dir) = &spec.dir else {
                continue;
            };
            let outfit_dir = char_dir.join(rel_dir);
            if let Some(sheet) = load_outfit_idle(&outfit_dir, &manifest) {
                outfit_idles.insert(spec.id.clone(), sheet);
            }
        }
        for spec in &manifest.wardrobe.accessories {
            let Some(rel_sprite) = &spec.sprite else {
                continue;
            };
            let path = char_dir.join(rel_sprite);
            if path.exists()
                && let Ok(sheet) = SpriteSheet::load_path(&path, default_fw, default_fh, 1)
            {
                accessories.insert(spec.id.clone(), sheet);
            }
        }
    }

    Some(CharacterPreviewAssets {
        manifest,
        skin_manifest,
        base_idle,
        outfit_idles,
        accessories,
    })
}

fn idle_frame_size(manifest: &CharacterManifest) -> (u32, u32) {
    let base = manifest.base_size();
    let spec = manifest
        .animations
        .get("idle")
        .or_else(|| manifest.animations.values().next());
    let fw = spec.and_then(|a| a.frame_width).unwrap_or(base.0);
    let fh = spec.and_then(|a| a.frame_height).unwrap_or(base.1);
    (fw, fh)
}

fn load_idle_sheet_for_skin(
    skin: &SkinManifest,
    character: &CharacterManifest,
    skin_dir: Option<&Path>,
    char_dir: Option<&Path>,
) -> Option<SpriteSheet> {
    let spec = skin
        .animations
        .get("idle")
        .or_else(|| character.animations.get("idle"))
        .or_else(|| skin.animations.values().next())
        .or_else(|| character.animations.values().next())?;
    let rel = spec.sprite_sheet.as_deref()?;
    let path = skin_dir
        .map(|d| d.join(rel))
        .filter(|p| p.exists())
        .or_else(|| char_dir.map(|d| d.join(rel)).filter(|p| p.exists()))?;
    let base = character.base_size();
    let fw = spec.frame_width.unwrap_or(base.0);
    let fh = spec.frame_height.unwrap_or(base.1);
    SpriteSheet::load_path(&path, fw, fh, spec.frames).ok()
}

fn load_outfit_idle(outfit_dir: &Path, manifest: &CharacterManifest) -> Option<SpriteSheet> {
    if !outfit_dir.is_dir() {
        return None;
    }
    let spec = manifest
        .animations
        .get("idle")
        .or_else(|| manifest.animations.values().next());
    let frames = spec.map(|s| s.frames).unwrap_or(1);
    let (fw, fh) = idle_frame_size(manifest);
    for ext in ["svg", "png"] {
        let candidate = outfit_dir.join(format!("idle.{ext}"));
        if candidate.exists()
            && let Ok(sheet) = SpriteSheet::load_path(&candidate, fw, fh, frames)
        {
            return Some(sheet);
        }
    }
    None
}

#[allow(clippy::too_many_arguments)]
fn blit_frame_nearest(
    dst: &mut [u8],
    (dst_w, dst_h): (usize, usize),
    sheet: &SpriteSheet,
    (x_offset_src, y_offset_src): (i32, i32),
    remap: &[PaletteRemapEntry],
    tier_effect: SpriteTierEffect,
    remap_tier_effect: SpriteTierEffect,
    outfit_diff_base: Option<&SpriteSheet>,
    total_time: f32,
) {
    let fw = sheet.frame_width as usize;
    let fh = sheet.frame_height as usize;
    let sheet_w = sheet.width as usize;
    if fw == 0 || fh == 0 {
        return;
    }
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
            let sx_i = (dx * fw / dst_w) as i32 - x_offset_src;
            if sx_i < 0 || sx_i >= fw as i32 {
                continue;
            }
            let sx = sx_i as usize;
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
                        sx as f32 * inv_fw,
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

#[cfg(test)]
mod tests;
