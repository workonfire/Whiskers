use super::*;

#[test]
fn cozy_mode_never_drops_stats_to_zero() {
    let mut stats = CareStats {
        hunger: 12.0,
        energy: 12.0,
        mood: 13.0,
        hygiene: 13.0,
    };
    for _ in 0..1000 {
        stats.tick(1.0, false, false);
    }
    assert!(stats.hunger >= 10.0);
    assert!(stats.energy >= 10.0);
    assert!(stats.mood >= 12.0);
    assert!(stats.hygiene >= 12.0);
}

#[test]
fn feeding_and_sleeping_restore_needs() {
    let mut stats = CareStats {
        hunger: 30.0,
        energy: 20.0,
        mood: 50.0,
        hygiene: 50.0,
    };
    stats.apply_food(FoodKind::Ramen);
    assert!(stats.hunger > 40.0 && stats.hunger < 55.0);
    assert!(stats.mood > 52.0 && stats.mood < 60.0);

    stats.tick(10.0, true, false);
    assert!(stats.energy > 28.0 && stats.energy < 36.0);

    let before_hygiene = stats.hygiene;
    stats.apply_groom(false);
    assert!(stats.hygiene > before_hygiene + 5.0 && stats.hygiene < before_hygiene + 15.0);
}

#[test]
fn settings_sanitize_normalizes_monitor_preference() {
    let mut s = PetSettings::default();
    assert_eq!(s.monitor, None);

    s.monitor = Some("  primary ".into());
    assert_eq!(s.clone().sanitized().monitor, None);

    s.monitor = Some("AUTO".into());
    assert_eq!(s.clone().sanitized().monitor, None);

    s.monitor = Some("   ".into());
    assert_eq!(s.clone().sanitized().monitor, None);

    s.monitor = Some(" DP-1 ".into());
    assert_eq!(s.sanitized().monitor.as_deref(), Some("DP-1"));
}

#[test]
fn settings_sanitize_clamps_scale_bounds() {
    let mut tiny = PetSettings::default();
    tiny.scale = 0.1;
    assert!((tiny.sanitized().scale - MIN_PET_SCALE).abs() < 1e-6);

    let mut huge = PetSettings::default();
    huge.scale = 9.0;
    assert!((huge.sanitized().scale - MAX_PET_SCALE).abs() < 1e-6);
}

#[test]
fn settings_remembers_last_skin_per_character_and_migrates_legacy_save() {
    // Legacy JSON without `character_skins` deserializes and migrates active skin on sanitize.
    let legacy_json = r#"{"character_id":"kitten","skin_id":"calico"}"#;
    let mut settings: PetSettings = serde_json::from_str(legacy_json).unwrap();
    assert!(settings.character_skins.is_empty());
    settings = settings.sanitized();
    assert_eq!(settings.remembered_skin("kitten"), Some("calico"));

    // Switching to catboy with sakura preserves kitten's calico skin.
    settings.set_active_character_skin("catboy", "sakura");
    assert_eq!(settings.character_id, "catboy");
    assert_eq!(settings.skin_id, "sakura");
    assert_eq!(settings.remembered_skin("kitten"), Some("calico"));
    assert_eq!(settings.remembered_skin("catboy"), Some("sakura"));

    // Switching back to kitten can restore calico while keeping catboy's sakura.
    let restored = settings.remembered_skin("kitten").unwrap().to_string();
    settings.set_active_character_skin("kitten", restored);
    assert_eq!(settings.skin_id, "calico");
    assert_eq!(settings.remembered_skin("catboy"), Some("sakura"));
}

#[test]
fn sanitize_character_name_handles_whitespace_controls_unicode_and_length() {
    assert_eq!(sanitize_character_name(""), None);
    assert_eq!(sanitize_character_name("   \t\n  "), None);
    assert_eq!(
        sanitize_character_name("  Mruczek\n\r  "),
        Some("Mruczek".to_string())
    );
    assert_eq!(
        sanitize_character_name("  Żółty Kotek 🐾  "),
        Some("Żółty Kotek 🐾".to_string())
    );

    let long_polish = "ą".repeat(MAX_CHARACTER_NAME_LEN + 10);
    let sanitized = sanitize_character_name(&long_polish).unwrap();
    assert_eq!(sanitized.chars().count(), MAX_CHARACTER_NAME_LEN);
}

#[test]
fn settings_remembers_custom_names_per_character_and_migrates_legacy_save() {
    // Legacy save JSON without `character_names` loads cleanly.
    let legacy_json = r#"{"character_id":"kitten","skin_id":"calico"}"#;
    let mut settings: PetSettings = serde_json::from_str(legacy_json).unwrap();
    assert!(settings.character_names.is_empty());
    assert_eq!(
        settings.resolved_character_name("kitten", "Kotek"),
        "Kotek"
    );

    // Setting custom names per character keeps them independent.
    settings.set_custom_name("kitten", Some("  Mruczek  "));
    settings.set_custom_name("catboy", Some("Neko"));
    assert_eq!(settings.custom_name("kitten"), Some("Mruczek"));
    assert_eq!(settings.custom_name("catboy"), Some("Neko"));
    assert_eq!(
        settings.resolved_character_name("kitten", "Kotek"),
        "Mruczek"
    );

    // Blank or None clears only that character's custom name.
    settings.set_custom_name("kitten", Some("   "));
    assert_eq!(settings.custom_name("kitten"), None);
    assert_eq!(
        settings.resolved_character_name("kitten", "Kotek"),
        "Kotek"
    );
    assert_eq!(settings.custom_name("catboy"), Some("Neko"));

    // Sanitize cleans dirty entries loaded from disk.
    settings
        .character_names
        .insert("".into(), "InvalidKey".into());
    settings
        .character_names
        .insert("arch".into(), "   ".into());
    settings
        .character_names
        .insert("kitten".into(), "  Puszek\n ".into());
    let clean = settings.sanitized();
    assert!(!clean.character_names.contains_key(""));
    assert!(!clean.character_names.contains_key("arch"));
    assert_eq!(clean.custom_name("kitten"), Some("Puszek"));
    assert_eq!(clean.custom_name("catboy"), Some("Neko"));
}
