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
