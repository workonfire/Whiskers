use std::cell::{Cell, RefCell};
use std::ops::Deref;
use std::process::Command;
use std::rc::Rc;
use std::time::Duration;

use gtk4::prelude::*;
use gtk4::{gio, glib};
use libadwaita as adw;
use whiskers_core::{Language, PetSettings, TextKey, load_state, tr};
use whiskers_ipc::{IpcRequest, IpcResponse, PetSnapshot};
#[cfg(target_os = "linux")]
use whiskers_platform::gnome_dbus::{GnomeExtensionStatus, detect_gnome_extension_status};
use whiskers_platform::{is_gnome_wayland_session, resolve_sibling_binary};

use crate::care_tab::CareTab;
use crate::focus_tab::FocusTab;
use crate::gtk_util::{APP_ID, spawn_for_ui};
use crate::preview_loader::PreviewAssetLoader;
use crate::settings_tab::SettingsTab;
use crate::shop_tab::ShopTab;
use crate::updater::UpdateController;

type CallbackSlot = Rc<RefCell<Option<Rc<dyn Fn()>>>>;

struct SnapshotPoll {
    snapshot: Option<PetSnapshot>,
    #[cfg(target_os = "linux")]
    gnome_ext_status: Option<GnomeExtensionStatus>,
}

#[derive(Clone)]
struct MainPanel {
    inner: Rc<MainPanelInner>,
}

struct MainPanelInner {
    window: adw::ApplicationWindow,
    settings_state: Rc<RefCell<PetSettings>>,
    last_chrome_lang: Cell<Language>,
    last_win_title: RefCell<String>,
    last_menu_state: Cell<(Language, bool)>,
    status_banner: adw::Banner,
    gnome_banner: adw::Banner,
    gnome_wayland_session: bool,
    gnome_ext_missing: Cell<bool>,
    stack: adw::ViewStack,
    menu_btn: gtk4::MenuButton,
    action_toggle_hidden: gio::SimpleAction,
    action_shutdown_pet: gio::SimpleAction,
    care_page: adw::ViewStackPage,
    shop_page: adw::ViewStackPage,
    focus_page: adw::ViewStackPage,
    settings_page: adw::ViewStackPage,
    care_tab: CareTab,
    shop_tab: ShopTab,
    focus_tab: FocusTab,
    settings_tab: SettingsTab,
    updater: UpdateController,
}

impl Deref for MainPanel {
    type Target = MainPanelInner;

    fn deref(&self) -> &Self::Target {
        &self.inner
    }
}

impl MainPanel {
    fn apply_snapshot(&self, poll: SnapshotPoll) {
        let snap = poll.snapshot;
        if let Some(s) = &snap {
            let mut next_settings = s.settings.clone();
            if self.shop_tab.has_pending_selection() {
                let cur = self.settings_state.borrow();
                next_settings.character_id = cur.character_id.clone();
                next_settings.skin_id = cur.skin_id.clone();
                next_settings.character_skins = cur.character_skins.clone();
                next_settings.character_names = cur.character_names.clone();
            }
            *self.settings_state.borrow_mut() = next_settings;
        }
        let cur_settings = self.settings_state.borrow().clone();
        let l = cur_settings.resolved_language();
        crate::locale::apply_gtk_language(l);

        let win_title = match cur_settings.custom_name(&cur_settings.character_id) {
            Some(name) => format!("{name} — {}", tr(l, TextKey::AppTitle)),
            None => tr(l, TextKey::AppTitle).to_string(),
        };
        if *self.last_win_title.borrow() != win_title {
            self.window.set_title(Some(&win_title));
            *self.last_win_title.borrow_mut() = win_title;
        }

        if self.last_chrome_lang.get() != l {
            self.last_chrome_lang.set(l);
            self.care_page.set_title(Some(tr(l, TextKey::TabCare)));
            self.shop_page.set_title(Some(tr(l, TextKey::TabShop)));
            self.focus_page.set_title(Some(tr(l, TextKey::TabFocus)));
            self.settings_page
                .set_title(Some(tr(l, TextKey::TabSettings)));
            self.status_banner
                .set_title(tr(l, TextKey::StatusDisconnected));
            self.status_banner
                .set_button_label(Some(tr(l, TextKey::ActionStartDaemon)));
            self.gnome_banner
                .set_title(tr(l, TextKey::GnomeBannerMissing));
            self.gnome_banner
                .set_button_label(Some(tr(l, TextKey::ActionOpenSettings)));
            self.menu_btn
                .set_tooltip_text(Some(tr(l, TextKey::MenuMainTooltip)));
            self.updater.sync_language(l);
        }

        self.status_banner.set_revealed(snap.is_none());

        let missing_gnome_ext = match snap.as_ref() {
            Some(s) => s.backend == "gnome-wayland" && !s.gnome_helper_active,
            None => {
                #[cfg(target_os = "linux")]
                {
                    self.gnome_wayland_session
                        && poll.gnome_ext_status != Some(GnomeExtensionStatus::Active)
                }
                #[cfg(not(target_os = "linux"))]
                {
                    let _ = self.gnome_wayland_session;
                    false
                }
            }
        };
        self.gnome_ext_missing.set(missing_gnome_ext);
        let on_settings_tab = self.stack.visible_child_name().as_deref() == Some("settings");
        self.gnome_banner
            .set_revealed(missing_gnome_ext && !on_settings_tab);

        let hidden = snap.as_ref().map(|s| s.hidden).unwrap_or(false);
        if self.last_menu_state.get() != (l, hidden) {
            self.last_menu_state.set((l, hidden));
            self.menu_btn.set_menu_model(Some(&build_primary_menu(
                l,
                hidden,
                self.updater.supported(),
            )));
        }
        self.action_toggle_hidden.set_enabled(snap.is_some());
        self.action_shutdown_pet.set_enabled(snap.is_some());

        self.care_tab.sync(l, &cur_settings, snap.as_ref());
        self.shop_tab.sync(
            l,
            &cur_settings,
            snap.as_ref().map(|s| &s.economy),
            snap.as_ref().map(|s| s.shop_catalog.as_slice()),
            snap.is_some(),
        );
        self.focus_tab.sync(l, snap.as_ref());
        #[cfg(target_os = "linux")]
        self.settings_tab
            .sync(l, &cur_settings, snap.as_ref(), poll.gnome_ext_status);
        #[cfg(not(target_os = "linux"))]
        self.settings_tab.sync(l, &cur_settings, snap.as_ref());
    }

    fn wire_actions(&self, app: &adw::Application, refresh_ui: &Rc<dyn Fn()>) {
        let action_refresh = gio::SimpleAction::new("refresh", None);
        let action_open_settings = gio::SimpleAction::new("open-settings", None);
        let action_about = gio::SimpleAction::new("about", None);

        self.window.add_action(&self.action_toggle_hidden);
        self.window.add_action(&action_refresh);
        self.window.add_action(&self.action_shutdown_pet);
        self.window.add_action(&action_open_settings);
        self.window.add_action(&action_about);

        {
            let stack = self.stack.clone();
            action_open_settings.connect_activate(move |_, _| {
                stack.set_visible_child_name("settings");
            });
        }
        {
            let panel = self.clone();
            action_about.connect_activate(move |_, _| {
                let cur_lang = panel.settings_state.borrow().resolved_language();
                crate::about::present_about_dialog(&panel.window, cur_lang);
            });
        }
        {
            let refresh = Rc::clone(refresh_ui);
            self.action_toggle_hidden.connect_activate(move |_, _| {
                let _ = whiskers_ipc::send_request(&IpcRequest::ToggleHidden);
                refresh();
            });
        }
        {
            let refresh = Rc::clone(refresh_ui);
            action_refresh.connect_activate(move |_, _| {
                refresh();
            });
        }
        {
            let refresh = Rc::clone(refresh_ui);
            self.action_shutdown_pet.connect_activate(move |_, _| {
                let _ = whiskers_ipc::send_request(&IpcRequest::Shutdown);
                refresh();
            });
        }

        if self.updater.supported() {
            let action_check_updates = gio::SimpleAction::new("check-updates", None);
            let updater = self.updater.clone();
            action_check_updates.connect_activate(move |_, _| {
                updater.check_for_updates(true);
            });
            self.window.add_action(&action_check_updates);
            self.updater.bind_check_action(&action_check_updates);
        }

        {
            let updater = self.updater.clone();
            let app_for_install = app.clone();
            self.updater.bind_window(
                &self.window,
                Rc::new(move || {
                    updater.shutdown();
                    let _ = whiskers_ipc::send_request(&IpcRequest::Shutdown);
                    app_for_install.quit();
                }),
            );
        }

        {
            let updater = self.updater.clone();
            self.window.connect_close_request(move |_| {
                updater.shutdown();
                glib::Propagation::Proceed
            });
        }
    }
}

pub fn build_main_window(app: &adw::Application, open_settings: bool) {
    if let Some(window) = app
        .active_window()
        .or_else(|| app.windows().into_iter().next())
    {
        if open_settings {
            let _ = WidgetExt::activate_action(&window, "win.open-settings", None);
        }
        window.present();
        return;
    }

    let (initial_settings, initial_total_time_secs) =
        match whiskers_ipc::send_request(&IpcRequest::GetSnapshot) {
            Ok(IpcResponse::Snapshot(snap)) => (snap.settings, snap.total_time_spent_secs),
            _ => load_state()
                .map(|s| (s.settings, s.total_time_spent_secs))
                .unwrap_or_else(|| (PetSettings::default(), 0)),
        };

    let lang = initial_settings.resolved_language();
    crate::locale::apply_gtk_language(lang);
    let settings_state = Rc::new(RefCell::new(initial_settings));
    let updater = UpdateController::new(lang);

    // --- HeaderBar + ViewStack + ViewSwitcher + Primary Menu ---
    let stack = adw::ViewStack::new();
    let switcher = adw::ViewSwitcher::builder()
        .stack(&stack)
        .policy(adw::ViewSwitcherPolicy::Wide)
        .build();
    let header = adw::HeaderBar::builder().title_widget(&switcher).build();

    let menu_btn = gtk4::MenuButton::builder()
        .icon_name("open-menu-symbolic")
        .tooltip_text(tr(lang, TextKey::MenuMainTooltip))
        .menu_model(&build_primary_menu(lang, false, updater.supported()))
        .build();
    header.pack_end(&menu_btn);

    let status_banner = adw::Banner::builder()
        .title(tr(lang, TextKey::StatusDisconnected))
        .button_label(tr(lang, TextKey::ActionStartDaemon))
        .revealed(false)
        .build();
    status_banner.connect_button_clicked(|_| {
        let bin = resolve_sibling_binary("whiskers-pet");
        let mut cmd = Command::new(bin);
        crate::locale::restore_original_env(&mut cmd);
        let _ = cmd.spawn();
    });

    let gnome_banner = adw::Banner::builder()
        .title(tr(lang, TextKey::GnomeBannerMissing))
        .button_label(tr(lang, TextKey::ActionOpenSettings))
        .revealed(false)
        .build();
    {
        let stack = stack.clone();
        gnome_banner.connect_button_clicked(move |_| {
            stack.set_visible_child_name("settings");
        });
    }

    // Prepare ToastOverlay & deferred refresh callback early so tabs can trigger IPC refreshes.
    let toast_overlay = adw::ToastOverlay::new();
    let tab_refresh_slot: CallbackSlot = Rc::new(RefCell::new(None));
    let tab_on_changed: Rc<dyn Fn()> = {
        let slot = Rc::clone(&tab_refresh_slot);
        Rc::new(move || {
            if let Some(cb) = slot.borrow().as_ref() {
                cb();
            }
        })
    };

    // --- Tabs ---
    let shared_preview_loader = {
        let st = settings_state.borrow();
        PreviewAssetLoader::new(st.character_id.clone(), st.skin_id.clone())
    };
    let care_tab = CareTab::build(
        lang,
        Rc::clone(&settings_state),
        toast_overlay.clone(),
        shared_preview_loader.clone(),
        Rc::clone(&tab_on_changed),
    );
    let care_page = stack.add_titled_with_icon(
        &care_tab.root,
        Some("care"),
        tr(lang, TextKey::TabCare),
        "emote-love-symbolic",
    );

    let shop_tab = ShopTab::build(
        lang,
        Rc::clone(&settings_state),
        toast_overlay.clone(),
        shared_preview_loader,
        Rc::clone(&tab_on_changed),
    );
    let shop_page = stack.add_titled_with_icon(
        &shop_tab.root,
        Some("shop"),
        tr(lang, TextKey::TabShop),
        "applications-graphics-symbolic",
    );

    let focus_tab = FocusTab::build(lang, Rc::clone(&tab_on_changed));
    let focus_page = stack.add_titled_with_icon(
        &focus_tab.root,
        Some("focus"),
        tr(lang, TextKey::TabFocus),
        "alarm-symbolic",
    );

    let settings_tab = SettingsTab::build(
        lang,
        Rc::clone(&settings_state),
        initial_total_time_secs,
        toast_overlay.clone(),
        Rc::clone(&tab_on_changed),
        updater.clone(),
    );
    let settings_page = stack.add_titled_with_icon(
        &settings_tab.root,
        Some("settings"),
        tr(lang, TextKey::TabSettings),
        "emblem-system-symbolic",
    );

    // --- Assemble Window + ToastOverlay ---
    let toolbar_view = adw::ToolbarView::new();
    toolbar_view.add_top_bar(&header);
    toolbar_view.add_top_bar(&status_banner);
    toolbar_view.add_top_bar(&gnome_banner);
    toolbar_view.add_top_bar(updater.banner());
    toolbar_view.set_content(Some(&stack));
    toast_overlay.set_child(Some(&toolbar_view));

    let initial_title = tr(lang, TextKey::AppTitle).to_string();
    let window = adw::ApplicationWindow::builder()
        .application(app)
        .title(&initial_title)
        .icon_name(APP_ID)
        .default_width(680)
        .default_height(760)
        .content(&toast_overlay)
        .build();

    let gnome_wayland_session = is_gnome_wayland_session();
    let panel = MainPanel {
        inner: Rc::new(MainPanelInner {
            window,
            settings_state,
            last_chrome_lang: Cell::new(lang),
            last_win_title: RefCell::new(initial_title),
            last_menu_state: Cell::new((lang, false)),
            status_banner,
            gnome_banner,
            gnome_wayland_session,
            gnome_ext_missing: Cell::new(false),
            stack,
            menu_btn,
            action_toggle_hidden: gio::SimpleAction::new("toggle-hidden", None),
            action_shutdown_pet: gio::SimpleAction::new("shutdown-pet", None),
            care_page,
            shop_page,
            focus_page,
            settings_page,
            care_tab,
            shop_tab,
            focus_tab,
            settings_tab,
            updater,
        }),
    };

    {
        let panel_ref = panel.clone();
        panel.stack.connect_visible_child_name_notify(move |s| {
            let tab = s.visible_child_name();
            match tab.as_deref() {
                Some("shop") => panel_ref.shop_tab.refresh_characters(),
                Some("care") => panel_ref.care_tab.refresh_characters(),
                _ => {}
            }
            panel_ref
                .gnome_banner
                .set_revealed(panel_ref.gnome_ext_missing.get() && tab.as_deref() != Some("settings"));
        });
    }

    // Non-blocking snapshot fetcher: runs GetSnapshot IPC (and GNOME helper probe on Linux) on a
    // background thread and coalesces overlapping refresh requests so GTK never blocks.
    let apply_snapshot: Rc<dyn Fn(SnapshotPoll)> = {
        let panel_ref = panel.clone();
        Rc::new(move |poll| panel_ref.apply_snapshot(poll))
    };
    let refresh_ui = make_async_snapshot_refresher(gnome_wayland_session, apply_snapshot);
    panel.wire_actions(app, &refresh_ui);

    *tab_refresh_slot.borrow_mut() = Some(Rc::clone(&refresh_ui));
    refresh_ui();

    {
        let refresh = Rc::clone(&refresh_ui);
        glib::timeout_add_local(Duration::from_millis(500), move || {
            refresh();
            glib::ControlFlow::Continue
        });
    }

    if open_settings {
        panel.stack.set_visible_child_name("settings");
    }
    panel.updater.start();
    panel.window.present();
}

fn make_async_snapshot_refresher(
    #[cfg_attr(not(target_os = "linux"), allow(unused_variables))] gnome_wayland_session: bool,
    apply_snapshot: Rc<dyn Fn(SnapshotPoll)>,
) -> Rc<dyn Fn()> {
    let in_flight = Rc::new(Cell::new(false));
    let rerun_pending = Rc::new(Cell::new(false));
    let self_slot: CallbackSlot = Rc::new(RefCell::new(None));

    let trigger: Rc<dyn Fn()> = {
        let in_flight = Rc::clone(&in_flight);
        let rerun_pending = Rc::clone(&rerun_pending);
        let apply = Rc::clone(&apply_snapshot);
        let self_slot = Rc::clone(&self_slot);
        Rc::new(move || {
            if in_flight.get() {
                rerun_pending.set(true);
                return;
            }
            in_flight.set(true);
            rerun_pending.set(false);

            let in_flight = Rc::clone(&in_flight);
            let rerun_pending = Rc::clone(&rerun_pending);
            let apply = Rc::clone(&apply);
            let self_slot = Rc::clone(&self_slot);
            spawn_for_ui(
                16,
                move || {
                    let snapshot = match whiskers_ipc::send_request(&IpcRequest::GetSnapshot) {
                        Ok(IpcResponse::Snapshot(s)) => Some(s),
                        _ => None,
                    };
                    #[cfg(target_os = "linux")]
                    let gnome_ext_status = match snapshot.as_ref() {
                        Some(s) if s.gnome_helper_active => Some(GnomeExtensionStatus::Active),
                        Some(s)
                            if gnome_wayland_session && s.backend == "gnome-wayland" =>
                        {
                            Some(detect_gnome_extension_status())
                        }
                        None if gnome_wayland_session => Some(detect_gnome_extension_status()),
                        _ => None,
                    };
                    SnapshotPoll {
                        snapshot,
                        #[cfg(target_os = "linux")]
                        gnome_ext_status,
                    }
                },
                move |res| {
                    in_flight.set(false);
                    if let Some(poll) = res {
                        apply(poll);
                        if rerun_pending.replace(false)
                            && let Some(cb) = self_slot.borrow().as_ref()
                        {
                            cb();
                        }
                    }
                },
            );
        })
    };
    *self_slot.borrow_mut() = Some(Rc::clone(&trigger));
    trigger
}

fn build_primary_menu(lang: Language, hidden: bool, show_updates: bool) -> gio::Menu {
    let menu = gio::Menu::new();

    let pet_section = gio::Menu::new();
    pet_section.append(
        Some(tr(
            lang,
            if hidden {
                TextKey::ActionShow
            } else {
                TextKey::ActionHide
            },
        )),
        Some("win.toggle-hidden"),
    );
    pet_section.append(Some(tr(lang, TextKey::ActionRefresh)), Some("win.refresh"));
    menu.append_section(None, &pet_section);

    let daemon_section = gio::Menu::new();
    daemon_section.append(
        Some(tr(lang, TextKey::ActionShutdownPet)),
        Some("win.shutdown-pet"),
    );
    menu.append_section(None, &daemon_section);

    let about_section = gio::Menu::new();
    if show_updates {
        about_section.append(
            Some(tr(lang, TextKey::ActionCheckForUpdates)),
            Some("win.check-updates"),
        );
    }
    about_section.append(Some(tr(lang, TextKey::ActionAbout)), Some("win.about"));
    menu.append_section(None, &about_section);

    menu
}
