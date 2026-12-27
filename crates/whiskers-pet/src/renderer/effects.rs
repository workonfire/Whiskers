use tiny_skia::{Color, Path, PathBuilder, Pixmap, Transform};
use whiskers_core::{BubbleKind, CoinPopup, FoodKind};

use crate::gfx::{
    ellipse_path, fill_and_stroke, fill_path, four_point_star_path, heart_path, hsv_to_rgb,
    rounded_rect_path, stroke_path,
};
use crate::text::{measure_text_ink_bounds_px, measure_text_px, rasterize_text_into, select_font};

use super::PetRenderer;

impl PetRenderer {
    pub(super) fn draw_laser_dot(&mut self, x: f32, y: f32, t: f32, xf: Transform) {
        let pulse = 1.0 + (t * 14.0).sin() * 0.2;
        if let Some(p) = ellipse_path(x, y, 9.0 * pulse, 9.0 * pulse) {
            fill_path(
                &mut self.pixmap,
                &p,
                Color::from_rgba8(255, 42, 68, 95),
                xf,
            );
        }
        if let Some(p) = ellipse_path(x, y, 4.2, 4.2) {
            fill_path(
                &mut self.pixmap,
                &p,
                Color::from_rgba8(255, 58, 78, 255),
                xf,
            );
        }
        if let Some(p) = ellipse_path(x - 1.0, y - 1.0, 1.5, 1.5) {
            fill_path(&mut self.pixmap, &p, Color::WHITE, xf);
        }
    }

    pub(super) fn draw_yarn_ball(
        &mut self,
        x: f32,
        y: f32,
        spin: f32,
        xf: Transform,
        outline: Color,
    ) {
        let ball_xf = xf
            .pre_translate(x, y)
            .pre_rotate(spin.to_degrees())
            .pre_translate(-x, -y);
        let yarn = Color::from_rgba8(255, 134, 164, 255);
        let yarn_dark = Color::from_rgba8(216, 86, 122, 255);
        if let Some(p) = ellipse_path(x, y, 13.0, 13.0) {
            fill_and_stroke(&mut self.pixmap, &p, yarn, outline, 2.4, ball_xf);
        }
        let mut pb = PathBuilder::new();
        pb.move_to(x - 10.0, y - 4.0);
        pb.quad_to(x, y + 6.0, x + 10.0, y - 3.0);
        pb.move_to(x - 8.0, y + 6.0);
        pb.quad_to(x + 2.0, y - 6.0, x + 9.0, y + 5.0);
        if let Some(path) = pb.finish() {
            stroke_path(&mut self.pixmap, &path, yarn_dark, 2.0, ball_xf);
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn draw_bubble_and_particles(
        &mut self,
        bubble: &BubbleKind,
        t: f32,
        base_size: (f32, f32),
        anchor: (f32, f32),
        base_xf: Transform,
        xf: Transform,
        outline: Color,
    ) {
        if bubble.is_need_bubble() {
            self.draw_need_speech_bubble(bubble, t, base_size, anchor, base_xf);
            return;
        }

        match bubble {
            BubbleKind::Hearts => {
                let pink = Color::from_rgba8(255, 102, 152, 240);
                for i in 0..3 {
                    let phase = (t * 1.15 + i as f32 * 0.34) % 1.0;
                    let hx = 56.0 + i as f32 * 24.0 + (t * 4.0 + i as f32).sin() * 4.0;
                    let hy = 30.0 - phase * 22.0;
                    let size = 6.5 - phase * 2.0;
                    if let Some(p) = heart_path(hx, hy, size) {
                        fill_and_stroke(&mut self.pixmap, &p, pink, outline, 1.4, xf);
                    }
                }
            }
            BubbleKind::Zzz => {
                let z_color = Color::from_rgba8(140, 178, 255, 240);
                for i in 0..3 {
                    let phase = (t * 0.55 + i as f32 * 0.33) % 1.0;
                    let zx = 104.0 + i as f32 * 10.0 + (phase * 6.0);
                    let zy = 46.0 - phase * 30.0;
                    let sz = 5.5 + i as f32 * 1.8;
                    let mut pb = PathBuilder::new();
                    pb.move_to(zx - sz, zy - sz);
                    pb.line_to(zx + sz, zy - sz);
                    pb.line_to(zx - sz, zy + sz);
                    pb.line_to(zx + sz, zy + sz);
                    if let Some(path) = pb.finish() {
                        stroke_path(&mut self.pixmap, &path, outline, 3.4, xf);
                        stroke_path(&mut self.pixmap, &path, z_color, 1.8, xf);
                    }
                }
            }
            BubbleKind::Food(food) => {
                let bob = (t * 5.0).sin() * 2.0;
                if let Some(p) = rounded_rect_path(112.0, 12.0 + bob, 36.0, 28.0, 10.0) {
                    fill_and_stroke(
                        &mut self.pixmap,
                        &p,
                        Color::from_rgba8(255, 252, 244, 240),
                        outline,
                        2.0,
                        xf,
                    );
                }
                let food_color = match food {
                    FoodKind::Milk => Color::from_rgba8(220, 242, 255, 255),
                    FoodKind::Fish => Color::from_rgba8(120, 190, 245, 255),
                    FoodKind::Ramen => Color::from_rgba8(255, 198, 92, 255),
                    FoodKind::Tuna => Color::from_rgba8(245, 132, 132, 255),
                    FoodKind::Treat => Color::from_rgba8(255, 174, 212, 255),
                };
                if let Some(p) = ellipse_path(130.0, 26.0 + bob, 10.0, 7.0) {
                    fill_and_stroke(&mut self.pixmap, &p, food_color, outline, 1.8, xf);
                }
            }
            BubbleKind::Sparkle => {
                let gold = Color::from_rgba8(255, 224, 96, 245);
                for (sx, sy, ph) in [(44.0, 24.0, 0.0), (118.0, 20.0, 1.5), (124.0, 44.0, 3.0)] {
                    let s = 4.0 + ((t * 6.0 + ph).sin() * 0.5 + 0.5) * 4.5;
                    let mut pb = PathBuilder::new();
                    pb.move_to(sx, sy - s);
                    pb.line_to(sx + s * 0.35, sy - s * 0.35);
                    pb.line_to(sx + s, sy);
                    pb.line_to(sx + s * 0.35, sy + s * 0.35);
                    pb.line_to(sx, sy + s);
                    pb.line_to(sx - s * 0.35, sy + s * 0.35);
                    pb.line_to(sx - s, sy);
                    pb.line_to(sx - s * 0.35, sy - s * 0.35);
                    pb.close();
                    if let Some(path) = pb.finish() {
                        fill_and_stroke(&mut self.pixmap, &path, gold, outline, 1.2, xf);
                    }
                }
            }
            BubbleKind::Splash => {
                let water = Color::from_rgba8(96, 196, 255, 235);
                for i in 0..4 {
                    let phase = (t * 2.2 + i as f32 * 0.25) % 1.0;
                    let dx = (i as f32 - 1.5) * 24.0;
                    let sx = 80.0 + dx * (0.6 + phase * 0.6);
                    let sy = 36.0 - (phase * std::f32::consts::PI).sin() * 22.0;
                    if let Some(p) = ellipse_path(sx, sy, 4.0, 5.5) {
                        fill_and_stroke(&mut self.pixmap, &p, water, outline, 1.4, xf);
                    }
                }
            }
            BubbleKind::ActionBadge { color_rgb } => {
                let bob = (t * 5.0).sin() * 2.0;
                if let Some(p) = rounded_rect_path(112.0, 12.0 + bob, 36.0, 28.0, 10.0) {
                    fill_and_stroke(
                        &mut self.pixmap,
                        &p,
                        Color::from_rgba8(255, 252, 244, 240),
                        outline,
                        2.0,
                        xf,
                    );
                }
                let badge_color = Color::from_rgba8(color_rgb[0], color_rgb[1], color_rgb[2], 255);
                if let Some(p) = ellipse_path(130.0, 26.0 + bob, 10.0, 7.0) {
                    fill_and_stroke(&mut self.pixmap, &p, badge_color, outline, 1.8, xf);
                }
            }
            BubbleKind::Code => {
                let cyan = Color::from_rgba8(116, 212, 248, 240);
                for i in 0..2 {
                    let phase = (t * 0.75 + i as f32 * 0.5) % 1.0;
                    let cx = 108.0 + i as f32 * 18.0;
                    let cy = 42.0 - phase * 24.0;
                    let mut pb = PathBuilder::new();
                    pb.move_to(cx - 4.0, cy - 3.5);
                    pb.line_to(cx + 1.0, cy);
                    pb.line_to(cx - 4.0, cy + 3.5);
                    pb.move_to(cx + 2.5, cy + 3.5);
                    pb.line_to(cx + 7.5, cy + 3.5);
                    if let Some(path) = pb.finish() {
                        stroke_path(&mut self.pixmap, &path, outline, 3.0, xf);
                        stroke_path(&mut self.pixmap, &path, cyan, 1.6, xf);
                    }
                }
            }
            BubbleKind::Hungry
            | BubbleKind::Sleepy
            | BubbleKind::Lonely
            | BubbleKind::Dirty
            | BubbleKind::NeedAlert { .. } => {}
            BubbleKind::MusicNotes => {
                let note_col = Color::from_rgba8(152, 134, 248, 240);
                for i in 0..2 {
                    let phase = (t * 0.7 + i as f32 * 0.5) % 1.0;
                    let nx = 112.0 + i as f32 * 18.0 + (t * 2.5).sin() * 3.0;
                    let ny = 38.0 - phase * 24.0;
                    if let Some(p) = ellipse_path(nx, ny, 4.0, 3.0) {
                        fill_and_stroke(&mut self.pixmap, &p, note_col, outline, 1.3, xf);
                    }
                    let mut pb = PathBuilder::new();
                    pb.move_to(nx + 3.5, ny);
                    pb.line_to(nx + 3.5, ny - 11.0);
                    pb.line_to(nx + 9.0, ny - 9.0);
                    if let Some(path) = pb.finish() {
                        stroke_path(&mut self.pixmap, &path, outline, 2.0, xf);
                    }
                }
            }
            BubbleKind::WaterBreak => {
                let bob = (t * 4.0).sin() * 2.5;
                if let Some(p) = rounded_rect_path(110.0, 10.0 + bob, 36.0, 28.0, 10.0) {
                    fill_and_stroke(
                        &mut self.pixmap,
                        &p,
                        Color::from_rgba8(236, 250, 255, 245),
                        outline,
                        2.0,
                        xf,
                    );
                }
                let drop_col = Color::from_rgba8(82, 188, 255, 255);
                let mut pb = PathBuilder::new();
                pb.move_to(128.0, 15.0 + bob);
                pb.quad_to(135.0, 25.0 + bob, 128.0, 32.0 + bob);
                pb.quad_to(121.0, 25.0 + bob, 128.0, 15.0 + bob);
                pb.close();
                if let Some(path) = pb.finish() {
                    fill_and_stroke(&mut self.pixmap, &path, drop_col, outline, 1.5, xf);
                }
            }
        }
    }

    fn draw_need_speech_bubble(
        &mut self,
        bubble: &BubbleKind,
        t: f32,
        base_size: (f32, f32),
        anchor: (f32, f32),
        xf: Transform,
    ) {
        let Some(label) = bubble.need_message_text(self.language) else {
            return;
        };
        let (fill, border, text_col) = match bubble {
            BubbleKind::Hungry => (
                Color::from_rgba8(255, 247, 238, 248),
                Color::from_rgba8(218, 102, 48, 255),
                Color::from_rgba8(62, 26, 14, 255),
            ),
            BubbleKind::Sleepy => (
                Color::from_rgba8(242, 246, 255, 248),
                Color::from_rgba8(98, 118, 212, 255),
                Color::from_rgba8(28, 34, 78, 255),
            ),
            BubbleKind::Lonely => (
                Color::from_rgba8(255, 243, 249, 248),
                Color::from_rgba8(216, 92, 144, 255),
                Color::from_rgba8(74, 22, 48, 255),
            ),
            BubbleKind::Dirty => (
                Color::from_rgba8(238, 250, 255, 248),
                Color::from_rgba8(56, 158, 212, 255),
                Color::from_rgba8(18, 52, 78, 255),
            ),
            BubbleKind::NeedAlert { color_rgb, .. } => {
                let [r, g, b] = *color_rgb;
                let tint = |c: u8| ((c as f32) * 0.08 + 255.0 * 0.92).round() as u8;
                let dark = |c: u8| ((c as f32) * 0.28).round() as u8;
                (
                    Color::from_rgba8(tint(r), tint(g), tint(b), 248),
                    Color::from_rgba8(r, g, b, 255),
                    Color::from_rgba8(dark(r), dark(g), dark(b), 255),
                )
            }
            _ => return,
        };

        let (font_opt, faux_bold) = select_font(true);
        let base_font_size = 25.0_f32;
        let text_w_base = match font_opt {
            Some(font) => measure_text_px(font, label, base_font_size * self.scale) / self.scale,
            None => label.chars().count() as f32 * base_font_size * 0.56,
        };

        let pad_x = 14.0_f32;
        let raw_w = (text_w_base + pad_x * 2.0).max(74.0);
        let raw_h = 34.0_f32;
        let raw_tail_h = 8.0_f32;
        let raw_tail_half_w = 7.0_f32;
        let raw_total_h = raw_h + raw_tail_h;

        let (base_w, base_h) = base_size;
        let fit_scale = ((base_w - 8.0).max(24.0) / raw_w)
            .min((base_h * 0.48).max(24.0) / raw_total_h)
            .clamp(0.42, 1.0);

        let w = raw_w * fit_scale;
        let h = raw_h * fit_scale;
        let th = raw_tail_h * fit_scale;
        let thw = raw_tail_half_w * fit_scale;
        let radius = (12.0 * fit_scale).min(w * 0.5).min(h * 0.5);

        let bob = (t * 3.2).sin() * 2.0;
        let cx = anchor
            .0
            .clamp(w * 0.5 + 4.0, (base_w - w * 0.5 - 4.0).max(w * 0.5 + 4.0));
        let x0 = cx - w * 0.5;
        let desired_y0 = anchor.1 - (h + th) * 0.55;
        let y0 = (desired_y0 + bob).clamp(4.0, (base_h - h - th - 4.0).max(4.0));
        let min_tail_x = x0 + radius + thw + 1.5;
        let max_tail_x = x0 + w - radius - thw - 1.5;
        let tail_x = if max_tail_x >= min_tail_x {
            anchor.0.clamp(min_tail_x, max_tail_x)
        } else {
            x0 + w * 0.5
        };

        // Soft drop shadow for clean contrast on both dark and light wallpapers.
        if let Some(shadow) =
            speech_bubble_bottom_beak_path(x0, y0 + 2.2, w, h, radius, tail_x, th, thw)
        {
            fill_path(
                &mut self.pixmap,
                &shadow,
                Color::from_rgba8(14, 12, 28, 95),
                xf,
            );
        }

        if let Some(bubble_path) =
            speech_bubble_bottom_beak_path(x0, y0, w, h, radius, tail_x, th, thw)
        {
            let stroke_w = (2.6 * fit_scale).max(1.8);
            fill_and_stroke(&mut self.pixmap, &bubble_path, fill, border, stroke_w, xf);
        }

        if let Some(font) = font_opt {
            let px_size = (base_font_size * fit_scale * self.scale).max(6.0);
            let box_cx_px = (x0 + w * 0.5) * self.scale;
            let box_cy_px = (y0 + h * 0.5) * self.scale;
            let (origin_x, baseline_y) =
                if let Some((min_x, min_y, max_x, max_y)) =
                    measure_text_ink_bounds_px(font, label, px_size)
                {
                    (
                        box_cx_px - (min_x + max_x) * 0.5,
                        box_cy_px - (min_y + max_y) * 0.5,
                    )
                } else {
                    let adv = measure_text_px(font, label, px_size);
                    (box_cx_px - adv * 0.5, box_cy_px + px_size * 0.34)
                };
            rasterize_text_into(
                &mut self.pixmap,
                font,
                label,
                origin_x,
                baseline_y,
                px_size,
                text_col,
                faux_bold,
                (0.35 * self.scale).max(0.35),
            );
        }
    }

    pub(super) fn draw_rainbow_aura(&mut self, t: f32, xf: Transform, outline: Color) {
        let spots = [
            (36.0_f32, 62.0_f32, 0.0_f32),
            (126.0, 56.0, 90.0),
            (46.0, 118.0, 180.0),
            (120.0, 112.0, 270.0),
        ];
        for (i, (bx, by, hue_off)) in spots.iter().enumerate() {
            let phase = (t * 0.9 + i as f32 * 0.25) % 1.0;
            let pulse = (phase * std::f32::consts::PI).sin();
            if pulse < 0.08 {
                continue;
            }
            let x = bx + (t * 2.1 + i as f32 * 1.7).sin() * 4.5;
            let y = by - phase * 10.0;
            let sz = 2.6 + pulse * 3.4;
            let [r, g, b] = hsv_to_rgb((t * 110.0 + hue_off) % 360.0, 0.82, 1.0);
            let alpha = (pulse * 225.0).round() as u8;
            let fill = Color::from_rgba8(r, g, b, alpha);
            let stroke = Color::from_rgba8(
                (outline.red() * 255.0) as u8,
                (outline.green() * 255.0) as u8,
                (outline.blue() * 255.0) as u8,
                (pulse * 170.0).round() as u8,
            );
            if let Some(star) = four_point_star_path(x, y, sz) {
                fill_and_stroke(&mut self.pixmap, &star, fill, stroke, 0.9, xf);
            }
        }
    }

    pub(super) fn draw_shiny_sparkles(&mut self, t: f32, xf: Transform, outline: Color) {
        let spots = [
            (38.0_f32, 46.0_f32, 0.0_f32, 6.2_f32),
            (124.0, 42.0, 0.22, 7.0),
            (32.0, 102.0, 0.48, 5.4),
            (128.0, 96.0, 0.70, 5.8),
            (80.0, 26.0, 0.86, 5.5),
        ];
        for (x, y, phase_off, max_sz) in spots {
            let phase = (t * 0.85 + phase_off) % 1.0;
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
                (outline.red() * 255.0) as u8,
                (outline.green() * 255.0) as u8,
                (outline.blue() * 255.0) as u8,
                (pulse * 185.0).round() as u8,
            );
            if let Some(star) = four_point_star_path(x, y, sz) {
                fill_and_stroke(&mut self.pixmap, &star, gold, stroke, 1.0, xf);
            }
            if let Some(inner) = four_point_star_path(x, y, sz * 0.45) {
                fill_path(&mut self.pixmap, &inner, core, xf);
            }
        }
    }

    pub(super) fn draw_coin_popup(
        &mut self,
        popup: CoinPopup,
        base_size: (f32, f32),
        anchor: (f32, f32),
        xf: Transform,
        outline: Color,
    ) {
        let p = popup.progress.clamp(0.0, 1.0);
        let ease_out = 1.0 - (1.0 - p).powi(2);
        let alpha_f = if p < 0.12 {
            p / 0.12
        } else if p > 0.72 {
            ((1.0 - p) / 0.28).clamp(0.0, 1.0)
        } else {
            1.0
        };
        if alpha_f <= 0.02 {
            return;
        }
        let a = (alpha_f * 255.0).round() as u8;

        // Subtle pop-in scale bounce so the reward toast catches the eye cleanly.
        let pop_scale = if p < 0.14 {
            0.78 + (p / 0.14) * 0.26
        } else if p < 0.24 {
            1.04 - ((p - 0.14) / 0.10) * 0.04
        } else {
            1.0
        };

        let text = format!("+{}", popup.amount);
        let glyph_w = 11.5_f32;
        let glyph_h = 18.5_f32;
        let char_step = 15.0_f32;
        let text_w = if text.is_empty() {
            0.0
        } else {
            (text.len() - 1) as f32 * char_step + glyph_w
        };
        let fish_w = 26.0_f32;
        let gap_w = 8.0_f32;
        let pad_x = 13.0_f32;
        let pill_w = (pad_x * 2.0 + text_w + gap_w + fish_w).max(88.0);
        let pill_h = 40.0_f32;

        let (base_w, base_h) = base_size;
        let fit_scale = ((base_w - 8.0) / pill_w)
            .min((base_h - 8.0) / pill_h)
            .clamp(0.4, 1.0);
        let total_scale = fit_scale * pop_scale;

        let half_w = pill_w * 0.5 * fit_scale;
        let half_h = pill_h * 0.5 * fit_scale;
        let cx = anchor.0.clamp(half_w + 4.0, (base_w - half_w - 4.0).max(half_w + 4.0));
        let start_cy = (anchor.1 + 18.0).clamp(half_h + 18.0, (base_h - half_h - 4.0).max(half_h + 18.0));
        let float_dist = (start_cy - (half_h + 4.0)).clamp(0.0, 16.0);
        let cy = start_cy - ease_out * float_dist;

        let pill_xf = xf
            .pre_translate(cx, cy)
            .pre_scale(total_scale, total_scale)
            .pre_translate(-cx, -cy);

        let x0 = cx - pill_w * 0.5;
        let y0 = cy - pill_h * 0.5;
        let radius = pill_h * 0.5;

        // Soft drop shadow for clear contrast over both the character and bright wallpapers.
        if let Some(shadow) = rounded_rect_path(x0, y0 + 2.6, pill_w, pill_h, radius) {
            fill_path(
                &mut self.pixmap,
                &shadow,
                Color::from_rgba8(12, 10, 24, (alpha_f * 110.0).round() as u8),
                pill_xf,
            );
        }

        let bg = Color::from_rgba8(32, 30, 56, (alpha_f * 238.0).round() as u8);
        let border = Color::from_rgba8(255, 214, 92, a);
        if let Some(pill) = rounded_rect_path(x0, y0, pill_w, pill_h, radius) {
            fill_and_stroke(&mut self.pixmap, &pill, bg, border, 2.8, pill_xf);
        }

        let stroke_col = Color::from_rgba8(
            (outline.red() * 255.0) as u8,
            (outline.green() * 255.0) as u8,
            (outline.blue() * 255.0) as u8,
            a,
        );
        let text_col = Color::from_rgba8(255, 232, 112, a);
        let content_w = text_w + gap_w + fish_w;
        let mut cursor_x = cx - content_w * 0.5;
        let glyph_y = cy - glyph_h * 0.5;
        for ch in text.chars() {
            if let Some(path) = vector_digit_glyph_path(ch, cursor_x, glyph_y, glyph_w, glyph_h) {
                stroke_path(&mut self.pixmap, &path, stroke_col, 5.6, pill_xf);
                stroke_path(&mut self.pixmap, &path, text_col, 3.0, pill_xf);
            }
            cursor_x += char_step;
        }

        let fish_left = cx - content_w * 0.5 + text_w + gap_w;
        let body_cx = fish_left + 9.5;
        let fy = cy;
        let fish_col = Color::from_rgba8(122, 198, 255, a);
        if let Some(body) = ellipse_path(body_cx, fy, 9.5, 6.0) {
            fill_and_stroke(&mut self.pixmap, &body, fish_col, stroke_col, 1.8, pill_xf);
        }
        let mut tail = PathBuilder::new();
        tail.move_to(body_cx + 8.5, fy);
        tail.line_to(body_cx + 15.8, fy - 6.0);
        tail.line_to(body_cx + 15.8, fy + 6.0);
        tail.close();
        if let Some(path) = tail.finish() {
            fill_and_stroke(&mut self.pixmap, &path, fish_col, stroke_col, 1.8, pill_xf);
        }
        if let Some(eye) = ellipse_path(body_cx - 4.2, fy - 1.2, 1.4, 1.4) {
            fill_path(&mut self.pixmap, &eye, stroke_col, pill_xf);
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn speech_bubble_bottom_beak_path(
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    r: f32,
    tail_x: f32,
    tail_h: f32,
    tail_half_w: f32,
) -> Option<Path> {
    let x0 = x;
    let y0 = y;
    let x1 = x + w;
    let y1 = y + h;
    let r = r.min(w * 0.5).min(h * 0.5);
    let curve_w = tail_half_w * 0.45;

    let mut pb = PathBuilder::new();
    pb.move_to(x0 + r, y0);
    pb.line_to(x1 - r, y0);
    pb.quad_to(x1, y0, x1, y0 + r);
    pb.line_to(x1, y1 - r);
    pb.quad_to(x1, y1, x1 - r, y1);

    // Seamless bottom speech-bubble beak pointing toward the pet's head.
    let tx_right = (tail_x + tail_half_w).min(x1 - r);
    let tx_left = (tail_x - tail_half_w).max(x0 + r);
    if tx_right > tx_left + 1.0 {
        pb.line_to(tx_right, y1);
        pb.quad_to(tail_x + curve_w, y1, tail_x, y1 + tail_h);
        pb.quad_to(tail_x - curve_w, y1, tx_left, y1);
    }

    pb.line_to(x0 + r, y1);
    pb.quad_to(x0, y1, x0, y1 - r);
    pb.line_to(x0, y0 + r);
    pb.quad_to(x0, y0, x0 + r, y0);
    pb.close();
    pb.finish()
}

fn vector_digit_glyph_path(ch: char, x: f32, y: f32, w: f32, h: f32) -> Option<Path> {
    let mx = x + w * 0.5;
    let my = y + h * 0.5;
    let r = x + w;
    let b = y + h;
    let mut pb = PathBuilder::new();
    match ch {
        '+' => {
            pb.move_to(x + w * 0.08, my);
            pb.line_to(r - w * 0.08, my);
            pb.move_to(mx, y + h * 0.18);
            pb.line_to(mx, b - h * 0.18);
        }
        '0' => {
            pb.move_to(x, y);
            pb.line_to(r, y);
            pb.line_to(r, b);
            pb.line_to(x, b);
            pb.close();
        }
        '1' => {
            pb.move_to(mx - w * 0.28, y + h * 0.18);
            pb.line_to(mx, y);
            pb.line_to(mx, b);
            pb.move_to(x + w * 0.12, b);
            pb.line_to(r - w * 0.12, b);
        }
        '2' => {
            pb.move_to(x, y);
            pb.line_to(r, y);
            pb.line_to(r, my);
            pb.line_to(x, my);
            pb.line_to(x, b);
            pb.line_to(r, b);
        }
        '3' => {
            pb.move_to(x, y);
            pb.line_to(r, y);
            pb.line_to(r, b);
            pb.line_to(x, b);
            pb.move_to(x + w * 0.15, my);
            pb.line_to(r, my);
        }
        '4' => {
            pb.move_to(x, y);
            pb.line_to(x, my);
            pb.line_to(r, my);
            pb.move_to(r, y);
            pb.line_to(r, b);
        }
        '5' => {
            pb.move_to(r, y);
            pb.line_to(x, y);
            pb.line_to(x, my);
            pb.line_to(r, my);
            pb.line_to(r, b);
            pb.line_to(x, b);
        }
        '6' => {
            pb.move_to(r, y);
            pb.line_to(x, y);
            pb.line_to(x, b);
            pb.line_to(r, b);
            pb.line_to(r, my);
            pb.line_to(x, my);
        }
        '7' => {
            pb.move_to(x, y);
            pb.line_to(r, y);
            pb.line_to(mx + w * 0.08, b);
        }
        '8' => {
            pb.move_to(x, y);
            pb.line_to(r, y);
            pb.line_to(r, b);
            pb.line_to(x, b);
            pb.close();
            pb.move_to(x, my);
            pb.line_to(r, my);
        }
        '9' => {
            pb.move_to(r, my);
            pb.line_to(x, my);
            pb.line_to(x, y);
            pb.line_to(r, y);
            pb.line_to(r, b);
            pb.line_to(x, b);
        }
        _ => return None,
    }
    pb.finish()
}

pub(super) fn draw_cardboard_box_back_into(pm: &mut Pixmap, xf: Transform, outline: Color) {
    let box_dark = Color::from_rgba8(152, 110, 72, 255);
    if let Some(p) = rounded_rect_path(28.0, 92.0, 104.0, 56.0, 6.0) {
        fill_and_stroke(pm, &p, box_dark, outline, 2.5, xf);
    }
}

pub(super) fn draw_cardboard_box_front_into(
    pm: &mut Pixmap,
    xf: Transform,
    skin: Color,
    outline: Color,
) {
    let box_front = Color::from_rgba8(206, 158, 108, 255);
    let box_flap = Color::from_rgba8(224, 182, 134, 255);
    let tape = Color::from_rgba8(244, 218, 178, 255);
    if let Some(p) = rounded_rect_path(26.0, 102.0, 108.0, 48.0, 6.0) {
        fill_and_stroke(pm, &p, box_front, outline, 2.6, xf);
    }
    if let Some(p) = rounded_rect_path(18.0, 96.0, 62.0, 14.0, 4.0) {
        fill_and_stroke(pm, &p, box_flap, outline, 2.2, xf);
    }
    if let Some(p) = rounded_rect_path(80.0, 96.0, 62.0, 14.0, 4.0) {
        fill_and_stroke(pm, &p, box_flap, outline, 2.2, xf);
    }
    if let Some(p) = rounded_rect_path(72.0, 104.0, 16.0, 18.0, 2.0) {
        fill_path(pm, &p, tape, xf);
    }
    for cx in [54.0, 106.0] {
        if let Some(p) = ellipse_path(cx, 101.0, 7.0, 5.2) {
            fill_and_stroke(pm, &p, skin, outline, 2.2, xf);
        }
    }
}
