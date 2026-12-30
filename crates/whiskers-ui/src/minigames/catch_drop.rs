use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::Duration;

use gtk4::glib;
use gtk4::prelude::*;
use whiskers_core::{CatchDropParams, Language, LocalizedText, MinigameItemSpec, TextKey, tr};

use super::{SimpleRng, rounded_fill};

const PLAYFIELD_W: f32 = 360.0;
const PLAYFIELD_H: f32 = 220.0;
const PADDLE_W: f32 = 82.0;
const PADDLE_H: f32 = 22.0;
const PADDLE_Y: f32 = PLAYFIELD_H - 28.0;
const DROP_PILL_W: f32 = 82.0;
const DROP_PILL_H: f32 = 24.0;

#[derive(Debug, Clone)]
pub struct FallingDrop {
    pub x: f32,
    pub y: f32,
    pub speed: f32,
    pub is_good: bool,
    pub label: String,
    pub emoji: Option<String>,
}

impl FallingDrop {
    pub fn display_text(&self) -> String {
        let short: String = self.label.chars().take(9).collect();
        match self.emoji.as_deref().map(str::trim) {
            Some(em) if !em.is_empty() && !short.is_empty() => format!("{em} {short}"),
            Some(em) if !em.is_empty() => em.to_string(),
            _ => short,
        }
    }
}

/// Pure headless state for the `catch_drop` mini-game template.
#[derive(Debug, Clone)]
pub struct CatchDropState {
    pub player_x: f32,
    pub player_label: String,
    pub move_left: bool,
    pub move_right: bool,
    pub drops: Vec<FallingDrop>,
    pub duration_secs: f32,
    pub remaining_secs: f32,
    pub target_score: u32,
    pub caught: i32,
    fall_speed: f32,
    spawn_interval_secs: f32,
    spawn_timer: f32,
    good_items: Vec<MinigameItemSpec>,
    bad_items: Vec<MinigameItemSpec>,
    lang: Language,
    rng: SimpleRng,
}

impl CatchDropState {
    pub fn new(params: &CatchDropParams, lang: Language, seed: u64) -> Self {
        let duration_secs = params.duration_secs.clamp(6.0, 60.0);
        let good_items = if params.good_items.is_empty() {
            vec![MinigameItemSpec {
                label: LocalizedText::plain("pkg"),
                icon: None,
                emoji: Some("📦".into()),
                color: None,
            }]
        } else {
            params.good_items.clone()
        };
        let player_label = params
            .player_label
            .as_ref()
            .map(|t| t.resolve(lang).to_string())
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| "catcher".to_string());

        Self {
            player_x: PLAYFIELD_W * 0.5,
            player_label,
            move_left: false,
            move_right: false,
            drops: Vec::new(),
            duration_secs,
            remaining_secs: duration_secs,
            target_score: params.target_score.max(1),
            caught: 0,
            fall_speed: params.fall_speed.clamp(80.0, 420.0),
            spawn_interval_secs: (params.spawn_interval_ms.clamp(220, 2000) as f32) / 1000.0,
            spawn_timer: 0.25,
            good_items,
            bad_items: params.bad_items.clone(),
            lang,
            rng: SimpleRng::new(seed),
        }
    }

    pub fn is_finished(&self) -> bool {
        self.remaining_secs <= 0.0
    }

    pub fn set_player_x(&mut self, x: f32) {
        let half = PADDLE_W * 0.5;
        self.player_x = x.clamp(half + 4.0, PLAYFIELD_W - half - 4.0);
    }

    pub fn tick(&mut self, dt: f32) {
        if self.is_finished() {
            return;
        }
        self.remaining_secs = (self.remaining_secs - dt).max(0.0);

        let key_speed = 320.0;
        if self.move_left && !self.move_right {
            self.set_player_x(self.player_x - key_speed * dt);
        } else if self.move_right && !self.move_left {
            self.set_player_x(self.player_x + key_speed * dt);
        }

        self.spawn_timer -= dt;
        if self.spawn_timer <= 0.0 && !self.is_finished() {
            self.spawn_drop();
            self.spawn_timer = self.spawn_interval_secs;
        }

        let paddle_left = self.player_x - PADDLE_W * 0.5;
        let paddle_right = self.player_x + PADDLE_W * 0.5;
        let mut delta_score = 0i32;

        self.drops.retain_mut(|drop| {
            drop.y += drop.speed * dt;
            let hit_y = drop.y + 10.0 >= PADDLE_Y && drop.y - 10.0 <= PADDLE_Y + PADDLE_H;
            let hit_x = drop.x + 18.0 >= paddle_left && drop.x - 18.0 <= paddle_right;
            if hit_y && hit_x {
                if drop.is_good {
                    delta_score += 1;
                } else {
                    delta_score -= 1;
                }
                return false;
            }
            drop.y < PLAYFIELD_H + 20.0
        });
        self.caught = (self.caught + delta_score).max(0);
    }

    fn spawn_drop(&mut self) {
        let (is_good, item) = self
            .rng
            .pick_weighted_item(&self.good_items, &self.bad_items, 0.28);
        let label = item.label.resolve(self.lang).to_string();
        let emoji = item.emoji.clone().filter(|s| !s.trim().is_empty());
        let x = self.rng.range(46.0, PLAYFIELD_W - 46.0);
        let speed = self.fall_speed * self.rng.range(0.85, 1.2);
        self.drops.push(FallingDrop {
            x,
            y: -12.0,
            speed,
            is_good,
            label,
            emoji,
        });
    }

    pub fn final_score(&self) -> f32 {
        (self.caught.max(0) as f32 / self.target_score as f32).clamp(0.0, 1.0)
    }
}

pub(super) fn build_catch_drop_view(
    params: &CatchDropParams,
    accent_rgb: [u8; 3],
    lang: Language,
    cancelled: Rc<Cell<bool>>,
    on_finish: Rc<dyn Fn(f32)>,
) -> gtk4::Box {
    let seed = whiskers_core::unix_now() ^ 0xCA7C_0003;
    let state = Rc::new(RefCell::new(CatchDropState::new(params, lang, seed)));

    let hud = gtk4::Box::builder()
        .orientation(gtk4::Orientation::Horizontal)
        .spacing(8)
        .build();
    let score_lbl = gtk4::Label::builder().xalign(0.0).hexpand(true).build();
    score_lbl.add_css_class("heading");
    let timer_lbl = gtk4::Label::builder().xalign(1.0).build();
    timer_lbl.add_css_class("mg-hud-pill");
    timer_lbl.add_css_class("numeric");
    hud.append(&score_lbl);
    hud.append(&timer_lbl);

    let time_bar = gtk4::ProgressBar::new();
    time_bar.set_fraction(1.0);

    let area = gtk4::DrawingArea::builder()
        .content_width(PLAYFIELD_W as i32)
        .content_height(PLAYFIELD_H as i32)
        .hexpand(true)
        .build();

    let label_layer = gtk4::Fixed::builder()
        .can_target(false)
        .overflow(gtk4::Overflow::Hidden)
        .build();
    let drop_labels: Rc<RefCell<Vec<gtk4::Label>>> = Rc::new(RefCell::new(Vec::new()));

    let playfield = gtk4::Overlay::new();
    playfield.set_child(Some(&area));
    playfield.add_overlay(&label_layer);
    playfield.set_clip_overlay(&label_layer, true);

    {
        let st = Rc::clone(&state);
        area.set_draw_func(move |_area, cr, w, h| {
            let s = st.borrow();
            let sx = w as f64 / PLAYFIELD_W as f64;
            let sy = h as f64 / PLAYFIELD_H as f64;
            cr.scale(sx, sy);

            // Playfield backdrop
            cr.set_source_rgba(0.13, 0.14, 0.17, 1.0);
            let _ = rounded_fill(cr, 0.0, 0.0, PLAYFIELD_W as f64, PLAYFIELD_H as f64, 10.0);

            cr.select_font_face(
                "Sans",
                gtk4::cairo::FontSlant::Normal,
                gtk4::cairo::FontWeight::Bold,
            );
            cr.set_font_size(11.0);

            let (ar, ag, ab) = (
                accent_rgb[0] as f64 / 255.0,
                accent_rgb[1] as f64 / 255.0,
                accent_rgb[2] as f64 / 255.0,
            );

            // Falling items (rounded pills; crisp color emoji + text drawn on Pango overlay)
            for drop in &s.drops {
                let pill_w = DROP_PILL_W as f64;
                let pill_h = DROP_PILL_H as f64;
                let rx = drop.x as f64 - pill_w * 0.5;
                let ry = drop.y as f64 - pill_h * 0.5;
                if drop.is_good {
                    cr.set_source_rgba(ar, ag, ab, 0.90);
                } else {
                    cr.set_source_rgba(0.90, 0.28, 0.34, 0.92);
                }
                let _ = rounded_fill(cr, rx, ry, pill_w, pill_h, 8.0);
            }

            // Player catcher paddle
            let px = s.player_x as f64 - PADDLE_W as f64 * 0.5;
            cr.set_source_rgba(0.26, 0.80, 0.56, 0.95);
            let _ = rounded_fill(cr, px, PADDLE_Y as f64, PADDLE_W as f64, PADDLE_H as f64, 8.0);
            cr.set_source_rgba(0.08, 0.12, 0.16, 1.0);
            if let Ok(ext) = cr.text_extents(&s.player_label) {
                cr.move_to(
                    s.player_x as f64 - ext.width() * 0.5,
                    PADDLE_Y as f64 + PADDLE_H as f64 * 0.68,
                );
                let _ = cr.show_text(&s.player_label);
            }
        });
    }

    // Mouse horizontal control
    {
        let motion = gtk4::EventControllerMotion::new();
        let st = Rc::clone(&state);
        let area_ref = area.clone();
        motion.connect_motion(move |_, x, _y| {
            let aw = area_ref.width().max(1) as f32;
            let logical_x = (x as f32 / aw) * PLAYFIELD_W;
            st.borrow_mut().set_player_x(logical_x);
        });
        area.add_controller(motion);
    }

    let hint_lbl = gtk4::Label::new(Some(tr(lang, TextKey::MinigameCatchControls)));
    hint_lbl.add_css_class("caption");
    hint_lbl.add_css_class("dim-label");

    let stage_card = gtk4::Box::builder()
        .orientation(gtk4::Orientation::Vertical)
        .spacing(8)
        .build();
    stage_card.add_css_class("mg-stage-card");
    stage_card.append(&hud);
    stage_card.append(&time_bar);
    stage_card.append(&playfield);
    stage_card.append(&hint_lbl);

    let root = gtk4::Box::builder()
        .orientation(gtk4::Orientation::Vertical)
        .spacing(12)
        .build();
    root.append(&stage_card);

    // Keyboard ←/→ / A/D control
    {
        let key_ctrl = gtk4::EventControllerKey::new();
        let st_down = Rc::clone(&state);
        key_ctrl.connect_key_pressed(move |_, key, _, _| {
            let mut s = st_down.borrow_mut();
            match key {
                gtk4::gdk::Key::Left | gtk4::gdk::Key::a | gtk4::gdk::Key::A => {
                    s.move_left = true;
                    glib::Propagation::Stop
                }
                gtk4::gdk::Key::Right | gtk4::gdk::Key::d | gtk4::gdk::Key::D => {
                    s.move_right = true;
                    glib::Propagation::Stop
                }
                _ => glib::Propagation::Proceed,
            }
        });
        let st_up = Rc::clone(&state);
        key_ctrl.connect_key_released(move |_, key, _, _| {
            let mut s = st_up.borrow_mut();
            match key {
                gtk4::gdk::Key::Left | gtk4::gdk::Key::a | gtk4::gdk::Key::A => {
                    s.move_left = false;
                }
                gtk4::gdk::Key::Right | gtk4::gdk::Key::d | gtk4::gdk::Key::D => {
                    s.move_right = false;
                }
                _ => {}
            }
        });
        root.add_controller(key_ctrl);
    }

    {
        let st = Rc::clone(&state);
        let area = area.clone();
        let label_layer = label_layer.clone();
        let drop_labels = Rc::clone(&drop_labels);
        let score_lbl = score_lbl.clone();
        let timer_lbl = timer_lbl.clone();
        let time_bar = time_bar.clone();
        let cancelled = Rc::clone(&cancelled);
        let on_finish = Rc::clone(&on_finish);
        glib::timeout_add_local(Duration::from_millis(16), move || {
            if cancelled.get() {
                return glib::ControlFlow::Break;
            }
            let done_score = {
                let mut s = st.borrow_mut();
                s.tick(0.016);
                let txt = tr(lang, TextKey::MinigameCatchScore)
                    .replace("{caught}", &s.caught.to_string())
                    .replace("{target}", &s.target_score.to_string());
                score_lbl.set_label(&txt);
                timer_lbl.set_label(&format!("⏱ {:.1}s", s.remaining_secs));
                time_bar.set_fraction((s.remaining_secs / s.duration_secs).clamp(0.0, 1.0) as f64);

                let aw = area.width().max(1) as f64;
                let ah = area.height().max(1) as f64;
                let sx = aw / PLAYFIELD_W as f64;
                let sy = ah / PLAYFIELD_H as f64;
                let mut pool = drop_labels.borrow_mut();
                while pool.len() < s.drops.len() {
                    let lbl = gtk4::Label::builder()
                        .halign(gtk4::Align::Center)
                        .valign(gtk4::Align::Center)
                        .ellipsize(gtk4::pango::EllipsizeMode::End)
                        .width_request(DROP_PILL_W as i32)
                        .height_request(DROP_PILL_H as i32)
                        .can_target(false)
                        .build();
                    lbl.add_css_class("mg-drop-label");
                    label_layer.put(&lbl, 0.0, -50.0);
                    pool.push(lbl);
                }
                for (i, lbl) in pool.iter().enumerate() {
                    if let Some(drop) = s.drops.get(i) {
                        lbl.set_label(&drop.display_text());
                        let pw = DROP_PILL_W as f64 * sx;
                        let ph = DROP_PILL_H as f64 * sy;
                        lbl.set_size_request(pw.round() as i32, ph.round() as i32);
                        label_layer.move_(lbl, drop.x as f64 * sx - pw * 0.5, drop.y as f64 * sy - ph * 0.5);
                        lbl.set_visible(true);
                    } else {
                        lbl.set_visible(false);
                    }
                }

                if s.is_finished() {
                    Some(s.final_score())
                } else {
                    None
                }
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
