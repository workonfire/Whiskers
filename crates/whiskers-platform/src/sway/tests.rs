use std::io::Cursor;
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
fn ipc_framing_roundtrips_and_rejects_bad_magic() {
    let mut buf = Vec::new();
    write_ipc_message(&mut buf, IPC_GET_TREE, b"hello").unwrap();
    let mut cursor = Cursor::new(buf);
    let (msg_type, payload) = read_ipc_message(&mut cursor).unwrap();
    assert_eq!(msg_type, IPC_GET_TREE);
    assert_eq!(payload, b"hello");

    let mut bad = Cursor::new(b"notipc\x00\x00\x00\x00\x00\x00\x00\x00".to_vec());
    assert!(read_ipc_message(&mut bad).is_err());
}

#[test]
fn parses_sway_tree_filtering_scratchpad_hidden_tabs_and_ordering_stacking() {
    let tree = r#"{
        "id": 1,
        "type": "root",
        "nodes": [
            {
                "id": 2,
                "type": "output",
                "name": "__i3",
                "active": false,
                "nodes": [
                    {
                        "id": 3,
                        "type": "workspace",
                        "name": "__i3_scratch",
                        "visible": true,
                        "floating_nodes": [
                            {
                                "id": 900,
                                "type": "floating_con",
                                "pid": 100,
                                "app_id": "scratch",
                                "visible": true,
                                "rect": {"x": 100, "y": 100, "width": 800, "height": 500}
                            }
                        ]
                    }
                ]
            },
            {
                "id": 10,
                "type": "output",
                "name": "DP-1",
                "active": true,
                "focused": true,
                "nodes": [
                    {
                        "id": 11,
                        "type": "workspace",
                        "name": "1",
                        "visible": true,
                        "focused": true,
                        "focus": [102, 101, 200],
                        "floating_nodes": [
                            {
                                "id": 101,
                                "type": "floating_con",
                                "pid": 101,
                                "app_id": "float-back",
                                "focused": false,
                                "visible": true,
                                "rect": {"x": 300, "y": 180, "width": 700, "height": 500}
                            },
                            {
                                "id": 102,
                                "type": "floating_con",
                                "pid": 102,
                                "app_id": "float-top",
                                "focused": true,
                                "visible": true,
                                "rect": {"x": 420, "y": 220, "width": 600, "height": 420}
                            },
                            {
                                "id": 103,
                                "type": "floating_con",
                                "pid": 103,
                                "app_id": "eu.wzium.Whiskers.Pet",
                                "name": "whiskers-pet",
                                "visible": true,
                                "rect": {"x": 50, "y": 50, "width": 160, "height": 160}
                            }
                        ],
                        "nodes": [
                            {
                                "id": 200,
                                "type": "con",
                                "layout": "tabbed",
                                "focus": [201, 202],
                                "nodes": [
                                    {
                                        "id": 201,
                                        "type": "con",
                                        "pid": 201,
                                        "app_id": "visible-tab",
                                        "visible": true,
                                        "rect": {"x": 0, "y": 30, "width": 1920, "height": 1050}
                                    },
                                    {
                                        "id": 202,
                                        "type": "con",
                                        "pid": 202,
                                        "app_id": "hidden-tab",
                                        "visible": true,
                                        "rect": {"x": 0, "y": 30, "width": 1920, "height": 1050}
                                    }
                                ]
                            }
                        ]
                    },
                    {
                        "id": 12,
                        "type": "workspace",
                        "name": "2",
                        "visible": false,
                        "nodes": [
                            {
                                "id": 301,
                                "type": "con",
                                "pid": 301,
                                "app_id": "other-ws-fs",
                                "fullscreen_mode": 1,
                                "rect": {"x": 0, "y": 0, "width": 1920, "height": 1080}
                            }
                        ]
                    }
                ]
            },
            {
                "id": 20,
                "type": "output",
                "name": "HDMI-A-1",
                "active": true,
                "focused": false,
                "nodes": [
                    {
                        "id": 21,
                        "type": "workspace",
                        "name": "3",
                        "visible": true,
                        "focused": false,
                        "nodes": [
                            {
                                "id": 401,
                                "type": "con",
                                "pid": 401,
                                "app_id": "game",
                                "fullscreen_mode": 1,
                                "visible": true,
                                "rect": {"x": 1920, "y": 0, "width": 2560, "height": 1440}
                            }
                        ]
                    }
                ]
            }
        ]
    }"#;

    let snap = parse_sway_tree(tree).expect("valid Sway GET_TREE");
    assert_eq!(snap.primary_output.as_deref(), Some("DP-1"));
    assert!(!snap.fullscreen_active_any);

    // Front-to-back: fullscreen 401 (on mon 2), then float-top 102 (rank 0), float-back 101 (rank 1),
    // then active visible tab 201. Hidden tab 202, scratchpad 900, inactive ws 301, own pet 103 excluded.
    let ids: Vec<&str> = snap.windows.iter().map(|w| w.id.as_str()).collect();
    assert_eq!(ids, vec!["401", "102", "101", "201"]);
    assert!(snap.windows[1].active);
    assert_eq!(snap.windows[1].bounds, ScreenBounds::new(420, 220, 600, 420));

    let tracker = WindowPerchTracker::new();
    assert!(!tracker.is_fullscreen_active(&snap, ScreenBounds::new(0, 0, 1920, 1080)));
    assert!(tracker.is_fullscreen_active(&snap, ScreenBounds::new(1920, 0, 2560, 1440)));
}

#[test]
fn global_fullscreen_mode_2_hides_across_all_monitors() {
    let tree = r#"{
        "id": 1,
        "type": "root",
        "nodes": [{
            "id": 10,
            "type": "output",
            "name": "DP-1",
            "active": true,
            "focused": true,
            "nodes": [{
                "id": 11,
                "type": "workspace",
                "name": "1",
                "visible": true,
                "focused": true,
                "nodes": [{
                    "id": 500,
                    "type": "con",
                    "pid": 500,
                    "app_id": "mpv",
                    "fullscreen_mode": 2,
                    "visible": true,
                    "rect": {"x": 0, "y": 0, "width": 1920, "height": 1080}
                }]
            }]
        }]
    }"#;

    let snap = parse_sway_tree(tree).unwrap();
    assert!(snap.fullscreen_active_any);
    let tracker = WindowPerchTracker::new();
    assert!(tracker.is_fullscreen_active(&snap, ScreenBounds::new(1920, 0, 2560, 1440)));
}

#[test]
fn sway_bridge_connects_to_mock_socket_and_updates_on_events() {
    let dir = std::env::temp_dir().join(format!("whiskers-sway-ipc-test-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let sock_path = dir.join("sway.sock");
    let listener = UnixListener::bind(&sock_path).unwrap();
    listener.set_nonblocking(true).unwrap();

    let tree_json = Arc::new(Mutex::new(
        r#"{
            "id": 1,
            "type": "root",
            "nodes": [{
                "id": 10,
                "type": "output",
                "name": "DP-1",
                "active": true,
                "focused": true,
                "nodes": [{
                    "id": 11,
                    "type": "workspace",
                    "name": "1",
                    "visible": true,
                    "focused": true,
                    "floating_nodes": [{
                        "id": 42,
                        "type": "floating_con",
                        "pid": 42,
                        "app_id": "foot",
                        "focused": true,
                        "visible": true,
                        "rect": {"x": 200, "y": 150, "width": 700, "height": 480}
                    }]
                }]
            }]
        }"#
        .to_string(),
    ));
    let server_stop = Arc::new(AtomicBool::new(false));
    let sub_stream = Arc::new(Mutex::new(None));

    let tree_clone = Arc::clone(&tree_json);
    let stop_clone = Arc::clone(&server_stop);
    let sub_clone = Arc::clone(&sub_stream);
    let server = thread::spawn(move || {
        while !stop_clone.load(Ordering::Relaxed) {
            match listener.accept() {
                Ok((mut stream, _)) => {
                    let _ = stream.set_read_timeout(Some(Duration::from_millis(250)));
                    if let Ok((msg_type, _payload)) = read_ipc_message(&mut stream) {
                        match msg_type {
                            IPC_GET_TREE => {
                                let body = tree_clone.lock().unwrap().clone();
                                let _ = write_ipc_message(&mut stream, IPC_GET_TREE, body.as_bytes());
                            }
                            IPC_SUBSCRIBE => {
                                let _ = write_ipc_message(
                                    &mut stream,
                                    IPC_SUBSCRIBE,
                                    br#"{"success":true}"#,
                                );
                                *sub_clone.lock().unwrap() = Some(stream);
                            }
                            _ => {}
                        }
                    }
                }
                Err(e) if e.kind() == ErrorKind::WouldBlock => {
                    thread::sleep(Duration::from_millis(5));
                }
                Err(_) => break,
            }
        }
    });

    let bridge = SwayBridge::connect_with_socket(sock_path).expect("SwayBridge should connect");
    let mut host = WaylandBridgeHost::new(Box::new(bridge));
    assert_eq!(host.name(), "sway");
    assert!(host.capabilities().window_geometry);
    assert!(host.capabilities().fullscreen_detection);
    assert!(!host.capabilities().global_cursor);
    assert_eq!(host.primary_output().as_deref(), Some("DP-1"));
    assert_eq!(
        host.active_window_rect(),
        Some(ScreenBounds::new(200, 150, 700, 480))
    );

    // Wait for subscribe socket, update tree, and push a Sway window event (`0x8000_0003`).
    let deadline = Instant::now() + Duration::from_secs(2);
    while sub_stream.lock().unwrap().is_none() && Instant::now() < deadline {
        thread::sleep(Duration::from_millis(10));
    }

    *tree_json.lock().unwrap() = r#"{
        "id": 1,
        "type": "root",
        "nodes": [{
            "id": 10,
            "type": "output",
            "name": "DP-1",
            "active": true,
            "focused": true,
            "nodes": [{
                "id": 11,
                "type": "workspace",
                "name": "1",
                "visible": true,
                "focused": true,
                "floating_nodes": [{
                    "id": 42,
                    "type": "floating_con",
                    "pid": 42,
                    "app_id": "foot",
                    "focused": true,
                    "visible": true,
                    "rect": {"x": 380, "y": 240, "width": 700, "height": 480}
                }]
            }]
        }]
    }"#
    .to_string();

    if let Some(stream) = sub_stream.lock().unwrap().as_mut() {
        write_ipc_message(stream, 0x8000_0003, br#"{"change":"move"}"#).unwrap();
    }

    let deadline = Instant::now() + Duration::from_secs(2);
    let mut updated = None;
    while Instant::now() < deadline {
        let rect = host.active_window_rect();
        if rect == Some(ScreenBounds::new(380, 240, 700, 480)) {
            updated = rect;
            break;
        }
        thread::sleep(Duration::from_millis(10));
    }
    assert_eq!(updated, Some(ScreenBounds::new(380, 240, 700, 480)));

    drop(host);
    server_stop.store(true, Ordering::Relaxed);
    let _ = server.join();
    let _ = std::fs::remove_dir_all(&dir);
}
