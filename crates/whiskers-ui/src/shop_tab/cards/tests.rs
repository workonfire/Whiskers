use super::*;
use whiskers_core::CareSchema;

fn mock_char(id: &str, name: &str, category: Option<&str>) -> CharacterSummary {
    CharacterSummary {
        id: id.into(),
        name: name.into(),
        name_pl: None,
        name_en: None,
        category: category.map(str::to_string),
        category_pl: None,
        category_en: None,
        author: "test".into(),
        default_skin: "default".into(),
        skins: Vec::new(),
        shop_catalog: Vec::new(),
        care_schema: CareSchema::default(),
        root_dir: None,
    }
}

#[test]
fn groups_and_orders_character_categories_in_pl_and_en() {
    let chars = vec![
        mock_char("arch", "Arch", Some("linux_distros")),
        mock_char("catboy", "Catboy", Some("cats")),
        mock_char("gentoo", "Gentoo", Some("linux_distros")),
        mock_char("kitten", "Kitten", Some("cats")),
        mock_char("mystery", "Mystery", None),
    ];

    let pl = Language::from_code("pl").unwrap();
    let pl_cats = collect_character_categories(&chars, pl);
    assert_eq!(
        pl_cats
            .iter()
            .map(|c| (c.id.as_str(), c.label.as_str()))
            .collect::<Vec<_>>(),
        vec![
            ("cats", "Kocie"),
            ("linux_distros", "Dystrybucje Linuksa"),
            ("other", "Inne"),
        ]
    );

    let en_cats = collect_character_categories(&chars, Language::EN);
    assert_eq!(
        en_cats
            .iter()
            .map(|c| (c.id.as_str(), c.label.as_str()))
            .collect::<Vec<_>>(),
        vec![
            ("cats", "Cats"),
            ("linux_distros", "Linux Distros"),
            ("other", "Cat-like"),
        ]
    );

    let cat_ids: Vec<String> = characters_in_category(&chars, "cats")
        .into_iter()
        .map(|c| c.id)
        .collect();
    assert_eq!(cat_ids, vec!["catboy", "kitten"]);

    let distro_ids: Vec<String> = characters_in_category(&chars, "linux_distros")
        .into_iter()
        .map(|c| c.id)
        .collect();
    assert_eq!(distro_ids, vec!["arch", "gentoo"]);
}
