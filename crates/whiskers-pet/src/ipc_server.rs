use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
    mpsc::{self, Sender},
};
use std::time::Duration;

use whiskers_assets::ResolvedCharacter;
use whiskers_core::{FoodKind, Language, PetSettings, ShopCategory};
use whiskers_ipc::{IpcRequest, IpcResponse, PetSnapshot};

use crate::quick_menu::QuickMenuAction;

pub enum DaemonCommand {
    TriggerAction {
        action_id: String,
        launch_minigame_ui: bool,
        reply: Option<Sender<IpcResponse>>,
    },
    StopSustainedAction,
    CompleteMinigame {
        session_token: u64,
        action_id: String,
        score: f32,
        reply: Sender<IpcResponse>,
    },
    Feed(FoodKind),
    Pet,
    Sleep,
    Wake,
    Groom { bath: bool },
    ToggleLaser,
    SpawnBall,
    ToggleBox,
    StartPomodoro { work_minutes: u32, break_minutes: u32 },
    PausePomodoro,
    ResumePomodoro,
    ResetPomodoro,
    SelectCharacter {
        character_id: String,
        skin_id: Option<String>,
    },
    SelectSkin(String),
    SetCharacterName {
        character_id: String,
        name: Option<String>,
    },
    CharacterLoaded {
        generation: u64,
        character: Box<ResolvedCharacter>,
    },
    BuyItem {
        category: Option<ShopCategory>,
        item_id: String,
        reply: Sender<Result<(), String>>,
    },
    EquipItem {
        category: Option<ShopCategory>,
        item_id: String,
        reply: Sender<Result<(), String>>,
    },
    SetHidden(bool),
    ToggleHidden,
    SetLanguage(Language),
    SelectMonitor(Option<String>),
    UpdateSettings(PetSettings),
    MoveTo(i32, i32),
    GetSnapshot {
        reply: Sender<PetSnapshot>,
    },
    OpenPanel,
    OpenSettings,
    OpenQuickMenu,
    Shutdown,
}

pub(crate) fn dispatch_quick_menu_action(action: QuickMenuAction, cmd_tx: &Sender<DaemonCommand>) {
    let cmd = match action {
        QuickMenuAction::TriggerAction(action_id) => DaemonCommand::TriggerAction {
            action_id,
            launch_minigame_ui: true,
            reply: None,
        },
        QuickMenuAction::ToggleLaser => DaemonCommand::ToggleLaser,
        QuickMenuAction::SpawnBall => DaemonCommand::SpawnBall,
        QuickMenuAction::ToggleBox => DaemonCommand::ToggleBox,
        QuickMenuAction::StartPomodoro => DaemonCommand::StartPomodoro {
            work_minutes: 25,
            break_minutes: 5,
        },
        QuickMenuAction::PausePomodoro => DaemonCommand::PausePomodoro,
        QuickMenuAction::ResumePomodoro => DaemonCommand::ResumePomodoro,
        QuickMenuAction::ResetPomodoro => DaemonCommand::ResetPomodoro,
        QuickMenuAction::ToggleHidden => DaemonCommand::ToggleHidden,
        QuickMenuAction::OpenPanel => DaemonCommand::OpenPanel,
        QuickMenuAction::Shutdown => DaemonCommand::Shutdown,
    };
    let _ = cmd_tx.send(cmd);
}

pub(crate) fn spawn_ipc_thread(cmd_tx: Sender<DaemonCommand>, running: Arc<AtomicBool>) {
    std::thread::Builder::new()
        .name("whiskers-ipc".into())
        .spawn(move || {
            let server = match whiskers_ipc::IpcServer::bind() {
                Ok(s) => s,
                Err(err) => {
                    tracing::warn!("Could not bind IPC socket ({err}); continuing without IPC");
                    return;
                }
            };
            tracing::info!(
                socket = %whiskers_ipc::default_socket_path().display(),
                "IPC server listening"
            );

            while running.load(Ordering::Relaxed) {
                let Ok(stream) = server.accept_next() else {
                    continue;
                };
                if !running.load(Ordering::Relaxed) {
                    break;
                }
                let tx = cmd_tx.clone();
                let running_ref = Arc::clone(&running);

                let _ = whiskers_ipc::handle_connection(stream, |req| match req {
                    IpcRequest::Ping => IpcResponse::Pong {
                        version: env!("CARGO_PKG_VERSION").to_string(),
                    },
                    IpcRequest::GetSnapshot => {
                        let (rtx, rrx) = mpsc::channel();
                        if tx.send(DaemonCommand::GetSnapshot { reply: rtx }).is_err() {
                            return IpcResponse::Error {
                                message: "daemon shutting down".into(),
                            };
                        }
                        match rrx.recv_timeout(Duration::from_secs(2)) {
                            Ok(snap) => IpcResponse::Snapshot(snap),
                            Err(_) => IpcResponse::Error {
                                message: "timeout".into(),
                            },
                        }
                    }
                    IpcRequest::TriggerAction { action_id } => {
                        let (rtx, rrx) = mpsc::channel();
                        if tx
                            .send(DaemonCommand::TriggerAction {
                                action_id,
                                launch_minigame_ui: false,
                                reply: Some(rtx),
                            })
                            .is_err()
                        {
                            return IpcResponse::Error {
                                message: "daemon shutting down".into(),
                            };
                        }
                        match rrx.recv_timeout(Duration::from_secs(2)) {
                            Ok(resp) => resp,
                            Err(_) => IpcResponse::Error {
                                message: "timeout".into(),
                            },
                        }
                    }
                    IpcRequest::StopSustainedAction => {
                        let _ = tx.send(DaemonCommand::StopSustainedAction);
                        IpcResponse::Ok
                    }
                    IpcRequest::CompleteMinigame {
                        session_token,
                        action_id,
                        score,
                    } => {
                        let (rtx, rrx) = mpsc::channel();
                        if tx
                            .send(DaemonCommand::CompleteMinigame {
                                session_token,
                                action_id,
                                score,
                                reply: rtx,
                            })
                            .is_err()
                        {
                            return IpcResponse::Error {
                                message: "daemon shutting down".into(),
                            };
                        }
                        match rrx.recv_timeout(Duration::from_secs(2)) {
                            Ok(resp) => resp,
                            Err(_) => IpcResponse::Error {
                                message: "timeout".into(),
                            },
                        }
                    }
                    IpcRequest::Feed { food } => {
                        let _ = tx.send(DaemonCommand::Feed(food));
                        IpcResponse::Ok
                    }
                    IpcRequest::Pet => {
                        let _ = tx.send(DaemonCommand::Pet);
                        IpcResponse::Ok
                    }
                    IpcRequest::Sleep => {
                        let _ = tx.send(DaemonCommand::Sleep);
                        IpcResponse::Ok
                    }
                    IpcRequest::Wake => {
                        let _ = tx.send(DaemonCommand::Wake);
                        IpcResponse::Ok
                    }
                    IpcRequest::Groom { bath } => {
                        let _ = tx.send(DaemonCommand::Groom { bath });
                        IpcResponse::Ok
                    }
                    IpcRequest::ToggleLaser => {
                        let _ = tx.send(DaemonCommand::ToggleLaser);
                        IpcResponse::Ok
                    }
                    IpcRequest::SpawnBall => {
                        let _ = tx.send(DaemonCommand::SpawnBall);
                        IpcResponse::Ok
                    }
                    IpcRequest::ToggleBox => {
                        let _ = tx.send(DaemonCommand::ToggleBox);
                        IpcResponse::Ok
                    }
                    IpcRequest::StartPomodoro {
                        work_minutes,
                        break_minutes,
                    } => {
                        let _ = tx.send(DaemonCommand::StartPomodoro {
                            work_minutes,
                            break_minutes,
                        });
                        IpcResponse::Ok
                    }
                    IpcRequest::PausePomodoro => {
                        let _ = tx.send(DaemonCommand::PausePomodoro);
                        IpcResponse::Ok
                    }
                    IpcRequest::ResumePomodoro => {
                        let _ = tx.send(DaemonCommand::ResumePomodoro);
                        IpcResponse::Ok
                    }
                    IpcRequest::ResetPomodoro => {
                        let _ = tx.send(DaemonCommand::ResetPomodoro);
                        IpcResponse::Ok
                    }
                    IpcRequest::SelectCharacter {
                        character_id,
                        skin_id,
                    } => {
                        let _ = tx.send(DaemonCommand::SelectCharacter {
                            character_id,
                            skin_id,
                        });
                        IpcResponse::Ok
                    }
                    IpcRequest::SelectSkin { skin_id } => {
                        let _ = tx.send(DaemonCommand::SelectSkin(skin_id));
                        IpcResponse::Ok
                    }
                    IpcRequest::SetCharacterName { character_id, name } => {
                        let _ = tx.send(DaemonCommand::SetCharacterName { character_id, name });
                        IpcResponse::Ok
                    }
                    IpcRequest::BuyItem { category, item_id } => {
                        let (rtx, rrx) = mpsc::channel();
                        let _ = tx.send(DaemonCommand::BuyItem {
                            category,
                            item_id,
                            reply: rtx,
                        });
                        match rrx.recv_timeout(Duration::from_secs(2)) {
                            Ok(Ok(())) => IpcResponse::Ok,
                            Ok(Err(message)) => IpcResponse::Error { message },
                            Err(_) => IpcResponse::Error {
                                message: "timeout".into(),
                            },
                        }
                    }
                    IpcRequest::EquipItem { category, item_id } => {
                        let (rtx, rrx) = mpsc::channel();
                        let _ = tx.send(DaemonCommand::EquipItem {
                            category,
                            item_id,
                            reply: rtx,
                        });
                        match rrx.recv_timeout(Duration::from_secs(2)) {
                            Ok(Ok(())) => IpcResponse::Ok,
                            Ok(Err(message)) => IpcResponse::Error { message },
                            Err(_) => IpcResponse::Error {
                                message: "timeout".into(),
                            },
                        }
                    }
                    IpcRequest::SetHidden { hidden } => {
                        let _ = tx.send(DaemonCommand::SetHidden(hidden));
                        IpcResponse::Ok
                    }
                    IpcRequest::ToggleHidden => {
                        let _ = tx.send(DaemonCommand::ToggleHidden);
                        IpcResponse::Ok
                    }
                    IpcRequest::SetLanguage { language } => {
                        let _ = tx.send(DaemonCommand::SetLanguage(language));
                        IpcResponse::Ok
                    }
                    IpcRequest::SelectMonitor { monitor } => {
                        let _ = tx.send(DaemonCommand::SelectMonitor(monitor));
                        IpcResponse::Ok
                    }
                    IpcRequest::UpdateSettings { settings } => {
                        let _ = tx.send(DaemonCommand::UpdateSettings(settings));
                        IpcResponse::Ok
                    }
                    IpcRequest::MoveTo { x, y } => {
                        let _ = tx.send(DaemonCommand::MoveTo(x, y));
                        IpcResponse::Ok
                    }
                    IpcRequest::Shutdown => {
                        running_ref.store(false, Ordering::Relaxed);
                        let _ = tx.send(DaemonCommand::Shutdown);
                        IpcResponse::Ok
                    }
                });
            }
        })
        .ok();
}
