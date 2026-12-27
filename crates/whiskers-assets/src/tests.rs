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
name = "Pixel Fox"
name_pl = "Pikselowy Lisek"
author = "test"
version = "0.1.0"
default_skin = "default"
render_mode = "sprite_sheet"
base_width = 128
base_height = 96
pixel_art = true
supports_wardrobe = false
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
    assert!(!fox.manifest.character.supports_wardrobe);
    assert_eq!(fox.skins.len(), 2);
    assert_eq!(fox.skins[0].manifest.skin.id, "default");
    assert!(fox.skins[0].sheets.contains_key("idle"));
    assert_eq!(fox.skins[1].manifest.skin.id, "arctic");
    assert!(fox.skins[1].sheets.contains_key("idle"));

    let resolved = resolve_character_from_list(&list, "fox", "nonexistent");
    assert_eq!(resolved.character_id(), "fox");
    assert_eq!(resolved.skin_id(), "default");

    let fallback = resolve_character_from_list(&list, "unknown-char", "default");
    assert_eq!(fallback.character_id(), "catboy");
    assert_eq!(fallback.skin_id(), "default");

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
fn builtin_v2_manifests_have_valid_explicit_care_schemas() {
    for manifest in [
        CharacterManifest::builtin_catboy(),
        CharacterManifest::builtin_kitten(),
    ] {
        let id = &manifest.character.id;
        assert_eq!(
            manifest.character.schema_version,
            whiskers_core::CURRENT_CHARACTER_SCHEMA_VERSION,
            "{id} should declare schema_version = 2"
        );
        assert_eq!(manifest.character.category_id(), "cats");
        assert_eq!(manifest.character.display_category("pl"), "Kocie");
        assert_eq!(manifest.character.display_category("en"), "Cats");
        assert_eq!(manifest.effective_voice_profile(), VoiceProfile::Cat);
        let warnings = manifest.validate_care_schema();
        assert!(
            warnings.is_empty(),
            "{id} had schema validation warnings: {warnings:?}"
        );
        let schema = manifest.resolved_care_schema();
        assert_eq!(schema.needs.len(), 4);
        assert_eq!(schema.action_groups.len(), 2);
        assert_eq!(schema.actions.len(), 9);
        assert!(schema.hooks.head_rub.is_some());
        assert!(schema.hooks.laser_pounce.is_some());
        assert!(schema.hooks.ball_bat.is_some());
        assert!(schema.hooks.pomodoro_work_complete.is_some());
    }
}

#[test]
fn loads_declarative_linux_distro_fixture_with_icons_sounds_and_minigames() {
    use whiskers_core::{ActionGroupStyle, ActionMode, Language, MinigameConfig};

    let tmp_dir = std::env::temp_dir().join("whiskers_test_arch_fixture");
    let _ = std::fs::remove_dir_all(&tmp_dir);
    let arch_dir = tmp_dir.join("arch_test");
    let icons_dir = arch_dir.join("icons");
    let sprites_dir = arch_dir.join("sprites");
    std::fs::create_dir_all(&icons_dir).unwrap();
    std::fs::create_dir_all(&sprites_dir).unwrap();

    write_test_png(&sprites_dir.join("idle.png"), 64, 32);
    write_test_png(&icons_dir.join("cache.png"), 16, 16);
    std::fs::write(
        icons_dir.join("pacman.svg"),
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 16 16" width="16" height="16">
<rect x="2" y="2" width="12" height="12" fill="#1793D1"/>
</svg>"##,
    )
    .unwrap();

    std::fs::write(
        arch_dir.join("character.toml"),
        r##"
[character]
id = "arch_test"
name = "Arch"
name_pl = "Arch"
name_en = "Arch"
author = "test"
version = "0.1.0"
schema_version = 2
base_width = 160
base_height = 160
pixel_art = true

[animations.idle]
frames = 2
fps = 5.0
looping = true
sprite_sheet = "sprites/idle.png"
frame_width = 32
frame_height = 32

[sounds]
fallback_voice_profile = "cute"
pacman_sync = ["sounds/pacman_1.wav", "sounds/pacman_2.wav"]
typing_soft = "sounds/keys_*.wav"

[[needs]]
id = "freshness"
name = { pl = "Aktualność", en = "System Freshness" }
icon = "icons/pacman.svg"
color = "#1793D1"
initial = 85.0
decay_per_sec = 0.020
warn_below = 30.0
sulk_below = 18.0
bubble = "pacman -Syu!"

[[needs]]
id = "mirrors"
name = { pl = "Mirrory", en = "Mirrors" }
icon = "network"
color = "#5CC8A4"
initial = 80.0

[[needs]]
id = "cache"
name = { pl = "Czysty cache", en = "Pacman Cache" }
icon = "icons/cache.png"
color = "#F5C211"
initial = 90.0

[[needs]]
id = "stability"
name = { pl = "Stabilność", en = "Uptime & Zen" }
icon = "heart"
color = "#9E84E4"
initial = 84.0

[[action_groups]]
id = "maintenance"
title = { pl = "Konserwacja", en = "Maintenance" }
style = "tiles"
show_in_quick_menu = true

[[action_groups]]
id = "minigames_group"
title = { pl = "Mini-gierki", en = "Mini-games" }
style = "tiles"
show_in_quick_menu = true

[[actions]]
id = "pacman_syu"
group = "maintenance"
mode = "instant"
name = "pacman -Syu"
icon = "icons/pacman.svg"
cooldown_secs = 30.0
animation = "updating"
fallback_animations = ["eat", "idle"]
sound = "pacman_sync"
particle = "code"
effects = { freshness = 24.0, cache = -6.0, stability = 3.0 }

[[actions]]
id = "read_wiki"
group = "maintenance"
mode = "toggle_state"
name = { pl = "Arch Wiki", en = "Read Wiki" }
active_name = { pl = "Zamknij Wiki", en = "Stop Reading" }
icon = "book"
active_icon = "sun"
animation = "sleep"
fallback_animations = ["idle"]
ambient_sound = "typing_soft"
per_sec_effects = { stability = 0.75, freshness = 0.05 }
auto_exit_when = { need = "stability", gte = 98.0 }

[[actions]]
id = "reflector"
group = "minigames_group"
mode = "minigame"
minigame = "mirror_ping"
name = "Reflector"
icon = "network"
cooldown_secs = 45.0

[[minigames]]
id = "mirror_ping"
template = "timing_bar"
title = { pl = "Reflector", en = "Reflector" }
accent_color = "#1793D1"
min_effects = { mirrors = 6.0 }
max_effects = { mirrors = 35.0, stability = 8.0 }
min_coins = 2
max_coins = 12
[minigames.params]
rounds = 3
speed = 1.2
labels = ["pl.mirror", "de.mirror", "nl.mirror"]

[[minigames]]
id = "cache_sweep"
template = "whack_targets"
title = "paccache -r"
max_effects = { cache = 30.0 }
max_coins = 10
[minigames.params]
duration_secs = 14.0
grid_cols = 3
grid_rows = 3
good_items = [{ label = "pkg.zst", icon = "trash" }]
bad_items = [{ label = "vmlinuz", icon = "shield" }]

[[minigames]]
id = "pkg_catch"
template = "catch_drop"
title = { pl = "Łap pakiety", en = "Catch Packages" }
max_effects = { freshness = 28.0 }
max_coins = 12
[minigames.params]
duration_secs = 16.0
good_items = [{ label = "core", icon = "package" }]
bad_items = [{ label = "broken dep", icon = "warning" }]

[[minigames]]
id = "terminal_quiz"
template = "command_type"
title = "Terminal Sprint"
max_effects = { stability = 25.0 }
max_coins = 12
[minigames.params]
mode = "type_or_choice"
rounds = 2
prompts = [
    { prompt = { pl = "Zaktualizuj system", en = "Upgrade system" }, answer = "pacman -Syu", distractors = ["pacman -Rns", "pacman -Qs"] }
]

[hooks.head_rub]
effects = { stability = 2.0 }
sound = "happy"
particle = "hearts"
reward_coins = 3

[hooks.laser_pounce]
effects = { stability = 1.5 }

[hooks.pomodoro_work_complete]
effects = { stability = 5.0, freshness = 2.0 }
"##,
    )
    .unwrap();

    let loaded = LoadedCharacter::load_from_dir(&arch_dir).unwrap();
    let warnings = loaded.manifest.validate_care_schema();
    assert!(warnings.is_empty(), "unexpected warnings: {warnings:?}");

    let schema = loaded.manifest.resolved_care_schema();
    assert_eq!(schema.needs.len(), 4);
    assert_eq!(schema.needs[0].name.resolve(Language::Pl), "Aktualność");
    assert_eq!(schema.action_groups.len(), 2);
    assert_eq!(schema.action_groups[0].style, ActionGroupStyle::Tiles);
    assert_eq!(schema.actions.len(), 3);
    assert_eq!(
        schema.find_action("reflector").unwrap().mode,
        ActionMode::Minigame
    );
    assert_eq!(schema.minigames.len(), 4);
    assert!(matches!(
        schema.find_minigame("mirror_ping").unwrap().config,
        MinigameConfig::TimingBar { .. }
    ));
    assert!(matches!(
        schema.find_minigame("cache_sweep").unwrap().config,
        MinigameConfig::WhackTargets { .. }
    ));
    assert!(matches!(
        schema.find_minigame("pkg_catch").unwrap().config,
        MinigameConfig::CatchDrop { .. }
    ));
    assert!(matches!(
        schema.find_minigame("terminal_quiz").unwrap().config,
        MinigameConfig::CommandType { .. }
    ));

    // Verify custom SVG and PNG icons were loaded and rasterized.
    let svg_icon = loaded
        .icons
        .get("icons/pacman.svg")
        .expect("pacman.svg icon should be loaded");
    assert_eq!((svg_icon.width, svg_icon.height), (DEFAULT_ICON_PX, DEFAULT_ICON_PX));
    assert!(svg_icon.rgba_premultiplied.chunks_exact(4).any(|p| p[3] > 0));

    let png_icon = loaded
        .icons
        .get("icons/cache.png")
        .expect("cache.png icon should be loaded");
    assert_eq!((png_icon.width, png_icon.height), (16, 16));
    assert!(loaded.icons.get("pacman").is_some());

    // Verify custom sounds manifest parsed cleanly.
    assert_eq!(loaded.manifest.effective_voice_profile(), VoiceProfile::Cute);
    assert_eq!(
        loaded
            .manifest
            .sounds
            .entries
            .get("pacman_sync")
            .unwrap()
            .patterns(),
        vec!["sounds/pacman_1.wav", "sounds/pacman_2.wav"]
    );
    assert_eq!(
        loaded
            .manifest
            .sounds
            .entries
            .get("typing_soft")
            .unwrap()
            .patterns(),
        vec!["sounds/keys_*.wav"]
    );

    // Verify CharacterSummary exposes the care_schema and root_dir.
    let summary = loaded.summary();
    assert_eq!(summary.care_schema.needs.len(), 4);
    assert_eq!(summary.root_dir.as_deref(), Some(arch_dir.as_path()));

    let _ = std::fs::remove_dir_all(&tmp_dir);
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
}
