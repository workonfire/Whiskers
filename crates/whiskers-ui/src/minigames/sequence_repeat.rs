use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::Duration;

use gtk4::glib;
use gtk4::prelude::*;
use whiskers_core::{
    Language, LocalizedText, SequencePadSpec, SequenceRepeatParams, SoundId, TextKey, tr,
};

use super::{SimpleRng, play_sound_async};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SequencePhase {
    PreWatch,
    Watching,
    Input,
    FeedbackGood,
    FeedbackWrong,
}

#[derive(Debug, Clone)]
pub struct SequencePad {
    pub label: String,
    pub sound: Option<SoundId>,
}

/// Pure headless state for the `sequence_repeat` (Simon Says) mini-game template.
#[derive(Debug, Clone)]
pub struct SequenceRepeatState {
    pub pads: Vec<SequencePad>,
    pub total_rounds: u32,
    pub current_round: u32,
    pub start_len: u32,
    pub step_secs: f32,
    pub gap_secs: f32,
    pub sequence: Vec<usize>,
    pub watch_index: usize,
    pub input_index: usize,
    pub phase: SequencePhase,
    pub phase_timer: f32,
    pub showing_lit: bool,
    pub lit_pad: Option<usize>,
    pub wrong_pad: Option<usize>,
    pub player_flash_timer: f32,
    pub round_scores: Vec<f32>,
    pending_sound: Option<SoundId>,
    rng: SimpleRng,
}

impl SequenceRepeatState {
    pub fn new(params: &SequenceRepeatParams, lang: Language, seed: u64) -> Self {
        let mut pad_specs = params.pads.clone();
        if pad_specs.len() < 4 {
            for fallback in default_pads().into_iter().skip(pad_specs.len()) {
                pad_specs.push(fallback);
            }
        }
        pad_specs.truncate(4);
        let pads: Vec<SequencePad> = pad_specs
            .iter()
            .map(|p| SequencePad {
                label: format_pad_label(p, lang),
                sound: p.sound.clone(),
            })
            .collect();

        let total_rounds = params.rounds.clamp(2, 8);
        let start_len = params.start_len.clamp(1, 5);
        let step_secs = (params.step_ms.clamp(220, 1200) as f32) / 1000.0;
        let mut rng = SimpleRng::new(seed);
        let mut sequence = Vec::with_capacity((start_len + total_rounds) as usize);
        for _ in 0..start_len {
            sequence.push(rng.index(pads.len()));
        }

        Self {
            pads,
            total_rounds,
            current_round: 0,
            start_len,
            step_secs,
            gap_secs: 0.16,
            sequence,
            watch_index: 0,
            input_index: 0,
            phase: SequencePhase::PreWatch,
            phase_timer: 0.45,
            showing_lit: false,
            lit_pad: None,
            wrong_pad: None,
            player_flash_timer: 0.0,
            round_scores: Vec::with_capacity(total_rounds as usize),
            pending_sound: None,
            rng,
        }
    }

    pub fn is_finished(&self) -> bool {
        self.current_round >= self.total_rounds
    }

    pub fn take_pending_sound(&mut self) -> Option<SoundId> {
        self.pending_sound.take()
    }

    fn queue_pad_sound(&mut self, pad_idx: usize) {
        if let Some(sfx) = self.pads.get(pad_idx).and_then(|p| p.sound.clone()) {
            self.pending_sound = Some(sfx);
        }
    }

    pub fn tick(&mut self, dt: f32) {
        if self.is_finished() {
            return;
        }
        if self.player_flash_timer > 0.0 {
            self.player_flash_timer = (self.player_flash_timer - dt).max(0.0);
            if self.player_flash_timer <= 0.0 && self.phase == SequencePhase::Input {
                self.lit_pad = None;
            }
        }
        match self.phase {
            SequencePhase::PreWatch => {
                self.phase_timer -= dt;
                if self.phase_timer <= 0.0 {
                    self.phase = SequencePhase::Watching;
                    self.watch_index = 0;
                    self.showing_lit = true;
                    let first = self.sequence[0];
                    self.lit_pad = Some(first);
                    self.phase_timer = self.step_secs;
                    self.queue_pad_sound(first);
                }
            }
            SequencePhase::Watching => {
                self.phase_timer -= dt;
                if self.phase_timer <= 0.0 {
                    if self.showing_lit {
                        self.showing_lit = false;
                        self.lit_pad = None;
                        self.phase_timer = self.gap_secs;
                    } else {
                        self.watch_index += 1;
                        if self.watch_index >= self.sequence.len() {
                            self.phase = SequencePhase::Input;
                            self.input_index = 0;
                            self.lit_pad = None;
                        } else {
                            let pad = self.sequence[self.watch_index];
                            self.showing_lit = true;
                            self.lit_pad = Some(pad);
                            self.phase_timer = self.step_secs;
                            self.queue_pad_sound(pad);
                        }
                    }
                }
            }
            SequencePhase::Input => {}
            SequencePhase::FeedbackGood => {
                self.phase_timer -= dt;
                if self.phase_timer <= 0.0 {
                    self.advance_round(true);
                }
            }
            SequencePhase::FeedbackWrong => {
                self.phase_timer -= dt;
                if self.phase_timer <= 0.0 {
                    self.advance_round(false);
                }
            }
        }
    }

    pub fn press_pad(&mut self, pad_idx: usize) -> Option<bool> {
        if self.is_finished() || self.phase != SequencePhase::Input || pad_idx >= self.pads.len() {
            return None;
        }
        let expected = self.sequence.get(self.input_index).copied()?;
        self.queue_pad_sound(pad_idx);
        if pad_idx == expected {
            self.lit_pad = Some(pad_idx);
            self.wrong_pad = None;
            self.player_flash_timer = 0.22;
            self.input_index += 1;
            if self.input_index >= self.sequence.len() {
                self.round_scores.push(1.0);
                self.phase = SequencePhase::FeedbackGood;
                self.phase_timer = 0.65;
            }
            Some(true)
        } else {
            self.lit_pad = None;
            self.wrong_pad = Some(pad_idx);
            let partial = 0.5 * (self.input_index as f32 / self.sequence.len().max(1) as f32);
            self.round_scores.push(partial);
            self.phase = SequencePhase::FeedbackWrong;
            self.phase_timer = 0.85;
            Some(false)
        }
    }

    fn advance_round(&mut self, won_prev: bool) {
        self.current_round += 1;
        self.lit_pad = None;
        self.wrong_pad = None;
        self.input_index = 0;
        self.watch_index = 0;
        if !self.is_finished() {
            if won_prev {
                self.sequence.push(self.rng.index(self.pads.len()));
            } else {
                let target_len = (self.start_len + self.current_round) as usize;
                self.sequence.clear();
                for _ in 0..target_len {
                    self.sequence.push(self.rng.index(self.pads.len()));
                }
            }
            self.phase = SequencePhase::PreWatch;
            self.phase_timer = 0.40;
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

fn default_pads() -> Vec<SequencePadSpec> {
    [
        ("🐾", "Meow", SoundId::CHIRP),
        ("🔔", "Bell", SoundId::HAPPY),
        ("⭐", "Purr", SoundId::VOCAL),
        ("🌙", "Nap", SoundId::YAWN),
    ]
    .into_iter()
    .map(|(em, lbl, sfx)| SequencePadSpec {
        label: LocalizedText::plain(lbl),
        emoji: Some(em.to_string()),
        color: None,
        sound: Some(SoundId::from(sfx)),
    })
    .collect()
}

fn format_pad_label(spec: &SequencePadSpec, lang: Language) -> String {
    let text = spec.label.resolve(lang);
    match spec.emoji.as_deref().map(str::trim) {
        Some(em) if !em.is_empty() && !text.is_empty() => format!("{em}\n{text}"),
        Some(em) if !em.is_empty() => em.to_string(),
        _ => text.to_string(),
    }
}

pub(super) fn build_sequence_repeat_view(
    params: &SequenceRepeatParams,
    lang: Language,
    cancelled: Rc<Cell<bool>>,
    on_finish: Rc<dyn Fn(f32)>,
) -> gtk4::Box {
    let seed = whiskers_core::unix_now() ^ 0x5E0E_0006;
    let state = Rc::new(RefCell::new(SequenceRepeatState::new(params, lang, seed)));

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

    let grid = gtk4::Grid::builder()
        .column_homogeneous(true)
        .row_homogeneous(true)
        .column_spacing(10)
        .row_spacing(10)
        .halign(gtk4::Align::Center)
        .build();

    let pad_labels: Vec<String> = state.borrow().pads.iter().map(|p| p.label.clone()).collect();
    let mut buttons = Vec::with_capacity(4);
    for (idx, lbl) in pad_labels.iter().enumerate() {
        let btn = gtk4::Button::with_label(lbl);
        btn.add_css_class("mg-seq-pad");
        btn.add_css_class(&format!("mg-seq-pad-{idx}"));
        grid.attach(&btn, (idx % 2) as i32, (idx / 2) as i32, 1, 1);
        buttons.push(btn);
    }

    let hint_lbl = gtk4::Label::new(Some(tr(lang, TextKey::MinigameSeqControls)));
    hint_lbl.add_css_class("caption");
    hint_lbl.add_css_class("dim-label");

    let sync_ui = {
        let buttons = buttons.clone();
        let round_lbl = round_lbl.clone();
        let status_lbl = status_lbl.clone();
        Rc::new(move |s: &SequenceRepeatState| {
            let shown_round = (s.current_round + 1).min(s.total_rounds);
            let r_txt = tr(lang, TextKey::MinigameRoundProgress)
                .replace("{round}", &shown_round.to_string())
                .replace("{total}", &s.total_rounds.to_string());
            round_lbl.set_label(&r_txt);

            let status_txt = match s.phase {
                SequencePhase::PreWatch | SequencePhase::Watching => {
                    tr(lang, TextKey::MinigameSeqWatch).to_string()
                }
                SequencePhase::Input => tr(lang, TextKey::MinigameSeqRepeat)
                    .replace("{done}", &s.input_index.to_string())
                    .replace("{len}", &s.sequence.len().to_string()),
                SequencePhase::FeedbackGood => tr(lang, TextKey::MinigameSeqCorrect).to_string(),
                SequencePhase::FeedbackWrong => tr(lang, TextKey::MinigameSeqWrong).to_string(),
            };
            status_lbl.set_label(&status_txt);

            let interactive = s.phase == SequencePhase::Input;
            for (i, btn) in buttons.iter().enumerate() {
                btn.remove_css_class("mg-seq-lit");
                btn.remove_css_class("mg-seq-wrong");
                if s.lit_pad == Some(i) {
                    btn.add_css_class("mg-seq-lit");
                }
                if s.wrong_pad == Some(i) {
                    btn.add_css_class("mg-seq-wrong");
                }
                btn.set_sensitive(interactive);
            }
        })
    };
    sync_ui(&state.borrow());

    let handle_press: Rc<dyn Fn(usize)> = {
        let st = Rc::clone(&state);
        let sync_ui = Rc::clone(&sync_ui);
        Rc::new(move |pad_idx: usize| {
            let sound = {
                let mut s = st.borrow_mut();
                if s.press_pad(pad_idx).is_some() {
                    sync_ui(&s);
                    s.take_pending_sound()
                } else {
                    None
                }
            };
            if let Some(sfx) = sound {
                play_sound_async(sfx);
            }
        })
    };

    for (idx, btn) in buttons.iter().enumerate() {
        let press = Rc::clone(&handle_press);
        btn.connect_clicked(move |_| press(idx));
    }

    let stage_card = gtk4::Box::builder()
        .orientation(gtk4::Orientation::Vertical)
        .spacing(10)
        .build();
    stage_card.add_css_class("mg-stage-card");
    stage_card.append(&hud);
    stage_card.append(&grid);
    stage_card.append(&hint_lbl);

    let root = gtk4::Box::builder()
        .orientation(gtk4::Orientation::Vertical)
        .spacing(12)
        .build();
    root.append(&stage_card);

    // Keyboard 1–4 support
    {
        let key_ctrl = gtk4::EventControllerKey::new();
        let press = Rc::clone(&handle_press);
        key_ctrl.connect_key_pressed(move |_, key, _, _| {
            let pad = match key {
                gtk4::gdk::Key::_1 | gtk4::gdk::Key::KP_1 => Some(0),
                gtk4::gdk::Key::_2 | gtk4::gdk::Key::KP_2 => Some(1),
                gtk4::gdk::Key::_3 | gtk4::gdk::Key::KP_3 => Some(2),
                gtk4::gdk::Key::_4 | gtk4::gdk::Key::KP_4 => Some(3),
                _ => None,
            };
            if let Some(idx) = pad {
                press(idx);
                glib::Propagation::Stop
            } else {
                glib::Propagation::Proceed
            }
        });
        root.add_controller(key_ctrl);
    }

    {
        let st = Rc::clone(&state);
        let sync_ui = Rc::clone(&sync_ui);
        let cancelled = Rc::clone(&cancelled);
        let on_finish = Rc::clone(&on_finish);
        glib::timeout_add_local(Duration::from_millis(25), move || {
            if cancelled.get() {
                return glib::ControlFlow::Break;
            }
            let (sound, done_score) = {
                let mut s = st.borrow_mut();
                s.tick(0.025);
                sync_ui(&s);
                let sfx = s.take_pending_sound();
                let score = s.is_finished().then(|| s.final_score());
                (sfx, score)
            };
            if let Some(sfx) = sound {
                play_sound_async(sfx);
            }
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
