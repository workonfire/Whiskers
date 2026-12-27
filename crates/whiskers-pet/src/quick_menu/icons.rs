use tiny_skia::{Color, Path, PathBuilder, Pixmap, Transform};
use whiskers_assets::{CharacterIcons, LoadedIcon};
use whiskers_core::FoodKind;

use crate::gfx::{ellipse_path, fill_path, rounded_rect_path, stroke_path};

use super::model::{Rect, TAIL_H, TAIL_HALF_W, TailSide};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum NeedIcon {
    Hunger,
    Energy,
    Mood,
    Hygiene,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum TileIcon {
    Heart,
    Moon,
    Sun,
    Brush,
    Bath,
    Laser,
    Yarn,
    Box,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum TileTone {
    Neutral,
    AccentBlue,
    AccentCoral,
}

fn compact_heart_path(cx: f32, cy: f32, size: f32) -> Option<Path> {
    let mut pb = PathBuilder::new();
    pb.move_to(cx, cy + size * 0.72);
    pb.cubic_to(
        cx - size * 1.15,
        cy + size * 0.05,
        cx - size * 0.95,
        cy - size * 0.95,
        cx,
        cy - size * 0.30,
    );
    pb.cubic_to(
        cx + size * 0.95,
        cy - size * 0.95,
        cx + size * 1.15,
        cy + size * 0.05,
        cx,
        cy + size * 0.72,
    );
    pb.close();
    pb.finish()
}

/// Unified speech bubble path (rounded card + seamless Adwaita popover beak).
pub(super) fn bubble_card_path(
    card: Rect,
    radius: f32,
    tail_side: TailSide,
    tail_pos: f32,
) -> Option<Path> {
    let x0 = card.x;
    let y0 = card.y;
    let x1 = card.x + card.w;
    let y1 = card.y + card.h;
    let r = radius.min(card.w * 0.5).min(card.h * 0.5);

    let mut pb = PathBuilder::new();
    pb.move_to(x0 + r, y0);

    // Top edge
    if tail_side == TailSide::Top {
        let tx = tail_pos;
        pb.line_to(tx - TAIL_HALF_W, y0);
        pb.quad_to(tx - 4.5, y0, tx, y0 - TAIL_H);
        pb.quad_to(tx + 4.5, y0, tx + TAIL_HALF_W, y0);
    }
    pb.line_to(x1 - r, y0);
    pb.quad_to(x1, y0, x1, y0 + r);

    // Right edge
    if tail_side == TailSide::Right {
        let ty = tail_pos;
        pb.line_to(x1, ty - TAIL_HALF_W);
        pb.quad_to(x1, ty - 4.5, x1 + TAIL_H, ty);
        pb.quad_to(x1, ty + 4.5, x1, ty + TAIL_HALF_W);
    }
    pb.line_to(x1, y1 - r);
    pb.quad_to(x1, y1, x1 - r, y1);

    // Bottom edge
    if tail_side == TailSide::Bottom {
        let tx = tail_pos;
        pb.line_to(tx + TAIL_HALF_W, y1);
        pb.quad_to(tx + 4.5, y1, tx, y1 + TAIL_H);
        pb.quad_to(tx - 4.5, y1, tx - TAIL_HALF_W, y1);
    }
    pb.line_to(x0 + r, y1);
    pb.quad_to(x0, y1, x0, y1 - r);

    // Left edge
    if tail_side == TailSide::Left {
        let ty = tail_pos;
        pb.line_to(x0, ty + TAIL_HALF_W);
        pb.quad_to(x0, ty + 4.5, x0 - TAIL_H, ty);
        pb.quad_to(x0, ty - 4.5, x0, ty - TAIL_HALF_W);
    }
    pb.line_to(x0, y0 + r);
    pb.quad_to(x0, y0, x0 + r, y0);
    pb.close();
    pb.finish()
}

pub(super) fn draw_need_icon(
    pm: &mut Pixmap,
    kind: NeedIcon,
    cx: f32,
    cy: f32,
    color: Color,
    xf: Transform,
) {
    match kind {
        NeedIcon::Hunger => {
            let mut pb = PathBuilder::new();
            pb.move_to(cx - 4.8, cy - 0.8);
            pb.line_to(cx + 4.8, cy - 0.8);
            pb.quad_to(cx + 4.4, cy + 4.0, cx, cy + 4.0);
            pb.quad_to(cx - 4.4, cy + 4.0, cx - 4.8, cy - 0.8);
            pb.close();
            if let Some(p) = pb.finish() {
                fill_path(pm, &p, color, xf);
            }
            if let Some(top) = ellipse_path(cx, cy - 1.6, 3.6, 1.5) {
                fill_path(pm, &top, Color::from_rgba8(255, 224, 178, 220), xf);
            }
        }
        NeedIcon::Energy => {
            let mut pb = PathBuilder::new();
            pb.move_to(cx + 0.8, cy - 4.8);
            pb.line_to(cx - 3.6, cy + 0.6);
            pb.line_to(cx - 0.2, cy + 0.6);
            pb.line_to(cx - 1.2, cy + 4.8);
            pb.line_to(cx + 3.6, cy - 0.8);
            pb.line_to(cx + 0.2, cy - 0.8);
            pb.close();
            if let Some(p) = pb.finish() {
                fill_path(pm, &p, color, xf);
            }
        }
        NeedIcon::Mood => {
            if let Some(h) = compact_heart_path(cx, cy + 0.2, 4.4) {
                fill_path(pm, &h, color, xf);
            }
        }
        NeedIcon::Hygiene => {
            let mut pb = PathBuilder::new();
            let s = 4.6;
            pb.move_to(cx, cy - s);
            pb.quad_to(cx + 0.5, cy - 0.5, cx + s, cy);
            pb.quad_to(cx + 0.5, cy + 0.5, cx, cy + s);
            pb.quad_to(cx - 0.5, cy + 0.5, cx - s, cy);
            pb.quad_to(cx - 0.5, cy - 0.5, cx, cy - s);
            pb.close();
            if let Some(p) = pb.finish() {
                fill_path(pm, &p, color, xf);
            }
        }
    }
}

pub(super) fn draw_mini_fish_icon(pm: &mut Pixmap, cx: f32, cy: f32, color: Color, xf: Transform) {
    if let Some(body) = ellipse_path(cx - 1.2, cy, 4.6, 3.0) {
        fill_path(pm, &body, color, xf);
    }
    let mut tail = PathBuilder::new();
    tail.move_to(cx + 2.6, cy);
    tail.line_to(cx + 6.0, cy - 3.0);
    tail.line_to(cx + 6.0, cy + 3.0);
    tail.close();
    if let Some(p) = tail.finish() {
        fill_path(pm, &p, color, xf);
    }
    if let Some(eye) = ellipse_path(cx - 3.2, cy - 0.6, 0.9, 0.9) {
        fill_path(pm, &eye, Color::from_rgba8(24, 30, 42, 255), xf);
    }
}

pub(super) fn draw_food_icon(pm: &mut Pixmap, food: FoodKind, cx: f32, cy: f32, xf: Transform) {
    match food {
        FoodKind::Milk => {
            if let Some(body) = rounded_rect_path(cx - 5.5, cy - 3.5, 11.0, 12.5, 3.0) {
                fill_path(pm, &body, Color::from_rgba8(232, 245, 255, 255), xf);
            }
            if let Some(neck) = rounded_rect_path(cx - 3.2, cy - 8.5, 6.4, 5.5, 1.5) {
                fill_path(pm, &neck, Color::from_rgba8(212, 234, 252, 255), xf);
            }
            if let Some(cap) = rounded_rect_path(cx - 4.0, cy - 9.5, 8.0, 2.4, 1.2) {
                fill_path(pm, &cap, Color::from_rgba8(120, 174, 237, 255), xf);
            }
            if let Some(band) = rounded_rect_path(cx - 5.5, cy + 1.0, 11.0, 3.4, 0.8) {
                fill_path(pm, &band, Color::from_rgba8(120, 174, 237, 170), xf);
            }
        }
        FoodKind::Fish => {
            let col = Color::from_rgba8(116, 194, 248, 255);
            if let Some(body) = ellipse_path(cx - 2.0, cy, 7.2, 4.6) {
                fill_path(pm, &body, col, xf);
            }
            let mut tail = PathBuilder::new();
            tail.move_to(cx + 4.0, cy);
            tail.line_to(cx + 9.2, cy - 4.6);
            tail.line_to(cx + 9.2, cy + 4.6);
            tail.close();
            if let Some(p) = tail.finish() {
                fill_path(pm, &p, Color::from_rgba8(82, 162, 224, 255), xf);
            }
            if let Some(eye) = ellipse_path(cx - 5.2, cy - 1.0, 1.3, 1.3) {
                fill_path(pm, &eye, Color::from_rgba8(24, 30, 42, 255), xf);
            }
        }
        FoodKind::Ramen => {
            let mut bowl = PathBuilder::new();
            bowl.move_to(cx - 8.5, cy - 0.5);
            bowl.line_to(cx + 8.5, cy - 0.5);
            bowl.quad_to(cx + 7.5, cy + 8.0, cx, cy + 8.0);
            bowl.quad_to(cx - 7.5, cy + 8.0, cx - 8.5, cy - 0.5);
            bowl.close();
            if let Some(p) = bowl.finish() {
                fill_path(pm, &p, Color::from_rgba8(230, 97, 82, 255), xf);
            }
            if let Some(broth) = ellipse_path(cx, cy - 1.2, 7.6, 2.6) {
                fill_path(pm, &broth, Color::from_rgba8(255, 204, 102, 255), xf);
            }
            let mut sticks = PathBuilder::new();
            sticks.move_to(cx - 2.0, cy - 2.5);
            sticks.line_to(cx + 8.5, cy - 8.5);
            sticks.move_to(cx + 0.5, cy - 1.8);
            sticks.line_to(cx + 9.2, cy - 5.8);
            if let Some(p) = sticks.finish() {
                stroke_path(pm, &p, Color::from_rgba8(242, 214, 166, 255), 1.5, xf);
            }
        }
        FoodKind::Tuna => {
            if let Some(can) = rounded_rect_path(cx - 8.0, cy - 4.2, 16.0, 10.5, 4.5) {
                fill_path(pm, &can, Color::from_rgba8(168, 178, 194, 255), xf);
            }
            if let Some(top) = ellipse_path(cx, cy - 3.6, 7.6, 3.2) {
                fill_path(pm, &top, Color::from_rgba8(245, 134, 146, 255), xf);
            }
            let mut stripe = PathBuilder::new();
            stripe.move_to(cx - 4.2, cy - 4.8);
            stripe.line_to(cx - 1.8, cy - 2.2);
            stripe.move_to(cx + 0.8, cy - 5.0);
            stripe.line_to(cx + 3.2, cy - 2.2);
            if let Some(p) = stripe.finish() {
                stroke_path(pm, &p, Color::from_rgba8(255, 210, 216, 220), 1.3, xf);
            }
        }
        FoodKind::Treat => {
            let mut wings = PathBuilder::new();
            wings.move_to(cx - 4.5, cy);
            wings.line_to(cx - 9.2, cy - 4.2);
            wings.line_to(cx - 9.2, cy + 4.2);
            wings.close();
            wings.move_to(cx + 4.5, cy);
            wings.line_to(cx + 9.2, cy - 4.2);
            wings.line_to(cx + 9.2, cy + 4.2);
            wings.close();
            if let Some(p) = wings.finish() {
                fill_path(pm, &p, Color::from_rgba8(242, 138, 196, 255), xf);
            }
            if let Some(center) = ellipse_path(cx, cy, 5.4, 4.8) {
                fill_path(pm, &center, Color::from_rgba8(255, 176, 218, 255), xf);
            }
            if let Some(shine) = ellipse_path(cx - 1.6, cy - 1.5, 1.5, 1.1) {
                fill_path(pm, &shine, Color::from_rgba8(255, 240, 248, 220), xf);
            }
        }
    }
}

pub(super) fn draw_tile_icon(
    pm: &mut Pixmap,
    icon: TileIcon,
    cx: f32,
    cy: f32,
    active: bool,
    xf: Transform,
) {
    match icon {
        TileIcon::Heart => {
            if let Some(h) = compact_heart_path(cx, cy, 8.6) {
                fill_path(pm, &h, Color::from_rgba8(255, 120, 168, 255), xf);
            }
            if let Some(shine) = ellipse_path(cx - 3.2, cy - 2.6, 1.8, 1.2) {
                fill_path(pm, &shine, Color::from_rgba8(255, 214, 230, 190), xf);
            }
        }
        TileIcon::Moon => {
            let mut pb = PathBuilder::new();
            pb.move_to(cx + 2.5, cy - 7.8);
            pb.cubic_to(cx - 6.8, cy - 7.5, cx - 8.2, cy + 6.0, cx + 1.8, cy + 7.6);
            pb.cubic_to(cx + 5.0, cy + 8.0, cx + 7.4, cy + 5.8, cx + 7.6, cy + 4.2);
            pb.cubic_to(cx + 1.5, cy + 5.2, cx - 2.2, cy - 0.8, cx + 2.5, cy - 7.8);
            pb.close();
            if let Some(p) = pb.finish() {
                fill_path(pm, &p, Color::from_rgba8(168, 186, 255, 255), xf);
            }
        }
        TileIcon::Sun => {
            let sun_col = Color::from_rgba8(255, 218, 92, 255);
            if let Some(c) = ellipse_path(cx, cy, 4.8, 4.8) {
                fill_path(pm, &c, sun_col, xf);
            }
            let mut rays = PathBuilder::new();
            for i in 0..8 {
                let ang = (i as f32) * std::f32::consts::FRAC_PI_4;
                let (sa, ca) = ang.sin_cos();
                rays.move_to(cx + ca * 6.8, cy + sa * 6.8);
                rays.line_to(cx + ca * 9.2, cy + sa * 9.2);
            }
            if let Some(p) = rays.finish() {
                stroke_path(pm, &p, sun_col, 1.8, xf);
            }
        }
        TileIcon::Brush => {
            let col = Color::from_rgba8(116, 212, 248, 255);
            draw_need_icon(pm, NeedIcon::Hygiene, cx - 2.2, cy + 1.0, col, xf);
            let s = 3.2;
            let (sx, sy) = (cx + 5.4, cy - 4.4);
            let mut pb = PathBuilder::new();
            pb.move_to(sx, sy - s);
            pb.quad_to(sx + 0.3, sy - 0.3, sx + s, sy);
            pb.quad_to(sx + 0.3, sy + 0.3, sx, sy + s);
            pb.quad_to(sx - 0.3, sy + 0.3, sx - s, sy);
            pb.quad_to(sx - 0.3, sy - 0.3, sx, sy - s);
            pb.close();
            if let Some(p) = pb.finish() {
                fill_path(pm, &p, Color::from_rgba8(210, 242, 255, 255), xf);
            }
        }
        TileIcon::Bath => {
            for &(bx, by, r, col) in &[
                (cx - 3.4, cy - 3.0, 2.6, Color::from_rgba8(146, 222, 255, 235)),
                (cx + 1.2, cy - 4.4, 3.1, Color::from_rgba8(182, 236, 255, 245)),
                (cx + 5.0, cy - 2.4, 2.0, Color::from_rgba8(146, 222, 255, 235)),
            ] {
                if let Some(b) = ellipse_path(bx, by, r, r) {
                    fill_path(pm, &b, col, xf);
                }
                if let Some(g) = ellipse_path(bx - r * 0.28, by - r * 0.28, r * 0.32, r * 0.32) {
                    fill_path(pm, &g, Color::from_rgba8(255, 255, 255, 225), xf);
                }
            }

            let mut basin = PathBuilder::new();
            basin.move_to(cx - 7.6, cy + 0.6);
            basin.line_to(cx + 7.6, cy + 0.6);
            basin.line_to(cx + 6.6, cy + 4.4);
            basin.quad_to(cx + 6.2, cy + 6.6, cx + 3.6, cy + 6.6);
            basin.line_to(cx - 3.6, cy + 6.6);
            basin.quad_to(cx - 6.2, cy + 6.6, cx - 6.6, cy + 4.4);
            basin.close();
            if let Some(p) = basin.finish() {
                fill_path(pm, &p, Color::from_rgba8(102, 196, 248, 255), xf);
            }
            if let Some(rim) = rounded_rect_path(cx - 8.6, cy - 0.8, 17.2, 2.3, 1.15) {
                fill_path(pm, &rim, Color::from_rgba8(216, 242, 255, 255), xf);
            }
            let mut feet = PathBuilder::new();
            feet.move_to(cx - 4.8, cy + 6.4);
            feet.line_to(cx - 5.6, cy + 8.0);
            feet.move_to(cx + 4.8, cy + 6.4);
            feet.line_to(cx + 5.6, cy + 8.0);
            if let Some(p) = feet.finish() {
                stroke_path(pm, &p, Color::from_rgba8(152, 214, 248, 255), 1.6, xf);
            }
        }
        TileIcon::Laser => {
            let glow_alpha = if active { 115 } else { 65 };
            if let Some(g) = ellipse_path(cx, cy, 8.8, 8.8) {
                fill_path(pm, &g, Color::from_rgba8(255, 68, 92, glow_alpha), xf);
            }
            if let Some(mid) = ellipse_path(cx, cy, 5.2, 5.2) {
                fill_path(pm, &mid, Color::from_rgba8(255, 76, 98, 255), xf);
            }
            if let Some(core) = ellipse_path(cx - 1.0, cy - 1.0, 1.9, 1.9) {
                fill_path(pm, &core, Color::WHITE, xf);
            }
        }
        TileIcon::Yarn => {
            if let Some(ball) = ellipse_path(cx, cy, 7.8, 7.8) {
                fill_path(pm, &ball, Color::from_rgba8(246, 134, 174, 255), xf);
            }
            let mut strands = PathBuilder::new();
            strands.move_to(cx - 6.2, cy - 2.4);
            strands.quad_to(cx, cy + 3.2, cx + 6.4, cy - 1.8);
            strands.move_to(cx - 5.2, cy + 3.8);
            strands.quad_to(cx + 1.0, cy - 3.2, cx + 5.8, cy + 3.4);
            strands.move_to(cx + 5.6, cy + 5.2);
            strands.quad_to(cx + 9.2, cy + 7.5, cx + 10.6, cy + 4.4);
            if let Some(p) = strands.finish() {
                stroke_path(pm, &p, Color::from_rgba8(186, 72, 114, 255), 1.6, xf);
            }
        }
        TileIcon::Box => {
            if let Some(front) = rounded_rect_path(cx - 7.8, cy - 2.2, 15.6, 10.4, 2.0) {
                fill_path(pm, &front, Color::from_rgba8(216, 166, 112, 255), xf);
            }
            let mut flaps = PathBuilder::new();
            flaps.move_to(cx - 7.8, cy - 2.2);
            flaps.line_to(cx - 10.2, cy - 6.5);
            flaps.line_to(cx - 1.0, cy - 6.5);
            flaps.line_to(cx, cy - 2.2);
            flaps.close();
            flaps.move_to(cx + 7.8, cy - 2.2);
            flaps.line_to(cx + 10.2, cy - 6.5);
            flaps.line_to(cx + 1.0, cy - 6.5);
            flaps.line_to(cx, cy - 2.2);
            flaps.close();
            if let Some(p) = flaps.finish() {
                fill_path(pm, &p, Color::from_rgba8(236, 190, 138, 255), xf);
            }
            let mut tape = PathBuilder::new();
            tape.move_to(cx, cy - 2.2);
            tape.line_to(cx, cy + 3.2);
            if let Some(p) = tape.finish() {
                stroke_path(pm, &p, Color::from_rgba8(168, 120, 74, 255), 1.8, xf);
            }
        }
    }
}

pub(super) fn draw_timer_icon(pm: &mut Pixmap, cx: f32, cy: f32, color: Color, xf: Transform) {
    if let Some(ring) = ellipse_path(cx, cy + 0.8, 6.2, 6.2) {
        stroke_path(pm, &ring, color, 1.7, xf);
    }
    let mut hands = PathBuilder::new();
    hands.move_to(cx - 2.4, cy - 7.2);
    hands.line_to(cx + 2.4, cy - 7.2);
    hands.move_to(cx, cy + 0.8);
    hands.line_to(cx, cy - 2.8);
    hands.move_to(cx, cy + 0.8);
    hands.line_to(cx + 2.8, cy + 2.2);
    if let Some(p) = hands.finish() {
        stroke_path(pm, &p, color, 1.6, xf);
    }
}

pub(super) fn draw_play_icon(
    pm: &mut Pixmap,
    cx: f32,
    cy: f32,
    r: f32,
    color: Color,
    xf: Transform,
) {
    let mut pb = PathBuilder::new();
    pb.move_to(cx - r * 0.7, cy - r);
    pb.line_to(cx + r, cy);
    pb.line_to(cx - r * 0.7, cy + r);
    pb.close();
    if let Some(p) = pb.finish() {
        fill_path(pm, &p, color, xf);
    }
}

pub(super) fn draw_pause_icon(pm: &mut Pixmap, cx: f32, cy: f32, color: Color, xf: Transform) {
    if let Some(l) = rounded_rect_path(cx - 3.6, cy - 4.4, 2.5, 8.8, 1.0) {
        fill_path(pm, &l, color, xf);
    }
    if let Some(r) = rounded_rect_path(cx + 1.1, cy - 4.4, 2.5, 8.8, 1.0) {
        fill_path(pm, &r, color, xf);
    }
}

pub(super) fn draw_reset_icon(pm: &mut Pixmap, cx: f32, cy: f32, color: Color, xf: Transform) {
    let mut pb = PathBuilder::new();
    let r = 4.4;
    pb.move_to(cx + r, cy);
    pb.cubic_to(cx + r, cy + r, cx - r, cy + r, cx - r, cy);
    pb.cubic_to(
        cx - r,
        cy - r,
        cx + r * 0.4,
        cy - r * 1.15,
        cx + r * 0.75,
        cy - r * 0.65,
    );
    if let Some(p) = pb.finish() {
        stroke_path(pm, &p, color, 1.6, xf);
    }
    let mut head = PathBuilder::new();
    head.move_to(cx + r * 0.85, cy - r * 0.65);
    head.line_to(cx + r * 0.95, cy - r * 1.35);
    head.line_to(cx + r * 0.1, cy - r * 0.9);
    head.close();
    if let Some(p) = head.finish() {
        fill_path(pm, &p, color, xf);
    }
}

pub(super) fn draw_sliders_icon(pm: &mut Pixmap, cx: f32, cy: f32, color: Color, xf: Transform) {
    let mut pb = PathBuilder::new();
    pb.move_to(cx - 5.5, cy - 3.6);
    pb.line_to(cx + 5.5, cy - 3.6);
    pb.move_to(cx - 5.5, cy);
    pb.line_to(cx + 5.5, cy);
    pb.move_to(cx - 5.5, cy + 3.6);
    pb.line_to(cx + 5.5, cy + 3.6);
    if let Some(p) = pb.finish() {
        stroke_path(pm, &p, color, 1.5, xf);
    }
    for (kx, ky) in [(cx - 2.0, cy - 3.6), (cx + 2.2, cy), (cx - 1.2, cy + 3.6)] {
        if let Some(k) = ellipse_path(kx, ky, 1.8, 1.8) {
            fill_path(pm, &k, color, xf);
        }
    }
}

pub(super) fn draw_eye_icon(
    pm: &mut Pixmap,
    cx: f32,
    cy: f32,
    crossed: bool,
    color: Color,
    xf: Transform,
) {
    let mut pb = PathBuilder::new();
    pb.move_to(cx - 7.0, cy);
    pb.quad_to(cx, cy - 5.8, cx + 7.0, cy);
    pb.quad_to(cx, cy + 5.8, cx - 7.0, cy);
    pb.close();
    if let Some(p) = pb.finish() {
        stroke_path(pm, &p, color, 1.6, xf);
    }
    if let Some(pupil) = ellipse_path(cx, cy, 2.2, 2.2) {
        fill_path(pm, &pupil, color, xf);
    }
    if crossed {
        let mut slash = PathBuilder::new();
        slash.move_to(cx - 5.8, cy + 5.2);
        slash.line_to(cx + 5.8, cy - 5.2);
        if let Some(p) = slash.finish() {
            stroke_path(pm, &p, color, 1.6, xf);
        }
    }
}

pub(super) fn draw_power_icon(pm: &mut Pixmap, cx: f32, cy: f32, color: Color, xf: Transform) {
    let mut arc = PathBuilder::new();
    let r = 5.4;
    arc.move_to(cx - 3.2, cy - 4.0);
    arc.cubic_to(cx - 7.2, cy - 1.2, cx - 6.0, cy + 6.0, cx, cy + r + 0.6);
    arc.cubic_to(cx + 6.0, cy + 6.0, cx + 7.2, cy - 1.2, cx + 3.2, cy - 4.0);
    if let Some(p) = arc.finish() {
        stroke_path(pm, &p, color, 1.8, xf);
    }
    let mut stem = PathBuilder::new();
    stem.move_to(cx, cy - 6.4);
    stem.line_to(cx, cy - 0.6);
    if let Some(p) = stem.finish() {
        stroke_path(pm, &p, color, 1.9, xf);
    }
}

/// Alpha-blends a decoded premultiplied RGBA8 character icon (`LoadedIcon`) centered at `(cx, cy)`
/// in logical popup coordinates, scaled cleanly to `target_logical_px × target_logical_px`.
pub(super) fn blit_custom_icon(
    pm: &mut Pixmap,
    icon: &LoadedIcon,
    cx: f32,
    cy: f32,
    target_logical_px: f32,
    xf: Transform,
) {
    if icon.width == 0 || icon.height == 0 {
        return;
    }
    let dst_w = pm.width() as i32;
    let dst_h = pm.height() as i32;
    let phys_cx = cx * xf.sx + xf.tx;
    let phys_cy = cy * xf.sy + xf.ty;
    let phys_w = (target_logical_px * xf.sx).round().max(1.0) as i32;
    let phys_h = (target_logical_px * xf.sy).round().max(1.0) as i32;
    let x0 = (phys_cx - phys_w as f32 * 0.5).round() as i32;
    let y0 = (phys_cy - phys_h as f32 * 0.5).round() as i32;

    let src = &icon.rgba_premultiplied;
    let sw = icon.width as usize;
    let sh = icon.height as usize;
    let dst = pm.data_mut();
    let dw = dst_w as usize;

    for dy in 0..phys_h {
        let py = y0 + dy;
        if py < 0 || py >= dst_h {
            continue;
        }
        let sy = ((dy as usize) * sh / (phys_h as usize)).min(sh - 1);
        for dx in 0..phys_w {
            let px = x0 + dx;
            if px < 0 || px >= dst_w {
                continue;
            }
            let sx = ((dx as usize) * sw / (phys_w as usize)).min(sw - 1);
            let si = (sy * sw + sx) * 4;
            let sa = src[si + 3];
            if sa == 0 {
                continue;
            }
            let di = (py as usize * dw + px as usize) * 4;
            if sa == 255 {
                dst[di..di + 4].copy_from_slice(&src[si..si + 4]);
            } else {
                let inv_a = 255 - sa as u16;
                dst[di] = src[si].saturating_add(((dst[di] as u16 * inv_a + 127) / 255) as u8);
                dst[di + 1] =
                    src[si + 1].saturating_add(((dst[di + 1] as u16 * inv_a + 127) / 255) as u8);
                dst[di + 2] =
                    src[si + 2].saturating_add(((dst[di + 2] as u16 * inv_a + 127) / 255) as u8);
                dst[di + 3] = sa.saturating_add(((dst[di + 3] as u16 * inv_a + 127) / 255) as u8);
            }
        }
    }
}

/// Draws a mini need icon (for the top HUD row), preferring a custom SVG/PNG from `custom_icons`
/// and falling back to the built-in vector icon library.
pub(super) fn draw_declarative_need_icon(
    pm: &mut Pixmap,
    custom_icons: &CharacterIcons,
    icon_key: Option<&str>,
    cx: f32,
    cy: f32,
    color: Color,
    xf: Transform,
) {
    if let Some(key) = icon_key {
        if let Some(loaded) = custom_icons.get(key) {
            blit_custom_icon(pm, loaded, cx, cy, 11.0, xf);
            return;
        }
        match key {
            "hunger" => {
                draw_need_icon(pm, NeedIcon::Hunger, cx, cy, color, xf);
                return;
            }
            "energy" => {
                draw_need_icon(pm, NeedIcon::Energy, cx, cy, color, xf);
                return;
            }
            "mood" | "heart" => {
                draw_need_icon(pm, NeedIcon::Mood, cx, cy, color, xf);
                return;
            }
            "hygiene" | "sparkle" | "star" => {
                draw_need_icon(pm, NeedIcon::Hygiene, cx, cy, color, xf);
                return;
            }
            other => {
                draw_extra_vector_icon(pm, other, cx, cy, 0.56, color, xf);
                return;
            }
        }
    }
    draw_need_icon(pm, NeedIcon::Hygiene, cx, cy, color, xf);
}

/// Draws an action icon (for both compact `Strip` buttons and `Tiles`), preferring a custom
/// SVG/PNG icon from `custom_icons` and falling back to the built-in vector icon library.
#[allow(clippy::too_many_arguments)]
pub(super) fn draw_declarative_action_icon(
    pm: &mut Pixmap,
    custom_icons: &CharacterIcons,
    icon_key: Option<&str>,
    cx: f32,
    cy: f32,
    size_px: f32,
    active: bool,
    xf: Transform,
) {
    if let Some(key) = icon_key {
        if let Some(loaded) = custom_icons.get(key) {
            blit_custom_icon(pm, loaded, cx, cy, size_px, xf);
            return;
        }
        match key {
            "milk" => {
                draw_food_icon(pm, FoodKind::Milk, cx, cy, xf);
                return;
            }
            "fish" => {
                draw_food_icon(pm, FoodKind::Fish, cx, cy, xf);
                return;
            }
            "ramen" => {
                draw_food_icon(pm, FoodKind::Ramen, cx, cy, xf);
                return;
            }
            "tuna" => {
                draw_food_icon(pm, FoodKind::Tuna, cx, cy, xf);
                return;
            }
            "treat" => {
                draw_food_icon(pm, FoodKind::Treat, cx, cy, xf);
                return;
            }
            "heart" | "mood" => {
                draw_tile_icon(pm, TileIcon::Heart, cx, cy, active, xf);
                return;
            }
            "moon" => {
                draw_tile_icon(pm, TileIcon::Moon, cx, cy, active, xf);
                return;
            }
            "sun" => {
                draw_tile_icon(pm, TileIcon::Sun, cx, cy, active, xf);
                return;
            }
            "brush" | "hygiene" => {
                draw_tile_icon(pm, TileIcon::Brush, cx, cy, active, xf);
                return;
            }
            "bath" => {
                draw_tile_icon(pm, TileIcon::Bath, cx, cy, active, xf);
                return;
            }
            "laser" => {
                draw_tile_icon(pm, TileIcon::Laser, cx, cy, active, xf);
                return;
            }
            "yarn" => {
                draw_tile_icon(pm, TileIcon::Yarn, cx, cy, active, xf);
                return;
            }
            "box" => {
                draw_tile_icon(pm, TileIcon::Box, cx, cy, active, xf);
                return;
            }
            other => {
                let scale = (size_px / 18.0).clamp(0.55, 1.3);
                let col = if active {
                    Color::from_rgba8(153, 206, 255, 255)
                } else {
                    Color::from_rgba8(142, 204, 248, 255)
                };
                draw_extra_vector_icon(pm, other, cx, cy, scale, col, xf);
                return;
            }
        }
    }
    draw_extra_vector_icon(
        pm,
        "star",
        cx,
        cy,
        (size_px / 18.0).clamp(0.55, 1.3),
        Color::from_rgba8(180, 210, 248, 255),
        xf,
    );
}

fn draw_extra_vector_icon(
    pm: &mut Pixmap,
    name: &str,
    cx: f32,
    cy: f32,
    scale: f32,
    color: Color,
    xf: Transform,
) {
    let icon_xf = xf
        .pre_translate(cx, cy)
        .pre_scale(scale, scale)
        .pre_translate(-cx, -cy);

    match name {
        "update" | "refresh" | "sync" => {
            draw_reset_icon(pm, cx, cy, color, icon_xf.pre_scale(1.45, 1.45).pre_translate(cx * (1.0 / 1.45 - 1.0), cy * (1.0 / 1.45 - 1.0)));
        }
        "terminal" | "shell" | "code" => {
            if let Some(frame) = rounded_rect_path(cx - 8.2, cy - 6.6, 16.4, 13.2, 2.6) {
                fill_path(pm, &frame, Color::from_rgba8(28, 32, 42, 235), icon_xf);
                stroke_path(pm, &frame, color, 1.5, icon_xf);
            }
            let mut pb = PathBuilder::new();
            pb.move_to(cx - 4.8, cy - 2.6);
            pb.line_to(cx - 1.2, cy + 0.2);
            pb.line_to(cx - 4.8, cy + 3.0);
            pb.move_to(cx + 0.6, cy + 3.0);
            pb.line_to(cx + 5.0, cy + 3.0);
            if let Some(p) = pb.finish() {
                stroke_path(pm, &p, color, 1.7, icon_xf);
            }
        }
        "network" | "mirror" | "globe" => {
            if let Some(circle) = ellipse_path(cx, cy, 7.2, 7.2) {
                stroke_path(pm, &circle, color, 1.5, icon_xf);
            }
            if let Some(meridian) = ellipse_path(cx, cy, 3.4, 7.2) {
                stroke_path(pm, &meridian, color, 1.2, icon_xf);
            }
            let mut eq = PathBuilder::new();
            eq.move_to(cx - 7.0, cy);
            eq.line_to(cx + 7.0, cy);
            if let Some(p) = eq.finish() {
                stroke_path(pm, &p, color, 1.2, icon_xf);
            }
        }
        "trash" | "clean" | "cache" | "broom" => {
            if let Some(lid) = rounded_rect_path(cx - 6.6, cy - 6.2, 13.2, 2.2, 1.0) {
                fill_path(pm, &lid, color, icon_xf);
            }
            if let Some(handle) = rounded_rect_path(cx - 2.4, cy - 8.0, 4.8, 2.0, 0.8) {
                fill_path(pm, &handle, color, icon_xf);
            }
            if let Some(bin) = rounded_rect_path(cx - 5.4, cy - 3.2, 10.8, 10.6, 1.8) {
                stroke_path(pm, &bin, color, 1.6, icon_xf);
            }
            let mut ribs = PathBuilder::new();
            ribs.move_to(cx - 2.0, cy - 0.8);
            ribs.line_to(cx - 2.0, cy + 5.2);
            ribs.move_to(cx + 2.0, cy - 0.8);
            ribs.line_to(cx + 2.0, cy + 5.2);
            if let Some(p) = ribs.finish() {
                stroke_path(pm, &p, color, 1.3, icon_xf);
            }
        }
        "book" | "wiki" | "docs" => {
            let mut pb = PathBuilder::new();
            pb.move_to(cx, cy - 5.2);
            pb.quad_to(cx - 4.2, cy - 6.8, cx - 8.0, cy - 5.0);
            pb.line_to(cx - 8.0, cy + 5.6);
            pb.quad_to(cx - 4.2, cy + 4.0, cx, cy + 5.6);
            pb.quad_to(cx + 4.2, cy + 4.0, cx + 8.0, cy + 5.6);
            pb.line_to(cx + 8.0, cy - 5.0);
            pb.quad_to(cx + 4.2, cy - 6.8, cx, cy - 5.2);
            pb.move_to(cx, cy - 5.2);
            pb.line_to(cx, cy + 5.6);
            if let Some(p) = pb.finish() {
                stroke_path(pm, &p, color, 1.6, icon_xf);
            }
        }
        "package" | "pkg" | "crate" => {
            let mut hex = PathBuilder::new();
            hex.move_to(cx, cy - 7.8);
            hex.line_to(cx + 7.2, cy - 3.6);
            hex.line_to(cx + 7.2, cy + 3.8);
            hex.line_to(cx, cy + 7.8);
            hex.line_to(cx - 7.2, cy + 3.8);
            hex.line_to(cx - 7.2, cy - 3.6);
            hex.close();
            if let Some(p) = hex.finish() {
                stroke_path(pm, &p, color, 1.6, icon_xf);
            }
            let mut inner = PathBuilder::new();
            inner.move_to(cx - 7.0, cy - 3.5);
            inner.line_to(cx, cy + 0.3);
            inner.line_to(cx + 7.0, cy - 3.5);
            inner.move_to(cx, cy + 0.3);
            inner.line_to(cx, cy + 7.6);
            if let Some(p) = inner.finish() {
                stroke_path(pm, &p, color, 1.4, icon_xf);
            }
        }
        "wrench" | "tool" | "config" => {
            let mut pb = PathBuilder::new();
            pb.move_to(cx - 5.5, cy + 5.5);
            pb.line_to(cx + 3.2, cy - 3.2);
            if let Some(p) = pb.finish() {
                stroke_path(pm, &p, color, 2.8, icon_xf);
            }
            if let Some(head) = ellipse_path(cx + 4.2, cy - 4.2, 3.6, 3.6) {
                stroke_path(pm, &head, color, 1.8, icon_xf);
            }
        }
        "shield" | "security" => {
            let mut pb = PathBuilder::new();
            pb.move_to(cx, cy - 7.8);
            pb.line_to(cx + 6.8, cy - 4.8);
            pb.line_to(cx + 5.8, cy + 1.8);
            pb.quad_to(cx + 3.6, cy + 6.2, cx, cy + 8.0);
            pb.quad_to(cx - 3.6, cy + 6.2, cx - 5.8, cy + 1.8);
            pb.line_to(cx - 6.8, cy - 4.8);
            pb.close();
            if let Some(p) = pb.finish() {
                stroke_path(pm, &p, color, 1.7, icon_xf);
            }
        }
        "cpu" | "compile" => {
            if let Some(core) = rounded_rect_path(cx - 4.8, cy - 4.8, 9.6, 9.6, 1.8) {
                stroke_path(pm, &core, color, 1.6, icon_xf);
            }
            let mut pins = PathBuilder::new();
            for offset in [-2.6, 0.0, 2.6] {
                pins.move_to(cx + offset, cy - 7.6);
                pins.line_to(cx + offset, cy - 5.0);
                pins.move_to(cx + offset, cy + 5.0);
                pins.line_to(cx + offset, cy + 7.6);
                pins.move_to(cx - 7.6, cy + offset);
                pins.line_to(cx - 5.0, cy + offset);
                pins.move_to(cx + 5.0, cy + offset);
                pins.line_to(cx + 7.6, cy + offset);
            }
            if let Some(p) = pins.finish() {
                stroke_path(pm, &p, color, 1.4, icon_xf);
            }
        }
        "gamepad" | "minigame" | "game" => {
            if let Some(body) = rounded_rect_path(cx - 8.2, cy - 4.6, 16.4, 9.2, 4.2) {
                stroke_path(pm, &body, color, 1.6, icon_xf);
            }
            let mut dpad = PathBuilder::new();
            dpad.move_to(cx - 5.6, cy);
            dpad.line_to(cx - 2.0, cy);
            dpad.move_to(cx - 3.8, cy - 1.8);
            dpad.line_to(cx - 3.8, cy + 1.8);
            if let Some(p) = dpad.finish() {
                stroke_path(pm, &p, color, 1.4, icon_xf);
            }
            for (bx, by) in [(cx + 2.8, cy + 1.2), (cx + 5.0, cy - 1.0)] {
                if let Some(dot) = ellipse_path(bx, by, 1.2, 1.2) {
                    fill_path(pm, &dot, color, icon_xf);
                }
            }
        }
        "warning" | "alert" => {
            let mut tri = PathBuilder::new();
            tri.move_to(cx, cy - 7.2);
            tri.line_to(cx + 7.4, cy + 6.2);
            tri.line_to(cx - 7.4, cy + 6.2);
            tri.close();
            if let Some(p) = tri.finish() {
                stroke_path(pm, &p, Color::from_rgba8(248, 196, 68, 255), 1.7, icon_xf);
            }
        }
        _ => {
            draw_need_icon(pm, NeedIcon::Hygiene, cx, cy, color, icon_xf);
        }
    }
}
