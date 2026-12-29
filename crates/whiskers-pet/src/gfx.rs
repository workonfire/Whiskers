use tiny_skia::{Color, FillRule, LineCap, LineJoin, Paint, Path, PathBuilder, Pixmap, Stroke, Transform};

pub(crate) fn rgba(c: [u8; 4]) -> Color {
    Color::from_rgba8(c[0], c[1], c[2], c[3])
}

pub(crate) fn fill_path(pixmap: &mut Pixmap, path: &Path, color: Color, xf: Transform) {
    let mut paint = Paint::default();
    paint.set_color(color);
    paint.anti_alias = true;
    pixmap.fill_path(path, &paint, FillRule::Winding, xf, None);
}

pub(crate) fn stroke_path(
    pixmap: &mut Pixmap,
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

pub(crate) fn fill_and_stroke(
    pixmap: &mut Pixmap,
    path: &Path,
    fill: Color,
    stroke: Color,
    width: f32,
    xf: Transform,
) {
    fill_path(pixmap, path, fill, xf);
    stroke_path(pixmap, path, stroke, width, xf);
}

pub(crate) fn ellipse_path(cx: f32, cy: f32, rx: f32, ry: f32) -> Option<Path> {
    let k = 0.552_284_8;
    let ox = rx * k;
    let oy = ry * k;
    let mut pb = PathBuilder::new();
    pb.move_to(cx - rx, cy);
    pb.cubic_to(cx - rx, cy - oy, cx - ox, cy - ry, cx, cy - ry);
    pb.cubic_to(cx + ox, cy - ry, cx + rx, cy - oy, cx + rx, cy);
    pb.cubic_to(cx + rx, cy + oy, cx + ox, cy + ry, cx, cy + ry);
    pb.cubic_to(cx - ox, cy + ry, cx - rx, cy + oy, cx - rx, cy);
    pb.close();
    pb.finish()
}

pub(crate) fn rounded_rect_path(x: f32, y: f32, w: f32, h: f32, r: f32) -> Option<Path> {
    let r = r.min(w * 0.5).min(h * 0.5);
    let mut pb = PathBuilder::new();
    pb.move_to(x + r, y);
    pb.line_to(x + w - r, y);
    pb.quad_to(x + w, y, x + w, y + r);
    pb.line_to(x + w, y + h - r);
    pb.quad_to(x + w, y + h, x + w - r, y + h);
    pb.line_to(x + r, y + h);
    pb.quad_to(x, y + h, x, y + h - r);
    pb.line_to(x, y + r);
    pb.quad_to(x, y, x + r, y);
    pb.close();
    pb.finish()
}

pub(crate) fn heart_path(cx: f32, cy: f32, size: f32) -> Option<Path> {
    let s = size.max(2.0);
    let mut pb = PathBuilder::new();
    pb.move_to(cx, cy + s * 0.85);
    pb.cubic_to(
        cx - s * 1.35,
        cy + s * 0.1,
        cx - s * 1.15,
        cy - s * 1.0,
        cx,
        cy - s * 0.3,
    );
    pb.cubic_to(
        cx + s * 1.15,
        cy - s * 1.0,
        cx + s * 1.35,
        cy + s * 0.1,
        cx,
        cy + s * 0.85,
    );
    pb.close();
    pb.finish()
}

/// 4-point curved sparkle star centered at `(cx, cy)`.
pub(crate) fn sparkle_star_path(cx: f32, cy: f32, radius: f32, inner_ratio: f32) -> Option<Path> {
    let mut pb = PathBuilder::new();
    let d = radius * inner_ratio;
    pb.move_to(cx, cy - radius);
    pb.quad_to(cx + d, cy - d, cx + radius, cy);
    pb.quad_to(cx + d, cy + d, cx, cy + radius);
    pb.quad_to(cx - d, cy + d, cx - radius, cy);
    pb.quad_to(cx - d, cy - d, cx, cy - radius);
    pb.close();
    pb.finish()
}

#[derive(Debug, Clone, Copy)]
pub(crate) struct FishIconStyle {
    pub body_cx: f32,
    pub cy: f32,
    pub rx: f32,
    pub ry: f32,
    pub body_col: Color,
    pub tail_col: Color,
    pub eye_col: Color,
    pub stroke: Option<(Color, f32)>,
}

/// Draws a stylized fish icon (oval body, triangular tail, eye) centered around `(body_cx, cy)`.
pub(crate) fn draw_fish_icon(pm: &mut Pixmap, style: FishIconStyle, xf: Transform) {
    let draw_shape = |pm: &mut Pixmap, path: &Path, fill: Color| {
        if let Some((sc, sw)) = style.stroke {
            fill_and_stroke(pm, path, fill, sc, sw, xf);
        } else {
            fill_path(pm, path, fill, xf);
        }
    };
    if let Some(body) = ellipse_path(style.body_cx, style.cy, style.rx, style.ry) {
        draw_shape(pm, &body, style.body_col);
    }
    let mut tail = PathBuilder::new();
    tail.move_to(style.body_cx + style.rx * 0.85, style.cy);
    tail.line_to(style.body_cx + style.rx * 1.60, style.cy - style.ry);
    tail.line_to(style.body_cx + style.rx * 1.60, style.cy + style.ry);
    tail.close();
    if let Some(path) = tail.finish() {
        draw_shape(pm, &path, style.tail_col);
    }
    if let Some(eye) = ellipse_path(
        style.body_cx - style.rx * 0.44,
        style.cy - style.ry * 0.20,
        style.rx * 0.17,
        style.rx * 0.17,
    ) {
        fill_path(pm, &eye, style.eye_col, xf);
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum BubbleTailSide {
    Top,
    Right,
    Bottom,
    Left,
}

#[derive(Debug, Clone, Copy)]
pub(crate) struct SpeechBubbleSpec {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
    pub radius: f32,
    pub tail_side: BubbleTailSide,
    pub tail_pos: f32,
    pub tail_h: f32,
    pub tail_half_w: f32,
}

/// Rounded speech-bubble / popover path with a seamless curved beak on any side.
pub(crate) fn speech_bubble_path(spec: SpeechBubbleSpec) -> Option<Path> {
    let x0 = spec.x;
    let y0 = spec.y;
    let x1 = spec.x + spec.w;
    let y1 = spec.y + spec.h;
    let r = spec.radius.min(spec.w * 0.5).min(spec.h * 0.5);
    let curve_w = spec.tail_half_w * 0.45;

    let mut pb = PathBuilder::new();
    pb.move_to(x0 + r, y0);

    // Top edge
    if spec.tail_side == BubbleTailSide::Top {
        let tx = spec.tail_pos;
        let tx_left = (tx - spec.tail_half_w).max(x0 + r);
        let tx_right = (tx + spec.tail_half_w).min(x1 - r);
        if tx_right > tx_left + 1.0 {
            pb.line_to(tx_left, y0);
            pb.quad_to(tx - curve_w, y0, tx, y0 - spec.tail_h);
            pb.quad_to(tx + curve_w, y0, tx_right, y0);
        }
    }
    pb.line_to(x1 - r, y0);
    pb.quad_to(x1, y0, x1, y0 + r);

    // Right edge
    if spec.tail_side == BubbleTailSide::Right {
        let ty = spec.tail_pos;
        let ty_top = (ty - spec.tail_half_w).max(y0 + r);
        let ty_bottom = (ty + spec.tail_half_w).min(y1 - r);
        if ty_bottom > ty_top + 1.0 {
            pb.line_to(x1, ty_top);
            pb.quad_to(x1, ty - curve_w, x1 + spec.tail_h, ty);
            pb.quad_to(x1, ty + curve_w, x1, ty_bottom);
        }
    }
    pb.line_to(x1, y1 - r);
    pb.quad_to(x1, y1, x1 - r, y1);

    // Bottom edge
    if spec.tail_side == BubbleTailSide::Bottom {
        let tx = spec.tail_pos;
        let tx_right = (tx + spec.tail_half_w).min(x1 - r);
        let tx_left = (tx - spec.tail_half_w).max(x0 + r);
        if tx_right > tx_left + 1.0 {
            pb.line_to(tx_right, y1);
            pb.quad_to(tx + curve_w, y1, tx, y1 + spec.tail_h);
            pb.quad_to(tx - curve_w, y1, tx_left, y1);
        }
    }
    pb.line_to(x0 + r, y1);
    pb.quad_to(x0, y1, x0, y1 - r);

    // Left edge
    if spec.tail_side == BubbleTailSide::Left {
        let ty = spec.tail_pos;
        let ty_bottom = (ty + spec.tail_half_w).min(y1 - r);
        let ty_top = (ty - spec.tail_half_w).max(y0 + r);
        if ty_bottom > ty_top + 1.0 {
            pb.line_to(x0, ty_bottom);
            pb.quad_to(x0, ty + curve_w, x0 - spec.tail_h, ty);
            pb.quad_to(x0, ty - curve_w, x0, ty_top);
        }
    }
    pb.line_to(x0, y0 + r);
    pb.quad_to(x0, y0, x0 + r, y0);
    pb.close();
    pb.finish()
}
