#![cfg(target_os = "windows")]

use std::time::{Duration, Instant};

use ::windows::Media::Control::{
    GlobalSystemMediaTransportControlsSessionManager,
    GlobalSystemMediaTransportControlsSessionPlaybackStatus,
};
use ::windows::Win32::System::WinRT::{RO_INIT_MULTITHREADED, RoInitialize, RoUninitialize};

use super::{MediaBackend, MediaMonitorConfig, RawMediaSample, classify_media_source};

const RECONNECT_BACKOFF: Duration = Duration::from_secs(10);

pub(super) struct WindowsSmtcBackend {
    ro_initialized: bool,
    manager: Option<GlobalSystemMediaTransportControlsSessionManager>,
    last_connect_attempt: Option<Instant>,
    logged_unavailable: bool,
}

impl WindowsSmtcBackend {
    pub fn new() -> Self {
        let ro_initialized = unsafe { RoInitialize(RO_INIT_MULTITHREADED) }.is_ok();
        Self {
            ro_initialized,
            manager: None,
            last_connect_attempt: None,
            logged_unavailable: false,
        }
    }

    fn ensure_manager(&mut self) -> Option<&GlobalSystemMediaTransportControlsSessionManager> {
        if self.manager.is_some() {
            return self.manager.as_ref();
        }
        if let Some(prev) = self.last_connect_attempt
            && prev.elapsed() < RECONNECT_BACKOFF
        {
            return None;
        }
        self.last_connect_attempt = Some(Instant::now());
        match GlobalSystemMediaTransportControlsSessionManager::RequestAsync()
            .and_then(|op| op.get())
        {
            Ok(mgr) => {
                self.logged_unavailable = false;
                self.manager = Some(mgr);
                self.manager.as_ref()
            }
            Err(err) => {
                if !self.logged_unavailable {
                    tracing::debug!("Windows SMTC session manager unavailable: {err}");
                    self.logged_unavailable = true;
                }
                None
            }
        }
    }
}

impl Drop for WindowsSmtcBackend {
    fn drop(&mut self) {
        self.manager = None;
        if self.ro_initialized {
            unsafe {
                RoUninitialize();
            }
        }
    }
}

impl MediaBackend for WindowsSmtcBackend {
    fn poll_playing(&mut self, config: MediaMonitorConfig) -> Vec<RawMediaSample> {
        if !config.is_active() {
            return Vec::new();
        }

        let sessions = {
            let Some(mgr) = self.ensure_manager() else {
                return Vec::new();
            };
            match mgr.GetSessions() {
                Ok(list) => list,
                Err(err) => {
                    tracing::debug!("Windows SMTC GetSessions failed, resetting manager: {err}");
                    self.manager = None;
                    return Vec::new();
                }
            }
        };

        let count = sessions.Size().unwrap_or(0);
        let mut playing = Vec::new();
        for idx in 0..count {
            let Ok(session) = sessions.GetAt(idx) else {
                continue;
            };
            let Ok(info) = session.GetPlaybackInfo() else {
                continue;
            };
            let Ok(status) = info.PlaybackStatus() else {
                continue;
            };
            if status != GlobalSystemMediaTransportControlsSessionPlaybackStatus::Playing {
                continue;
            }

            let app_id = session
                .SourceAppUserModelId()
                .map(|s| s.to_string_lossy())
                .unwrap_or_default();
            let source_kind = classify_media_source(&app_id, None, None);
            if !config.accepts(source_kind) {
                continue;
            }

            let (title, artist) = session
                .TryGetMediaPropertiesAsync()
                .and_then(|op| op.get())
                .ok()
                .map(|props| {
                    let t = props
                        .Title()
                        .ok()
                        .map(|s| s.to_string_lossy().trim().to_string())
                        .filter(|s| !s.is_empty());
                    let a = props
                        .Artist()
                        .ok()
                        .map(|s| s.to_string_lossy().trim().to_string())
                        .filter(|s| !s.is_empty());
                    (t, a)
                })
                .unwrap_or((None, None));

            let player_name = friendly_windows_app_name(&app_id);
            playing.push(RawMediaSample {
                source_kind,
                player_name,
                title,
                artist,
            });
        }

        playing
    }
}

fn friendly_windows_app_name(app_id: &str) -> String {
    let trimmed = app_id.trim();
    if trimmed.is_empty() {
        return "Media".to_string();
    }
    let without_bang = trimmed.split('!').next().unwrap_or(trimmed);
    let without_pkg = without_bang.split('_').next().unwrap_or(without_bang);
    let last_segment = without_pkg
        .rsplit(|c| c == '\\' || c == '/')
        .next()
        .unwrap_or(without_pkg);
    last_segment
        .strip_suffix(".exe")
        .or_else(|| last_segment.strip_suffix(".EXE"))
        .unwrap_or(last_segment)
        .to_string()
}
