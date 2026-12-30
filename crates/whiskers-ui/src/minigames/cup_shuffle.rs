use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::Duration;

use gtk4::glib;
use gtk4::prelude::*;
use whiskers_core::{CupShuffleParams, Language, TextKey, tr};

use super::{SimpleRng, rounded_fill, rounded_stroke};

const PLAYFIELD_W: f32 = 360.0;
const PLAYFIELD_H: f32 = 210.0;
const CUP_W: f32 = 72.0;
const CUP_H: f32 = 66.0;
const CUP_BASE_Y: f32 = 132.0;
const CUP_LIFT_PX: f32 = 46.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ShufflePhase {
    Reveal,
    Cover,
    Shuffling,
    Guessing,
    Result,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ActiveSwap {
    pub cup_a: usize,
    pub cup_b: usize,
    pub progress: f32,
}

/// Pure headless state for the `cup_shuffle` ("shell game / cardboard boxes") mini-game template.
#[derive(Debug, Clone)]
pub struct CupShuffleState {
    pub total_rounds: u32,
    pub current_round: u32,
    pub cup_count: usize,
    /// `cup_slots[cup_id]` holds the current slot index (`0..cup_count`) of that cup.
    pub cup_slots: Vec<usize>,
    pub target_cup: usize,
    pub chosen_cup: Option<usize>,
    pub last_correct: Option<bool>,
    pub correct_guesses: u32,
    pub phase: ShufflePhase,
    pub phase_timer: f32,
    pub swaps_base: u32,
    pub swaps_remaining: u32,
    pub base_swap_secs: f32,
    pub active_swap: Option<ActiveSwap>,
    pub cup_emoji: String,
    pub target_emoji: String,
    rng: SimpleRng,
}

impl CupShuffleState {
    pub fn new(params: &CupShuffleParams, _lang: Language, seed: u64) -> Self {
        let mut rng = SimpleRng::new(seed);
        let total_rounds = params.rounds.clamp(1, 6);
        let cup_count = params.cups.clamp(3, 4) as usize;
        let swaps_base = params.swaps_base.clamp(2, 10);
        let base_swap_secs = (params.swap_duration_ms.clamp(150, 900) as f32) / 1000.0;
        let cup_emoji = params
            .cup_emoji
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .unwrap_or("📦")
            .to_string();
        let target_emoji = params
            .target_item
            .as_ref()
            .and_then(|item| item.emoji.as_deref())
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .unwrap_or("🐟")
            .to_string();

        let target_cup = rng.index(cup_count);
        Self {
            total_rounds,
            current_round: 0,
            cup_count,
            cup_slots: (0..cup_count).collect(),
            target_cup,
            chosen_cup: None,
            last_correct: None,
            correct_guesses: 0,
            phase: ShufflePhase::Reveal,
            phase_timer: 1.05,
            swaps_base,
            swaps_remaining: swaps_base,
            base_swap_secs,
            active_swap: None,
            cup_emoji,
            target_emoji,
            rng,
        }
    }

    pub fn is_finished(&self) -> bool {
        self.current_round >= self.total_rounds
    }

    pub fn slot_x(&self, slot: usize) -> f32 {
        let margin = if self.cup_count == 4 { 48.0 } else { 66.0 };
        let span = PLAYFIELD_W - margin * 2.0;
        let step = span / (self.cup_count.saturating_sub(1).max(1) as f32);
        margin + slot as f32 * step
    }

    fn current_swap_duration(&self) -> f32 {
        let factor = 1.0 - (self.current_round as f32 * 0.11).min(0.42);
        (self.base_swap_secs * factor).max(0.16)
    }

    /// Returns `(x, y, lift_0_to_1)` for `cup_id` in logical playfield coordinates.
    pub fn cup_visual_pos(&self, cup_id: usize) -> (f32, f32, f32) {
        let base_slot = self.cup_slots.get(cup_id).copied().unwrap_or(0);
        let mut x = self.slot_x(base_slot);
        let mut y = CUP_BASE_Y;

        if let Some(swap) = self.active_swap {
            let t = smoothstep(swap.progress);
            let arc = (swap.progress * std::f32::consts::PI).sin() * 24.0;
            if cup_id == swap.cup_a {
                let x0 = self.slot_x(self.cup_slots[swap.cup_a]);
                let x1 = self.slot_x(self.cup_slots[swap.cup_b]);
                x = x0 + (x1 - x0) * t;
                y = CUP_BASE_Y - arc;
            } else if cup_id == swap.cup_b {
                let x0 = self.slot_x(self.cup_slots[swap.cup_b]);
                let x1 = self.slot_x(self.cup_slots[swap.cup_a]);
                x = x0 + (x1 - x0) * t;
                y = CUP_BASE_Y + arc;
            }
        }

        let lift = match self.phase {
            ShufflePhase::Reveal if cup_id == self.target_cup => {
                // Smoothly lift up and hold
                let elapsed = (1.05 - self.phase_timer).clamp(0.0, 0.25) / 0.25;
                smoothstep(elapsed)
            }
            ShufflePhase::Cover if cup_id == self.target_cup => {
                smoothstep((self.phase_timer / 0.35).clamp(0.0, 1.0))
            }
            ShufflePhase::Result
                if cup_id == self.target_cup || self.chosen_cup == Some(cup_id) =>
            {
                let elapsed = (1.05 - self.phase_timer).clamp(0.0, 0.25) / 0.25;
                smoothstep(elapsed)
            }
            _ => 0.0,
        };

        (x, y - lift * CUP_LIFT_PX, lift)
    }

    /// Returns the logical position of the hidden treat item (visible whenever target cup lifts).
    pub fn target_item_pos(&self) -> (f32, f32, bool) {
        let (x, _, lift) = self.cup_visual_pos(self.target_cup);
        (x, CUP_BASE_Y + 6.0, lift > 0.12)
    }

    pub fn tick(&mut self, dt: f32) {
        if self.is_finished() {
            return;
        }
        match self.phase {
            ShufflePhase::Reveal => {
                self.phase_timer -= dt;
                if self.phase_timer <= 0.0 {
                    self.phase = ShufflePhase::Cover;
                    self.phase_timer = 0.35;
                }
            }
            ShufflePhase::Cover => {
                self.phase_timer -= dt;
                if self.phase_timer <= 0.0 {
                    self.phase = ShufflePhase::Shuffling;
                    self.start_next_swap();
                }
            }
            ShufflePhase::Shuffling => {
                if let Some(mut swap) = self.active_swap {
                    swap.progress += dt / self.current_swap_duration();
                    if swap.progress >= 1.0 {
                        self.cup_slots.swap(swap.cup_a, swap.cup_b);
                        self.active_swap = None;
                        self.swaps_remaining = self.swaps_remaining.saturating_sub(1);
                        if self.swaps_remaining == 0 {
                            self.phase = ShufflePhase::Guessing;
                        } else {
                            self.start_next_swap();
                        }
                    } else {
                        self.active_swap = Some(swap);
                    }
                } else {
                    self.phase = ShufflePhase::Guessing;
                }
            }
            ShufflePhase::Guessing => {}
            ShufflePhase::Result => {
                self.phase_timer -= dt;
                if self.phase_timer <= 0.0 {
                    self.advance_round();
                }
            }
        }
    }

    fn start_next_swap(&mut self) {
        let a = self.rng.index(self.cup_count);
        let mut b = self.rng.index(self.cup_count - 1);
        if b >= a {
            b += 1;
        }
        self.active_swap = Some(ActiveSwap {
            cup_a: a,
            cup_b: b,
            progress: 0.0,
        });
    }

    /// Selects the cup currently occupying horizontal slot `slot_idx` (`0..cup_count`).
    pub fn guess_slot(&mut self, slot_idx: usize) -> Option<bool> {
        if self.is_finished() || self.phase != ShufflePhase::Guessing || slot_idx >= self.cup_count
        {
            return None;
        }
        let cup_id = self.cup_slots.iter().position(|&s| s == slot_idx)?;
        self.guess_cup(cup_id)
    }

    /// Hit-tests a logical click `(x, y)` during `Guessing` and submits a guess if a cup was clicked.
    pub fn guess_at_point(&mut self, x: f32, y: f32) -> Option<bool> {
        if self.is_finished() || self.phase != ShufflePhase::Guessing {
            return None;
        }
        for cup_id in 0..self.cup_count {
            let (cx, cy, _) = self.cup_visual_pos(cup_id);
            let hit_x = (x - cx).abs() <= CUP_W * 0.56;
            let hit_y = (y - cy).abs() <= CUP_H * 0.62;
            if hit_x && hit_y {
                return self.guess_cup(cup_id);
            }
        }
        None
    }

    pub fn guess_cup(&mut self, cup_id: usize) -> Option<bool> {
        if self.is_finished() || self.phase != ShufflePhase::Guessing || cup_id >= self.cup_count {
            return None;
        }
        let correct = cup_id == self.target_cup;
        if correct {
            self.correct_guesses += 1;
        }
        self.chosen_cup = Some(cup_id);
        self.last_correct = Some(correct);
        self.phase = ShufflePhase::Result;
        self.phase_timer = 1.05;
        Some(correct)
    }

    fn advance_round(&mut self) {
        self.current_round += 1;
        self.chosen_cup = None;
        self.last_correct = None;
        self.active_swap = None;
        if !self.is_finished() {
            self.cup_slots = (0..self.cup_count).collect();
            self.target_cup = self.rng.index(self.cup_count);
            self.swaps_remaining = self.swaps_base + self.current_round * 2;
            self.phase = ShufflePhase::Reveal;
            self.phase_timer = 1.05;
        }
    }

    pub fn final_score(&self) -> f32 {
        if self.total_rounds == 0 {
            return 1.0;
        }
        (self.correct_guesses as f32 / self.total_rounds as f32).clamp(0.0, 1.0)
    }
}

fn smoothstep(t: f32) -> f32 {
    let x = t.clamp(0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}

pub(super) fn build_cup_shuffle_view(
    params: &CupShuffleParams,
    accent_rgb: [u8; 3],
    lang: Language,
    cancelled: Rc<Cell<bool>>,
    on_finish: Rc<dyn Fn(f32)>,
) -> gtk4::Box {
    let seed = whiskers_core::unix_now() ^ 0xC0B0_0007;
    let state = Rc::new(RefCell::new(CupShuffleState::new(params, lang, seed)));

    let hud = gtk4::Box::builder()
        .orientation(gtk4::Orientation::Horizontal)
        .spacing(8)
        .build();
    let round_lbl = gtk4::Label::builder().xalign(0.0).hexpand(true).build();
    round_lbl.add_css_class("heading");
    let status_lbl = gtk4::Label::builder().xalign(1.0).build();
    status_lbl.add_css_class("mg-hud-pill");
    hud.append(&round_lbl);
    hud.append(&status_lbl);

    let area = gtk4::DrawingArea::builder()
        .content_width(PLAYFIELD_W as i32)
        .content_height(PLAYFIELD_H as i32)
        .hexpand(true)
        .build();

    let emoji_layer = gtk4::Fixed::builder()
        .can_target(false)
        .overflow(gtk4::Overflow::Hidden)
        .build();

    let (cup_count, cup_emoji, target_emoji) = {
        let s = state.borrow();
        (s.cup_count, s.cup_emoji.clone(), s.target_emoji.clone())
    };

    let target_lbl = gtk4::Label::builder()
        .label(&target_emoji)
        .halign(gtk4::Align::Center)
        .valign(gtk4::Align::Center)
        .width_request(44)
        .height_request(44)
        .can_target(false)
        .build();
    target_lbl.add_css_class("mg-canvas-emoji");
    emoji_layer.put(&target_lbl, 0.0, 0.0);

    let mut cup_labels = Vec::with_capacity(cup_count);
    for _ in 0..cup_count {
        let lbl = gtk4::Label::builder()
            .label(&cup_emoji)
            .halign(gtk4::Align::Center)
            .valign(gtk4::Align::Center)
            .width_request(CUP_W as i32)
            .height_request(CUP_H as i32)
            .can_target(false)
            .build();
        lbl.add_css_class("mg-canvas-emoji");
        emoji_layer.put(&lbl, 0.0, 0.0);
        cup_labels.push(lbl);
    }

    let playfield = gtk4::Overlay::new();
    playfield.set_child(Some(&area));
    playfield.add_overlay(&emoji_layer);
    playfield.set_clip_overlay(&emoji_layer, true);

    {
        let st = Rc::clone(&state);
        area.set_draw_func(move |_area, cr, w, h| {
            let s = st.borrow();
            let sx = w as f64 / PLAYFIELD_W as f64;
            let sy = h as f64 / PLAYFIELD_H as f64;
            cr.scale(sx, sy);

            // Cozy backdrop
            cr.set_source_rgba(0.13, 0.14, 0.17, 1.0);
            let _ = rounded_fill(cr, 0.0, 0.0, PLAYFIELD_W as f64, PLAYFIELD_H as f64, 10.0);

            // Shelf / table surface
            cr.set_source_rgba(0.22, 0.23, 0.28, 1.0);
            let _ = rounded_fill(cr, 18.0, 166.0, PLAYFIELD_W as f64 - 36.0, 10.0, 5.0);

            let (ar, ag, ab) = (
                accent_rgb[0] as f64 / 255.0,
                accent_rgb[1] as f64 / 255.0,
                accent_rgb[2] as f64 / 255.0,
            );

            // Golden glow under target treat when visible
            let (tx, ty, target_visible) = s.target_item_pos();
            if target_visible {
                cr.set_source_rgba(1.0, 0.84, 0.34, 0.26);
                cr.arc(tx as f64, ty as f64, 24.0, 0.0, std::f64::consts::TAU);
                let _ = cr.fill();
            }

            // Cup shadows & rounded cards
            for cup_id in 0..s.cup_count {
                let (cx, cy, lift) = s.cup_visual_pos(cup_id);
                let shadow_alpha = (0.35 - lift as f64 * 0.18).max(0.10);
                cr.set_source_rgba(0.0, 0.0, 0.0, shadow_alpha);
                let _ = rounded_fill(cr, cx as f64 - 28.0, 160.0, 56.0, 8.0, 4.0);

                let rx = cx as f64 - CUP_W as f64 * 0.5;
                let ry = cy as f64 - CUP_H as f64 * 0.5;

                let (fill_rgba, stroke_rgba) = if s.phase == ShufflePhase::Result {
                    if cup_id == s.target_cup {
                        ((0.20, 0.72, 0.45, 0.42), (0.32, 0.90, 0.56, 0.95))
                    } else if s.chosen_cup == Some(cup_id) {
                        ((0.88, 0.28, 0.34, 0.38), (0.94, 0.38, 0.42, 0.95))
                    } else {
                        ((0.22, 0.24, 0.29, 0.92), (0.36, 0.38, 0.46, 0.60))
                    }
                } else if s.phase == ShufflePhase::Guessing {
                    ((ar, ag, ab, 0.24), (ar, ag, ab, 0.85))
                } else {
                    ((0.23, 0.25, 0.31, 0.94), (ar, ag, ab, 0.45))
                };

                cr.set_source_rgba(fill_rgba.0, fill_rgba.1, fill_rgba.2, fill_rgba.3);
                let _ = rounded_fill(cr, rx, ry, CUP_W as f64, CUP_H as f64, 14.0);
                cr.set_line_width(2.0);
                cr.set_source_rgba(stroke_rgba.0, stroke_rgba.1, stroke_rgba.2, stroke_rgba.3);
                let _ = rounded_stroke(cr, rx, ry, CUP_W as f64, CUP_H as f64, 14.0);
            }

            // Slot number indicators (1..N) below shelf during Guessing
            if s.phase == ShufflePhase::Guessing {
                cr.select_font_face(
                    "Sans",
                    gtk4::cairo::FontSlant::Normal,
                    gtk4::cairo::FontWeight::Bold,
                );
                cr.set_font_size(12.0);
                for slot in 0..s.cup_count {
                    let sx_pos = s.slot_x(slot) as f64;
                    let num = (slot + 1).to_string();
                    cr.set_source_rgba(1.0, 1.0, 1.0, 0.65);
                    if let Ok(ext) = cr.text_extents(&num) {
                        cr.move_to(sx_pos - ext.width() * 0.5, 195.0);
                        let _ = cr.show_text(&num);
                    }
                }
            }
        });
    }

    let sync_overlays = {
        let area = area.clone();
        let emoji_layer = emoji_layer.clone();
        let target_lbl = target_lbl.clone();
        let cup_labels = cup_labels.clone();
        let round_lbl = round_lbl.clone();
        let status_lbl = status_lbl.clone();
        Rc::new(move |s: &CupShuffleState| {
            let shown_round = (s.current_round + 1).min(s.total_rounds);
            let r_txt = tr(lang, TextKey::MinigameRoundProgress)
                .replace("{round}", &shown_round.to_string())
                .replace("{total}", &s.total_rounds.to_string());
            round_lbl.set_label(&r_txt);

            let st_txt = match s.phase {
                ShufflePhase::Reveal | ShufflePhase::Cover => {
                    tr(lang, TextKey::MinigameShuffleWatch).to_string()
                }
                ShufflePhase::Shuffling => tr(lang, TextKey::MinigameShuffleShuffling).to_string(),
                ShufflePhase::Guessing => tr(lang, TextKey::MinigameShufflePick)
                    .replace("{cups}", &s.cup_count.to_string()),
                ShufflePhase::Result => {
                    if s.last_correct == Some(true) {
                        tr(lang, TextKey::MinigameShuffleFound).to_string()
                    } else {
                        tr(lang, TextKey::MinigameShuffleEmpty).to_string()
                    }
                }
            };
            status_lbl.set_label(&st_txt);

            let aw = area.width().max(1) as f64;
            let ah = area.height().max(1) as f64;
            let sx = aw / PLAYFIELD_W as f64;
            let sy = ah / PLAYFIELD_H as f64;

            let (tx, ty, target_visible) = s.target_item_pos();
            target_lbl.set_visible(target_visible);
            if target_visible {
                emoji_layer.move_(&target_lbl, tx as f64 * sx - 22.0, ty as f64 * sy - 22.0);
            }

            for (cup_id, lbl) in cup_labels.iter().enumerate() {
                let (cx, cy, _) = s.cup_visual_pos(cup_id);
                emoji_layer.move_(
                    lbl,
                    cx as f64 * sx - (CUP_W as f64 * 0.5),
                    cy as f64 * sy - (CUP_H as f64 * 0.5),
                );
            }
        })
    };

    // Click to pick a cup
    {
        let click = gtk4::GestureClick::new();
        let st = Rc::clone(&state);
        let area_ref = area.clone();
        click.connect_pressed(move |_, _, x, y| {
            let aw = area_ref.width().max(1) as f32;
            let ah = area_ref.height().max(1) as f32;
            let lx = (x as f32 / aw) * PLAYFIELD_W;
            let ly = (y as f32 / ah) * PLAYFIELD_H;
            st.borrow_mut().guess_at_point(lx, ly);
        });
        area.add_controller(click);
    }

    let stage_card = gtk4::Box::builder()
        .orientation(gtk4::Orientation::Vertical)
        .spacing(10)
        .build();
    stage_card.add_css_class("mg-stage-card");
    stage_card.append(&hud);
    stage_card.append(&playfield);

    let root = gtk4::Box::builder()
        .orientation(gtk4::Orientation::Vertical)
        .spacing(12)
        .build();
    root.append(&stage_card);

    // Keyboard 1–4 support
    {
        let key_ctrl = gtk4::EventControllerKey::new();
        let st = Rc::clone(&state);
        key_ctrl.connect_key_pressed(move |_, key, _, _| {
            let slot = match key {
                gtk4::gdk::Key::_1 | gtk4::gdk::Key::KP_1 => Some(0),
                gtk4::gdk::Key::_2 | gtk4::gdk::Key::KP_2 => Some(1),
                gtk4::gdk::Key::_3 | gtk4::gdk::Key::KP_3 => Some(2),
                gtk4::gdk::Key::_4 | gtk4::gdk::Key::KP_4 => Some(3),
                _ => None,
            };
            if let Some(s_idx) = slot {
                st.borrow_mut().guess_slot(s_idx);
                glib::Propagation::Stop
            } else {
                glib::Propagation::Proceed
            }
        });
        root.add_controller(key_ctrl);
    }

    {
        let st = Rc::clone(&state);
        let area = area.clone();
        let sync_overlays = Rc::clone(&sync_overlays);
        let cancelled = Rc::clone(&cancelled);
        let on_finish = Rc::clone(&on_finish);
        glib::timeout_add_local(Duration::from_millis(16), move || {
            if cancelled.get() {
                return glib::ControlFlow::Break;
            }
            let done_score = {
                let mut s = st.borrow_mut();
                s.tick(0.016);
                sync_overlays(&s);
                s.is_finished().then(|| s.final_score())
            };
            area.queue_draw();
            if let Some(score) = done_score {
                on_finish(score);
                return glib::ControlFlow::Break;
            }
            glib::ControlFlow::Continue
        });
    }

    root
}

#[cfg(test)]
mod tests;
