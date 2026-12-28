use std::path::{Path, PathBuf};

use directories::ProjectDirs;
use serde::{Deserialize, Serialize};

const UPDATER_SETTINGS_FILENAME: &str = "updater.json";

fn default_true() -> bool {
    true
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct UpdateSettings {
    #[serde(default = "default_true")]
    pub auto_check_updates: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub skipped_version: Option<String>,
}

impl Default for UpdateSettings {
    fn default() -> Self {
        Self {
            auto_check_updates: true,
            skipped_version: None,
        }
    }
}

impl UpdateSettings {
    fn sanitized(mut self) -> Self {
        self.skipped_version = self
            .skipped_version
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty());
        self
    }
}

pub fn update_settings_path() -> Option<PathBuf> {
    let dirs = ProjectDirs::from("eu", "wzium", "Whiskers")?;
    Some(dirs.data_dir().join(UPDATER_SETTINGS_FILENAME))
}

pub fn load_update_settings() -> UpdateSettings {
    let Some(path) = update_settings_path() else {
        return UpdateSettings::default();
    };
    load_update_settings_from_path(&path)
}

pub fn save_update_settings(settings: &UpdateSettings) {
    let Some(path) = update_settings_path() else {
        return;
    };
    if let Err(err) = save_update_settings_to_path(&path, settings) {
        tracing::warn!(
            "Failed to save updater settings to {}: {err}",
            path.display()
        );
    }
}

pub fn load_update_settings_from_path(path: &Path) -> UpdateSettings {
    let Ok(raw) = std::fs::read_to_string(path) else {
        return UpdateSettings::default();
    };
    serde_json::from_str::<UpdateSettings>(&raw)
        .map(UpdateSettings::sanitized)
        .unwrap_or_default()
}

pub fn save_update_settings_to_path(
    path: &Path,
    settings: &UpdateSettings,
) -> std::io::Result<()> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let cleaned = settings.clone().sanitized();
    let json = serde_json::to_string_pretty(&cleaned)
        .map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e))?;

    let tmp = path.with_extension("json.tmp");
    if let Err(err) = std::fs::write(&tmp, format!("{json}\n")) {
        let _ = std::fs::remove_file(&tmp);
        return Err(err);
    }
    if let Err(err) = std::fs::rename(&tmp, path) {
        let _ = std::fs::remove_file(&tmp);
        return Err(err);
    }
    Ok(())
}
