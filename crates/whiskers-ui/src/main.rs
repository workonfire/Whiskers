mod care_tab;
mod focus_tab;
mod minigames;
mod panel;
mod preview_loader;
mod quick_menu;
mod settings_tab;
mod shop_tab;

use gtk4::prelude::*;
use gtk4::{gio, glib};
use libadwaita as adw;

const APP_ID: &str = "eu.wzium.Whiskers";
const QUICK_MENU_APP_ID: &str = "eu.wzium.Whiskers.QuickMenu";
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

pub(crate) fn present_existing_window(app: &adw::Application) -> bool {
    if let Some(window) = app
        .active_window()
        .or_else(|| app.windows().into_iter().next())
    {
        window.present();
        true
    } else {
        false
    }
}

fn main() {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("info")),
        )
        .init();

    let args: Vec<String> = std::env::args().collect();
    let is_quick_menu = args.iter().any(|a| a == "--quick-menu");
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
        app.connect_startup(|_| configure_app_icon());
        app.connect_activate(move |app| {
            minigames::build_standalone_minigame_window(app, action_id.clone(), session_token);
        });
        app.run_with_args::<&str>(&[]);
    } else if is_quick_menu {
        let app = adw::Application::builder()
            .application_id(QUICK_MENU_APP_ID)
            .build();
        app.connect_startup(|_| configure_app_icon());
        app.connect_activate(quick_menu::build_quick_menu);
        app.run_with_args::<&str>(&[]);
    } else {
        let app = adw::Application::builder()
            .application_id(APP_ID)
            .flags(gio::ApplicationFlags::HANDLES_COMMAND_LINE)
            .build();
        app.connect_startup(|_| configure_app_icon());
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
