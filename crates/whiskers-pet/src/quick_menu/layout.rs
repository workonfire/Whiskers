use tiny_skia::{Color, PathBuilder, Transform};
use whiskers_core::{ActionGroupStyle, PomodoroPhase, TextKey, tr};

use crate::gfx::{ellipse_path, fill_path, rounded_rect_path, stroke_path};

use super::QuickMenuBubble;
use super::icons::{
    ActionIconTarget, TileIcon, TileTone, draw_declarative_action_icon, draw_declarative_need_icon,
    draw_eye_icon, draw_mini_fish_icon, draw_pause_icon, draw_play_icon, draw_power_icon,
    draw_reset_icon, draw_sliders_icon, draw_tile_icon, draw_timer_icon,
};
use super::text::LabelStyle;
use super::model::{
    HitZone, QuickMenuAction, QuickMenuActionGroup, QuickMenuModel, Rect, STRIP_GROUP_H,
    TILE_HEADER_H, TILE_ROW_GAP, TILE_ROW_H,
};

impl QuickMenuBubble {
    pub(super) fn draw_mini_hud(
        &mut self,
        model: &QuickMenuModel,
        x: f32,
        y: f32,
        w: f32,
        xf: Transform,
    ) {
        let coins_w = 64.0;
        let meters_w = w - coins_w - 8.0; // 204.0
        let count = model.needs.len();
        if count > 0 {
            let gap = 5.0;
            let item_w = (meters_w - gap * (count as f32 - 1.0)) / count as f32;

            for (i, need) in model.needs.iter().enumerate() {
                let mx = x + i as f32 * (item_w + gap);
                let pct = need.value.clamp(0.0, 100.0);
                let color = if pct < need.warn_below {
                    Color::from_rgba8(246, 97, 81, 255)
                } else {
                    let [r, g, b] = need.color_rgb;
                    Color::from_rgba8(r, g, b, 255)
                };
                draw_declarative_need_icon(
                    &mut self.pixmap,
                    &self.icons,
                    need.icon.as_deref(),
                    mx + 6.0,
                    y + 7.5,
                    color,
                    xf,
                );
                let label = format!("{}", pct.round() as u32);
                self.draw_text_left_fitted(
                    &label,
                    (mx + 15.0, y + 12.0),
                    LabelStyle {
                        size_logical: 12.0,
                        max_w: item_w - 15.0,
                        color: Color::from_rgba8(226, 226, 232, 235),
                        semi_bold: false,
                    },
                );

                let bar_y = y + 19.5;
                let bar_h = 4.5;
                if let Some(track) = rounded_rect_path(mx, bar_y, item_w, bar_h, 2.25) {
                    fill_path(
                        &mut self.pixmap,
                        &track,
                        Color::from_rgba8(255, 255, 255, 24),
                        xf,
                    );
                }
                let fill_w = (item_w * (pct / 100.0)).max(if pct > 0.5 { 4.5 } else { 0.0 });
                if fill_w > 0.5 {
                    if let Some(bar) = rounded_rect_path(mx, bar_y, fill_w, bar_h, 2.25) {
                        fill_path(&mut self.pixmap, &bar, color, xf);
                    }
                }
            }
        }

        // Shared Fish Coins Pill on the right
        let pill_x = x + w - coins_w;
        let pill_y = y + 1.0;
        let pill_h = 26.0;
        if let Some(pill) = rounded_rect_path(pill_x, pill_y, coins_w, pill_h, 13.0) {
            fill_path(
                &mut self.pixmap,
                &pill,
                Color::from_rgba8(53, 132, 228, 42),
                xf,
            );
            stroke_path(
                &mut self.pixmap,
                &pill,
                Color::from_rgba8(98, 160, 234, 110),
                1.0,
                xf,
            );
        }
        draw_mini_fish_icon(
            &mut self.pixmap,
            pill_x + 14.0,
            pill_y + pill_h * 0.5,
            Color::from_rgba8(153, 193, 241, 255),
            xf,
        );
        let coin_txt = format!("{}", model.fish_coins);
        self.draw_text_centered_fitted(
            &coin_txt,
            (pill_x + 41.0, pill_y + 17.5),
            LabelStyle {
                size_logical: 12.5,
                max_w: coins_w - 24.0,
                color: Color::from_rgba8(224, 238, 255, 255),
                semi_bold: true,
            },
        );
    }

    pub(super) fn draw_action_group(
        &mut self,
        group: &QuickMenuActionGroup,
        x: f32,
        y: f32,
        w: f32,
        xf: Transform,
    ) -> f32 {
        match group.style {
            ActionGroupStyle::Strip => {
                self.draw_strip_group(group, x, y, w, xf);
                STRIP_GROUP_H
            }
            ActionGroupStyle::Tiles => {
                self.draw_tiles_group(group, x, y, w, xf);
                group.layout_height()
            }
        }
    }

    fn draw_strip_group(
        &mut self,
        group: &QuickMenuActionGroup,
        x: f32,
        y: f32,
        w: f32,
        xf: Transform,
    ) {
        self.draw_text_left(
            &group.title,
            x + 1.0,
            y + 12.0,
            12.0,
            Color::from_rgba8(178, 178, 188, 255),
            true,
        );

        if let Some(QuickMenuAction::TriggerAction(hovered_id)) = &self.hovered
            && let Some(item) = group
                .items
                .iter()
                .find(|it| &it.id == hovered_id && it.cooldown_secs == 0 && !it.need_full)
        {
            self.draw_text_right(
                &item.label,
                x + w - 1.0,
                y + 12.0,
                12.0,
                Color::from_rgba8(120, 174, 237, 255),
                true,
            );
        }

        let btn_y = y + 18.0;
        let btn_h = 34.0;
        let gap = 6.0;
        let count = group.items.len().max(1) as f32;
        let btn_w = (w - gap * (count - 1.0)) / count;

        for (i, item) in group.items.iter().enumerate() {
            let bx = x + i as f32 * (btn_w + gap);
            let rect = Rect::new(bx, btn_y, btn_w, btn_h);
            let action = QuickMenuAction::TriggerAction(item.id.clone());

            if item.cooldown_secs > 0 || item.need_full {
                if let Some(p) = rounded_rect_path(rect.x, rect.y, rect.w, rect.h, 10.0) {
                    fill_path(
                        &mut self.pixmap,
                        &p,
                        Color::from_rgba8(42, 42, 48, 220),
                        xf,
                    );
                    stroke_path(
                        &mut self.pixmap,
                        &p,
                        Color::from_rgba8(255, 255, 255, 10),
                        1.0,
                        xf,
                    );
                }
                draw_declarative_action_icon(
                    &mut self.pixmap,
                    &self.icons,
                    item.icon.as_deref(),
                    ActionIconTarget {
                        cx: rect.cx(),
                        cy: rect.cy(),
                        size_px: 18.0,
                        active: false,
                    },
                    xf,
                );
                if let Some(p) = rounded_rect_path(rect.x, rect.y, rect.w, rect.h, 10.0) {
                    fill_path(
                        &mut self.pixmap,
                        &p,
                        Color::from_rgba8(32, 32, 38, 175),
                        xf,
                    );
                }
                let badge = if item.cooldown_secs > 0 {
                    format!("{}s", item.cooldown_secs)
                } else {
                    "100%".to_string()
                };
                self.draw_text_centered_fitted(
                    &badge,
                    (rect.cx(), rect.cy() + 4.5),
                    LabelStyle {
                        size_logical: if item.cooldown_secs > 0 { 12.5 } else { 11.0 },
                        max_w: rect.w - 6.0,
                        color: Color::from_rgba8(220, 226, 238, 245),
                        semi_bold: true,
                    },
                );
                continue;
            }

            let is_hover = self.hovered.as_ref() == Some(&action);
            let is_pressed = self.pressed.as_ref() == Some(&action);
            self.hit_zones.push(HitZone { rect, action });

            let bg = if is_pressed {
                Color::from_rgba8(42, 42, 48, 255)
            } else if is_hover {
                Color::from_rgba8(64, 64, 74, 255)
            } else {
                Color::from_rgba8(49, 49, 55, 255)
            };
            let border = if is_hover {
                Color::from_rgba8(98, 160, 234, 175)
            } else {
                Color::from_rgba8(255, 255, 255, 18)
            };

            if let Some(p) = rounded_rect_path(rect.x, rect.y, rect.w, rect.h, 10.0) {
                fill_path(&mut self.pixmap, &p, bg, xf);
                stroke_path(&mut self.pixmap, &p, border, 1.0, xf);
            }
            draw_declarative_action_icon(
                &mut self.pixmap,
                &self.icons,
                item.icon.as_deref(),
                ActionIconTarget {
                    cx: rect.cx(),
                    cy: rect.cy(),
                    size_px: 18.0,
                    active: item.active,
                },
                xf,
            );
        }
    }

    fn draw_tiles_group(
        &mut self,
        group: &QuickMenuActionGroup,
        x: f32,
        y: f32,
        w: f32,
        xf: Transform,
    ) {
        let mut cursor_y = y;
        if group.show_title {
            self.draw_text_left(
                &group.title,
                x + 1.0,
                cursor_y + 12.0,
                12.0,
                Color::from_rgba8(178, 178, 188, 255),
                true,
            );
            cursor_y += TILE_HEADER_H;
        }

        let col_gap = 6.0;
        for (row_idx, chunk) in group.items.chunks(4).enumerate() {
            let count = chunk.len() as f32;
            let tile_w = (w - col_gap * (count - 1.0)) / count;
            let ty = cursor_y + row_idx as f32 * (TILE_ROW_H + TILE_ROW_GAP);

            for (col, item) in chunk.iter().enumerate() {
                let tx = x + col as f32 * (tile_w + col_gap);
                let rect = Rect::new(tx, ty, tile_w, TILE_ROW_H);
                let action = QuickMenuAction::TriggerAction(item.id.clone());

                if item.cooldown_secs > 0 || item.need_full {
                    if let Some(p) = rounded_rect_path(rect.x, rect.y, rect.w, rect.h, 12.0) {
                        fill_path(
                            &mut self.pixmap,
                            &p,
                            Color::from_rgba8(42, 42, 48, 220),
                            xf,
                        );
                        stroke_path(
                            &mut self.pixmap,
                            &p,
                            Color::from_rgba8(255, 255, 255, 10),
                            1.0,
                            xf,
                        );
                    }
                    draw_declarative_action_icon(
                        &mut self.pixmap,
                        &self.icons,
                        item.icon.as_deref(),
                        ActionIconTarget {
                            cx: rect.cx(),
                            cy: rect.y + 21.5,
                            size_px: 18.0,
                            active: false,
                        },
                        xf,
                    );
                    if let Some(p) = rounded_rect_path(rect.x, rect.y, rect.w, rect.h, 12.0) {
                        fill_path(
                            &mut self.pixmap,
                            &p,
                            Color::from_rgba8(36, 36, 42, 155),
                            xf,
                        );
                    }
                    let status_label = if item.cooldown_secs > 0 {
                        format!("{}s", item.cooldown_secs)
                    } else {
                        "100%".to_string()
                    };
                    self.draw_text_centered_fitted(
                        &status_label,
                        (rect.cx(), rect.y + 47.5),
                        LabelStyle {
                            size_logical: 12.0,
                            max_w: rect.w - 8.0,
                            color: Color::from_rgba8(174, 182, 198, 240),
                            semi_bold: true,
                        },
                    );
                    continue;
                }

                let tone = if item.active {
                    TileTone::AccentBlue
                } else {
                    TileTone::Neutral
                };
                let is_hover = self.hovered.as_ref() == Some(&action);
                let is_pressed = self.pressed.as_ref() == Some(&action);
                self.hit_zones.push(HitZone { rect, action });

                let (bg, border, text_col) = tile_colors(tone, is_pressed, is_hover);
                if let Some(p) = rounded_rect_path(rect.x, rect.y, rect.w, rect.h, 12.0) {
                    fill_path(&mut self.pixmap, &p, bg, xf);
                    stroke_path(&mut self.pixmap, &p, border, 1.0, xf);
                }

                if item.active {
                    if let Some(dot) = ellipse_path(rect.x + rect.w - 9.0, rect.y + 9.0, 2.8, 2.8)
                    {
                        fill_path(&mut self.pixmap, &dot, Color::from_rgba8(120, 174, 237, 255), xf);
                    }
                } else if item.is_minigame {
                    // Subtle purple game indicator dot in the top-right corner of mini-game tiles.
                    if let Some(dot) = ellipse_path(rect.x + rect.w - 9.0, rect.y + 9.0, 2.5, 2.5)
                    {
                        fill_path(&mut self.pixmap, &dot, Color::from_rgba8(172, 138, 245, 235), xf);
                    }
                }

                draw_declarative_action_icon(
                    &mut self.pixmap,
                    &self.icons,
                    item.icon.as_deref(),
                    ActionIconTarget {
                        cx: rect.cx(),
                        cy: rect.y + 21.5,
                        size_px: 18.0,
                        active: item.active,
                    },
                    xf,
                );
                self.draw_text_centered_fitted(
                    &item.label,
                    (rect.cx(), rect.y + 47.5),
                    LabelStyle {
                        size_logical: 12.0,
                        max_w: rect.w - 8.0,
                        color: text_col,
                        semi_bold: false,
                    },
                );
            }
        }
    }

    pub(super) fn draw_toys_row(
        &mut self,
        model: &QuickMenuModel,
        x: f32,
        y: f32,
        w: f32,
        xf: Transform,
    ) {
        let lang = model.language;
        let col_gap = 7.0;
        let toy_tiles = [
            (
                QuickMenuAction::ToggleLaser,
                TileIcon::Laser,
                tr(lang, TextKey::QuickTileLaser),
                if model.laser_active {
                    TileTone::AccentCoral
                } else {
                    TileTone::Neutral
                },
            ),
            (
                QuickMenuAction::ToggleBall,
                TileIcon::Yarn,
                tr(lang, TextKey::QuickTileYarn),
                if model.ball_active {
                    TileTone::AccentCoral
                } else {
                    TileTone::Neutral
                },
            ),
            (
                QuickMenuAction::ToggleBox,
                TileIcon::Box,
                tr(lang, TextKey::QuickTileBox),
                if model.box_active {
                    TileTone::AccentBlue
                } else {
                    TileTone::Neutral
                },
            ),
        ];

        let count = toy_tiles.len() as f32;
        let tile_w = (w - col_gap * (count - 1.0)) / count;

        for (col, (action, icon, label, tone)) in toy_tiles.into_iter().enumerate() {
            let tx = x + col as f32 * (tile_w + col_gap);
            let rect = Rect::new(tx, y, tile_w, TILE_ROW_H);

            let is_hover = self.hovered.as_ref() == Some(&action);
            let is_pressed = self.pressed.as_ref() == Some(&action);
            self.hit_zones.push(HitZone { rect, action });

            let (bg, border, text_col) = tile_colors(tone, is_pressed, is_hover);
            if let Some(p) = rounded_rect_path(rect.x, rect.y, rect.w, rect.h, 12.0) {
                fill_path(&mut self.pixmap, &p, bg, xf);
                stroke_path(&mut self.pixmap, &p, border, 1.0, xf);
            }

            if tone != TileTone::Neutral {
                let dot_col = match tone {
                    TileTone::AccentCoral => Color::from_rgba8(255, 110, 128, 255),
                    _ => Color::from_rgba8(120, 174, 237, 255),
                };
                if let Some(dot) = ellipse_path(rect.x + rect.w - 9.0, rect.y + 9.0, 2.8, 2.8) {
                    fill_path(&mut self.pixmap, &dot, dot_col, xf);
                }
            }

            draw_tile_icon(
                &mut self.pixmap,
                icon,
                rect.cx(),
                rect.y + 21.5,
                tone != TileTone::Neutral,
                xf,
            );
            self.draw_text_centered_fitted(
                label,
                (rect.cx(), rect.y + 47.5),
                LabelStyle {
                    size_logical: 12.0,
                    max_w: rect.w - 8.0,
                    color: text_col,
                    semi_bold: false,
                },
            );
        }
    }

    pub(super) fn draw_focus_strip(
        &mut self,
        model: &QuickMenuModel,
        x: f32,
        y: f32,
        w: f32,
        xf: Transform,
    ) {
        let lang = model.language;
        let h = 36.0;
        let rect = Rect::new(x, y, w, h);

        match model.pomodoro.phase {
            PomodoroPhase::Idle => {
                let action = QuickMenuAction::StartPomodoro;
                let is_hover = self.hovered.as_ref() == Some(&action);
                let is_pressed = self.pressed.as_ref() == Some(&action);
                self.hit_zones.push(HitZone { rect, action });

                let bg = if is_pressed {
                    Color::from_rgba8(40, 40, 46, 255)
                } else if is_hover {
                    Color::from_rgba8(64, 64, 74, 255)
                } else {
                    Color::from_rgba8(49, 49, 55, 255)
                };
                let border = if is_hover {
                    Color::from_rgba8(98, 160, 234, 155)
                } else {
                    Color::from_rgba8(255, 255, 255, 18)
                };
                if let Some(p) = rounded_rect_path(rect.x, rect.y, rect.w, rect.h, 11.0) {
                    fill_path(&mut self.pixmap, &p, bg, xf);
                    stroke_path(&mut self.pixmap, &p, border, 1.0, xf);
                }

                draw_timer_icon(
                    &mut self.pixmap,
                    rect.x + 18.0,
                    rect.cy(),
                    Color::from_rgba8(153, 193, 241, 255),
                    xf,
                );
                self.draw_text_left_fitted(
                    tr(lang, TextKey::QuickFocusIdle),
                    (rect.x + 34.0, rect.y + 22.8),
                    LabelStyle {
                        size_logical: 13.0,
                        max_w: rect.w - 60.0,
                        color: Color::from_rgba8(236, 236, 242, 255),
                        semi_bold: false,
                    },
                );
                draw_play_icon(
                    &mut self.pixmap,
                    rect.x + rect.w - 17.0,
                    rect.cy(),
                    4.2,
                    Color::from_rgba8(168, 174, 188, 220),
                    xf,
                );
            }
            phase => {
                let (dot_col, phase_label, tint, rim) = match phase {
                    PomodoroPhase::Working => (
                        Color::from_rgba8(98, 160, 234, 255),
                        tr(lang, TextKey::QuickFocusWork),
                        Color::from_rgba8(53, 132, 228, 48),
                        Color::from_rgba8(98, 160, 234, 155),
                    ),
                    PomodoroPhase::Break => (
                        Color::from_rgba8(87, 227, 137, 255),
                        tr(lang, TextKey::QuickFocusBreak),
                        Color::from_rgba8(46, 194, 126, 48),
                        Color::from_rgba8(87, 227, 137, 155),
                    ),
                    PomodoroPhase::Paused { .. } => (
                        Color::from_rgba8(248, 228, 92, 255),
                        tr(lang, TextKey::QuickFocusPaused),
                        Color::from_rgba8(245, 194, 17, 40),
                        Color::from_rgba8(248, 228, 92, 145),
                    ),
                    PomodoroPhase::Idle => unreachable!(),
                };

                if let Some(p) = rounded_rect_path(rect.x, rect.y, rect.w, rect.h, 11.0) {
                    fill_path(&mut self.pixmap, &p, tint, xf);
                    stroke_path(&mut self.pixmap, &p, rim, 1.0, xf);
                }

                if let Some(dot) = ellipse_path(rect.x + 14.0, rect.cy(), 3.6, 3.6) {
                    fill_path(&mut self.pixmap, &dot, dot_col, xf);
                }

                let time_txt = model.pomodoro.formatted_remaining();
                let combined = format!("{phase_label} · {time_txt}");
                self.draw_text_left_fitted(
                    &combined,
                    (rect.x + 25.0, rect.y + 22.8),
                    LabelStyle {
                        size_logical: 13.0,
                        max_w: rect.w - 92.0,
                        color: Color::from_rgba8(242, 244, 250, 255),
                        semi_bold: true,
                    },
                );

                let btn_w = 26.0;
                let btn_h = 24.0;
                let btn_y = rect.y + 6.0;
                let reset_rect = Rect::new(rect.x + rect.w - btn_w - 5.0, btn_y, btn_w, btn_h);
                let toggle_rect = Rect::new(reset_rect.x - btn_w - 4.0, btn_y, btn_w, btn_h);

                let toggle_action = if matches!(phase, PomodoroPhase::Paused { .. }) {
                    QuickMenuAction::ResumePomodoro
                } else {
                    QuickMenuAction::PausePomodoro
                };

                self.hit_zones.push(HitZone {
                    rect: toggle_rect,
                    action: toggle_action.clone(),
                });
                self.hit_zones.push(HitZone {
                    rect: reset_rect,
                    action: QuickMenuAction::ResetPomodoro,
                });

                for (r, act) in [
                    (toggle_rect, toggle_action),
                    (reset_rect, QuickMenuAction::ResetPomodoro),
                ] {
                    let is_hover = self.hovered.as_ref() == Some(&act);
                    let is_pressed = self.pressed.as_ref() == Some(&act);
                    let bbg = if is_pressed {
                        Color::from_rgba8(255, 255, 255, 48)
                    } else if is_hover {
                        Color::from_rgba8(255, 255, 255, 36)
                    } else {
                        Color::from_rgba8(255, 255, 255, 18)
                    };
                    if let Some(p) = rounded_rect_path(r.x, r.y, r.w, r.h, 7.0) {
                        fill_path(&mut self.pixmap, &p, bbg, xf);
                    }
                }

                let icon_col = Color::from_rgba8(242, 245, 252, 255);
                if matches!(phase, PomodoroPhase::Paused { .. }) {
                    draw_play_icon(
                        &mut self.pixmap,
                        toggle_rect.cx() + 0.8,
                        toggle_rect.cy(),
                        4.2,
                        icon_col,
                        xf,
                    );
                } else {
                    draw_pause_icon(
                        &mut self.pixmap,
                        toggle_rect.cx(),
                        toggle_rect.cy(),
                        icon_col,
                        xf,
                    );
                }
                draw_reset_icon(
                    &mut self.pixmap,
                    reset_rect.cx(),
                    reset_rect.cy(),
                    icon_col,
                    xf,
                );
            }
        }
    }

    pub(super) fn draw_footer(
        &mut self,
        model: &QuickMenuModel,
        x: f32,
        y: f32,
        w: f32,
        xf: Transform,
    ) {
        let lang = model.language;
        let h = 36.0;
        let icon_btn_w = 36.0;
        let gap = 6.0;
        let panel_w = w - icon_btn_w * 2.0 - gap * 2.0;

        let panel_rect = Rect::new(x, y, panel_w, h);
        let hide_rect = Rect::new(x + panel_w + gap, y, icon_btn_w, h);
        let quit_rect = Rect::new(hide_rect.x + icon_btn_w + gap, y, icon_btn_w, h);

        self.hit_zones.push(HitZone {
            rect: panel_rect,
            action: QuickMenuAction::OpenPanel,
        });
        self.hit_zones.push(HitZone {
            rect: hide_rect,
            action: QuickMenuAction::ToggleHidden,
        });
        self.hit_zones.push(HitZone {
            rect: quit_rect,
            action: QuickMenuAction::Shutdown,
        });

        let panel_hover = self.hovered == Some(QuickMenuAction::OpenPanel);
        let panel_press = self.pressed == Some(QuickMenuAction::OpenPanel);
        let panel_bg = if panel_press {
            Color::from_rgba8(44, 114, 198, 255)
        } else if panel_hover {
            Color::from_rgba8(64, 146, 240, 255)
        } else {
            Color::from_rgba8(53, 132, 228, 225)
        };
        if let Some(p) =
            rounded_rect_path(panel_rect.x, panel_rect.y, panel_rect.w, panel_rect.h, 10.0)
        {
            fill_path(&mut self.pixmap, &p, panel_bg, xf);
        }

        let footer_label = match self.hovered {
            Some(QuickMenuAction::ToggleHidden) => {
                if model.hidden {
                    tr(lang, TextKey::ActionShow)
                } else {
                    tr(lang, TextKey::ActionHide)
                }
            }
            Some(QuickMenuAction::Shutdown) => tr(lang, TextKey::ActionShutdownPet),
            _ => tr(lang, TextKey::QuickOpenPanel),
        };
        let show_sliders_icon = !matches!(
            self.hovered,
            Some(QuickMenuAction::ToggleHidden | QuickMenuAction::Shutdown)
        );
        if show_sliders_icon {
            draw_sliders_icon(
                &mut self.pixmap,
                panel_rect.x + 19.0,
                panel_rect.cy(),
                Color::WHITE,
                xf,
            );
            self.draw_text_centered_fitted(
                footer_label,
                (panel_rect.cx() + 8.0, panel_rect.y + 23.0),
                LabelStyle {
                    size_logical: 13.2,
                    max_w: panel_rect.w - 36.0,
                    color: Color::WHITE,
                    semi_bold: true,
                },
            );
        } else {
            self.draw_text_centered_fitted(
                footer_label,
                (panel_rect.cx(), panel_rect.y + 22.8),
                LabelStyle {
                    size_logical: 12.5,
                    max_w: panel_rect.w - 14.0,
                    color: Color::from_rgba8(245, 247, 255, 245),
                    semi_bold: false,
                },
            );
        }

        let hide_hover = self.hovered == Some(QuickMenuAction::ToggleHidden);
        let hide_press = self.pressed == Some(QuickMenuAction::ToggleHidden);
        let hide_bg = if hide_press {
            Color::from_rgba8(40, 40, 46, 255)
        } else if hide_hover {
            Color::from_rgba8(64, 64, 74, 255)
        } else {
            Color::from_rgba8(49, 49, 55, 255)
        };
        if let Some(p) =
            rounded_rect_path(hide_rect.x, hide_rect.y, hide_rect.w, hide_rect.h, 10.0)
        {
            fill_path(&mut self.pixmap, &p, hide_bg, xf);
            stroke_path(
                &mut self.pixmap,
                &p,
                Color::from_rgba8(255, 255, 255, if hide_hover { 42 } else { 18 }),
                1.0,
                xf,
            );
        }
        draw_eye_icon(
            &mut self.pixmap,
            hide_rect.cx(),
            hide_rect.cy(),
            !model.hidden,
            Color::from_rgba8(220, 220, 228, 255),
            xf,
        );

        let quit_hover = self.hovered == Some(QuickMenuAction::Shutdown);
        let quit_press = self.pressed == Some(QuickMenuAction::Shutdown);
        let (quit_bg, quit_border, quit_icon_col) = if quit_press {
            (
                Color::from_rgba8(224, 27, 36, 130),
                Color::from_rgba8(246, 97, 81, 220),
                Color::from_rgba8(255, 225, 222, 255),
            )
        } else if quit_hover {
            (
                Color::from_rgba8(224, 27, 36, 84),
                Color::from_rgba8(246, 97, 81, 185),
                Color::from_rgba8(255, 138, 128, 255),
            )
        } else {
            (
                Color::from_rgba8(49, 49, 55, 255),
                Color::from_rgba8(255, 255, 255, 18),
                Color::from_rgba8(216, 152, 152, 235),
            )
        };
        if let Some(p) =
            rounded_rect_path(quit_rect.x, quit_rect.y, quit_rect.w, quit_rect.h, 10.0)
        {
            fill_path(&mut self.pixmap, &p, quit_bg, xf);
            stroke_path(&mut self.pixmap, &p, quit_border, 1.0, xf);
        }
        draw_power_icon(
            &mut self.pixmap,
            quit_rect.cx(),
            quit_rect.cy(),
            quit_icon_col,
            xf,
        );
    }

    pub(super) fn draw_divider(&mut self, x: f32, y: f32, w: f32, xf: Transform) {
        let sy = xf.sy.max(1.0);
        let snapped_y = ((y * sy).round() + 0.5) / sy;
        let mut pb = PathBuilder::new();
        pb.move_to(x, snapped_y);
        pb.line_to(x + w, snapped_y);
        if let Some(path) = pb.finish() {
            stroke_path(
                &mut self.pixmap,
                &path,
                Color::from_rgba8(255, 255, 255, 18),
                1.0 / sy,
                xf,
            );
        }
    }
}

fn tile_colors(tone: TileTone, is_pressed: bool, is_hover: bool) -> (Color, Color, Color) {
    match (tone, is_pressed, is_hover) {
        (TileTone::AccentBlue, true, _) => (
            Color::from_rgba8(53, 132, 228, 95),
            Color::from_rgba8(120, 174, 237, 230),
            Color::from_rgba8(236, 245, 255, 255),
        ),
        (TileTone::AccentBlue, false, true) => (
            Color::from_rgba8(53, 132, 228, 82),
            Color::from_rgba8(120, 174, 237, 225),
            Color::from_rgba8(240, 247, 255, 255),
        ),
        (TileTone::AccentBlue, false, false) => (
            Color::from_rgba8(53, 132, 228, 58),
            Color::from_rgba8(98, 160, 234, 175),
            Color::from_rgba8(225, 239, 255, 255),
        ),
        (TileTone::AccentCoral, true, _) => (
            Color::from_rgba8(230, 74, 96, 95),
            Color::from_rgba8(255, 123, 138, 230),
            Color::from_rgba8(255, 238, 240, 255),
        ),
        (TileTone::AccentCoral, false, true) => (
            Color::from_rgba8(230, 74, 96, 82),
            Color::from_rgba8(255, 123, 138, 220),
            Color::from_rgba8(255, 240, 242, 255),
        ),
        (TileTone::AccentCoral, false, false) => (
            Color::from_rgba8(230, 74, 96, 56),
            Color::from_rgba8(246, 97, 114, 175),
            Color::from_rgba8(255, 230, 234, 255),
        ),
        (TileTone::Neutral, true, _) => (
            Color::from_rgba8(40, 40, 46, 255),
            Color::from_rgba8(255, 255, 255, 22),
            Color::from_rgba8(235, 235, 240, 255),
        ),
        (TileTone::Neutral, false, true) => (
            Color::from_rgba8(64, 64, 74, 255),
            Color::from_rgba8(255, 255, 255, 42),
            Color::from_rgba8(248, 248, 252, 255),
        ),
        (TileTone::Neutral, false, false) => (
            Color::from_rgba8(49, 49, 55, 255),
            Color::from_rgba8(255, 255, 255, 18),
            Color::from_rgba8(224, 224, 232, 245),
        ),
    }
}
