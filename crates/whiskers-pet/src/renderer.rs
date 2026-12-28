mod effects;
mod sprite_blit;
#[cfg(target_os = "linux")]
mod tray_icon;

#[cfg(test)]
mod tests;

#[cfg(target_os = "linux")]
pub use tray_icon::render_tray_icon_argb32;

use tiny_skia::{Color, Path, Pixmap, Transform};
use whiskers_assets::{OutfitMode, ResolvedCharacter, SpriteSheet, SpriteTierEffect};
use whiskers_core::{BubbleKind, Facing, Language, PetAnimationFrame, PetState};
use whiskers_platform::InputRect;

use crate::gfx::{ellipse_path, fill_and_stroke, fill_path, rgba};

use self::effects::{draw_cardboard_box_back_into, draw_cardboard_box_front_into};
use self::sprite_blit::{animation_fallbacks, blit_sprite_frame, build_palette_remap};

pub const BASE_SIZE: u32 = 160;

#[derive(Debug, Clone, PartialEq)]
struct FrameSignature {
    state: PetState,
    facing: Facing,
    grounded: bool,
    opacity_q: u8,
    bubble: Option<BubbleKind>,
    coin_popup_q: Option<(u32, u8)>,
    laser_q: Option<(i16, i16)>,
    ball_q: Option<(i16, i16, i16)>,
    outfit: String,
    accessory: String,
    color_variant: String,
    sprite_frame_idx: Option<u32>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct InputMaskKey {
    state: PetState,
    facing: Facing,
    has_bubble: bool,
    has_laser: bool,
    has_ball: bool,
    sprite_frame_idx: Option<u32>,
}

const INPUT_MASK_REFRESH_INTERVAL: u8 = 4;

/// Pre-built shadow paths reused across frames.
struct StaticPaths {
    shadow_30: Path,
    shadow_36: Path,
    shadow_40: Path,
    shadow_44: Path,
}

impl StaticPaths {
    fn new() -> Self {
        Self {
            shadow_30: ellipse_path(80.0, 149.0, 30.0, 6.5).expect("shadow_30"),
            shadow_36: ellipse_path(80.0, 149.0, 36.0, 6.5).expect("shadow_36"),
            shadow_40: ellipse_path(80.0, 149.0, 40.0, 6.5).expect("shadow_40"),
            shadow_44: ellipse_path(80.0, 149.0, 44.0, 6.5).expect("shadow_44"),
        }
    }
}

/// Pixel-art / sprite-sheet desktop pet renderer backed by `tiny-skia`.
///
/// Renders any character pack (built-in pixel-art Catboy Concept #5 with full wardrobe
/// outfits, accessories & color variants, built-in pixel-art Kitten with 3 coat skins,
/// and any external user character pack) with crisp nearest-neighbor scaling.
pub struct PetRenderer {
    pixmap: Pixmap,
    scale: f32,
    surface_scale: f32,
    logical_width: u32,
    logical_height: u32,
    language: Language,
    character: ResolvedCharacter,
    static_paths: StaticPaths,
    last_signature: Option<FrameSignature>,
    cached_input_rects: Vec<InputRect>,
    last_mask_key: Option<InputMaskKey>,
    frames_since_mask: u8,
}

impl PetRenderer {
    pub fn new(scale: f32, character: ResolvedCharacter) -> Self {
        let scale = scale.clamp(0.2, 4.0);
        let (base_w, base_h) = character.base_size();
        let logical_width = ((base_w as f32) * scale).round().max(1.0) as u32;
        let logical_height = ((base_h as f32) * scale).round().max(1.0) as u32;
        let pixmap = Pixmap::new(logical_width, logical_height).expect("valid pixmap dimensions");
        Self {
            pixmap,
            scale,
            surface_scale: 1.0,
            logical_width,
            logical_height,
            language: Language::default(),
            character,
            static_paths: StaticPaths::new(),
            last_signature: None,
            cached_input_rects: Vec::new(),
            last_mask_key: None,
            frames_since_mask: 0,
        }
    }

    fn rebuild_pixmap_if_needed(&mut self) {
        let (base_w, base_h) = self.character.base_size();
        self.logical_width = ((base_w as f32) * self.scale).round().max(1.0) as u32;
        self.logical_height = ((base_h as f32) * self.scale).round().max(1.0) as u32;
        let buf_w = ((self.logical_width as f32) * self.surface_scale)
            .round()
            .max(1.0) as u32;
        let buf_h = ((self.logical_height as f32) * self.surface_scale)
            .round()
            .max(1.0) as u32;
        if (buf_w != self.pixmap.width() || buf_h != self.pixmap.height())
            && let Some(pm) = Pixmap::new(buf_w, buf_h)
        {
            self.pixmap = pm;
        }
    }

    pub fn set_language(&mut self, language: Language) {
        if self.language == language {
            return;
        }
        self.language = language;
        self.last_signature = None;
        self.invalidate_input_mask();
    }

    pub fn set_character(&mut self, character: ResolvedCharacter) {
        self.character = character;
        self.rebuild_pixmap_if_needed();
        self.last_signature = None;
        self.invalidate_input_mask();
    }

    pub fn set_scale(&mut self, scale: f32) {
        let scale = scale.clamp(0.2, 4.0);
        if (self.scale - scale).abs() < 1e-4 {
            return;
        }
        self.scale = scale;
        self.rebuild_pixmap_if_needed();
        self.last_signature = None;
        self.invalidate_input_mask();
    }

    pub fn set_surface_scale(&mut self, surface_scale: f32) {
        let surface_scale = surface_scale.clamp(1.0, 4.0);
        if (self.surface_scale - surface_scale).abs() < 1e-3 {
            return;
        }
        self.surface_scale = surface_scale;
        self.rebuild_pixmap_if_needed();
        self.last_signature = None;
        self.invalidate_input_mask();
    }

    /// Logical surface width in desktop coordinates.
    pub fn width(&self) -> u32 {
        self.logical_width
    }

    /// Logical surface height in desktop coordinates.
    pub fn height(&self) -> u32 {
        self.logical_height
    }

    /// Physical pixel buffer width (equal to `width()` when `surface_scale == 1.0`).
    pub fn buffer_width(&self) -> u32 {
        self.pixmap.width()
    }

    /// Physical pixel buffer height (equal to `height()` when `surface_scale == 1.0`).
    pub fn buffer_height(&self) -> u32 {
        self.pixmap.height()
    }

    pub fn data(&self) -> &[u8] {
        self.pixmap.data()
    }

    pub fn clear_transparent(&mut self) {
        self.pixmap.fill(Color::TRANSPARENT);
        self.last_signature = None;
        self.invalidate_input_mask();
    }

    fn invalidate_input_mask(&mut self) {
        self.cached_input_rects.clear();
        self.last_mask_key = None;
        self.frames_since_mask = 0;
    }

    fn equipped_tier_effects(&self, frame: &PetAnimationFrame) -> (bool, bool) {
        let w = &self.character.manifest.wardrobe;
        let tiers = [
            w.outfit_tier(&frame.outfit),
            w.accessory_tier(&frame.accessory),
            w.color_tier(&frame.color_variant),
        ];
        let has_rainbow = tiers.iter().any(|t| t.is_rainbow());
        let has_shiny = tiers.iter().any(|t| t.is_shiny());
        (has_rainbow, has_shiny)
    }

    /// Returns `true` if `frame` requires re-rendering and presenting to the display server.
    pub fn needs_render(&self, frame: &PetAnimationFrame, render_due: bool) -> bool {
        let sig = self.frame_signature(frame);
        if self.last_signature.as_ref() != Some(&sig) {
            return true;
        }
        if sig.sprite_frame_idx.is_some() {
            let (has_rainbow, has_shiny) = self.equipped_tier_effects(frame);
            let has_animated_overlay = frame.bubble.is_some()
                || frame.coin_popup.is_some()
                || frame.laser_dot_local.is_some()
                || has_rainbow
                || has_shiny;
            return has_animated_overlay && render_due;
        }
        render_due
    }

    fn resolve_sheet_for_frame<'a>(
        &'a self,
        frame: &'a PetAnimationFrame,
    ) -> Option<(&'a str, &'a SpriteSheet, bool)> {
        let anim_name = frame.state.animation_name();
        let extra_fallbacks = frame.state.animation_fallbacks();

        // Ordered candidate chain: primary -> declarative fallbacks -> built-in fallbacks -> "idle".
        let mut candidates: Vec<&'a str> = Vec::with_capacity(2 + extra_fallbacks.len() + 4);
        candidates.push(anim_name);
        for fb in extra_fallbacks {
            let s = fb.as_str();
            if !candidates.contains(&s) {
                candidates.push(s);
            }
        }
        for &fb in animation_fallbacks(anim_name) {
            if !candidates.contains(&fb) {
                candidates.push(fb);
            }
        }
        if !candidates.contains(&"idle") {
            candidates.push("idle");
        }

        // If the equipped outfit uses `Replace` mode, load its full replacement animation sheet.
        if let Some(outfit_spec) = self.character.manifest.wardrobe.find_outfit(&frame.outfit) {
            if outfit_spec.mode == OutfitMode::Replace {
                if let Some(outfit_anims) = self.character.wardrobe.outfits.get(&outfit_spec.id) {
                    if let Some(sheet) = outfit_anims.get(anim_name) {
                        return Some((anim_name, sheet, true));
                    }
                    // For states like `sleep` or `in_box`, intentionally fall through to the skin's dedicated sheet.
                    if !matches!(anim_name, "sleep" | "in_box") {
                        for &candidate in &candidates {
                            if let Some(sheet) = outfit_anims.get(candidate) {
                                return Some((candidate, sheet, true));
                            }
                        }
                    }
                }
            }
        }

        for &candidate in &candidates {
            if let Some(sheet) = self.character.skin.sheets.get(candidate) {
                return Some((candidate, sheet, false));
            }
        }
        self.character
            .skin
            .sheets
            .iter()
            .next()
            .map(|(k, v)| (k.as_str(), v, false))
    }

    fn resolve_overlay_outfit_sheet(
        &self,
        frame: &PetAnimationFrame,
        resolved_anim: &str,
    ) -> Option<&SpriteSheet> {
        let spec = self.character.manifest.wardrobe.find_outfit(&frame.outfit)?;
        if spec.mode != OutfitMode::Overlay {
            return None;
        }
        let anims = self.character.wardrobe.outfits.get(&spec.id)?;
        anims.get(resolved_anim)
    }

    fn sprite_frame_index(&self, frame: &PetAnimationFrame) -> Option<u32> {
        let (resolved_name, sheet, _) = self.resolve_sheet_for_frame(frame)?;
        let spec = self
            .character
            .skin
            .manifest
            .animations
            .get(resolved_name)
            .or_else(|| self.character.manifest.animations.get(resolved_name));
        let fps = spec.map(|a| a.fps).unwrap_or(6.0).max(0.5);
        let looping = spec.map(|a| a.looping).unwrap_or(true);
        let raw_idx = (frame.state_time * fps) as u32;
        let count = sheet.frame_count.max(1);
        let idx = if looping {
            raw_idx % count
        } else {
            raw_idx.min(count - 1)
        };
        Some(idx)
    }

    fn frame_signature(&self, frame: &PetAnimationFrame) -> FrameSignature {
        FrameSignature {
            state: frame.state.clone(),
            facing: frame.facing,
            grounded: frame.grounded,
            opacity_q: (frame.opacity.clamp(0.0, 1.0) * 255.0).round() as u8,
            bubble: frame.bubble.clone(),
            coin_popup_q: frame
                .coin_popup
                .map(|p| (p.amount, (p.progress.clamp(0.0, 1.0) * 100.0).round() as u8)),
            laser_q: frame
                .laser_dot_local
                .map(|p| ((p.x * 2.0).round() as i16, (p.y * 2.0).round() as i16)),
            ball_q: frame.yarn_ball_local.map(|(p, spin)| {
                (
                    (p.x * 2.0).round() as i16,
                    (p.y * 2.0).round() as i16,
                    (spin * 20.0).round() as i16,
                )
            }),
            outfit: frame.outfit.clone(),
            accessory: frame.accessory.clone(),
            color_variant: frame.color_variant.clone(),
            sprite_frame_idx: self.sprite_frame_index(frame),
        }
    }

    pub fn render(&mut self, frame: &PetAnimationFrame) {
        self.last_signature = Some(self.frame_signature(frame));
        self.pixmap.fill(Color::TRANSPARENT);

        let (base_w, base_h) = self.character.base_size();
        let base_xf = Transform::from_scale(
            self.pixmap.width() as f32 / base_w.max(1) as f32,
            self.pixmap.height() as f32 / base_h.max(1) as f32,
        );
        let palette = self.character.skin.manifest.palette;
        let outline = rgba(palette.outline);
        let box_xf = Transform::from_scale(
            self.pixmap.width() as f32 / BASE_SIZE as f32,
            self.pixmap.height() as f32 / BASE_SIZE as f32,
        );

        // 1. Subtle ground shadow (hidden while mid-air or perching on a window titlebar).
        if frame.grounded && !matches!(frame.state, PetState::PerchingOnWindow) {
            let shadow_path = match &frame.state {
                PetState::Sitting
                | PetState::SustainedAction { .. }
                | PetState::Sulking
                | PetState::FocusWorking => &self.static_paths.shadow_36,
                PetState::InBox => &self.static_paths.shadow_44,
                PetState::Landing { hard: true } => &self.static_paths.shadow_40,
                _ => &self.static_paths.shadow_30,
            };
            fill_path(
                &mut self.pixmap,
                shadow_path,
                Color::from_rgba8(20, 16, 36, 55),
                box_xf,
            );
        }

        // 2. Main character sprite-sheet (or minimal neutral placeholder if pack has no PNGs yet).
        let flip_x = frame.facing != self.character.manifest.character.default_facing;

        if let Some(frame_idx) = self.sprite_frame_index(frame) {
            if let Some((resolved_name, sheet_ref, from_outfit)) =
                self.resolve_sheet_for_frame(frame)
            {
                let resolved_name = resolved_name.to_string();
                let sheet = sheet_ref.clone();
                let drew_dedicated_box = resolved_name == "in_box";

                if matches!(frame.state, PetState::InBox) && !drew_dedicated_box {
                    draw_cardboard_box_back_into(&mut self.pixmap, box_xf, outline);
                }

                let remap =
                    build_palette_remap(&self.character, from_outfit, &frame.color_variant);
                let wardrobe = &self.character.manifest.wardrobe;
                let color_fx =
                    SpriteTierEffect::from_tier(wardrobe.color_tier(&frame.color_variant));
                let outfit_fx = SpriteTierEffect::from_tier(wardrobe.outfit_tier(&frame.outfit));
                let base_fx = if from_outfit {
                    outfit_fx
                } else {
                    SpriteTierEffect::None
                };
                // For `Replace`-mode outfits, diff against the active skin's matching animation
                // sheet so Rainbow/Shiny shaders only animate the outfit pixels, not face/hair/skin.
                let outfit_diff_base = if from_outfit && base_fx != SpriteTierEffect::None {
                    self.character.skin.sheets.get(&resolved_name).cloned()
                } else {
                    None
                };
                blit_sprite_frame(
                    &mut self.pixmap,
                    &sheet,
                    frame_idx,
                    flip_x,
                    0,
                    0,
                    &remap,
                    base_fx,
                    color_fx,
                    outfit_diff_base.as_ref(),
                    frame.total_time,
                );

                // Composite `Overlay`-mode wardrobe outfit right on top of the active skin sprite!
                if let Some(overlay_sheet) = self
                    .resolve_overlay_outfit_sheet(frame, &resolved_name)
                    .cloned()
                {
                    let ov_idx = frame_idx % overlay_sheet.frame_count.max(1);
                    blit_sprite_frame(
                        &mut self.pixmap,
                        &overlay_sheet,
                        ov_idx,
                        flip_x,
                        0,
                        0,
                        &[],
                        outfit_fx,
                        SpriteTierEffect::None,
                        None,
                        frame.total_time,
                    );
                }

                // Composite data-driven wardrobe accessory using pose anchors from `character.toml`.
                if let Some(acc_spec) = self
                    .character
                    .manifest
                    .wardrobe
                    .find_accessory(&frame.accessory)
                {
                    let hidden_by_acc = acc_spec
                        .hidden_animations
                        .iter()
                        .any(|h| h == &resolved_name);
                    if !hidden_by_acc {
                        let anchor_offset = match acc_spec.anchor.as_deref() {
                            Some(anchor_name) => self
                                .character
                                .manifest
                                .wardrobe
                                .anchors
                                .get(anchor_name)
                                .map(|a| a.offset_for(&resolved_name, frame_idx))
                                .unwrap_or(Some((0, 0))),
                            None => Some((0, 0)),
                        };
                        if let Some((ox, oy)) = anchor_offset {
                            if let Some(acc_sheet) = self
                                .character
                                .wardrobe
                                .resolve_accessory(&acc_spec.id, &resolved_name)
                                .cloned()
                            {
                                let acc_fx = SpriteTierEffect::from_tier(
                                    self.character.manifest.wardrobe.accessory_tier(&acc_spec.id),
                                );
                                blit_sprite_frame(
                                    &mut self.pixmap,
                                    &acc_sheet,
                                    0,
                                    flip_x,
                                    ox,
                                    oy,
                                    &[],
                                    acc_fx,
                                    SpriteTierEffect::None,
                                    None,
                                    frame.total_time,
                                );
                            }
                        }
                    }
                }

                if matches!(frame.state, PetState::InBox) && !drew_dedicated_box {
                    let paw_color = rgba(palette.skin);
                    draw_cardboard_box_front_into(&mut self.pixmap, box_xf, paw_color, outline);
                }
            }
        } else {
            self.render_generic_placeholder(frame, base_xf, outline);
        }

        // 3. Prestige tier aura particles (Rainbow prism motes & Shiny golden sparkles).
        let (has_rainbow, has_shiny) = self.equipped_tier_effects(frame);
        if has_rainbow {
            self.draw_rainbow_aura(frame.total_time, box_xf, palette.outline);
        }
        if has_shiny {
            self.draw_shiny_sparkles(frame.total_time, box_xf, palette.outline);
        }

        // 4. Render unflipped bubbles, coin popups & toys using character anchors.
        let anchors = self.character.manifest.effective_anchors();
        let bubble_xf = base_xf.pre_translate(
            anchors.bubble_x as f32 - 80.0,
            anchors.bubble_y as f32 - 24.0,
        );
        if let Some(bubble) = frame.bubble.as_ref()
            && !(frame.coin_popup.is_some() && bubble.is_need_bubble())
        {
            self.draw_bubble_and_particles(
                bubble,
                frame.total_time,
                (base_w as f32, base_h as f32),
                (anchors.bubble_x as f32, anchors.bubble_y as f32),
                base_xf,
                bubble_xf,
                outline,
            );
        }
        if let Some(popup) = frame.coin_popup {
            self.draw_coin_popup(
                popup,
                (base_w as f32, base_h as f32),
                (anchors.bubble_x as f32, anchors.bubble_y as f32),
                base_xf,
                outline,
            );
        }
        if let Some((ball_pos, spin)) = frame.yarn_ball_local {
            self.draw_yarn_ball(ball_pos.x, ball_pos.y, spin, base_xf, outline);
        }
        if let Some(dot) = frame.laser_dot_local {
            self.draw_laser_dot(dot.x, dot.y, frame.total_time, base_xf);
        }

        // 5. Apply global opacity setting (premultiplied RGBA scaling).
        if frame.opacity < 0.999 {
            let alpha_scale = frame.opacity.clamp(0.2, 1.0);
            for px in self.pixmap.data_mut().chunks_exact_mut(4) {
                px[0] = ((px[0] as f32) * alpha_scale).round() as u8;
                px[1] = ((px[1] as f32) * alpha_scale).round() as u8;
                px[2] = ((px[2] as f32) * alpha_scale).round() as u8;
                px[3] = ((px[3] as f32) * alpha_scale).round() as u8;
            }
        }
    }

    /// Updates cached click-through input rectangles when the pose/sprite frame changes.
    pub fn update_input_rects(&mut self, frame: &PetAnimationFrame) {
        let key = InputMaskKey {
            state: frame.state.clone(),
            facing: frame.facing,
            has_bubble: frame.bubble.is_some(),
            has_laser: frame.laser_dot_local.is_some(),
            has_ball: frame.yarn_ball_local.is_some(),
            sprite_frame_idx: self.sprite_frame_index(frame),
        };
        let needs_recompute = self.cached_input_rects.is_empty()
            || self.last_mask_key.as_ref() != Some(&key)
            || self.frames_since_mask >= INPUT_MASK_REFRESH_INTERVAL;

        if needs_recompute {
            self.cached_input_rects = self.compute_input_rects();
            self.last_mask_key = Some(key);
            self.frames_since_mask = 0;
        } else {
            self.frames_since_mask = self.frames_since_mask.saturating_add(1);
        }
    }

    pub fn input_rects(&self) -> &[InputRect] {
        &self.cached_input_rects
    }

    /// Computes horizontal coarse strips of opaque pixels in logical surface coordinates
    /// for Wayland `wl_region` / X11 `XShape`.
    pub fn compute_input_rects(&self) -> Vec<InputRect> {
        let w = self.pixmap.width() as usize;
        let h = self.pixmap.height() as usize;
        let lw = self.logical_width.max(1) as i32;
        let lh = self.logical_height.max(1) as i32;
        let sx = (w as f32) / (lw as f32);
        let sy = (h as f32) / (lh as f32);
        let data = self.pixmap.data();
        let strip_h = (4.0 * sy).round().max(1.0) as usize;
        let mut rects = Vec::new();

        let mut y = 0;
        while y < h {
            let y_end = (y + strip_h).min(h);
            let mut min_x = w;
            let mut max_x = 0usize;
            for row in y..y_end {
                let row_off = row * w * 4;
                for x in 0..w {
                    if data[row_off + x * 4 + 3] > 20 {
                        if x < min_x {
                            min_x = x;
                        }
                        if x + 1 > max_x {
                            max_x = x + 1;
                        }
                    }
                }
            }
            if min_x < max_x {
                let lx0 = ((min_x as f32) / sx).floor().clamp(0.0, lw as f32) as i32;
                let lx1 = ((max_x as f32) / sx).ceil().clamp(0.0, lw as f32) as i32;
                let ly0 = ((y as f32) / sy).floor().clamp(0.0, lh as f32) as i32;
                let ly1 = ((y_end as f32) / sy).ceil().clamp(0.0, lh as f32) as i32;
                if lx1 > lx0 && ly1 > ly0 {
                    rects.push(InputRect {
                        x: lx0,
                        y: ly0,
                        width: lx1 - lx0,
                        height: ly1 - ly0,
                    });
                }
            }
            y += strip_h;
        }

        rects
    }

    /// Minimal neutral fallback rendered only if a custom `SpriteSheet` pack has no PNGs yet.
    fn render_generic_placeholder(
        &mut self,
        frame: &PetAnimationFrame,
        base_xf: Transform,
        outline: Color,
    ) {
        let (base_w, base_h) = self.character.base_size();
        let cx = base_w as f32 * 0.5;
        let cy = base_h as f32 * 0.60;
        let rx = (base_w as f32 * 0.28).max(12.0);
        let ry = (base_h as f32 * 0.26).max(12.0);
        let fill = rgba(self.character.skin.manifest.palette.hoodie);
        let bob = (frame.total_time * 2.5).sin() * 2.0;

        if let Some(body) = ellipse_path(cx, cy + bob, rx, ry) {
            fill_and_stroke(&mut self.pixmap, &body, fill, outline, 2.5, base_xf);
        }
        let eye_dx = rx * 0.34;
        let eye_y = cy - ry * 0.12 + bob;
        for sx in [-1.0, 1.0] {
            if let Some(eye) = ellipse_path(cx + sx * eye_dx, eye_y, 3.5, 4.2) {
                fill_path(&mut self.pixmap, &eye, outline, base_xf);
            }
        }
    }
}
