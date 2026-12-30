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

#[test]
fn language_combo_mapping_and_labels_include_auto_system_option() {
    let pl = Language::from_code("pl").unwrap();
    let en_idx = language_pref_to_index(LanguagePreference::Fixed(Language::EN));
    let pl_idx = language_pref_to_index(LanguagePreference::Fixed(pl));

    assert_eq!(language_pref_to_index(LanguagePreference::Auto), 0);
    assert_eq!(en_idx, 1);
    assert!(pl_idx >= 2);

    assert_eq!(index_to_language_pref(0), LanguagePreference::Auto);
    assert_eq!(
        index_to_language_pref(en_idx),
        LanguagePreference::Fixed(Language::EN)
    );
    assert_eq!(
        index_to_language_pref(pl_idx),
        LanguagePreference::Fixed(pl)
    );
    assert_eq!(index_to_language_pref(99), LanguagePreference::Auto);

    let en_labels = build_language_labels(Language::EN, pl);
    assert_eq!(en_labels[0], "System (Polski)");
    assert!(en_labels.iter().any(|l| l == "English"));
    assert!(en_labels.iter().any(|l| l == "Polski"));

    let pl_labels = build_language_labels(pl, Language::EN);
    assert_eq!(pl_labels[0], "Systemowy (English)");
    assert!(pl_labels.iter().any(|l| l == "English"));
    assert!(pl_labels.iter().any(|l| l == "Polski"));
}

#[test]
fn formats_total_time_spent_across_ranges_and_languages() {
    let pl = Language::from_code("pl").unwrap();
    let ja = Language::from_code("ja").unwrap();

    assert_eq!(format_total_time_spent(Language::EN, 0), "0s");
    assert_eq!(format_total_time_spent(Language::EN, 45), "45s");
    assert_eq!(format_total_time_spent(Language::EN, 60), "1m 0s");
    assert_eq!(format_total_time_spent(Language::EN, 3_665), "1h 1m 5s");
    assert_eq!(
        format_total_time_spent(Language::EN, 2 * 86_400 + 3 * 3_600 + 4 * 60 + 5),
        "2d 3h 4m 5s"
    );

    assert_eq!(format_total_time_spent(pl, 0), "0 s");
    assert_eq!(
        format_total_time_spent(pl, 86_400 + 2 * 3_600 + 15 * 60 + 9),
        "1 d 2 godz. 15 min 9 s"
    );

    assert_eq!(
        format_total_time_spent(ja, 3_665),
        "1時間 1分 5秒"
    );
}
