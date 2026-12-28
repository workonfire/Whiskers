use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::mpsc::{self, TryRecvError};
use std::time::Duration;

use gtk4::{gio, glib};
use libadwaita as adw;
use whiskers_core::{Language, TextKey, tr};

use super::core::{
    APP_VERSION, UpdateCheckResult, UpdateCheckStatus, UpdateInfo, check_for_updates,
};
use super::dialog::{UpdateDialog, show_update_status_dialog};
use super::settings::{UpdateSettings, load_update_settings, save_update_settings};
use super::utils::{cleanup_temp_updates, is_windows_updater_supported};

type CheckStateListener = Rc<dyn Fn(bool)>;

struct UpdateControllerInner {
    supported: bool,
    lang: Cell<Language>,
    settings: RefCell<UpdateSettings>,
    available_update: RefCell<Option<UpdateInfo>>,
    active_dialog: RefCell<Option<UpdateDialog>>,
    parent_window: RefCell<Option<adw::ApplicationWindow>>,
    on_install_started: RefCell<Option<Rc<dyn Fn()>>>,
    check_in_progress: Cell<bool>,
    startup_timer: RefCell<Option<glib::SourceId>>,
    check_action: RefCell<Option<gio::SimpleAction>>,
    check_state_listeners: RefCell<Vec<CheckStateListener>>,
    banner: adw::Banner,
}

#[derive(Clone)]
pub(crate) struct UpdateController {
    inner: Rc<UpdateControllerInner>,
}

impl UpdateController {
    pub(crate) fn new(initial_lang: Language) -> Self {
        let supported = is_windows_updater_supported();
        let settings = if supported {
            load_update_settings()
        } else {
            UpdateSettings::default()
        };

        let banner = adw::Banner::builder()
            .button_label(tr(initial_lang, TextKey::ActionUpdate))
            .revealed(false)
            .build();

        let controller = Self {
            inner: Rc::new(UpdateControllerInner {
                supported,
                lang: Cell::new(initial_lang),
                settings: RefCell::new(settings),
                available_update: RefCell::new(None),
                active_dialog: RefCell::new(None),
                parent_window: RefCell::new(None),
                on_install_started: RefCell::new(None),
                check_in_progress: Cell::new(false),
                startup_timer: RefCell::new(None),
                check_action: RefCell::new(None),
                check_state_listeners: RefCell::new(Vec::new()),
                banner,
            }),
        };

        {
            let ctrl = controller.clone();
            controller.inner.banner.connect_button_clicked(move |_| {
                ctrl.open_update_dialog();
            });
        }

        controller
    }

    pub(crate) fn supported(&self) -> bool {
        self.inner.supported
    }

    pub(crate) fn banner(&self) -> &adw::Banner {
        &self.inner.banner
    }

    pub(crate) fn bind_window(
        &self,
        window: &adw::ApplicationWindow,
        on_install_started: Rc<dyn Fn()>,
    ) {
        *self.inner.parent_window.borrow_mut() = Some(window.clone());
        *self.inner.on_install_started.borrow_mut() = Some(on_install_started);
    }

    pub(crate) fn bind_check_action(&self, action: &gio::SimpleAction) {
        action.set_enabled(!self.inner.check_in_progress.get());
        *self.inner.check_action.borrow_mut() = Some(action.clone());
    }

    pub(crate) fn on_check_state_changed(&self, cb: CheckStateListener) {
        cb(self.inner.check_in_progress.get());
        self.inner.check_state_listeners.borrow_mut().push(cb);
    }

    pub(crate) fn auto_check_enabled(&self) -> bool {
        self.inner.supported && self.inner.settings.borrow().auto_check_updates
    }

    pub(crate) fn set_auto_check(&self, enabled: bool) {
        if !self.inner.supported {
            return;
        }
        let mut settings = self.inner.settings.borrow_mut();
        if settings.auto_check_updates == enabled {
            return;
        }
        settings.auto_check_updates = enabled;
        save_update_settings(&settings);
    }

    pub(crate) fn sync_language(&self, lang: Language) {
        self.inner.lang.set(lang);
        self.inner
            .banner
            .set_button_label(Some(tr(lang, TextKey::ActionUpdate)));
        if let Some(update) = self.inner.available_update.borrow().as_ref() {
            let title = tr(lang, TextKey::UpdateBannerTitle).replace("{version}", &update.version);
            self.inner.banner.set_title(&title);
        }
    }

    pub(crate) fn start(&self) {
        if !self.inner.supported {
            return;
        }
        std::thread::spawn(|| cleanup_temp_updates(None));

        if self.auto_check_enabled() {
            let ctrl = self.clone();
            let source_id = glib::timeout_add_seconds_local_once(2, move || {
                *ctrl.inner.startup_timer.borrow_mut() = None;
                ctrl.check_for_updates(false);
            });
            *self.inner.startup_timer.borrow_mut() = Some(source_id);
        }
    }

    pub(crate) fn shutdown(&self) {
        if let Some(source_id) = self.inner.startup_timer.borrow_mut().take() {
            source_id.remove();
        }
        if let Some(dialog) = self.inner.active_dialog.borrow_mut().take() {
            dialog.close();
        }
    }

    pub(crate) fn check_for_updates(&self, manual: bool) {
        if !self.inner.supported || self.inner.check_in_progress.get() {
            return;
        }
        self.set_check_in_progress(true);

        let (tx, rx) = mpsc::channel::<UpdateCheckResult>();
        std::thread::spawn(move || {
            let result = check_for_updates(APP_VERSION);
            let _ = tx.send(result);
        });

        let ctrl = self.clone();
        glib::timeout_add_local(Duration::from_millis(25), move || match rx.try_recv() {
            Ok(result) => {
                ctrl.on_check_finished(result, manual);
                glib::ControlFlow::Break
            }
            Err(TryRecvError::Empty) => glib::ControlFlow::Continue,
            Err(TryRecvError::Disconnected) => {
                ctrl.set_check_in_progress(false);
                glib::ControlFlow::Break
            }
        });
    }

    fn set_check_in_progress(&self, in_progress: bool) {
        self.inner.check_in_progress.set(in_progress);
        if let Some(action) = self.inner.check_action.borrow().as_ref() {
            action.set_enabled(!in_progress);
        }
        for listener in self.inner.check_state_listeners.borrow().iter() {
            listener(in_progress);
        }
    }

    fn sync_banner_visibility(&self) {
        let should_reveal = self.inner.supported
            && self.inner.available_update.borrow().as_ref().is_some_and(|u| {
                self.inner.settings.borrow().skipped_version.as_deref() != Some(u.version.as_str())
            });
        self.inner.banner.set_revealed(should_reveal);
    }

    fn on_check_finished(&self, result: UpdateCheckResult, manual: bool) {
        self.set_check_in_progress(false);
        let lang = self.inner.lang.get();

        match result.status {
            UpdateCheckStatus::UpdateAvailable(update) => {
                let version = update.version.clone();
                let title = tr(lang, TextKey::UpdateBannerTitle).replace("{version}", &version);
                self.inner.banner.set_title(&title);
                *self.inner.available_update.borrow_mut() = Some(update);

                if manual {
                    let mut settings = self.inner.settings.borrow_mut();
                    if settings.skipped_version.as_deref() == Some(version.as_str()) {
                        settings.skipped_version = None;
                        save_update_settings(&settings);
                    }
                }
                self.sync_banner_visibility();
                if manual {
                    self.open_update_dialog();
                }
            }
            UpdateCheckStatus::UpToDate => {
                if manual && let Some(parent) = self.inner.parent_window.borrow().as_ref() {
                    let body = tr(lang, TextKey::UpdateNoneBody)
                        .replace("{version}", &result.current_version);
                    show_update_status_dialog(
                        parent,
                        lang,
                        tr(lang, TextKey::UpdateNoneHeading),
                        &body,
                    );
                }
            }
            UpdateCheckStatus::Error(err) => {
                if manual && let Some(parent) = self.inner.parent_window.borrow().as_ref() {
                    let msg = err.localized(lang);
                    let body = if msg.is_empty() {
                        tr(lang, TextKey::UpdateCheckFailedFallback).to_string()
                    } else {
                        msg
                    };
                    show_update_status_dialog(
                        parent,
                        lang,
                        tr(lang, TextKey::UpdateCheckFailedHeading),
                        &body,
                    );
                }
            }
        }
    }

    pub(crate) fn open_update_dialog(&self) {
        if self.inner.active_dialog.borrow().is_some() {
            return;
        }
        let Some(update) = self.inner.available_update.borrow().clone() else {
            return;
        };
        let Some(parent) = self.inner.parent_window.borrow().clone() else {
            return;
        };
        let lang = self.inner.lang.get();

        let on_skip: Rc<dyn Fn(String)> = {
            let ctrl = self.clone();
            Rc::new(move |version: String| {
                {
                    let mut settings = ctrl.inner.settings.borrow_mut();
                    settings.skipped_version = Some(version);
                    save_update_settings(&settings);
                }
                ctrl.sync_banner_visibility();
            })
        };

        let on_install_started: Rc<dyn Fn()> = {
            let ctrl = self.clone();
            Rc::new(move || {
                if let Some(cb) = ctrl.inner.on_install_started.borrow().as_ref() {
                    cb();
                }
            })
        };

        let on_closed: Rc<dyn Fn()> = {
            let ctrl = self.clone();
            Rc::new(move || {
                *ctrl.inner.active_dialog.borrow_mut() = None;
            })
        };

        let dialog = UpdateDialog::present(
            &parent,
            lang,
            APP_VERSION,
            update,
            on_skip,
            on_install_started,
            on_closed,
        );
        *self.inner.active_dialog.borrow_mut() = Some(dialog);
    }
}
