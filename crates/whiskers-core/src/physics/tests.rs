use super::*;

fn sample_dual_monitors() -> Vec<MonitorInfo> {
    vec![
        // Secondary monitor listed first and positioned at (0, 0) on the left.
        MonitorInfo {
            id: "HDMI-A-1".into(),
            name: "HDMI-A-1 (1920×1080)".into(),
            bounds: ScreenBounds::new(0, 0, 1920, 1080),
            is_primary: false,
            scale_factor: 1,
        },
        // Primary monitor listed second and positioned at (1920, 0) on the right.
        MonitorInfo {
            id: "DP-1".into(),
            name: "DP-1 (2560×1440)".into(),
            bounds: ScreenBounds::new(1920, 0, 2560, 1440),
            is_primary: true,
            scale_factor: 1,
        },
    ]
}

#[test]
fn select_monitor_prefers_primary_even_when_listed_second() {
    let monitors = sample_dual_monitors();
    let chosen = select_monitor(&monitors, None).expect("should select a monitor");
    assert_eq!(chosen.id, "DP-1");
    assert!(chosen.is_primary);
}

#[test]
fn select_monitor_respects_explicit_preference_and_falls_back_to_primary() {
    let monitors = sample_dual_monitors();
    let secondary =
        select_monitor(&monitors, Some("hdmi-a-1")).expect("case-insensitive match");
    assert_eq!(secondary.id, "HDMI-A-1");

    let fallback = select_monitor(&monitors, Some("DP-99")).expect("fallback to primary");
    assert_eq!(fallback.id, "DP-1");

    let primary_kw = select_monitor(&monitors, Some("primary")).expect("primary keyword");
    assert_eq!(primary_kw.id, "DP-1");
}

#[test]
fn select_monitor_falls_back_to_origin_when_no_primary_flag() {
    let monitors = vec![
        MonitorInfo {
            id: "DP-2".into(),
            name: "DP-2 (1920×1080)".into(),
            bounds: ScreenBounds::new(1920, 0, 1920, 1080),
            is_primary: false,
            scale_factor: 1,
        },
        MonitorInfo {
            id: "DP-1".into(),
            name: "DP-1 (2560×1440)".into(),
            bounds: ScreenBounds::new(0, 0, 2560, 1440),
            is_primary: false,
            scale_factor: 1,
        },
    ];
    let chosen = select_monitor(&monitors, None).expect("should pick origin monitor");
    assert_eq!(chosen.id, "DP-1");
}

#[test]
fn monitor_at_point_finds_containing_monitor() {
    let monitors = sample_dual_monitors();
    assert_eq!(
        monitor_at_point(&monitors, 500.0, 500.0).map(|m| m.id.as_str()),
        Some("HDMI-A-1")
    );
    assert_eq!(
        monitor_at_point(&monitors, 2500.0, 900.0).map(|m| m.id.as_str()),
        Some("DP-1")
    );
    assert_eq!(monitor_at_point(&monitors, -10.0, 500.0), None);
}
