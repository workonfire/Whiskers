use std::time::{Duration, Instant};

use super::*;

#[test]
fn classifies_linux_mpris_browsers_and_players() {
    // Browsers on Linux MPRIS2
    assert_eq!(
        classify_media_source("org.mpris.MediaPlayer2.firefox.instance_1_42", Some("Mozilla Firefox"), Some("firefox")),
        MediaSourceKind::Browser
    );
    assert_eq!(
        classify_media_source("org.mpris.MediaPlayer2.chromium.instance1234", Some("Chromium"), Some("chromium")),
        MediaSourceKind::Browser
    );
    assert_eq!(
        classify_media_source("org.mpris.MediaPlayer2.chrome.instance99", Some("Google Chrome"), Some("google-chrome")),
        MediaSourceKind::Browser
    );
    assert_eq!(
        classify_media_source("org.mpris.MediaPlayer2.brave.instance7", Some("Brave"), Some("brave-browser")),
        MediaSourceKind::Browser
    );
    assert_eq!(
        classify_media_source(
            "org.mpris.MediaPlayer2.plasma-browser-integration",
            Some("Plasma Browser Integration"),
            Some("firefox")
        ),
        MediaSourceKind::Browser
    );
    assert_eq!(
        classify_media_source("org.mpris.MediaPlayer2.zen.instance_1_9", Some("Zen Browser"), Some("zen-browser")),
        MediaSourceKind::Browser
    );
    assert_eq!(
        classify_media_source("org.mpris.MediaPlayer2.vivaldi.instance2", None, None),
        MediaSourceKind::Browser
    );

    // Dedicated players on Linux MPRIS2
    assert_eq!(
        classify_media_source("org.mpris.MediaPlayer2.spotify", Some("Spotify"), Some("spotify")),
        MediaSourceKind::Player
    );
    assert_eq!(
        classify_media_source("org.mpris.MediaPlayer2.vlc", Some("VLC media player"), Some("vlc")),
        MediaSourceKind::Player
    );
    assert_eq!(
        classify_media_source("org.mpris.MediaPlayer2.mpv", Some("mpv"), Some("mpv")),
        MediaSourceKind::Player
    );
    assert_eq!(
        classify_media_source("org.mpris.MediaPlayer2.rhythmbox", Some("Rhythmbox"), Some("rhythmbox")),
        MediaSourceKind::Player
    );
    assert_eq!(
        classify_media_source("org.mpris.MediaPlayer2.amberol", Some("Amberol"), Some("io.bassi.Amberol")),
        MediaSourceKind::Player
    );
    // Electron music app whose bus name uses chromium but Identity/DesktopEntry identifies Spotify/Cider
    assert_eq!(
        classify_media_source("org.mpris.MediaPlayer2.chromium.instance555", Some("Cider"), Some("cider")),
        MediaSourceKind::Player
    );
    assert_eq!(
        classify_media_source("org.mpris.MediaPlayer2.chromium.instance777", Some("Spotify"), Some("spotify")),
        MediaSourceKind::Player
    );
}

#[test]
fn classifies_windows_smtc_aumids_without_false_positives() {
    // Windows browsers
    assert_eq!(classify_media_source("Chrome", None, None), MediaSourceKind::Browser);
    assert_eq!(classify_media_source("chrome.exe", None, None), MediaSourceKind::Browser);
    assert_eq!(classify_media_source("MSEdge", None, None), MediaSourceKind::Browser);
    assert_eq!(
        classify_media_source("Microsoft.MicrosoftEdge.Stable_8wekyb3d8bbwe!App", None, None),
        MediaSourceKind::Browser
    );
    assert_eq!(classify_media_source("firefox.exe", None, None), MediaSourceKind::Browser);
    assert_eq!(
        classify_media_source("BraveSoftware.Brave-Browser!App", None, None),
        MediaSourceKind::Browser
    );
    assert_eq!(classify_media_source("zen.exe", None, None), MediaSourceKind::Browser);

    // Windows dedicated players
    assert_eq!(classify_media_source("Spotify.exe", None, None), MediaSourceKind::Player);
    assert_eq!(
        classify_media_source("SpotifyAB.SpotifyMusic_zpdnekdrzrea0!Spotify", None, None),
        MediaSourceKind::Player
    );
    assert_eq!(
        classify_media_source("AppleInc.AppleMusicWin_nzyj5cx40ttqa!App", None, None),
        MediaSourceKind::Player
    );
    assert_eq!(classify_media_source("foobar2000.exe", None, None), MediaSourceKind::Player);
    assert_eq!(classify_media_source("vlc.exe", None, None), MediaSourceKind::Player);

    // Substring traps (e.g. "arc" in amarok, "zen" in frozen, "edge" in knowledge)
    assert_eq!(classify_media_source("org.mpris.MediaPlayer2.amarok", Some("Amarok"), None), MediaSourceKind::Player);
    assert_eq!(classify_media_source("org.mpris.MediaPlayer2.frozenplayer", None, None), MediaSourceKind::Player);
    assert_eq!(classify_media_source("knowledge.exe", None, None), MediaSourceKind::Player);
}

#[test]
fn ignores_mpris_proxy_bus_names() {
    assert!(is_ignored_mpris_bus_name("org.mpris.MediaPlayer2.playerctld"));
    assert!(is_ignored_mpris_bus_name("org.mpris.MediaPlayer2.playerctld.instance1"));
    assert!(is_ignored_mpris_bus_name("org.mpris.MediaPlayer2.mpris-proxy"));
    assert!(is_ignored_mpris_bus_name("org.freedesktop.DBus"));
    assert!(!is_ignored_mpris_bus_name("org.mpris.MediaPlayer2.spotify"));
    assert!(!is_ignored_mpris_bus_name("org.mpris.MediaPlayer2.firefox.instance_1_2"));
}

#[test]
fn selects_best_sample_respecting_config_and_player_priority() {
    let browser = RawMediaSample {
        source_kind: MediaSourceKind::Browser,
        player_name: "Firefox".into(),
        title: Some("Lo-Fi Beats".into()),
        artist: None,
    };
    let player = RawMediaSample {
        source_kind: MediaSourceKind::Player,
        player_name: "Spotify".into(),
        title: Some("Cat Cafe".into()),
        artist: Some("Neko".into()),
    };

    // Both enabled: dedicated player takes priority over browser even if browser appears first.
    let chosen = select_best_playing_sample(
        vec![browser.clone(), player.clone()],
        MediaMonitorConfig::default(),
    );
    assert_eq!(chosen, Some(player.clone()));

    // Browsers only: skips Spotify and selects Firefox.
    let chosen = select_best_playing_sample(
        vec![player.clone(), browser.clone()],
        MediaMonitorConfig {
            enabled: true,
            detect_players: false,
            detect_browsers: true,
        },
    );
    assert_eq!(chosen, Some(browser.clone()));

    // Players only: ignores browser-only playback.
    let chosen = select_best_playing_sample(
        vec![browser.clone()],
        MediaMonitorConfig {
            enabled: true,
            detect_players: true,
            detect_browsers: false,
        },
    );
    assert_eq!(chosen, None);

    // Master toggle disabled: ignores everything.
    let chosen = select_best_playing_sample(
        vec![player, browser],
        MediaMonitorConfig {
            enabled: false,
            detect_players: true,
            detect_browsers: true,
        },
    );
    assert_eq!(chosen, None);
}

#[test]
fn debouncer_enforces_start_and_stop_hysteresis() {
    let mut debouncer = PlaybackDebouncer::new(
        Duration::from_millis(1500),
        Duration::from_millis(2500),
    );
    let sample = RawMediaSample {
        source_kind: MediaSourceKind::Player,
        player_name: "Spotify".into(),
        title: Some("Track 1".into()),
        artist: Some("Artist".into()),
    };
    let t0 = Instant::now();

    // First observation starts timer but does not activate yet.
    assert!(!debouncer.update(Some(sample.clone()), t0));
    assert!(!debouncer.state().is_playing);

    // Still under 1.5s -> remains inactive.
    assert!(!debouncer.update(Some(sample.clone()), t0 + Duration::from_millis(1000)));
    assert!(!debouncer.state().is_playing);

    // At 1.5s -> activates!
    assert!(debouncer.update(Some(sample.clone()), t0 + Duration::from_millis(1500)));
    assert!(debouncer.state().is_playing);
    assert_eq!(debouncer.state().player_name.as_deref(), Some("Spotify"));
    assert_eq!(debouncer.state().title.as_deref(), Some("Track 1"));

    // Brief 1.5s pause (e.g. track change) does NOT deactivate playback.
    assert!(!debouncer.update(None, t0 + Duration::from_millis(2000)));
    assert!(!debouncer.update(None, t0 + Duration::from_millis(3500)));
    assert!(debouncer.state().is_playing);

    // Next track resumes -> cancels stop timer and updates metadata immediately.
    let next_track = RawMediaSample {
        title: Some("Track 2".into()),
        ..sample.clone()
    };
    assert!(debouncer.update(Some(next_track), t0 + Duration::from_millis(3800)));
    assert!(debouncer.state().is_playing);
    assert_eq!(debouncer.state().title.as_deref(), Some("Track 2"));

    // Sustained pause >= 2.5s -> deactivates cleanly.
    assert!(!debouncer.update(None, t0 + Duration::from_millis(4000)));
    assert!(!debouncer.update(None, t0 + Duration::from_millis(6000)));
    assert!(debouncer.update(None, t0 + Duration::from_millis(6500)));
    assert!(!debouncer.state().is_playing);
    assert_eq!(debouncer.state().title, None);

    // Brief blip (< 1.5s) followed by pause does not trigger playback.
    assert!(!debouncer.update(Some(sample.clone()), t0 + Duration::from_millis(7000)));
    assert!(!debouncer.update(None, t0 + Duration::from_millis(8000)));
    assert!(!debouncer.update(Some(sample), t0 + Duration::from_millis(9000)));
    assert!(!debouncer.state().is_playing);
}

#[test]
fn disabled_monitor_is_inert_and_updates_config_cleanly() {
    let mon = MediaMonitor::disabled();
    assert!(!mon.is_playing());
    assert_eq!(mon.snapshot(), MediaPlaybackState::default());

    let cfg = MediaMonitorConfig {
        enabled: false,
        detect_players: true,
        detect_browsers: false,
    };
    let live_idle = MediaMonitor::start(cfg);
    assert!(!live_idle.is_playing());
    assert_eq!(live_idle.config(), cfg);
    live_idle.set_config(MediaMonitorConfig {
        enabled: false,
        detect_players: false,
        detect_browsers: false,
    });
    assert!(!live_idle.is_playing());
}
