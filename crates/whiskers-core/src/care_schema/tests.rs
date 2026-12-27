use super::*;

#[test]
fn localized_text_supports_plain_string_and_language_map() {
    let plain: LocalizedText = serde_json::from_str(r#""pacman -Syu""#).unwrap();
    assert_eq!(plain.resolve(Language::En), "pacman -Syu");
    assert_eq!(plain.resolve(Language::Pl), "pacman -Syu");

    let mapped: LocalizedText =
        serde_json::from_str(r#"{"en":"Freshness","pl":"Aktualność","de":"Aktualität"}"#).unwrap();
    assert_eq!(mapped.resolve(Language::En), "Freshness");
    assert_eq!(mapped.resolve(Language::Pl), "Aktualność");
    assert_eq!(mapped.resolve_code("de"), "Aktualität");
    assert_eq!(mapped.resolve_code("fr"), "Freshness");
}

#[test]
fn classic_pet_default_validates_cleanly() {
    let schema = CareSchema::classic_pet_default();
    let warnings = schema.validate();
    assert!(warnings.is_empty(), "unexpected warnings: {warnings:?}");
    assert_eq!(schema.needs.len(), 4);
    assert_eq!(schema.action_groups.len(), 2);
    assert_eq!(schema.actions.len(), 9);
    assert_eq!(schema.actions_in_group("feeding").count(), 5);
    assert_eq!(schema.actions_in_group("care").count(), 4);
    assert_eq!(
        schema.find_action("sleep").unwrap().mode,
        ActionMode::ToggleState
    );
}

#[test]
fn care_schema_json_roundtrip_with_all_four_minigame_templates() {
    let schema = CareSchema {
        needs: vec![NeedSpec {
            id: "freshness".into(),
            name: LocalizedText::en_pl("Freshness", "Aktualność"),
            short_name: None,
            icon: Some("update".into()),
            gtk_icon: None,
            emoji: Some("📦".into()),
            color: "#1793D1".into(),
            initial: 85.0,
            min_floor: 10.0,
            decay_per_sec: 0.02,
            focus_decay_scale: 0.5,
            offline_decay_per_sec: 0.008,
            offline_min_floor: 15.0,
            warn_below: 30.0,
            sulk_below: Some(18.0),
            bubble: Some(LocalizedText::plain("pacman -Syu!")),
            status_high: None,
            status_mid: None,
            status_low: None,
        }],
        action_groups: vec![ActionGroupSpec {
            id: "games".into(),
            title: LocalizedText::en_pl("Mini-games", "Mini-gierki"),
            style: ActionGroupStyle::Tiles,
            show_in_quick_menu: true,
            quick_menu_max_items: None,
        }],
        actions: vec![ActionSpec {
            id: "reflector".into(),
            group: "games".into(),
            mode: ActionMode::Minigame,
            name: LocalizedText::plain("Reflector"),
            short_name: None,
            active_name: None,
            active_short_name: None,
            subtitle: None,
            active_subtitle: None,
            tooltip: None,
            icon: Some("network".into()),
            active_icon: None,
            gtk_icon: None,
            active_gtk_icon: None,
            emoji: None,
            cooldown_secs: 45.0,
            duration_secs: 2.0,
            squash_y: None,
            animation: Some("updating".into()),
            fallback_animations: vec!["idle".into()],
            exit_animation: None,
            exit_duration_secs: 1.6,
            state_label: None,
            sound: Some(SoundId::from("pacman_sync")),
            exit_sound: None,
            ambient_sound: None,
            ambient_interval_secs: [24.0, 42.0],
            particle: ParticleKind::Code,
            particle_color: None,
            effects: BTreeMap::new(),
            per_sec_effects: BTreeMap::new(),
            decay_multiplier: 0.4,
            auto_exit_when: None,
            auto_enter_when: None,
            minigame: Some("mg_timing".into()),
            reward: None,
        }],
        hooks: CharacterHooks::default(),
        minigames: vec![
            MinigameSpec {
                id: "mg_timing".into(),
                title: LocalizedText::plain("Reflector"),
                instruction: None,
                accent_color: "#1793D1".into(),
                min_effects: BTreeMap::new(),
                max_effects: [("freshness".into(), 25.0)].into_iter().collect(),
                min_coins: 2,
                max_coins: 12,
                sound_win: Some(SoundId::from(SoundId::COIN)),
                sound_fail: Some(SoundId::from(SoundId::SURPRISED)),
                config: MinigameConfig::TimingBar {
                    params: TimingBarParams::default(),
                },
            },
            MinigameSpec {
                id: "mg_whack".into(),
                title: LocalizedText::plain("Cache Sweeper"),
                instruction: None,
                accent_color: "#F5C211".into(),
                min_effects: BTreeMap::new(),
                max_effects: BTreeMap::new(),
                min_coins: 1,
                max_coins: 10,
                sound_win: None,
                sound_fail: None,
                config: MinigameConfig::WhackTargets {
                    params: WhackTargetsParams::default(),
                },
            },
            MinigameSpec {
                id: "mg_catch".into(),
                title: LocalizedText::plain("Package Catch"),
                instruction: None,
                accent_color: "#5CC8A4".into(),
                min_effects: BTreeMap::new(),
                max_effects: BTreeMap::new(),
                min_coins: 1,
                max_coins: 10,
                sound_win: None,
                sound_fail: None,
                config: MinigameConfig::CatchDrop {
                    params: CatchDropParams::default(),
                },
            },
            MinigameSpec {
                id: "mg_cmd".into(),
                title: LocalizedText::plain("Terminal Sprint"),
                instruction: None,
                accent_color: "#9E84E4".into(),
                min_effects: BTreeMap::new(),
                max_effects: BTreeMap::new(),
                min_coins: 1,
                max_coins: 10,
                sound_win: None,
                sound_fail: None,
                config: MinigameConfig::CommandType {
                    params: CommandTypeParams::default(),
                },
            },
        ],
    };

    assert!(schema.validate().is_empty());
    let json = serde_json::to_string(&schema).unwrap();
    let decoded: CareSchema = serde_json::from_str(&json).unwrap();
    assert_eq!(decoded, schema);
}

#[test]
fn validate_catches_broken_references_and_colors() {
    let mut schema = CareSchema::classic_pet_default();
    schema.needs[0].color = "not-a-hex".into();
    schema.actions[0].group = "missing_group".into();
    schema.actions[0]
        .effects
        .insert("ghost_need".into(), 10.0);
    schema.actions.push(ActionSpec {
        id: "broken_mg".into(),
        group: "care".into(),
        mode: ActionMode::Minigame,
        name: LocalizedText::plain("Broken"),
        short_name: None,
        active_name: None,
        active_short_name: None,
        subtitle: None,
        active_subtitle: None,
        tooltip: None,
        icon: None,
        active_icon: None,
        gtk_icon: None,
        active_gtk_icon: None,
        emoji: None,
        cooldown_secs: 30.0,
        duration_secs: 2.0,
        squash_y: None,
        animation: None,
        fallback_animations: Vec::new(),
        exit_animation: None,
        exit_duration_secs: 1.6,
        state_label: None,
        sound: None,
        exit_sound: None,
        ambient_sound: None,
        ambient_interval_secs: [24.0, 42.0],
        particle: ParticleKind::None,
        particle_color: None,
        effects: BTreeMap::new(),
        per_sec_effects: BTreeMap::new(),
        decay_multiplier: 0.4,
        auto_exit_when: None,
        auto_enter_when: None,
        minigame: Some("nonexistent".into()),
        reward: None,
    });

    let warnings = schema.validate();
    assert!(warnings.iter().any(|w| w.contains("invalid hex color")));
    assert!(warnings.iter().any(|w| w.contains("unknown action group")));
    assert!(warnings.iter().any(|w| w.contains("unknown need 'ghost_need'")));
    assert!(warnings.iter().any(|w| w.contains("unknown minigame 'nonexistent'")));
}
