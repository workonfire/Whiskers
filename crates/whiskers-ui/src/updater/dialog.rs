use std::cell::{Cell, RefCell};
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, TryRecvError};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use gtk4::prelude::*;
use gtk4::{gio, glib};
use libadwaita as adw;
use libadwaita::prelude::*;
use whiskers_core::{Language, TextKey, tr};

use super::core::{UpdateError, UpdateInfo, download_installer, launch_installer};
use super::utils::format_size;

pub(crate) fn show_update_status_dialog(
    parent: &adw::ApplicationWindow,
    lang: Language,
    heading: &str,
    body: &str,
) {
    let dialog = adw::AlertDialog::new(Some(heading), Some(body));
    dialog.add_response("ok", tr(lang, TextKey::ActionOk));
    dialog.set_default_response(Some("ok"));
    dialog.set_close_response("ok");
    dialog.present(Some(parent));
}

type StatusSetter = Rc<dyn Fn(&str, bool)>;
type ProgressSlot = Arc<Mutex<Option<(u64, Option<u64>)>>>;

enum DownloadOutcome {
    Succeeded(PathBuf),
    Cancelled,
    Failed(UpdateError),
}

#[derive(Clone)]
pub(crate) struct UpdateDialog {
    dialog: adw::Dialog,
}

impl UpdateDialog {
    pub(crate) fn present(
        parent: &adw::ApplicationWindow,
        lang: Language,
        current_version: &str,
        update: UpdateInfo,
        on_skip_version: Rc<dyn Fn(String)>,
        on_install_started: Rc<dyn Fn()>,
        on_closed: Rc<dyn Fn()>,
    ) -> Self {
        let downloading = Rc::new(Cell::new(false));
        let closed = Rc::new(Cell::new(false));
        let status_is_error: Rc<Cell<Option<bool>>> = Rc::new(Cell::new(None));
        let cancel_flag = Arc::new(AtomicBool::new(false));

        let dialog = adw::Dialog::builder()
            .title(tr(lang, TextKey::UpdateDialogTitle))
            .content_width(480)
            .follows_content_size(true)
            .build();

        let header_bar = adw::HeaderBar::builder()
            .show_start_title_buttons(false)
            .show_end_title_buttons(true)
            .build();

        let content_box = gtk4::Box::builder()
            .orientation(gtk4::Orientation::Vertical)
            .spacing(16)
            .margin_top(16)
            .margin_bottom(20)
            .margin_start(20)
            .margin_end(20)
            .build();

        // --- Hero ---
        let hero_box = gtk4::Box::builder()
            .orientation(gtk4::Orientation::Horizontal)
            .spacing(14)
            .valign(gtk4::Align::Center)
            .build();

        let icon = gtk4::Image::builder()
            .icon_name("software-update-available-symbolic")
            .pixel_size(48)
            .valign(gtk4::Align::Center)
            .build();
        hero_box.append(&icon);

        let title_box = gtk4::Box::builder()
            .orientation(gtk4::Orientation::Vertical)
            .spacing(4)
            .hexpand(true)
            .valign(gtk4::Align::Center)
            .build();

        let heading = gtk4::Label::builder()
            .label(tr(lang, TextKey::UpdateAvailableHeading))
            .halign(gtk4::Align::Start)
            .build();
        heading.add_css_class("title-2");
        title_box.append(&heading);

        let subtitle_text = tr(lang, TextKey::UpdateAvailableSubtitle)
            .replace("{new_version}", &update.version)
            .replace("{current_version}", current_version);
        let subtitle = gtk4::Label::builder()
            .label(&subtitle_text)
            .halign(gtk4::Align::Start)
            .wrap(true)
            .xalign(0.0)
            .build();
        subtitle.add_css_class("dim-label");
        title_box.append(&subtitle);

        hero_box.append(&title_box);
        content_box.append(&hero_box);

        // --- Release Notes ---
        if !update.release_notes.is_empty() {
            let notes_label = gtk4::Label::builder()
                .label(tr(lang, TextKey::UpdateWhatsNew))
                .halign(gtk4::Align::Start)
                .build();
            notes_label.add_css_class("heading");
            content_box.append(&notes_label);

            let text_view = gtk4::TextView::builder()
                .editable(false)
                .cursor_visible(false)
                .wrap_mode(gtk4::WrapMode::WordChar)
                .top_margin(10)
                .bottom_margin(10)
                .left_margin(12)
                .right_margin(12)
                .build();
            text_view.buffer().set_text(&update.release_notes);

            let notes_scroll = gtk4::ScrolledWindow::builder()
                .hscrollbar_policy(gtk4::PolicyType::Never)
                .vscrollbar_policy(gtk4::PolicyType::Automatic)
                .min_content_height(100)
                .max_content_height(220)
                .propagate_natural_height(true)
                .child(&text_view)
                .build();
            notes_scroll.add_css_class("card");
            content_box.append(&notes_scroll);
        }

        // --- Portable / Manual Install Hint ---
        if !update.can_auto_install {
            let hint_label = gtk4::Label::builder()
                .label(tr(lang, TextKey::UpdateManualInstallHint))
                .halign(gtk4::Align::Start)
                .wrap(true)
                .xalign(0.0)
                .build();
            hint_label.add_css_class("dim-label");
            content_box.append(&hint_label);
        }

        // --- Download Progress & Status ---
        let progress_bar = gtk4::ProgressBar::builder()
            .show_text(true)
            .visible(false)
            .build();
        content_box.append(&progress_bar);

        let status_label = gtk4::Label::builder()
            .halign(gtk4::Align::Start)
            .wrap(true)
            .xalign(0.0)
            .visible(false)
            .build();
        content_box.append(&status_label);

        let set_status: StatusSetter = {
            let status_label = status_label.clone();
            let status_is_error = Rc::clone(&status_is_error);
            Rc::new(move |message: &str, is_error: bool| {
                if status_is_error.get() != Some(is_error) {
                    status_is_error.set(Some(is_error));
                    if is_error {
                        status_label.remove_css_class("dim-label");
                        status_label.add_css_class("error");
                    } else {
                        status_label.remove_css_class("error");
                        status_label.add_css_class("dim-label");
                    }
                }
                status_label.set_text(message);
                status_label.set_visible(!message.is_empty());
            })
        };

        // --- Action Buttons ---
        let actions_row = gtk4::Box::builder()
            .orientation(gtk4::Orientation::Horizontal)
            .spacing(8)
            .margin_top(4)
            .build();

        let skip_btn = gtk4::Button::builder()
            .label(tr(lang, TextKey::ActionSkipVersion))
            .build();
        skip_btn.add_css_class("flat");
        actions_row.append(&skip_btn);

        let spacer = gtk4::Box::builder().hexpand(true).build();
        actions_row.append(&spacer);

        let cancel_btn = gtk4::Button::builder()
            .label(tr(lang, TextKey::ActionLater))
            .build();
        actions_row.append(&cancel_btn);

        let primary_label = if update.can_auto_install {
            tr(lang, TextKey::ActionDownloadAndInstall)
        } else {
            tr(lang, TextKey::ActionOpenReleasePage)
        };
        let primary_btn = gtk4::Button::builder().label(primary_label).build();
        primary_btn.add_css_class("suggested-action");
        actions_row.append(&primary_btn);

        content_box.append(&actions_row);

        let toolbar_view = adw::ToolbarView::new();
        toolbar_view.add_top_bar(&header_bar);
        toolbar_view.set_content(Some(&content_box));
        dialog.set_child(Some(&toolbar_view));

        // --- Wire Skip Button ---
        {
            let downloading = Rc::clone(&downloading);
            let version = update.version.clone();
            let on_skip = Rc::clone(&on_skip_version);
            let dialog = dialog.clone();
            skip_btn.connect_clicked(move |_| {
                if downloading.get() {
                    return;
                }
                on_skip(version.clone());
                dialog.close();
            });
        }

        // --- Wire Later / Cancel Button ---
        {
            let downloading = Rc::clone(&downloading);
            let cancel_flag = Arc::clone(&cancel_flag);
            let set_status = Rc::clone(&set_status);
            let dialog = dialog.clone();
            cancel_btn.connect_clicked(move |btn| {
                if downloading.get() {
                    cancel_flag.store(true, Ordering::Relaxed);
                    btn.set_sensitive(false);
                    set_status(tr(lang, TextKey::UpdateCancelling), false);
                } else {
                    dialog.close();
                }
            });
        }

        // --- Wire Primary Button ---
        if update.can_auto_install {
            let downloading = Rc::clone(&downloading);
            let closed = Rc::clone(&closed);
            let cancel_flag = Arc::clone(&cancel_flag);
            let update_clone = update.clone();
            let skip_btn = skip_btn.clone();
            let cancel_btn = cancel_btn.clone();
            let progress_bar = progress_bar.clone();
            let set_status = Rc::clone(&set_status);
            let dialog = dialog.clone();
            let on_install_started = Rc::clone(&on_install_started);

            primary_btn.connect_clicked(move |primary_btn| {
                if downloading.get() {
                    return;
                }
                downloading.set(true);
                cancel_flag.store(false, Ordering::Relaxed);

                primary_btn.set_sensitive(false);
                skip_btn.set_sensitive(false);
                cancel_btn.set_label(tr(lang, TextKey::ActionCancel));
                cancel_btn.set_sensitive(true);
                progress_bar.set_fraction(0.0);
                progress_bar.set_text(Some("0%"));
                progress_bar.set_visible(true);
                set_status(tr(lang, TextKey::UpdateDownloading), false);

                let pending_progress: ProgressSlot = Arc::new(Mutex::new(None));
                let (tx, rx) = mpsc::channel::<DownloadOutcome>();

                let thread_update = update_clone.clone();
                let thread_cancel = Arc::clone(&cancel_flag);
                let thread_progress = Arc::clone(&pending_progress);

                std::thread::spawn(move || {
                    let mut on_progress = |downloaded: u64, total: Option<u64>| {
                        if let Ok(mut slot) = thread_progress.lock() {
                            *slot = Some((downloaded, total));
                        }
                    };
                    let outcome =
                        match download_installer(&thread_update, &mut on_progress, &thread_cancel) {
                            Ok(path) => DownloadOutcome::Succeeded(path),
                            Err(UpdateError::Cancelled) => DownloadOutcome::Cancelled,
                            Err(err) => DownloadOutcome::Failed(err),
                        };
                    let _ = tx.send(outcome);
                });

                let downloading = Rc::clone(&downloading);
                let closed = Rc::clone(&closed);
                let primary_btn = primary_btn.clone();
                let skip_btn = skip_btn.clone();
                let cancel_btn = cancel_btn.clone();
                let progress_bar = progress_bar.clone();
                let set_status = Rc::clone(&set_status);
                let dialog = dialog.clone();
                let on_install_started = Rc::clone(&on_install_started);

                glib::timeout_add_local(Duration::from_millis(30), move || {
                    if let Ok(mut slot) = pending_progress.lock()
                        && let Some((downloaded, total)) = slot.take()
                        && !closed.get()
                        && downloading.get()
                    {
                        if let Some(total) = total.filter(|&t| t > 0) {
                            let fraction = (downloaded as f64 / total as f64).min(1.0);
                            progress_bar.set_fraction(fraction);
                            progress_bar.set_text(Some(&format!("{}%", (fraction * 100.0) as u32)));
                            let msg = tr(lang, TextKey::UpdateDownloadingProgress)
                                .replace("{downloaded}", &format_size(downloaded))
                                .replace("{total}", &format_size(total));
                            set_status(&msg, false);
                        } else {
                            progress_bar.pulse();
                            progress_bar.set_text(Some(&format_size(downloaded)));
                            set_status(tr(lang, TextKey::UpdateDownloading), false);
                        }
                    }

                    match rx.try_recv() {
                        Ok(outcome) => {
                            downloading.set(false);
                            if closed.get() {
                                return glib::ControlFlow::Break;
                            }
                            match outcome {
                                DownloadOutcome::Cancelled => {
                                    progress_bar.set_visible(false);
                                    primary_btn.set_sensitive(true);
                                    skip_btn.set_sensitive(true);
                                    cancel_btn.set_label(tr(lang, TextKey::ActionLater));
                                    cancel_btn.set_sensitive(true);
                                    set_status(tr(lang, TextKey::UpdateDownloadCancelled), false);
                                }
                                DownloadOutcome::Failed(err) => {
                                    progress_bar.set_visible(false);
                                    primary_btn.set_sensitive(true);
                                    skip_btn.set_sensitive(true);
                                    cancel_btn.set_label(tr(lang, TextKey::ActionLater));
                                    cancel_btn.set_sensitive(true);
                                    set_status(&err.localized(lang), true);
                                }
                                DownloadOutcome::Succeeded(installer_path) => {
                                    progress_bar.set_fraction(1.0);
                                    progress_bar.set_text(Some("100%"));
                                    set_status(tr(lang, TextKey::UpdateStartingInstaller), false);
                                    match launch_installer(&installer_path) {
                                        Ok(()) => {
                                            dialog.close();
                                            on_install_started();
                                        }
                                        Err(err) => {
                                            progress_bar.set_visible(false);
                                            primary_btn.set_sensitive(true);
                                            skip_btn.set_sensitive(true);
                                            cancel_btn.set_label(tr(lang, TextKey::ActionLater));
                                            cancel_btn.set_sensitive(true);
                                            set_status(&err.localized(lang), true);
                                        }
                                    }
                                }
                            }
                            glib::ControlFlow::Break
                        }
                        Err(TryRecvError::Empty) => {
                            if closed.get() {
                                glib::ControlFlow::Break
                            } else {
                                glib::ControlFlow::Continue
                            }
                        }
                        Err(TryRecvError::Disconnected) => {
                            downloading.set(false);
                            glib::ControlFlow::Break
                        }
                    }
                });
            });
        } else {
            let release_url = update.release_url.clone();
            let parent_weak = parent.downgrade();
            let dialog = dialog.clone();
            primary_btn.connect_clicked(move |_| {
                let win = parent_weak
                    .upgrade()
                    .map(|w| w.upcast::<gtk4::Window>());
                gtk4::UriLauncher::new(&release_url).launch(
                    win.as_ref(),
                    gio::Cancellable::NONE,
                    |_| {},
                );
                dialog.close();
            });
        }

        // --- Handle Dialog Close ---
        {
            let closed = Rc::clone(&closed);
            let downloading = Rc::clone(&downloading);
            let cancel_flag = Arc::clone(&cancel_flag);
            let on_closed_slot: RefCell<Option<Rc<dyn Fn()>>> = RefCell::new(Some(on_closed));
            dialog.connect_closed(move |_| {
                closed.set(true);
                if downloading.get() {
                    cancel_flag.store(true, Ordering::Relaxed);
                }
                if let Some(cb) = on_closed_slot.borrow_mut().take() {
                    cb();
                }
            });
        }

        dialog.present(Some(parent));
        Self { dialog }
    }

    pub(crate) fn close(&self) {
        self.dialog.close();
    }
}
