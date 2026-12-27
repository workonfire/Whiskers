use std::collections::BTreeMap;
use std::io::{BufRead, BufReader, Write};
use std::path::PathBuf;

#[cfg(unix)]
use interprocess::local_socket::{GenericFilePath, ToFsName};
#[cfg(windows)]
use interprocess::local_socket::{GenericNamespaced, ToNsName};
use interprocess::local_socket::{Listener, ListenerOptions, Stream, prelude::*};
use serde::{Deserialize, Serialize};
use thiserror::Error;
use whiskers_core::{
    CareCooldowns, CareSchema, CareStats, EconomyState, Facing, FoodKind, Language, MinigameSpec,
    MonitorInfo, PetSettings, PetState, PomodoroSnapshot, ShopCategory, ShopItemInfo, ToySnapshot,
};

#[derive(Debug, Error)]
pub enum IpcError {
    #[error("IPC I/O error: {0}")]
    Io(#[from] std::io::Error),
    #[error("IPC serialization error: {0}")]
    Json(#[from] serde_json::Error),
    #[error("IPC connection closed unexpectedly")]
    Closed,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum IpcRequest {
    Ping,
    GetSnapshot,
    /// Triggers any declarative care action (`Instant`, `ToggleState`, or `Minigame`) by ID.
    TriggerAction { action_id: String },
    /// Exits any currently active `ToggleState` action (e.g. waking up).
    StopSustainedAction,
    /// Submits a completed mini-game session result (one-shot `session_token`, `score` in `0.0..=1.0`).
    CompleteMinigame {
        session_token: u64,
        action_id: String,
        score: f32,
    },
    Feed { food: FoodKind },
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
    SelectSkin { skin_id: String },
    SetCharacterName {
        character_id: String,
        name: Option<String>,
    },
    BuyItem {
        #[serde(default)]
        category: Option<ShopCategory>,
        item_id: String,
    },
    EquipItem {
        #[serde(default)]
        category: Option<ShopCategory>,
        item_id: String,
    },
    SetHidden { hidden: bool },
    ToggleHidden,
    SetLanguage { language: Language },
    SelectMonitor { monitor: Option<String> },
    UpdateSettings { settings: PetSettings },
    MoveTo { x: i32, y: i32 },
    Shutdown,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct PetSnapshot {
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
    pub state: PetState,
    pub facing: Facing,
    pub stats: CareStats,
    #[serde(default)]
    pub care_cooldowns: CareCooldowns,
    /// Active character's declarative care schema (needs, named action groups, actions, hooks, mini-games).
    #[serde(default)]
    pub care_schema: CareSchema,
    /// Current need values (`0.0..=100.0`) keyed by `need.id`.
    #[serde(default)]
    pub needs: BTreeMap<String, f32>,
    /// Remaining action cooldowns (in whole seconds) keyed by `action.id`.
    #[serde(default)]
    pub action_cooldowns: BTreeMap<String, u32>,
    /// Currently active `ToggleState` action ID (e.g. `"sleep"` or `"read_wiki"`), if any.
    #[serde(default)]
    pub active_sustained_action: Option<String>,
    pub settings: PetSettings,
    pub shop_catalog: Vec<ShopItemInfo>,
    pub hidden: bool,
    pub auto_hidden_fullscreen: bool,
    pub pomodoro: PomodoroSnapshot,
    pub toys: ToySnapshot,
    pub economy: EconomyState,
    pub backend: String,
    pub gnome_helper_active: bool,
    #[serde(default)]
    pub monitors: Vec<MonitorInfo>,
    #[serde(default)]
    pub active_monitor_id: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum IpcResponse {
    Pong { version: String },
    Snapshot(PetSnapshot),
    MinigameStarted {
        session_token: u64,
        character_id: String,
        action_id: String,
        minigame: MinigameSpec,
    },
    MinigameCompleted {
        action_id: String,
        minigame_id: String,
        score: f32,
        coins_earned: u32,
        applied_effects: BTreeMap<String, f32>,
    },
    Ok,
    Error { message: String },
}

/// Returns the platform-appropriate socket path (Linux) or pipe namespace name (Windows).
pub fn default_socket_path() -> PathBuf {
    #[cfg(unix)]
    {
        if let Ok(runtime_dir) = std::env::var("XDG_RUNTIME_DIR") {
            let mut p = PathBuf::from(runtime_dir);
            p.push("whiskers-pet.sock");
            return p;
        }
        PathBuf::from("/tmp/whiskers-pet.sock")
    }
    #[cfg(windows)]
    {
        PathBuf::from("whiskers-pet.pipe")
    }
}

pub struct IpcServer {
    listener: Listener,
}

impl IpcServer {
    pub fn bind() -> Result<Self, IpcError> {
        Ok(Self {
            listener: bind_server()?,
        })
    }

    pub fn accept_next(&self) -> Result<Stream, IpcError> {
        Ok(self.listener.accept()?)
    }
}

pub fn bind_server() -> Result<Listener, IpcError> {
    #[cfg(unix)]
    {
        let path = default_socket_path();
        if path.exists() {
            let _ = std::fs::remove_file(&path);
        }
        let name = path.to_fs_name::<GenericFilePath>()?;
        Ok(ListenerOptions::new().name(name).create_sync()?)
    }
    #[cfg(windows)]
    {
        let name = "whiskers-pet.pipe".to_ns_name::<GenericNamespaced>()?;
        Ok(ListenerOptions::new().name(name).create_sync()?)
    }
}

pub fn send_request(req: &IpcRequest) -> Result<IpcResponse, IpcError> {
    let mut stream = connect_stream()?;
    write_json_line(&mut stream, req)?;
    read_json_line(&mut stream)
}

fn connect_stream() -> Result<Stream, IpcError> {
    #[cfg(unix)]
    {
        let path = default_socket_path();
        let name = path.to_fs_name::<GenericFilePath>()?;
        Ok(Stream::connect(name)?)
    }
    #[cfg(windows)]
    {
        let name = "whiskers-pet.pipe".to_ns_name::<GenericNamespaced>()?;
        Ok(Stream::connect(name)?)
    }
}

pub fn write_json_line<W: Write, T: Serialize>(writer: &mut W, value: &T) -> Result<(), IpcError> {
    let mut line = serde_json::to_string(value)?;
    line.push('\n');
    writer.write_all(line.as_bytes())?;
    writer.flush()?;
    Ok(())
}

pub fn read_json_line<R: std::io::Read, T: for<'de> Deserialize<'de>>(
    reader: R,
) -> Result<T, IpcError> {
    let mut buf_reader = BufReader::new(reader);
    let mut line = String::new();
    let read = buf_reader.read_line(&mut line)?;
    if read == 0 {
        return Err(IpcError::Closed);
    }
    Ok(serde_json::from_str(line.trim())?)
}

/// Handles a single incoming IPC client connection on a `Stream`.
pub fn handle_connection<F>(mut stream: Stream, handler: F) -> Result<(), IpcError>
where
    F: FnOnce(IpcRequest) -> IpcResponse,
{
    let req: IpcRequest = read_json_line(&mut stream)?;
    let resp = handler(req);
    write_json_line(&mut stream, &resp)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn set_character_name_request_roundtrips_json() {
        let set_req = IpcRequest::SetCharacterName {
            character_id: "kitten".into(),
            name: Some("Mruczek".into()),
        };
        let encoded = serde_json::to_string(&set_req).unwrap();
        let decoded: IpcRequest = serde_json::from_str(&encoded).unwrap();
        assert_eq!(decoded, set_req);

        let clear_req = IpcRequest::SetCharacterName {
            character_id: "kitten".into(),
            name: None,
        };
        let encoded = serde_json::to_string(&clear_req).unwrap();
        let decoded: IpcRequest = serde_json::from_str(&encoded).unwrap();
        assert_eq!(decoded, clear_req);
    }

    #[test]
    fn declarative_action_and_minigame_ipc_messages_roundtrip_json() {
        use whiskers_core::{LocalizedText, MinigameConfig, TimingBarParams};

        let trigger = IpcRequest::TriggerAction {
            action_id: "pacman_syu".into(),
        };
        let encoded = serde_json::to_string(&trigger).unwrap();
        assert_eq!(serde_json::from_str::<IpcRequest>(&encoded).unwrap(), trigger);

        let complete = IpcRequest::CompleteMinigame {
            session_token: 42,
            action_id: "reflector".into(),
            score: 0.75,
        };
        let encoded = serde_json::to_string(&complete).unwrap();
        assert_eq!(
            serde_json::from_str::<IpcRequest>(&encoded).unwrap(),
            complete
        );

        let started = IpcResponse::MinigameStarted {
            session_token: 42,
            character_id: "arch".into(),
            action_id: "reflector".into(),
            minigame: MinigameSpec {
                id: "mirror_ping".into(),
                title: LocalizedText::plain("Reflector"),
                instruction: None,
                accent_color: "#1793D1".into(),
                min_effects: BTreeMap::new(),
                max_effects: [("mirrors".into(), 30.0)].into_iter().collect(),
                min_coins: 2,
                max_coins: 12,
                sound_win: None,
                sound_fail: None,
                config: MinigameConfig::TimingBar {
                    params: TimingBarParams::default(),
                },
            },
        };
        let encoded = serde_json::to_string(&started).unwrap();
        assert_eq!(
            serde_json::from_str::<IpcResponse>(&encoded).unwrap(),
            started
        );

        let completed = IpcResponse::MinigameCompleted {
            action_id: "reflector".into(),
            minigame_id: "mirror_ping".into(),
            score: 0.75,
            coins_earned: 10,
            applied_effects: [("mirrors".into(), 22.5)].into_iter().collect(),
        };
        let encoded = serde_json::to_string(&completed).unwrap();
        assert_eq!(
            serde_json::from_str::<IpcResponse>(&encoded).unwrap(),
            completed
        );
    }
}
