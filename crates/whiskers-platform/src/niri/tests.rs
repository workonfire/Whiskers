use std::io::{BufRead, BufReader, ErrorKind, Write};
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

fn sample_outputs() -> HashMap<String, NiriOutput> {
    let mut map = HashMap::new();
    map.insert(
        "DP-1".to_string(),
        NiriOutput {
            name: "DP-1".to_string(),
            logical: Some(NiriLogicalOutput {
                x: 0,
                y: 0,
                width: 1920,
                height: 1080,
            }),
        },
    );
    map.insert(
        "HDMI-A-1".to_string(),
        NiriOutput {
            name: "HDMI-A-1".to_string(),
            logical: Some(NiriLogicalOutput {
                x: 1920,
                y: 0,
                width: 2560,
                height: 1440,
            }),
        },
    );
    map
}

#[test]
fn niri_model_tracks_floating_positions_fullscreen_overview_and_unknown_events() {
    let mut model = NiriModel {
        outputs: sample_outputs(),
        ..Default::default()
    };

    assert!(model.apply_event_line(
        r#"{"WorkspacesChanged":{"workspaces":[
            {"id":1,"output":"DP-1","is_active":true,"is_focused":true,"active_window_id":10},
            {"id":2,"output":"DP-1","is_active":false,"is_focused":false,"active_window_id":99},
            {"id":3,"output":"HDMI-A-1","is_active":true,"is_focused":false,"active_window_id":20}
        ]}}"#
    ));

    assert!(model.apply_event_line(
        r#"{"WindowsChanged":{"windows":[
            {
                "id":10,
                "title":"Float Top",
                "app_id":"org.gnome.Calculator",
                "workspace_id":1,
                "is_focused":true,
                "is_floating":true,
                "focus_timestamp":{"secs":200,"nanos":0},
                "layout":{
                    "tile_size":[620.0,420.0],
                    "window_size":[600,400],
                    "tile_pos_in_workspace_view":[300.0,200.0],
                    "window_offset_in_tile":[10.0,10.0]
                }
            },
            {
                "id":11,
                "title":"Float Behind",
                "app_id":"foot",
                "workspace_id":1,
                "is_focused":false,
                "is_floating":true,
                "focus_timestamp":{"secs":100,"nanos":0},
                "layout":{
                    "tile_size":[700.0,500.0],
                    "window_size":[700,500],
                    "tile_pos_in_workspace_view":[250.0,180.0],
                    "window_offset_in_tile":[0.0,0.0]
                }
            },
            {
                "id":12,
                "title":"Tiled Without Coords",
                "app_id":"firefox",
                "workspace_id":1,
                "is_focused":false,
                "is_floating":false,
                "layout":{
                    "tile_size":[960.0,1040.0],
                    "window_size":[960,1040],
                    "tile_pos_in_workspace_view":null,
                    "window_offset_in_tile":[0.0,0.0]
                }
            },
            {
                "id":20,
                "title":"Fullscreen Game on Mon2",
                "app_id":"steam_app_1",
                "workspace_id":3,
                "is_focused":false,
                "is_floating":false,
                "layout":{
                    "tile_size":[2560.0,1440.0],
                    "window_size":[2560,1440],
                    "tile_pos_in_workspace_view":null,
                    "window_offset_in_tile":[0.0,0.0]
                }
            },
            {
                "id":99,
                "title":"Inactive WS Window",
                "app_id":"code",
                "workspace_id":2,
                "is_focused":false,
                "is_floating":true,
                "layout":{
                    "tile_size":[800.0,600.0],
                    "window_size":[800,600],
                    "tile_pos_in_workspace_view":[100.0,100.0],
                    "window_offset_in_tile":[0.0,0.0]
                }
            },
            {
                "id":100,
                "title":"whiskers-pet",
                "app_id":"eu.wzium.Whiskers.Pet",
                "workspace_id":1,
                "is_focused":false,
                "is_floating":true,
                "layout":{
                    "tile_size":[160.0,160.0],
                    "window_size":[160,160],
                    "tile_pos_in_workspace_view":[50.0,50.0],
                    "window_offset_in_tile":[0.0,0.0]
                }
            }
        ]}}"#
    ));

    // Unknown future Niri events must be ignored safely without breaking state.
    assert!(!model.apply_event_line(r#"{"ConfigLoaded":{"failed":false}}"#));
    assert!(!model.apply_event_line(r#"{"KeyboardLayoutsChanged":{"keyboard_layouts":{}}}"#));

    let snap = model.build_snapshot();
    assert_eq!(snap.primary_output.as_deref(), Some("DP-1"));
    assert!(!snap.overview_active);

    // Front-to-back: fullscreen on mon2, then focused float 10, then older float 11.
    // Tiled window 12 (no viewport coords), inactive WS window 99, and own pet 100 are omitted.
    let ids: Vec<&str> = snap.windows.iter().map(|w| w.id.as_str()).collect();
    assert_eq!(ids, vec!["20", "10", "11"]);
    assert_eq!(snap.windows[1].bounds, ScreenBounds::new(310, 210, 600, 400));
    assert!(snap.windows[1].active);

    // Monitor 2 is fullscreen; monitor 1 is NOT.
    let tracker = WindowPerchTracker::new();
    assert!(!tracker.is_fullscreen_active(&snap, ScreenBounds::new(0, 0, 1920, 1080)));
    assert!(tracker.is_fullscreen_active(&snap, ScreenBounds::new(1920, 0, 2560, 1440)));

    // Overview mode hides on monitor 1 too.
    assert!(model.apply_event_line(r#"{"OverviewOpenedOrClosed":{"is_open":true}}"#));
    let overview_snap = model.build_snapshot();
    assert!(overview_snap.overview_active);
    assert!(tracker.is_fullscreen_active(&overview_snap, ScreenBounds::new(0, 0, 1920, 1080)));

    assert!(model.apply_event_line(r#"{"OverviewOpenedOrClosed":{"is_open":false}}"#));
    assert!(model.apply_event_line(
        r#"{"WindowLayoutsChanged":{"changes":[[10,{
            "tile_size":[620.0,420.0],
            "window_size":[600,400],
            "tile_pos_in_workspace_view":[450.0,260.0],
            "window_offset_in_tile":[10.0,10.0]
        }]]}}"#
    ));
    let moved = model.build_snapshot();
    assert_eq!(moved.windows[1].bounds, ScreenBounds::new(460, 270, 600, 400));
}

#[test]
fn niri_bridge_connects_to_mock_socket_and_streams_events() {
    let dir = std::env::temp_dir().join(format!("whiskers-niri-ipc-test-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let sock_path = dir.join("niri.sock");
    let listener = UnixListener::bind(&sock_path).unwrap();
    listener.set_nonblocking(true).unwrap();

    let server_stop = Arc::new(AtomicBool::new(false));
    let event_stream_tx = Arc::new(Mutex::new(None));

    let stop_flag = Arc::clone(&server_stop);
    let tx_slot = Arc::clone(&event_stream_tx);
    let server = thread::spawn(move || {
        while !stop_flag.load(Ordering::Relaxed) {
            match listener.accept() {
                Ok((mut stream, _)) => {
                    let _ = stream.set_read_timeout(Some(Duration::from_millis(250)));
                    let mut reader = BufReader::new(stream.try_clone().unwrap());
                    let mut req = String::new();
                    if reader.read_line(&mut req).unwrap_or(0) == 0 {
                        continue;
                    }
                    match req.trim() {
                        "\"Outputs\"" => {
                            let _ = stream.write_all(
                                br#"{"Ok":{"Outputs":{"DP-1":{"name":"DP-1","logical":{"x":0,"y":0,"width":1920,"height":1080}}}}}"#,
                            );
                            let _ = stream.write_all(b"\n");
                        }
                        "\"Workspaces\"" => {
                            let _ = stream.write_all(
                                br#"{"Ok":{"Workspaces":[{"id":1,"output":"DP-1","is_active":true,"is_focused":true,"active_window_id":7}]}}"#,
                            );
                            let _ = stream.write_all(b"\n");
                        }
                        "\"Windows\"" => {
                            let _ = stream.write_all(
                                br#"{"Ok":{"Windows":[{"id":7,"title":"Term","app_id":"foot","workspace_id":1,"is_focused":true,"is_floating":true,"layout":{"tile_size":[800.0,500.0],"window_size":[800,500],"tile_pos_in_workspace_view":[200.0,160.0],"window_offset_in_tile":[0.0,0.0]}}]}}"#,
                            );
                            let _ = stream.write_all(b"\n");
                        }
                        "\"EventStream\"" => {
                            let _ = stream.write_all(b"{\"Ok\":\"Handled\"}\n");
                            *tx_slot.lock().unwrap() = Some(stream);
                        }
                        _ => {
                            let _ = stream.write_all(b"{\"Err\":\"unknown\"}\n");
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

    let bridge = NiriBridge::connect_with_socket(sock_path).expect("NiriBridge should connect");
    let mut host = WaylandBridgeHost::new(Box::new(bridge));
    let monitor = ScreenBounds::new(0, 0, 1920, 1080);

    assert_eq!(host.name(), "niri");
    assert!(host.capabilities().overview_detection);
    assert!(!host.capabilities().global_cursor);
    assert_eq!(host.cursor_position(), None);
    assert_eq!(host.primary_output().as_deref(), Some("DP-1"));
    assert_eq!(
        host.active_window_rect(),
        Some(ScreenBounds::new(200, 160, 800, 500))
    );
    assert!(!host.is_fullscreen_active(monitor));

    // Wait for EventStream connection, then push layout move & overview open events.
    let deadline = Instant::now() + Duration::from_secs(2);
    while event_stream_tx.lock().unwrap().is_none() && Instant::now() < deadline {
        thread::sleep(Duration::from_millis(10));
    }
    if let Some(stream) = event_stream_tx.lock().unwrap().as_mut() {
        stream
            .write_all(
                br#"{"WindowLayoutsChanged":{"changes":[[7,{"tile_size":[800.0,500.0],"window_size":[800,500],"tile_pos_in_workspace_view":[340.0,220.0],"window_offset_in_tile":[0.0,0.0]}]]}}"#,
            )
            .unwrap();
        stream.write_all(b"\n").unwrap();
        stream
            .write_all(b"{\"OverviewOpenedOrClosed\":{\"is_open\":true}}\n")
            .unwrap();
    }

    let deadline = Instant::now() + Duration::from_secs(2);
    let mut synced = false;
    while Instant::now() < deadline {
        if host.active_window_rect() == Some(ScreenBounds::new(340, 220, 800, 500))
            && host.is_fullscreen_active(monitor)
        {
            synced = true;
            break;
        }
        thread::sleep(Duration::from_millis(10));
    }
    assert!(synced, "NiriBridge should apply streamed layout and overview events");

    drop(host);
    server_stop.store(true, Ordering::Relaxed);
    let _ = server.join();
    let _ = std::fs::remove_dir_all(&dir);
}
