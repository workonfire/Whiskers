use std::cell::Cell;
use std::rc::Rc;

use gtk4::glib;
use gtk4::prelude::*;
use libadwaita as adw;
use libadwaita::prelude::*;
use whiskers_core::{Language, PomodoroPhase, TextKey, tr};
use whiskers_ipc::{IpcRequest, PetSnapshot};

#[derive(Clone)]
pub(crate) struct FocusTab {
    pub(crate) root: gtk4::ScrolledWindow,
    hero_group: adw::PreferencesGroup,
    cfg_group: adw::PreferencesGroup,
    timer_label: gtk4::Label,
    phase_label: gtk4::Label,
    primary_btn: gtk4::Button,
    reset_btn: gtk4::Button,
    work_spin: adw::SpinRow,
    break_spin: adw::SpinRow,
    sessions_row: adw::ActionRow,
    last_lang: Rc<Cell<Language>>,
    last_phase: Rc<Cell<PomodoroPhase>>,
}

impl FocusTab {
    pub(crate) fn build(initial_lang: Language, on_changed: Rc<dyn Fn()>) -> Self {
        let last_phase = Rc::new(Cell::new(PomodoroPhase::Idle));

        let timer_label = gtk4::Label::builder().label("25:00").margin_top(12).build();
        timer_label.add_css_class("title-1");

        let phase_label = gtk4::Label::builder()
            .label(tr(initial_lang, TextKey::PomodoroPhaseIdle))
            .wrap(true)
            .justify(gtk4::Justification::Center)
            .build();
        phase_label.add_css_class("dim-label");

        let primary_btn = gtk4::Button::with_label(tr(initial_lang, TextKey::ActionFocusStart));
        primary_btn.add_css_class("suggested-action");
        primary_btn.add_css_class("pill");

        let reset_btn = gtk4::Button::with_label(tr(initial_lang, TextKey::ActionFocusReset));
        reset_btn.add_css_class("pill");

        let btn_box = gtk4::Box::builder()
            .orientation(gtk4::Orientation::Horizontal)
            .spacing(12)
            .halign(gtk4::Align::Center)
            .margin_top(8)
            .margin_bottom(8)
            .build();
        btn_box.append(&primary_btn);
        btn_box.append(&reset_btn);

        let hero_box = gtk4::Box::builder()
            .orientation(gtk4::Orientation::Vertical)
            .spacing(10)
            .halign(gtk4::Align::Center)
            .build();
        hero_box.append(&timer_label);
        hero_box.append(&phase_label);
        hero_box.append(&btn_box);

        let hero_group = adw::PreferencesGroup::builder()
            .title(glib::markup_escape_text(tr(
                initial_lang,
                TextKey::SectionPomodoro,
            )))
            .build();
        hero_group.add(&hero_box);

        let cfg_group = adw::PreferencesGroup::builder()
            .title(glib::markup_escape_text(tr(
                initial_lang,
                TextKey::SectionPomodoroConfig,
            )))
            .build();

        let work_spin = adw::SpinRow::with_range(1.0, 180.0, 1.0);
        work_spin.set_title(tr(initial_lang, TextKey::LabelWorkMinutes));
        work_spin.set_value(25.0);

        let break_spin = adw::SpinRow::with_range(1.0, 60.0, 1.0);
        break_spin.set_title(tr(initial_lang, TextKey::LabelBreakMinutes));
        break_spin.set_value(5.0);

        let sessions_row = adw::ActionRow::builder()
            .title(tr(initial_lang, TextKey::LabelCompletedSessions))
            .subtitle("0")
            .build();

        cfg_group.add(&work_spin);
        cfg_group.add(&break_spin);
        cfg_group.add(&sessions_row);

        let focus_box = gtk4::Box::builder()
            .orientation(gtk4::Orientation::Vertical)
            .spacing(18)
            .margin_top(16)
            .margin_bottom(24)
            .margin_start(16)
            .margin_end(16)
            .build();
        focus_box.append(&hero_group);
        focus_box.append(&cfg_group);

        let clamp = adw::Clamp::builder()
            .maximum_size(620)
            .child(&focus_box)
            .build();
        let root = gtk4::ScrolledWindow::builder()
            .hscrollbar_policy(gtk4::PolicyType::Never)
            .child(&clamp)
            .build();

        // --- Wire Pomodoro buttons ---
        {
            let phase = Rc::clone(&last_phase);
            let work_spin = work_spin.clone();
            let break_spin = break_spin.clone();
            let on_changed = Rc::clone(&on_changed);
            primary_btn.connect_clicked(move |_| {
                let req = match phase.get() {
                    PomodoroPhase::Idle => IpcRequest::StartPomodoro {
                        work_minutes: work_spin.value().round() as u32,
                        break_minutes: break_spin.value().round() as u32,
                    },
                    PomodoroPhase::Working | PomodoroPhase::Break => IpcRequest::PausePomodoro,
                    PomodoroPhase::Paused { .. } => IpcRequest::ResumePomodoro,
                };
                let _ = whiskers_ipc::send_request(&req);
                on_changed();
            });
        }
        {
            let on_changed = Rc::clone(&on_changed);
            reset_btn.connect_clicked(move |_| {
                let _ = whiskers_ipc::send_request(&IpcRequest::ResetPomodoro);
                on_changed();
            });
        }

        Self {
            root,
            hero_group,
            cfg_group,
            timer_label,
            phase_label,
            primary_btn,
            reset_btn,
            work_spin,
            break_spin,
            sessions_row,
            last_lang: Rc::new(Cell::new(initial_lang)),
            last_phase,
        }
    }

    pub(crate) fn sync(&self, lang: Language, snap: Option<&PetSnapshot>) {
        if self.last_lang.get() != lang {
            self.last_lang.set(lang);
            self.hero_group.set_title(&glib::markup_escape_text(tr(
                lang,
                TextKey::SectionPomodoro,
            )));
            self.cfg_group.set_title(&glib::markup_escape_text(tr(
                lang,
                TextKey::SectionPomodoroConfig,
            )));
            self.work_spin
                .set_title(tr(lang, TextKey::LabelWorkMinutes));
            self.break_spin
                .set_title(tr(lang, TextKey::LabelBreakMinutes));
            self.sessions_row
                .set_title(tr(lang, TextKey::LabelCompletedSessions));
            self.reset_btn
                .set_label(tr(lang, TextKey::ActionFocusReset));
        }

        if let Some(s) = snap {
            self.last_phase.set(s.pomodoro.phase);
            self.timer_label
                .set_label(&s.pomodoro.formatted_remaining());
            self.sessions_row
                .set_subtitle(&s.pomodoro.completed_sessions.to_string());
            match s.pomodoro.phase {
                PomodoroPhase::Idle => {
                    self.phase_label
                        .set_label(tr(lang, TextKey::PomodoroPhaseIdle));
                    self.primary_btn
                        .set_label(tr(lang, TextKey::ActionFocusStart));
                }
                PomodoroPhase::Working => {
                    self.phase_label
                        .set_label(tr(lang, TextKey::PomodoroPhaseWorking));
                    self.primary_btn
                        .set_label(tr(lang, TextKey::ActionFocusPause));
                }
                PomodoroPhase::Break => {
                    self.phase_label
                        .set_label(tr(lang, TextKey::PomodoroPhaseBreak));
                    self.primary_btn
                        .set_label(tr(lang, TextKey::ActionFocusPause));
                }
                PomodoroPhase::Paused { .. } => {
                    self.phase_label
                        .set_label(tr(lang, TextKey::PomodoroPhasePaused));
                    self.primary_btn
                        .set_label(tr(lang, TextKey::ActionFocusResume));
                }
            }
            self.primary_btn.set_sensitive(true);
            self.reset_btn.set_sensitive(true);
        } else {
            self.primary_btn.set_sensitive(false);
            self.reset_btn.set_sensitive(false);
        }
    }
}
