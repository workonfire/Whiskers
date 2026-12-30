use super::*;

impl CareSchema {
    /// Test fixture providing a classic 4-need pet care schema for unit tests.
    pub fn classic_pet_default() -> Self {
        let effects = |pairs: &[(&str, f32)]| -> BTreeMap<String, f32> {
            pairs.iter().map(|&(k, v)| (k.to_string(), v)).collect()
        };

        let make_food = |id: &str,
                         en: &str,
                         pl: &str,
                         emoji: &str,
                         color: &str,
                         sound: &str,
                         deltas: &[(&str, f32)]|
         -> ActionSpec {
            ActionSpec {
                id: id.to_string(),
                group: "feeding".to_string(),
                mode: ActionMode::Instant,
                name: LocalizedText::en_pl(en, pl),
                short_name: None,
                active_name: None,
                active_short_name: None,
                subtitle: None,
                active_subtitle: None,
                tooltip: None,
                icon: Some(id.to_string()),
                active_icon: None,
                gtk_icon: None,
                active_gtk_icon: None,
                emoji: Some(emoji.to_string()),
                cooldown_secs: 30.0,
                duration_secs: 2.4,
                squash_y: Some(0.90),
                animation: Some("eat".to_string()),
                fallback_animations: vec!["idle".to_string()],
                exit_animation: None,
                exit_duration_secs: default_exit_duration(),
                state_label: Some(LocalizedText::en_pl("Eating", "Je smakołyk")),
                sound: Some(SoundId::from(sound)),
                exit_sound: None,
                ambient_sound: None,
                ambient_interval_secs: default_ambient_interval(),
                particle: ParticleKind::Badge,
                particle_color: Some(color.to_string()),
                effects: effects(deltas),
                per_sec_effects: BTreeMap::new(),
                decay_multiplier: default_decay_multiplier(),
                auto_exit_when: None,
                auto_enter_when: None,
                minigame: None,
                reward: Some(ActionRewardSpec {
                    coins: 5,
                    cooldown_secs: 60.0,
                    cooldown_group: Some("feeding".to_string()),
                    if_any_below: effects(&[("hunger", 85.0)]),
                }),
            }
        };

        Self {
            needs: vec![
                NeedSpec {
                    id: "hunger".to_string(),
                    name: LocalizedText::en_pl("Hunger", "Głód"),
                    short_name: None,
                    icon: Some("hunger".to_string()),
                    gtk_icon: Some("emoji-food-symbolic".to_string()),
                    emoji: Some("🍽".to_string()),
                    color: "#FFA348".to_string(),
                    initial: 82.0,
                    min_floor: 10.0,
                    decay_per_sec: 0.025,
                    focus_decay_scale: 0.5,
                    offline_decay_per_sec: 0.010,
                    offline_min_floor: 15.0,
                    warn_below: 30.0,
                    sulk_below: Some(18.0),
                    bubble: Some(LocalizedText::en_pl("Food!", "Jeść!")),
                    status_high: Some(LocalizedText::en_pl("Full", "Najedzony")),
                    status_mid: Some(LocalizedText::en_pl("Peckish", "Lekko głodny")),
                    status_low: Some(LocalizedText::en_pl("Hungry!", "Głodny!")),
                },
                NeedSpec {
                    id: "energy".to_string(),
                    name: LocalizedText::en_pl("Energy", "Energia"),
                    short_name: None,
                    icon: Some("energy".to_string()),
                    gtk_icon: Some("battery-full-symbolic".to_string()),
                    emoji: Some("⚡".to_string()),
                    color: "#F8E45C".to_string(),
                    initial: 86.0,
                    min_floor: 10.0,
                    decay_per_sec: 0.020,
                    focus_decay_scale: 0.5,
                    offline_decay_per_sec: -0.003,
                    offline_min_floor: 20.0,
                    warn_below: 35.0,
                    sulk_below: None,
                    bubble: Some(LocalizedText::en_pl("Sleep!", "Spać!")),
                    status_high: Some(LocalizedText::en_pl("Rested", "Wypoczęty")),
                    status_mid: Some(LocalizedText::en_pl("Tired", "Zmęczony")),
                    status_low: Some(LocalizedText::en_pl("Sleepy!", "Śpiący!")),
                },
                NeedSpec {
                    id: "mood".to_string(),
                    name: LocalizedText::en_pl("Mood", "Nastrój"),
                    short_name: None,
                    icon: Some("mood".to_string()),
                    gtk_icon: Some("emote-love-symbolic".to_string()),
                    emoji: Some("♥".to_string()),
                    color: "#FF78A8".to_string(),
                    initial: 84.0,
                    min_floor: 12.0,
                    decay_per_sec: 0.015,
                    focus_decay_scale: 0.5,
                    offline_decay_per_sec: 0.006,
                    offline_min_floor: 18.0,
                    warn_below: 30.0,
                    sulk_below: Some(18.0),
                    bubble: Some(LocalizedText::en_pl("Pet me!", "Głaszcz!")),
                    status_high: Some(LocalizedText::en_pl("Happy", "Zadowolony")),
                    status_mid: Some(LocalizedText::en_pl("Bored", "Znudzony")),
                    status_low: Some(LocalizedText::en_pl("Sad!", "Smutny!")),
                },
                NeedSpec {
                    id: "hygiene".to_string(),
                    name: LocalizedText::en_pl("Hygiene", "Czystość"),
                    short_name: None,
                    icon: Some("hygiene".to_string()),
                    gtk_icon: Some("starred-symbolic".to_string()),
                    emoji: Some("✨".to_string()),
                    color: "#62C4F0".to_string(),
                    initial: 90.0,
                    min_floor: 12.0,
                    decay_per_sec: 0.010,
                    focus_decay_scale: 0.5,
                    offline_decay_per_sec: 0.004,
                    offline_min_floor: 18.0,
                    warn_below: 30.0,
                    sulk_below: None,
                    bubble: Some(LocalizedText::en_pl("Bath!", "Kąpiel!")),
                    status_high: Some(LocalizedText::en_pl("Sparkling clean", "Czyściutki")),
                    status_mid: Some(LocalizedText::en_pl(
                        "Needs brushing",
                        "Przyda się czesanie",
                    )),
                    status_low: Some(LocalizedText::en_pl("Needs a bath!", "Pora na kąpiel!")),
                },
            ],
            action_groups: vec![
                ActionGroupSpec {
                    id: "feeding".to_string(),
                    title: LocalizedText::en_pl("Feeding", "Karmienie"),
                    style: ActionGroupStyle::Strip,
                    show_in_quick_menu: true,
                    quick_menu_max_items: Some(5),
                },
                ActionGroupSpec {
                    id: "care".to_string(),
                    title: LocalizedText::en_pl("Care", "Opieka"),
                    style: ActionGroupStyle::Tiles,
                    show_in_quick_menu: true,
                    quick_menu_max_items: Some(4),
                },
            ],
            actions: vec![
                make_food(
                    "milk",
                    "Milk",
                    "Mleczko",
                    "🥛",
                    "#DCF2FF",
                    SoundId::SLURP,
                    &[
                        ("hunger", 8.0),
                        ("mood", 3.0),
                        ("energy", 2.0),
                        ("hygiene", -1.0),
                    ],
                ),
                make_food(
                    "fish",
                    "Fish",
                    "Rybka",
                    "🐟",
                    "#78BEF5",
                    SoundId::MUNCH,
                    &[
                        ("hunger", 12.0),
                        ("mood", 6.0),
                        ("energy", 2.0),
                        ("hygiene", -2.0),
                    ],
                ),
                make_food(
                    "ramen",
                    "Ramen",
                    "Ramen",
                    "🍜",
                    "#FFC65C",
                    SoundId::MUNCH,
                    &[
                        ("hunger", 16.0),
                        ("mood", 5.0),
                        ("energy", 4.0),
                        ("hygiene", -2.0),
                    ],
                ),
                make_food(
                    "tuna",
                    "Tuna",
                    "Tuńczyk",
                    "🥫",
                    "#F58484",
                    SoundId::MUNCH,
                    &[
                        ("hunger", 14.0),
                        ("mood", 7.0),
                        ("energy", 3.0),
                        ("hygiene", -2.0),
                    ],
                ),
                make_food(
                    "treat",
                    "Treat",
                    "Smaczek",
                    "🍬",
                    "#FFAED4",
                    SoundId::MUNCH,
                    &[
                        ("hunger", 4.0),
                        ("mood", 8.0),
                        ("energy", 1.0),
                        ("hygiene", -1.0),
                    ],
                ),
                ActionSpec {
                    id: "pet".to_string(),
                    group: "care".to_string(),
                    mode: ActionMode::Instant,
                    name: LocalizedText::en_pl("Pet", "Pogłaszcz"),
                    short_name: Some(LocalizedText::en_pl("Pet", "Głaszcz")),
                    active_name: None,
                    active_short_name: None,
                    subtitle: Some(LocalizedText::en_pl("+mood", "+nastrój")),
                    active_subtitle: None,
                    tooltip: None,
                    icon: Some("heart".to_string()),
                    active_icon: None,
                    gtk_icon: Some("emote-love-symbolic".to_string()),
                    active_gtk_icon: None,
                    emoji: Some("♥".to_string()),
                    cooldown_secs: 30.0,
                    duration_secs: 1.8,
                    squash_y: Some(0.92),
                    animation: Some("petted".to_string()),
                    fallback_animations: vec!["idle".to_string()],
                    exit_animation: None,
                    exit_duration_secs: default_exit_duration(),
                    state_label: Some(LocalizedText::en_pl(
                        "Happy (petted!)",
                        "Zadowolony (głaskanie!)",
                    )),
                    sound: Some(SoundId::from(SoundId::HAPPY)),
                    exit_sound: None,
                    ambient_sound: None,
                    ambient_interval_secs: default_ambient_interval(),
                    particle: ParticleKind::Hearts,
                    particle_color: None,
                    effects: effects(&[("mood", 4.0)]),
                    per_sec_effects: BTreeMap::new(),
                    decay_multiplier: default_decay_multiplier(),
                    auto_exit_when: None,
                    auto_enter_when: None,
                    minigame: None,
                    reward: Some(ActionRewardSpec {
                        coins: 3,
                        cooldown_secs: 15.0,
                        cooldown_group: None,
                        if_any_below: BTreeMap::new(),
                    }),
                },
                ActionSpec {
                    id: "sleep".to_string(),
                    group: "care".to_string(),
                    mode: ActionMode::ToggleState,
                    name: LocalizedText::en_pl("Sleep", "Połóż spać"),
                    short_name: Some(LocalizedText::en_pl("Sleep", "Śpij")),
                    active_name: Some(LocalizedText::en_pl("Wake up", "Obudź")),
                    active_short_name: Some(LocalizedText::en_pl("Wake", "Obudź")),
                    subtitle: Some(LocalizedText::en_pl("+energy", "+energia")),
                    active_subtitle: Some(LocalizedText::en_pl("Sleeping", "Śpi teraz")),
                    tooltip: None,
                    icon: Some("moon".to_string()),
                    active_icon: Some("sun".to_string()),
                    gtk_icon: Some("weather-clear-night-symbolic".to_string()),
                    active_gtk_icon: Some("weather-clear-symbolic".to_string()),
                    emoji: Some("🌙".to_string()),
                    cooldown_secs: 30.0,
                    duration_secs: 0.0,
                    squash_y: None,
                    animation: Some("sleep".to_string()),
                    fallback_animations: vec!["sit".to_string(), "idle".to_string()],
                    exit_animation: Some("stretch".to_string()),
                    exit_duration_secs: 1.6,
                    state_label: Some(LocalizedText::en_pl("Sleeping (Zzz)", "Śpi (Zzz)")),
                    sound: Some(SoundId::from(SoundId::YAWN)),
                    exit_sound: Some(SoundId::from(SoundId::VOCAL)),
                    ambient_sound: Some(SoundId::from(SoundId::SLEEP_AMBIENT)),
                    ambient_interval_secs: [24.0, 42.0],
                    particle: ParticleKind::Zzz,
                    particle_color: None,
                    effects: BTreeMap::new(),
                    per_sec_effects: effects(&[("energy", 0.75), ("mood", 0.06)]),
                    decay_multiplier: 0.35,
                    auto_exit_when: Some(NeedThresholdSpec {
                        need: "energy".to_string(),
                        gte: Some(98.0),
                        lt: None,
                    }),
                    auto_enter_when: Some(NeedThresholdSpec {
                        need: "energy".to_string(),
                        gte: None,
                        lt: Some(25.0),
                    }),
                    minigame: None,
                    reward: None,
                },
                ActionSpec {
                    id: "brush".to_string(),
                    group: "care".to_string(),
                    mode: ActionMode::Instant,
                    name: LocalizedText::en_pl("Brush", "Uczesz"),
                    short_name: Some(LocalizedText::en_pl("Brush", "Uczesz")),
                    active_name: None,
                    active_short_name: None,
                    subtitle: Some(LocalizedText::en_pl(
                        "+hygiene · +mood",
                        "+czystość · +nastrój",
                    )),
                    active_subtitle: None,
                    tooltip: None,
                    icon: Some("brush".to_string()),
                    active_icon: None,
                    gtk_icon: Some("starred-symbolic".to_string()),
                    active_gtk_icon: None,
                    emoji: Some("✨".to_string()),
                    cooldown_secs: 30.0,
                    duration_secs: 2.2,
                    squash_y: Some(0.94),
                    animation: Some("groom".to_string()),
                    fallback_animations: vec!["idle".to_string()],
                    exit_animation: None,
                    exit_duration_secs: default_exit_duration(),
                    state_label: Some(LocalizedText::en_pl("Being brushed", "Czesany")),
                    sound: Some(SoundId::from(SoundId::HAPPY)),
                    exit_sound: None,
                    ambient_sound: None,
                    ambient_interval_secs: default_ambient_interval(),
                    particle: ParticleKind::Sparkle,
                    particle_color: None,
                    effects: effects(&[("hygiene", 9.0), ("mood", 3.0)]),
                    per_sec_effects: BTreeMap::new(),
                    decay_multiplier: default_decay_multiplier(),
                    auto_exit_when: None,
                    auto_enter_when: None,
                    minigame: None,
                    reward: Some(ActionRewardSpec {
                        coins: 4,
                        cooldown_secs: 60.0,
                        cooldown_group: Some("groom".to_string()),
                        if_any_below: effects(&[("hygiene", 85.0)]),
                    }),
                },
                ActionSpec {
                    id: "bath".to_string(),
                    group: "care".to_string(),
                    mode: ActionMode::Instant,
                    name: LocalizedText::en_pl("Bath", "Kąpiel"),
                    short_name: Some(LocalizedText::en_pl("Bath", "Kąpiel")),
                    active_name: None,
                    active_short_name: None,
                    subtitle: Some(LocalizedText::en_pl("++hygiene", "++czystość")),
                    active_subtitle: None,
                    tooltip: None,
                    icon: Some("bath".to_string()),
                    active_icon: None,
                    gtk_icon: Some("weather-showers-symbolic".to_string()),
                    active_gtk_icon: None,
                    emoji: Some("🛁".to_string()),
                    cooldown_secs: 30.0,
                    duration_secs: 2.2,
                    squash_y: Some(0.85),
                    animation: Some("groom".to_string()),
                    fallback_animations: vec!["idle".to_string()],
                    exit_animation: None,
                    exit_duration_secs: default_exit_duration(),
                    state_label: Some(LocalizedText::en_pl(
                        "Bath time! (>﹏<)",
                        "Kąpiel! (>﹏<)",
                    )),
                    sound: Some(SoundId::from(SoundId::SPLASH)),
                    exit_sound: None,
                    ambient_sound: None,
                    ambient_interval_secs: default_ambient_interval(),
                    particle: ParticleKind::Splash,
                    particle_color: None,
                    effects: effects(&[("hygiene", 18.0), ("mood", -3.0)]),
                    per_sec_effects: BTreeMap::new(),
                    decay_multiplier: default_decay_multiplier(),
                    auto_exit_when: None,
                    auto_enter_when: None,
                    minigame: None,
                    reward: Some(ActionRewardSpec {
                        coins: 4,
                        cooldown_secs: 60.0,
                        cooldown_group: Some("groom".to_string()),
                        if_any_below: effects(&[("hygiene", 85.0)]),
                    }),
                },
            ],
            hooks: CharacterHooks {
                head_rub: Some(HeadRubHook {
                    effects: effects(&[("mood", 2.0)]),
                    animation: Some("petted".to_string()),
                    fallback_animations: vec!["idle".to_string()],
                    duration_secs: 1.3,
                    sound: Some(SoundId::from(SoundId::HAPPY)),
                    particle: ParticleKind::Hearts,
                    reward_coins: 3,
                    reward_cooldown_secs: 20.0,
                }),
                laser_pounce: Some(EffectHook {
                    effects: effects(&[("mood", 1.5), ("energy", -0.6)]),
                }),
                ball_bat: Some(EffectHook {
                    effects: effects(&[("mood", 1.5), ("energy", -0.7)]),
                }),
                in_box: None,
                pomodoro_work_complete: Some(EffectHook {
                    effects: effects(&[("mood", 5.0)]),
                }),
            },
            minigames: Vec::new(),
        }
    }
}

#[test]
fn localized_text_supports_plain_string_and_language_map() {
    let pl = Language::from_code("pl").unwrap();
    let plain: LocalizedText = serde_json::from_str(r#""pacman -Syu""#).unwrap();
    assert_eq!(plain.resolve(Language::EN), "pacman -Syu");
    assert_eq!(plain.resolve(pl), "pacman -Syu");

    let mapped: LocalizedText =
        serde_json::from_str(r#"{"en":"Freshness","pl":"Aktualność","de":"Aktualität","zh":"新鲜度"}"#)
            .unwrap();
    assert_eq!(mapped.resolve(Language::EN), "Freshness");
    assert_eq!(mapped.resolve(pl), "Aktualność");
    assert_eq!(mapped.resolve_code("de"), "Aktualität");
    assert_eq!(mapped.resolve_code("de_DE"), "Aktualität");
    assert_eq!(mapped.resolve_code("zh_CN"), "新鲜度");
    assert_eq!(mapped.resolve_code("fr"), "Freshness");
    assert_eq!(mapped.canonical(), "Freshness");
    assert!(mapped.has_language("en"));
    assert!(mapped.has_language("pl"));
    assert!(!mapped.has_language("fr"));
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

#[test]
fn deserializes_cat_minigame_templates_and_localized_timing_bar_labels() {
    let raw = r##"{
  "minigames": [
    {
      "id": "timing_loc",
      "template": "timing_bar",
      "title": "Timing",
      "params": {
        "rounds": 2,
        "labels": ["plain.label", { "en": "Pounce!", "pl": "Skok!" }]
      }
    },
    {
      "id": "memo",
      "template": "memory_match",
      "title": "Memo",
      "params": {
        "pairs": 6,
        "cover_emoji": "📦",
        "items": [{ "label": { "en": "Fish", "pl": "Rybka" }, "emoji": "🐟" }]
      }
    },
    {
      "id": "seq",
      "template": "sequence_repeat",
      "title": "Melody",
      "params": {
        "rounds": 4,
        "start_len": 2,
        "step_ms": 500,
        "pads": [{ "label": { "en": "Meow", "pl": "Miau" }, "emoji": "🐾", "sound": "chirp" }]
      }
    },
    {
      "id": "shuffle",
      "template": "cup_shuffle",
      "title": "Shuffle",
      "params": {
        "rounds": 3,
        "cups": 3,
        "cup_emoji": "📦",
        "target_item": { "label": "Fish", "emoji": "🐟" }
      }
    },
    {
      "id": "pet",
      "template": "pet_zone",
      "title": "Brush",
      "params": {
        "duration_secs": 16.0,
        "zone_emoji": "✨",
        "danger_emoji": "💢",
        "safe_label": { "en": "Brush!", "pl": "Czesz!" }
      }
    }
  ]
}"##;

    #[derive(Deserialize)]
    struct Wrapper {
        minigames: Vec<MinigameSpec>,
    }
    let parsed: Wrapper = serde_json::from_str(raw).expect("parse minigames");
    assert_eq!(parsed.minigames.len(), 5);

    let pl = Language::from_code("pl").unwrap();
    match &parsed.minigames[0].config {
        MinigameConfig::TimingBar { params } => {
            assert_eq!(params.labels[0].resolve(pl), "plain.label");
            assert_eq!(params.labels[1].resolve(Language::EN), "Pounce!");
            assert_eq!(params.labels[1].resolve(pl), "Skok!");
        }
        other => panic!("expected TimingBar, got {other:?}"),
    }
    assert!(matches!(parsed.minigames[1].config, MinigameConfig::MemoryMatch { .. }));
    assert!(matches!(parsed.minigames[2].config, MinigameConfig::SequenceRepeat { .. }));
    assert!(matches!(parsed.minigames[3].config, MinigameConfig::CupShuffle { .. }));
    assert!(matches!(parsed.minigames[4].config, MinigameConfig::PetZone { .. }));
}
