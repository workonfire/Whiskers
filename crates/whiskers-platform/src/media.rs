#[cfg(target_os = "linux")]
mod linux;
#[cfg(target_os = "windows")]
mod windows;

#[cfg(test)]
mod tests;

use std::sync::{
    Arc, Condvar, Mutex,
    atomic::{AtomicBool, Ordering},
};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

/// Poll interval while music detection is enabled.
const ACTIVE_POLL_INTERVAL: Duration = Duration::from_millis(750);
/// Continuous playback required before reporting `is_playing = true`.
pub const PLAYBACK_START_DEBOUNCE: Duration = Duration::from_millis(1500);
/// Continuous non-playback required before reporting `is_playing = false`
/// (prevents flickering across track transitions and brief buffering).
pub const PLAYBACK_STOP_DEBOUNCE: Duration = Duration::from_millis(2500);

/// Distinguishes dedicated desktop media players from web browsers so users can
/// filter either category independently in Settings.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum MediaSourceKind {
    Player,
    Browser,
}

/// Live configuration controlling which media sources trigger playback detection.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MediaMonitorConfig {
    pub enabled: bool,
    pub detect_players: bool,
    pub detect_browsers: bool,
}

impl Default for MediaMonitorConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            detect_players: true,
            detect_browsers: true,
        }
    }
}

impl MediaMonitorConfig {
    /// Returns `true` when detection is enabled and at least one source category is allowed.
    pub const fn is_active(self) -> bool {
        self.enabled && (self.detect_players || self.detect_browsers)
    }

    /// Returns `true` if a media source of `kind` is permitted under this configuration.
    pub const fn accepts(self, kind: MediaSourceKind) -> bool {
        if !self.enabled {
            return false;
        }
        match kind {
            MediaSourceKind::Player => self.detect_players,
            MediaSourceKind::Browser => self.detect_browsers,
        }
    }
}

/// Debounced, platform-agnostic snapshot of active media playback.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct MediaPlaybackState {
    pub is_playing: bool,
    pub source_kind: Option<MediaSourceKind>,
    pub player_name: Option<String>,
    pub title: Option<String>,
    pub artist: Option<String>,
}

/// Single raw playing session observed by a platform backend before filtering/debouncing.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct RawMediaSample {
    pub source_kind: MediaSourceKind,
    pub player_name: String,
    pub title: Option<String>,
    pub artist: Option<String>,
}

/// Exact tokenized identifiers corresponding to web browsers across Linux MPRIS2
/// (bus names, `DesktopEntry`, `Identity`) and Windows SMTC (`SourceAppUserModelId`).
const BROWSER_TOKENS: &[&str] = &[
    "firefox",
    "firefoxdeveloperedition",
    "firefoxnightly",
    "mozillafirefox",
    "chromium",
    "chrome",
    "googlechrome",
    "brave",
    "bravesoftware",
    "msedge",
    "microsoftedge",
    "edge",
    "vivaldi",
    "opera",
    "operagx",
    "zen",
    "floorp",
    "librewolf",
    "waterfox",
    "torbrowser",
    "mullvadbrowser",
    "epiphany",
    "falkon",
    "qutebrowser",
    "thorium",
    "ungoogled",
    "seamonkey",
    "midori",
    "yandexbrowser",
    "maxthon",
    "ladybird",
    "arc",
    "safari",
    "palemoon",
    "basilisk",
    "icedragon",
    "waterfoxcurrent",
    "kmeleon",
    "minbrowser",
    "nyxt",
];

/// Compound lowercase substrings that unambiguously identify browser media bridges
/// or browser-owned media sessions.
const BROWSER_PHRASES: &[&str] = &[
    "plasma-browser-integration",
    "plasma_browser_integration",
    "browser-integration",
    "brave-browser",
    "google-chrome",
    "microsoft-edge",
    "mozilla.firefox",
    "zen-browser",
    "zen_browser",
    "tor-browser",
    "mullvad-browser",
    "yandex-browser",
    "gnome-web",
    "org.gnome.epiphany",
];

/// Known dedicated music/media apps whose names or Electron wrappers could otherwise
/// contain browser-adjacent words (e.g. "YouTube Music", "Spotify", "Tidal").
const EXPLICIT_PLAYER_TOKENS: &[&str] = &[
    "spotify",
    "spotifyab",
    "spotifymusic",
    "vlc",
    "mpv",
    "rhythmbox",
    "audacious",
    "cider",
    "applemusic",
    "foobar2000",
    "musicbee",
    "aimp",
    "strawberry",
    "clementine",
    "amarok",
    "elisa",
    "lollypop",
    "amberol",
    "gapless",
    "g4music",
    "harmonoid",
    "tidal",
    "deezer",
    "youtubemusic",
    "ytmusic",
    "pear",
    "feishin",
    "supersonic",
    "tauon",
    "deadbeef",
    "cmus",
    "mpd",
    "ncspot",
    "spotifyd",
    "plexamp",
    "zunemusic",
    "winamp",
    "mediamonkey",
    "quodlibet",
    "pragha",
    "sayonara",
    "nuclear",
    "sonixd",
    "subsonic",
    "kodi",
    "celluloid",
    "haruna",
    "totem",
    "showtime",
    "clapper",
];

fn normalize_identifier(raw: &str) -> String {
    raw.trim()
        .trim_start_matches("org.mpris.MediaPlayer2.")
        .to_ascii_lowercase()
}

fn identifier_tokens(norm: &str) -> impl Iterator<Item = &str> {
    norm.split(|c: char| !c.is_ascii_alphanumeric())
        .filter(|tok| !tok.is_empty())
}

fn matches_browser_id(raw: &str) -> bool {
    let norm = normalize_identifier(raw);
    if norm.is_empty() {
        return false;
    }
    if BROWSER_PHRASES.iter().any(|phrase| norm.contains(phrase)) {
        return true;
    }
    for tok in identifier_tokens(&norm) {
        if BROWSER_TOKENS.contains(&tok) {
            return true;
        }
        // Handle versioned or packaged browser tokens like `firefox128`, `chrome64`,
        // `chromium99`, `msedgebeta`, `bravebrowser`, `zenbrowser`, `vivaldistable`.
        if tok.starts_with("firefox")
            || tok.starts_with("chromium")
            || tok.starts_with("msedge")
            || tok.starts_with("bravebrowser")
            || tok.starts_with("googlechrome")
            || tok.starts_with("zenbrowser")
            || tok.starts_with("librewolf")
            || tok.starts_with("waterfox")
            || tok.starts_with("vivaldi")
        {
            return true;
        }
    }
    false
}

fn matches_explicit_player_id(raw: &str) -> bool {
    let norm = normalize_identifier(raw);
    if norm.is_empty() {
        return false;
    }
    for tok in identifier_tokens(&norm) {
        if EXPLICIT_PLAYER_TOKENS.contains(&tok) {
            return true;
        }
    }
    false
}

/// Classifies an OS media session identifier into a dedicated media player or a web browser.
///
/// `primary_id` is typically the Linux MPRIS2 bus name (`org.mpris.MediaPlayer2.*`) or the
/// Windows SMTC `SourceAppUserModelId`. Optional `identity` and `desktop_entry` metadata
/// (available via MPRIS2) refine classification when an Electron/Chromium app identifies itself.
pub fn classify_media_source(
    primary_id: &str,
    identity: Option<&str>,
    desktop_entry: Option<&str>,
) -> MediaSourceKind {
    // Prefer explicit dedicated-player hints in Identity / DesktopEntry so Electron music apps
    // that expose a `chromium.instance*` bus name still classify as dedicated players.
    if identity.is_some_and(matches_explicit_player_id)
        || desktop_entry.is_some_and(matches_explicit_player_id)
        || matches_explicit_player_id(primary_id)
    {
        return MediaSourceKind::Player;
    }

    if desktop_entry.is_some_and(matches_browser_id)
        || identity.is_some_and(matches_browser_id)
        || matches_browser_id(primary_id)
    {
        return MediaSourceKind::Browser;
    }

    MediaSourceKind::Player
}

/// Returns `true` for MPRIS2 proxy/multiplexer bus names (such as `playerctld`) that mirror
/// another player's state and would otherwise bypass browser/player filtering.
pub fn is_ignored_mpris_bus_name(bus_name: &str) -> bool {
    let Some(suffix) = bus_name.strip_prefix("org.mpris.MediaPlayer2.") else {
        return true;
    };
    let head = suffix.split('.').next().unwrap_or(suffix);
    matches!(
        head.to_ascii_lowercase().as_str(),
        "playerctld" | "mpris-proxy" | "mpris_proxy"
    )
}

/// Selects the best active sample matching `config`, preferring dedicated players over browsers
/// when both are enabled and simultaneously playing.
pub(crate) fn select_best_playing_sample(
    samples: Vec<RawMediaSample>,
    config: MediaMonitorConfig,
) -> Option<RawMediaSample> {
    if !config.is_active() {
        return None;
    }
    let mut best_browser: Option<RawMediaSample> = None;
    for sample in samples {
        if !config.accepts(sample.source_kind) {
            continue;
        }
        match sample.source_kind {
            MediaSourceKind::Player => return Some(sample),
            MediaSourceKind::Browser => {
                if best_browser.is_none() {
                    best_browser = Some(sample);
                }
            }
        }
    }
    best_browser
}

/// Deterministic hysteresis/debounce state machine that turns raw periodic media samples
/// into a stable [`MediaPlaybackState`].
#[derive(Debug, Clone)]
pub(crate) struct PlaybackDebouncer {
    start_delay: Duration,
    stop_delay: Duration,
    state: MediaPlaybackState,
    pending_start_since: Option<Instant>,
    pending_stop_since: Option<Instant>,
}

impl PlaybackDebouncer {
    pub fn new(start_delay: Duration, stop_delay: Duration) -> Self {
        Self {
            start_delay,
            stop_delay,
            state: MediaPlaybackState::default(),
            pending_start_since: None,
            pending_stop_since: None,
        }
    }

    pub fn reset(&mut self) -> bool {
        self.pending_start_since = None;
        self.pending_stop_since = None;
        let changed = self.state.is_playing
            || self.state.source_kind.is_some()
            || self.state.player_name.is_some()
            || self.state.title.is_some()
            || self.state.artist.is_some();
        self.state = MediaPlaybackState::default();
        changed
    }

    pub fn state(&self) -> &MediaPlaybackState {
        &self.state
    }

    /// Feeds a new raw observation at timestamp `now`.
    /// Returns `true` if the debounced [`MediaPlaybackState`] changed.
    pub fn update(&mut self, sample: Option<RawMediaSample>, now: Instant) -> bool {
        match sample {
            Some(s) => {
                self.pending_stop_since = None;
                if self.state.is_playing {
                    let next = MediaPlaybackState {
                        is_playing: true,
                        source_kind: Some(s.source_kind),
                        player_name: Some(s.player_name),
                        title: s.title,
                        artist: s.artist,
                    };
                    if self.state != next {
                        self.state = next;
                        return true;
                    }
                    return false;
                }

                let started_at = *self.pending_start_since.get_or_insert(now);
                if now.saturating_duration_since(started_at) >= self.start_delay {
                    self.pending_start_since = None;
                    self.state = MediaPlaybackState {
                        is_playing: true,
                        source_kind: Some(s.source_kind),
                        player_name: Some(s.player_name),
                        title: s.title,
                        artist: s.artist,
                    };
                    return true;
                }
                false
            }
            None => {
                self.pending_start_since = None;
                if !self.state.is_playing {
                    return false;
                }
                let stopped_at = *self.pending_stop_since.get_or_insert(now);
                if now.saturating_duration_since(stopped_at) >= self.stop_delay {
                    self.pending_stop_since = None;
                    self.state = MediaPlaybackState::default();
                    return true;
                }
                false
            }
        }
    }
}

pub(crate) trait MediaBackend {
    fn poll_playing(&mut self, config: MediaMonitorConfig) -> Vec<RawMediaSample>;
}

#[cfg(not(any(target_os = "linux", target_os = "windows")))]
struct StubMediaBackend;

#[cfg(not(any(target_os = "linux", target_os = "windows")))]
impl MediaBackend for StubMediaBackend {
    fn poll_playing(&mut self, _config: MediaMonitorConfig) -> Vec<RawMediaSample> {
        Vec::new()
    }
}

fn create_platform_backend() -> Box<dyn MediaBackend> {
    #[cfg(target_os = "linux")]
    {
        Box::new(linux::LinuxMprisBackend::new())
    }
    #[cfg(target_os = "windows")]
    {
        Box::new(windows::WindowsSmtcBackend::new())
    }
    #[cfg(not(any(target_os = "linux", target_os = "windows")))]
    {
        Box::new(StubMediaBackend)
    }
}

struct WorkerControl {
    config: MediaMonitorConfig,
    stop: bool,
}

struct SharedMediaState {
    is_playing: AtomicBool,
    snapshot: Mutex<MediaPlaybackState>,
    control: Mutex<WorkerControl>,
    wake: Condvar,
}

/// Cross-platform background monitor that tracks OS media playback sessions
/// (Linux MPRIS2 over D-Bus, Windows SMTC via WinRT) without ever blocking the caller.
pub struct MediaMonitor {
    shared: Arc<SharedMediaState>,
    worker: Option<JoinHandle<()>>,
}

impl MediaMonitor {
    /// Starts a live background media monitor with the given initial configuration.
    ///
    /// When `config.enabled` is `false`, the worker thread sleeps on a condvar with zero
    /// polling overhead until re-enabled via [`Self::set_config`].
    pub fn start(config: MediaMonitorConfig) -> Self {
        let shared = Arc::new(SharedMediaState {
            is_playing: AtomicBool::new(false),
            snapshot: Mutex::new(MediaPlaybackState::default()),
            control: Mutex::new(WorkerControl {
                config,
                stop: false,
            }),
            wake: Condvar::new(),
        });

        let worker_shared = Arc::clone(&shared);
        let worker = std::thread::Builder::new()
            .name("whiskers-media-monitor".into())
            .spawn(move || run_monitor_loop(worker_shared))
            .ok();

        if worker.is_none() {
            tracing::warn!("Failed to spawn whiskers-media-monitor background thread");
        }

        Self { shared, worker }
    }

    /// Creates a passive, non-polling monitor (e.g. for `--backend headless` or tests)
    /// that spawns no background thread and always reports `is_playing() == false`.
    pub fn disabled() -> Self {
        let shared = Arc::new(SharedMediaState {
            is_playing: AtomicBool::new(false),
            snapshot: Mutex::new(MediaPlaybackState::default()),
            control: Mutex::new(WorkerControl {
                config: MediaMonitorConfig {
                    enabled: false,
                    detect_players: false,
                    detect_browsers: false,
                },
                stop: true,
            }),
            wake: Condvar::new(),
        });
        Self {
            shared,
            worker: None,
        }
    }

    /// Lock-free check returning the current debounced playback state.
    pub fn is_playing(&self) -> bool {
        self.shared.is_playing.load(Ordering::Relaxed)
    }

    /// Returns a cloned snapshot of the current debounced playback state and metadata.
    pub fn snapshot(&self) -> MediaPlaybackState {
        self.shared
            .snapshot
            .lock()
            .map(|g| g.clone())
            .unwrap_or_default()
    }

    /// Returns the currently active monitor configuration.
    pub fn config(&self) -> MediaMonitorConfig {
        self.shared
            .control
            .lock()
            .map(|g| g.config)
            .unwrap_or_default()
    }

    /// Updates filtering / enablement at runtime and wakes the background worker immediately.
    pub fn set_config(&self, config: MediaMonitorConfig) {
        if let Ok(mut ctrl) = self.shared.control.lock() {
            if ctrl.config == config {
                return;
            }
            ctrl.config = config;
            if !config.is_active() {
                self.shared.is_playing.store(false, Ordering::Relaxed);
                if let Ok(mut snap) = self.shared.snapshot.lock() {
                    *snap = MediaPlaybackState::default();
                }
            }
            self.shared.wake.notify_all();
        }
    }
}

impl Drop for MediaMonitor {
    fn drop(&mut self) {
        if let Ok(mut ctrl) = self.shared.control.lock() {
            ctrl.stop = true;
            self.shared.wake.notify_all();
        }
        if let Some(handle) = self.worker.take() {
            let _ = handle.join();
        }
    }
}

fn publish_state(shared: &SharedMediaState, state: &MediaPlaybackState) {
    shared.is_playing.store(state.is_playing, Ordering::Relaxed);
    if let Ok(mut snap) = shared.snapshot.lock() {
        *snap = state.clone();
    }
}

fn run_monitor_loop(shared: Arc<SharedMediaState>) {
    let mut backend = create_platform_backend();
    let mut debouncer = PlaybackDebouncer::new(PLAYBACK_START_DEBOUNCE, PLAYBACK_STOP_DEBOUNCE);

    loop {
        let config = {
            let Ok(mut ctrl) = shared.control.lock() else {
                break;
            };
            while !ctrl.stop && !ctrl.config.is_active() {
                if debouncer.reset() {
                    publish_state(&shared, debouncer.state());
                }
                ctrl = match shared.wake.wait(ctrl) {
                    Ok(guard) => guard,
                    Err(_) => return,
                };
            }
            if ctrl.stop {
                break;
            }
            ctrl.config
        };

        let samples = backend.poll_playing(config);
        let chosen = select_best_playing_sample(samples, config);
        let now = Instant::now();
        if debouncer.update(chosen, now) {
            let current = debouncer.state();
            tracing::debug!(
                is_playing = current.is_playing,
                source_kind = ?current.source_kind,
                player = ?current.player_name,
                "Media playback state updated"
            );
            publish_state(&shared, current);
        }

        let Ok(ctrl) = shared.control.lock() else {
            break;
        };
        if ctrl.stop {
            break;
        }
        // Only wait if config didn't change mid-poll; if it changed, re-evaluate right away.
        if ctrl.config == config {
            let _ = shared.wake.wait_timeout(ctrl, ACTIVE_POLL_INTERVAL);
        }
    }
}
