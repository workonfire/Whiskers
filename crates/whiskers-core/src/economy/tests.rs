use super::*;

fn sample_catalog() -> Vec<ShopItemInfo> {
    vec![
        ShopItemInfo {
            id: "hoodie".into(),
            category: ShopCategory::Outfit,
            name: "Hoodie".into(),
            name_pl: None,
            name_en: None,
            names: Default::default(),
            price: 0,
            tier: None,
        },
        ShopItemInfo {
            id: "sweater".into(),
            category: ShopCategory::Outfit,
            name: "Sweater".into(),
            name_pl: None,
            name_en: None,
            names: Default::default(),
            price: 35,
            tier: None,
        },
        ShopItemInfo {
            id: "cape".into(),
            category: ShopCategory::Outfit,
            name: "Cape".into(),
            name_pl: None,
            name_en: None,
            names: Default::default(),
            price: 70,
            tier: None,
        },
    ]
}

#[test]
fn buying_deducts_coins_and_equips_per_character() {
    let cat = sample_catalog();
    let mut eco = EconomyState::default();
    eco.ensure_defaults_for("catboy", &cat);

    assert_eq!(eco.fish_coins, STARTER_COINS);
    assert!(eco.owns("catboy", &cat[0]));
    assert!(eco.is_equipped("catboy", &cat[0]));
    assert!(!eco.owns("catboy", &cat[1]));

    eco.buy_and_equip("catboy", &cat[1]).unwrap();
    assert_eq!(eco.fish_coins, STARTER_COINS - 35);
    assert!(eco.owns("catboy", &cat[1]));
    assert!(eco.is_equipped("catboy", &cat[1]));
    assert!(!eco.owns("kitten", &cat[1]));

    // Cannot afford 70-coin cape with 15 coins left
    assert!(eco.buy_and_equip("catboy", &cat[2]).is_err());

    eco.earn(100);
    eco.buy_and_equip("catboy", &cat[2]).unwrap();
    assert_eq!(eco.loadout("catboy").outfit, "cape");
}

#[test]
fn ensure_defaults_does_not_wipe_loadouts_on_empty_or_partial_catalog() {
    let cat = sample_catalog();
    let mut eco = EconomyState::default();
    eco.loadouts.insert(
        "catboy".into(),
        CharacterLoadout {
            outfit: "cape".into(),
            accessory: "star_halo".into(),
            color: "prism_rainbow".into(),
        },
    );

    // Empty catalog (e.g. before character assets finish loading) must not clear saved slots.
    eco.ensure_defaults_for("catboy", &[]);
    assert_eq!(eco.loadout("catboy").outfit, "cape");
    assert_eq!(eco.loadout("catboy").accessory, "star_halo");
    assert_eq!(eco.loadout("catboy").color, "prism_rainbow");

    // Partial catalog (only Outfit entries) validates outfit without wiping accessory/color.
    eco.ensure_defaults_for("catboy", &cat);
    assert_eq!(eco.loadout("catboy").outfit, "cape");
    assert_eq!(eco.loadout("catboy").accessory, "star_halo");
    assert_eq!(eco.loadout("catboy").color, "prism_rainbow");
}
