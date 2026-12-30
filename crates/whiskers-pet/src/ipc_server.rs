use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
    mpsc::{self, Sender},
};
use std::time::Duration;

use whiskers_assets::ResolvedCharacter;
use whiskers_core::{PetSettings, ShopCategory, SoundId};
use whiskers_ipc::{IpcRequest, IpcResponse, PetSnapshot};

use crate::quick_menu::QuickMenuAction;

pub enum DaemonCommand {
    TriggerAction {
        action_id: String,
        launch_minigame_ui: bool,
        reply: Option<Sender<IpcResponse>>,
    },
    CompleteMinigame {
        session_token: u64,
        action_id: String,
        score: f32,
        reply: Sender<IpcResponse>,
    },
    PlaySound(SoundId),
    ToggleLaser,
    ToggleBall,
    ToggleBox,
    StartPomodoro { work_minutes: u32, break_minutes: u32 },
    PausePomodoro,
    ResumePomodoro,
    ResetPomodoro,
    SelectCharacter {
        character_id: String,
        skin_id: Option<String>,
        reply: Option<Sender<Result<(), String>>>,
    },
    SelectSkin {
        skin_id: String,
        reply: Option<Sender<Result<(), String>>>,
    },
    SetCharacterName {
        character_id: String,
        name: Option<String>,
    },
    CharacterLoaded {
        generation: u64,
        character: Box<ResolvedCharacter>,
        reply: Option<Sender<Result<(), String>>>,
    },
    BuyItem {
        category: Option<ShopCategory>,
        item_id: String,
        reply: Sender<Result<(), String>>,
    },
    ToggleHidden,
    SelectMonitor(Option<String>),
    UpdateSettings(PetSettings),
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
        QuickMenuAction::ToggleBall => DaemonCommand::ToggleBall,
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

const IPC_REPLY_TIMEOUT: Duration = Duration::from_secs(2);
const IPC_CHAR_LOAD_TIMEOUT: Duration = Duration::from_secs(5);

pub(crate) fn request_daemon<T>(
    tx: &Sender<DaemonCommand>,
    timeout: Duration,
    make_cmd: impl FnOnce(Sender<T>) -> DaemonCommand,
    map_reply: impl FnOnce(T) -> IpcResponse,
) -> IpcResponse {
    let (rtx, rrx) = mpsc::channel();
    if tx.send(make_cmd(rtx)).is_err() {
        return IpcResponse::Error {
            message: "daemon shutting down".into(),
        };
    }
    match rrx.recv_timeout(timeout) {
        Ok(val) => map_reply(val),
        Err(mpsc::RecvTimeoutError::Disconnected) => IpcResponse::Error {
            message: "daemon shutting down".into(),
        },
        Err(mpsc::RecvTimeoutError::Timeout) => IpcResponse::Error {
            message: "timeout".into(),
        },
    }
}

fn map_unit_result(res: Result<(), String>) -> IpcResponse {
    match res {
        Ok(()) => IpcResponse::Ok,
        Err(message) => IpcResponse::Error { message },
    }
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
                    IpcRequest::GetSnapshot => request_daemon(
                        &tx,
                        IPC_REPLY_TIMEOUT,
                        |reply| DaemonCommand::GetSnapshot { reply },
                        IpcResponse::Snapshot,
                    ),
                    IpcRequest::TriggerAction { action_id } => request_daemon(
                        &tx,
                        IPC_REPLY_TIMEOUT,
                        |reply| DaemonCommand::TriggerAction {
                            action_id,
                            launch_minigame_ui: false,
                            reply: Some(reply),
                        },
                        |resp| resp,
                    ),
                    IpcRequest::CompleteMinigame {
                        session_token,
                        action_id,
                        score,
                    } => request_daemon(
                        &tx,
                        IPC_REPLY_TIMEOUT,
                        |reply| DaemonCommand::CompleteMinigame {
                            session_token,
                            action_id,
                            score,
                            reply,
                        },
                        |resp| resp,
                    ),
                    IpcRequest::PlaySound { sound } => {
                        let _ = tx.send(DaemonCommand::PlaySound(sound));
                        IpcResponse::Ok
                    }
                    IpcRequest::ToggleLaser => {
                        let _ = tx.send(DaemonCommand::ToggleLaser);
                        IpcResponse::Ok
                    }
                    IpcRequest::ToggleBall => {
                        let _ = tx.send(DaemonCommand::ToggleBall);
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
                    } => request_daemon(
                        &tx,
                        IPC_CHAR_LOAD_TIMEOUT,
                        |reply| DaemonCommand::SelectCharacter {
                            character_id,
                            skin_id,
                            reply: Some(reply),
                        },
                        map_unit_result,
                    ),
                    IpcRequest::SelectSkin { skin_id } => request_daemon(
                        &tx,
                        IPC_CHAR_LOAD_TIMEOUT,
                        |reply| DaemonCommand::SelectSkin {
                            skin_id,
                            reply: Some(reply),
                        },
                        map_unit_result,
                    ),
                    IpcRequest::SetCharacterName { character_id, name } => {
                        let _ = tx.send(DaemonCommand::SetCharacterName { character_id, name });
                        IpcResponse::Ok
                    }
                    IpcRequest::BuyItem { category, item_id } => request_daemon(
                        &tx,
                        IPC_REPLY_TIMEOUT,
                        |reply| DaemonCommand::BuyItem {
                            category,
                            item_id,
                            reply,
                        },
                        map_unit_result,
                    ),
                    IpcRequest::ToggleHidden => {
                        let _ = tx.send(DaemonCommand::ToggleHidden);
                        IpcResponse::Ok
                    }
                    IpcRequest::UpdateSettings { settings } => {
                        let _ = tx.send(DaemonCommand::UpdateSettings(settings));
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
