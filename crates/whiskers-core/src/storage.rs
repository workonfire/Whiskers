use std::path::PathBuf;

use directories::ProjectDirs;

use crate::care::{SAVE_VERSION, SaveData, unix_now};

pub fn project_dirs() -> Option<ProjectDirs> {
    ProjectDirs::from("eu", "wzium", "Whiskers")
}

pub fn state_file_path() -> Option<PathBuf> {
    Some(project_dirs()?.data_dir().join("state.json"))
}

pub fn load_state() -> Option<SaveData> {
    let path = state_file_path()?;
    load_state_from_path(&path)
}

pub fn save_state(data: &SaveData) -> std::io::Result<()> {
    let Some(path) = state_file_path() else {
        return Ok(());
    };
    save_state_to_path(&path, data)
}

pub fn load_state_from_path(path: &std::path::Path) -> Option<SaveData> {
    let raw = std::fs::read_to_string(path).ok()?;
    let mut parsed: SaveData = serde_json::from_str(&raw).ok()?;
    if parsed.version != SAVE_VERSION {
        return None;
    }
    parsed.sanitize();
    Some(parsed)
}

pub fn save_state_to_path(path: &std::path::Path, data: &SaveData) -> std::io::Result<()> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let mut stamped = data.clone();
    stamped.last_saved_unix = unix_now();
    let json = serde_json::to_string_pretty(&stamped)
        .map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e))?;

    // Atomic write via sibling temp file.
    let tmp = path.with_extension("json.tmp");
    std::fs::write(&tmp, json)?;
    std::fs::rename(&tmp, path)?;
    Ok(())
}

#[cfg(test)]
mod tests;
