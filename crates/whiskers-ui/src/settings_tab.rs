use std::cell::{Cell, RefCell};
use std::ops::Deref;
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
#[cfg(target_os = "linux")]
use whiskers_platform::gnome_dbus::GnomeExtensionStatus;
use whiskers_platform::is_gnome_wayland_session;

use crate::about::AboutSection;
use crate::updater::UpdateController;

const DEFAULT_BASE_PX: f32 = 160.0 * BASE_RENDER_SCALE;
const SCALE_MARKS: [f64; 6] = [0.5, 1.0, 1.5, 2.0, 3.0, 4.0];

#[derive(Clone)]
pub(crate) struct SettingsTab {
    inner: Rc<SettingsTabInner>,
}

impl Deref for SettingsTab {
    type Target = SettingsTabInner;

    fn deref(&self) -> &Self::Target {
        &self.inner
    }
}

pub(crate) struct SettingsTabInner {
    pub(crate) root: gtk4::ScrolledWindow,
    appearance_group: adw::PreferencesGroup,
    behavior_group: adw::PreferencesGroup,
    system_group: adw::PreferencesGroup,
    updates_group: adw::PreferencesGroup,
    gnome_group: adw::PreferencesGroup,
    stats_group: adw::PreferencesGroup,
    about_section: AboutSection,
    lang_row: adw::ComboRow,
    scale_row: adw::ActionRow,
    scale_adj: gtk4::Adjustment,
    speed_row: adw::ActionRow,
    speed_scale: gtk4::Scale,
    opacity_row: adw::ActionRow,
    opacity_scale: gtk4::Scale,
    sit_windows_row: adw::SwitchRow,
    react_to_music_row: adw::ExpanderRow,
    music_players_row: adw::SwitchRow,
    music_browsers_row: adw::SwitchRow,
    muted_row: adw::SwitchRow,
    volume_row: adw::ActionRow,
    volume_scale: gtk4::Scale,
    monitor_row: adw::ComboRow,
    auto_hide_fs_row: adw::SwitchRow,
    bridge_status_row: adw::ActionRow,
    auto_check_updates_row: adw::SwitchRow,
    check_updates_row: adw::ActionRow,
    check_updates_btn: gtk4::Button,
    gnome_status_row: adw::ActionRow,
    gnome_install_btn: gtk4::Button,
    total_time_row: adw::ActionRow,
    total_time_label: gtk4::Label,
    settings_state: Rc<RefCell<PetSettings>>,
    last_lang: Cell<Language>,
    last_total_time_secs: Cell<u64>,
    base_px_size: Cell<(f32, f32)>,
    pending_scale_push: Cell<bool>,
    lang_labels: RefCell<Vec<String>>,
    monitor_ids: RefCell<Vec<Option<String>>>,
    monitor_labels: RefCell<Vec<String>>,
    last_bridge_subtitle: RefCell<String>,
    syncing: Cell<bool>,
    #[cfg_attr(not(target_os = "linux"), allow(dead_code))]
    gnome_wayland_session: bool,
}

struct AppearanceGroupWidgets {
    group: adw::PreferencesGroup,
    lang_row: adw::ComboRow,
    lang_labels: Vec<String>,
    scale_row: adw::ActionRow,
    scale_adj: gtk4::Adjustment,
    speed_row: adw::ActionRow,
    speed_scale: gtk4::Scale,
    opacity_row: adw::ActionRow,
    opacity_scale: gtk4::Scale,
}

struct BehaviorGroupWidgets {
    group: adw::PreferencesGroup,
    sit_windows_row: adw::SwitchRow,
    react_to_music_row: adw::ExpanderRow,
    music_players_row: adw::SwitchRow,
    music_browsers_row: adw::SwitchRow,
    muted_row: adw::SwitchRow,
    volume_row: adw::ActionRow,
    volume_scale: gtk4::Scale,
}

struct SystemGroupWidgets {
    group: adw::PreferencesGroup,
    monitor_row: adw::ComboRow,
    auto_hide_fs_row: adw::SwitchRow,
    bridge_status_row: adw::ActionRow,
}

struct UpdatesGroupWidgets {
    group: adw::PreferencesGroup,
    auto_check_row: adw::SwitchRow,
    check_row: adw::ActionRow,
    check_btn: gtk4::Button,
}

struct GnomeGroupWidgets {
    group: adw::PreferencesGroup,
    status_row: adw::ActionRow,
    install_btn: gtk4::Button,
}

struct StatsGroupWidgets {
    group: adw::PreferencesGroup,
    total_time_row: adw::ActionRow,
    total_time_label: gtk4::Label,
}

fn build_appearance_group(
    lang: Language,
    settings: &PetSettings,
    base_px: (f32, f32),
) -> AppearanceGroupWidgets {
    let group = adw::PreferencesGroup::builder()
        .title(glib::markup_escape_text(tr(lang, TextKey::SectionAppearance)))
        .build();

    let lang_labels = build_language_labels(lang, system_language());
    let lang_refs: Vec<&str> = lang_labels.iter().map(String::as_str).collect();
    let lang_model = gtk4::StringList::new(&lang_refs);
    let lang_row = adw::ComboRow::builder()
        .title(tr(lang, TextKey::LabelLanguage))
        .subtitle(tr(lang, TextKey::LabelLanguageSubtitle))
        .model(&lang_model)
        .selected(language_pref_to_index(settings.language))
        .build();

    let (scale_row, scale_adj) =
        build_pet_scale_row(tr(lang, TextKey::LabelScale), settings.scale, base_px);
    let (speed_row, speed_scale) = build_slider_row(
        tr(lang, TextKey::LabelMoveSpeed),
        0.3,
        2.0,
        0.1,
        settings.move_speed as f64,
    );
    let (opacity_row, opacity_scale) = build_slider_row(
        tr(lang, TextKey::LabelOpacity),
        0.3,
        1.0,
        0.05,
        settings.opacity as f64,
    );

    group.add(&lang_row);
    group.add(&scale_row);
    group.add(&speed_row);
    group.add(&opacity_row);

    AppearanceGroupWidgets {
        group,
        lang_row,
        lang_labels,
        scale_row,
        scale_adj,
        speed_row,
        speed_scale,
        opacity_row,
        opacity_scale,
    }
}

fn build_behavior_group(lang: Language, settings: &PetSettings) -> BehaviorGroupWidgets {
    let group = adw::PreferencesGroup::builder()
        .title(glib::markup_escape_text(tr(lang, TextKey::SectionBehavior)))
        .build();
    let sit_windows_row = adw::SwitchRow::builder()
        .title(tr(lang, TextKey::LabelSitOnWindows))
        .subtitle(tr(lang, TextKey::LabelSitOnWindowsSubtitle))
        .active(settings.sit_on_windows)
        .build();
    let react_to_music_row = adw::ExpanderRow::builder()
        .title(tr(lang, TextKey::LabelReactToMusic))
        .subtitle(tr(lang, TextKey::LabelReactToMusicSubtitle))
        .show_enable_switch(true)
        .enable_expansion(settings.react_to_music)
        .build();
    let music_players_row = adw::SwitchRow::builder()
        .title(tr(lang, TextKey::LabelMusicDetectPlayers))
        .subtitle(tr(lang, TextKey::LabelMusicDetectPlayersSubtitle))
        .active(settings.music_detect_players)
        .build();
    let music_browsers_row = adw::SwitchRow::builder()
        .title(tr(lang, TextKey::LabelMusicDetectBrowsers))
        .subtitle(tr(lang, TextKey::LabelMusicDetectBrowsersSubtitle))
        .active(settings.music_detect_browsers)
        .build();
    react_to_music_row.add_row(&music_players_row);
    react_to_music_row.add_row(&music_browsers_row);
    let muted_row = adw::SwitchRow::builder()
        .title(tr(lang, TextKey::LabelMuted))
        .active(settings.muted)
        .build();
    let (volume_row, volume_scale) = build_slider_row(
        tr(lang, TextKey::LabelVolume),
        0.0,
        1.0,
        0.05,
        settings.volume as f64,
    );

    group.add(&sit_windows_row);
    group.add(&react_to_music_row);
    group.add(&muted_row);
    group.add(&volume_row);

    BehaviorGroupWidgets {
        group,
        sit_windows_row,
        react_to_music_row,
        music_players_row,
        music_browsers_row,
        muted_row,
        volume_row,
        volume_scale,
    }
}

fn build_system_group(lang: Language, settings: &PetSettings) -> SystemGroupWidgets {
    let group = adw::PreferencesGroup::builder()
        .title(glib::markup_escape_text(tr(lang, TextKey::SectionSystem)))
        .build();
    let initial_monitor_model = gtk4::StringList::new(&[tr(lang, TextKey::MonitorPrimaryAuto)]);
    let monitor_row = adw::ComboRow::builder()
        .title(tr(lang, TextKey::LabelMonitor))
        .subtitle(tr(lang, TextKey::LabelMonitorSubtitle))
        .model(&initial_monitor_model)
        .selected(0)
        .build();
    let auto_hide_fs_row = adw::SwitchRow::builder()
        .title(tr(lang, TextKey::LabelAutoHideFullscreen))
        .subtitle(tr(lang, TextKey::LabelAutoHideFullscreenSubtitle))
        .active(settings.auto_hide_fullscreen)
        .build();
    let bridge_status_row = adw::ActionRow::builder()
        .title(tr(lang, TextKey::LabelCompositorIntegration))
        .subtitle(tr(lang, TextKey::BridgeStatusDisconnected))
        .build();
    group.add(&monitor_row);
    group.add(&auto_hide_fs_row);
    group.add(&bridge_status_row);

    SystemGroupWidgets {
        group,
        monitor_row,
        auto_hide_fs_row,
        bridge_status_row,
    }
}

fn build_updates_group(lang: Language, updater: &UpdateController) -> UpdatesGroupWidgets {
    let group = adw::PreferencesGroup::builder()
        .title(glib::markup_escape_text(tr(lang, TextKey::SectionUpdates)))
        .visible(updater.supported())
        .build();
    let auto_check_row = adw::SwitchRow::builder()
        .title(tr(lang, TextKey::LabelAutoCheckUpdates))
        .subtitle(tr(lang, TextKey::LabelAutoCheckUpdatesSubtitle))
        .active(updater.auto_check_enabled())
        .build();
    let check_row = adw::ActionRow::builder()
        .title(tr(lang, TextKey::ActionCheckForUpdates))
        .build();
    let check_btn = gtk4::Button::builder()
        .label(tr(lang, TextKey::ActionCheckForUpdates))
        .valign(gtk4::Align::Center)
        .build();
    check_row.add_suffix(&check_btn);
    group.add(&auto_check_row);
    group.add(&check_row);

    if updater.supported() {
        {
            let updater = updater.clone();
            auto_check_row.connect_active_notify(move |row| {
                updater.set_auto_check(row.is_active());
            });
        }
        {
            let updater = updater.clone();
            check_btn.connect_clicked(move |_| {
                updater.check_for_updates(true);
            });
        }
        {
            let check_btn = check_btn.clone();
            updater.on_check_state_changed(Rc::new(move |in_progress| {
                check_btn.set_sensitive(!in_progress);
            }));
        }
    }

    UpdatesGroupWidgets {
        group,
        auto_check_row,
        check_row,
        check_btn,
    }
}

fn build_gnome_group(lang: Language, gnome_wayland_session: bool) -> GnomeGroupWidgets {
    let group = adw::PreferencesGroup::builder()
        .title(glib::markup_escape_text(tr(lang, TextKey::SectionGnomeHelper)))
        .visible(gnome_wayland_session)
        .build();
    let status_row = adw::ActionRow::builder()
        .title(tr(lang, TextKey::LabelGnomeStatus))
        .subtitle("—")
        .build();
    let install_btn = gtk4::Button::builder()
        .label(tr(lang, TextKey::ActionInstallGnomeHelper))
        .valign(gtk4::Align::Center)
        .build();
    status_row.add_suffix(&install_btn);
    group.add(&status_row);

    GnomeGroupWidgets {
        group,
        status_row,
        install_btn,
    }
}

fn build_stats_group(lang: Language, total_time_secs: u64) -> StatsGroupWidgets {
    let group = adw::PreferencesGroup::builder()
        .title(glib::markup_escape_text(tr(
            lang,
            TextKey::SectionStatistics,
        )))
        .build();

    let total_time_label = gtk4::Label::builder()
        .label(format_total_time_spent(lang, total_time_secs))
        .valign(gtk4::Align::Center)
        .build();
    total_time_label.add_css_class("dim-label");
    total_time_label.add_css_class("numeric");

    let total_time_row = adw::ActionRow::builder()
        .title(tr(lang, TextKey::LabelTotalTimeSpent))
        .subtitle(tr(lang, TextKey::LabelTotalTimeSpentSubtitle))
        .build();
    total_time_row.add_suffix(&total_time_label);
    group.add(&total_time_row);

    StatsGroupWidgets {
        group,
        total_time_row,
        total_time_label,
    }
}

impl SettingsTab {
    pub(crate) fn build(
        initial_lang: Language,
        settings_state: Rc<RefCell<PetSettings>>,
        initial_total_time_secs: u64,
        #[cfg_attr(not(target_os = "linux"), allow(unused_variables))]
        toast_overlay: adw::ToastOverlay,
        on_changed: Rc<dyn Fn()>,
        updater: UpdateController,
    ) -> Self {
        let initial_settings = settings_state.borrow().clone();
        let default_base_px = (DEFAULT_BASE_PX, DEFAULT_BASE_PX);
        let gnome_wayland_session = is_gnome_wayland_session();

        let appearance = build_appearance_group(initial_lang, &initial_settings, default_base_px);
        let behavior = build_behavior_group(initial_lang, &initial_settings);
        let system = build_system_group(initial_lang, &initial_settings);
        let updates = build_updates_group(initial_lang, &updater);
        let gnome = build_gnome_group(initial_lang, gnome_wayland_session);
        let stats = build_stats_group(initial_lang, initial_total_time_secs);
        let about_section = AboutSection::build(initial_lang, Rc::clone(&settings_state));

        let settings_box = gtk4::Box::builder()
            .orientation(gtk4::Orientation::Vertical)
            .spacing(18)
            .margin_top(16)
            .margin_bottom(24)
            .margin_start(16)
            .margin_end(16)
            .build();
        settings_box.append(&appearance.group);
        settings_box.append(&behavior.group);
        settings_box.append(&system.group);
        if updater.supported() {
            settings_box.append(&updates.group);
        }
        #[cfg(target_os = "linux")]
        settings_box.append(&gnome.group);
        settings_box.append(&stats.group);
        settings_box.append(&about_section.group);

        let clamp = adw::Clamp::builder()
            .maximum_size(620)
            .child(&settings_box)
            .build();
        let root = gtk4::ScrolledWindow::builder()
            .hscrollbar_policy(gtk4::PolicyType::Never)
            .child(&clamp)
            .build();

        let tab = Self {
            inner: Rc::new(SettingsTabInner {
                root,
                appearance_group: appearance.group,
                behavior_group: behavior.group,
                system_group: system.group,
                updates_group: updates.group,
                gnome_group: gnome.group,
                stats_group: stats.group,
                about_section,
                lang_row: appearance.lang_row,
                scale_row: appearance.scale_row,
                scale_adj: appearance.scale_adj,
                speed_row: appearance.speed_row,
                speed_scale: appearance.speed_scale,
                opacity_row: appearance.opacity_row,
                opacity_scale: appearance.opacity_scale,
                sit_windows_row: behavior.sit_windows_row,
                react_to_music_row: behavior.react_to_music_row,
                music_players_row: behavior.music_players_row,
                music_browsers_row: behavior.music_browsers_row,
                muted_row: behavior.muted_row,
                volume_row: behavior.volume_row,
                volume_scale: behavior.volume_scale,
                monitor_row: system.monitor_row,
                auto_hide_fs_row: system.auto_hide_fs_row,
                bridge_status_row: system.bridge_status_row,
                auto_check_updates_row: updates.auto_check_row,
                check_updates_row: updates.check_row,
                check_updates_btn: updates.check_btn,
                gnome_status_row: gnome.status_row,
                gnome_install_btn: gnome.install_btn,
                total_time_row: stats.total_time_row,
                total_time_label: stats.total_time_label,
                settings_state,
                last_lang: Cell::new(initial_lang),
                last_total_time_secs: Cell::new(initial_total_time_secs),
                base_px_size: Cell::new(default_base_px),
                pending_scale_push: Cell::new(false),
                lang_labels: RefCell::new(appearance.lang_labels),
                monitor_ids: RefCell::new(vec![None]),
                monitor_labels: RefCell::new(Vec::new()),
                last_bridge_subtitle: RefCell::new(
                    tr(initial_lang, TextKey::BridgeStatusDisconnected).to_string(),
                ),
                syncing: Cell::new(false),
                gnome_wayland_session,
            }),
        };

        tab.wire_controls(toast_overlay, on_changed);
        tab
    }

    fn push_settings(&self) {
        if self.syncing.get() {
            return;
        }
        let new_lang = index_to_language_pref(self.lang_row.selected());
        let (character_id, skin_id, character_skins, character_names, prev_monitor) = {
            let prev = self.settings_state.borrow();
            (
                prev.character_id.clone(),
                prev.skin_id.clone(),
                prev.character_skins.clone(),
                prev.character_names.clone(),
                prev.monitor.clone(),
            )
        };
        let selected_monitor = {
            let ids = self.monitor_ids.borrow();
            ids.get(self.monitor_row.selected() as usize)
                .cloned()
                .unwrap_or(prev_monitor)
        };
        let updated = PetSettings {
            language: new_lang,
            scale: ((self.scale_adj.value() * 100.0).round() / 100.0) as f32,
            move_speed: self.speed_scale.value() as f32,
            opacity: self.opacity_scale.value() as f32,
            volume: self.volume_scale.value() as f32,
            muted: self.muted_row.is_active(),
            auto_hide_fullscreen: self.auto_hide_fs_row.is_active(),
            sit_on_windows: self.sit_windows_row.is_active(),
            react_to_music: self.react_to_music_row.enables_expansion(),
            music_detect_players: self.music_players_row.is_active(),
            music_detect_browsers: self.music_browsers_row.is_active(),
            character_id,
            skin_id,
            character_skins,
            character_names,
            monitor: selected_monitor,
        }
        .sanitized();

        *self.settings_state.borrow_mut() = updated.clone();
        let _ = whiskers_ipc::send_request(&IpcRequest::UpdateSettings { settings: updated });
    }

    fn wire_controls(
        &self,
        #[cfg_attr(not(target_os = "linux"), allow(unused_variables))]
        toast_overlay: adw::ToastOverlay,
        on_changed: Rc<dyn Fn()>,
    ) {
        {
            let tab = self.clone();
            let on_changed = Rc::clone(&on_changed);
            self.lang_row.connect_selected_notify(move |_| {
                if tab.syncing.get() {
                    return;
                }
                tab.push_settings();
                on_changed();
            });
        }
        {
            let tab = self.clone();
            self.scale_adj.connect_value_changed(move |adj| {
                let val = ((adj.value() * 100.0).round() / 100.0) as f32;
                tab.scale_row
                    .set_subtitle(&format_scale_subtitle(val, tab.base_px_size.get()));
                if tab.syncing.get() {
                    return;
                }
                if !tab.pending_scale_push.get() {
                    tab.pending_scale_push.set(true);
                    let tab_push = tab.clone();
                    glib::timeout_add_local_once(Duration::from_millis(33), move || {
                        tab_push.pending_scale_push.set(false);
                        tab_push.push_settings();
                    });
                }
            });
        }
        {
            let tab = self.clone();
            self.speed_scale
                .connect_value_changed(move |_| tab.push_settings());
        }
        {
            let tab = self.clone();
            self.opacity_scale
                .connect_value_changed(move |_| tab.push_settings());
        }
        {
            let tab = self.clone();
            self.sit_windows_row
                .connect_active_notify(move |_| tab.push_settings());
        }
        {
            let tab = self.clone();
            self.react_to_music_row
                .connect_enable_expansion_notify(move |_| tab.push_settings());
        }
        {
            let tab = self.clone();
            self.music_players_row
                .connect_active_notify(move |_| tab.push_settings());
        }
        {
            let tab = self.clone();
            self.music_browsers_row
                .connect_active_notify(move |_| tab.push_settings());
        }
        {
            let tab = self.clone();
            self.muted_row
                .connect_active_notify(move |_| tab.push_settings());
        }
        {
            let tab = self.clone();
            self.volume_scale
                .connect_value_changed(move |_| tab.push_settings());
        }
        {
            let tab = self.clone();
            self.monitor_row
                .connect_selected_notify(move |_| tab.push_settings());
        }
        {
            let tab = self.clone();
            self.auto_hide_fs_row
                .connect_active_notify(move |_| tab.push_settings());
        }

        #[cfg(target_os = "linux")]
        {
            let tab = self.clone();
            let on_changed = Rc::clone(&on_changed);
            self.gnome_install_btn.connect_clicked(move |_| {
                use whiskers_platform::gnome_dbus::{
                    GnomeInstallOutcome, install_or_enable_gnome_extension,
                };
                let l = tab.settings_state.borrow().resolved_language();
                match install_or_enable_gnome_extension() {
                    Ok(GnomeInstallOutcome::EnabledNow) => {
                        toast_overlay
                            .add_toast(adw::Toast::new(tr(l, TextKey::GnomeInstallEnabledNow)));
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
    }

    pub(crate) fn sync(
        &self,
        lang: Language,
        settings: &PetSettings,
        snap: Option<&PetSnapshot>,
        #[cfg(target_os = "linux")] gnome_ext_status: Option<GnomeExtensionStatus>,
    ) {
        if let Some(s) = snap
            && s.settings.scale > 0.01
            && s.width > 0
            && s.height > 0
        {
            let bw = (s.width as f32 / s.settings.scale).round().max(16.0);
            let bh = (s.height as f32 / s.settings.scale).round().max(16.0);
            if self.base_px_size.get() != (bw, bh) {
                self.base_px_size.set((bw, bh));
                self.scale_row.set_subtitle(&format_scale_subtitle(
                    self.scale_adj.value() as f32,
                    (bw, bh),
                ));
            }
        }

        let prev_secs = self.last_total_time_secs.get();
        let cur_secs = snap.map(|s| s.total_time_spent_secs).unwrap_or(prev_secs);
        let lang_changed = self.last_lang.get() != lang;
        if lang_changed {
            self.last_lang.set(lang);
            self.sync_translations(lang);
        }
        if lang_changed || cur_secs != prev_secs {
            self.last_total_time_secs.set(cur_secs);
            self.total_time_label
                .set_label(&format_total_time_spent(lang, cur_secs));
        }

        self.sync_monitors(lang, settings, snap);

        let next_bridge_subtitle = format_bridge_status(lang, snap);
        if *self.last_bridge_subtitle.borrow() != next_bridge_subtitle {
            self.bridge_status_row.set_subtitle(&next_bridge_subtitle);
            *self.last_bridge_subtitle.borrow_mut() = next_bridge_subtitle;
        }

        #[cfg(target_os = "linux")]
        {
            let show_gnome_section = should_show_gnome_extension_section(
                snap.map(|s| (s.backend.as_str(), s.gnome_helper_active)),
                self.gnome_wayland_session,
            );
            self.gnome_group.set_visible(show_gnome_section);
            if show_gnome_section && let Some(status) = gnome_ext_status {
                match status {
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

    fn sync_translations(&self, lang: Language) {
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
        self.stats_group.set_title(&glib::markup_escape_text(tr(
            lang,
            TextKey::SectionStatistics,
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
        self.react_to_music_row
            .set_title(tr(lang, TextKey::LabelReactToMusic));
        self.react_to_music_row
            .set_subtitle(tr(lang, TextKey::LabelReactToMusicSubtitle));
        self.music_players_row
            .set_title(tr(lang, TextKey::LabelMusicDetectPlayers));
        self.music_players_row
            .set_subtitle(tr(lang, TextKey::LabelMusicDetectPlayersSubtitle));
        self.music_browsers_row
            .set_title(tr(lang, TextKey::LabelMusicDetectBrowsers));
        self.music_browsers_row
            .set_subtitle(tr(lang, TextKey::LabelMusicDetectBrowsersSubtitle));
        self.muted_row.set_title(tr(lang, TextKey::LabelMuted));
        self.volume_row.set_title(tr(lang, TextKey::LabelVolume));
        self.monitor_row.set_title(tr(lang, TextKey::LabelMonitor));
        self.monitor_row
            .set_subtitle(tr(lang, TextKey::LabelMonitorSubtitle));
        self.auto_hide_fs_row
            .set_title(tr(lang, TextKey::LabelAutoHideFullscreen));
        self.auto_hide_fs_row
            .set_subtitle(tr(lang, TextKey::LabelAutoHideFullscreenSubtitle));
        self.bridge_status_row
            .set_title(tr(lang, TextKey::LabelCompositorIntegration));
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
        self.total_time_row
            .set_title(tr(lang, TextKey::LabelTotalTimeSpent));
        self.total_time_row
            .set_subtitle(tr(lang, TextKey::LabelTotalTimeSpentSubtitle));
        self.about_section.sync(lang);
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

fn format_total_time_spent(lang: Language, total_secs: u64) -> String {
    let days = total_secs / 86_400;
    let hours = (total_secs % 86_400) / 3_600;
    let mins = (total_secs % 3_600) / 60;
    let secs = total_secs % 60;

    let fmt_unit = |key: TextKey, value: u64| tr(lang, key).replace("{n}", &value.to_string());

    let mut parts = Vec::with_capacity(4);
    if days > 0 {
        parts.push(fmt_unit(TextKey::DurationDays, days));
    }
    if days > 0 || hours > 0 {
        parts.push(fmt_unit(TextKey::DurationHours, hours));
    }
    if days > 0 || hours > 0 || mins > 0 {
        parts.push(fmt_unit(TextKey::DurationMinutes, mins));
    }
    parts.push(fmt_unit(TextKey::DurationSeconds, secs));
    parts.join(" ")
}

fn format_bridge_status(lang: Language, snap: Option<&PetSnapshot>) -> String {
    let Some(s) = snap else {
        return tr(lang, TextKey::BridgeStatusDisconnected).to_string();
    };
    let bridge = &s.desktop_bridge;
    let label = match bridge.name.as_deref() {
        Some("hyprland") => "Hyprland IPC",
        Some("niri") => "Niri IPC",
        Some("sway") => "Sway IPC",
        Some("kwin") => "KDE KWin",
        Some("wlr-foreign-toplevel") => "Wayland (foreign-toplevel)",
        Some("gnome-helper") => "GNOME Shell",
        Some("x11-ewmh") => "X11 (EWMH)",
        Some("win32") => "Windows (Win32)",
        Some(other) => other,
        None => match s.backend.as_str() {
            "gnome-wayland" => "GNOME Wayland",
            "x11" => "X11",
            "windows" => "Windows",
            "headless" => "Headless",
            _ => tr(lang, TextKey::BridgeNameGenericWayland),
        },
    };

    let mut caps = Vec::with_capacity(4);
    if bridge.window_geometry {
        caps.push(tr(lang, TextKey::BridgeCapWindowPerch));
    }
    if bridge.fullscreen_detection {
        caps.push(tr(lang, TextKey::BridgeCapFullscreen));
    }
    if bridge.global_cursor {
        caps.push(tr(lang, TextKey::BridgeCapGlobalCursor));
    }
    if bridge.overview_detection {
        caps.push(tr(lang, TextKey::BridgeCapOverview));
    }

    if caps.is_empty() {
        format!("{label} · {}", tr(lang, TextKey::BridgeCapBasicOnly))
    } else {
        format!("{label} · {}", caps.join(" · "))
    }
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
