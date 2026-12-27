use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::Duration;

use gtk4::glib;
use gtk4::prelude::*;
use whiskers_core::{Language, TimingBarParams};

use super::SimpleRng;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TimingHitGrade {
    Perfect,
    Good,
    Close,
    Miss,
}

/// Pure headless state for the `timing_bar` mini-game template.
#[derive(Debug, Clone)]
pub struct TimingBarState {
    pub total_rounds: u32,
    pub current_round: u32,
    pub cursor_pos: f32,
    pub direction: f32,
    pub speed: f32,
    pub target_center: f32,
    pub target_width: f32,
    pub shrink_per_round: f32,
    pub round_scores: Vec<f32>,
    pub last_grade: Option<TimingHitGrade>,
    pub pause_remaining: f32,
    pub labels: Vec<String>,
    rng: SimpleRng,
}

impl TimingBarState {
    pub fn new(params: &TimingBarParams, seed: u64) -> Self {
        let mut rng = SimpleRng::new(seed);
        let total_rounds = params.rounds.clamp(1, 10);
        let base_width = params.target_width.clamp(0.10, 0.45);
        let target_center = rng.range(0.24, 0.76);
        Self {
            total_rounds,
            current_round: 0,
            cursor_pos: 0.05,
            direction: 1.0,
            speed: params.speed.clamp(0.4, 3.0),
            target_center,
            target_width: base_width,
            shrink_per_round: params.shrink_per_round.clamp(0.0, 0.08),
            round_scores: Vec::with_capacity(total_rounds as usize),
            last_grade: None,
            pause_remaining: 0.0,
            labels: params.labels.clone(),
            rng,
        }
    }

    pub fn is_finished(&self) -> bool {
        self.current_round >= self.total_rounds
    }

    pub fn current_label(&self) -> Option<&str> {
        self.labels
            .get(self.current_round as usize)
            .map(String::as_str)
    }

    pub fn target_bounds(&self) -> (f32, f32) {
        let half = self.target_width * 0.5;
        (
            (self.target_center - half).clamp(0.02, 0.98),
            (self.target_center + half).clamp(0.02, 0.98),
        )
    }

    pub fn tick(&mut self, dt: f32) {
        if self.is_finished() {
            return;
        }
        if self.pause_remaining > 0.0 {
            self.pause_remaining = (self.pause_remaining - dt).max(0.0);
            if self.pause_remaining <= 0.0 {
                self.advance_round();
            }
            return;
        }
        let step = self.speed * dt;
        self.cursor_pos += self.direction * step;
        if self.cursor_pos >= 1.0 {
            self.cursor_pos = 1.0 - (self.cursor_pos - 1.0).min(0.5);
            self.direction = -1.0;
        } else if self.cursor_pos <= 0.0 {
            self.cursor_pos = self.cursor_pos.abs().min(0.5);
            self.direction = 1.0;
        }
    }

    /// Triggers a stop attempt at the current `cursor_pos`. Returns `Some(grade)` if accepted.
    pub fn trigger_hit(&mut self) -> Option<TimingHitGrade> {
        if self.is_finished() || self.pause_remaining > 0.0 {
            return None;
        }
        let dist = (self.cursor_pos - self.target_center).abs();
        let half = self.target_width * 0.5;
        let (grade, pts) = if dist <= half * 0.42 {
            (TimingHitGrade::Perfect, 1.0)
        } else if dist <= half {
            (TimingHitGrade::Good, 0.75)
        } else if dist <= half + 0.08 {
            (TimingHitGrade::Close, 0.25)
        } else {
            (TimingHitGrade::Miss, 0.0)
        };
        self.round_scores.push(pts);
        self.last_grade = Some(grade);
        self.pause_remaining = 0.45;
        Some(grade)
    }

    fn advance_round(&mut self) {
        self.current_round += 1;
        self.last_grade = None;
        if !self.is_finished() {
            self.target_width = (self.target_width - self.shrink_per_round).max(0.08);
            self.target_center = self.rng.range(0.20, 0.80);
            self.speed = (self.speed * 1.08).min(3.2);
            self.cursor_pos = if self.current_round % 2 == 0 { 0.04 } else { 0.96 };
            self.direction = if self.current_round % 2 == 0 { 1.0 } else { -1.0 };
        }
    }

    pub fn final_score(&self) -> f32 {
        if self.total_rounds == 0 {
            return 1.0;
        }
        let sum: f32 = self.round_scores.iter().sum();
        (sum / self.total_rounds as f32).clamp(0.0, 1.0)
    }
}

pub(super) fn build_timing_bar_view(
    params: &TimingBarParams,
    accent_rgb: [u8; 3],
    lang: Language,
    cancelled: Rc<Cell<bool>>,
    on_finish: Rc<dyn Fn(f32)>,
) -> gtk4::Box {
    let seed = whiskers_core::unix_now() ^ 0x71A1_0001;
    let state = Rc::new(RefCell::new(TimingBarState::new(params, seed)));

    let hud_row = gtk4::Box::builder()
        .orientation(gtk4::Orientation::Horizontal)
        .spacing(8)
        .build();
    let round_lbl = gtk4::Label::builder().xalign(0.0).hexpand(true).build();
    round_lbl.add_css_class("heading");
    let target_lbl = gtk4::Label::builder().xalign(1.0).build();
    target_lbl.add_css_class("mg-hud-pill");
    hud_row.append(&round_lbl);
    hud_row.append(&target_lbl);

    let feedback_lbl = gtk4::Label::builder()
        .label("")
        .halign(gtk4::Align::Center)
        .build();
    feedback_lbl.add_css_class("heading");

    let area = gtk4::DrawingArea::builder()
        .content_width(360)
        .content_height(88)
        .hexpand(true)
        .build();

    {
        let st = Rc::clone(&state);
        area.set_draw_func(move |_area, cr, w, h| {
            let s = st.borrow();
            let wf = w as f64;
            let hf = h as f64;
            let pad = 16.0;
            let bar_w = (wf - pad * 2.0).max(20.0);
            let bar_h = 28.0;
            let bar_y = (hf - bar_h) * 0.5;

            // Track background
            cr.set_source_rgba(0.18, 0.19, 0.23, 1.0);
            let _ = rounded_fill(cr, pad, bar_y, bar_w, bar_h, 10.0);

            // Target zone
            let (z0, z1) = s.target_bounds();
            let zx = pad + z0 as f64 * bar_w;
            let zw = ((z1 - z0) as f64 * bar_w).max(6.0);
            cr.set_source_rgba(0.20, 0.78, 0.48, 0.45);
            let _ = rounded_fill(cr, zx, bar_y + 2.0, zw, bar_h - 4.0, 6.0);

            // Bullseye center strip
            let bw = (zw * 0.42).max(4.0);
            let bx = zx + (zw - bw) * 0.5;
            cr.set_source_rgba(0.32, 0.92, 0.56, 0.85);
            let _ = rounded_fill(cr, bx, bar_y + 3.0, bw, bar_h - 6.0, 4.0);

            // Moving cursor marker
            let cx = pad + s.cursor_pos as f64 * bar_w;
            let (r, g, b) = (
                accent_rgb[0] as f64 / 255.0,
                accent_rgb[1] as f64 / 255.0,
                accent_rgb[2] as f64 / 255.0,
            );
            cr.set_source_rgba(r, g, b, 1.0);
            let _ = rounded_fill(cr, cx - 4.0, bar_y - 8.0, 8.0, bar_h + 16.0, 4.0);
            cr.set_source_rgba(1.0, 1.0, 1.0, 0.95);
            let _ = rounded_fill(cr, cx - 1.5, bar_y - 4.0, 3.0, bar_h + 8.0, 1.5);
        });
    }

    let action_btn = gtk4::Button::with_label(match lang {
        Language::Pl => "Zatrzymaj! (Spacja)",
        Language::En => "Stop! (Space)",
    });
    action_btn.add_css_class("suggested-action");
    action_btn.add_css_class("pill");
    action_btn.set_halign(gtk4::Align::Center);

    let stage_card = gtk4::Box::builder()
        .orientation(gtk4::Orientation::Vertical)
        .spacing(10)
        .build();
    stage_card.add_css_class("mg-stage-card");
    stage_card.append(&hud_row);
    stage_card.append(&area);
    stage_card.append(&feedback_lbl);
    stage_card.append(&action_btn);

    let root = gtk4::Box::builder()
        .orientation(gtk4::Orientation::Vertical)
        .spacing(12)
        .build();
    root.append(&stage_card);

    let update_labels = {
        let round_lbl = round_lbl.clone();
        let target_lbl = target_lbl.clone();
        let feedback_lbl = feedback_lbl.clone();
        Rc::new(move |s: &TimingBarState| {
            let shown_round = (s.current_round + 1).min(s.total_rounds);
            let txt = match lang {
                Language::Pl => format!("Runda {shown_round} / {}", s.total_rounds),
                Language::En => format!("Round {shown_round} / {}", s.total_rounds),
            };
            round_lbl.set_label(&txt);
            if let Some(lbl) = s.current_label() {
                target_lbl.set_label(lbl);
                target_lbl.set_visible(true);
            } else {
                target_lbl.set_visible(false);
            }
            let fb = match s.last_grade {
                Some(TimingHitGrade::Perfect) => match lang {
                    Language::Pl => "🎯 Idealnie!",
                    Language::En => "🎯 Perfect!",
                },
                Some(TimingHitGrade::Good) => match lang {
                    Language::Pl => "✓ Dobrze!",
                    Language::En => "✓ Good!",
                },
                Some(TimingHitGrade::Close) => match lang {
                    Language::Pl => "• Blisko!",
                    Language::En => "• Close!",
                },
                Some(TimingHitGrade::Miss) => match lang {
                    Language::Pl => "✗ Pudło!",
                    Language::En => "✗ Miss!",
                },
                None => "",
            };
            feedback_lbl.set_label(fb);
        })
    };
    update_labels(&state.borrow());

    let trigger_stop: Rc<dyn Fn()> = {
        let st = Rc::clone(&state);
        let update_labels = Rc::clone(&update_labels);
        let area = area.clone();
        Rc::new(move || {
            let mut s = st.borrow_mut();
            if s.trigger_hit().is_some() {
                update_labels(&s);
                area.queue_draw();
            }
        })
    };

    {
        let trigger = Rc::clone(&trigger_stop);
        action_btn.connect_clicked(move |_| trigger());
    }
    {
        let click = gtk4::GestureClick::new();
        let trigger = Rc::clone(&trigger_stop);
        click.connect_pressed(move |_, _, _, _| trigger());
        area.add_controller(click);
    }
    {
        let key_ctrl = gtk4::EventControllerKey::new();
        let trigger = Rc::clone(&trigger_stop);
        key_ctrl.connect_key_pressed(move |_, key, _, _| {
            if matches!(
                key,
                gtk4::gdk::Key::space | gtk4::gdk::Key::Return | gtk4::gdk::Key::KP_Enter
            ) {
                trigger();
                glib::Propagation::Stop
            } else {
                glib::Propagation::Proceed
            }
        });
        root.add_controller(key_ctrl);
    }

    // 60 FPS animation loop
    let finished_notified = Rc::new(Cell::new(false));
    {
        let st = Rc::clone(&state);
        let area = area.clone();
        let update_labels = Rc::clone(&update_labels);
        let cancelled = Rc::clone(&cancelled);
        let on_finish = Rc::clone(&on_finish);
        let finished_notified = Rc::clone(&finished_notified);
        glib::timeout_add_local(Duration::from_millis(16), move || {
            if cancelled.get() {
                return glib::ControlFlow::Break;
            }
            let done_score = {
                let mut s = st.borrow_mut();
                s.tick(0.016);
                update_labels(&s);
                if s.is_finished() {
                    Some(s.final_score())
                } else {
                    None
                }
            };
            area.queue_draw();
            if let Some(score) = done_score {
                if !finished_notified.replace(true) {
                    on_finish(score);
                }
                return glib::ControlFlow::Break;
            }
            glib::ControlFlow::Continue
        });
    }

    root
}

fn rounded_fill(
    cr: &gtk4::cairo::Context,
    x: f64,
    y: f64,
    w: f64,
    h: f64,
    r: f64,
) -> Result<(), gtk4::cairo::Error> {
    let r = r.min(w * 0.5).min(h * 0.5);
    let pi = std::f64::consts::PI;
    cr.new_sub_path();
    cr.arc(x + w - r, y + r, r, -pi * 0.5, 0.0);
    cr.arc(x + w - r, y + h - r, r, 0.0, pi * 0.5);
    cr.arc(x + r, y + h - r, r, pi * 0.5, pi);
    cr.arc(x + r, y + r, r, pi, pi * 1.5);
    cr.close_path();
    cr.fill()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn timing_bar_perfect_hits_score_one_and_misses_score_zero() {
        let params = TimingBarParams {
            rounds: 2,
            speed: 1.0,
            target_width: 0.24,
            shrink_per_round: 0.02,
            labels: vec!["pl.mirror".into(), "de.mirror".into()],
        };
        let mut st = TimingBarState::new(&params, 42);
        assert_eq!(st.current_label(), Some("pl.mirror"));

        // Round 1: bullseye
        st.cursor_pos = st.target_center;
        assert_eq!(st.trigger_hit(), Some(TimingHitGrade::Perfect));
        st.tick(0.5);
        assert_eq!(st.current_round, 1);
        assert_eq!(st.current_label(), Some("de.mirror"));

        // Round 2: deliberate miss far from center
        st.cursor_pos = if st.target_center > 0.5 { 0.0 } else { 1.0 };
        assert_eq!(st.trigger_hit(), Some(TimingHitGrade::Miss));
        st.tick(0.5);
        assert!(st.is_finished());
        assert!((st.final_score() - 0.5).abs() < 1e-4);
    }
}
