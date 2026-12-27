use super::*;

#[test]
fn formats_character_subtitle_with_and_without_custom_name() {
    assert_eq!(
        format_character_subtitle("Kotek", "Kotek", "Domyślna"),
        "Domyślna"
    );
    assert_eq!(
        format_character_subtitle("Kotek", "Mruczek", "Domyślna"),
        "Kotek · Domyślna"
    );
    assert_eq!(format_character_subtitle("Kotek", "Mruczek", ""), "Kotek");
}

#[test]
fn formats_declarative_hints_tooltips_and_need_statuses() {
    let pl = Language::from_code("pl").unwrap();
    let schema = whiskers_assets::CharacterManifest::builtin_catboy().resolved_care_schema();
    let fish = schema.find_action("fish").unwrap();
    assert_eq!(format_action_primary_hint(fish, &schema), "+12 🍽");
    let tip = format_action_tooltip(fish, &schema, pl);
    assert!(tip.contains("Rybka"));
    assert!(tip.contains("+12"));

    let treat = schema.find_action("treat").unwrap();
    assert_eq!(format_action_primary_hint(treat, &schema), "+8 ♥");

    let energy = schema.find_need("energy").unwrap();
    let sleep = schema.find_action("sleep").unwrap();
    assert_eq!(
        resolve_need_status(energy, 40.0, Some(sleep), pl),
        "Śpi teraz"
    );
    assert_eq!(
        resolve_need_status(energy, 85.0, None, Language::EN),
        "Rested"
    );
    assert_eq!(
        fallback_gtk_icon_name(Some("update")),
        "software-update-available-symbolic"
    );
    assert_eq!(
        fallback_gtk_icon_name(Some("terminal")),
        "utilities-terminal-symbolic"
    );
}
