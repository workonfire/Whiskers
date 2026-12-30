use super::*;
use crate::WindowPerchAnchor;
use crate::wayland_bridge::WindowPerchTracker;

#[test]
fn parses_kwin_state_payload_and_tracks_fullscreen_and_stacking() {
    let payload = concat!(
        "W\t{win-top}\t1\t0\t300\t200\t900\t600\n",
        "W\t{win-bg}\t0\t0\t100\t180\t1200\t700\n",
        "W\t{win-fs}\t0\t1\t1920\t0\t2560\t1440\n",
    );
    let parsed = parse_kwin_state_payload(payload);
    assert_eq!(parsed.windows.len(), 3);
    assert_eq!(parsed.windows[0].id, "{win-top}");
    assert!(parsed.windows[0].active);
    assert!(!parsed.windows[0].fullscreen);
    assert_eq!(
        parsed.windows[0].bounds,
        ScreenBounds::new(300, 200, 900, 600)
    );

    assert_eq!(parsed.fullscreen_rects.len(), 1);
    assert_eq!(
        parsed.fullscreen_rects[0],
        ScreenBounds::new(1920, 0, 2560, 1440)
    );
}

#[test]
fn kwin_payload_works_with_shared_window_perch_tracker() {
    let monitor = ScreenBounds::new(0, 0, 1920, 1080);
    let state = parse_kwin_state_payload(concat!(
        "W\t{front-unfocused}\t0\t0\t400\t220\t700\t500\n",
        "W\t{back-focused}\t1\t0\t350\t210\t900\t600\n",
        "W\t{other-mon-fs}\t0\t1\t1920\t0\t2560\t1440\n",
    ));

    let mut tracker = WindowPerchTracker::new();
    assert!(!tracker.is_fullscreen_active(&state, monitor));
    assert!(tracker.is_fullscreen_active(&state, ScreenBounds::new(1920, 0, 2560, 1440)));

    let found = tracker.find_perch_window_at(&state, 600, 230, 160, 160, monitor);
    assert_eq!(found, Some(ScreenBounds::new(400, 220, 700, 500)));

    let anchor = WindowPerchAnchor {
        offset_x: 200,
        offset_y: -70,
        pet_width: 80,
        pet_height: 80,
        target_rect: ScreenBounds::new(400, 220, 700, 500),
    };
    tracker.set_window_perch_anchor(&state, Some(anchor));
    assert_eq!(tracker.latched_window_id(), Some("{front-unfocused}"));

    let moved_state = parse_kwin_state_payload(concat!(
        "W\t{front-unfocused}\t0\t0\t520\t300\t700\t500\n",
        "W\t{back-focused}\t1\t0\t350\t210\t900\t600\n",
    ));
    assert_eq!(
        tracker.active_window_rect(&moved_state),
        Some(ScreenBounds::new(520, 300, 700, 500))
    );
}
