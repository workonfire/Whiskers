use super::*;
use std::collections::HashMap;
use whiskers_assets::{
    CharacterIcons, CharacterManifest, CharacterMeta, LoadedCharacter, LoadedSkin, SkinManifest,
    SkinMeta, SkinPalette, SoundsManifest, VoiceProfile, WardrobeManifest, WardrobeSprites,
};
use whiskers_core::{CharacterHooks, CoinPopup, LocalizedText, ParticleKind, Vec2};

fn default_kitten() -> ResolvedCharacter {
    let kitten = LoadedCharacter::builtin_kitten();
    let skin = kitten.resolve_skin("default").unwrap();
    ResolvedCharacter {
        manifest: kitten.manifest,
        character_root: None,
        skin,
        wardrobe: kitten.wardrobe,
        icons: kitten.icons,
    }
}

fn sample_frame(state: PetState) -> PetAnimationFrame {
    let grounded = !matches!(state, PetState::Falling | PetState::Dragged);
    PetAnimationFrame {
        state,
        facing: Facing::Right,
        state_time: 0.3,
        total_time: 0.4,
        dangle_angle: 0.0,
        squash_y: 1.0,
        eye_look: Vec2::ZERO,
        is_blinking: false,
        grounded,
        opacity: 1.0,
        bubble: None,
        coin_popup: None,
        laser_dot_local: None,
        yarn_ball_local: None,
        outfit: String::new(),
        accessory: String::new(),
        color_variant: "default".into(),
    }
}

#[test]
fn renders_builtin_characters_key_states() {
    for character in [ResolvedCharacter::builtin_default(), default_kitten()] {
        let mut renderer = PetRenderer::new(1.0, character);
        for state in [
            PetState::Idle,
            PetState::Walking,
            PetState::SustainedAction {
                action_id: "sleep".into(),
                animation: "sleep".into(),
                fallback_animations: vec!["idle".into()],
                particle: ParticleKind::Zzz,
            },
            PetState::Dragged,
            PetState::InBox,
            PetState::PerchingOnWindow,
        ] {
            let frame = sample_frame(state.clone());
            renderer.render(&frame);
            assert!(
                !renderer.compute_input_rects().is_empty(),
                "rendered frame for {state:?} should be non-empty"
            );
        }
        assert_eq!(renderer.data()[3], 0);
    }
}

#[test]
fn dirty_frame_check_skips_unchanged_sprite_frame_and_redraws_on_change() {
    let mut renderer = PetRenderer::new(1.0, ResolvedCharacter::builtin_default());
    let mut frame = sample_frame(PetState::Idle);
    frame.state_time = 0.0;
    frame.total_time = 0.0;
    frame.outfit = "hoodie".into();
    frame.accessory = "none".into();

    assert!(renderer.needs_render(&frame, false));
    renderer.render(&frame);

    // Same sprite frame index with no animated overlay skips redraw even when render_due is true.
    frame.state_time = 0.05;
    assert!(!renderer.needs_render(&frame, true));

    // Advancing to the next sprite frame triggers a redraw.
    frame.state_time = 0.25;
    assert!(renderer.needs_render(&frame, false));

    // Equipping a different outfit triggers an immediate redraw.
    renderer.render(&frame);
    frame.outfit = "cape".into();
    assert!(renderer.needs_render(&frame, false));
}

#[test]
fn switching_to_non_square_sprite_character_resizes_and_uses_fallbacks() {
    let mut renderer = PetRenderer::new(1.0, ResolvedCharacter::builtin_default());
    assert_eq!((renderer.width(), renderer.height()), (160, 160));

    let sheet = SpriteSheet {
        width: 32,
        height: 24,
        frame_width: 16,
        frame_height: 24,
        frame_count: 2,
        rgba_premultiplied: vec![200u8; 32 * 24 * 4],
    };
    let mut sheets = HashMap::new();
    sheets.insert("idle".to_string(), sheet);

    let custom = ResolvedCharacter {
        manifest: CharacterManifest {
            character: CharacterMeta {
                id: "pixel-buddy".into(),
                name: "Pixel Buddy".into(),
                category: None,
                category_label: None,
                author: "test".into(),
                version: "0.1.0".into(),
                schema_version: 1,
                default_skin: "default".into(),
                base_width: 128,
                base_height: 96,
                pixel_art: true,
                voice_profile: VoiceProfile::Cute,
                default_facing: Facing::Right,
            },
            hitboxes: None,
            anchors: None,
            palette: SkinPalette::default(),
            animations: HashMap::new(),
            wardrobe: WardrobeManifest::default(),
            needs: Vec::new(),
            action_groups: Vec::new(),
            actions: Vec::new(),
            hooks: CharacterHooks::default(),
            sounds: SoundsManifest::default(),
            minigames: Vec::new(),
        },
        character_root: None,
        skin: LoadedSkin {
            manifest: SkinManifest {
                skin: SkinMeta {
                    id: "default".into(),
                    name: "Default".into(),
                    author: "test".into(),
                    version: "0.1.0".into(),
                },
                palette: SkinPalette::default(),
                animations: HashMap::new(),
                color_groups: Default::default(),
                outfit_remap: HashMap::new(),
            },
            root_dir: None,
            sheets,
        },
        wardrobe: WardrobeSprites::default(),
        icons: CharacterIcons::default(),
    };

    renderer.set_character(custom);
    assert_eq!((renderer.width(), renderer.height()), (128, 96));

    let mut frame = sample_frame(PetState::Mischief);
    frame.facing = Facing::Left;
    frame.bubble = Some(BubbleKind::Hearts);
    frame.color_variant = String::new();
    renderer.render(&frame);
    assert!(!renderer.compute_input_rects().is_empty());
}

#[test]
fn renders_coin_popup_rainbow_and_shiny_tier_effects() {
    let mut renderer = PetRenderer::new(1.0, ResolvedCharacter::builtin_default());
    let mut frame = sample_frame(PetState::Idle);
    frame.state_time = 0.0;
    frame.coin_popup = Some(CoinPopup {
        amount: 35,
        progress: 0.35,
    });
    frame.outfit = "royal_cape".into();
    frame.accessory = "rainbow_scarf".into();
    frame.color_variant = "prism_rainbow".into();

    renderer.render(&frame);
    let first_pixels = renderer.data().to_vec();
    assert!(!renderer.compute_input_rects().is_empty());

    // Animated tier effects & coin popup request redraw when render_due is true.
    assert!(renderer.needs_render(&frame, true));

    // Advancing time produces visibly different shimmer/sparkle/popup pixels.
    frame.total_time = 1.1;
    frame.coin_popup = Some(CoinPopup {
        amount: 35,
        progress: 0.70,
    });
    renderer.render(&frame);
    assert_ne!(renderer.data(), first_pixels.as_slice());
}

#[test]
fn coin_popup_is_legibly_sized_and_unclipped_at_default_scale() {
    // At default 1.0x scale (effective render scale 0.5 -> 80x80 px window),
    // the coin reward pill should span a clearly readable height and stay inside top/side bounds.
    let mut renderer = PetRenderer::new(0.5, ResolvedCharacter::builtin_default());
    let base_frame = sample_frame(PetState::Idle);
    renderer.render(&base_frame);
    let without_popup = renderer.data().to_vec();

    let mut popup_frame = base_frame.clone();
    popup_frame.coin_popup = Some(CoinPopup {
        amount: 35,
        progress: 0.5,
    });
    renderer.render(&popup_frame);
    let with_popup = renderer.data();

    let w = renderer.width() as usize;
    let h = renderer.height() as usize;
    let mut min_x = w;
    let mut max_x = 0usize;
    let mut min_y = h;
    let mut max_y = 0usize;
    for y in 0..h {
        for x in 0..w {
            let off = (y * w + x) * 4;
            if with_popup[off..off + 4] != without_popup[off..off + 4] {
                min_x = min_x.min(x);
                max_x = max_x.max(x);
                min_y = min_y.min(y);
                max_y = max_y.max(y);
            }
        }
    }

    let popup_w = max_x.saturating_sub(min_x) + 1;
    let popup_h = max_y.saturating_sub(min_y) + 1;
    assert!(popup_w >= 44, "expected coin popup width >= 44px at 1.0x, got {popup_w}px");
    assert!(popup_h >= 18, "expected coin popup height >= 18px at 1.0x, got {popup_h}px");
    assert!(min_x > 0 && max_x + 1 < w, "coin popup clipped horizontally: {min_x}..={max_x}");
    assert!(min_y > 0, "coin popup clipped at top edge: min_y={min_y}");
}

#[test]
fn need_speech_bubbles_render_legibly_unclipped_and_localized_at_default_scale() {
    let mut renderer = PetRenderer::new(0.5, ResolvedCharacter::builtin_default());
    let base_frame = sample_frame(PetState::Idle);
    renderer.render(&base_frame);
    let without_bubble = renderer.data().to_vec();

    let w = renderer.width() as usize;
    let h = renderer.height() as usize;

    let need_bubbles = [
        BubbleKind::NeedAlert {
            need_id: "hunger".into(),
            text: LocalizedText::en_pl("Food!", "Jeść!"),
            color_rgb: [218, 102, 48],
        },
        BubbleKind::NeedAlert {
            need_id: "energy".into(),
            text: LocalizedText::en_pl("Sleep!", "Spać!"),
            color_rgb: [98, 118, 212],
        },
        BubbleKind::NeedAlert {
            need_id: "mood".into(),
            text: LocalizedText::en_pl("Pet me!", "Głaszcz!"),
            color_rgb: [216, 92, 144],
        },
        BubbleKind::NeedAlert {
            need_id: "hygiene".into(),
            text: LocalizedText::en_pl("Bath!", "Kąpiel!"),
            color_rgb: [56, 158, 212],
        },
    ];

    let pl = Language::from_code("pl").unwrap();
    let mut rendered_pl: Vec<Vec<u8>> = Vec::new();
    for lang in [pl, Language::EN] {
        renderer.set_language(lang);
        for bubble in &need_bubbles {
            let mut frame = base_frame.clone();
            frame.bubble = Some(bubble.clone());
            renderer.render(&frame);
            let pixels = renderer.data();

            let mut min_x = w;
            let mut max_x = 0usize;
            let mut min_y = h;
            let mut max_y = 0usize;
            for y in 0..h {
                for x in 0..w {
                    let off = (y * w + x) * 4;
                    if pixels[off..off + 4] != without_bubble[off..off + 4] {
                        min_x = min_x.min(x);
                        max_x = max_x.max(x);
                        min_y = min_y.min(y);
                        max_y = max_y.max(y);
                    }
                }
            }

            let bw = max_x.saturating_sub(min_x) + 1;
            let bh = max_y.saturating_sub(min_y) + 1;
            assert!(
                bw >= 34,
                "expected {bubble:?} ({lang:?}) bubble width >= 34px at 1.0x, got {bw}px"
            );
            assert!(
                bh >= 16,
                "expected {bubble:?} ({lang:?}) bubble height >= 16px at 1.0x, got {bh}px"
            );
            assert!(
                min_x > 0 && max_x + 1 < w,
                "{bubble:?} ({lang:?}) bubble clipped horizontally: {min_x}..={max_x} (w={w})"
            );
            assert!(
                min_y > 0,
                "{bubble:?} ({lang:?}) bubble clipped at top edge: min_y={min_y}"
            );

            if lang == pl {
                rendered_pl.push(pixels.to_vec());
            }
        }
    }

    // All 4 need bubbles produce distinct visual output.
    for i in 0..rendered_pl.len() {
        for j in (i + 1)..rendered_pl.len() {
            assert_ne!(
                rendered_pl[i], rendered_pl[j],
                "need bubbles {i} and {j} should render distinctly"
            );
        }
    }

    // Switching language invalidates the render signature and changes rendered pixels.
    let mut frame = base_frame.clone();
    frame.bubble = Some(need_bubbles[0].clone());
    renderer.set_language(pl);
    renderer.render(&frame);
    let pl_pixels = renderer.data().to_vec();
    assert!(!renderer.needs_render(&frame, false));

    renderer.set_language(Language::EN);
    assert!(renderer.needs_render(&frame, false));
    renderer.render(&frame);
    assert_ne!(renderer.data(), pl_pixels.as_slice());
}

#[test]
fn hidpi_surface_scale_renders_higher_resolution_buffer_with_logical_input_rects() {
    let mut renderer = PetRenderer::new(0.5, ResolvedCharacter::builtin_default());
    let pl = Language::from_code("pl").unwrap();
    renderer.set_language(pl);

    let mut frame = sample_frame(PetState::Idle);
    frame.bubble = Some(BubbleKind::NeedAlert {
        need_id: "hunger".into(),
        text: LocalizedText::en_pl("Food!", "Jeść!"),
        color_rgb: [218, 102, 48],
    });

    renderer.set_surface_scale(2.0);
    assert_eq!((renderer.width(), renderer.height()), (80, 80));
    assert_eq!((renderer.buffer_width(), renderer.buffer_height()), (160, 160));

    renderer.render(&frame);
    let rects = renderer.compute_input_rects();
    assert!(!rects.is_empty());
    for r in &rects {
        assert!(r.x >= 0 && r.y >= 0);
        assert!(
            r.x + r.width <= renderer.width() as i32,
            "input rect exceeds logical width: {r:?}"
        );
        assert!(
            r.y + r.height <= renderer.height() as i32,
            "input rect exceeds logical height: {r:?}"
        );
    }

    renderer.set_surface_scale(1.5);
    assert_eq!((renderer.width(), renderer.height()), (80, 80));
    assert_eq!((renderer.buffer_width(), renderer.buffer_height()), (120, 120));
    assert!(renderer.needs_render(&frame, false));
    renderer.render(&frame);
    assert!(!renderer.compute_input_rects().is_empty());
}

#[test]
fn long_multi_word_need_bubbles_render_unclipped_at_default_scale() {
    let mut renderer = PetRenderer::new(0.5, ResolvedCharacter::builtin_default());
    let pl = Language::from_code("pl").unwrap();
    renderer.set_language(pl);

    let base_frame = sample_frame(PetState::Idle);
    renderer.render(&base_frame);
    let without_bubble = renderer.data().to_vec();

    let w = renderer.buffer_width() as usize;
    let h = renderer.buffer_height() as usize;

    let long_bubbles = [
        ("Jeść!", [218, 102, 48]),
        ("Głaszcz!", [216, 92, 144]),
        ("Kąpiel!", [56, 158, 212]),
        ("Wolne mirrory!", [23, 147, 209]),
        ("Poczytaj Arch Wiki!", [23, 147, 209]),
        ("Gorący CPU! 95°C!", [180, 96, 224]),
        ("pacman -Syu!", [23, 147, 209]),
    ];

    for (label, color_rgb) in long_bubbles {
        let mut frame = base_frame.clone();
        frame.bubble = Some(BubbleKind::NeedAlert {
            need_id: "test".into(),
            text: LocalizedText::en_pl(label, label),
            color_rgb,
        });
        renderer.render(&frame);
        let pixels = renderer.data();

        let mut min_x = w;
        let mut max_x = 0usize;
        let mut min_y = h;
        let mut max_y = 0usize;
        for y in 0..h {
            for x in 0..w {
                let off = (y * w + x) * 4;
                if pixels[off..off + 4] != without_bubble[off..off + 4] {
                    min_x = min_x.min(x);
                    max_x = max_x.max(x);
                    min_y = min_y.min(y);
                    max_y = max_y.max(y);
                }
            }
        }
        let bw = max_x.saturating_sub(min_x) + 1;
        let bh = max_y.saturating_sub(min_y) + 1;
        assert!(
            bw >= 44,
            "expected '{label}' bubble width >= 44px at 1.0x, got {bw}px"
        );
        assert!(
            bh >= 20,
            "expected '{label}' bubble height >= 20px at 1.0x, got {bh}px"
        );
        assert!(
            min_x > 0 && max_x + 1 < w,
            "'{label}' bubble clipped horizontally: {min_x}..={max_x} (w={w})"
        );
        assert!(
            min_y > 0,
            "'{label}' bubble clipped at top edge: min_y={min_y}"
        );
    }
}

#[test]
fn declarative_action_uses_animation_fallback_chain_and_renders_custom_bubbles() {
    use whiskers_core::{LocalizedText, ParticleKind};

    let mut renderer = PetRenderer::new(0.5, ResolvedCharacter::builtin_default());
    let mut frame = sample_frame(PetState::ActionPlaying {
        action_id: "pacman_syu".into(),
        animation: "nonexistent_updating".into(),
        fallback_animations: vec!["eat".into(), "idle".into()],
        particle: ParticleKind::Code,
        particle_color: None,
    });

    // Missing `nonexistent_updating` must fall back to declared `eat` sheet (not `idle`).
    let (resolved_name, _, _) = renderer
        .resolve_sheet_for_frame(&frame)
        .expect("should resolve fallback animation");
    assert_eq!(resolved_name, "eat");

    // Custom NeedAlert speech bubble renders cleanly with non-empty pixels.
    frame.bubble = Some(BubbleKind::NeedAlert {
        need_id: "freshness".into(),
        text: LocalizedText::en_pl("pacman -Syu!", "Aktualizuj!"),
        color_rgb: [0x17, 0x93, 0xD1],
    });
    renderer.set_language(Language::from_code("pl").unwrap());
    renderer.render(&frame);
    assert!(!renderer.compute_input_rects().is_empty());

    // Code and ActionBadge particles render without panicking.
    frame.bubble = Some(BubbleKind::Code);
    renderer.render(&frame);
    frame.bubble = Some(BubbleKind::ActionBadge {
        color_rgb: [0x17, 0x93, 0xD1],
    });
    renderer.render(&frame);
}

#[test]
fn renders_arch_wardrobe_outfits_accessories_and_colors() {
    let arch_dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../assets/characters/arch");
    let loaded = LoadedCharacter::load_from_dir(&arch_dir)
        .expect("assets/characters/arch should load");
    let skin = loaded.resolve_skin("default").unwrap();
    let arch = ResolvedCharacter {
        manifest: loaded.manifest,
        character_root: loaded.root_dir,
        skin,
        wardrobe: loaded.wardrobe,
        icons: loaded.icons,
    };

    let mut renderer = PetRenderer::new(1.0, arch);
    let mut base_frame = sample_frame(PetState::Idle);
    base_frame.outfit = "none".into();
    base_frame.accessory = "none".into();
    base_frame.color_variant = "default".into();
    renderer.render(&base_frame);
    let base_pixels = renderer.data().to_vec();

    // Equip outfit + accessory + color variant -> visibly distinct output.
    let mut dressed = base_frame.clone();
    dressed.outfit = "royal_cape".into();
    dressed.accessory = "crown".into();
    dressed.color_variant = "sakura".into();
    renderer.render(&dressed);
    assert_ne!(renderer.data(), base_pixels.as_slice());

    // Glasses accessory is hidden during `focus` and `reading_wiki` (Arch wears built-in glasses there).
    let mut wiki_no_acc = sample_frame(PetState::SustainedAction {
        action_id: "read_wiki".into(),
        animation: "reading_wiki".into(),
        fallback_animations: vec!["focus".into(), "idle".into()],
        particle: ParticleKind::Code,
    });
    wiki_no_acc.outfit = "sweater".into();
    wiki_no_acc.accessory = "none".into();
    renderer.render(&wiki_no_acc);
    let wiki_without_glasses = renderer.data().to_vec();

    let mut wiki_with_glasses = wiki_no_acc.clone();
    wiki_with_glasses.accessory = "glasses".into();
    renderer.render(&wiki_with_glasses);
    assert_eq!(
        renderer.data(),
        wiki_without_glasses.as_slice(),
        "glasses accessory should stay hidden during reading_wiki"
    );

    // Rainbow & Shiny tier animations render cleanly across states.
    for state in [
        PetState::Walking,
        PetState::ChasingLaser,
        PetState::Sitting,
        PetState::InBox,
        PetState::ActionPlaying {
            action_id: "pacman_syu".into(),
            animation: "updating".into(),
            fallback_animations: vec!["idle".into()],
            particle: ParticleKind::Code,
            particle_color: None,
        },
    ] {
        let mut f = sample_frame(state);
        f.outfit = "rainbow_cape".into();
        f.accessory = "star_halo".into();
        f.color_variant = "starlight_gold".into();
        renderer.render(&f);
        assert!(!renderer.compute_input_rects().is_empty());
    }
}

#[test]
fn renders_gentoo_wardrobe_outfits_accessories_and_colors() {
    let gentoo_dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../assets/characters/gentoo");
    let loaded = LoadedCharacter::load_from_dir(&gentoo_dir)
        .expect("assets/characters/gentoo should load");
    let skin = loaded.resolve_skin("default").unwrap();
    let gentoo = ResolvedCharacter {
        manifest: loaded.manifest,
        character_root: loaded.root_dir,
        skin,
        wardrobe: loaded.wardrobe,
        icons: loaded.icons,
    };

    let mut renderer = PetRenderer::new(1.0, gentoo);
    let mut base_frame = sample_frame(PetState::Idle);
    base_frame.outfit = "none".into();
    base_frame.accessory = "none".into();
    base_frame.color_variant = "default".into();
    renderer.render(&base_frame);
    let base_pixels = renderer.data().to_vec();

    // Equip outfit + accessory + color variant -> visibly distinct output.
    let mut dressed = base_frame.clone();
    dressed.outfit = "royal_cape".into();
    dressed.accessory = "crown".into();
    dressed.color_variant = "arch_cyan".into();
    renderer.render(&dressed);
    assert_ne!(renderer.data(), base_pixels.as_slice());

    // Glasses accessory is hidden during `focus` and `compiling` (Gentoo wears built-in glasses there).
    let mut compiling_no_acc = sample_frame(PetState::ActionPlaying {
        action_id: "emerge_world".into(),
        animation: "compiling".into(),
        fallback_animations: vec!["focus".into(), "idle".into()],
        particle: ParticleKind::Code,
        particle_color: None,
    });
    compiling_no_acc.outfit = "sweater".into();
    compiling_no_acc.accessory = "none".into();
    renderer.render(&compiling_no_acc);
    let compiling_without_glasses = renderer.data().to_vec();

    let mut compiling_with_glasses = compiling_no_acc.clone();
    compiling_with_glasses.accessory = "glasses".into();
    renderer.render(&compiling_with_glasses);
    assert_eq!(
        renderer.data(),
        compiling_without_glasses.as_slice(),
        "glasses accessory should stay hidden during compiling"
    );

    // Rainbow & Shiny tier animations render cleanly across states.
    for state in [
        PetState::Walking,
        PetState::ChasingLaser,
        PetState::Sitting,
        PetState::InBox,
        PetState::SustainedAction {
            action_id: "cool_cpu".into(),
            animation: "cooling".into(),
            fallback_animations: vec!["sleep".into(), "idle".into()],
            particle: ParticleKind::Sparkle,
        },
    ] {
        let mut f = sample_frame(state);
        f.outfit = "rainbow_cape".into();
        f.accessory = "star_halo".into();
        f.color_variant = "starlight_gold".into();
        renderer.render(&f);
        assert!(!renderer.compute_input_rects().is_empty());
    }
}

#[test]
fn renders_fedora_wardrobe_outfits_accessories_and_colors() {
    let fedora_dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../assets/characters/fedora");
    let loaded = LoadedCharacter::load_from_dir(&fedora_dir)
        .expect("assets/characters/fedora should load");
    let skin = loaded.resolve_skin("default").unwrap();
    let fedora = ResolvedCharacter {
        manifest: loaded.manifest,
        character_root: loaded.root_dir,
        skin,
        wardrobe: loaded.wardrobe,
        icons: loaded.icons,
    };

    let mut renderer = PetRenderer::new(1.0, fedora);
    let mut base_frame = sample_frame(PetState::Idle);
    base_frame.outfit = "none".into();
    base_frame.accessory = "none".into();
    base_frame.color_variant = "default".into();
    renderer.render(&base_frame);
    let base_pixels = renderer.data().to_vec();

    // Equip outfit + accessory + color variant -> visibly distinct output.
    let mut dressed = base_frame.clone();
    dressed.outfit = "royal_cape".into();
    dressed.accessory = "crown".into();
    dressed.color_variant = "crimson".into();
    renderer.render(&dressed);
    assert_ne!(renderer.data(), base_pixels.as_slice());

    // Glasses accessory is hidden during `focus` and `updating` (Fedora wears built-in glasses there).
    let mut updating_no_acc = sample_frame(PetState::ActionPlaying {
        action_id: "dnf_upgrade".into(),
        animation: "updating".into(),
        fallback_animations: vec!["eat".into(), "idle".into()],
        particle: ParticleKind::Code,
        particle_color: None,
    });
    updating_no_acc.outfit = "sweater".into();
    updating_no_acc.accessory = "none".into();
    renderer.render(&updating_no_acc);
    let updating_without_glasses = renderer.data().to_vec();

    let mut updating_with_glasses = updating_no_acc.clone();
    updating_with_glasses.accessory = "glasses".into();
    renderer.render(&updating_with_glasses);
    assert_eq!(
        renderer.data(),
        updating_without_glasses.as_slice(),
        "glasses accessory should stay hidden during updating"
    );

    // Rainbow & Shiny tier animations render cleanly across states.
    for state in [
        PetState::Walking,
        PetState::ChasingLaser,
        PetState::Sitting,
        PetState::InBox,
        PetState::SustainedAction {
            action_id: "selinux_shield".into(),
            animation: "shielding".into(),
            fallback_animations: vec!["sleep".into(), "idle".into()],
            particle: ParticleKind::Sparkle,
        },
    ] {
        let mut f = sample_frame(state);
        f.outfit = "rainbow_cape".into();
        f.accessory = "star_halo".into();
        f.color_variant = "starlight_gold".into();
        renderer.render(&f);
        assert!(!renderer.compute_input_rects().is_empty());
    }
}

#[test]
fn renders_debian_wardrobe_outfits_accessories_and_colors() {
    let debian_dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../assets/characters/debian");
    let loaded = LoadedCharacter::load_from_dir(&debian_dir)
        .expect("assets/characters/debian should load");
    let skin = loaded.resolve_skin("default").unwrap();
    let debian = ResolvedCharacter {
        manifest: loaded.manifest,
        character_root: loaded.root_dir,
        skin,
        wardrobe: loaded.wardrobe,
        icons: loaded.icons,
    };

    let mut renderer = PetRenderer::new(1.0, debian);
    let mut base_frame = sample_frame(PetState::Idle);
    base_frame.outfit = "none".into();
    base_frame.accessory = "none".into();
    base_frame.color_variant = "default".into();
    renderer.render(&base_frame);
    let base_pixels = renderer.data().to_vec();

    // Equip outfit + accessory + color variant -> visibly distinct output.
    let mut dressed = base_frame.clone();
    dressed.outfit = "royal_cape".into();
    dressed.accessory = "crown".into();
    dressed.color_variant = "crimson".into();
    renderer.render(&dressed);
    assert_ne!(renderer.data(), base_pixels.as_slice());

    // Glasses accessory is hidden during `focus` and `updating` (Debian wears built-in glasses there).
    let mut updating_no_acc = sample_frame(PetState::ActionPlaying {
        action_id: "apt_upgrade".into(),
        animation: "updating".into(),
        fallback_animations: vec!["eat".into(), "idle".into()],
        particle: ParticleKind::Code,
        particle_color: None,
    });
    updating_no_acc.outfit = "sweater".into();
    updating_no_acc.accessory = "none".into();
    renderer.render(&updating_no_acc);
    let updating_without_glasses = renderer.data().to_vec();

    let mut updating_with_glasses = updating_no_acc.clone();
    updating_with_glasses.accessory = "glasses".into();
    renderer.render(&updating_with_glasses);
    assert_eq!(
        renderer.data(),
        updating_without_glasses.as_slice(),
        "glasses accessory should stay hidden during updating"
    );

    // Rainbow & Shiny tier animations render cleanly across states.
    for state in [
        PetState::Walking,
        PetState::ChasingLaser,
        PetState::Sitting,
        PetState::InBox,
        PetState::SustainedAction {
            action_id: "stable_nap".into(),
            animation: "stabilizing".into(),
            fallback_animations: vec!["sleep".into(), "idle".into()],
            particle: ParticleKind::Sparkle,
        },
    ] {
        let mut f = sample_frame(state);
        f.outfit = "rainbow_cape".into();
        f.accessory = "star_halo".into();
        f.color_variant = "starlight_gold".into();
        renderer.render(&f);
        assert!(!renderer.compute_input_rects().is_empty());
    }
}

#[test]
fn renders_mint_wardrobe_outfits_accessories_and_colors() {
    let mint_dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../assets/characters/mint");
    let loaded = LoadedCharacter::load_from_dir(&mint_dir)
        .expect("assets/characters/mint should load");
    let skin = loaded.resolve_skin("default").unwrap();
    let mint = ResolvedCharacter {
        manifest: loaded.manifest,
        character_root: loaded.root_dir,
        skin,
        wardrobe: loaded.wardrobe,
        icons: loaded.icons,
    };

    let mut renderer = PetRenderer::new(1.0, mint);
    let mut base_frame = sample_frame(PetState::Idle);
    base_frame.outfit = "none".into();
    base_frame.accessory = "none".into();
    base_frame.color_variant = "default".into();
    renderer.render(&base_frame);
    let base_pixels = renderer.data().to_vec();

    // Equip outfit + accessory + color variant -> visibly distinct output.
    let mut dressed = base_frame.clone();
    dressed.outfit = "royal_cape".into();
    dressed.accessory = "crown".into();
    dressed.color_variant = "cinnamon_amber".into();
    renderer.render(&dressed);
    assert_ne!(renderer.data(), base_pixels.as_slice());

    // Glasses accessory is hidden during `focus` and `updating` (Mint wears built-in glasses there).
    let mut updating_no_acc = sample_frame(PetState::ActionPlaying {
        action_id: "mint_update".into(),
        animation: "updating".into(),
        fallback_animations: vec!["eat".into(), "idle".into()],
        particle: ParticleKind::Code,
        particle_color: None,
    });
    updating_no_acc.outfit = "sweater".into();
    updating_no_acc.accessory = "none".into();
    renderer.render(&updating_no_acc);
    let updating_without_glasses = renderer.data().to_vec();

    let mut updating_with_glasses = updating_no_acc.clone();
    updating_with_glasses.accessory = "glasses".into();
    renderer.render(&updating_with_glasses);
    assert_eq!(
        renderer.data(),
        updating_without_glasses.as_slice(),
        "glasses accessory should stay hidden during updating"
    );

    // Rainbow & Shiny tier animations render cleanly across states.
    for state in [
        PetState::Walking,
        PetState::ChasingLaser,
        PetState::Sitting,
        PetState::InBox,
        PetState::SustainedAction {
            action_id: "mint_tea_chill".into(),
            animation: "brewing".into(),
            fallback_animations: vec!["sleep".into(), "idle".into()],
            particle: ParticleKind::Sparkle,
        },
    ] {
        let mut f = sample_frame(state);
        f.outfit = "rainbow_cape".into();
        f.accessory = "star_halo".into();
        f.color_variant = "starlight_gold".into();
        renderer.render(&f);
        assert!(!renderer.compute_input_rects().is_empty());
    }
}

#[test]
fn cjk_and_cyrillic_need_bubbles_render_cleanly() {
    use whiskers_core::LocalizedText;

    let mut renderer = PetRenderer::new(1.0, ResolvedCharacter::builtin_default());
    for (code, label) in [("ja", "ごはん！"), ("zh_CN", "想吃东西！"), ("ru", "Кушать!")] {
        let lang = Language::from_code(code).unwrap();
        renderer.set_language(lang);
        let mut frame = sample_frame(PetState::Idle);
        frame.bubble = Some(BubbleKind::NeedAlert {
            need_id: "hunger".into(),
            text: LocalizedText::plain(label),
            color_rgb: [0xFF, 0xA3, 0x48],
        });
        renderer.render(&frame);
        assert!(
            !renderer.compute_input_rects().is_empty(),
            "bubble for {code} ({label}) should render visible pixels"
        );
    }
}
