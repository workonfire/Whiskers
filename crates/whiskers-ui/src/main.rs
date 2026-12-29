mod about;
mod care_tab;
mod focus_tab;
mod gtk_util;
mod locale;
mod minigames;
mod panel;
mod preview_loader;
mod settings_tab;
mod shop_tab;
mod updater;

use gtk4::prelude::*;
use gtk4::{gio, glib};
use libadwaita as adw;
use whiskers_core::{Language, load_state};
use whiskers_ipc::{IpcRequest, IpcResponse};

use crate::gtk_util::APP_ID;

const MINIGAME_APP_ID: &str = "eu.wzium.Whiskers.Minigame";

fn configure_app_icon() {
    if let Some(display) = gtk4::gdk::Display::default() {
        let theme = gtk4::IconTheme::for_display(&display);
        for dir in whiskers_assets::icon_theme_search_dirs() {
            theme.add_search_path(dir);
        }
    }
    gtk4::Window::set_default_icon_name(APP_ID);
}

fn resolve_initial_language() -> Language {
    let settings = match whiskers_ipc::send_request(&IpcRequest::GetSnapshot) {
        Ok(IpcResponse::Snapshot(snap)) => snap.settings,
        _ => load_state().map(|s| s.settings).unwrap_or_default(),
    };
    settings.resolved_language()
}

fn main() {
    locale::init();

    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("info")),
        )
        .init();

    let initial_lang = resolve_initial_language();
    locale::apply_gtk_language(initial_lang);

    let args: Vec<String> = std::env::args().collect();
    let minigame_arg = args
        .windows(2)
        .find(|w| w[0] == "--minigame")
        .map(|w| w[1].clone());
    let session_arg = args
        .windows(2)
        .find(|w| w[0] == "--session")
        .and_then(|w| w[1].parse::<u64>().ok());

    if let (Some(action_id), Some(session_token)) = (minigame_arg, session_arg) {
        let app = adw::Application::builder()
            .application_id(MINIGAME_APP_ID)
            .build();
        app.connect_startup(move |_| {
            locale::reapply_after_gtk_init(initial_lang);
            configure_app_icon();
        });
        app.connect_activate(move |app| {
            minigames::build_standalone_minigame_window(app, action_id.clone(), session_token);
        });
        app.run_with_args::<&str>(&[]);
    } else {
        let app = adw::Application::builder()
            .application_id(APP_ID)
            .flags(gio::ApplicationFlags::HANDLES_COMMAND_LINE)
            .build();
        app.connect_startup(move |_| {
            locale::reapply_after_gtk_init(initial_lang);
            configure_app_icon();
        });
        app.connect_activate(|app| panel::build_main_window(app, false));
        app.connect_command_line(|app, cmdline| {
            let open_settings = cmdline
                .arguments()
                .iter()
                .any(|arg| arg.to_str() == Some("--settings"));
            panel::build_main_window(app, open_settings);
            glib::ExitCode::SUCCESS
        });
        app.run();
    }
}
