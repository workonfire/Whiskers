use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::Duration;

use gtk4::glib;
use gtk4::prelude::*;
use whiskers_core::{Language, LocalizedText, MinigameItemSpec, WhackTargetsParams};

use super::SimpleRng;

#[derive(Debug, Clone, PartialEq)]
pub struct ActiveWhackCell {
    pub is_good: bool,
    pub label: String,
    pub remaining_secs: f32,
}

/// Pure headless state for the `whack_targets` mini-game template.
#[derive(Debug, Clone)]
pub struct WhackTargetsState {
    pub cols: usize,
    pub rows: usize,
    pub cells: Vec<Option<ActiveWhackCell>>,
    pub duration_secs: f32,
    pub remaining_secs: f32,
    pub spawn_interval_secs: f32,
    pub target_ttl_secs: f32,
    pub target_score: u32,
    pub hits: i32,
    spawn_timer: f32,
    good_items: Vec<MinigameItemSpec>,
    bad_items: Vec<MinigameItemSpec>,
    lang: Language,
    rng: SimpleRng,
}

impl WhackTargetsState {
    pub fn new(params: &WhackTargetsParams, lang: Language, seed: u64) -> Self {
        let cols = params.grid_cols.clamp(2, 5) as usize;
        let rows = params.grid_rows.clamp(2, 5) as usize;
        let duration_secs = params.duration_secs.clamp(5.0, 60.0);
        let good_items = if params.good_items.is_empty() {
            vec![MinigameItemSpec {
                label: LocalizedText::plain("cache.pkg"),
                icon: None,
                emoji: Some("🧹".into()),
                color: None,
            }]
        } else {
            params.good_items.clone()
        };

        let mut st = Self {
            cols,
            rows,
            cells: vec![None; cols * rows],
            duration_secs,
            remaining_secs: duration_secs,
            spawn_interval_secs: (params.spawn_interval_ms.clamp(250, 2500) as f32) / 1000.0,
            target_ttl_secs: (params.target_ttl_ms.clamp(500, 4000) as f32) / 1000.0,
            target_score: params.target_score.max(1),
            hits: 0,
            spawn_timer: 0.15,
            good_items,
            bad_items: params.bad_items.clone(),
            lang,
            rng: SimpleRng::new(seed),
        };
        st.spawn_one();
        st
    }

    pub fn is_finished(&self) -> bool {
        self.remaining_secs <= 0.0
    }

    pub fn tick(&mut self, dt: f32) {
        if self.is_finished() {
            return;
        }
        self.remaining_secs = (self.remaining_secs - dt).max(0.0);
        for cell in &mut self.cells {
            if let Some(active) = cell {
                active.remaining_secs -= dt;
                if active.remaining_secs <= 0.0 {
                    *cell = None;
                }
            }
        }
        self.spawn_timer -= dt;
        if self.spawn_timer <= 0.0 && !self.is_finished() {
            self.spawn_one();
            self.spawn_timer = self.spawn_interval_secs;
        }
    }

    fn spawn_one(&mut self) {
        let empty: Vec<usize> = self
            .cells
            .iter()
            .enumerate()
            .filter_map(|(i, c)| c.is_none().then_some(i))
            .collect();
        if empty.is_empty() {
            return;
        }
        let idx = empty[self.rng.index(empty.len())];
        let spawn_bad = !self.bad_items.is_empty() && self.rng.next_f32() < 0.25;
        let item = if spawn_bad {
            &self.bad_items[self.rng.index(self.bad_items.len())]
        } else {
            &self.good_items[self.rng.index(self.good_items.len())]
        };
        let label = format_item_label(item, self.lang);
        self.cells[idx] = Some(ActiveWhackCell {
            is_good: !spawn_bad,
            label,
            remaining_secs: self.target_ttl_secs,
        });
    }

    pub fn click_cell(&mut self, idx: usize) -> Option<bool> {
        if self.is_finished() || idx >= self.cells.len() {
            return None;
        }
        let active = self.cells[idx].take()?;
        if active.is_good {
            self.hits += 1;
            Some(true)
        } else {
            self.hits = (self.hits - 1).max(0);
            Some(false)
        }
    }

    pub fn final_score(&self) -> f32 {
        (self.hits.max(0) as f32 / self.target_score as f32).clamp(0.0, 1.0)
    }
}

fn format_item_label(item: &MinigameItemSpec, lang: Language) -> String {
    let text = item.label.resolve(lang);
    match item.emoji.as_deref() {
        Some(em) if !em.is_empty() && !text.is_empty() => format!("{em}\n{text}"),
        Some(em) if !em.is_empty() => em.to_string(),
        _ => text.to_string(),
    }
}

pub(super) fn build_whack_targets_view(
    params: &WhackTargetsParams,
    lang: Language,
    cancelled: Rc<Cell<bool>>,
    on_finish: Rc<dyn Fn(f32)>,
) -> gtk4::Box {
    let seed = whiskers_core::unix_now() ^ 0x4AC0_0002;
    let state = Rc::new(RefCell::new(WhackTargetsState::new(params, lang, seed)));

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

    let (cols, rows) = {
        let s = state.borrow();
        (s.cols, s.rows)
    };
    let grid = gtk4::Grid::builder()
        .column_homogeneous(true)
        .row_homogeneous(true)
        .column_spacing(8)
        .row_spacing(8)
        .halign(gtk4::Align::Center)
        .build();

    let mut buttons = Vec::with_capacity(cols * rows);
    for idx in 0..(cols * rows) {
        let btn = gtk4::Button::with_label("");
        btn.add_css_class("card");
        btn.add_css_class("mg-whack-cell");
        grid.attach(&btn, (idx % cols) as i32, (idx / cols) as i32, 1, 1);
        buttons.push(btn);
    }

    let sync_ui = {
        let buttons = buttons.clone();
        let score_lbl = score_lbl.clone();
        let timer_lbl = timer_lbl.clone();
        let time_bar = time_bar.clone();
        Rc::new(move |s: &WhackTargetsState| {
            let score_txt = match lang {
                Language::Pl => format!("Trafienia: {} / {}", s.hits, s.target_score),
                Language::En => format!("Hits: {} / {}", s.hits, s.target_score),
            };
            score_lbl.set_label(&score_txt);
            timer_lbl.set_label(&format!("⏱ {:.1}s", s.remaining_secs));
            time_bar.set_fraction((s.remaining_secs / s.duration_secs).clamp(0.0, 1.0) as f64);

            for (i, btn) in buttons.iter().enumerate() {
                btn.remove_css_class("mg-whack-good");
                btn.remove_css_class("mg-whack-bad");
                if let Some(cell) = &s.cells[i] {
                    btn.set_label(&cell.label);
                    btn.set_sensitive(true);
                    if cell.is_good {
                        btn.add_css_class("mg-whack-good");
                    } else {
                        btn.add_css_class("mg-whack-bad");
                    }
                } else {
                    btn.set_label("·");
                    btn.set_sensitive(false);
                }
            }
        })
    };
    sync_ui(&state.borrow());

    for (idx, btn) in buttons.iter().enumerate() {
        let st = Rc::clone(&state);
        let sync_ui = Rc::clone(&sync_ui);
        btn.connect_clicked(move |_| {
            let mut s = st.borrow_mut();
            if s.click_cell(idx).is_some() {
                sync_ui(&s);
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

    let finished_notified = Rc::new(Cell::new(false));
    {
        let st = Rc::clone(&state);
        let sync_ui = Rc::clone(&sync_ui);
        let cancelled = Rc::clone(&cancelled);
        let on_finish = Rc::clone(&on_finish);
        let finished_notified = Rc::clone(&finished_notified);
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn whack_targets_tracks_good_and_bad_clicks_and_scales_score() {
        let params = WhackTargetsParams {
            duration_secs: 10.0,
            grid_cols: 3,
            grid_rows: 3,
            spawn_interval_ms: 500,
            target_ttl_ms: 1500,
            target_score: 4,
            good_items: vec![MinigameItemSpec {
                label: LocalizedText::plain("pkg.zst"),
                icon: None,
                emoji: None,
                color: None,
            }],
            bad_items: vec![MinigameItemSpec {
                label: LocalizedText::plain("vmlinuz"),
                icon: None,
                emoji: None,
                color: None,
            }],
        };
        let mut st = WhackTargetsState::new(&params, Language::En, 7);
        st.cells[0] = Some(ActiveWhackCell {
            is_good: true,
            label: "pkg.zst".into(),
            remaining_secs: 1.0,
        });
        st.cells[1] = Some(ActiveWhackCell {
            is_good: true,
            label: "pkg.zst".into(),
            remaining_secs: 1.0,
        });
        st.cells[2] = Some(ActiveWhackCell {
            is_good: false,
            label: "vmlinuz".into(),
            remaining_secs: 1.0,
        });

        assert_eq!(st.click_cell(0), Some(true));
        assert_eq!(st.click_cell(1), Some(true));
        assert_eq!(st.click_cell(2), Some(false));
        assert_eq!(st.hits, 1);
        assert!((st.final_score() - 0.25).abs() < 1e-4);

        st.tick(10.5);
        assert!(st.is_finished());
    }
}
