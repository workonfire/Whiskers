use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::Duration;

use gtk4::glib;
use gtk4::prelude::*;
use whiskers_core::{
    CommandInputMode, CommandPromptSpec, CommandTypeParams, Language, LocalizedText,
};

use super::SimpleRng;

/// Pure headless state for the `command_type` mini-game template.
#[derive(Debug, Clone)]
pub struct CommandTypeState {
    pub mode: CommandInputMode,
    pub total_rounds: u32,
    pub current_round: u32,
    pub time_per_round_secs: f32,
    pub round_remaining_secs: f32,
    pub points: f32,
    prompts: Vec<CommandPromptSpec>,
    current_choices: Vec<String>,
    rng: SimpleRng,
}

impl CommandTypeState {
    pub fn new(params: &CommandTypeParams, seed: u64) -> Self {
        let mut prompts = if params.prompts.is_empty() {
            vec![CommandPromptSpec {
                prompt: LocalizedText::en_pl("Upgrade system", "Zaktualizuj system"),
                answer: "pacman -Syu".into(),
                distractors: vec!["pacman -Rns".into(), "pacman -Qs".into()],
            }]
        } else {
            params.prompts.clone()
        };
        let mut rng = SimpleRng::new(seed);
        // Fisher-Yates shuffle so each session draws a fresh subset of commands.
        for i in (1..prompts.len()).rev() {
            let j = rng.index(i + 1);
            prompts.swap(i, j);
        }
        let total_rounds = params.rounds.clamp(1, 12);
        let time_per_round_secs = params.time_per_round_secs.clamp(4.0, 45.0);
        let mut st = Self {
            mode: params.mode,
            total_rounds,
            current_round: 0,
            time_per_round_secs,
            round_remaining_secs: time_per_round_secs,
            points: 0.0,
            prompts,
            current_choices: Vec::new(),
            rng,
        };
        st.rebuild_choices();
        st
    }

    pub fn is_finished(&self) -> bool {
        self.current_round >= self.total_rounds
    }

    pub fn current_prompt(&self) -> Option<&CommandPromptSpec> {
        if self.is_finished() || self.prompts.is_empty() {
            return None;
        }
        Some(&self.prompts[(self.current_round as usize) % self.prompts.len()])
    }

    pub fn current_choices(&self) -> &[String] {
        &self.current_choices
    }

    fn rebuild_choices(&mut self) {
        self.current_choices.clear();
        let Some(p) = self.current_prompt().cloned() else {
            return;
        };
        let mut opts = vec![p.answer];
        for d in p.distractors {
            if !opts.contains(&d) {
                opts.push(d);
            }
        }
        // Fisher-Yates shuffle
        for i in (1..opts.len()).rev() {
            let j = self.rng.index(i + 1);
            opts.swap(i, j);
        }
        self.current_choices = opts;
    }

    pub fn tick(&mut self, dt: f32) -> bool {
        if self.is_finished() {
            return false;
        }
        self.round_remaining_secs = (self.round_remaining_secs - dt).max(0.0);
        if self.round_remaining_secs <= 0.0 {
            self.advance_round();
            return true;
        }
        false
    }

    /// Evaluates a typed command (`typed = true` gives 1.0 on match) or quick choice click (`0.85` in `TypeOrChoice`, `1.0` in `Choice`).
    pub fn submit_answer(&mut self, answer: &str, typed: bool) -> bool {
        let Some(p) = self.current_prompt() else {
            return false;
        };
        let correct = answer.trim() == p.answer.trim();
        if correct {
            let weight = if typed || self.mode == CommandInputMode::Choice {
                1.0
            } else {
                0.85
            };
            self.points += weight;
        }
        self.advance_round();
        correct
    }

    fn advance_round(&mut self) {
        self.current_round += 1;
        self.round_remaining_secs = self.time_per_round_secs;
        self.rebuild_choices();
    }

    pub fn final_score(&self) -> f32 {
        if self.total_rounds == 0 {
            return 1.0;
        }
        (self.points / self.total_rounds as f32).clamp(0.0, 1.0)
    }
}

/// Formats Pango markup highlighting matching prefix in green and mismatches in red.
pub(super) fn format_live_command_markup(typed: &str, target: &str) -> String {
    let mut matched = String::new();
    let mut wrong = String::new();
    let mut rest = String::new();

    let mut t_chars = target.chars();
    let mut diverged = false;
    for ch in typed.chars() {
        match t_chars.next() {
            Some(expected) if !diverged && ch == expected => matched.push(ch),
            _ => {
                diverged = true;
                wrong.push(ch);
            }
        }
    }
    for ch in t_chars {
        rest.push(ch);
    }

    let esc = |s: &str| glib::markup_escape_text(s);
    format!(
        "<span foreground=\"#57E389\">{}</span><span foreground=\"#F66151\">{}</span><span alpha=\"45%\">{}</span>",
        esc(&matched),
        esc(&wrong),
        esc(&rest),
    )
}

pub(super) fn build_command_type_view(
    params: &CommandTypeParams,
    lang: Language,
    cancelled: Rc<Cell<bool>>,
    on_finish: Rc<dyn Fn(f32)>,
) -> gtk4::Box {
    let seed = whiskers_core::unix_now() ^ 0xC0AD_0004;
    let state = Rc::new(RefCell::new(CommandTypeState::new(params, seed)));

    let hud = gtk4::Box::builder()
        .orientation(gtk4::Orientation::Horizontal)
        .spacing(8)
        .build();
    let round_lbl = gtk4::Label::builder().xalign(0.0).hexpand(true).build();
    round_lbl.add_css_class("heading");
    let timer_lbl = gtk4::Label::builder().xalign(1.0).build();
    timer_lbl.add_css_class("mg-hud-pill");
    timer_lbl.add_css_class("numeric");
    hud.append(&round_lbl);
    hud.append(&timer_lbl);

    let time_bar = gtk4::ProgressBar::new();
    time_bar.set_fraction(1.0);

    let prompt_lbl = gtk4::Label::builder()
        .xalign(0.0)
        .wrap(true)
        .build();
    prompt_lbl.add_css_class("title-3");

    let preview_lbl = gtk4::Label::builder()
        .xalign(0.0)
        .use_markup(true)
        .build();
    preview_lbl.add_css_class("mg-cmd-preview");

    let entry = gtk4::Entry::builder()
        .placeholder_text(match lang {
            Language::Pl => "Wpisz komendę i naciśnij Enter…",
            Language::En => "Type command and press Enter…",
        })
        .build();
    entry.add_css_class("mg-cmd-entry");

    let choices_box = gtk4::Box::builder()
        .orientation(gtk4::Orientation::Vertical)
        .spacing(6)
        .build();

    let mode = state.borrow().mode;
    let show_entry = matches!(mode, CommandInputMode::Type | CommandInputMode::TypeOrChoice);
    let show_choices = matches!(mode, CommandInputMode::Choice | CommandInputMode::TypeOrChoice);
    preview_lbl.set_visible(show_entry);
    entry.set_visible(show_entry);
    choices_box.set_visible(show_choices);

    let stage_card = gtk4::Box::builder()
        .orientation(gtk4::Orientation::Vertical)
        .spacing(10)
        .build();
    stage_card.add_css_class("mg-stage-card");
    stage_card.append(&hud);
    stage_card.append(&time_bar);
    stage_card.append(&prompt_lbl);
    if show_entry {
        stage_card.append(&preview_lbl);
        stage_card.append(&entry);
    }
    if show_choices {
        stage_card.append(&choices_box);
    }

    let root = gtk4::Box::builder()
        .orientation(gtk4::Orientation::Vertical)
        .spacing(12)
        .build();
    root.append(&stage_card);

    let finished_notified = Rc::new(Cell::new(false));
    let refresh_round: Rc<RefCell<Option<Rc<dyn Fn()>>>> = Rc::new(RefCell::new(None));

    let do_refresh: Rc<dyn Fn()> = {
        let st = Rc::clone(&state);
        let round_lbl = round_lbl.clone();
        let timer_lbl = timer_lbl.clone();
        let time_bar = time_bar.clone();
        let prompt_lbl = prompt_lbl.clone();
        let preview_lbl = preview_lbl.clone();
        let entry = entry.clone();
        let choices_box = choices_box.clone();
        let on_finish = Rc::clone(&on_finish);
        let finished_notified = Rc::clone(&finished_notified);
        let refresh_slot = Rc::clone(&refresh_round);

        Rc::new(move || {
            let (finished, final_score, shown_round, total_rounds, rem, max_t, prompt_txt, answer, choices) = {
                let s = st.borrow();
                if s.is_finished() {
                    (
                        true,
                        s.final_score(),
                        s.total_rounds,
                        s.total_rounds,
                        0.0,
                        s.time_per_round_secs,
                        String::new(),
                        String::new(),
                        Vec::new(),
                    )
                } else {
                    let p = s.current_prompt().unwrap();
                    (
                        false,
                        0.0,
                        s.current_round + 1,
                        s.total_rounds,
                        s.round_remaining_secs,
                        s.time_per_round_secs,
                        p.prompt.resolve(lang).to_string(),
                        p.answer.clone(),
                        s.current_choices().to_vec(),
                    )
                }
            };

            if finished {
                if !finished_notified.replace(true) {
                    on_finish(final_score);
                }
                return;
            }

            let r_txt = match lang {
                Language::Pl => format!("Runda {shown_round} / {total_rounds}"),
                Language::En => format!("Round {shown_round} / {total_rounds}"),
            };
            round_lbl.set_label(&r_txt);
            timer_lbl.set_label(&format!("⏱ {:.1}s", rem));
            time_bar.set_fraction((rem / max_t).clamp(0.0, 1.0) as f64);
            prompt_lbl.set_label(&prompt_txt);

            if show_entry {
                entry.set_text("");
                preview_lbl.set_markup(&format_live_command_markup("", &answer));
                entry.grab_focus();
            }

            if show_choices {
                while let Some(child) = choices_box.first_child() {
                    choices_box.remove(&child);
                }
                for opt in choices {
                    let btn = gtk4::Button::with_label(&opt);
                    let st_c = Rc::clone(&st);
                    let refresh_c = Rc::clone(&refresh_slot);
                    let ans = opt.clone();
                    btn.connect_clicked(move |_| {
                        st_c.borrow_mut().submit_answer(&ans, false);
                        if let Some(cb) = refresh_c.borrow().as_ref() {
                            cb();
                        }
                    });
                    choices_box.append(&btn);
                }
            }
        })
    };
    *refresh_round.borrow_mut() = Some(Rc::clone(&do_refresh));
    do_refresh();

    if show_entry {
        {
            let st = Rc::clone(&state);
            let preview_lbl = preview_lbl.clone();
            entry.connect_changed(move |e| {
                let s = st.borrow();
                if let Some(p) = s.current_prompt() {
                    preview_lbl.set_markup(&format_live_command_markup(&e.text(), &p.answer));
                }
            });
        }
        {
            let st = Rc::clone(&state);
            let do_refresh = Rc::clone(&do_refresh);
            entry.connect_activate(move |e| {
                let typed = e.text().to_string();
                if !typed.trim().is_empty() {
                    st.borrow_mut().submit_answer(&typed, true);
                    do_refresh();
                }
            });
        }
    }

    {
        let st = Rc::clone(&state);
        let timer_lbl = timer_lbl.clone();
        let time_bar = time_bar.clone();
        let do_refresh = Rc::clone(&do_refresh);
        let cancelled = Rc::clone(&cancelled);
        glib::timeout_add_local(Duration::from_millis(50), move || {
            if cancelled.get() {
                return glib::ControlFlow::Break;
            }
            let (advanced, finished, rem, max_t) = {
                let mut s = st.borrow_mut();
                let adv = s.tick(0.05);
                (
                    adv,
                    s.is_finished(),
                    s.round_remaining_secs,
                    s.time_per_round_secs,
                )
            };
            if advanced {
                do_refresh();
            } else {
                timer_lbl.set_label(&format!("⏱ {:.1}s", rem));
                time_bar.set_fraction((rem / max_t).clamp(0.0, 1.0) as f64);
            }
            if finished {
                glib::ControlFlow::Break
            } else {
                glib::ControlFlow::Continue
            }
        });
    }

    root
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn command_type_scores_typed_choice_and_timeout_rounds() {
        let params = CommandTypeParams {
            mode: CommandInputMode::TypeOrChoice,
            rounds: 3,
            time_per_round_secs: 8.0,
            prompts: vec![
                CommandPromptSpec {
                    prompt: LocalizedText::plain("Update"),
                    answer: "pacman -Syu".into(),
                    distractors: vec!["pacman -Rns".into()],
                },
                CommandPromptSpec {
                    prompt: LocalizedText::plain("Clean"),
                    answer: "paccache -r".into(),
                    distractors: vec!["rm -rf".into()],
                },
            ],
        };
        let mut st = CommandTypeState::new(&params, 123);
        // Round 1: typed exact match -> +1.0
        let ans1 = st.current_prompt().unwrap().answer.clone();
        assert!(st.submit_answer(&format!("  {ans1} "), true));
        // Round 2: choice click match -> +0.85
        let ans2 = st.current_prompt().unwrap().answer.clone();
        assert!(st.submit_answer(&ans2, false));
        // Round 3: timeout -> +0.0
        assert!(st.tick(8.5));
        assert!(st.is_finished());
        assert!((st.final_score() - (1.85 / 3.0)).abs() < 1e-4);
    }
}
