use std::process::Command;

use gtk4::prelude::*;
use libadwaita as adw;
use libadwaita::prelude::*;
use whiskers_core::{ActionGroupStyle, ActionMode, CareSchema, PomodoroPhase, TextKey, tr};
use whiskers_ipc::{IpcRequest, IpcResponse};
use whiskers_platform::resolve_sibling_binary;

const QUICK_MENU_CSS: &str = include_str!("styles/quick_menu.css");

fn install_css() {
    crate::preview_loader::install_css_provider(QUICK_MENU_CSS);
}

pub fn build_quick_menu(app: &adw::Application) {
    if crate::present_existing_window(app) {
        return;
    }

    install_css();

    let snap = match whiskers_ipc::send_request(&IpcRequest::GetSnapshot) {
        Ok(IpcResponse::Snapshot(s)) => Some(s),
        _ => None,
    };

    let lang = snap
        .as_ref()
        .map(|s| s.settings.language)
        .unwrap_or_default();
    let hidden = snap.as_ref().map(|s| s.hidden).unwrap_or(false);
    let laser_active = snap.as_ref().map(|s| s.toys.laser_active).unwrap_or(false);
    let ball_active = snap.as_ref().map(|s| s.toys.ball_active).unwrap_or(false);
    let box_active = snap.as_ref().map(|s| s.toys.box_active).unwrap_or(false);
    let coins = snap.as_ref().map(|s| s.economy.fish_coins).unwrap_or(0);
    let pomodoro = snap.as_ref().map(|s| s.pomodoro.clone());
    let schema = snap
        .as_ref()
        .filter(|s| !s.care_schema.is_empty())
        .map(|s| s.care_schema.clone())
        .unwrap_or_else(CareSchema::classic_pet_default);
    let active_sustained = snap
        .as_ref()
        .and_then(|s| s.active_sustained_action.clone());

    let quick_title = match snap
        .as_ref()
        .and_then(|s| s.settings.custom_name(&s.settings.character_id))
    {
        Some(name) => format!("{name} · {}", tr(lang, TextKey::QuickMenuTitle)),
        None => tr(lang, TextKey::QuickMenuTitle).to_string(),
    };

    let window = adw::ApplicationWindow::builder()
        .application(app)
        .title(&quick_title)
        .icon_name("eu.wzium.Whiskers")
        .default_width(292)
        .resizable(false)
        .build();

    let header = adw::HeaderBar::builder()
        .show_start_title_buttons(false)
        .show_end_title_buttons(true)
        .build();

    let root = gtk4::Box::builder()
        .orientation(gtk4::Orientation::Vertical)
        .spacing(10)
        .margin_top(10)
        .margin_bottom(12)
        .margin_start(12)
        .margin_end(12)
        .build();

    // 1. Dynamic Mini-HUD row (up to 4 character needs + shared Fish Coins pill)
    let hud_row = gtk4::Box::builder()
        .orientation(gtk4::Orientation::Horizontal)
        .spacing(6)
        .build();

    for need in schema.needs.iter().take(4) {
        let val = snap
            .as_ref()
            .and_then(|s| s.needs.get(&need.id).copied())
            .unwrap_or(need.initial);
        let icon = need.emoji.as_deref().unwrap_or("★");
        let cell = gtk4::Box::builder()
            .orientation(gtk4::Orientation::Vertical)
            .spacing(3)
            .hexpand(true)
            .build();
        let lbl = gtk4::Label::new(Some(&format!("{icon} {}", val.round() as u32)));
        lbl.add_css_class("caption");
        lbl.set_tooltip_text(Some(need.name.resolve(lang)));
        let bar = gtk4::ProgressBar::new();
        bar.set_fraction((val / 100.0).clamp(0.0, 1.0) as f64);
        bar.add_css_class("quick-need-bar");
        cell.append(&lbl);
        cell.append(&bar);
        hud_row.append(&cell);
    }

    let coins_lbl = gtk4::Label::new(Some(&format!("🐟 {coins}")));
    coins_lbl.add_css_class("quick-hud-pill");
    coins_lbl.set_valign(gtk4::Align::Center);
    hud_row.append(&coins_lbl);
    root.append(&hud_row);

    root.append(&gtk4::Separator::new(gtk4::Orientation::Horizontal));

    let make_tile = |icon: &str, label: &str, active: bool, cooldown_secs: u32, req: IpcRequest| {
        let content = gtk4::Box::builder()
            .orientation(gtk4::Orientation::Vertical)
            .spacing(3)
            .halign(gtk4::Align::Center)
            .valign(gtk4::Align::Center)
            .build();
        let ico = gtk4::Label::new(Some(icon));
        ico.add_css_class("quick-tile-icon");
        let txt_str = if cooldown_secs > 0 {
            format!("{cooldown_secs}s")
        } else {
            label.to_string()
        };
        let txt = gtk4::Label::new(Some(&txt_str));
        txt.add_css_class("quick-tile-label");
        if cooldown_secs > 0 {
            txt.add_css_class("numeric");
        }
        content.append(&ico);
        content.append(&txt);

        let btn = gtk4::Button::builder().child(&content).build();
        btn.add_css_class("quick-tile");
        if active {
            btn.add_css_class("quick-tile-active");
        }
        if cooldown_secs > 0 {
            btn.set_tooltip_text(Some(label));
            btn.set_sensitive(false);
        } else {
            let win = window.clone();
            btn.connect_clicked(move |_| {
                if let Ok(IpcResponse::MinigameStarted {
                    session_token,
                    action_id,
                    ..
                }) = whiskers_ipc::send_request(&req)
                {
                    let bin = resolve_sibling_binary("whiskers-ui");
                    let _ = Command::new(bin)
                        .arg("--minigame")
                        .arg(action_id)
                        .arg("--session")
                        .arg(session_token.to_string())
                        .spawn();
                }
                win.close();
            });
        }
        btn
    };

    // 2. Dynamic Named Action Groups (with show_in_quick_menu == true)
    let tiles_box = gtk4::Box::builder()
        .orientation(gtk4::Orientation::Vertical)
        .spacing(7)
        .build();

    for group in schema.action_groups.iter().filter(|g| g.show_in_quick_menu) {
        let max_items = group.quick_menu_max_items.unwrap_or(match group.style {
            ActionGroupStyle::Strip => 5,
            ActionGroupStyle::Tiles => 8,
        });
        let actions: Vec<_> = schema
            .actions_in_group(&group.id)
            .take(max_items)
            .collect();
        if actions.is_empty() {
            continue;
        }

        match group.style {
            ActionGroupStyle::Strip => {
                let header_lbl = gtk4::Label::builder()
                    .label(group.title.resolve(lang))
                    .xalign(0.0)
                    .build();
                header_lbl.add_css_class("caption");
                header_lbl.add_css_class("dim-label");
                tiles_box.append(&header_lbl);

                let row = gtk4::Box::builder()
                    .orientation(gtk4::Orientation::Horizontal)
                    .spacing(6)
                    .homogeneous(true)
                    .build();

                for action in actions {
                    let cd = snap
                        .as_ref()
                        .and_then(|s| s.action_cooldowns.get(&action.id).copied())
                        .unwrap_or(0);
                    let icon = action.emoji.as_deref().unwrap_or("★");
                    let name = action.name.resolve(lang);
                    let btn = if cd > 0 {
                        let b = gtk4::Button::with_label(&format!("{cd}s"));
                        b.add_css_class("numeric");
                        b.set_tooltip_text(Some(&format!("{name} · {cd}s")));
                        b.set_sensitive(false);
                        b
                    } else {
                        let b = gtk4::Button::with_label(icon);
                        b.set_tooltip_text(Some(name));
                        let win = window.clone();
                        let action_id = action.id.clone();
                        b.connect_clicked(move |_| {
                            if let Ok(IpcResponse::MinigameStarted {
                                session_token,
                                action_id,
                                ..
                            }) = whiskers_ipc::send_request(&IpcRequest::TriggerAction {
                                action_id: action_id.clone(),
                            }) {
                                let bin = resolve_sibling_binary("whiskers-ui");
                                let _ = Command::new(bin)
                                    .arg("--minigame")
                                    .arg(action_id)
                                    .arg("--session")
                                    .arg(session_token.to_string())
                                    .spawn();
                            }
                            win.close();
                        });
                        b
                    };
                    btn.add_css_class("quick-food-btn");
                    row.append(&btn);
                }
                tiles_box.append(&row);
            }
            ActionGroupStyle::Tiles => {
                if group.id != "care" {
                    let header_lbl = gtk4::Label::builder()
                        .label(group.title.resolve(lang))
                        .xalign(0.0)
                        .build();
                    header_lbl.add_css_class("caption");
                    header_lbl.add_css_class("dim-label");
                    tiles_box.append(&header_lbl);
                }

                for chunk in actions.chunks(4) {
                    let row = gtk4::Box::builder()
                        .orientation(gtk4::Orientation::Horizontal)
                        .spacing(6)
                        .homogeneous(true)
                        .build();
                    for action in chunk {
                        let is_active = action.mode == ActionMode::ToggleState
                            && active_sustained.as_deref() == Some(action.id.as_str());
                        let cd = if is_active {
                            0
                        } else {
                            snap.as_ref()
                                .and_then(|s| s.action_cooldowns.get(&action.id).copied())
                                .unwrap_or(0)
                        };
                        let label = if is_active {
                            action.display_active_short_name(lang)
                        } else {
                            action.display_short_name(lang)
                        };
                        let icon = if is_active {
                            "☀"
                        } else if action.mode == ActionMode::Minigame {
                            action.emoji.as_deref().unwrap_or("🎮")
                        } else {
                            action.emoji.as_deref().unwrap_or("★")
                        };
                        row.append(&make_tile(
                            icon,
                            label,
                            is_active,
                            cd,
                            IpcRequest::TriggerAction {
                                action_id: action.id.clone(),
                            },
                        ));
                    }
                    tiles_box.append(&row);
                }
            }
        }
    }

    // 3. Fixed Desktop Toys Row (Laser, Yarn Ball, Cardboard Box — unchanged)
    let toys_row = gtk4::Box::builder()
        .orientation(gtk4::Orientation::Horizontal)
        .spacing(7)
        .homogeneous(true)
        .build();
    toys_row.append(&make_tile(
        "🔴",
        tr(lang, TextKey::QuickTileLaser),
        laser_active,
        0,
        IpcRequest::ToggleLaser,
    ));
    toys_row.append(&make_tile(
        "🧶",
        tr(lang, TextKey::QuickTileYarn),
        ball_active,
        0,
        IpcRequest::SpawnBall,
    ));
    toys_row.append(&make_tile(
        "📦",
        tr(lang, TextKey::QuickTileBox),
        box_active,
        0,
        IpcRequest::ToggleBox,
    ));
    tiles_box.append(&toys_row);
    root.append(&tiles_box);

    // 4. Focus / Pomodoro Strip
    let pomo_phase = pomodoro
        .as_ref()
        .map(|p| p.phase)
        .unwrap_or(PomodoroPhase::Idle);
    if matches!(pomo_phase, PomodoroPhase::Idle) {
        let focus_btn =
            gtk4::Button::with_label(&format!("⏱  {}", tr(lang, TextKey::QuickFocusIdle)));
        let win = window.clone();
        focus_btn.connect_clicked(move |_| {
            let _ = whiskers_ipc::send_request(&IpcRequest::StartPomodoro {
                work_minutes: 25,
                break_minutes: 5,
            });
            win.close();
        });
        root.append(&focus_btn);
    } else {
        let focus_row = gtk4::Box::builder()
            .orientation(gtk4::Orientation::Horizontal)
            .spacing(6)
            .build();
        let remaining = pomodoro
            .as_ref()
            .map(|p| p.formatted_remaining())
            .unwrap_or_else(|| "00:00".into());
        let phase_txt = match pomo_phase {
            PomodoroPhase::Working => tr(lang, TextKey::QuickFocusWork),
            PomodoroPhase::Break => tr(lang, TextKey::QuickFocusBreak),
            PomodoroPhase::Paused { .. } => tr(lang, TextKey::QuickFocusPaused),
            PomodoroPhase::Idle => "",
        };
        let status_lbl = gtk4::Label::builder()
            .label(format!("{phase_txt} · {remaining}"))
            .hexpand(true)
            .xalign(0.0)
            .build();
        status_lbl.add_css_class("heading");
        focus_row.append(&status_lbl);

        let is_paused = matches!(pomo_phase, PomodoroPhase::Paused { .. });
        let toggle_btn = gtk4::Button::with_label(if is_paused { "▶" } else { "⏸" });
        {
            let win = window.clone();
            toggle_btn.connect_clicked(move |_| {
                let req = if is_paused {
                    IpcRequest::ResumePomodoro
                } else {
                    IpcRequest::PausePomodoro
                };
                let _ = whiskers_ipc::send_request(&req);
                win.close();
            });
        }
        let reset_btn = gtk4::Button::with_label("↺");
        {
            let win = window.clone();
            reset_btn.connect_clicked(move |_| {
                let _ = whiskers_ipc::send_request(&IpcRequest::ResetPomodoro);
                win.close();
            });
        }
        focus_row.append(&toggle_btn);
        focus_row.append(&reset_btn);
        root.append(&focus_row);
    }

    root.append(&gtk4::Separator::new(gtk4::Orientation::Horizontal));

    // 5. Compact Footer Toolbar
    let footer = gtk4::Box::builder()
        .orientation(gtk4::Orientation::Horizontal)
        .spacing(6)
        .build();

    let open_panel_btn = gtk4::Button::with_label(tr(lang, TextKey::QuickOpenPanel));
    open_panel_btn.add_css_class("suggested-action");
    open_panel_btn.set_hexpand(true);
    {
        let win = window.clone();
        open_panel_btn.connect_clicked(move |_| {
            let bin = resolve_sibling_binary("whiskers-ui");
            let _ = Command::new(bin).spawn();
            win.close();
        });
    }

    let hide_btn = gtk4::Button::with_label(if hidden { "👁" } else { "🙈" });
    hide_btn.set_tooltip_text(Some(tr(
        lang,
        if hidden {
            TextKey::ActionShow
        } else {
            TextKey::ActionHide
        },
    )));
    {
        let win = window.clone();
        hide_btn.connect_clicked(move |_| {
            let _ = whiskers_ipc::send_request(&IpcRequest::ToggleHidden);
            win.close();
        });
    }

    let quit_btn = gtk4::Button::with_label("⏻");
    quit_btn.add_css_class("destructive-action");
    quit_btn.set_tooltip_text(Some(tr(lang, TextKey::ActionShutdownPet)));
    {
        let win = window.clone();
        quit_btn.connect_clicked(move |_| {
            let _ = whiskers_ipc::send_request(&IpcRequest::Shutdown);
            win.close();
        });
    }

    footer.append(&open_panel_btn);
    footer.append(&hide_btn);
    footer.append(&quit_btn);
    root.append(&footer);

    let toolbar = adw::ToolbarView::new();
    toolbar.add_top_bar(&header);
    toolbar.set_content(Some(&root));
    window.set_content(Some(&toolbar));

    let key_ctrl = gtk4::EventControllerKey::new();
    {
        let win = window.clone();
        key_ctrl.connect_key_pressed(move |_, key, _, _| {
            if key == gtk4::gdk::Key::Escape {
                win.close();
                gtk4::glib::Propagation::Stop
            } else {
                gtk4::glib::Propagation::Proceed
            }
        });
    }
    window.add_controller(key_ctrl);

    window.present();
}
