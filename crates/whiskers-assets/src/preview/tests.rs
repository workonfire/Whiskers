use super::*;

#[test]
fn loads_and_renders_catboy_and_kitten_previews() {
    let catboy = load_character_preview_assets("catboy", "sakura");
    assert_eq!(catboy.manifest.character.id, "catboy");
    assert_eq!(catboy.skin_manifest.skin.id, "sakura");
    assert!(catboy.base_idle.is_some());
    assert!(catboy.outfit_idles.contains_key("sweater"));
    assert!(catboy.accessories.contains_key("glasses"));

    let base_rgba = catboy.render_idle_rgba("hoodie", "none", "default", 80, 80);
    let sweater_rgba = catboy.render_idle_rgba("sweater", "glasses", "midnight", 80, 80);
    assert_eq!(base_rgba.len(), 80 * 80 * 4);
    assert!(base_rgba.iter().skip(3).step_by(4).any(|&a| a > 0));
    assert_ne!(base_rgba, sweater_rgba);

    let glasses_thumb = catboy
        .render_accessory_thumbnail_rgba("glasses", 64)
        .expect("glasses thumbnail");
    assert_eq!(glasses_thumb.len(), 64 * 64 * 4);
    assert!(glasses_thumb.iter().skip(3).step_by(4).any(|&a| a > 0));

    let swatches = catboy.color_swatch_rgbs("midnight");
    assert!(!swatches.is_empty());

    let kitten = load_character_preview_assets("kitten", "calico");
    assert_eq!(kitten.manifest.character.id, "kitten");
    assert_eq!(kitten.skin_manifest.skin.id, "calico");
    let k_base = kitten.render_idle_rgba("none", "none", "default", 80, 80);
    let k_dressed = kitten.render_idle_rgba("raincoat", "crown", "lavender", 80, 80);
    assert_ne!(k_base, k_dressed);
    assert_eq!(kitten.color_swatch_rgbs("lavender"), vec![[0x9E, 0x84, 0xE4]]);
}

#[test]
fn loads_and_renders_arch_wardrobe_previews() {
    let chars_root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../assets/characters");
    let arch = load_preview_from_dirs(&[chars_root], "arch", "default")
        .expect("arch preview assets should load from assets/characters/arch");

    assert_eq!(arch.manifest.character.id, "arch");
    assert!(arch.base_idle.is_some());
    for outfit_id in ["sweater", "raincoat", "pajamas", "rainbow_cape", "cape", "royal_cape"] {
        assert!(
            arch.outfit_idles.contains_key(outfit_id),
            "arch preview missing outfit '{outfit_id}'"
        );
    }
    for acc_id in [
        "leaf",
        "bell",
        "bowtie",
        "ribbon",
        "glasses",
        "rainbow_scarf",
        "crown",
        "star_halo",
    ] {
        let thumb = arch
            .render_accessory_thumbnail_rgba(acc_id, 64)
            .unwrap_or_else(|| panic!("arch accessory thumbnail failed for '{acc_id}'"));
        assert_eq!(thumb.len(), 64 * 64 * 4);
        assert!(thumb.iter().skip(3).step_by(4).any(|&a| a > 0));
    }

    let base_rgba = arch.render_idle_rgba("none", "none", "default", 80, 80);
    let dressed_rgba = arch.render_idle_rgba("royal_cape", "crown", "sakura", 80, 80);
    assert_eq!(base_rgba.len(), 80 * 80 * 4);
    assert_ne!(base_rgba, dressed_rgba);
    assert!(!arch.color_swatch_rgbs("mint").is_empty());
    assert!(!arch.color_swatch_rgbs("starlight_gold").is_empty());
}

#[test]
fn loads_and_renders_gentoo_wardrobe_previews() {
    let chars_root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../assets/characters");
    let gentoo = load_preview_from_dirs(&[chars_root], "gentoo", "default")
        .expect("gentoo preview assets should load from assets/characters/gentoo");

    assert_eq!(gentoo.manifest.character.id, "gentoo");
    assert!(gentoo.base_idle.is_some());
    for outfit_id in ["sweater", "raincoat", "pajamas", "rainbow_cape", "cape", "royal_cape"] {
        assert!(
            gentoo.outfit_idles.contains_key(outfit_id),
            "gentoo preview missing outfit '{outfit_id}'"
        );
    }
    for acc_id in [
        "leaf",
        "bell",
        "bowtie",
        "ribbon",
        "glasses",
        "rainbow_scarf",
        "crown",
        "star_halo",
    ] {
        let thumb = gentoo
            .render_accessory_thumbnail_rgba(acc_id, 64)
            .unwrap_or_else(|| panic!("gentoo accessory thumbnail failed for '{acc_id}'"));
        assert_eq!(thumb.len(), 64 * 64 * 4);
        assert!(thumb.iter().skip(3).step_by(4).any(|&a| a > 0));
    }

    let base_rgba = gentoo.render_idle_rgba("none", "none", "default", 80, 80);
    let dressed_rgba = gentoo.render_idle_rgba("royal_cape", "crown", "arch_cyan", 80, 80);
    assert_eq!(base_rgba.len(), 80 * 80 * 4);
    assert_ne!(base_rgba, dressed_rgba);
    assert!(!gentoo.color_swatch_rgbs("arch_cyan").is_empty());
    assert!(!gentoo.color_swatch_rgbs("starlight_gold").is_empty());
}

#[test]
fn animates_rainbow_and_shiny_previews_over_time() {
    let catboy = load_character_preview_assets("catboy", "default");
    assert!(!catboy.loadout_has_animated_tier("hoodie", "none", "default"));
    assert!(!catboy.loadout_has_animated_tier("sweater", "glasses", "midnight"));
    assert!(catboy.loadout_has_animated_tier("rainbow_hoodie", "none", "default"));
    assert!(catboy.loadout_has_animated_tier("royal_cape", "none", "default"));
    assert!(catboy.loadout_has_animated_tier("hoodie", "rainbow_scarf", "default"));
    assert!(catboy.loadout_has_animated_tier("hoodie", "star_halo", "default"));
    assert!(catboy.loadout_has_animated_tier("hoodie", "none", "prism_rainbow"));
    assert!(catboy.loadout_has_animated_tier("hoodie", "none", "starlight_gold"));
    assert!(!catboy.accessory_is_animated("glasses"));
    assert!(catboy.accessory_is_animated("rainbow_scarf"));
    assert!(catboy.accessory_is_animated("star_halo"));

    // Non-animated loadout stays pixel-identical across timestamps.
    let static_t0 = catboy.render_idle_rgba_at("sweater", "glasses", "midnight", 80, 80, 0.0);
    let static_t1 = catboy.render_idle_rgba_at("sweater", "glasses", "midnight", 80, 80, 0.75);
    assert_eq!(static_t0, static_t1);

    // Replace-mode Rainbow & Shiny outfits animate over time.
    for outfit_id in ["rainbow_hoodie", "cape", "royal_cape"] {
        let t0 = catboy.render_idle_rgba_at(outfit_id, "none", "default", 80, 80, 0.0);
        let t1 = catboy.render_idle_rgba_at(outfit_id, "none", "default", 80, 80, 0.75);
        assert_ne!(t0, t1, "catboy outfit '{outfit_id}' preview should animate");
    }

    // Rainbow & Shiny colors animate over time.
    for color_id in ["prism_rainbow", "starlight_gold"] {
        let t0 = catboy.render_idle_rgba_at("hoodie", "none", color_id, 80, 80, 0.0);
        let t1 = catboy.render_idle_rgba_at("hoodie", "none", color_id, 80, 80, 0.75);
        assert_ne!(t0, t1, "catboy color '{color_id}' preview should animate");
    }

    // Rainbow & Shiny accessory thumbnails animate over time, while common accessories stay static.
    let static_acc_t0 = catboy
        .render_accessory_thumbnail_rgba_at("glasses", 64, 0.0)
        .expect("glasses thumb");
    let static_acc_t1 = catboy
        .render_accessory_thumbnail_rgba_at("glasses", 64, 0.75)
        .expect("glasses thumb");
    assert_eq!(static_acc_t0, static_acc_t1);

    for acc_id in ["rainbow_scarf", "star_halo"] {
        let t0 = catboy
            .render_accessory_thumbnail_rgba_at(acc_id, 64, 0.0)
            .unwrap_or_else(|| panic!("missing thumb for {acc_id}"));
        let t1 = catboy
            .render_accessory_thumbnail_rgba_at(acc_id, 64, 0.75)
            .unwrap_or_else(|| panic!("missing thumb for {acc_id}"));
        assert_ne!(t0, t1, "catboy accessory '{acc_id}' thumbnail should animate");
    }

    // Overlay-mode outfits & collar colors on kitten also animate cleanly.
    let kitten = load_character_preview_assets("kitten", "default");
    for (outfit_id, acc_id, color_id) in [
        ("rainbow_cape", "none", "default"),
        ("royal_cape", "none", "default"),
        ("none", "rainbow_scarf", "default"),
        ("none", "crown", "default"),
        ("none", "none", "rainbow_collar"),
        ("none", "none", "diamond_collar"),
    ] {
        assert!(kitten.loadout_has_animated_tier(outfit_id, acc_id, color_id));
        let t0 = kitten.render_idle_rgba_at(outfit_id, acc_id, color_id, 80, 80, 0.0);
        let t1 = kitten.render_idle_rgba_at(outfit_id, acc_id, color_id, 80, 80, 0.75);
        assert_ne!(
            t0, t1,
            "kitten loadout ({outfit_id}, {acc_id}, {color_id}) preview should animate"
        );
    }
}
