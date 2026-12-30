use std::collections::BTreeMap;

use whiskers_assets::{CharacterIcons, CharacterManifest, LoadedIcon};
use whiskers_core::{
    ActionGroupSpec, ActionGroupStyle, ActionMode, ActionSpec, ActionTriggerResult, CareSchema,
    CharacterHooks, Language, LocalizedText, MinigameConfig, MinigameSpec, NeedSpec, ParticleKind,
    PetSettings, PetSimulation, ScreenBounds, TimingBarParams,
};

use super::*;

fn catboy_sim() -> PetSimulation {
    let mut sim = PetSimulation::new(ScreenBounds::new(0, 0, 1920, 1080), (160, 160));
    sim.set_character_care_schema("catboy", CharacterManifest::builtin_catboy().resolved_care_schema());
    sim
}

#[test]
fn renders_speech_bubble_and_hit_tests_actions() {
    let pl = Language::from_code("pl").unwrap();
    let sim = catboy_sim();
    let model = QuickMenuModel::from_sim(&sim, pl, false);
    let mut bubble = QuickMenuBubble::new();

    let cfg = bubble.begin_open(160, 160, 2.0, model.compute_card_height());
    let expected_h = model.popup_logical_height();
    assert_eq!(cfg.width, POPUP_LOGICAL_W);
    assert_eq!(cfg.height, expected_h);

    bubble.on_configured(-70, -350, cfg.width, cfg.height);
    assert!(bubble.is_configured());
    assert_eq!(bubble.tail_side, TailSide::Bottom);

    bubble.render(&model, 2.0);
    assert_eq!(
        bubble.buffer_size(),
        (POPUP_LOGICAL_W * 2, expected_h * 2)
    );
    assert_eq!(
        bubble.data().len(),
        (POPUP_LOGICAL_W * 2 * expected_h * 2 * 4) as usize
    );
    // Should contain visible non-transparent pixels.
    assert!(bubble.data().chunks_exact(4).any(|px| px[3] > 200));

    // Fractional HiDPI scale (e.g. KDE 125% and 150%) produces exact rounded physical buffers.
    bubble.render(&model, 1.25);
    let h_125 = (expected_h as f32 * 1.25).round() as u32;
    assert_eq!(bubble.buffer_size(), (405, h_125));
    assert_eq!(bubble.data().len(), (405 * h_125 * 4) as usize);
    assert!(!bubble.needs_render(&model, 1.25));
    assert!(bubble.needs_render(&model, 1.5));

    bubble.render(&model, 1.5);
    let h_150 = (expected_h as f32 * 1.5).round() as u32;
    assert_eq!(bubble.buffer_size(), (486, h_150));
    assert_eq!(bubble.data().len(), (486 * h_150 * 4) as usize);

    // Every expected action zone should be present (5 foods + 4 care + 4 minigames + 3 toys + 1 focus + 3 footer = 20).
    assert_eq!(bubble.hit_zones.len(), 20);

    // Clicking inside the first food button triggers TriggerAction("milk").
    let milk_action = QuickMenuAction::TriggerAction("milk".into());
    let milk_rect = bubble
        .hit_zones
        .iter()
        .find(|z| z.action == milk_action)
        .expect("milk hit zone")
        .rect;
    bubble.on_pointer_down(milk_rect.cx(), milk_rect.cy());
    let fired = bubble.on_pointer_up(milk_rect.cx(), milk_rect.cy());
    assert_eq!(fired, Some(milk_action));

    // Clicking inside the Bath tile triggers TriggerAction("bath").
    let bath_action = QuickMenuAction::TriggerAction("bath".into());
    let bath_rect = bubble
        .hit_zones
        .iter()
        .find(|z| z.action == bath_action)
        .expect("bath hit zone")
        .rect;
    bubble.on_pointer_down(bath_rect.cx(), bath_rect.cy());
    let fired_bath = bubble.on_pointer_up(bath_rect.cx(), bath_rect.cy());
    assert_eq!(fired_bath, Some(bath_action));
}

#[test]
fn flips_tail_to_top_when_placed_below_pet() {
    let mut bubble = QuickMenuBubble::new();
    let cfg = bubble.begin_open(160, 160, 1.0, model::DEFAULT_CARD_H);
    bubble.on_configured(-70, 140, cfg.width, cfg.height);
    assert_eq!(bubble.tail_side, TailSide::Top);
}

#[test]
fn care_action_cooldowns_disable_hit_zones_while_wake_remains_clickable() {
    let mut sim = catboy_sim();
    assert_eq!(sim.trigger_action("milk"), ActionTriggerResult::Triggered);
    assert_eq!(sim.trigger_action("pet"), ActionTriggerResult::Triggered);
    assert_eq!(sim.trigger_action("brush"), ActionTriggerResult::Triggered);
    assert_eq!(sim.trigger_action("sleep"), ActionTriggerResult::Triggered);
    assert!(sim.stop_sustained_action());

    let pl = Language::from_code("pl").unwrap();
    let model = QuickMenuModel::from_sim(&sim, pl, false);
    let mut bubble = QuickMenuBubble::new();
    let cfg = bubble.begin_open(160, 160, 1.0, model.compute_card_height());
    bubble.on_configured(-70, -350, cfg.width, cfg.height);
    bubble.render(&model, 1.0);

    // Only Milk (1 food) + Pet, Sleep, Brush are on cooldown (4 removed from 20 -> 16); other foods, Bath & minigames stay clickable.
    assert_eq!(bubble.hit_zones.len(), 16);
    assert!(!bubble.hit_zones.iter().any(|z| z.action == QuickMenuAction::TriggerAction("milk".into())));
    assert!(bubble.hit_zones.iter().any(|z| z.action == QuickMenuAction::TriggerAction("fish".into())));
    assert!(!bubble.hit_zones.iter().any(|z| z.action == QuickMenuAction::TriggerAction("pet".into())));
    assert!(!bubble.hit_zones.iter().any(|z| z.action == QuickMenuAction::TriggerAction("sleep".into())));
    assert!(!bubble.hit_zones.iter().any(|z| z.action == QuickMenuAction::TriggerAction("brush".into())));
    assert!(bubble.hit_zones.iter().any(|z| z.action == QuickMenuAction::TriggerAction("bath".into())));

    // When a second ticks down on a food or care cooldown, the bubble marks itself as needing a re-render.
    sim.action_cooldowns.set_action_secs("milk", 28.4);
    let ticked_model = QuickMenuModel::from_sim(&sim, pl, false);
    assert!(bubble.needs_render(&ticked_model, 1.0));

    // While sleeping (SustainedAction active), toggling sleep off (Wake) is clickable even if cooldown > 0.
    sim.action_cooldowns.set_action_secs("sleep", 0.0);
    assert_eq!(sim.trigger_action("sleep"), ActionTriggerResult::Triggered);
    let sleeping_model = QuickMenuModel::from_sim(&sim, pl, false);
    bubble.render(&sleeping_model, 1.0);
    assert!(bubble.hit_zones.iter().any(|z| z.action == QuickMenuAction::TriggerAction("sleep".into())));
}

#[test]
fn renders_custom_distro_named_action_groups_and_custom_svg_icons() {
    let schema = CareSchema {
        needs: vec![
            NeedSpec {
                id: "freshness".into(),
                name: LocalizedText::en_pl("Freshness", "Aktualność"),
                short_name: None,
                icon: Some("icons/pacman.svg".into()),
                gtk_icon: None,
                emoji: None,
                color: "#1793D1".into(),
                initial: 85.0,
                min_floor: 10.0,
                decay_per_sec: 0.02,
                focus_decay_scale: 0.5,
                offline_decay_per_sec: 0.008,
                offline_min_floor: 15.0,
                warn_below: 30.0,
                sulk_below: None,
                bubble: Some(LocalizedText::plain("pacman -Syu!")),
                status_high: None,
                status_mid: None,
                status_low: None,
            },
            NeedSpec {
                id: "mirrors".into(),
                name: LocalizedText::en_pl("Mirrors", "Mirrory"),
                short_name: None,
                icon: Some("network".into()),
                gtk_icon: None,
                emoji: None,
                color: "#5CC8A4".into(),
                initial: 80.0,
                min_floor: 10.0,
                decay_per_sec: 0.01,
                focus_decay_scale: 0.5,
                offline_decay_per_sec: 0.005,
                offline_min_floor: 15.0,
                warn_below: 30.0,
                sulk_below: None,
                bubble: None,
                status_high: None,
                status_mid: None,
                status_low: None,
            },
        ],
        action_groups: vec![
            ActionGroupSpec {
                id: "maintenance".into(),
                title: LocalizedText::en_pl("Maintenance", "Konserwacja"),
                style: ActionGroupStyle::Tiles,
                show_in_quick_menu: true,
                quick_menu_max_items: None,
            },
            ActionGroupSpec {
                id: "games".into(),
                title: LocalizedText::en_pl("Mini-games", "Mini-gierki"),
                style: ActionGroupStyle::Tiles,
                show_in_quick_menu: true,
                quick_menu_max_items: None,
            },
            ActionGroupSpec {
                id: "panel_only".into(),
                title: LocalizedText::plain("Panel Only"),
                style: ActionGroupStyle::Strip,
                show_in_quick_menu: false,
                quick_menu_max_items: None,
            },
        ],
        actions: vec![
            ActionSpec {
                id: "pacman_syu".into(),
                group: "maintenance".into(),
                mode: ActionMode::Instant,
                name: LocalizedText::plain("pacman -Syu"),
                short_name: Some(LocalizedText::plain("Update")),
                active_name: None,
                active_short_name: None,
                subtitle: None,
                active_subtitle: None,
                tooltip: None,
                icon: Some("icons/pacman.svg".into()),
                active_icon: None,
                gtk_icon: None,
                active_gtk_icon: None,
                emoji: None,
                cooldown_secs: 30.0,
                duration_secs: 2.0,
                squash_y: None,
                animation: Some("updating".into()),
                fallback_animations: vec!["idle".into()],
                exit_animation: None,
                exit_duration_secs: 1.6,
                state_label: None,
                sound: None,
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
                minigame: None,
                reward: None,
            },
            ActionSpec {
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
                animation: None,
                fallback_animations: Vec::new(),
                exit_animation: None,
                exit_duration_secs: 1.6,
                state_label: None,
                sound: None,
                exit_sound: None,
                ambient_sound: None,
                ambient_interval_secs: [24.0, 42.0],
                particle: ParticleKind::Sparkle,
                particle_color: None,
                effects: BTreeMap::new(),
                per_sec_effects: BTreeMap::new(),
                decay_multiplier: 0.4,
                auto_exit_when: None,
                auto_enter_when: None,
                minigame: Some("mirror_ping".into()),
                reward: None,
            },
            ActionSpec {
                id: "hidden_in_quick".into(),
                group: "panel_only".into(),
                mode: ActionMode::Instant,
                name: LocalizedText::plain("Hidden"),
                short_name: None,
                active_name: None,
                active_short_name: None,
                subtitle: None,
                active_subtitle: None,
                tooltip: None,
                icon: Some("terminal".into()),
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
                minigame: None,
                reward: None,
            },
        ],
        hooks: CharacterHooks::default(),
        minigames: vec![MinigameSpec {
            id: "mirror_ping".into(),
            title: LocalizedText::plain("Reflector"),
            instruction: None,
            accent_color: "#1793D1".into(),
            min_effects: BTreeMap::new(),
            max_effects: BTreeMap::new(),
            min_coins: 1,
            max_coins: 10,
            sound_win: None,
            sound_fail: None,
            config: MinigameConfig::TimingBar {
                params: TimingBarParams::default(),
            },
        }],
    };

    let mut sim = PetSimulation::new(ScreenBounds::new(0, 0, 1920, 1080), (160, 160));
    sim.set_character_care_schema("arch_test", schema);

    let pl = Language::from_code("pl").unwrap();
    let model = QuickMenuModel::from_sim(&sim, pl, false);
    assert_eq!(model.needs.len(), 2);
    // Only the 2 groups with show_in_quick_menu = true are included.
    assert_eq!(model.groups.len(), 2);
    assert!(model.groups.iter().all(|g| g.show_title));
    assert_eq!(model.popup_logical_height(), (model.compute_card_height() + 32.0).round() as u32);

    let svg = br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 16 16" width="16" height="16">
<rect x="2" y="2" width="12" height="12" fill="#1793D1"/>
</svg>"##;
    let mut icons = CharacterIcons::default();
    icons.by_key.insert(
        "icons/pacman.svg".into(),
        LoadedIcon::load_svg_bytes(svg, 32).unwrap(),
    );

    let mut bubble = QuickMenuBubble::new();
    bubble.set_icons(icons);
    let cfg = bubble.begin_open(160, 160, 1.0, model.compute_card_height());
    bubble.on_configured(-70, -400, cfg.width, cfg.height);
    bubble.render(&model, 1.0);

    // 2 custom actions + 3 fixed toys + 1 focus + 3 footer = 9 hit zones.
    assert_eq!(bubble.hit_zones.len(), 9);
    assert!(bubble.hit_zones.iter().any(|z| z.action == QuickMenuAction::TriggerAction("pacman_syu".into())));
    assert!(bubble.hit_zones.iter().any(|z| z.action == QuickMenuAction::TriggerAction("reflector".into())));
    assert!(bubble.hit_zones.iter().any(|z| z.action == QuickMenuAction::ToggleLaser));
    assert!(bubble.hit_zones.iter().any(|z| z.action == QuickMenuAction::ToggleBall));
    assert!(bubble.hit_zones.iter().any(|z| z.action == QuickMenuAction::ToggleBox));

    // TraySharedView includes ALL 3 action groups (including panel_only).
    let tray_view =
        crate::tray::TraySharedView::from_daemon(&sim, &PetSettings::default(), false, Vec::new());
    assert_eq!(tray_view.action_groups.len(), 3);
    assert!(tray_view.action_groups[2].as_submenu);
}

#[test]
fn full_needs_disable_quick_menu_hit_zones_and_tray_items() {
    let mut sim = catboy_sim();
    sim.set_need_value("hunger", 100.0);
    sim.set_need_value("energy", 80.0);
    sim.set_need_value("mood", 80.0);
    sim.set_need_value("hygiene", 100.0);

    let pl = Language::from_code("pl").unwrap();
    let model = QuickMenuModel::from_sim(&sim, pl, false);
    let mut bubble = QuickMenuBubble::new();
    let cfg = bubble.begin_open(160, 160, 1.0, model.compute_card_height());
    bubble.on_configured(-70, -350, cfg.width, cfg.height);
    bubble.render(&model, 1.0);

    // 5 foods + brush + bath + 2 minigames targeting hunger/hygiene are disabled (9 removed from 20 -> 11 clickable zones).
    assert_eq!(bubble.hit_zones.len(), 11);
    for blocked in [
        "milk",
        "fish",
        "ramen",
        "tuna",
        "treat",
        "brush",
        "bath",
        "mg_ramen_shuffle",
        "mg_ear_petting",
    ] {
        assert!(
            !bubble
                .hit_zones
                .iter()
                .any(|z| z.action == QuickMenuAction::TriggerAction(blocked.into())),
            "expected '{blocked}' to be disabled at 100% need"
        );
    }
    assert!(bubble.hit_zones.iter().any(|z| z.action == QuickMenuAction::TriggerAction("pet".into())));
    assert!(bubble.hit_zones.iter().any(|z| z.action == QuickMenuAction::TriggerAction("sleep".into())));
    assert!(bubble.hit_zones.iter().any(|z| z.action == QuickMenuAction::TriggerAction("mg_cafe_memo".into())));
    assert!(bubble.hit_zones.iter().any(|z| z.action == QuickMenuAction::TriggerAction("mg_lofi_beat".into())));

    // Tray mirrors the same enabled/disabled state.
    let tray_view =
        crate::tray::TraySharedView::from_daemon(&sim, &PetSettings::default(), false, Vec::new());
    let feeding = &tray_view.action_groups[0];
    assert!(feeding.items.iter().all(|it| !it.enabled));
    let care = &tray_view.action_groups[1];
    assert!(care.items.iter().find(|it| it.id == "pet").unwrap().enabled);
    assert!(care.items.iter().find(|it| it.id == "sleep").unwrap().enabled);
    assert!(!care.items.iter().find(|it| it.id == "brush").unwrap().enabled);
    assert!(!care.items.iter().find(|it| it.id == "bath").unwrap().enabled);

    // Dropping hunger to 99% triggers a bubble re-render and restores feeding hit zones.
    sim.set_need_value("hunger", 99.0);
    let updated = QuickMenuModel::from_sim(&sim, pl, false);
    assert!(bubble.needs_render(&updated, 1.0));
    bubble.render(&updated, 1.0);
    assert!(bubble.hit_zones.iter().any(|z| z.action == QuickMenuAction::TriggerAction("fish".into())));
    assert!(bubble.hit_zones.iter().any(|z| z.action == QuickMenuAction::TriggerAction("treat".into())));
}
