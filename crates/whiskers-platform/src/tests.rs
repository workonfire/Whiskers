use super::*;

#[test]
fn gnome_wayland_env_detection() {
    // Positive GNOME Wayland cases
    assert!(is_gnome_wayland_env(
        Some("wayland-0"),
        Some("wayland"),
        Some("GNOME"),
        None
    ));
    assert!(is_gnome_wayland_env(
        Some("wayland-0"),
        Some("wayland"),
        Some("ubuntu:GNOME"),
        None
    ));
    assert!(is_gnome_wayland_env(
        Some("wayland-0"),
        Some("wayland"),
        Some("GNOME-Classic:GNOME"),
        None
    ));
    assert!(is_gnome_wayland_env(
        Some("wayland-0"),
        None,
        Some("pop:GNOME"),
        None
    ));
    assert!(is_gnome_wayland_env(
        None,
        Some("wayland"),
        Some("GNOME"),
        None
    ));
    assert!(is_gnome_wayland_env(
        Some("wayland-0"),
        Some("wayland"),
        None,
        Some("gnome")
    ));

    // Negative cases: GNOME X11, other Wayland desktops, non-GNOME X11
    assert!(!is_gnome_wayland_env(
        None,
        Some("x11"),
        Some("GNOME"),
        Some("gnome-xorg")
    ));
    assert!(!is_gnome_wayland_env(
        Some("wayland-0"),
        Some("x11"),
        Some("GNOME"),
        None
    ));
    assert!(!is_gnome_wayland_env(
        Some("wayland-0"),
        Some("wayland"),
        Some("KDE"),
        None
    ));
    assert!(!is_gnome_wayland_env(
        Some("wayland-1"),
        Some("wayland"),
        Some("Hyprland"),
        None
    ));
    assert!(!is_gnome_wayland_env(
        Some("wayland-1"),
        Some("wayland"),
        Some("sway"),
        None
    ));
    assert!(!is_gnome_wayland_env(
        Some("wayland-1"),
        Some("wayland"),
        Some("niri"),
        None
    ));
    assert!(!is_gnome_wayland_env(
        Some("wayland-1"),
        Some("wayland"),
        Some("COSMIC"),
        None
    ));
    assert!(!is_gnome_wayland_env(
        Some("wayland-0"),
        Some("wayland"),
        Some("Budgie:GNOME"),
        None
    ));
    assert!(!is_gnome_wayland_env(
        Some("wayland-0"),
        Some("wayland"),
        Some("Phosh:GNOME"),
        None
    ));
    assert!(!is_gnome_wayland_env(
        Some("wayland-0"),
        Some("wayland"),
        Some("KDE"),
        Some("gnome")
    ));
    assert!(!is_gnome_wayland_env(None, None, Some("GNOME"), None));
}

#[test]
fn perch_occlusion_detects_covering_windows_without_false_positives() {
    let perch = ScreenBounds::new(300, 220, 800, 600);
    let anchor = Some(WindowPerchAnchor {
        offset_x: 350, // pet sits around x = 650..730 on y = 220
        offset_y: -70,
        pet_width: 80,
        pet_height: 80,
        target_rect: perch,
    });

    // Maximized window clearly covers the perched window.
    assert!(is_perch_occluded_by(
        perch,
        anchor,
        ScreenBounds::new(0, 0, 1920, 1080)
    ));

    // Partial window placed directly over the pet's titlebar seat occludes it.
    assert!(is_perch_occluded_by(
        perch,
        anchor,
        ScreenBounds::new(620, 140, 320, 260)
    ));

    // Window starting slightly below titlebar but covering >50% of the perched window occludes it.
    assert!(is_perch_occluded_by(
        perch,
        anchor,
        ScreenBounds::new(320, 260, 760, 520)
    ));

    // Side-by-side window next to the perched window does NOT occlude it.
    assert!(!is_perch_occluded_by(
        perch,
        anchor,
        ScreenBounds::new(1120, 100, 700, 800)
    ));

    // Small utility window in the bottom corner far from the pet does NOT occlude it.
    assert!(!is_perch_occluded_by(
        perch,
        anchor,
        ScreenBounds::new(310, 600, 250, 200)
    ));
}
