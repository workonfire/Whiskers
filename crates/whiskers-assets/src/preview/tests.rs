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
