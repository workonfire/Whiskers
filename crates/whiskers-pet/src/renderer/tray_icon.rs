use tiny_skia::{Color, PathBuilder, Pixmap, Transform};

use crate::gfx::{ellipse_path, fill_and_stroke, fill_path};

/// Fallback 32x32 ARGB32 icon for the Linux/StatusNotifierItem system tray.
pub fn render_tray_icon_argb32() -> (i32, i32, Vec<u8>) {
    let size = 32u32;
    let mut pm = Pixmap::new(size, size).expect("32x32 tray pixmap");
    let xf = Transform::identity();
    let outline = Color::from_rgba8(66, 52, 92, 255);
    let badge = Color::from_rgba8(198, 186, 232, 255);
    let ear_inner = Color::from_rgba8(246, 174, 202, 255);

    if let Some(p) = ellipse_path(16.0, 17.5, 12.5, 11.5) {
        fill_and_stroke(&mut pm, &p, badge, outline, 2.0, xf);
    }
    for (x1, x2, x3) in [(6.0, 4.0, 13.0), (26.0, 28.0, 19.0)] {
        let mut pb = PathBuilder::new();
        pb.move_to(x1, 12.0);
        pb.line_to(x2, 3.0);
        pb.line_to(x3, 9.0);
        pb.close();
        if let Some(path) = pb.finish() {
            fill_and_stroke(&mut pm, &path, badge, outline, 1.8, xf);
        }
    }
    for cx in [12.0, 20.0] {
        if let Some(p) = ellipse_path(cx, 17.0, 2.2, 2.6) {
            fill_path(&mut pm, &p, Color::WHITE, xf);
        }
        if let Some(p) = ellipse_path(cx, 17.5, 1.1, 1.4) {
            fill_path(&mut pm, &p, outline, xf);
        }
    }
    if let Some(p) = ellipse_path(9.5, 21.0, 2.0, 1.2) {
        fill_path(&mut pm, &p, ear_inner, xf);
    }
    if let Some(p) = ellipse_path(22.5, 21.0, 2.0, 1.2) {
        fill_path(&mut pm, &p, ear_inner, xf);
    }

    let mut argb = Vec::with_capacity((size * size * 4) as usize);
    for px in pm.data().chunks_exact(4) {
        argb.push(px[3]);
        argb.push(px[0]);
        argb.push(px[1]);
        argb.push(px[2]);
    }
    (size as i32, size as i32, argb)
}
