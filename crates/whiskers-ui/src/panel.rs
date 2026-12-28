use std::cell::{Cell, RefCell};
use std::process::Command;
use std::rc::Rc;
use std::sync::mpsc::{self, TryRecvError};
use std::time::Duration;

use gtk4::prelude::*;
use gtk4::{gio, glib};
use libadwaita as adw;
use whiskers_core::{Language, TextKey, load_state, tr};
use whiskers_ipc::{IpcRequest, IpcResponse, PetSnapshot};
use whiskers_platform::{is_gnome_wayland_session, resolve_sibling_binary};

use crate::care_tab::CareTab;
use crate::focus_tab::FocusTab;
use crate::settings_tab::SettingsTab;
use crate::shop_tab::ShopTab;
use crate::updater::UpdateController;

type CallbackSlot = Rc<RefCell<Option<Rc<dyn Fn()>>>>;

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

    let initial_settings = match whiskers_ipc::send_request(&IpcRequest::GetSnapshot) {
        Ok(IpcResponse::Snapshot(snap)) => snap.settings,
        _ => load_state().map(|s| s.settings).unwrap_or_default(),
    };

    let lang = initial_settings.resolved_language();
    crate::locale::apply_gtk_language(lang);
    let settings_state = Rc::new(RefCell::new(initial_settings));
    let last_menu_state = Rc::new(Cell::new((lang, false)));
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

    let gnome_wayland_session = is_gnome_wayland_session();
    let gnome_ext_missing = Rc::new(Cell::new(false));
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
    let care_tab = CareTab::build(
        lang,
        Rc::clone(&settings_state),
        toast_overlay.clone(),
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
        Rc::clone(&tab_on_changed),
    );
    let shop_page = stack.add_titled_with_icon(
        &shop_tab.root,
        Some("shop"),
        tr(lang, TextKey::TabShop),
        "applications-graphics-symbolic",
    );
    {
        let care_tab = care_tab.clone();
        let shop_tab = shop_tab.clone();
        let gnome_banner = gnome_banner.clone();
        let gnome_ext_missing = Rc::clone(&gnome_ext_missing);
        stack.connect_visible_child_name_notify(move |s| {
            let tab = s.visible_child_name();
            match tab.as_deref() {
                Some("shop") => shop_tab.refresh_characters(),
                Some("care") => care_tab.refresh_characters(),
                _ => {}
            }
            gnome_banner.set_revealed(gnome_ext_missing.get() && tab.as_deref() != Some("settings"));
        });
    }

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

    let window = adw::ApplicationWindow::builder()
        .application(app)
        .title(tr(lang, TextKey::AppTitle))
        .icon_name("eu.wzium.Whiskers")
        .default_width(680)
        .default_height(760)
        .content(&toast_overlay)
        .build();

    let action_toggle_hidden = gio::SimpleAction::new("toggle-hidden", None);
    let action_refresh = gio::SimpleAction::new("refresh", None);
    let action_shutdown_pet = gio::SimpleAction::new("shutdown-pet", None);
    let action_open_settings = gio::SimpleAction::new("open-settings", None);
    let action_about = gio::SimpleAction::new("about", None);
    window.add_action(&action_toggle_hidden);
    window.add_action(&action_refresh);
    window.add_action(&action_shutdown_pet);
    window.add_action(&action_open_settings);
    window.add_action(&action_about);
    {
        let stack = stack.clone();
        action_open_settings.connect_activate(move |_, _| {
            stack.set_visible_child_name("settings");
        });
    }
    {
        let window = window.clone();
        let settings_state = Rc::clone(&settings_state);
        action_about.connect_activate(move |_, _| {
            let cur_lang = settings_state.borrow().resolved_language();
            crate::about::present_about_dialog(&window, cur_lang);
        });
    }

    if updater.supported() {
        let action_check_updates = gio::SimpleAction::new("check-updates", None);
        {
            let updater = updater.clone();
            action_check_updates.connect_activate(move |_, _| {
                updater.check_for_updates(true);
            });
        }
        window.add_action(&action_check_updates);
        updater.bind_check_action(&action_check_updates);
    }

    {
        let updater_for_install = updater.clone();
        let app_for_install = app.clone();
        updater.bind_window(
            &window,
            Rc::new(move || {
                updater_for_install.shutdown();
                let _ = whiskers_ipc::send_request(&IpcRequest::Shutdown);
                app_for_install.quit();
            }),
        );
    }

    {
        let updater = updater.clone();
        window.connect_close_request(move |_| {
            updater.shutdown();
            glib::Propagation::Proceed
        });
    }

    // --- Apply fetched PetSnapshot to chrome and all tabs ---
    let apply_snapshot: Rc<dyn Fn(Option<PetSnapshot>)> = {
        let window = window.clone();
        let settings_state = Rc::clone(&settings_state);
        let last_menu_state = Rc::clone(&last_menu_state);
        let status_banner = status_banner.clone();
        let gnome_banner = gnome_banner.clone();
        let gnome_ext_missing = Rc::clone(&gnome_ext_missing);
        let stack = stack.clone();
        let menu_btn = menu_btn.clone();
        let action_toggle_hidden = action_toggle_hidden.clone();
        let action_shutdown_pet = action_shutdown_pet.clone();
        let care_page = care_page.clone();
        let shop_page = shop_page.clone();
        let focus_page = focus_page.clone();
        let settings_page = settings_page.clone();
        let care_tab = care_tab.clone();
        let shop_tab = shop_tab.clone();
        let focus_tab = focus_tab.clone();
        let settings_tab = settings_tab.clone();
        let updater = updater.clone();

        Rc::new(move |snap: Option<PetSnapshot>| {
            if let Some(s) = &snap {
                let mut next_settings = s.settings.clone();
                if shop_tab.has_pending_selection() {
                    let cur = settings_state.borrow();
                    next_settings.character_id = cur.character_id.clone();
                    next_settings.skin_id = cur.skin_id.clone();
                    next_settings.character_skins = cur.character_skins.clone();
                    next_settings.character_names = cur.character_names.clone();
                }
                *settings_state.borrow_mut() = next_settings;
            }
            let cur_settings = settings_state.borrow().clone();
            let l = cur_settings.resolved_language();
            crate::locale::apply_gtk_language(l);

            let win_title = match cur_settings.custom_name(&cur_settings.character_id) {
                Some(name) => format!("{name} — {}", tr(l, TextKey::AppTitle)),
                None => tr(l, TextKey::AppTitle).to_string(),
            };
            window.set_title(Some(&win_title));

            care_page.set_title(Some(tr(l, TextKey::TabCare)));
            shop_page.set_title(Some(tr(l, TextKey::TabShop)));
            focus_page.set_title(Some(tr(l, TextKey::TabFocus)));
            settings_page.set_title(Some(tr(l, TextKey::TabSettings)));
            status_banner.set_title(tr(l, TextKey::StatusDisconnected));
            status_banner.set_button_label(Some(tr(l, TextKey::ActionStartDaemon)));
            status_banner.set_revealed(snap.is_none());

            let missing_gnome_ext = match snap.as_ref() {
                Some(s) => s.backend == "gnome-wayland" && !s.gnome_helper_active,
                None => {
                    #[cfg(target_os = "linux")]
                    {
                        gnome_wayland_session
                            && !whiskers_platform::gnome_dbus::GnomeHelperClient::ping_once()
                    }
                    #[cfg(not(target_os = "linux"))]
                    {
                        let _ = gnome_wayland_session;
                        false
                    }
                }
            };
            gnome_ext_missing.set(missing_gnome_ext);
            gnome_banner.set_title(tr(l, TextKey::GnomeBannerMissing));
            gnome_banner.set_button_label(Some(tr(l, TextKey::ActionOpenSettings)));
            let on_settings_tab = stack.visible_child_name().as_deref() == Some("settings");
            gnome_banner.set_revealed(missing_gnome_ext && !on_settings_tab);

            menu_btn.set_tooltip_text(Some(tr(l, TextKey::MenuMainTooltip)));
            updater.sync_language(l);

            let hidden = snap.as_ref().map(|s| s.hidden).unwrap_or(false);
            if last_menu_state.get() != (l, hidden) {
                last_menu_state.set((l, hidden));
                menu_btn.set_menu_model(Some(&build_primary_menu(l, hidden, updater.supported())));
            }
            action_toggle_hidden.set_enabled(snap.is_some());
            action_shutdown_pet.set_enabled(snap.is_some());

            care_tab.sync(l, &cur_settings, snap.as_ref());
            shop_tab.sync(
                l,
                &cur_settings,
                snap.as_ref().map(|s| &s.economy),
                snap.as_ref().map(|s| s.shop_catalog.as_slice()),
                snap.is_some(),
            );
            focus_tab.sync(l, snap.as_ref());
            settings_tab.sync(l, &cur_settings, snap.as_ref());
        })
    };

    // Non-blocking snapshot fetcher: runs GetSnapshot IPC on a background thread and coalesces
    // overlapping refresh requests so the GTK UI never freezes while the daemon is busy.
    let refresh_ui = make_async_snapshot_refresher(apply_snapshot);

    // --- Wire HeaderBar Primary Menu Actions ---
    {
        let refresh = Rc::clone(&refresh_ui);
        action_toggle_hidden.connect_activate(move |_, _| {
            let _ = whiskers_ipc::send_request(&IpcRequest::ToggleHidden);
            refresh();
        });
    }
    {
        let refresh = Rc::clone(&refresh_ui);
        action_refresh.connect_activate(move |_, _| {
            refresh();
        });
    }
    {
        let refresh = Rc::clone(&refresh_ui);
        action_shutdown_pet.connect_activate(move |_, _| {
            let _ = whiskers_ipc::send_request(&IpcRequest::Shutdown);
            refresh();
        });
    }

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
        stack.set_visible_child_name("settings");
    }
    updater.start();
    window.present();
}

fn make_async_snapshot_refresher(apply_snapshot: Rc<dyn Fn(Option<PetSnapshot>)>) -> Rc<dyn Fn()> {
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

            let (tx, rx) = mpsc::channel::<Option<PetSnapshot>>();
            std::thread::spawn(move || {
                let snap = match whiskers_ipc::send_request(&IpcRequest::GetSnapshot) {
                    Ok(IpcResponse::Snapshot(s)) => Some(s),
                    _ => None,
                };
                let _ = tx.send(snap);
            });

            let in_flight = Rc::clone(&in_flight);
            let rerun_pending = Rc::clone(&rerun_pending);
            let apply = Rc::clone(&apply);
            let self_slot = Rc::clone(&self_slot);
            glib::timeout_add_local(Duration::from_millis(16), move || match rx.try_recv() {
                Ok(snap) => {
                    in_flight.set(false);
                    apply(snap);
                    if rerun_pending.replace(false)
                        && let Some(cb) = self_slot.borrow().as_ref()
                    {
                        cb();
                    }
                    glib::ControlFlow::Break
                }
                Err(TryRecvError::Empty) => glib::ControlFlow::Continue,
                Err(TryRecvError::Disconnected) => {
                    in_flight.set(false);
                    glib::ControlFlow::Break
                }
            });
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
