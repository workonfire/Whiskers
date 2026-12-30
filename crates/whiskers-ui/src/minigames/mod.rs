mod catch_drop;
mod command_type;
mod cup_shuffle;
mod memory_match;
mod pet_zone;
mod sequence_repeat;
mod timing_bar;
mod whack_targets;

use std::cell::Cell;
use std::collections::BTreeMap;
use std::rc::Rc;
use std::sync::Once;

use gtk4::prelude::*;
use libadwaita as adw;
use libadwaita::prelude::*;
use whiskers_core::{CareSchema, Language, MinigameConfig, MinigameSpec, SoundId, TextKey, tr};
use whiskers_ipc::{IpcRequest, IpcResponse};

use crate::gtk_util::{APP_ID, clear_box_children, install_css_provider};

const MINIGAME_CSS: &str = include_str!("../styles/minigame.css");
static CSS_INIT: Once = Once::new();

fn install_minigame_css() {
    CSS_INIT.call_once(|| install_css_provider(MINIGAME_CSS));
}

#[derive(Debug, Clone)]
pub(crate) struct SimpleRng {
    state: u64,
}

impl SimpleRng {
    pub(crate) fn new(seed: u64) -> Self {
        Self { state: seed.max(1) }
    }

    pub(crate) fn next_u64(&mut self) -> u64 {
        self.state = self.state.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.state;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    pub(crate) fn next_f32(&mut self) -> f32 {
        ((self.next_u64() >> 40) as f32) / ((1u32 << 24) as f32)
    }

    pub(crate) fn range(&mut self, min: f32, max: f32) -> f32 {
        min + (max - min) * self.next_f32()
    }

    pub(crate) fn index(&mut self, len: usize) -> usize {
        if len <= 1 {
            0
        } else {
            (self.next_u64() as usize) % len
        }
    }

    pub(crate) fn shuffle<T>(&mut self, items: &mut [T]) {
        for i in (1..items.len()).rev() {
            let j = self.index(i + 1);
            items.swap(i, j);
        }
    }

    /// Picks a random item from `bad_items` with probability `bad_chance` (when non-empty),
    /// otherwise picks from `good_items`. Returns `(is_good, item)`.
    pub(crate) fn pick_weighted_item<'a, T>(
        &mut self,
        good_items: &'a [T],
        bad_items: &'a [T],
        bad_chance: f32,
    ) -> (bool, &'a T) {
        let spawn_bad = !bad_items.is_empty() && self.next_f32() < bad_chance;
        if spawn_bad {
            let idx = self.index(bad_items.len());
            (false, &bad_items[idx])
        } else {
            let idx = self.index(good_items.len());
            (true, &good_items[idx])
        }
    }
}

struct MinigameSession {
    window: gtk4::Window,
    cancelled: Rc<Cell<bool>>,
    session_token: u64,
    action_id: String,
    minigame: MinigameSpec,
    schema: CareSchema,
    lang: Language,
    on_completed: Rc<dyn Fn()>,
}

fn wire_minigame_content(
    window: gtk4::Window,
    session_token: u64,
    action_id: String,
    minigame: MinigameSpec,
    schema: CareSchema,
    lang: Language,
    on_completed: Rc<dyn Fn()>,
) -> adw::ToolbarView {
    let cancelled = Rc::new(Cell::new(false));
    {
        let cancelled = Rc::clone(&cancelled);
        window.connect_close_request(move |_| {
            cancelled.set(true);
            gtk4::glib::Propagation::Proceed
        });
    }
    build_minigame_content(MinigameSession {
        window,
        cancelled,
        session_token,
        action_id,
        minigame,
        schema,
        lang,
        on_completed,
    })
}

/// Opens a mini-game window directly from `CareTab` (no extra process spawned).
pub fn open_minigame_window(
    parent: Option<&gtk4::Window>,
    session_token: u64,
    action_id: String,
    minigame: MinigameSpec,
    schema: CareSchema,
    lang: Language,
    on_completed: Rc<dyn Fn()>,
) {
    install_minigame_css();

    let title = minigame.title.resolve(lang).to_string();
    let window = adw::Window::builder()
        .title(&title)
        .default_width(420)
        .resizable(false)
        .modal(parent.is_some())
        .build();
    if let Some(p) = parent {
        window.set_transient_for(Some(p));
    }

    let toolbar = wire_minigame_content(
        window.clone().upcast::<gtk4::Window>(),
        session_token,
        action_id,
        minigame,
        schema,
        lang,
        on_completed,
    );
    window.set_content(Some(&toolbar));
    window.present();
}

/// Standalone entry point for `whiskers-ui --minigame <action_id> --session <token>`
/// (launched by the daemon when a mini-game is triggered from `QuickMenuBubble` or the system tray).
pub fn build_standalone_minigame_window(
    app: &adw::Application,
    action_id: String,
    session_token: u64,
) {
    install_minigame_css();

    let snap = match whiskers_ipc::send_request(&IpcRequest::GetSnapshot) {
        Ok(IpcResponse::Snapshot(s)) => s,
        _ => return,
    };
    let lang = snap.settings.resolved_language();
    crate::locale::apply_gtk_language(lang);
    let schema = snap.care_schema;
    let Some(action) = schema.find_action(&action_id) else {
        return;
    };
    let Some(mg_id) = action.minigame.as_deref() else {
        return;
    };
    let Some(minigame) = schema.find_minigame(mg_id).cloned() else {
        return;
    };

    let title = minigame.title.resolve(lang).to_string();
    let window = adw::ApplicationWindow::builder()
        .application(app)
        .title(&title)
        .icon_name(APP_ID)
        .default_width(420)
        .resizable(false)
        .build();

    let toolbar = wire_minigame_content(
        window.clone().upcast::<gtk4::Window>(),
        session_token,
        action_id,
        minigame,
        schema,
        lang,
        Rc::new(|| {}),
    );
    window.set_content(Some(&toolbar));
    window.present();
}

fn build_minigame_content(session: MinigameSession) -> adw::ToolbarView {
    let MinigameSession {
        window,
        cancelled,
        session_token,
        action_id,
        minigame,
        schema,
        lang,
        on_completed,
    } = session;
    let header = adw::HeaderBar::builder()
        .show_start_title_buttons(false)
        .show_end_title_buttons(true)
        .build();

    let root = gtk4::Box::builder()
        .orientation(gtk4::Orientation::Vertical)
        .spacing(12)
        .build();
    root.add_css_class("mg-root");

    if let Some(instr) = minigame.instruction.as_ref().filter(|t| !t.is_empty()) {
        let lbl = gtk4::Label::builder()
            .label(instr.resolve(lang))
            .xalign(0.0)
            .wrap(true)
            .build();
        lbl.add_css_class("dim-label");
        root.append(&lbl);
    }

    let body_slot = gtk4::Box::builder()
        .orientation(gtk4::Orientation::Vertical)
        .spacing(12)
        .build();
    root.append(&body_slot);

    let submitted = Rc::new(Cell::new(false));
    let on_finish: Rc<dyn Fn(f32)> = {
        let cancelled = Rc::clone(&cancelled);
        let submitted = Rc::clone(&submitted);
        let body_slot = body_slot.clone();
        let window = window.clone();
        let schema = schema.clone();
        let on_completed = Rc::clone(&on_completed);
        let action_id = action_id.clone();

        Rc::new(move |raw_score: f32| {
            // Never submit rewards if window was already closed or already submitted.
            if cancelled.get() || submitted.replace(true) {
                return;
            }
            let score = raw_score.clamp(0.0, 1.0);
            let resp = whiskers_ipc::send_request(&IpcRequest::CompleteMinigame {
                session_token,
                action_id: action_id.clone(),
                score,
            });
            let (coins_earned, applied_effects) = match resp {
                Ok(IpcResponse::MinigameCompleted {
                    coins_earned,
                    applied_effects,
                    ..
                }) => (coins_earned, applied_effects),
                _ => (0, BTreeMap::new()),
            };
            on_completed();

            clear_box_children(&body_slot);
            let summary = build_result_summary(
                score,
                coins_earned,
                &applied_effects,
                &schema,
                lang,
                &window,
            );
            body_slot.append(&summary);
        })
    };

    let accent_rgb = minigame.accent_color_rgb();
    let game_widget = match &minigame.config {
        MinigameConfig::TimingBar { params } => timing_bar::build_timing_bar_view(
            params,
            accent_rgb,
            lang,
            Rc::clone(&cancelled),
            Rc::clone(&on_finish),
        ),
        MinigameConfig::WhackTargets { params } => whack_targets::build_whack_targets_view(
            params,
            lang,
            Rc::clone(&cancelled),
            Rc::clone(&on_finish),
        ),
        MinigameConfig::CatchDrop { params } => catch_drop::build_catch_drop_view(
            params,
            accent_rgb,
            lang,
            Rc::clone(&cancelled),
            Rc::clone(&on_finish),
        ),
        MinigameConfig::CommandType { params } => command_type::build_command_type_view(
            params,
            lang,
            Rc::clone(&cancelled),
            Rc::clone(&on_finish),
        ),
        MinigameConfig::MemoryMatch { params } => memory_match::build_memory_match_view(
            params,
            lang,
            Rc::clone(&cancelled),
            Rc::clone(&on_finish),
        ),
        MinigameConfig::SequenceRepeat { params } => sequence_repeat::build_sequence_repeat_view(
            params,
            lang,
            Rc::clone(&cancelled),
            Rc::clone(&on_finish),
        ),
        MinigameConfig::CupShuffle { params } => cup_shuffle::build_cup_shuffle_view(
            params,
            accent_rgb,
            lang,
            Rc::clone(&cancelled),
            Rc::clone(&on_finish),
        ),
        MinigameConfig::PetZone { params } => pet_zone::build_pet_zone_view(
            params,
            accent_rgb,
            lang,
            Rc::clone(&cancelled),
            Rc::clone(&on_finish),
        ),
    };
    body_slot.append(&game_widget);

    // Escape closes the mini-game (without reward if unfinished).
    {
        let key_ctrl = gtk4::EventControllerKey::new();
        let win = window.clone();
        key_ctrl.connect_key_pressed(move |_, key, _, _| {
            if key == gtk4::gdk::Key::Escape {
                win.close();
                gtk4::glib::Propagation::Stop
            } else {
                gtk4::glib::Propagation::Proceed
            }
        });
        window.add_controller(key_ctrl);
    }

    let toolbar = adw::ToolbarView::new();
    toolbar.add_top_bar(&header);
    toolbar.set_content(Some(&root));
    toolbar
}

fn build_result_summary(
    score: f32,
    coins_earned: u32,
    applied_effects: &BTreeMap<String, f32>,
    schema: &CareSchema,
    lang: Language,
    window: &gtk4::Window,
) -> gtk4::Box {
    let pct = (score.clamp(0.0, 1.0) * 100.0).round() as u32;
    let headline = match pct {
        80..=100 => tr(lang, TextKey::MinigameResultGreat),
        45..=79 => tr(lang, TextKey::MinigameResultGood),
        _ => tr(lang, TextKey::MinigameResultCompleted),
    };

    let box_root = gtk4::Box::builder()
        .orientation(gtk4::Orientation::Vertical)
        .spacing(12)
        .halign(gtk4::Align::Center)
        .build();
    box_root.add_css_class("mg-stage-card");

    let score_lbl = gtk4::Label::new(Some(&format!("{pct}%")));
    score_lbl.add_css_class("mg-result-score");
    score_lbl.add_css_class("numeric");

    let title_lbl = gtk4::Label::new(Some(headline));
    title_lbl.add_css_class("title-3");

    box_root.append(&score_lbl);
    box_root.append(&title_lbl);

    let rewards_row = gtk4::Box::builder()
        .orientation(gtk4::Orientation::Horizontal)
        .spacing(8)
        .halign(gtk4::Align::Center)
        .build();

    if coins_earned > 0 {
        let coin_pill = gtk4::Label::new(Some(&format!("+{coins_earned} 🐟")));
        coin_pill.add_css_class("mg-result-pill");
        coin_pill.add_css_class("numeric");
        rewards_row.append(&coin_pill);
    }

    for (need_id, &delta) in applied_effects {
        if delta.abs() < 0.5 {
            continue;
        }
        let sign = if delta > 0.0 { "+" } else { "" };
        let (emoji, name) = schema
            .find_need(need_id)
            .map(|n| {
                (
                    n.emoji.as_deref().unwrap_or("★"),
                    n.display_short_name(lang),
                )
            })
            .unwrap_or(("★", need_id.as_str()));
        let pill = gtk4::Label::new(Some(&format!("{emoji} {sign}{} {name}", delta.round() as i32)));
        pill.add_css_class("mg-hud-pill");
        rewards_row.append(&pill);
    }

    if rewards_row.first_child().is_some() {
        box_root.append(&rewards_row);
    }

    let close_btn = gtk4::Button::with_label(tr(lang, TextKey::ActionClose));
    close_btn.add_css_class("suggested-action");
    close_btn.add_css_class("pill");
    close_btn.set_halign(gtk4::Align::Center);
    {
        let win = window.clone();
        close_btn.connect_clicked(move |_| win.close());
    }
    box_root.append(&close_btn);

    box_root
}

pub(crate) fn rounded_path(
    cr: &gtk4::cairo::Context,
    x: f64,
    y: f64,
    w: f64,
    h: f64,
    r: f64,
) {
    let r = r.min(w * 0.5).min(h * 0.5).max(0.0);
    let pi = std::f64::consts::PI;
    cr.new_sub_path();
    cr.arc(x + w - r, y + r, r, -pi * 0.5, 0.0);
    cr.arc(x + w - r, y + h - r, r, 0.0, pi * 0.5);
    cr.arc(x + r, y + h - r, r, pi * 0.5, pi);
    cr.arc(x + r, y + r, r, pi, pi * 1.5);
    cr.close_path();
}

pub(crate) fn rounded_fill(
    cr: &gtk4::cairo::Context,
    x: f64,
    y: f64,
    w: f64,
    h: f64,
    r: f64,
) -> Result<(), gtk4::cairo::Error> {
    rounded_path(cr, x, y, w, h, r);
    cr.fill()
}

pub(crate) fn rounded_stroke(
    cr: &gtk4::cairo::Context,
    x: f64,
    y: f64,
    w: f64,
    h: f64,
    r: f64,
) -> Result<(), gtk4::cairo::Error> {
    rounded_path(cr, x, y, w, h, r);
    cr.stroke()
}

/// Fires a non-blocking sound request to `whiskers-pet` so mini-games can play audio cues
/// without stalling the GTK4 main loop.
pub(crate) fn play_sound_async(sound: SoundId) {
    std::thread::spawn(move || {
        let _ = whiskers_ipc::send_request(&IpcRequest::PlaySound { sound });
    });
}
