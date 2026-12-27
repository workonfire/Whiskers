use super::*;

#[test]
fn cozy_mode_never_drops_needs_below_floor() {
    let schema = CareSchema::classic_pet_default();
    let mut needs = CharacterNeedState::from_schema(&schema, 0);
    needs.set("hunger", 12.0);
    needs.set("energy", 12.0);
    needs.set("mood", 13.0);
    needs.set("hygiene", 13.0);
    for _ in 0..1000 {
        needs.tick(1.0, &schema, None, false, false);
    }
    assert!(needs.get("hunger") >= 10.0);
    assert!(needs.get("energy") >= 10.0);
    assert!(needs.get("mood") >= 12.0);
    assert!(needs.get("hygiene") >= 12.0);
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
fn settings_remembers_custom_names_per_character() {
    let mut settings = PetSettings::default();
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
