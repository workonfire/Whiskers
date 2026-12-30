use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::Duration;

use gtk4::glib;
use gtk4::prelude::*;
use whiskers_core::{
    Language, LocalizedText, MemoryMatchParams, MinigameItemSpec, TextKey, tr,
};

use super::SimpleRng;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MemoryFlipResult {
    OpenedFirst,
    Matched,
    Mismatched,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MemoryCard {
    pub pair_id: usize,
    pub face_label: String,
    pub matched: bool,
}

/// Pure headless state for the `memory_match` mini-game template.
#[derive(Debug, Clone)]
pub struct MemoryMatchState {
    pub cols: usize,
    pub cards: Vec<MemoryCard>,
    pub cover_emoji: String,
    pub first_pick: Option<usize>,
    pub second_pick: Option<usize>,
    pub mismatch_timer: f32,
    pub total_pairs: u32,
    pub matched_pairs: u32,
    pub moves: u32,
    pub duration_secs: f32,
    pub remaining_secs: f32,
}

impl MemoryMatchState {
    pub fn new(params: &MemoryMatchParams, lang: Language, seed: u64) -> Self {
        let mut rng = SimpleRng::new(seed);
        let fallback_items = default_memory_items();
        let mut pool: Vec<MinigameItemSpec> = if params.items.is_empty() {
            fallback_items
        } else {
            params.items.clone()
        };
        rng.shuffle(&mut pool);

        let requested_pairs = params.pairs.clamp(3, 8) as usize;
        let total_pairs = requested_pairs.min(pool.len()).max(1);
        let mut cards = Vec::with_capacity(total_pairs * 2);
        for (pair_id, item) in pool.iter().take(total_pairs).enumerate() {
            let face_label = format_card_face(item, lang);
            cards.push(MemoryCard {
                pair_id,
                face_label: face_label.clone(),
                matched: false,
            });
            cards.push(MemoryCard {
                pair_id,
                face_label,
                matched: false,
            });
        }
        rng.shuffle(&mut cards);

        let cols = if cards.len() <= 6 { 3 } else { 4 };
        let duration_secs = params.duration_secs.clamp(10.0, 120.0);
        let cover_emoji = params
            .cover_emoji
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .unwrap_or("📦")
            .to_string();

        Self {
            cols,
            cards,
            cover_emoji,
            first_pick: None,
            second_pick: None,
            mismatch_timer: 0.0,
            total_pairs: total_pairs as u32,
            matched_pairs: 0,
            moves: 0,
            duration_secs,
            remaining_secs: duration_secs,
        }
    }

    pub fn is_finished(&self) -> bool {
        self.matched_pairs >= self.total_pairs || self.remaining_secs <= 0.0
    }

    pub fn is_card_revealed(&self, idx: usize) -> bool {
        self.cards.get(idx).map(|c| c.matched).unwrap_or(false)
            || self.first_pick == Some(idx)
            || self.second_pick == Some(idx)
    }

    pub fn is_card_mismatched(&self, idx: usize) -> bool {
        self.mismatch_timer > 0.0
            && (self.first_pick == Some(idx) || self.second_pick == Some(idx))
    }

    pub fn tick(&mut self, dt: f32) {
        if self.is_finished() {
            return;
        }
        self.remaining_secs = (self.remaining_secs - dt).max(0.0);
        if self.mismatch_timer > 0.0 {
            self.mismatch_timer = (self.mismatch_timer - dt).max(0.0);
            if self.mismatch_timer <= 0.0 {
                self.first_pick = None;
                self.second_pick = None;
            }
        }
    }

    pub fn flip(&mut self, idx: usize) -> Option<MemoryFlipResult> {
        if self.is_finished() || idx >= self.cards.len() || self.cards[idx].matched {
            return None;
        }
        if self.mismatch_timer > 0.0 {
            self.mismatch_timer = 0.0;
            self.first_pick = None;
            self.second_pick = None;
        }
        if self.first_pick == Some(idx) {
            return None;
        }
        let Some(first) = self.first_pick else {
            self.first_pick = Some(idx);
            return Some(MemoryFlipResult::OpenedFirst);
        };
        self.second_pick = Some(idx);
        self.moves += 1;
        if self.cards[first].pair_id == self.cards[idx].pair_id {
            self.cards[first].matched = true;
            self.cards[idx].matched = true;
            self.matched_pairs += 1;
            self.first_pick = None;
            self.second_pick = None;
            Some(MemoryFlipResult::Matched)
        } else {
            self.mismatch_timer = 0.65;
            Some(MemoryFlipResult::Mismatched)
        }
    }

    pub fn final_score(&self) -> f32 {
        let total = self.total_pairs.max(1) as f32;
        if self.matched_pairs >= self.total_pairs {
            let generous_moves = total * 1.8;
            let efficiency = (generous_moves / self.moves.max(self.total_pairs) as f32).clamp(0.0, 1.0);
            (0.75 + 0.25 * efficiency).clamp(0.0, 1.0)
        } else {
            ((self.matched_pairs as f32 / total) * 0.85).clamp(0.0, 1.0)
        }
    }
}

fn default_memory_items() -> Vec<MinigameItemSpec> {
    [
        ("🐟", "Fish"),
        ("🐭", "Mouse"),
        ("🧶", "Yarn"),
        ("🥛", "Milk"),
        ("🔔", "Bell"),
        ("🌙", "Moon"),
    ]
    .into_iter()
    .map(|(em, lbl)| MinigameItemSpec {
        label: LocalizedText::plain(lbl),
        icon: None,
        emoji: Some(em.to_string()),
        color: None,
    })
    .collect()
}

fn format_card_face(item: &MinigameItemSpec, lang: Language) -> String {
    let text = item.label.resolve(lang);
    match item.emoji.as_deref().map(str::trim) {
        Some(em) if !em.is_empty() && !text.is_empty() => format!("{em}\n{text}"),
        Some(em) if !em.is_empty() => em.to_string(),
        _ => text.to_string(),
    }
}

pub(super) fn build_memory_match_view(
    params: &MemoryMatchParams,
    lang: Language,
    cancelled: Rc<Cell<bool>>,
    on_finish: Rc<dyn Fn(f32)>,
) -> gtk4::Box {
    let seed = whiskers_core::unix_now() ^ 0x4E40_0005;
    let state = Rc::new(RefCell::new(MemoryMatchState::new(params, lang, seed)));

    let hud = gtk4::Box::builder()
        .orientation(gtk4::Orientation::Horizontal)
        .spacing(8)
        .build();
    let pairs_lbl = gtk4::Label::builder().xalign(0.0).hexpand(true).build();
    pairs_lbl.add_css_class("heading");
    let moves_lbl = gtk4::Label::new(None);
    moves_lbl.add_css_class("mg-hud-pill");
    moves_lbl.add_css_class("numeric");
    let timer_lbl = gtk4::Label::builder().xalign(1.0).build();
    timer_lbl.add_css_class("mg-hud-pill");
    timer_lbl.add_css_class("numeric");
    hud.append(&pairs_lbl);
    hud.append(&moves_lbl);
    hud.append(&timer_lbl);

    let time_bar = gtk4::ProgressBar::new();
    time_bar.set_fraction(1.0);

    let (cols, count) = {
        let s = state.borrow();
        (s.cols, s.cards.len())
    };
    let grid = gtk4::Grid::builder()
        .column_homogeneous(true)
        .row_homogeneous(true)
        .column_spacing(8)
        .row_spacing(8)
        .halign(gtk4::Align::Center)
        .build();

    let mut buttons = Vec::with_capacity(count);
    for idx in 0..count {
        let btn = gtk4::Button::with_label("");
        btn.add_css_class("card");
        btn.add_css_class("mg-mem-card");
        grid.attach(&btn, (idx % cols) as i32, (idx / cols) as i32, 1, 1);
        buttons.push(btn);
    }

    let sync_ui = {
        let buttons = buttons.clone();
        let pairs_lbl = pairs_lbl.clone();
        let moves_lbl = moves_lbl.clone();
        let timer_lbl = timer_lbl.clone();
        let time_bar = time_bar.clone();
        Rc::new(move |s: &MemoryMatchState| {
            let pairs_txt = tr(lang, TextKey::MinigameMemoryPairs)
                .replace("{matched}", &s.matched_pairs.to_string())
                .replace("{total}", &s.total_pairs.to_string());
            pairs_lbl.set_label(&pairs_txt);
            let moves_txt = tr(lang, TextKey::MinigameMemoryMoves)
                .replace("{moves}", &s.moves.to_string());
            moves_lbl.set_label(&moves_txt);
            timer_lbl.set_label(&format!("⏱ {:.1}s", s.remaining_secs));
            time_bar.set_fraction((s.remaining_secs / s.duration_secs).clamp(0.0, 1.0) as f64);

            for (i, btn) in buttons.iter().enumerate() {
                btn.remove_css_class("mg-mem-hidden");
                btn.remove_css_class("mg-mem-revealed");
                btn.remove_css_class("mg-mem-matched");
                btn.remove_css_class("mg-mem-mismatch");
                let card = &s.cards[i];
                if card.matched {
                    btn.set_label(&card.face_label);
                    btn.add_css_class("mg-mem-matched");
                    btn.set_sensitive(false);
                } else if s.is_card_mismatched(i) {
                    btn.set_label(&card.face_label);
                    btn.add_css_class("mg-mem-mismatch");
                    btn.set_sensitive(true);
                } else if s.is_card_revealed(i) {
                    btn.set_label(&card.face_label);
                    btn.add_css_class("mg-mem-revealed");
                    btn.set_sensitive(false);
                } else {
                    btn.set_label(&s.cover_emoji);
                    btn.add_css_class("mg-mem-hidden");
                    btn.set_sensitive(true);
                }
            }
        })
    };
    sync_ui(&state.borrow());

    for (idx, btn) in buttons.iter().enumerate() {
        let st = Rc::clone(&state);
        let sync_ui = Rc::clone(&sync_ui);
        let on_finish = Rc::clone(&on_finish);
        btn.connect_clicked(move |_| {
            let done_score = {
                let mut s = st.borrow_mut();
                if s.flip(idx).is_some() {
                    sync_ui(&s);
                    if s.is_finished() {
                        Some(s.final_score())
                    } else {
                        None
                    }
                } else {
                    None
                }
            };
            if let Some(score) = done_score {
                on_finish(score);
            }
        });
    }

    let stage_card = gtk4::Box::builder()
        .orientation(gtk4::Orientation::Vertical)
        .spacing(10)
        .build();
    stage_card.add_css_class("mg-stage-card");
    stage_card.append(&hud);
    stage_card.append(&time_bar);
    stage_card.append(&grid);

    let root = gtk4::Box::builder()
        .orientation(gtk4::Orientation::Vertical)
        .spacing(12)
        .build();
    root.append(&stage_card);

    {
        let st = Rc::clone(&state);
        let sync_ui = Rc::clone(&sync_ui);
        let cancelled = Rc::clone(&cancelled);
        let on_finish = Rc::clone(&on_finish);
        glib::timeout_add_local(Duration::from_millis(50), move || {
            if cancelled.get() {
                return glib::ControlFlow::Break;
            }
            let done_score = {
                let mut s = st.borrow_mut();
                s.tick(0.05);
                sync_ui(&s);
                if s.is_finished() {
                    Some(s.final_score())
                } else {
                    None
                }
            };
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
