mod audio;
mod cli;
mod daemon;
mod gfx;
mod ipc_server;
mod pacing;
mod quick_menu;
mod renderer;
mod text;
mod tray;

#[cfg(test)]
mod tests;

pub use ipc_server::DaemonCommand;

fn main() {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("info,pulseaudio=off")),
        )
        .init();

    let cli = cli::parse_args();
    daemon::DaemonApp::init(cli).run();
}
