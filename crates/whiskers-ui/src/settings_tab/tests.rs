use super::*;

#[test]
fn gnome_extension_section_visibility() {
    // GNOME Wayland session: visible when disconnected or running gnome-wayland backend.
    assert!(should_show_gnome_extension_section(None, true));
    assert!(should_show_gnome_extension_section(
        Some(("gnome-wayland", false)),
        true
    ));
    assert!(should_show_gnome_extension_section(
        Some(("gnome-wayland", true)),
        true
    ));

    // GNOME Wayland session but daemon explicitly running a non-GNOME backend: hidden.
    assert!(!should_show_gnome_extension_section(
        Some(("x11", false)),
        true
    ));
    assert!(!should_show_gnome_extension_section(
        Some(("wayland-layer-shell", false)),
        true
    ));

    // Non-GNOME or non-Wayland sessions (KDE, Hyprland, X11, etc.): hidden.
    assert!(!should_show_gnome_extension_section(None, false));
    assert!(!should_show_gnome_extension_section(
        Some(("wayland-layer-shell", false)),
        false
    ));
    assert!(!should_show_gnome_extension_section(
        Some(("x11", false)),
        false
    ));
    assert!(!should_show_gnome_extension_section(
        Some(("gnome-wayland", false)),
        false
    ));

    // If the GNOME helper D-Bus extension is actually active, show it.
    assert!(should_show_gnome_extension_section(
        Some(("gnome-wayland", true)),
        false
    ));
}
