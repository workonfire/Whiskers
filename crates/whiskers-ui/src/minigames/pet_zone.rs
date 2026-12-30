use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::Duration;

use gtk4::glib;
use gtk4::prelude::*;
use whiskers_core::{Language, PetZoneParams, TextKey, tr};

use super::{SimpleRng, rounded_fill};

const PLAYFIELD_W: f32 = 360.0;
const PLAYFIELD_H: f32 = 220.0;
const TOO_FAST_SPEED: f32 = 540.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ZoneMood {
    Safe,
    Warning,
    Danger,
}

#[derive(Debug, Clone)]
pub struct PetParticle {
    pub x: f32,
    pub y: f32,
    pub vy: f32,
    pub life: f32,
    pub is_good: bool,
}

/// Pure headless state for the `pet_zone` ("gentle petting / grooming without getting scratched")
/// mini-game template.
#[derive(Debug, Clone)]
pub struct PetZoneState {
    pub zone_x: f32,
    pub zone_y: f32,
    pub zone_vx: f32,
    pub zone_vy: f32,
    pub zone_radius: f32,
    pub zone_speed: f32,
    pub cursor_x: f32,
    pub cursor_y: f32,
    pub cursor_active: bool,
    pub cursor_speed: f32,
    pub move_left: bool,
    pub move_right: bool,
    pub move_up: bool,
    pub move_down: bool,
    pub mood: ZoneMood,
    pub mood_timer: f32,
    pub danger_chance: f32,
    pub progress: f32,
    pub target_progress: f32,
    pub duration_secs: f32,
    pub remaining_secs: f32,
    pub too_fast: bool,
    pub danger_flash: f32,
    pub pulse_phase: f32,
    pub particles: Vec<PetParticle>,
    pub zone_emoji: String,
    pub danger_emoji: String,
    pub safe_label: String,
    pub danger_label: String,
    particle_cd: f32,
    steer_timer: f32,
    rng: SimpleRng,
}

impl PetZoneState {
    pub fn new(params: &PetZoneParams, lang: Language, seed: u64) -> Self {
        let mut rng = SimpleRng::new(seed);
        let zone_radius = params.zone_radius.clamp(24.0, 75.0);
        let zone_speed = params.zone_speed.clamp(20.0, 180.0);
        let angle = rng.range(0.0, std::f32::consts::TAU);
        let duration_secs = params.duration_secs.clamp(8.0, 45.0);
        let target_progress = params.target_progress.clamp(40.0, 200.0);
        let zone_emoji = params
            .zone_emoji
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .unwrap_or("✨")
            .to_string();
        let danger_emoji = params
            .danger_emoji
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .unwrap_or("💢")
            .to_string();
        let safe_label = params
            .safe_label
            .as_ref()
            .map(|t| t.resolve(lang).to_string())
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| tr(lang, TextKey::MinigamePetSafe).to_string());
        let danger_label = params
            .danger_label
            .as_ref()
            .map(|t| t.resolve(lang).to_string())
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| tr(lang, TextKey::MinigamePetDanger).to_string());

        Self {
            zone_x: PLAYFIELD_W * 0.5,
            zone_y: PLAYFIELD_H * 0.5,
            zone_vx: angle.cos() * zone_speed,
            zone_vy: angle.sin() * zone_speed,
            zone_radius,
            zone_speed,
            cursor_x: PLAYFIELD_W * 0.5,
            cursor_y: PLAYFIELD_H * 0.5,
            cursor_active: false,
            cursor_speed: 0.0,
            move_left: false,
            move_right: false,
            move_up: false,
            move_down: false,
            mood: ZoneMood::Safe,
            mood_timer: rng.range(2.6, 4.0),
            danger_chance: params.danger_chance.clamp(0.0, 0.65),
            progress: 0.0,
            target_progress,
            duration_secs,
            remaining_secs: duration_secs,
            too_fast: false,
            danger_flash: 0.0,
            pulse_phase: 0.0,
            particles: Vec::new(),
            zone_emoji,
            danger_emoji,
            safe_label,
            danger_label,
            particle_cd: 0.0,
            steer_timer: 1.2,
            rng,
        }
    }

    pub fn is_finished(&self) -> bool {
        self.remaining_secs <= 0.0 || self.progress >= self.target_progress
    }

    pub fn progress_fraction(&self) -> f32 {
        (self.progress / self.target_progress.max(1.0)).clamp(0.0, 1.0)
    }

    pub fn set_cursor_pos(&mut self, x: f32, y: f32, dt_hint: f32) {
        let nx = x.clamp(0.0, PLAYFIELD_W);
        let ny = y.clamp(0.0, PLAYFIELD_H);
        if self.cursor_active {
            let dx = nx - self.cursor_x;
            let dy = ny - self.cursor_y;
            let inst_speed = (dx * dx + dy * dy).sqrt() / dt_hint.max(0.016);
            self.cursor_speed = self.cursor_speed * 0.65 + inst_speed * 0.35;
        } else {
            self.cursor_speed = 0.0;
        }
        self.cursor_x = nx;
        self.cursor_y = ny;
        self.cursor_active = true;
    }

    pub fn clear_cursor(&mut self) {
        self.cursor_active = false;
        self.cursor_speed = 0.0;
        self.too_fast = false;
    }

    pub fn is_cursor_inside_zone(&self) -> bool {
        if !self.cursor_active {
            return false;
        }
        let dx = self.cursor_x - self.zone_x;
        let dy = self.cursor_y - self.zone_y;
        dx * dx + dy * dy <= self.zone_radius * self.zone_radius
    }

    pub fn tick(&mut self, dt: f32) {
        if self.is_finished() {
            return;
        }
        self.remaining_secs = (self.remaining_secs - dt).max(0.0);
        self.pulse_phase += dt * 6.0;
        self.danger_flash = (self.danger_flash - dt).max(0.0);
        self.particle_cd = (self.particle_cd - dt).max(0.0);

        // Optional keyboard paw cursor movement
        let mut kx = 0.0f32;
        let mut ky = 0.0f32;
        if self.move_left {
            kx -= 1.0;
        }
        if self.move_right {
            kx += 1.0;
        }
        if self.move_up {
            ky -= 1.0;
        }
        if self.move_down {
            ky += 1.0;
        }
        if kx != 0.0 || ky != 0.0 {
            let len = (kx * kx + ky * ky).sqrt();
            let key_speed = 190.0;
            self.cursor_x = (self.cursor_x + (kx / len) * key_speed * dt).clamp(8.0, PLAYFIELD_W - 8.0);
            self.cursor_y = (self.cursor_y + (ky / len) * key_speed * dt).clamp(8.0, PLAYFIELD_H - 8.0);
            self.cursor_active = true;
            self.cursor_speed = key_speed;
        } else {
            self.cursor_speed *= (1.0 - dt * 6.0).clamp(0.0, 1.0);
        }

        // Gentle organic steering for the drifting purr zone
        self.steer_timer -= dt;
        if self.steer_timer <= 0.0 {
            let cur_angle = self.zone_vy.atan2(self.zone_vx);
            let delta = self.rng.range(-0.9, 0.9);
            let next_angle = cur_angle + delta;
            self.zone_vx = next_angle.cos() * self.zone_speed;
            self.zone_vy = next_angle.sin() * self.zone_speed;
            self.steer_timer = self.rng.range(0.9, 2.0);
        }

        let speed_scale = match self.mood {
            ZoneMood::Safe => 1.0,
            ZoneMood::Warning => 0.45,
            ZoneMood::Danger => 0.65,
        };
        self.zone_x += self.zone_vx * speed_scale * dt;
        self.zone_y += self.zone_vy * speed_scale * dt;

        let min_x = self.zone_radius + 14.0;
        let max_x = PLAYFIELD_W - self.zone_radius - 14.0;
        let min_y = self.zone_radius + 14.0;
        let max_y = PLAYFIELD_H - self.zone_radius - 14.0;
        if self.zone_x < min_x {
            self.zone_x = min_x;
            self.zone_vx = self.zone_vx.abs();
        } else if self.zone_x > max_x {
            self.zone_x = max_x;
            self.zone_vx = -self.zone_vx.abs();
        }
        if self.zone_y < min_y {
            self.zone_y = min_y;
            self.zone_vy = self.zone_vy.abs();
        } else if self.zone_y > max_y {
            self.zone_y = max_y;
            self.zone_vy = -self.zone_vy.abs();
        }

        // Zone mood transitions (Safe -> Warning -> Danger -> Safe)
        self.mood_timer -= dt;
        if self.mood_timer <= 0.0 {
            match self.mood {
                ZoneMood::Safe => {
                    if self.danger_chance > 0.0 && self.rng.next_f32() < self.danger_chance.max(0.35)
                    {
                        self.mood = ZoneMood::Warning;
                        self.mood_timer = 0.80;
                    } else {
                        self.mood_timer = self.rng.range(1.6, 2.6);
                    }
                }
                ZoneMood::Warning => {
                    self.mood = ZoneMood::Danger;
                    self.mood_timer = self.rng.range(1.35, 1.85);
                }
                ZoneMood::Danger => {
                    self.mood = ZoneMood::Safe;
                    self.mood_timer = self.rng.range(2.4, 3.8);
                }
            }
        }

        // Interaction inside zone
        let inside = self.is_cursor_inside_zone();
        self.too_fast = false;
        if inside {
            match self.mood {
                ZoneMood::Safe => {
                    let rate = if self.cursor_speed > TOO_FAST_SPEED {
                        self.too_fast = true;
                        6.0
                    } else if self.cursor_speed >= 12.0 {
                        18.5
                    } else {
                        13.5
                    };
                    self.progress = (self.progress + rate * dt).min(self.target_progress);
                    if self.particle_cd <= 0.0 && !self.too_fast {
                        self.particles.push(PetParticle {
                            x: self.cursor_x + self.rng.range(-10.0, 10.0),
                            y: self.cursor_y - 4.0,
                            vy: -32.0,
                            life: 0.65,
                            is_good: true,
                        });
                        self.particle_cd = 0.18;
                    }
                }
                ZoneMood::Warning => {}
                ZoneMood::Danger => {
                    self.progress = (self.progress - 18.0 * dt).max(0.0);
                    self.danger_flash = 0.25;
                    if self.particle_cd <= 0.0 {
                        self.particles.push(PetParticle {
                            x: self.cursor_x + self.rng.range(-8.0, 8.0),
                            y: self.cursor_y - 4.0,
                            vy: -38.0,
                            life: 0.55,
                            is_good: false,
                        });
                        self.particle_cd = 0.20;
                    }
                }
            }
        }

        self.particles.retain_mut(|p| {
            p.y += p.vy * dt;
            p.life -= dt;
            p.life > 0.0
        });
    }

    pub fn final_score(&self) -> f32 {
        self.progress_fraction()
    }
}

pub(super) fn build_pet_zone_view(
    params: &PetZoneParams,
    accent_rgb: [u8; 3],
    lang: Language,
    cancelled: Rc<Cell<bool>>,
    on_finish: Rc<dyn Fn(f32)>,
) -> gtk4::Box {
    let seed = whiskers_core::unix_now() ^ 0xBE70_0008;
    let state = Rc::new(RefCell::new(PetZoneState::new(params, lang, seed)));

    let hud = gtk4::Box::builder()
        .orientation(gtk4::Orientation::Horizontal)
        .spacing(8)
        .build();
    let progress_lbl = gtk4::Label::builder().xalign(0.0).hexpand(true).build();
    progress_lbl.add_css_class("heading");
    let mood_lbl = gtk4::Label::new(None);
    mood_lbl.add_css_class("mg-hud-pill");
    let timer_lbl = gtk4::Label::builder().xalign(1.0).build();
    timer_lbl.add_css_class("mg-hud-pill");
    timer_lbl.add_css_class("numeric");
    hud.append(&progress_lbl);
    hud.append(&mood_lbl);
    hud.append(&timer_lbl);

    let time_bar = gtk4::ProgressBar::new();
    time_bar.set_fraction(1.0);

    let area = gtk4::DrawingArea::builder()
        .content_width(PLAYFIELD_W as i32)
        .content_height(PLAYFIELD_H as i32)
        .hexpand(true)
        .build();

    let emoji_layer = gtk4::Fixed::builder()
        .can_target(false)
        .overflow(gtk4::Overflow::Hidden)
        .build();
    let zone_emoji_lbl = gtk4::Label::builder()
        .halign(gtk4::Align::Center)
        .valign(gtk4::Align::Center)
        .width_request(44)
        .height_request(44)
        .can_target(false)
        .build();
    zone_emoji_lbl.add_css_class("mg-canvas-emoji");
    emoji_layer.put(&zone_emoji_lbl, 0.0, 0.0);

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

            // Backdrop (subtle red tint if touching danger)
            if s.danger_flash > 0.0 {
                let a = (s.danger_flash / 0.25) as f64 * 0.22;
                cr.set_source_rgba(0.13 + a, 0.14 * (1.0 - a), 0.17 * (1.0 - a), 1.0);
            } else {
                cr.set_source_rgba(0.13, 0.14, 0.17, 1.0);
            }
            let _ = rounded_fill(cr, 0.0, 0.0, PLAYFIELD_W as f64, PLAYFIELD_H as f64, 10.0);

            let (ar, ag, ab) = (
                accent_rgb[0] as f64 / 255.0,
                accent_rgb[1] as f64 / 255.0,
                accent_rgb[2] as f64 / 255.0,
            );
            let (zr, zg, zb) = match s.mood {
                ZoneMood::Safe => (ar, ag, ab),
                ZoneMood::Warning => (0.96, 0.76, 0.22),
                ZoneMood::Danger => (0.92, 0.28, 0.34),
            };

            let pulse = (s.pulse_phase.sin() * 0.5 + 0.5) as f64;
            let r = s.zone_radius as f64;
            let cx = s.zone_x as f64;
            let cy = s.zone_y as f64;

            // Outer soft halo
            let halo_r = r + 6.0 + pulse * 5.0;
            cr.set_source_rgba(zr, zg, zb, 0.16 + pulse * 0.10);
            cr.arc(cx, cy, halo_r, 0.0, std::f64::consts::TAU);
            let _ = cr.fill();

            // Main circular zone
            let inside = s.is_cursor_inside_zone();
            let fill_alpha = if inside { 0.38 } else { 0.24 };
            cr.set_source_rgba(zr, zg, zb, fill_alpha);
            cr.arc(cx, cy, r, 0.0, std::f64::consts::TAU);
            let _ = cr.fill();

            // Zone border ring
            cr.set_line_width(2.5);
            cr.set_source_rgba(zr, zg, zb, 0.92);
            cr.arc(cx, cy, r, 0.0, std::f64::consts::TAU);
            let _ = cr.stroke();

            // Progress arc around the zone
            let frac = s.progress_fraction() as f64;
            if frac > 0.005 {
                let start = -std::f64::consts::FRAC_PI_2;
                let end = start + frac * std::f64::consts::TAU;
                cr.set_line_width(4.5);
                cr.set_source_rgba(0.32, 0.92, 0.58, 0.95);
                cr.arc(cx, cy, r + 5.0, start, end);
                let _ = cr.stroke();
            }

            // Floating sparkle/danger dots
            for p in &s.particles {
                let alpha = (p.life / 0.65).clamp(0.0, 1.0) as f64;
                if p.is_good {
                    cr.set_source_rgba(1.0, 0.85, 0.45, alpha);
                } else {
                    cr.set_source_rgba(0.96, 0.32, 0.36, alpha);
                }
                cr.arc(p.x as f64, p.y as f64, 4.0 * alpha + 1.5, 0.0, std::f64::consts::TAU);
                let _ = cr.fill();
            }

            // Soft cursor dot when active
            if s.cursor_active {
                cr.set_source_rgba(1.0, 1.0, 1.0, 0.88);
                cr.arc(s.cursor_x as f64, s.cursor_y as f64, 5.5, 0.0, std::f64::consts::TAU);
                let _ = cr.fill();
            }
        });
    }

    // Mouse tracking inside playfield
    {
        let motion = gtk4::EventControllerMotion::new();
        let st_move = Rc::clone(&state);
        let area_ref = area.clone();
        motion.connect_motion(move |_, x, y| {
            let aw = area_ref.width().max(1) as f32;
            let ah = area_ref.height().max(1) as f32;
            let lx = (x as f32 / aw) * PLAYFIELD_W;
            let ly = (y as f32 / ah) * PLAYFIELD_H;
            st_move.borrow_mut().set_cursor_pos(lx, ly, 0.016);
        });
        let st_leave = Rc::clone(&state);
        motion.connect_leave(move |_| {
            st_leave.borrow_mut().clear_cursor();
        });
        area.add_controller(motion);
    }

    let hint_lbl = gtk4::Label::new(Some(tr(lang, TextKey::MinigamePetControls)));
    hint_lbl.add_css_class("caption");
    hint_lbl.add_css_class("dim-label");
    hint_lbl.set_wrap(true);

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

    // Keyboard arrow / WASD fallback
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
                gtk4::gdk::Key::Up | gtk4::gdk::Key::w | gtk4::gdk::Key::W => {
                    s.move_up = true;
                    glib::Propagation::Stop
                }
                gtk4::gdk::Key::Down | gtk4::gdk::Key::s | gtk4::gdk::Key::S => {
                    s.move_down = true;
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
                gtk4::gdk::Key::Up | gtk4::gdk::Key::w | gtk4::gdk::Key::W => {
                    s.move_up = false;
                }
                gtk4::gdk::Key::Down | gtk4::gdk::Key::s | gtk4::gdk::Key::S => {
                    s.move_down = false;
                }
                _ => {}
            }
        });
        root.add_controller(key_ctrl);
    }

    {
        let st = Rc::clone(&state);
        let area = area.clone();
        let emoji_layer = emoji_layer.clone();
        let zone_emoji_lbl = zone_emoji_lbl.clone();
        let progress_lbl = progress_lbl.clone();
        let mood_lbl = mood_lbl.clone();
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
                let pct = (s.progress_fraction() * 100.0).round() as u32;
                let p_txt = tr(lang, TextKey::MinigamePetProgress)
                    .replace("{pct}", &pct.to_string());
                progress_lbl.set_label(&p_txt);
                timer_lbl.set_label(&format!("⏱ {:.1}s", s.remaining_secs));
                time_bar.set_fraction((s.remaining_secs / s.duration_secs).clamp(0.0, 1.0) as f64);

                let (badge, emoji) = if s.too_fast {
                    (tr(lang, TextKey::MinigamePetTooFast), s.zone_emoji.as_str())
                } else {
                    match s.mood {
                        ZoneMood::Safe => (s.safe_label.as_str(), s.zone_emoji.as_str()),
                        ZoneMood::Warning => (tr(lang, TextKey::MinigamePetWarning), "⚠️"),
                        ZoneMood::Danger => (s.danger_label.as_str(), s.danger_emoji.as_str()),
                    }
                };
                mood_lbl.set_label(badge);
                zone_emoji_lbl.set_label(emoji);

                let aw = area.width().max(1) as f64;
                let ah = area.height().max(1) as f64;
                let sx = aw / PLAYFIELD_W as f64;
                let sy = ah / PLAYFIELD_H as f64;
                emoji_layer.move_(
                    &zone_emoji_lbl,
                    s.zone_x as f64 * sx - 22.0,
                    s.zone_y as f64 * sy - 22.0,
                );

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
