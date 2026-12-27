use std::process::{Child, Command};

use whiskers_core::{Language, MAX_PET_SCALE, MIN_PET_SCALE};
use whiskers_platform::{BackendKind, resolve_sibling_binary};

pub(crate) struct CliArgs {
    pub(crate) character: Option<String>,
    pub(crate) skin: Option<String>,
    pub(crate) scale: Option<f32>,
    pub(crate) language: Option<Language>,
    pub(crate) backend: Option<BackendKind>,
    pub(crate) monitor: Option<Option<String>>,
    pub(crate) max_frames: Option<u64>,
}

pub(crate) fn parse_args() -> CliArgs {
    let mut character = None;
    let mut skin = None;
    let mut scale = None;
    let mut language = None;
    let mut backend = None;
    let mut monitor = None;
    let mut max_frames = None;

    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--character" => {
                if let Some(val) = args.next() {
                    if !val.trim().is_empty() {
                        character = Some(val);
                    }
                }
            }
            "--skin" => {
                if let Some(val) = args.next() {
                    if !val.trim().is_empty() {
                        skin = Some(val);
                    }
                }
            }
            "--scale" => {
                if let Some(val) = args.next().and_then(|v| v.parse::<f32>().ok()) {
                    scale = Some(val.clamp(MIN_PET_SCALE, MAX_PET_SCALE));
                }
            }
            "--lang" => {
                if let Some(val) = args.next().and_then(|v| Language::from_code(&v)) {
                    language = Some(val);
                }
            }
            "--backend" => {
                if let Some(val) = args.next().and_then(|v| BackendKind::parse_override(&v)) {
                    backend = Some(val);
                }
            }
            "--monitor" => {
                if let Some(val) = args.next() {
                    let trimmed = val.trim();
                    if trimmed.eq_ignore_ascii_case("primary")
                        || trimmed.eq_ignore_ascii_case("auto")
                    {
                        monitor = Some(None);
                    } else if !trimmed.is_empty() {
                        monitor = Some(Some(trimmed.to_string()));
                    }
                }
            }
            "--max-frames" => {
                if let Some(val) = args.next().and_then(|v| v.parse::<u64>().ok()) {
                    max_frames = Some(val);
                }
            }
            "--help" | "-h" => {
                println!(
                    "whiskers-pet — lightweight desktop pet daemon\n\n\
                     OPTIONS:\n\
                       --character <id>       Character ID (default: saved or catboy)\n\
                       --skin <id>            Skin ID for the selected character\n\
                       --scale <0.5..4.0>     Character scale (default: saved or 1.0)\n\
                       --lang <en|pl>         Language (default: saved or en)\n\
                       --backend <name>       wayland-layer | gnome-wayland | x11 | windows | headless\n\
                       --monitor <id|primary> Target monitor connector/ID (default: primary)\n\
                       --max-frames <N>       Exit after N frames (useful for automated tests)"
                );
                std::process::exit(0);
            }
            _ => {}
        }
    }

    CliArgs {
        character,
        skin,
        scale,
        language,
        backend,
        monitor,
        max_frames,
    }
}

pub(crate) fn reap_finished_children(children: &mut Vec<Child>) {
    children.retain_mut(|child| matches!(child.try_wait(), Ok(None)));
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum UiLaunchMode {
    Panel,
    QuickMenu,
    Settings,
    Minigame {
        session_token: u64,
        action_id: String,
    },
}

pub(crate) fn launch_ui(mode: UiLaunchMode, ui_children: &mut Vec<Child>) {
    reap_finished_children(ui_children);
    let bin = resolve_sibling_binary("whiskers-ui");
    let mut cmd = Command::new(&bin);
    match mode {
        UiLaunchMode::Panel => {}
        UiLaunchMode::QuickMenu => {
            cmd.arg("--quick-menu");
        }
        UiLaunchMode::Settings => {
            cmd.arg("--settings");
        }
        UiLaunchMode::Minigame {
            session_token,
            action_id,
        } => {
            cmd.arg("--minigame")
                .arg(action_id)
                .arg("--session")
                .arg(session_token.to_string());
        }
    }
    match cmd.spawn() {
        Ok(child) => ui_children.push(child),
        Err(err) => {
            tracing::warn!("Failed to launch whiskers-ui ({}): {err}", bin.display());
        }
    }
}
