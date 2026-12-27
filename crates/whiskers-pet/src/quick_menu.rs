mod icons;
mod layout;
mod model;
mod text;

#[cfg(test)]
mod tests;

pub use model::{QuickMenuAction, QuickMenuModel};
#[cfg(test)]
pub(crate) use model::{POPUP_LOGICAL_H, POPUP_LOGICAL_W, TailSide};

use tiny_skia::{Color, Pixmap, Transform};
use whiskers_assets::CharacterIcons;
use whiskers_platform::PopupConfig;

use crate::gfx::{fill_path, stroke_path};

use self::icons::bubble_card_path;
use self::model::{
    CARD_RADIUS, CARD_W, DEFAULT_CARD_H, HitZone, POPUP_LOGICAL_W as LOGICAL_W, Rect, RenderKey,
    SHADOW_PAD_X, SHADOW_PAD_Y, TAIL_HALF_W, TailSide as MenuTailSide, quantize_scale,
};

/// Self-contained Adwaita Dark speech-bubble quick menu renderer & hit-tester.
pub struct QuickMenuBubble {
    open: bool,
    configured: bool,
    scale: f32,
    card_h: f32,
    logical_h: u32,
    tail_side: MenuTailSide,
    /// Tail center along the attached edge in popup-local logical pixels.
    tail_pos: f32,
    /// Anchor rect in pet-window local coordinates used when opening the popup.
    anchor_rect: (i32, i32, i32, i32),
    hovered: Option<QuickMenuAction>,
    pressed: Option<QuickMenuAction>,
    hit_zones: Vec<HitZone>,
    icons: CharacterIcons,
    pixmap: Pixmap,
    dirty: bool,
    last_key: Option<RenderKey>,
}

impl QuickMenuBubble {
    pub fn new() -> Self {
        let logical_h = (DEFAULT_CARD_H + SHADOW_PAD_Y * 2.0).round() as u32;
        let pixmap = Pixmap::new(LOGICAL_W, logical_h).expect("valid quick menu pixmap");
        Self {
            open: false,
            configured: false,
            scale: 1.0,
            card_h: DEFAULT_CARD_H,
            logical_h,
            tail_side: MenuTailSide::Bottom,
            tail_pos: LOGICAL_W as f32 * 0.5,
            anchor_rect: (0, 0, 160, 160),
            hovered: None,
            pressed: None,
            hit_zones: Vec::new(),
            icons: CharacterIcons::default(),
            pixmap,
            dirty: true,
            last_key: None,
        }
    }

    pub fn set_icons(&mut self, icons: CharacterIcons) {
        self.icons = icons;
        self.dirty = true;
        self.last_key = None;
    }

    pub fn is_open(&self) -> bool {
        self.open
    }

    #[cfg(test)]
    pub fn is_configured(&self) -> bool {
        self.configured
    }

    pub fn logical_size(&self) -> (u32, u32) {
        (LOGICAL_W, self.logical_h)
    }

    pub fn buffer_size(&self) -> (u32, u32) {
        (self.pixmap.width(), self.pixmap.height())
    }

    pub fn data(&self) -> &[u8] {
        self.pixmap.data()
    }

    /// Computes a `PopupConfig` anchored right around the character's head/body,
    /// sizing the popup height dynamically to fit `card_h`.
    pub fn begin_open(&mut self, pet_w: u32, pet_h: u32, scale: f32, card_h: f32) -> PopupConfig {
        let pet_wi = pet_w.max(1) as i32;
        let pet_hi = pet_h.max(1) as i32;
        let anchor_w = ((pet_w as f32) * 0.56).round().max(16.0).min(pet_wi as f32) as i32;
        let anchor_h = ((pet_h as f32) * 0.62).round().max(16.0).min(pet_hi as f32) as i32;
        let anchor_x = ((pet_wi - anchor_w) / 2).max(0);
        let anchor_y =
            (((pet_h as f32) * 0.14).round() as i32).clamp(0, (pet_hi - anchor_h).max(0));

        self.card_h = card_h.clamp(240.0, model::MAX_CARD_H);
        self.logical_h = (self.card_h + SHADOW_PAD_Y * 2.0).round() as u32;
        self.open = true;
        self.configured = false;
        self.scale = scale.clamp(1.0, 4.0);
        self.anchor_rect = (anchor_x, anchor_y, anchor_w, anchor_h);
        self.tail_side = MenuTailSide::Bottom;
        self.tail_pos = LOGICAL_W as f32 * 0.5;
        self.hovered = None;
        self.pressed = None;
        self.dirty = true;
        self.last_key = None;

        PopupConfig {
            width: LOGICAL_W,
            height: self.logical_h,
            anchor_x,
            anchor_y,
            anchor_width: anchor_w,
            anchor_height: anchor_h,
        }
    }

    pub fn mark_closed(&mut self) {
        self.open = false;
        self.configured = false;
        self.hovered = None;
        self.pressed = None;
        self.dirty = true;
        self.last_key = None;
    }

    /// Updates tail direction & offset from compositor `PopupConfigured` relative coords.
    pub fn on_configured(&mut self, rel_x: i32, rel_y: i32, width: u32, height: u32) {
        self.configured = true;
        let (ax, ay, aw, ah) = self.anchor_rect;
        let anchor_cx = ax as f32 + aw as f32 * 0.5;
        let anchor_cy = ay as f32 + ah as f32 * 0.5;
        let local_pet_cx = anchor_cx - rel_x as f32;
        let local_pet_cy = anchor_cy - rel_y as f32;

        let w = width.max(1) as f32;
        let h = height.max(1) as f32;

        if rel_y + height as i32 <= ay + ah / 2 {
            self.tail_side = MenuTailSide::Bottom;
            self.tail_pos = local_pet_cx;
        } else if rel_y >= ay + ah / 2 {
            self.tail_side = MenuTailSide::Top;
            self.tail_pos = local_pet_cx;
        } else if rel_x + width as i32 <= ax + aw / 2 {
            self.tail_side = MenuTailSide::Right;
            self.tail_pos = local_pet_cy;
        } else if rel_x >= ax + aw / 2 {
            self.tail_side = MenuTailSide::Left;
            self.tail_pos = local_pet_cy;
        } else if local_pet_cy >= h * 0.5 {
            self.tail_side = MenuTailSide::Bottom;
            self.tail_pos = local_pet_cx.clamp(0.0, w);
        } else {
            self.tail_side = MenuTailSide::Top;
            self.tail_pos = local_pet_cx.clamp(0.0, w);
        }

        self.dirty = true;
    }

    pub fn on_pointer_move(&mut self, x: f32, y: f32) {
        let hit = self.hit_test(x, y);
        if self.hovered != hit {
            self.hovered = hit;
            self.dirty = true;
        }
    }

    pub fn on_pointer_leave(&mut self) {
        if self.hovered.is_some() || self.pressed.is_some() {
            self.hovered = None;
            self.pressed = None;
            self.dirty = true;
        }
    }

    pub fn on_pointer_down(&mut self, x: f32, y: f32) {
        let hit = self.hit_test(x, y);
        self.hovered = hit.clone();
        if self.pressed != hit {
            self.pressed = hit;
            self.dirty = true;
        }
    }

    pub fn on_pointer_up(&mut self, x: f32, y: f32) -> Option<QuickMenuAction> {
        let hit = self.hit_test(x, y);
        let fired = match (self.pressed.as_ref(), hit.as_ref()) {
            (Some(p), Some(h)) if p == h => Some(h.clone()),
            _ => None,
        };
        if self.pressed.is_some() || self.hovered != hit {
            self.pressed = None;
            self.hovered = hit;
            self.dirty = true;
        }
        fired
    }

    fn hit_test(&self, x: f32, y: f32) -> Option<QuickMenuAction> {
        self.hit_zones
            .iter()
            .find(|z| z.rect.contains(x, y))
            .map(|z| z.action.clone())
    }

    pub fn needs_render(&self, model: &QuickMenuModel, scale: f32) -> bool {
        if !self.open || !self.configured {
            return false;
        }
        let key = self.make_key(model, scale);
        self.dirty || self.last_key.as_ref() != Some(&key)
    }

    fn make_key(&self, model: &QuickMenuModel, scale: f32) -> RenderKey {
        RenderKey {
            scale_q: quantize_scale(scale),
            logical_h: self.logical_h,
            tail_side: self.tail_side,
            tail_pos_q: self.tail_pos.round() as i32,
            hovered: self.hovered.clone(),
            pressed: self.pressed.clone(),
            model_fp: model.visual_fingerprint(),
        }
    }

    fn card_rect(&self) -> Rect {
        match self.tail_side {
            MenuTailSide::Bottom => Rect::new(SHADOW_PAD_X, 9.0, CARD_W, self.card_h),
            MenuTailSide::Top => Rect::new(SHADOW_PAD_X, SHADOW_PAD_Y + 4.0, CARD_W, self.card_h),
            MenuTailSide::Right => Rect::new(8.0, SHADOW_PAD_Y, CARD_W, self.card_h),
            MenuTailSide::Left => Rect::new(SHADOW_PAD_X + 4.0, SHADOW_PAD_Y, CARD_W, self.card_h),
        }
    }

    /// Renders the complete Adwaita Dark speech bubble at `scale` (integer or fractional `1.0..=4.0`)
    /// into the internal physical-pixel pixmap.
    pub fn render(&mut self, model: &QuickMenuModel, scale: f32) {
        let scale = scale.clamp(1.0, 4.0);
        self.scale = scale;
        let logical_h = self.logical_h;
        let px_w = (LOGICAL_W as f32 * scale).round().max(1.0) as u32;
        let px_h = (logical_h as f32 * scale).round().max(1.0) as u32;
        if self.pixmap.width() != px_w || self.pixmap.height() != px_h {
            if let Some(pm) = Pixmap::new(px_w, px_h) {
                self.pixmap = pm;
            }
        }
        self.pixmap.fill(Color::TRANSPARENT);
        self.hit_zones.clear();

        let sx = px_w as f32 / LOGICAL_W as f32;
        let sy = px_h as f32 / logical_h as f32;
        let xf = Transform::from_scale(sx, sy);
        let card = self.card_rect();

        let clamped_tail = match self.tail_side {
            MenuTailSide::Bottom | MenuTailSide::Top => self.tail_pos.clamp(
                card.x + CARD_RADIUS + TAIL_HALF_W + 6.0,
                card.x + card.w - CARD_RADIUS - TAIL_HALF_W - 6.0,
            ),
            MenuTailSide::Left | MenuTailSide::Right => self.tail_pos.clamp(
                card.y + CARD_RADIUS + TAIL_HALF_W + 6.0,
                card.y + card.h - CARD_RADIUS - TAIL_HALF_W - 6.0,
            ),
        };

        // 1. Soft multi-pass drop shadow under the unified speech-bubble silhouette.
        if let Some(bubble) = bubble_card_path(card, CARD_RADIUS, self.tail_side, clamped_tail) {
            for &(dy, spread_alpha) in &[(5.0, 22u8), (3.0, 38u8), (1.5, 52u8)] {
                fill_path(
                    &mut self.pixmap,
                    &bubble,
                    Color::from_rgba8(0, 0, 0, spread_alpha),
                    xf.pre_translate(0.0, dy),
                );
            }

            // Adwaita Dark popover surface (#242428 @ 97% alpha).
            fill_path(
                &mut self.pixmap,
                &bubble,
                Color::from_rgba8(36, 36, 40, 248),
                xf,
            );
            // Outer crisp dark hairline + inner subtle light Adwaita rim.
            stroke_path(
                &mut self.pixmap,
                &bubble,
                Color::from_rgba8(10, 10, 14, 155),
                1.6,
                xf,
            );
            stroke_path(
                &mut self.pixmap,
                &bubble,
                Color::from_rgba8(255, 255, 255, 32),
                1.0,
                xf,
            );
        }

        let inner_x = card.x + 12.0;
        let inner_w = card.w - 24.0; // 252.0
        let mut cursor_y = card.y + 12.0;

        // 2. Top Mini-HUD: dynamic 1..4 need bars + shared Fish Coins pill.
        self.draw_mini_hud(model, inner_x, cursor_y, inner_w, xf);
        cursor_y += 30.0;

        self.draw_divider(inner_x, cursor_y + 4.0, inner_w, xf);
        cursor_y += 12.0;

        // 3. Declarative named action groups (`Strip` and `Tiles`).
        for group in &model.groups {
            cursor_y += self.draw_action_group(group, inner_x, cursor_y, inner_w, xf);
        }

        // 4. Fixed Desktop Toys row (Laser, Yarn Ball, Cardboard Box — always unchanged).
        self.draw_toys_row(model, inner_x, cursor_y, inner_w, xf);
        cursor_y += 62.0;

        // 5. Focus / Pomodoro Strip
        self.draw_focus_strip(model, inner_x, cursor_y, inner_w, xf);
        cursor_y += 42.0;

        self.draw_divider(inner_x, cursor_y, inner_w, xf);
        cursor_y += 9.0;

        // 6. Compact Footer Toolbar (Panel pill + Hide icon + Shutdown icon)
        self.draw_footer(model, inner_x, cursor_y, inner_w, xf);

        self.last_key = Some(self.make_key(model, scale));
        self.dirty = false;
    }
}
