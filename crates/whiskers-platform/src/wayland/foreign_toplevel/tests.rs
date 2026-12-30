use std::collections::HashMap;

use smithay_client_toolkit::reexports::client::backend::ObjectId;
use smithay_client_toolkit::reexports::protocols_wlr::foreign_toplevel::v1::client::zwlr_foreign_toplevel_handle_v1::State;
use whiskers_core::ScreenBounds;

use crate::wayland_bridge::WindowPerchTracker;

use super::*;

fn encode_states(states: &[State]) -> Vec<u8> {
    let mut out = Vec::with_capacity(states.len() * 4);
    for &st in states {
        out.extend_from_slice(&(st as u32).to_ne_bytes());
    }
    out
}

#[test]
fn parses_wlr_foreign_toplevel_state_arrays() {
    assert_eq!(parse_toplevel_states(&[]), (false, false));
    assert_eq!(
        parse_toplevel_states(&encode_states(&[State::Activated, State::Maximized])),
        (false, false)
    );
    assert_eq!(
        parse_toplevel_states(&encode_states(&[State::Activated, State::Fullscreen])),
        (true, false)
    );
    assert_eq!(
        parse_toplevel_states(&encode_states(&[State::Fullscreen, State::Minimized])),
        (true, true)
    );
}

#[test]
fn foreign_toplevel_snapshot_handles_per_output_minimized_and_fallback_fullscreen() {
    let mon1 = ScreenBounds::new(0, 0, 1920, 1080);
    let mon2 = ScreenBounds::new(1920, 0, 2560, 1440);
    let mut outputs = HashMap::new();
    outputs.insert(ObjectId::null(), mon2);

    // Minimized fullscreen and own pet are ignored; fullscreen on mon2 only marks mon2.
    let entries = vec![
        ForeignToplevelFields {
            title: "Minimized Game".into(),
            app_id: "game".into(),
            fullscreen: true,
            minimized: true,
            outputs: vec![],
        },
        ForeignToplevelFields {
            title: PET_WINDOW_TITLE.into(),
            app_id: PET_APP_ID.into(),
            fullscreen: true,
            minimized: false,
            outputs: vec![],
        },
        ForeignToplevelFields {
            title: "Video".into(),
            app_id: "mpv".into(),
            fullscreen: true,
            minimized: false,
            outputs: vec![ObjectId::null()],
        },
    ];

    let snap = build_foreign_toplevel_snapshot(&entries, &outputs);
    let tracker = WindowPerchTracker::new();
    assert!(!snap.fullscreen_active_any);
    assert_eq!(snap.fullscreen_rects, vec![mon2]);
    assert!(!tracker.is_fullscreen_active(&snap, mon1));
    assert!(tracker.is_fullscreen_active(&snap, mon2));

    // When compositor doesn't report output_enter for a fullscreen window, fall back to fullscreen_active_any.
    let unknown_out_entries = vec![ForeignToplevelFields {
        title: "No-Output Fullscreen".into(),
        app_id: "mpv".into(),
        fullscreen: true,
        minimized: false,
        outputs: vec![],
    }];
    let fallback_snap = build_foreign_toplevel_snapshot(&unknown_out_entries, &outputs);
    assert!(fallback_snap.fullscreen_active_any);
    assert!(tracker.is_fullscreen_active(&fallback_snap, mon1));
}
