use super::*;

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
    assert_eq!(parsed.windows[0].bounds, ScreenBounds::new(300, 200, 900, 600));

    assert_eq!(parsed.fullscreen_rects.len(), 1);
    assert_eq!(
        parsed.fullscreen_rects[0],
        ScreenBounds::new(1920, 0, 2560, 1440)
    );
}

#[test]
fn perch_probe_prefers_topmost_window_and_tracks_latched_window_moves() {
    let monitor = ScreenBounds::new(0, 0, 1920, 1080);
    let state = parse_kwin_state_payload(concat!(
        "W\t{front-unfocused}\t0\t0\t400\t220\t700\t500\n",
        "W\t{back-focused}\t1\t0\t350\t210\t900\t600\n",
        "W\t{other-mon-fs}\t0\t1\t1920\t0\t2560\t1440\n",
    ));

    // Fullscreen on monitor 2 does not mark monitor 1 fullscreen.
    assert!(!is_fullscreen_on_monitor(&state, monitor));
    assert!(is_fullscreen_on_monitor(
        &state,
        ScreenBounds::new(1920, 0, 2560, 1440)
    ));

    let mut candidate = None;
    let mut latched = None;
    let mut latched_anchor = None;
    let found = find_perch_window_in_state(
        &state,
        600,
        230,
        160,
        160,
        monitor,
        &mut candidate,
        &mut latched,
        &mut latched_anchor,
    );
    assert_eq!(found, Some(ScreenBounds::new(400, 220, 700, 500)));

    // Latch onto the unfocused topmost window and verify tracking follows its geometry.
    let anchor = WindowPerchAnchor {
        offset_x: 200,
        offset_y: -70,
        pet_width: 80,
        pet_height: 80,
        target_rect: ScreenBounds::new(400, 220, 700, 500),
    };
    latched_anchor = Some(anchor);
    latch_window_in_state(
        &state,
        anchor.target_rect,
        &candidate,
        &mut latched,
    );
    assert_eq!(latched.as_deref(), Some("{front-unfocused}"));

    let moved_state = parse_kwin_state_payload(concat!(
        "W\t{front-unfocused}\t0\t0\t520\t300\t700\t500\n",
        "W\t{back-focused}\t1\t0\t350\t210\t900\t600\n",
    ));
    assert_eq!(
        resolve_active_window_rect(&moved_state, &mut latched, &mut latched_anchor),
        Some(ScreenBounds::new(520, 300, 700, 500))
    );

    // A side-by-side active window raised above the perched window does NOT detach it.
    let side_by_side_state = parse_kwin_state_payload(concat!(
        "W\t{side-active}\t1\t0\t1300\t120\t550\t700\n",
        "W\t{front-unfocused}\t0\t0\t520\t300\t700\t500\n",
    ));
    assert_eq!(
        resolve_active_window_rect(&side_by_side_state, &mut latched, &mut latched_anchor),
        Some(ScreenBounds::new(520, 300, 700, 500))
    );

    // When an active window is raised above and covers the perched window, unlatch cleanly!
    let occluded_state = parse_kwin_state_payload(concat!(
        "W\t{covering-active}\t1\t0\t480\t200\t800\t650\n",
        "W\t{front-unfocused}\t0\t0\t520\t300\t700\t500\n",
    ));
    assert_eq!(
        resolve_active_window_rect(&occluded_state, &mut latched, &mut latched_anchor),
        None
    );
    assert_eq!(latched, None);
    assert_eq!(latched_anchor, None);

    // Re-latch and verify closing/minimizing also returns None cleanly.
    latched = Some("{front-unfocused}".to_string());
    latched_anchor = Some(anchor);
    let closed_state = parse_kwin_state_payload("W\t{back-focused}\t1\t0\t350\t210\t900\t600\n");
    assert_eq!(
        resolve_active_window_rect(&closed_state, &mut latched, &mut latched_anchor),
        None
    );
    assert_eq!(latched, None);
}
