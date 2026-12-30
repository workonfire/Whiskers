use std::io::{Read, Write};
use std::os::unix::net::UnixListener;
use std::sync::{
    Arc, Mutex,
    atomic::{AtomicBool, Ordering},
};
use std::thread;
use std::time::{Duration, Instant};

use whiskers_core::ScreenBounds;

use crate::wayland_bridge::{WaylandBridgeHost, WindowPerchTracker};

use super::*;

#[test]
fn parses_hyprland_clients_stacking_workspaces_and_fullscreen_modes() {
    let monitors_json = r#"[
        {
            "id": 0,
            "name": "DP-1",
            "activeWorkspace": { "id": 1, "name": "1" },
            "specialWorkspace": { "id": -99, "name": "special:scratch" },
            "focused": true,
            "disabled": false
        },
        {
            "id": 1,
            "name": "HDMI-A-1",
            "activeWorkspace": { "id": 2, "name": "2" },
            "specialWorkspace": { "id": 0, "name": "" },
            "focused": false,
            "disabled": false
        }
    ]"#;

    let clients_json = r#"[
        {
            "address": "0x-tiled-bg",
            "mapped": true,
            "hidden": false,
            "at": [10, 40],
            "size": [900, 1000],
            "workspace": { "id": 1 },
            "floating": false,
            "monitor": 0,
            "class": "kitty",
            "title": "shell",
            "pinned": false,
            "fullscreen": 0,
            "focusHistoryID": 3
        },
        {
            "address": "0x-maximized",
            "mapped": true,
            "hidden": false,
            "at": [10, 40],
            "size": [1900, 1020],
            "workspace": { "id": 1 },
            "floating": false,
            "monitor": 0,
            "class": "firefox",
            "title": "Browser",
            "pinned": false,
            "fullscreen": 1,
            "focusHistoryID": 2
        },
        {
            "address": "0x-floating-top",
            "mapped": true,
            "hidden": false,
            "at": [500, 220],
            "size": [700, 500],
            "workspace": { "id": 1 },
            "floating": true,
            "monitor": 0,
            "class": "pavucontrol",
            "title": "Volume",
            "pinned": false,
            "fullscreen": 0,
            "focusHistoryID": 0
        },
        {
            "address": "0x-pinned",
            "mapped": true,
            "hidden": false,
            "at": [1400, 120],
            "size": [420, 260],
            "workspace": { "id": 5 },
            "floating": true,
            "monitor": 0,
            "class": "mpv",
            "title": "PiP",
            "pinned": true,
            "fullscreen": 0,
            "focusHistoryID": 4
        },
        {
            "address": "0x-special",
            "mapped": true,
            "hidden": false,
            "at": [300, 160],
            "size": [1000, 600],
            "workspace": { "id": -99 },
            "floating": true,
            "monitor": 0,
            "class": "alacritty",
            "title": "Scratchpad",
            "pinned": false,
            "fullscreen": 0,
            "focusHistoryID": 1
        },
        {
            "address": "0x-other-ws",
            "mapped": true,
            "hidden": false,
            "at": [0, 0],
            "size": [1920, 1080],
            "workspace": { "id": 3 },
            "floating": false,
            "monitor": 0,
            "class": "code",
            "title": "Hidden WS",
            "pinned": false,
            "fullscreen": 2,
            "focusHistoryID": 5
        },
        {
            "address": "0x-hidden-tab",
            "mapped": true,
            "hidden": true,
            "at": [10, 40],
            "size": [900, 1000],
            "workspace": { "id": 1 },
            "floating": false,
            "monitor": 0,
            "class": "kitty",
            "title": "Hidden Group Tab",
            "pinned": false,
            "fullscreen": 0,
            "focusHistoryID": 6
        },
        {
            "address": "0x-mon2-fs",
            "mapped": true,
            "hidden": false,
            "at": [1920, 0],
            "size": [2560, 1440],
            "workspace": { "id": 2 },
            "floating": false,
            "monitor": 1,
            "class": "steam_app_123",
            "title": "Game",
            "pinned": false,
            "fullscreen": 2,
            "focusHistoryID": 7
        },
        {
            "address": "0x-own-pet",
            "mapped": true,
            "hidden": false,
            "at": [100, 100],
            "size": [160, 160],
            "workspace": { "id": 1 },
            "floating": true,
            "monitor": 0,
            "class": "eu.wzium.Whiskers.Pet",
            "title": "whiskers-pet",
            "pinned": true,
            "fullscreen": 0,
            "focusHistoryID": 8
        }
    ]"#;

    let snap = parse_hyprland_snapshot(monitors_json, clients_json).expect("valid snapshot");
    assert_eq!(snap.primary_output.as_deref(), Some("DP-1"));

    // Expected front-to-back order:
    // 1. true fullscreen (`0x-mon2-fs`, on monitor 2)
    // 2. special workspace (`0x-special`)
    // 3. pinned (`0x-pinned`)
    // 4. floating (`0x-floating-top`, active)
    // 5. tiled by focusHistoryID (`0x-maximized` then `0x-tiled-bg`)
    let ids: Vec<&str> = snap.windows.iter().map(|w| w.id.as_str()).collect();
    assert_eq!(
        ids,
        vec![
            "0x-mon2-fs",
            "0x-special",
            "0x-pinned",
            "0x-floating-top",
            "0x-maximized",
            "0x-tiled-bg",
        ]
    );

    // Only monitor 2's true fullscreen window counts as fullscreen (maximized `fullscreen: 1`
    // and inactive workspace 3's fullscreen window do NOT).
    assert_eq!(snap.fullscreen_rects, vec![ScreenBounds::new(1920, 0, 2560, 1440)]);
    let tracker = WindowPerchTracker::new();
    assert!(!tracker.is_fullscreen_active(&snap, ScreenBounds::new(0, 0, 1920, 1080)));
    assert!(tracker.is_fullscreen_active(&snap, ScreenBounds::new(1920, 0, 2560, 1440)));

    // `0x-floating-top` has focusHistoryID == 0 on focused monitor 0 -> active.
    let active: Vec<&str> = snap
        .windows
        .iter()
        .filter(|w| w.active)
        .map(|w| w.id.as_str())
        .collect();
    assert_eq!(active, vec!["0x-floating-top"]);
}

#[test]
fn handles_legacy_boolean_fullscreen_and_fullscreen_mode() {
    let monitors_json = r#"[{"id": 0, "name": "eDP-1", "activeWorkspace": {"id": 1}, "focused": true}]"#;
    let clients_json = r#"[
        {
            "address": "0x-legacy-max",
            "mapped": true,
            "at": [0, 32],
            "size": [1920, 1048],
            "workspace": { "id": 1 },
            "monitor": 0,
            "fullscreen": true,
            "fullscreenMode": 1,
            "focusHistoryID": 1
        },
        {
            "address": "0x-legacy-fs",
            "mapped": true,
            "at": [0, 0],
            "size": [1920, 1080],
            "workspace": { "id": 1 },
            "monitor": 0,
            "fullscreen": true,
            "fullscreenMode": 0,
            "focusHistoryID": 0
        }
    ]"#;

    let snap = parse_hyprland_snapshot(monitors_json, clients_json).expect("valid legacy snapshot");
    assert_eq!(snap.fullscreen_rects, vec![ScreenBounds::new(0, 0, 1920, 1080)]);
    assert!(snap.windows[0].fullscreen);
    assert_eq!(snap.windows[0].id, "0x-legacy-fs");
    assert!(!snap.windows[1].fullscreen);
    assert_eq!(snap.windows[1].id, "0x-legacy-max");
}

#[test]
fn parses_cursor_pos_and_filters_events() {
    assert_eq!(
        parse_hyprland_cursor_pos(r#"{"x": 1234, "y": 567}"#).unwrap(),
        (1234.0, 567.0)
    );
    assert_eq!(
        parse_hyprland_cursor_pos(r#"{"x": 12.5, "y": 99.25}"#).unwrap(),
        (12.5, 99.25)
    );

    assert!(is_relevant_hyprland_event("activewindowv2>>55a123\n"));
    assert!(is_relevant_hyprland_event("fullscreen>>1\n"));
    assert!(is_relevant_hyprland_event("openwindow>>abc,1,kitty,zsh\n"));
    assert!(!is_relevant_hyprland_event("activelayout>>kbd,Polish\n"));
    assert!(!is_relevant_hyprland_event("malformed line"));
}

#[test]
fn resolves_xdg_runtime_socket_path() {
    let dir = std::env::temp_dir().join(format!(
        "whiskers-hypr-resolve-test-{}",
        std::process::id()
    ));
    let hypr_dir = dir.join("hypr").join("sig123");
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&hypr_dir).unwrap();
    let cmd_sock = hypr_dir.join(".socket.sock");
    std::fs::write(&cmd_sock, b"").unwrap();

    let resolved = resolve_hyprland_sockets("sig123", Some(&dir)).expect("should find socket");
    assert_eq!(resolved.cmd, cmd_sock);
    assert_eq!(resolved.events, hypr_dir.join(".socket2.sock"));
    assert!(resolve_hyprland_sockets("", Some(&dir)).is_none());

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn bridge_queries_unix_sockets_and_reacts_to_event_stream() {
    let dir = std::env::temp_dir().join(format!(
        "whiskers-hypr-ipc-test-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();

    let cmd_path = dir.join(".socket.sock");
    let events_path = dir.join(".socket2.sock");
    let cmd_listener = UnixListener::bind(&cmd_path).unwrap();
    let events_listener = UnixListener::bind(&events_path).unwrap();
    cmd_listener.set_nonblocking(true).unwrap();

    let clients_response = Arc::new(Mutex::new(
        r#"[{
            "address": "0x1",
            "mapped": true,
            "at": [200, 180],
            "size": [800, 500],
            "workspace": { "id": 1 },
            "floating": true,
            "monitor": 0,
            "fullscreen": 0,
            "focusHistoryID": 0
        }]"#
        .to_string(),
    ));
    let monitors_response =
        r#"[{"id": 0, "name": "DP-1", "activeWorkspace": {"id": 1}, "focused": true}]"#
            .to_string();
    let server_stop = Arc::new(AtomicBool::new(false));

    let cmd_clients = Arc::clone(&clients_response);
    let cmd_stop = Arc::clone(&server_stop);
    let cmd_thread = thread::spawn(move || {
        while !cmd_stop.load(Ordering::Relaxed) {
            match cmd_listener.accept() {
                Ok((mut stream, _)) => {
                    let _ = stream.set_read_timeout(Some(Duration::from_millis(200)));
                    let mut req = String::new();
                    let _ = stream.read_to_string(&mut req);
                    let resp = match req.as_str() {
                        "j/monitors" => monitors_response.clone(),
                        "j/clients" => cmd_clients.lock().unwrap().clone(),
                        "j/cursorpos" => r#"{"x": 420, "y": 310}"#.to_string(),
                        _ => "[]".to_string(),
                    };
                    let _ = stream.write_all(resp.as_bytes());
                }
                Err(e) if e.kind() == ErrorKind::WouldBlock => {
                    thread::sleep(Duration::from_millis(5));
                }
                Err(_) => break,
            }
        }
    });

    let events_stop = Arc::clone(&server_stop);
    let event_tx_stream = Arc::new(Mutex::new(None));
    let event_tx_clone = Arc::clone(&event_tx_stream);
    let events_thread = thread::spawn(move || {
        let _ = events_listener.set_nonblocking(true);
        while !events_stop.load(Ordering::Relaxed) {
            match events_listener.accept() {
                Ok((stream, _)) => {
                    *event_tx_clone.lock().unwrap() = Some(stream);
                    break;
                }
                Err(e) if e.kind() == ErrorKind::WouldBlock => {
                    thread::sleep(Duration::from_millis(5));
                }
                Err(_) => break,
            }
        }
    });

    let bridge = HyprlandBridge::connect_with_sockets(HyprlandSockets {
        cmd: cmd_path,
        events: events_path,
    })
    .expect("bridge should connect to mock sockets");
    let mut host = WaylandBridgeHost::new(Box::new(bridge));

    assert_eq!(host.name(), "hyprland");
    assert_eq!(host.primary_output().as_deref(), Some("DP-1"));
    assert_eq!(
        host.active_window_rect(),
        Some(ScreenBounds::new(200, 180, 800, 500))
    );
    assert_eq!(host.cursor_position(), Some((420.0, 310.0)));

    // Wait for worker to connect to mock `.socket2.sock`, then update window geometry & emit an event.
    let deadline = Instant::now() + Duration::from_secs(2);
    while event_tx_stream.lock().unwrap().is_none() && Instant::now() < deadline {
        thread::sleep(Duration::from_millis(10));
    }
    *clients_response.lock().unwrap() = r#"[{
        "address": "0x1",
        "mapped": true,
        "at": [340, 260],
        "size": [800, 500],
        "workspace": { "id": 1 },
        "floating": true,
        "monitor": 0,
        "fullscreen": 0,
        "focusHistoryID": 0
    }]"#
    .to_string();

    if let Some(stream) = event_tx_stream.lock().unwrap().as_mut() {
        stream.write_all(b"movewindowv2>>1,1,1\n").unwrap();
    }

    let deadline = Instant::now() + Duration::from_secs(2);
    let mut updated = None;
    while Instant::now() < deadline {
        let rect = host.active_window_rect();
        if rect == Some(ScreenBounds::new(340, 260, 800, 500)) {
            updated = rect;
            break;
        }
        thread::sleep(Duration::from_millis(10));
    }
    assert_eq!(updated, Some(ScreenBounds::new(340, 260, 800, 500)));

    drop(host);
    server_stop.store(true, Ordering::Relaxed);
    let _ = cmd_thread.join();
    let _ = events_thread.join();
    let _ = std::fs::remove_dir_all(&dir);
}
