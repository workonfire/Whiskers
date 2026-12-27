use ab_glyph::{Font, FontArc};
use tiny_skia::Color;

use crate::text::{measure_text_px, rasterize_text_into, select_font};

use super::QuickMenuBubble;

/// Converts a CSS-like em pixel size (`font-size: Npx`) into the vertical line-height
/// scale expected by `ab_glyph::PxScale`, ensuring consistent optical sizing across
/// different system fonts (e.g. Adwaita Sans vs. Noto Sans vs. DejaVu Sans).
fn css_px_to_ab_scale(font: &FontArc, css_px: f32) -> f32 {
    match font.units_per_em() {
        Some(upm) if upm > 0.0 => css_px * (font.height_unscaled() / upm),
        _ => css_px,
    }
}

impl QuickMenuBubble {
    pub(super) fn measure_text(&self, text: &str, size_logical: f32, semi_bold: bool) -> f32 {
        let (Some(font), _) = select_font(semi_bold) else {
            return text.chars().count() as f32 * size_logical * 0.56;
        };
        let s = self.scale;
        measure_text_px(font, text, css_px_to_ab_scale(font, size_logical * s)) / s
    }

    fn fit_text_size(
        &self,
        text: &str,
        size_logical: f32,
        max_w: f32,
        semi_bold: bool,
    ) -> f32 {
        if max_w <= 1.0 {
            return size_logical;
        }
        let w = self.measure_text(text, size_logical, semi_bold);
        if w <= max_w || w <= 0.0 {
            size_logical
        } else {
            (size_logical * (max_w / w)).max(9.0)
        }
    }

    pub(super) fn draw_text_left(
        &mut self,
        text: &str,
        x: f32,
        baseline_y: f32,
        size_logical: f32,
        color: Color,
        semi_bold: bool,
    ) {
        self.rasterize_text(text, x, baseline_y, size_logical, color, semi_bold);
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn draw_text_left_fitted(
        &mut self,
        text: &str,
        x: f32,
        baseline_y: f32,
        size_logical: f32,
        max_w: f32,
        color: Color,
        semi_bold: bool,
    ) {
        let fitted = self.fit_text_size(text, size_logical, max_w, semi_bold);
        self.rasterize_text(text, x, baseline_y, fitted, color, semi_bold);
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn draw_text_centered_fitted(
        &mut self,
        text: &str,
        cx: f32,
        baseline_y: f32,
        size_logical: f32,
        max_w: f32,
        color: Color,
        semi_bold: bool,
    ) {
        let fitted = self.fit_text_size(text, size_logical, max_w, semi_bold);
        let w = self.measure_text(text, fitted, semi_bold);
        self.rasterize_text(text, cx - w * 0.5, baseline_y, fitted, color, semi_bold);
    }

    pub(super) fn draw_text_right(
        &mut self,
        text: &str,
        right_x: f32,
        baseline_y: f32,
        size_logical: f32,
        color: Color,
        semi_bold: bool,
    ) {
        let w = self.measure_text(text, size_logical, semi_bold);
        self.rasterize_text(text, right_x - w, baseline_y, size_logical, color, semi_bold);
    }

    fn rasterize_text(
        &mut self,
        text: &str,
        x_logical: f32,
        baseline_y_logical: f32,
        size_logical: f32,
        color: Color,
        semi_bold: bool,
    ) {
        let (Some(font), faux_bold) = select_font(semi_bold) else {
            return;
        };
        let s = self.scale;
        rasterize_text_into(
            &mut self.pixmap,
            font,
            text,
            x_logical * s,
            baseline_y_logical * s,
            css_px_to_ab_scale(font, size_logical * s),
            color,
            faux_bold,
            0.35 * s,
        );
    }
}
