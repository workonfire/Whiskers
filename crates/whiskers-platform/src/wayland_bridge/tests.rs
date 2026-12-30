use std::sync::{Arc, Mutex};

use whiskers_core::ScreenBounds;

use super::*;

struct MockBridge {
    snapshot: Arc<Mutex<Arc<DesktopSnapshot>>>,
    cursor: Arc<Mutex<Option<(f32, f32)>>>,
    caps: BridgeCapabilities,
}

impl WaylandDesktopBridge for MockBridge {
    fn name(&self) -> &'static str {
        "mock-wm"
    }

    fn capabilities(&self) -> BridgeCapabilities {
        self.caps
    }

    fn desktop_snapshot(&mut self) -> Arc<DesktopSnapshot> {
        Arc::clone(&self.snapshot.lock().unwrap())
    }

    fn cursor_position(&mut self) -> Option<(f32, f32)> {
        *self.cursor.lock().unwrap()
    }
}

fn win(id: &str, active: bool, fullscreen: bool, bounds: ScreenBounds) -> DesktopWindowInfo {
    DesktopWindowInfo {
        id: id.to_string(),
        bounds,
        active,
        fullscreen,
    }
}

#[test]
fn perch_tracker_prefers_topmost_tracks_moves_and_detaches_on_occlusion_or_close() {
    let monitor = ScreenBounds::new(0, 0, 1920, 1080);
    let initial = DesktopSnapshot {
        windows: vec![
            win("front-unfocused", false, false, ScreenBounds::new(400, 220, 700, 500)),
            win("back-focused", true, false, ScreenBounds::new(350, 210, 900, 600)),
            win("other-mon-fs", false, true, ScreenBounds::new(1920, 0, 2560, 1440)),
        ],
        fullscreen_rects: vec![ScreenBounds::new(1920, 0, 2560, 1440)],
        ..Default::default()
    };

    let mut tracker = WindowPerchTracker::new();

    // Fullscreen on monitor 2 does not mark monitor 1 fullscreen.
    assert!(!tracker.is_fullscreen_active(&initial, monitor));
    assert!(tracker.is_fullscreen_active(&initial, ScreenBounds::new(1920, 0, 2560, 1440)));

    let found = tracker.find_perch_window_at(&initial, 600, 230, 160, 160, monitor);
    assert_eq!(found, Some(ScreenBounds::new(400, 220, 700, 500)));

    let anchor = WindowPerchAnchor {
        offset_x: 200,
        offset_y: -70,
        pet_width: 80,
        pet_height: 80,
        target_rect: ScreenBounds::new(400, 220, 700, 500),
    };
    tracker.set_window_perch_anchor(&initial, Some(anchor));
    assert_eq!(tracker.latched_window_id(), Some("front-unfocused"));

    // Window moves -> tracker follows the latched window.
    let moved = DesktopSnapshot {
        windows: vec![
            win("front-unfocused", false, false, ScreenBounds::new(520, 300, 700, 500)),
            win("back-focused", true, false, ScreenBounds::new(350, 210, 900, 600)),
        ],
        ..Default::default()
    };
    assert_eq!(
        tracker.active_window_rect(&moved),
        Some(ScreenBounds::new(520, 300, 700, 500))
    );

    // Side-by-side active window stacked above the perched window does NOT detach it.
    let side_by_side = DesktopSnapshot {
        windows: vec![
            win("side-active", true, false, ScreenBounds::new(1300, 120, 550, 700)),
            win("front-unfocused", false, false, ScreenBounds::new(520, 300, 700, 500)),
        ],
        ..Default::default()
    };
    assert_eq!(
        tracker.active_window_rect(&side_by_side),
        Some(ScreenBounds::new(520, 300, 700, 500))
    );

    // Covering active window raised above the perched window cleanly unlatches it.
    let occluded = DesktopSnapshot {
        windows: vec![
            win("covering-active", true, false, ScreenBounds::new(480, 200, 800, 650)),
            win("front-unfocused", false, false, ScreenBounds::new(520, 300, 700, 500)),
        ],
        ..Default::default()
    };
    assert_eq!(tracker.active_window_rect(&occluded), None);
    assert_eq!(tracker.latched_window_id(), None);
    assert_eq!(tracker.latched_anchor(), None);

    // Re-latch and verify closing/minimizing the latched window returns None cleanly.
    tracker.set_window_perch_anchor(&moved, Some(WindowPerchAnchor {
        target_rect: ScreenBounds::new(520, 300, 700, 500),
        ..anchor
    }));
    assert_eq!(tracker.latched_window_id(), Some("front-unfocused"));

    let closed = DesktopSnapshot {
        windows: vec![win("back-focused", true, false, ScreenBounds::new(350, 210, 900, 600))],
        ..Default::default()
    };
    assert_eq!(tracker.active_window_rect(&closed), None);
    assert_eq!(tracker.latched_window_id(), None);
}

#[test]
fn overview_and_fullscreen_any_flags_hide_on_any_monitor() {
    let monitor = ScreenBounds::new(0, 0, 1920, 1080);
    let tracker = WindowPerchTracker::new();

    let overview = DesktopSnapshot {
        overview_active: true,
        ..Default::default()
    };
    assert!(tracker.is_fullscreen_active(&overview, monitor));

    let fs_any = DesktopSnapshot {
        fullscreen_active_any: true,
        ..Default::default()
    };
    assert!(tracker.is_fullscreen_active(&fs_any, monitor));
}

#[test]
fn bridge_host_delegates_snapshot_cursor_and_perching() {
    let monitor = ScreenBounds::new(0, 0, 1920, 1080);
    let snapshot_cell = Arc::new(Mutex::new(Arc::new(DesktopSnapshot {
        windows: vec![win("w1", true, false, ScreenBounds::new(200, 180, 900, 600))],
        primary_output: Some("DP-1".to_string()),
        ..Default::default()
    })));
    let cursor_cell = Arc::new(Mutex::new(Some((640.0, 360.0))));

    let caps = BridgeCapabilities {
        window_geometry: true,
        fullscreen_detection: true,
        global_cursor: true,
        overview_detection: false,
    };
    let mut host = WaylandBridgeHost::new(Box::new(MockBridge {
        snapshot: Arc::clone(&snapshot_cell),
        cursor: Arc::clone(&cursor_cell),
        caps,
    }));

    assert_eq!(host.name(), "mock-wm");
    assert_eq!(host.capabilities(), caps);
    assert_eq!(host.cursor_position(), Some((640.0, 360.0)));
    assert_eq!(host.primary_output().as_deref(), Some("DP-1"));
    assert!(!host.is_fullscreen_active(monitor));
    assert_eq!(
        host.active_window_rect(),
        Some(ScreenBounds::new(200, 180, 900, 600))
    );

    let found = host.find_perch_window_at(450, 190, 160, 160, monitor);
    assert_eq!(found, Some(ScreenBounds::new(200, 180, 900, 600)));
    host.set_window_perch_anchor(Some(WindowPerchAnchor {
        offset_x: 100,
        offset_y: -70,
        pet_width: 80,
        pet_height: 80,
        target_rect: ScreenBounds::new(200, 180, 900, 600),
    }));

    // Simulate the latched window moving on the next compositor update.
    *snapshot_cell.lock().unwrap() = Arc::new(DesktopSnapshot {
        windows: vec![win("w1", true, false, ScreenBounds::new(260, 220, 900, 600))],
        ..Default::default()
    });
    assert_eq!(
        host.active_window_rect(),
        Some(ScreenBounds::new(260, 220, 900, 600))
    );

    host.set_window_perch_anchor(None);
}
