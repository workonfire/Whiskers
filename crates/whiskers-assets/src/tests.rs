use std::fs::File;
use std::path::Path;

use super::*;

fn write_test_png(path: &Path, width: u32, height: u32) {
    let file = File::create(path).unwrap();
    let mut encoder = png::Encoder::new(file, width, height);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    let mut writer = encoder.write_header().unwrap();
    let mut pixels = vec![0u8; (width * height * 4) as usize];
    // Semi-transparent red at (0, 0)
    pixels[0] = 200;
    pixels[3] = 128;
    writer.write_image_data(&pixels).unwrap();
    writer.finish().unwrap();
}

#[test]
fn builtin_characters_load_all_declared_skins_and_wardrobe_assets() {
    for character in [LoadedCharacter::builtin_catboy(), LoadedCharacter::builtin_kitten()] {
        let char_id = &character.manifest.character.id;
        assert!(
            character
                .skins
                .iter()
                .any(|s| s.manifest.skin.id == character.manifest.character.default_skin),
            "{char_id} missing default skin"
        );
        for skin in &character.skins {
            assert!(
                skin.sheets.contains_key("idle"),
                "{char_id}/{} missing idle sprite sheet",
                skin.manifest.skin.id
            );
            assert!(
                skin.sheets.contains_key("music"),
                "{char_id}/{} missing music sprite sheet",
                skin.manifest.skin.id
            );
        }
        for outfit in &character.manifest.wardrobe.outfits {
            if outfit.dir.is_some() {
                let sheets = character.wardrobe.outfits.get(&outfit.id).unwrap_or_else(|| {
                    panic!("{char_id} outfit '{}' declared dir but failed to load", outfit.id)
                });
                assert!(
                    !sheets.is_empty(),
                    "{char_id} outfit '{}' loaded zero animations",
                    outfit.id
                );
                assert!(
                    sheets.contains_key("music"),
                    "{char_id} outfit '{}' missing music animation sheet",
                    outfit.id
                );
            }
        }
        for acc in &character.manifest.wardrobe.accessories {
            if acc.sprite.is_some() {
                assert!(
                    character.wardrobe.accessories.contains_key(&acc.id),
                    "{char_id} accessory '{}' declared sprite but failed to load",
                    acc.id
                );
            }
            for anim in acc.animation_sprites.keys() {
                assert!(
                    character.wardrobe.resolve_accessory(&acc.id, anim).is_some(),
                    "{char_id} accessory '{}' missing animation sprite '{anim}'",
                    acc.id
                );
            }
        }
    }

    let discovered = discover_characters();
    assert!(discovered.len() >= 2);
    assert_eq!(discovered[0].manifest.character.id, DEFAULT_CHARACTER_ID);
}

#[test]
fn discovers_external_sprite_sheet_character_and_custom_skins() {
    let tmp_dir = std::env::temp_dir().join("whiskers_test_characters");
    let _ = std::fs::remove_dir_all(&tmp_dir);
    let fox_dir = tmp_dir.join("fox");
    let fox_sprites = fox_dir.join("sprites");
    let fox_arctic = fox_dir.join("skins/arctic");
    std::fs::create_dir_all(&fox_sprites).unwrap();
    std::fs::create_dir_all(&fox_arctic).unwrap();

    write_test_png(&fox_sprites.join("idle.png"), 64, 32);
    write_test_png(&fox_arctic.join("idle.png"), 64, 32);

    std::fs::write(
        fox_dir.join("character.toml"),
        r#"
[character]
id = "fox"
name = { en = "Pixel Fox", pl = "Pikselowy Lisek" }
author = "test"
version = "0.1.0"
schema_version = 1
default_skin = "default"
base_width = 128
base_height = 96
pixel_art = true
voice_profile = "cute"

[hitboxes.head]
x = 32
y = 16
width = 64
height = 40

[animations.idle]
frames = 2
fps = 6.0
looping = true
sprite_sheet = "sprites/idle.png"
frame_width = 32
frame_height = 32
"#,
    )
    .unwrap();

    std::fs::write(
        fox_arctic.join("manifest.toml"),
        r#"
[skin]
id = "arctic"
name = "Arctic White"
author = "test"
version = "0.1.0"

[animations.idle]
frames = 2
fps = 8.0
looping = true
sprite_sheet = "idle.png"
frame_width = 32
frame_height = 32
"#,
    )
    .unwrap();

    // Also test adding a skin-only folder under catboy without duplicating character.toml.
    let catboy_extra = tmp_dir.join("catboy/skins/midnight-test");
    std::fs::create_dir_all(&catboy_extra).unwrap();
    std::fs::write(
        catboy_extra.join("manifest.toml"),
        r#"
[skin]
id = "midnight-test"
name = "Midnight Test"
author = "test"
version = "0.1.0"
"#,
    )
    .unwrap();

    let list = discover_characters_in(&[tmp_dir.clone()]);
    assert_eq!(list[0].manifest.character.id, "catboy");
    assert!(list[0].skins.iter().any(|s| s.manifest.skin.id == "midnight-test"));

    let fox = list.iter().find(|c| c.manifest.character.id == "fox").unwrap();
    assert_eq!(fox.manifest.character.display_name("pl"), "Pikselowy Lisek");
    assert_eq!(fox.manifest.base_size(), (128, 96));
    assert!(fox.manifest.character.pixel_art);
    assert!(fox.manifest.wardrobe.is_empty());
    assert_eq!(fox.skins.len(), 2);
    assert_eq!(fox.skins[0].manifest.skin.id, "default");
    assert!(fox.skins[0].sheets.contains_key("idle"));
    assert_eq!(fox.skins[1].manifest.skin.id, "arctic");
    assert!(fox.skins[1].sheets.contains_key("idle"));

    let resolved = resolve_character_from_list(&list, "fox", "arctic").unwrap();
    assert_eq!(resolved.character_id(), "fox");
    assert_eq!(resolved.skin_id(), "arctic");

    assert!(matches!(
        resolve_character_from_list(&list, "fox", "nonexistent"),
        Err(AssetError::SkinNotFound { .. })
    ));
    assert!(matches!(
        resolve_character_from_list(&list, "unknown-char", "default"),
        Err(AssetError::CharacterNotFound(_))
    ));

    let _ = std::fs::remove_dir_all(&tmp_dir);
}

#[test]
fn decodes_embedded_tray_icons() {
    let icons = embedded_tray_icons_argb32();
    assert_eq!(icons.len(), 2);
    assert_eq!((icons[0].0, icons[0].1), (32, 32));
    assert_eq!(icons[0].2.len(), 32 * 32 * 4);
    assert_eq!((icons[1].0, icons[1].1), (64, 64));
    assert_eq!(icons[1].2.len(), 64 * 64 * 4);
    assert!(icons[0].2.iter().step_by(4).any(|&a| a > 0));
    // Symbolic fallback pixmap should stay strictly monochrome.
    for px in icons[0].2.chunks_exact(4) {
        assert_eq!(px[1], px[2]);
        assert_eq!(px[2], px[3]);
    }

    // Verify the scalable full-color application SVG parses and rasterizes cleanly too.
    let (iw, ih, rgba) =
        embedded_app_icon_rgba_premultiplied(64).expect("embedded app icon should rasterize");
    assert_eq!((iw, ih), (64, 64));
    assert_eq!(rgba.len(), 64 * 64 * 4);
    assert!(rgba.chunks_exact(4).any(|px| px[3] > 0));
}

#[test]
fn decodes_png_sprite_sheet_into_premultiplied_rgba() {
    let tmp_dir = std::env::temp_dir().join("whiskers_test_png");
    let _ = std::fs::create_dir_all(&tmp_dir);
    let png_path = tmp_dir.join("sheet.png");

    write_test_png(&png_path, 4, 2);

    let sheet = SpriteSheet::load_png(&png_path, 2, 2, 2).unwrap();
    assert_eq!(sheet.frame_count, 2);
    assert_eq!(sheet.frame_width, 2);
    assert_eq!(sheet.rgba_premultiplied[3], 128);
    assert!((sheet.rgba_premultiplied[0] as i32 - 100).abs() <= 1);

    let _ = std::fs::remove_dir_all(&tmp_dir);
}

#[test]
fn rasterizes_svg_sprite_sheet_with_exact_pixel_colors() {
    let svg = br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 4 2" width="4" height="2" shape-rendering="crispEdges">
<path fill="#C83264" d="M0 0h1v1h-1zM2 1h1v1h-1z"/>
</svg>"##;
    let sheet = SpriteSheet::load_svg_bytes(svg, 2, 2, 2).unwrap();
    assert_eq!(sheet.width, 4);
    assert_eq!(sheet.height, 2);
    assert_eq!(sheet.frame_width, 2);
    assert_eq!(sheet.frame_count, 2);
    // Pixel (0, 0) must be exact #C83264FF (200, 50, 100, 255)
    assert_eq!(&sheet.rgba_premultiplied[0..4], &[200, 50, 100, 255]);
    // Pixel (1, 0) must be transparent
    assert_eq!(&sheet.rgba_premultiplied[4..8], &[0, 0, 0, 0]);
    // Pixel (2, 1) at offset (1*4 + 2)*4 = 24
    assert_eq!(&sheet.rgba_premultiplied[24..28], &[200, 50, 100, 255]);
}

#[test]
fn builtin_manifests_have_valid_explicit_care_schemas() {
    for manifest in [
        CharacterManifest::builtin_catboy(),
        CharacterManifest::builtin_kitten(),
    ] {
        let id = &manifest.character.id;
        assert_eq!(
            manifest.character.schema_version,
            whiskers_core::CURRENT_CHARACTER_SCHEMA_VERSION,
            "{id} should declare schema_version = 1"
        );
        assert_eq!(manifest.character.category_id(), "cats");
        assert_eq!(manifest.character.display_category("pl"), "Kocie");
        assert_eq!(manifest.character.display_category("en"), "Cats");
        assert_eq!(manifest.character.voice_profile, VoiceProfile::Cat);
        let warnings = manifest.validate_care_schema();
        assert!(
            warnings.is_empty(),
            "{id} had schema validation warnings: {warnings:?}"
        );
        let schema = manifest.resolved_care_schema();
        assert_eq!(schema.needs.len(), 4);
        assert_eq!(schema.action_groups.len(), 3);
        assert_eq!(schema.actions.len(), 13);
        assert_eq!(schema.minigames.len(), 4);
        assert!(schema.minigames.iter().any(|m| matches!(m.config, whiskers_core::MinigameConfig::CupShuffle { .. })));
        assert!(schema.minigames.iter().any(|m| matches!(m.config, whiskers_core::MinigameConfig::MemoryMatch { .. })));
        assert!(schema.minigames.iter().any(|m| matches!(m.config, whiskers_core::MinigameConfig::SequenceRepeat { .. })));
        assert!(schema.minigames.iter().any(|m| matches!(m.config, whiskers_core::MinigameConfig::PetZone { .. })));
        assert!(schema.hooks.head_rub.is_some());
        assert!(schema.hooks.laser_pounce.is_some());
        assert!(schema.hooks.ball_bat.is_some());
        assert!(schema.hooks.pomodoro_work_complete.is_some());
    }
}

#[test]
fn loads_arch_character_pack_with_valid_schema_sprites_icons_and_sounds() {
    let arch_dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../assets/characters/arch");
    let loaded = LoadedCharacter::load_from_dir(&arch_dir)
        .expect("assets/characters/arch should load without errors");

    assert_eq!(loaded.manifest.character.id, "arch");
    assert_eq!(loaded.manifest.character.category_id(), "linux_distros");
    assert_eq!(
        loaded.manifest.character.display_category("pl"),
        "Dystrybucje Linuksa"
    );
    assert_eq!(
        loaded.manifest.character.display_category("en"),
        "Linux Distros"
    );
    assert_eq!(
        loaded.manifest.character.schema_version,
        whiskers_core::CURRENT_CHARACTER_SCHEMA_VERSION
    );

    let warnings = loaded.manifest.validate_care_schema();
    assert!(
        warnings.is_empty(),
        "arch character.toml had schema validation warnings: {warnings:?}"
    );

    let schema = loaded.manifest.resolved_care_schema();
    assert_eq!(schema.needs.len(), 4);
    assert_eq!(schema.action_groups.len(), 3);
    assert_eq!(schema.actions.len(), 10);
    assert_eq!(schema.minigames.len(), 4);
    assert!(schema.hooks.head_rub.is_some());
    assert!(schema.hooks.laser_pounce.is_some());
    assert!(schema.hooks.ball_bat.is_some());
    assert!(schema.hooks.in_box.is_some());
    assert!(schema.hooks.pomodoro_work_complete.is_some());

    // All declared animations must be rasterized cleanly with non-empty pixels.
    let default_skin = loaded
        .skins
        .iter()
        .find(|s| s.manifest.skin.id == loaded.manifest.character.default_skin)
        .expect("default skin should be loaded");
    for anim_name in [
        "idle",
        "walk",
        "run",
        "sit",
        "stretch",
        "dragged",
        "fall",
        "land",
        "petted",
        "eat",
        "sleep",
        "groom",
        "focus",
        "music",
        "mischief",
        "in_box",
        "perch",
        "updating",
        "reading_wiki",
    ] {
        let sheet = default_skin
            .sheets
            .get(anim_name)
            .unwrap_or_else(|| panic!("missing animation sheet: {anim_name}"));
        assert_eq!((sheet.frame_width, sheet.frame_height), (80, 80));
        assert!(
            sheet.rgba_premultiplied.chunks_exact(4).any(|px| px[3] > 0),
            "animation {anim_name} should contain visible pixels"
        );
    }

    // All custom SVG icons referenced by needs/actions must load and rasterize.
    for icon_rel in [
        "icons/pacman.svg",
        "icons/arch_wiki.svg",
        "icons/reflector.svg",
        "icons/paccache.svg",
        "icons/aur.svg",
        "icons/uptime.svg",
    ] {
        let icon = loaded
            .icons
            .get(icon_rel)
            .unwrap_or_else(|| panic!("missing custom icon: {icon_rel}"));
        assert_eq!((icon.width, icon.height), (DEFAULT_ICON_PX, DEFAULT_ICON_PX));
        assert!(icon.rgba_premultiplied.chunks_exact(4).any(|px| px[3] > 0));
    }

    // All declared sounds must exist on disk (including wildcard matches).
    for (sound_key, spec) in &loaded.manifest.sounds.entries {
        let mut matched = 0usize;
        for pattern in spec.patterns() {
            if let Some((prefix, suffix)) = pattern.split_once('*') {
                let rel_parent = std::path::Path::new(prefix)
                    .parent()
                    .unwrap_or_else(|| std::path::Path::new(""));
                let file_prefix = std::path::Path::new(prefix)
                    .file_name()
                    .and_then(|s| s.to_str())
                    .unwrap_or("");
                let dir = arch_dir.join(rel_parent);
                if let Ok(entries) = std::fs::read_dir(&dir) {
                    for entry in entries.flatten() {
                        if let Some(name) = entry.file_name().to_str()
                            && name.starts_with(file_prefix)
                            && name.ends_with(suffix)
                        {
                            matched += 1;
                        }
                    }
                }
            } else if arch_dir.join(pattern).is_file() {
                matched += 1;
            }
        }
        assert!(
            matched > 0,
            "declared sound '{sound_key}' matched 0 files on disk"
        );
    }

    // All declared wardrobe outfits, accessories, anchors, and colors must load cleanly.
    assert!(!loaded.manifest.wardrobe.is_empty());
    assert_eq!(loaded.manifest.wardrobe.outfits.len(), 7);
    assert_eq!(loaded.manifest.wardrobe.accessories.len(), 9);
    assert_eq!(loaded.manifest.wardrobe.colors.len(), 7);
    for anchor_name in ["peak", "ear", "head", "neck"] {
        assert!(
            loaded.manifest.wardrobe.anchors.contains_key(anchor_name),
            "arch missing wardrobe anchor '{anchor_name}'"
        );
    }
    for outfit in &loaded.manifest.wardrobe.outfits {
        if outfit.dir.is_some() {
            let sheets = loaded.wardrobe.outfits.get(&outfit.id).unwrap_or_else(|| {
                panic!("arch outfit '{}' declared dir but failed to load", outfit.id)
            });
            for anim_name in [
                "idle",
                "walk",
                "run",
                "sit",
                "stretch",
                "dragged",
                "fall",
                "land",
                "petted",
                "eat",
                "sleep",
                "groom",
                "focus",
                "mischief",
                "perch",
                "updating",
                "reading_wiki",
            ] {
                let sheet = sheets.get(anim_name).unwrap_or_else(|| {
                    panic!(
                        "arch outfit '{}' missing animation sheet '{anim_name}'",
                        outfit.id
                    )
                });
                assert_eq!((sheet.frame_width, sheet.frame_height), (80, 80));
                assert!(
                    sheet.rgba_premultiplied.chunks_exact(4).any(|px| px[3] > 0),
                    "arch outfit '{}' animation '{anim_name}' should contain visible pixels",
                    outfit.id
                );
            }
        }
    }
    for acc in &loaded.manifest.wardrobe.accessories {
        if acc.sprite.is_some() {
            let sheet = loaded.wardrobe.accessories.get(&acc.id).unwrap_or_else(|| {
                panic!(
                    "arch accessory '{}' declared sprite but failed to load",
                    acc.id
                )
            });
            assert_eq!((sheet.frame_width, sheet.frame_height), (80, 80));
            assert!(
                sheet.rgba_premultiplied.chunks_exact(4).any(|px| px[3] > 0),
                "arch accessory '{}' should contain visible pixels",
                acc.id
            );
            if let Some(anchor) = &acc.anchor {
                assert!(
                    loaded.manifest.wardrobe.anchors.contains_key(anchor),
                    "arch accessory '{}' references unknown anchor '{anchor}'",
                    acc.id
                );
            }
        }
    }
    let color_warnings = loaded.manifest.wardrobe.validate_colors();
    assert!(
        color_warnings.is_empty(),
        "arch wardrobe color validation warnings: {color_warnings:?}"
    );
    for color in &loaded.manifest.wardrobe.colors {
        if color.id != "default" {
            let resolved = resolve_color_variant_pairs(
                &loaded.manifest.wardrobe,
                &default_skin.manifest,
                false,
                color,
            );
            assert!(
                !resolved.is_empty(),
                "arch color '{}' should resolve remap entries",
                color.id
            );
        }
    }
}

#[test]
fn loads_gentoo_character_pack_with_valid_schema_sprites_icons_and_sounds() {
    let gentoo_dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../assets/characters/gentoo");
    let loaded = LoadedCharacter::load_from_dir(&gentoo_dir)
        .expect("assets/characters/gentoo should load without errors");

    assert_eq!(loaded.manifest.character.id, "gentoo");
    assert_eq!(loaded.manifest.character.category_id(), "linux_distros");
    assert_eq!(
        loaded.manifest.character.display_category("pl"),
        "Dystrybucje Linuksa"
    );
    assert_eq!(
        loaded.manifest.character.display_category("en"),
        "Linux Distros"
    );
    assert_eq!(
        loaded.manifest.character.schema_version,
        whiskers_core::CURRENT_CHARACTER_SCHEMA_VERSION
    );

    let warnings = loaded.manifest.validate_care_schema();
    assert!(
        warnings.is_empty(),
        "gentoo character.toml had schema validation warnings: {warnings:?}"
    );

    let schema = loaded.manifest.resolved_care_schema();
    assert_eq!(schema.needs.len(), 4);
    assert_eq!(schema.action_groups.len(), 3);
    assert_eq!(schema.actions.len(), 10);
    assert_eq!(schema.minigames.len(), 4);
    assert!(schema.hooks.head_rub.is_some());
    assert!(schema.hooks.laser_pounce.is_some());
    assert!(schema.hooks.ball_bat.is_some());
    assert!(schema.hooks.in_box.is_some());
    assert!(schema.hooks.pomodoro_work_complete.is_some());

    let default_skin = loaded
        .skins
        .iter()
        .find(|s| s.manifest.skin.id == loaded.manifest.character.default_skin)
        .expect("default skin should be loaded");
    for anim_name in [
        "idle",
        "walk",
        "run",
        "sit",
        "stretch",
        "dragged",
        "fall",
        "land",
        "petted",
        "eat",
        "sleep",
        "groom",
        "focus",
        "music",
        "mischief",
        "in_box",
        "perch",
        "compiling",
        "cooling",
    ] {
        let sheet = default_skin
            .sheets
            .get(anim_name)
            .unwrap_or_else(|| panic!("missing animation sheet: {anim_name}"));
        assert_eq!((sheet.frame_width, sheet.frame_height), (80, 80));
        assert!(
            sheet.rgba_premultiplied.chunks_exact(4).any(|px| px[3] > 0),
            "animation {anim_name} should contain visible pixels"
        );
    }

    for icon_rel in [
        "icons/portage.svg",
        "icons/use_flags.svg",
        "icons/thermals.svg",
        "icons/handbook.svg",
        "icons/cflags.svg",
        "icons/depclean.svg",
    ] {
        let icon = loaded
            .icons
            .get(icon_rel)
            .unwrap_or_else(|| panic!("missing custom icon: {icon_rel}"));
        assert_eq!((icon.width, icon.height), (DEFAULT_ICON_PX, DEFAULT_ICON_PX));
        assert!(icon.rgba_premultiplied.chunks_exact(4).any(|px| px[3] > 0));
    }

    for (sound_key, spec) in &loaded.manifest.sounds.entries {
        let mut matched = 0usize;
        for pattern in spec.patterns() {
            if let Some((prefix, suffix)) = pattern.split_once('*') {
                let rel_parent = std::path::Path::new(prefix)
                    .parent()
                    .unwrap_or_else(|| std::path::Path::new(""));
                let file_prefix = std::path::Path::new(prefix)
                    .file_name()
                    .and_then(|s| s.to_str())
                    .unwrap_or("");
                let dir = gentoo_dir.join(rel_parent);
                if let Ok(entries) = std::fs::read_dir(&dir) {
                    for entry in entries.flatten() {
                        if let Some(name) = entry.file_name().to_str()
                            && name.starts_with(file_prefix)
                            && name.ends_with(suffix)
                        {
                            matched += 1;
                        }
                    }
                }
            } else if gentoo_dir.join(pattern).is_file() {
                matched += 1;
            }
        }
        assert!(
            matched > 0,
            "declared sound '{sound_key}' matched 0 files on disk"
        );
    }

    // All declared wardrobe outfits, accessories, anchors, and colors must load cleanly.
    assert!(!loaded.manifest.wardrobe.is_empty());
    assert_eq!(loaded.manifest.wardrobe.outfits.len(), 7);
    assert_eq!(loaded.manifest.wardrobe.accessories.len(), 9);
    assert_eq!(loaded.manifest.wardrobe.colors.len(), 7);
    for anchor_name in ["crown", "ear", "head", "neck"] {
        assert!(
            loaded.manifest.wardrobe.anchors.contains_key(anchor_name),
            "gentoo missing wardrobe anchor '{anchor_name}'"
        );
    }
    for outfit in &loaded.manifest.wardrobe.outfits {
        if outfit.dir.is_some() {
            let sheets = loaded.wardrobe.outfits.get(&outfit.id).unwrap_or_else(|| {
                panic!(
                    "gentoo outfit '{}' declared dir but failed to load",
                    outfit.id
                )
            });
            for anim_name in [
                "idle",
                "walk",
                "run",
                "sit",
                "stretch",
                "dragged",
                "fall",
                "land",
                "petted",
                "eat",
                "sleep",
                "groom",
                "focus",
                "mischief",
                "perch",
                "compiling",
                "cooling",
            ] {
                let sheet = sheets.get(anim_name).unwrap_or_else(|| {
                    panic!(
                        "gentoo outfit '{}' missing animation sheet '{anim_name}'",
                        outfit.id
                    )
                });
                assert_eq!((sheet.frame_width, sheet.frame_height), (80, 80));
                assert!(
                    sheet.rgba_premultiplied.chunks_exact(4).any(|px| px[3] > 0),
                    "gentoo outfit '{}' animation '{anim_name}' should contain visible pixels",
                    outfit.id
                );
            }
        }
    }
    for acc in &loaded.manifest.wardrobe.accessories {
        if acc.sprite.is_some() {
            let sheet = loaded.wardrobe.accessories.get(&acc.id).unwrap_or_else(|| {
                panic!(
                    "gentoo accessory '{}' declared sprite but failed to load",
                    acc.id
                )
            });
            assert_eq!((sheet.frame_width, sheet.frame_height), (80, 80));
            assert!(
                sheet.rgba_premultiplied.chunks_exact(4).any(|px| px[3] > 0),
                "gentoo accessory '{}' should contain visible pixels",
                acc.id
            );
            if let Some(anchor) = &acc.anchor {
                assert!(
                    loaded.manifest.wardrobe.anchors.contains_key(anchor),
                    "gentoo accessory '{}' references unknown anchor '{anchor}'",
                    acc.id
                );
            }
        }
    }
    let color_warnings = loaded.manifest.wardrobe.validate_colors();
    assert!(
        color_warnings.is_empty(),
        "gentoo wardrobe color validation warnings: {color_warnings:?}"
    );
    for color in &loaded.manifest.wardrobe.colors {
        if color.id != "default" {
            let resolved = resolve_color_variant_pairs(
                &loaded.manifest.wardrobe,
                &default_skin.manifest,
                false,
                color,
            );
            assert!(
                !resolved.is_empty(),
                "gentoo color '{}' should resolve remap entries",
                color.id
            );
        }
    }
}

#[test]
fn loads_fedora_character_pack_with_valid_schema_sprites_icons_and_sounds() {
    let fedora_dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../assets/characters/fedora");
    let loaded = LoadedCharacter::load_from_dir(&fedora_dir)
        .expect("assets/characters/fedora should load without errors");

    assert_eq!(loaded.manifest.character.id, "fedora");
    assert_eq!(loaded.manifest.character.category_id(), "linux_distros");
    assert_eq!(
        loaded.manifest.character.display_category("pl"),
        "Dystrybucje Linuksa"
    );
    assert_eq!(
        loaded.manifest.character.display_category("en"),
        "Linux Distros"
    );
    assert_eq!(
        loaded.manifest.character.schema_version,
        whiskers_core::CURRENT_CHARACTER_SCHEMA_VERSION
    );

    let warnings = loaded.manifest.validate_care_schema();
    assert!(
        warnings.is_empty(),
        "fedora character.toml had schema validation warnings: {warnings:?}"
    );

    let schema = loaded.manifest.resolved_care_schema();
    assert_eq!(schema.needs.len(), 4);
    assert_eq!(schema.action_groups.len(), 3);
    assert_eq!(schema.actions.len(), 10);
    assert_eq!(schema.minigames.len(), 4);
    assert!(schema.hooks.head_rub.is_some());
    assert!(schema.hooks.laser_pounce.is_some());
    assert!(schema.hooks.ball_bat.is_some());
    assert!(schema.hooks.in_box.is_some());
    assert!(schema.hooks.pomodoro_work_complete.is_some());

    let default_skin = loaded
        .skins
        .iter()
        .find(|s| s.manifest.skin.id == loaded.manifest.character.default_skin)
        .expect("default skin should be loaded");
    for anim_name in [
        "idle",
        "walk",
        "run",
        "sit",
        "stretch",
        "dragged",
        "fall",
        "land",
        "petted",
        "eat",
        "sleep",
        "groom",
        "focus",
        "music",
        "mischief",
        "in_box",
        "perch",
        "updating",
        "shielding",
    ] {
        let sheet = default_skin
            .sheets
            .get(anim_name)
            .unwrap_or_else(|| panic!("missing animation sheet: {anim_name}"));
        assert_eq!((sheet.frame_width, sheet.frame_height), (80, 80));
        assert!(
            sheet.rgba_premultiplied.chunks_exact(4).any(|px| px[3] > 0),
            "animation {anim_name} should contain visible pixels"
        );
    }

    for icon_rel in [
        "icons/dnf.svg",
        "icons/selinux.svg",
        "icons/flatpak.svg",
        "icons/fedora_docs.svg",
        "icons/rpm_clean.svg",
        "icons/policy.svg",
    ] {
        let icon = loaded
            .icons
            .get(icon_rel)
            .unwrap_or_else(|| panic!("missing custom icon: {icon_rel}"));
        assert_eq!((icon.width, icon.height), (DEFAULT_ICON_PX, DEFAULT_ICON_PX));
        assert!(icon.rgba_premultiplied.chunks_exact(4).any(|px| px[3] > 0));
    }

    for (sound_key, spec) in &loaded.manifest.sounds.entries {
        let mut matched = 0usize;
        for pattern in spec.patterns() {
            if let Some((prefix, suffix)) = pattern.split_once('*') {
                let rel_parent = std::path::Path::new(prefix)
                    .parent()
                    .unwrap_or_else(|| std::path::Path::new(""));
                let file_prefix = std::path::Path::new(prefix)
                    .file_name()
                    .and_then(|s| s.to_str())
                    .unwrap_or("");
                let dir = fedora_dir.join(rel_parent);
                if let Ok(entries) = std::fs::read_dir(&dir) {
                    for entry in entries.flatten() {
                        if let Some(name) = entry.file_name().to_str()
                            && name.starts_with(file_prefix)
                            && name.ends_with(suffix)
                        {
                            matched += 1;
                        }
                    }
                }
            } else if fedora_dir.join(pattern).is_file() {
                matched += 1;
            }
        }
        assert!(
            matched > 0,
            "declared sound '{sound_key}' matched 0 files on disk"
        );
    }

    // All declared wardrobe outfits, accessories, anchors, and colors must load cleanly.
    assert!(!loaded.manifest.wardrobe.is_empty());
    assert_eq!(loaded.manifest.wardrobe.outfits.len(), 7);
    assert_eq!(loaded.manifest.wardrobe.accessories.len(), 9);
    assert_eq!(loaded.manifest.wardrobe.colors.len(), 7);
    for anchor_name in ["crown", "ear", "head", "neck"] {
        assert!(
            loaded.manifest.wardrobe.anchors.contains_key(anchor_name),
            "fedora missing wardrobe anchor '{anchor_name}'"
        );
    }
    for outfit in &loaded.manifest.wardrobe.outfits {
        if outfit.dir.is_some() {
            let sheets = loaded.wardrobe.outfits.get(&outfit.id).unwrap_or_else(|| {
                panic!(
                    "fedora outfit '{}' declared dir but failed to load",
                    outfit.id
                )
            });
            for anim_name in [
                "idle",
                "walk",
                "run",
                "sit",
                "stretch",
                "dragged",
                "fall",
                "land",
                "petted",
                "eat",
                "sleep",
                "groom",
                "focus",
                "mischief",
                "perch",
                "updating",
                "shielding",
            ] {
                let sheet = sheets.get(anim_name).unwrap_or_else(|| {
                    panic!(
                        "fedora outfit '{}' missing animation sheet '{anim_name}'",
                        outfit.id
                    )
                });
                assert_eq!((sheet.frame_width, sheet.frame_height), (80, 80));
                assert!(
                    sheet.rgba_premultiplied.chunks_exact(4).any(|px| px[3] > 0),
                    "fedora outfit '{}' animation '{anim_name}' should contain visible pixels",
                    outfit.id
                );
            }
        }
    }
    for acc in &loaded.manifest.wardrobe.accessories {
        if acc.sprite.is_some() {
            let sheet = loaded.wardrobe.accessories.get(&acc.id).unwrap_or_else(|| {
                panic!(
                    "fedora accessory '{}' declared sprite but failed to load",
                    acc.id
                )
            });
            assert_eq!((sheet.frame_width, sheet.frame_height), (80, 80));
            assert!(
                sheet.rgba_premultiplied.chunks_exact(4).any(|px| px[3] > 0),
                "fedora accessory '{}' should contain visible pixels",
                acc.id
            );
            if let Some(anchor) = &acc.anchor {
                assert!(
                    loaded.manifest.wardrobe.anchors.contains_key(anchor),
                    "fedora accessory '{}' references unknown anchor '{anchor}'",
                    acc.id
                );
            }
        }
    }
    let color_warnings = loaded.manifest.wardrobe.validate_colors();
    assert!(
        color_warnings.is_empty(),
        "fedora wardrobe color validation warnings: {color_warnings:?}"
    );
    for color in &loaded.manifest.wardrobe.colors {
        if color.id != "default" {
            let resolved = resolve_color_variant_pairs(
                &loaded.manifest.wardrobe,
                &default_skin.manifest,
                false,
                color,
            );
            assert!(
                !resolved.is_empty(),
                "fedora color '{}' should resolve remap entries",
                color.id
            );
        }
    }
}

#[test]
fn loads_debian_character_pack_with_valid_schema_sprites_icons_and_sounds() {
    let debian_dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../assets/characters/debian");
    let loaded = LoadedCharacter::load_from_dir(&debian_dir)
        .expect("assets/characters/debian should load without errors");

    assert_eq!(loaded.manifest.character.id, "debian");
    assert_eq!(loaded.manifest.character.category_id(), "linux_distros");
    assert_eq!(
        loaded.manifest.character.display_category("pl"),
        "Dystrybucje Linuksa"
    );
    assert_eq!(
        loaded.manifest.character.display_category("en"),
        "Linux Distros"
    );
    assert_eq!(
        loaded.manifest.character.schema_version,
        whiskers_core::CURRENT_CHARACTER_SCHEMA_VERSION
    );

    let warnings = loaded.manifest.validate_care_schema();
    assert!(
        warnings.is_empty(),
        "debian character.toml had schema validation warnings: {warnings:?}"
    );

    let schema = loaded.manifest.resolved_care_schema();
    assert_eq!(schema.needs.len(), 4);
    assert_eq!(schema.action_groups.len(), 3);
    assert_eq!(schema.actions.len(), 10);
    assert_eq!(schema.minigames.len(), 4);
    assert!(schema.hooks.head_rub.is_some());
    assert!(schema.hooks.laser_pounce.is_some());
    assert!(schema.hooks.ball_bat.is_some());
    assert!(schema.hooks.in_box.is_some());
    assert!(schema.hooks.pomodoro_work_complete.is_some());

    let default_skin = loaded
        .skins
        .iter()
        .find(|s| s.manifest.skin.id == loaded.manifest.character.default_skin)
        .expect("default skin should be loaded");
    for anim_name in [
        "idle",
        "walk",
        "run",
        "sit",
        "stretch",
        "dragged",
        "fall",
        "land",
        "petted",
        "eat",
        "sleep",
        "groom",
        "focus",
        "music",
        "mischief",
        "in_box",
        "perch",
        "updating",
        "stabilizing",
    ] {
        let sheet = default_skin
            .sheets
            .get(anim_name)
            .unwrap_or_else(|| panic!("missing animation sheet: {anim_name}"));
        assert_eq!((sheet.frame_width, sheet.frame_height), (80, 80));
        assert!(
            sheet.rgba_premultiplied.chunks_exact(4).any(|px| px[3] > 0),
            "animation {anim_name} should contain visible pixels"
        );
    }

    for icon_rel in [
        "icons/apt.svg",
        "icons/stable.svg",
        "icons/dfsg.svg",
        "icons/handbook.svg",
        "icons/backports.svg",
        "icons/lts_zen.svg",
    ] {
        let icon = loaded
            .icons
            .get(icon_rel)
            .unwrap_or_else(|| panic!("missing custom icon: {icon_rel}"));
        assert_eq!((icon.width, icon.height), (DEFAULT_ICON_PX, DEFAULT_ICON_PX));
        assert!(icon.rgba_premultiplied.chunks_exact(4).any(|px| px[3] > 0));
    }

    for (sound_key, spec) in &loaded.manifest.sounds.entries {
        let mut matched = 0usize;
        for pattern in spec.patterns() {
            if let Some((prefix, suffix)) = pattern.split_once('*') {
                let rel_parent = std::path::Path::new(prefix)
                    .parent()
                    .unwrap_or_else(|| std::path::Path::new(""));
                let file_prefix = std::path::Path::new(prefix)
                    .file_name()
                    .and_then(|s| s.to_str())
                    .unwrap_or("");
                let dir = debian_dir.join(rel_parent);
                if let Ok(entries) = std::fs::read_dir(&dir) {
                    for entry in entries.flatten() {
                        if let Some(name) = entry.file_name().to_str()
                            && name.starts_with(file_prefix)
                            && name.ends_with(suffix)
                        {
                            matched += 1;
                        }
                    }
                }
            } else if debian_dir.join(pattern).is_file() {
                matched += 1;
            }
        }
        assert!(
            matched > 0,
            "declared sound '{sound_key}' matched 0 files on disk"
        );
    }

    // All declared wardrobe outfits, accessories, anchors, and colors must load cleanly.
    assert!(!loaded.manifest.wardrobe.is_empty());
    assert_eq!(loaded.manifest.wardrobe.outfits.len(), 7);
    assert_eq!(loaded.manifest.wardrobe.accessories.len(), 9);
    assert_eq!(loaded.manifest.wardrobe.colors.len(), 7);
    for anchor_name in ["crown", "ear", "head", "neck"] {
        assert!(
            loaded.manifest.wardrobe.anchors.contains_key(anchor_name),
            "debian missing wardrobe anchor '{anchor_name}'"
        );
    }
    for outfit in &loaded.manifest.wardrobe.outfits {
        if outfit.dir.is_some() {
            let sheets = loaded.wardrobe.outfits.get(&outfit.id).unwrap_or_else(|| {
                panic!(
                    "debian outfit '{}' declared dir but failed to load",
                    outfit.id
                )
            });
            for anim_name in [
                "idle",
                "walk",
                "run",
                "sit",
                "stretch",
                "dragged",
                "fall",
                "land",
                "petted",
                "eat",
                "sleep",
                "groom",
                "focus",
                "mischief",
                "perch",
                "updating",
                "stabilizing",
            ] {
                let sheet = sheets.get(anim_name).unwrap_or_else(|| {
                    panic!(
                        "debian outfit '{}' missing animation sheet '{anim_name}'",
                        outfit.id
                    )
                });
                assert_eq!((sheet.frame_width, sheet.frame_height), (80, 80));
                assert!(
                    sheet.rgba_premultiplied.chunks_exact(4).any(|px| px[3] > 0),
                    "debian outfit '{}' animation '{anim_name}' should contain visible pixels",
                    outfit.id
                );
            }
        }
    }
    for acc in &loaded.manifest.wardrobe.accessories {
        if acc.sprite.is_some() {
            let sheet = loaded.wardrobe.accessories.get(&acc.id).unwrap_or_else(|| {
                panic!(
                    "debian accessory '{}' declared sprite but failed to load",
                    acc.id
                )
            });
            assert_eq!((sheet.frame_width, sheet.frame_height), (80, 80));
            assert!(
                sheet.rgba_premultiplied.chunks_exact(4).any(|px| px[3] > 0),
                "debian accessory '{}' should contain visible pixels",
                acc.id
            );
            if let Some(anchor) = &acc.anchor {
                assert!(
                    loaded.manifest.wardrobe.anchors.contains_key(anchor),
                    "debian accessory '{}' references unknown anchor '{anchor}'",
                    acc.id
                );
            }
        }
    }
    let color_warnings = loaded.manifest.wardrobe.validate_colors();
    assert!(
        color_warnings.is_empty(),
        "debian wardrobe color validation warnings: {color_warnings:?}"
    );
    for color in &loaded.manifest.wardrobe.colors {
        if color.id != "default" {
            let resolved = resolve_color_variant_pairs(
                &loaded.manifest.wardrobe,
                &default_skin.manifest,
                false,
                color,
            );
            assert!(
                !resolved.is_empty(),
                "debian color '{}' should resolve remap entries",
                color.id
            );
        }
    }
}

#[test]
fn loads_mint_character_pack_with_valid_schema_sprites_icons_and_sounds() {
    let mint_dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../assets/characters/mint");
    let loaded = LoadedCharacter::load_from_dir(&mint_dir)
        .expect("assets/characters/mint should load without errors");

    assert_eq!(loaded.manifest.character.id, "mint");
    assert_eq!(loaded.manifest.character.category_id(), "linux_distros");
    assert_eq!(
        loaded.manifest.character.display_category("pl"),
        "Dystrybucje Linuksa"
    );
    assert_eq!(
        loaded.manifest.character.display_category("en"),
        "Linux Distros"
    );
    assert_eq!(
        loaded.manifest.character.schema_version,
        whiskers_core::CURRENT_CHARACTER_SCHEMA_VERSION
    );

    let warnings = loaded.manifest.validate_care_schema();
    assert!(
        warnings.is_empty(),
        "mint character.toml had schema validation warnings: {warnings:?}"
    );

    let schema = loaded.manifest.resolved_care_schema();
    assert_eq!(schema.needs.len(), 4);
    assert_eq!(schema.action_groups.len(), 3);
    assert_eq!(schema.actions.len(), 10);
    assert_eq!(schema.minigames.len(), 4);
    assert!(schema.hooks.head_rub.is_some());
    assert!(schema.hooks.laser_pounce.is_some());
    assert!(schema.hooks.ball_bat.is_some());
    assert!(schema.hooks.in_box.is_some());
    assert!(schema.hooks.pomodoro_work_complete.is_some());

    let default_skin = loaded
        .skins
        .iter()
        .find(|s| s.manifest.skin.id == loaded.manifest.character.default_skin)
        .expect("default skin should be loaded");
    for anim_name in [
        "idle",
        "walk",
        "run",
        "sit",
        "stretch",
        "dragged",
        "fall",
        "land",
        "petted",
        "eat",
        "sleep",
        "groom",
        "focus",
        "music",
        "mischief",
        "in_box",
        "perch",
        "updating",
        "brewing",
    ] {
        let sheet = default_skin
            .sheets
            .get(anim_name)
            .unwrap_or_else(|| panic!("missing animation sheet: {anim_name}"));
        assert_eq!((sheet.frame_width, sheet.frame_height), (80, 80));
        assert!(
            sheet.rgba_premultiplied.chunks_exact(4).any(|px| px[3] > 0),
            "animation {anim_name} should contain visible pixels"
        );
    }

    for icon_rel in [
        "icons/mintupdate.svg",
        "icons/timeshift.svg",
        "icons/cinnamon.svg",
        "icons/mint_leaf.svg",
        "icons/flatpak.svg",
        "icons/tea_zen.svg",
    ] {
        let icon = loaded
            .icons
            .get(icon_rel)
            .unwrap_or_else(|| panic!("missing custom icon: {icon_rel}"));
        assert_eq!((icon.width, icon.height), (DEFAULT_ICON_PX, DEFAULT_ICON_PX));
        assert!(icon.rgba_premultiplied.chunks_exact(4).any(|px| px[3] > 0));
    }

    for (sound_key, spec) in &loaded.manifest.sounds.entries {
        let mut matched = 0usize;
        for pattern in spec.patterns() {
            if let Some((prefix, suffix)) = pattern.split_once('*') {
                let rel_parent = std::path::Path::new(prefix)
                    .parent()
                    .unwrap_or_else(|| std::path::Path::new(""));
                let file_prefix = std::path::Path::new(prefix)
                    .file_name()
                    .and_then(|s| s.to_str())
                    .unwrap_or("");
                let dir = mint_dir.join(rel_parent);
                if let Ok(entries) = std::fs::read_dir(&dir) {
                    for entry in entries.flatten() {
                        if let Some(name) = entry.file_name().to_str()
                            && name.starts_with(file_prefix)
                            && name.ends_with(suffix)
                        {
                            matched += 1;
                        }
                    }
                }
            } else if mint_dir.join(pattern).is_file() {
                matched += 1;
            }
        }
        assert!(
            matched > 0,
            "declared sound '{sound_key}' matched 0 files on disk"
        );
    }

    // All declared wardrobe outfits, accessories, anchors, and colors must load cleanly.
    assert!(!loaded.manifest.wardrobe.is_empty());
    assert_eq!(loaded.manifest.wardrobe.outfits.len(), 7);
    assert_eq!(loaded.manifest.wardrobe.accessories.len(), 9);
    assert_eq!(loaded.manifest.wardrobe.colors.len(), 7);
    for anchor_name in ["crown", "ear", "head", "neck"] {
        assert!(
            loaded.manifest.wardrobe.anchors.contains_key(anchor_name),
            "mint missing wardrobe anchor '{anchor_name}'"
        );
    }
    for outfit in &loaded.manifest.wardrobe.outfits {
        if outfit.dir.is_some() {
            let sheets = loaded.wardrobe.outfits.get(&outfit.id).unwrap_or_else(|| {
                panic!(
                    "mint outfit '{}' declared dir but failed to load",
                    outfit.id
                )
            });
            for anim_name in [
                "idle",
                "walk",
                "run",
                "sit",
                "stretch",
                "dragged",
                "fall",
                "land",
                "petted",
                "eat",
                "sleep",
                "groom",
                "focus",
                "mischief",
                "perch",
                "updating",
                "brewing",
            ] {
                let sheet = sheets.get(anim_name).unwrap_or_else(|| {
                    panic!(
                        "mint outfit '{}' missing animation sheet '{anim_name}'",
                        outfit.id
                    )
                });
                assert_eq!((sheet.frame_width, sheet.frame_height), (80, 80));
                assert!(
                    sheet.rgba_premultiplied.chunks_exact(4).any(|px| px[3] > 0),
                    "mint outfit '{}' animation '{anim_name}' should contain visible pixels",
                    outfit.id
                );
            }
        }
    }
    for acc in &loaded.manifest.wardrobe.accessories {
        if acc.sprite.is_some() {
            let sheet = loaded.wardrobe.accessories.get(&acc.id).unwrap_or_else(|| {
                panic!(
                    "mint accessory '{}' declared sprite but failed to load",
                    acc.id
                )
            });
            assert_eq!((sheet.frame_width, sheet.frame_height), (80, 80));
            assert!(
                sheet.rgba_premultiplied.chunks_exact(4).any(|px| px[3] > 0),
                "mint accessory '{}' should contain visible pixels",
                acc.id
            );
            if let Some(anchor) = &acc.anchor {
                assert!(
                    loaded.manifest.wardrobe.anchors.contains_key(anchor),
                    "mint accessory '{}' references unknown anchor '{anchor}'",
                    acc.id
                );
            }
        }
    }
    let color_warnings = loaded.manifest.wardrobe.validate_colors();
    assert!(
        color_warnings.is_empty(),
        "mint wardrobe color validation warnings: {color_warnings:?}"
    );
    for color in &loaded.manifest.wardrobe.colors {
        if color.id != "default" {
            let resolved = resolve_color_variant_pairs(
                &loaded.manifest.wardrobe,
                &default_skin.manifest,
                false,
                color,
            );
            assert!(
                !resolved.is_empty(),
                "mint color '{}' should resolve remap entries",
                color.id
            );
        }
    }
}

#[test]
fn all_bundled_characters_and_wardrobes_have_translations_for_all_languages() {
    let repo_chars = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../assets/characters");
    let langs = ["en", "de", "es", "fr", "it", "ja", "pl", "ru", "zh_CN"];

    for char_id in ["catboy", "kitten", "arch", "gentoo", "fedora", "debian", "mint"] {
        let loaded = LoadedCharacter::load_from_dir(&repo_chars.join(char_id))
            .unwrap_or_else(|e| panic!("failed to load {char_id}: {e}"));

        // Wardrobe items should resolve cleanly for every bundled language.
        for item in loaded.manifest.wardrobe.shop_catalog() {
            for code in langs {
                let lang = whiskers_core::Language::from_code(code).unwrap();
                let label = item.display_name(lang);
                assert!(
                    !label.is_empty(),
                    "{char_id} item '{}' empty for {code}",
                    item.id
                );
                assert!(
                    item.name.has_language(code),
                    "{char_id} item '{}' missing translation for {code}",
                    item.id
                );
            }
        }

        // Skins should resolve non-empty localized names for every bundled language.
        for skin in &loaded.skins {
            for code in langs {
                assert!(
                    !skin.manifest.skin.display_name(code).is_empty(),
                    "{char_id} skin '{}' empty for {code}",
                    skin.manifest.skin.id
                );
                assert!(
                    skin.manifest.skin.name.has_language(code),
                    "{char_id} skin '{}' missing translation for {code}",
                    skin.manifest.skin.id
                );
            }
        }
    }

    // Spot-check localized character name for Kitten across languages.
    let kitten = LoadedCharacter::load_from_dir(&repo_chars.join("kitten")).unwrap();
    assert_eq!(kitten.manifest.character.display_name("de"), "Kätzchen");
    assert_eq!(kitten.manifest.character.display_name("ja"), "子猫");
    assert_eq!(kitten.manifest.character.display_name("ru"), "Котёнок");
    assert_eq!(kitten.manifest.character.display_name("zh_CN"), "小猫");
}

#[test]
fn bundled_color_groups_validate_and_resolve_across_skins_and_replace_outfits() {
    let repo_chars = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../assets/characters");

    for char_id in ["catboy", "kitten", "arch", "gentoo", "fedora", "debian", "mint"] {
        let loaded = LoadedCharacter::load_from_dir(&repo_chars.join(char_id))
            .unwrap_or_else(|e| panic!("failed to load {char_id}: {e}"));
        let warnings = loaded.manifest.wardrobe.validate_colors();
        assert!(
            warnings.is_empty(),
            "{char_id} had wardrobe color validation warnings: {warnings:?}"
        );
        for skin in &loaded.skins {
            for color in &loaded.manifest.wardrobe.colors {
                if color.id == "default" {
                    continue;
                }
                let table = build_palette_remap(
                    &loaded.manifest,
                    &skin.manifest,
                    false,
                    &color.id,
                );
                assert!(
                    table.iter().any(|e| e.from_color_variant),
                    "{char_id}/{} color '{}' produced no color_variant entries",
                    skin.manifest.skin.id,
                    color.id
                );
            }
        }
    }

    // Verify Catboy Sakura chains through `[outfit_remap]` automatically without duplicating hexes.
    let catboy = LoadedCharacter::builtin_catboy();
    let sakura = catboy.resolve_skin("sakura").expect("sakura skin");

    let direct = build_palette_remap(&catboy.manifest, &sakura.manifest, false, "midnight");
    assert!(
        direct.iter().any(|e| {
            e.from == [0xFF, 0xE2, 0xEC]
                && e.final_to == [0x56, 0x68, 0xAC]
                && e.from_color_variant
        }),
        "sakura direct hair highlight should map #FFE2EC -> #5668AC"
    );
    assert!(
        direct.iter().any(|e| {
            e.from == [0x5C, 0xC4, 0xA4]
                && e.final_to == [0xF4, 0xC4, 0x52]
                && e.from_color_variant
        }),
        "sakura direct eye iris should map #5CC4A4 -> #F4C452"
    );

    let replace = build_palette_remap(&catboy.manifest, &sakura.manifest, true, "midnight");
    assert!(
        replace.iter().any(|e| {
            e.from == [0xF3, 0xEE, 0xFC]
                && e.skin_mapped == [0xFF, 0xE2, 0xEC]
                && e.final_to == [0x56, 0x68, 0xAC]
                && e.from_color_variant
        }),
        "sakura replace-outfit hair highlight should preserve skin_mapped=#FFE2EC and final_to=#5668AC"
    );
    assert!(
        replace.iter().any(|e| {
            e.from == [0x55, 0x44, 0x72]
                && e.skin_mapped == [0x7B, 0x44, 0x5C]
                && e.final_to == [0x7B, 0x44, 0x5C]
                && !e.from_color_variant
        }),
        "sakura replace-outfit non-hair outline should remain from_color_variant=false"
    );
}

#[test]
fn skin_color_groups_override_raw_remap_and_validation_checks() {
    let char_toml = r##"
[character]
id = "sample"
name = "Sample"
schema_version = 1

[wardrobe.color_groups]
body = ["#111111", "#222222"]
badge = ["#333333", "#444444"]

[[wardrobe.colors]]
id = "mint"
name = "Mint"
price = 100
[wardrobe.colors.palette]
body = ["#010203", "#040506"]
badge = "#0A0B0C"
[wardrobe.colors.remap]
"#555555" = "#0D0E0F"
"##;
    let manifest = CharacterManifest::from_toml_str(char_toml).expect("parse sample character");
    assert!(manifest.wardrobe.validate_colors().is_empty());

    let skin_toml = r##"
[skin]
id = "alt"
name = "Alt"

[color_groups]
body = ["#AAAAAA", "#BBBBBB"]
"##;
    let skin = SkinManifest::from_toml_str(skin_toml).expect("parse sample skin");
    let table = build_palette_remap(&manifest, &skin, false, "mint");
    assert!(table.iter().any(|e| e.from == [0xAA, 0xAA, 0xAA] && e.final_to == [0x01, 0x02, 0x03]));
    assert!(table.iter().any(|e| e.from == [0xBB, 0xBB, 0xBB] && e.final_to == [0x04, 0x05, 0x06]));
    assert!(table.iter().any(|e| e.from == [0x33, 0x33, 0x33] && e.final_to == [0x0A, 0x0B, 0x0C]));
    assert!(table.iter().any(|e| e.from == [0x44, 0x44, 0x44] && e.final_to == [0x0A, 0x0B, 0x0C]));
    assert!(table.iter().any(|e| e.from == [0x55, 0x55, 0x55] && e.final_to == [0x0D, 0x0E, 0x0F]));

    let bad_toml = r##"
[character]
id = "bad"
name = "Bad"
schema_version = 1

[wardrobe.color_groups]
body = ["#111111", "#222222"]

[[wardrobe.colors]]
id = "broken"
name = "Broken"
[wardrobe.colors.palette]
body = ["#010203"]
missing = "#AABBCC"
"##;
    let bad = CharacterManifest::from_toml_str(bad_toml).expect("parse bad manifest");
    let warnings = bad.wardrobe.validate_colors();
    assert_eq!(warnings.len(), 2, "expected length mismatch + unknown group warnings: {warnings:?}");
}

#[test]
fn shared_blit_sprite_frame_rgba_handles_remap_and_horizontal_flip() {
    // 2x1 single-frame sheet: pixel 0 = #FF0000 (opaque), pixel 1 = #00FF00 (opaque)
    let sheet = SpriteSheet {
        width: 2,
        height: 1,
        frame_width: 2,
        frame_height: 1,
        frame_count: 1,
        rgba_premultiplied: vec![
            0xFF, 0x00, 0x00, 0xFF, // x=0
            0x00, 0xFF, 0x00, 0xFF, // x=1
        ],
    };
    let remap = [PaletteRemapEntry {
        from: [0xFF, 0x00, 0x00],
        skin_mapped: [0xFF, 0x00, 0x00],
        final_to: [0x00, 0x00, 0xFF],
        from_color_variant: true,
    }];
    let mut dst = vec![0u8; 2 * 4];
    blit_sprite_frame_rgba(
        &mut dst,
        (2, 1),
        &sheet,
        &SpriteBlitParams {
            flip_x: true,
            remap: &remap,
            ..SpriteBlitParams::default()
        },
    );
    // Flipped horizontally: dx=0 comes from sx=1 (#00FF00), dx=1 comes from sx=0 (#FF0000 -> #0000FF)
    assert_eq!(&dst[0..4], &[0x00, 0xFF, 0x00, 0xFF]);
    assert_eq!(&dst[4..8], &[0x00, 0x00, 0xFF, 0xFF]);
}
