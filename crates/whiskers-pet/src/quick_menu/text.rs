use tiny_skia::Color;

use crate::text::{
    TextRasterStyle, css_px_to_ab_scale, measure_text_px, rasterize_text_into, select_font,
};

use super::QuickMenuBubble;

#[derive(Debug, Clone, Copy)]
pub(super) struct LabelStyle {
    pub size_logical: f32,
    pub max_w: f32,
    pub color: Color,
    pub semi_bold: bool,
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

    pub(super) fn draw_text_left_fitted(
        &mut self,
        text: &str,
        pos: (f32, f32),
        style: LabelStyle,
    ) {
        let fitted = self.fit_text_size(text, style.size_logical, style.max_w, style.semi_bold);
        self.rasterize_text(text, pos.0, pos.1, fitted, style.color, style.semi_bold);
    }

    pub(super) fn draw_text_centered_fitted(
        &mut self,
        text: &str,
        center: (f32, f32),
        style: LabelStyle,
    ) {
        let fitted = self.fit_text_size(text, style.size_logical, style.max_w, style.semi_bold);
        let w = self.measure_text(text, fitted, style.semi_bold);
        self.rasterize_text(
            text,
            center.0 - w * 0.5,
            center.1,
            fitted,
            style.color,
            style.semi_bold,
        );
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
            (x_logical * s, baseline_y_logical * s),
            TextRasterStyle {
                px_size: css_px_to_ab_scale(font, size_logical * s),
                color,
                faux_bold,
                faux_bold_offset: 0.35 * s,
                coverage_gamma: 1.0,
            },
        );
    }
}
