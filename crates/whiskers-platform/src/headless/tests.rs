use super::*;

#[test]
fn headless_window_launches_on_primary_and_switches_monitors() {
    let monitors = vec![
        MonitorInfo {
            id: "HDMI-1".into(),
            name: "HDMI-1 (1920×1080)".into(),
            bounds: ScreenBounds::new(0, 0, 1920, 1080),
            is_primary: false,
            scale_factor: 1,
        },
        MonitorInfo {
            id: "DP-1".into(),
            name: "DP-1 (2560×1440)".into(),
            bounds: ScreenBounds::new(1920, 0, 2560, 1440),
            is_primary: true,
            scale_factor: 1,
        },
    ];

    let mut win = HeadlessWindow::with_monitors(160, 160, monitors, None);
    assert_eq!(win.active_monitor_id().as_deref(), Some("DP-1"));
    assert_eq!(win.screen_bounds(), ScreenBounds::new(1920, 0, 2560, 1440));

    assert!(win.set_preferred_monitor(Some("HDMI-1")));
    assert_eq!(win.active_monitor_id().as_deref(), Some("HDMI-1"));
    assert_eq!(win.screen_bounds(), ScreenBounds::new(0, 0, 1920, 1080));

    assert!(win.focus_monitor_at(2400.0, 500.0));
    assert_eq!(win.active_monitor_id().as_deref(), Some("DP-1"));

    // Already on primary monitor, so clearing override keeps DP-1 without bounds change.
    assert!(!win.set_preferred_monitor(None));
    assert_eq!(win.active_monitor_id().as_deref(), Some("DP-1"));

    // Focus secondary monitor again, then switch back to primary via `None`.
    assert!(win.focus_monitor_at(500.0, 500.0));
    assert_eq!(win.active_monitor_id().as_deref(), Some("HDMI-1"));
    assert!(win.set_preferred_monitor(None));
    assert_eq!(win.active_monitor_id().as_deref(), Some("DP-1"));
}
