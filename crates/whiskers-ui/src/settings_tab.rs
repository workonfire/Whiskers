use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::Duration;

use gtk4::glib;
use gtk4::prelude::*;
use libadwaita as adw;
use libadwaita::prelude::*;
use whiskers_core::{
    BASE_RENDER_SCALE, Language, LanguagePreference, MAX_PET_SCALE, MIN_PET_SCALE, PetSettings,
    TextKey, system_language, tr,
};
use whiskers_ipc::{IpcRequest, PetSnapshot};
#[cfg(any(target_os = "linux", test))]
use whiskers_platform::BackendKind;
use whiskers_platform::is_gnome_wayland_session;

use crate::about::AboutSection;
use crate::updater::UpdateController;

const DEFAULT_BASE_PX: f32 = 160.0 * BASE_RENDER_SCALE;
const SCALE_MARKS: [f64; 6] = [0.5, 1.0, 1.5, 2.0, 3.0, 4.0];

#[derive(Clone)]
pub(crate) struct SettingsTab {
    pub(crate) root: gtk4::ScrolledWindow,
    appearance_group: adw::PreferencesGroup,
    behavior_group: adw::PreferencesGroup,
    system_group: adw::PreferencesGroup,
    updates_group: adw::PreferencesGroup,
    gnome_group: adw::PreferencesGroup,
    about_section: AboutSection,
    lang_row: adw::ComboRow,
    scale_row: adw::ActionRow,
    scale_adj: gtk4::Adjustment,
    speed_row: adw::ActionRow,
    opacity_row: adw::ActionRow,
    sit_windows_row: adw::SwitchRow,
    muted_row: adw::SwitchRow,
    volume_row: adw::ActionRow,
    monitor_row: adw::ComboRow,
    auto_hide_fs_row: adw::SwitchRow,
    auto_check_updates_row: adw::SwitchRow,
    check_updates_row: adw::ActionRow,
    check_updates_btn: gtk4::Button,
    gnome_status_row: adw::ActionRow,
    gnome_install_btn: gtk4::Button,
    base_px_size: Rc<Cell<(f32, f32)>>,
    lang_labels: Rc<RefCell<Vec<String>>>,
    monitor_ids: Rc<RefCell<Vec<Option<String>>>>,
    monitor_labels: Rc<RefCell<Vec<String>>>,
    syncing: Rc<Cell<bool>>,
    #[cfg_attr(not(target_os = "linux"), allow(dead_code))]
    gnome_wayland_session: bool,
}

impl SettingsTab {
    pub(crate) fn build(
        initial_lang: Language,
        settings_state: Rc<RefCell<PetSettings>>,
        #[cfg_attr(not(target_os = "linux"), allow(unused_variables))]
        toast_overlay: adw::ToastOverlay,
        on_changed: Rc<dyn Fn()>,
        updater: UpdateController,
    ) -> Self {
        let initial_settings = settings_state.borrow().clone();
        let base_px_size = Rc::new(Cell::new((DEFAULT_BASE_PX, DEFAULT_BASE_PX)));
        let pending_scale_push = Rc::new(Cell::new(false));
        let monitor_ids: Rc<RefCell<Vec<Option<String>>>> = Rc::new(RefCell::new(vec![None]));
        let monitor_labels: Rc<RefCell<Vec<String>>> = Rc::new(RefCell::new(Vec::new()));
        let syncing = Rc::new(Cell::new(false));

        // --- Appearance ---
        let appearance_group = adw::PreferencesGroup::builder()
            .title(glib::markup_escape_text(tr(
                initial_lang,
                TextKey::SectionAppearance,
            )))
            .build();

        let initial_lang_labels = build_language_labels(initial_lang, system_language());
        let lang_labels = Rc::new(RefCell::new(initial_lang_labels.clone()));
        let lang_refs: Vec<&str> = initial_lang_labels.iter().map(String::as_str).collect();
        let lang_model = gtk4::StringList::new(&lang_refs);
        let lang_row = adw::ComboRow::builder()
            .title(tr(initial_lang, TextKey::LabelLanguage))
            .subtitle(tr(initial_lang, TextKey::LabelLanguageSubtitle))
            .model(&lang_model)
            .selected(language_pref_to_index(initial_settings.language))
            .build();

        let (scale_row, scale_adj) = build_pet_scale_row(
            tr(initial_lang, TextKey::LabelScale),
            initial_settings.scale,
            base_px_size.get(),
        );
        let (speed_row, speed_scale) = build_slider_row(
            tr(initial_lang, TextKey::LabelMoveSpeed),
            0.3,
            2.0,
            0.1,
            initial_settings.move_speed as f64,
        );
        let (opacity_row, opacity_scale) = build_slider_row(
            tr(initial_lang, TextKey::LabelOpacity),
            0.3,
            1.0,
            0.05,
            initial_settings.opacity as f64,
        );

        appearance_group.add(&lang_row);
        appearance_group.add(&scale_row);
        appearance_group.add(&speed_row);
        appearance_group.add(&opacity_row);

        // --- Behavior ---
        let behavior_group = adw::PreferencesGroup::builder()
            .title(glib::markup_escape_text(tr(
                initial_lang,
                TextKey::SectionBehavior,
            )))
            .build();
        let sit_windows_row = adw::SwitchRow::builder()
            .title(tr(initial_lang, TextKey::LabelSitOnWindows))
            .subtitle(tr(initial_lang, TextKey::LabelSitOnWindowsSubtitle))
            .active(initial_settings.sit_on_windows)
            .build();
        let muted_row = adw::SwitchRow::builder()
            .title(tr(initial_lang, TextKey::LabelMuted))
            .active(initial_settings.muted)
            .build();
        let (volume_row, volume_scale) = build_slider_row(
            tr(initial_lang, TextKey::LabelVolume),
            0.0,
            1.0,
            0.05,
            initial_settings.volume as f64,
        );

        behavior_group.add(&sit_windows_row);
        behavior_group.add(&muted_row);
        behavior_group.add(&volume_row);

        // --- System ---
        let system_group = adw::PreferencesGroup::builder()
            .title(glib::markup_escape_text(tr(
                initial_lang,
                TextKey::SectionSystem,
            )))
            .build();
        let initial_monitor_model =
            gtk4::StringList::new(&[tr(initial_lang, TextKey::MonitorPrimaryAuto)]);
        let monitor_row = adw::ComboRow::builder()
            .title(tr(initial_lang, TextKey::LabelMonitor))
            .subtitle(tr(initial_lang, TextKey::LabelMonitorSubtitle))
            .model(&initial_monitor_model)
            .selected(0)
            .build();
        let auto_hide_fs_row = adw::SwitchRow::builder()
            .title(tr(initial_lang, TextKey::LabelAutoHideFullscreen))
            .subtitle(tr(initial_lang, TextKey::LabelAutoHideFullscreenSubtitle))
            .active(initial_settings.auto_hide_fullscreen)
            .build();
        system_group.add(&monitor_row);
        system_group.add(&auto_hide_fs_row);

        // --- Updates (Windows only) ---
        let updates_group = adw::PreferencesGroup::builder()
            .title(glib::markup_escape_text(tr(
                initial_lang,
                TextKey::SectionUpdates,
            )))
            .visible(updater.supported())
            .build();
        let auto_check_updates_row = adw::SwitchRow::builder()
            .title(tr(initial_lang, TextKey::LabelAutoCheckUpdates))
            .subtitle(tr(initial_lang, TextKey::LabelAutoCheckUpdatesSubtitle))
            .active(updater.auto_check_enabled())
            .build();
        let check_updates_row = adw::ActionRow::builder()
            .title(tr(initial_lang, TextKey::ActionCheckForUpdates))
            .build();
        let check_updates_btn = gtk4::Button::builder()
            .label(tr(initial_lang, TextKey::ActionCheckForUpdates))
            .valign(gtk4::Align::Center)
            .build();
        check_updates_row.add_suffix(&check_updates_btn);
        updates_group.add(&auto_check_updates_row);
        updates_group.add(&check_updates_row);

        if updater.supported() {
            {
                let updater = updater.clone();
                auto_check_updates_row.connect_active_notify(move |row| {
                    updater.set_auto_check(row.is_active());
                });
            }
            {
                let updater = updater.clone();
                check_updates_btn.connect_clicked(move |_| {
                    updater.check_for_updates(true);
                });
            }
            {
                let check_updates_btn = check_updates_btn.clone();
                updater.on_check_state_changed(Rc::new(move |in_progress| {
                    check_updates_btn.set_sensitive(!in_progress);
                }));
            }
        }

        // --- GNOME Wayland Helper ---
        let gnome_wayland_session = is_gnome_wayland_session();

        let gnome_group = adw::PreferencesGroup::builder()
            .title(glib::markup_escape_text(tr(
                initial_lang,
                TextKey::SectionGnomeHelper,
            )))
            .visible(gnome_wayland_session)
            .build();
        let gnome_status_row = adw::ActionRow::builder()
            .title(tr(initial_lang, TextKey::LabelGnomeStatus))
            .subtitle("—")
            .build();
        let gnome_install_btn = gtk4::Button::builder()
            .label(tr(initial_lang, TextKey::ActionInstallGnomeHelper))
            .valign(gtk4::Align::Center)
            .build();
        gnome_status_row.add_suffix(&gnome_install_btn);
        gnome_group.add(&gnome_status_row);

        let about_section = AboutSection::build(initial_lang, Rc::clone(&settings_state));

        let settings_box = gtk4::Box::builder()
            .orientation(gtk4::Orientation::Vertical)
            .spacing(18)
            .margin_top(16)
            .margin_bottom(24)
            .margin_start(16)
            .margin_end(16)
            .build();
        settings_box.append(&appearance_group);
        settings_box.append(&behavior_group);
        settings_box.append(&system_group);
        if updater.supported() {
            settings_box.append(&updates_group);
        }
        #[cfg(target_os = "linux")]
        settings_box.append(&gnome_group);
        settings_box.append(&about_section.group);

        let clamp = adw::Clamp::builder()
            .maximum_size(620)
            .child(&settings_box)
            .build();
        let root = gtk4::ScrolledWindow::builder()
            .hscrollbar_policy(gtk4::PolicyType::Never)
            .child(&clamp)
            .build();

        // --- Helper: push updated settings over IPC ---
        let push_settings: Rc<dyn Fn()> = {
            let settings_state = Rc::clone(&settings_state);
            let monitor_ids = Rc::clone(&monitor_ids);
            let syncing = Rc::clone(&syncing);
            let lang_row = lang_row.clone();
            let scale_adj = scale_adj.clone();
            let speed_scale = speed_scale.clone();
            let opacity_scale = opacity_scale.clone();
            let sit_windows_row = sit_windows_row.clone();
            let muted_row = muted_row.clone();
            let volume_scale = volume_scale.clone();
            let monitor_row = monitor_row.clone();
            let auto_hide_fs_row = auto_hide_fs_row.clone();

            Rc::new(move || {
                if syncing.get() {
                    return;
                }
                let new_lang = index_to_language_pref(lang_row.selected());
                let (character_id, skin_id, character_skins, character_names, prev_monitor) = {
                    let prev = settings_state.borrow();
                    (
                        prev.character_id.clone(),
                        prev.skin_id.clone(),
                        prev.character_skins.clone(),
                        prev.character_names.clone(),
                        prev.monitor.clone(),
                    )
                };
                let selected_monitor = {
                    let ids = monitor_ids.borrow();
                    ids.get(monitor_row.selected() as usize)
                        .cloned()
                        .unwrap_or(prev_monitor)
                };
                let updated = PetSettings {
                    language: new_lang,
                    scale: ((scale_adj.value() * 100.0).round() / 100.0) as f32,
                    move_speed: speed_scale.value() as f32,
                    opacity: opacity_scale.value() as f32,
                    volume: volume_scale.value() as f32,
                    muted: muted_row.is_active(),
                    auto_hide_fullscreen: auto_hide_fs_row.is_active(),
                    sit_on_windows: sit_windows_row.is_active(),
                    character_id,
                    skin_id,
                    character_skins,
                    character_names,
                    monitor: selected_monitor,
                }
                .sanitized();

                *settings_state.borrow_mut() = updated.clone();
                let _ = whiskers_ipc::send_request(&IpcRequest::UpdateSettings { settings: updated });
            })
        };

        // --- Wire Settings Controls ---
        {
            let push = Rc::clone(&push_settings);
            let on_changed = Rc::clone(&on_changed);
            let syncing = Rc::clone(&syncing);
            lang_row.connect_selected_notify(move |_| {
                if syncing.get() {
                    return;
                }
                push();
                on_changed();
            });
        }
        {
            let push = Rc::clone(&push_settings);
            let syncing = Rc::clone(&syncing);
            let pending_scale_push = Rc::clone(&pending_scale_push);
            let base_px_size = Rc::clone(&base_px_size);
            let scale_row = scale_row.clone();
            scale_adj.connect_value_changed(move |adj| {
                let val = ((adj.value() * 100.0).round() / 100.0) as f32;
                scale_row.set_subtitle(&format_scale_subtitle(val, base_px_size.get()));
                if syncing.get() {
                    return;
                }
                if !pending_scale_push.get() {
                    pending_scale_push.set(true);
                    let pending = Rc::clone(&pending_scale_push);
                    let push = Rc::clone(&push);
                    glib::timeout_add_local_once(Duration::from_millis(33), move || {
                        pending.set(false);
                        push();
                    });
                }
            });
        }
        {
            let push = Rc::clone(&push_settings);
            speed_scale.connect_value_changed(move |_| push());
        }
        {
            let push = Rc::clone(&push_settings);
            opacity_scale.connect_value_changed(move |_| push());
        }
        {
            let push = Rc::clone(&push_settings);
            sit_windows_row.connect_active_notify(move |_| push());
        }
        {
            let push = Rc::clone(&push_settings);
            muted_row.connect_active_notify(move |_| push());
        }
        {
            let push = Rc::clone(&push_settings);
            volume_scale.connect_value_changed(move |_| push());
        }
        {
            let push = Rc::clone(&push_settings);
            monitor_row.connect_selected_notify(move |_| push());
        }
        {
            let push = Rc::clone(&push_settings);
            auto_hide_fs_row.connect_active_notify(move |_| push());
        }

        // --- Wire GNOME Extension Install/Enable Button ---
        #[cfg(target_os = "linux")]
        {
            let toast_overlay = toast_overlay.clone();
            let settings_state = Rc::clone(&settings_state);
            let on_changed = Rc::clone(&on_changed);
            gnome_install_btn.connect_clicked(move |_| {
                use whiskers_platform::gnome_dbus::{
                    GnomeInstallOutcome, install_or_enable_gnome_extension,
                };
                let l = settings_state.borrow().resolved_language();
                match install_or_enable_gnome_extension() {
                    Ok(GnomeInstallOutcome::EnabledNow) => {
                        toast_overlay.add_toast(adw::Toast::new(tr(
                            l,
                            TextKey::GnomeInstallEnabledNow,
                        )));
                    }
                    Ok(GnomeInstallOutcome::InstalledNeedsRelogin) => {
                        toast_overlay.add_toast(adw::Toast::new(tr(
                            l,
                            TextKey::GnomeInstallNeedsRelogin,
                        )));
                    }
                    Err(err) => {
                        toast_overlay.add_toast(adw::Toast::new(&err.to_string()));
                    }
                }
                on_changed();
            });
        }

        Self {
            root,
            appearance_group,
            behavior_group,
            system_group,
            updates_group,
            gnome_group,
            about_section,
            lang_row,
            scale_row,
            scale_adj,
            speed_row,
            opacity_row,
            sit_windows_row,
            muted_row,
            volume_row,
            monitor_row,
            auto_hide_fs_row,
            auto_check_updates_row,
            check_updates_row,
            check_updates_btn,
            gnome_status_row,
            gnome_install_btn,
            base_px_size,
            lang_labels,
            monitor_ids,
            monitor_labels,
            syncing,
            gnome_wayland_session,
        }
    }

    pub(crate) fn sync(&self, lang: Language, settings: &PetSettings, snap: Option<&PetSnapshot>) {
        if let Some(s) = snap
            && s.settings.scale > 0.01
            && s.width > 0
            && s.height > 0
        {
            let bw = (s.width as f32 / s.settings.scale).round().max(16.0);
            let bh = (s.height as f32 / s.settings.scale).round().max(16.0);
            self.base_px_size.set((bw, bh));
            self.scale_row.set_subtitle(&format_scale_subtitle(
                self.scale_adj.value() as f32,
                (bw, bh),
            ));
        }

        self.appearance_group
            .set_title(&glib::markup_escape_text(tr(
                lang,
                TextKey::SectionAppearance,
            )));
        self.behavior_group
            .set_title(&glib::markup_escape_text(tr(
                lang,
                TextKey::SectionBehavior,
            )));
        self.system_group.set_title(&glib::markup_escape_text(tr(
            lang,
            TextKey::SectionSystem,
        )));
        self.updates_group.set_title(&glib::markup_escape_text(tr(
            lang,
            TextKey::SectionUpdates,
        )));
        self.gnome_group.set_title(&glib::markup_escape_text(tr(
            lang,
            TextKey::SectionGnomeHelper,
        )));

        self.lang_row.set_title(tr(lang, TextKey::LabelLanguage));
        self.lang_row
            .set_subtitle(tr(lang, TextKey::LabelLanguageSubtitle));
        self.scale_row.set_title(tr(lang, TextKey::LabelScale));
        self.speed_row.set_title(tr(lang, TextKey::LabelMoveSpeed));
        self.opacity_row.set_title(tr(lang, TextKey::LabelOpacity));
        self.sit_windows_row
            .set_title(tr(lang, TextKey::LabelSitOnWindows));
        self.sit_windows_row
            .set_subtitle(tr(lang, TextKey::LabelSitOnWindowsSubtitle));
        self.muted_row.set_title(tr(lang, TextKey::LabelMuted));
        self.volume_row.set_title(tr(lang, TextKey::LabelVolume));
        self.monitor_row.set_title(tr(lang, TextKey::LabelMonitor));
        self.monitor_row
            .set_subtitle(tr(lang, TextKey::LabelMonitorSubtitle));
        self.auto_hide_fs_row
            .set_title(tr(lang, TextKey::LabelAutoHideFullscreen));
        self.auto_hide_fs_row
            .set_subtitle(tr(lang, TextKey::LabelAutoHideFullscreenSubtitle));
        self.auto_check_updates_row
            .set_title(tr(lang, TextKey::LabelAutoCheckUpdates));
        self.auto_check_updates_row
            .set_subtitle(tr(lang, TextKey::LabelAutoCheckUpdatesSubtitle));
        self.check_updates_row
            .set_title(tr(lang, TextKey::ActionCheckForUpdates));
        self.check_updates_btn
            .set_label(tr(lang, TextKey::ActionCheckForUpdates));
        self.gnome_status_row
            .set_title(tr(lang, TextKey::LabelGnomeStatus));
        self.gnome_install_btn
            .set_label(tr(lang, TextKey::ActionInstallGnomeHelper));
        self.about_section.sync(lang);

        self.sync_monitors(lang, settings, snap);

        #[cfg(target_os = "linux")]
        {
            let show_gnome_section = should_show_gnome_extension_section(
                snap.map(|s| (s.backend.as_str(), s.gnome_helper_active)),
                self.gnome_wayland_session,
            );
            self.gnome_group.set_visible(show_gnome_section);
            if show_gnome_section {
                use whiskers_platform::gnome_dbus::{
                    GnomeExtensionStatus, detect_gnome_extension_status,
                };
                match detect_gnome_extension_status() {
                    GnomeExtensionStatus::Active => {
                        self.gnome_status_row
                            .set_subtitle(tr(lang, TextKey::GnomeStatusActive));
                        self.gnome_install_btn.set_sensitive(false);
                    }
                    GnomeExtensionStatus::InstalledInactive => {
                        self.gnome_status_row
                            .set_subtitle(tr(lang, TextKey::GnomeStatusInstalledInactive));
                        self.gnome_install_btn.set_sensitive(true);
                    }
                    GnomeExtensionStatus::NotInstalled => {
                        self.gnome_status_row
                            .set_subtitle(tr(lang, TextKey::GnomeStatusNotInstalled));
                        self.gnome_install_btn.set_sensitive(true);
                    }
                }
            }
        }

        self.sync_language_row(lang, settings.language, snap.is_some());
    }

    fn sync_language_row(
        &self,
        ui_lang: Language,
        pref: LanguagePreference,
        sync_selection: bool,
    ) {
        let next_labels = build_language_labels(ui_lang, system_language());
        let desired_idx = language_pref_to_index(pref);
        let model_changed = *self.lang_labels.borrow() != next_labels;
        if model_changed {
            self.syncing.set(true);
            let refs: Vec<&str> = next_labels.iter().map(String::as_str).collect();
            let new_model = gtk4::StringList::new(&refs);
            self.lang_row.set_model(Some(&new_model));
            *self.lang_labels.borrow_mut() = next_labels;
            self.lang_row.set_selected(desired_idx);
            self.syncing.set(false);
        } else if sync_selection && self.lang_row.selected() != desired_idx {
            self.syncing.set(true);
            self.lang_row.set_selected(desired_idx);
            self.syncing.set(false);
        }
    }

    fn sync_monitors(&self, lang: Language, settings: &PetSettings, snap: Option<&PetSnapshot>) {
        let primary_tag = tr(lang, TextKey::MonitorPrimaryTag);
        let mut next_ids: Vec<Option<String>> = vec![None];
        let mut next_labels: Vec<String> = vec![tr(lang, TextKey::MonitorPrimaryAuto).to_string()];

        if let Some(s) = snap {
            for mon in &s.monitors {
                next_ids.push(Some(mon.id.clone()));
                next_labels.push(mon.display_label(primary_tag));
            }
        }
        if let Some(saved_id) = &settings.monitor {
            let already_present = next_ids.iter().any(|id| {
                id.as_deref()
                    .map(|v| v.eq_ignore_ascii_case(saved_id))
                    .unwrap_or(false)
            });
            if !already_present {
                next_ids.push(Some(saved_id.clone()));
                next_labels.push(saved_id.clone());
            }
        }

        let desired_idx = match &settings.monitor {
            None => 0u32,
            Some(saved_id) => next_ids
                .iter()
                .position(|id| {
                    id.as_deref()
                        .map(|v| v.eq_ignore_ascii_case(saved_id))
                        .unwrap_or(false)
                })
                .unwrap_or(0) as u32,
        };

        let model_changed = *self.monitor_labels.borrow() != next_labels;
        if model_changed {
            self.syncing.set(true);
            let refs: Vec<&str> = next_labels.iter().map(String::as_str).collect();
            let new_model = gtk4::StringList::new(&refs);
            self.monitor_row.set_model(Some(&new_model));
            *self.monitor_ids.borrow_mut() = next_ids;
            *self.monitor_labels.borrow_mut() = next_labels;
            self.monitor_row.set_selected(desired_idx);
            self.syncing.set(false);
        } else if self.monitor_row.selected() != desired_idx {
            self.syncing.set(true);
            self.monitor_row.set_selected(desired_idx);
            self.syncing.set(false);
        }
    }
}

fn language_pref_to_index(pref: LanguagePreference) -> u32 {
    match pref {
        LanguagePreference::Auto => 0,
        LanguagePreference::Fixed(lang) => Language::all()
            .iter()
            .position(|&l| l == lang)
            .map(|idx| (idx + 1) as u32)
            .unwrap_or(0),
    }
}

fn index_to_language_pref(index: u32) -> LanguagePreference {
    if index == 0 {
        return LanguagePreference::Auto;
    }
    Language::all()
        .get((index - 1) as usize)
        .copied()
        .map(LanguagePreference::Fixed)
        .unwrap_or(LanguagePreference::Auto)
}

fn build_language_labels(ui_lang: Language, detected_system_lang: Language) -> Vec<String> {
    let mut labels = Vec::with_capacity(1 + Language::all().len());
    labels.push(format!(
        "{} ({})",
        tr(ui_lang, TextKey::LanguageSystemAuto),
        detected_system_lang.display_name()
    ));
    for &lang in Language::all() {
        labels.push(lang.display_name().to_string());
    }
    labels
}

fn build_slider_row(
    title: &str,
    min: f64,
    max: f64,
    step: f64,
    initial: f64,
) -> (adw::ActionRow, gtk4::Scale) {
    let scale = gtk4::Scale::with_range(gtk4::Orientation::Horizontal, min, max, step);
    scale.set_value(initial);
    scale.set_draw_value(true);
    scale.set_digits(2);
    scale.set_width_request(170);
    scale.set_valign(gtk4::Align::Center);

    let row = adw::ActionRow::builder().title(title).build();
    row.add_suffix(&scale);
    (row, scale)
}

fn build_pet_scale_row(
    title: &str,
    initial_scale: f32,
    base_px: (f32, f32),
) -> (adw::ActionRow, gtk4::Adjustment) {
    let clamped = initial_scale.clamp(MIN_PET_SCALE, MAX_PET_SCALE);
    let adj = gtk4::Adjustment::new(
        clamped as f64,
        MIN_PET_SCALE as f64,
        MAX_PET_SCALE as f64,
        0.01,
        0.05,
        0.0,
    );

    let slider = gtk4::Scale::builder()
        .orientation(gtk4::Orientation::Horizontal)
        .adjustment(&adj)
        .draw_value(false)
        .digits(2)
        .width_request(200)
        .valign(gtk4::Align::Center)
        .build();
    slider.set_round_digits(2);
    for mark in SCALE_MARKS {
        slider.add_mark(mark, gtk4::PositionType::Bottom, None);
    }

    let spin = gtk4::SpinButton::new(Some(&adj), 0.01, 2);
    spin.set_numeric(true);
    spin.set_valign(gtk4::Align::Center);
    spin.set_width_chars(5);

    let controls = gtk4::Box::builder()
        .orientation(gtk4::Orientation::Horizontal)
        .spacing(8)
        .valign(gtk4::Align::Center)
        .build();
    controls.append(&slider);
    controls.append(&spin);

    let row = adw::ActionRow::builder()
        .title(title)
        .subtitle(format_scale_subtitle(clamped, base_px))
        .build();
    row.add_suffix(&controls);
    (row, adj)
}

fn format_scale_subtitle(scale: f32, base_px: (f32, f32)) -> String {
    let pct = (scale * 100.0).round() as u32;
    let w = (base_px.0 * scale).round().max(1.0) as u32;
    let h = (base_px.1 * scale).round().max(1.0) as u32;
    format!("{pct}% ({w}×{h} px)")
}

#[cfg(any(target_os = "linux", test))]
fn should_show_gnome_extension_section(
    daemon_info: Option<(&str, bool)>,
    gnome_wayland_session: bool,
) -> bool {
    match daemon_info {
        Some((backend, gnome_helper_active)) => {
            gnome_helper_active
                || (gnome_wayland_session && backend == BackendKind::GnomeWayland.as_str())
        }
        None => gnome_wayland_session,
    }
}

#[cfg(test)]
mod tests;
