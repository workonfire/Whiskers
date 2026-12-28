use super::*;
use whiskers_core::CareSchema;

fn mock_char(id: &str, name: &str, category: Option<&str>) -> CharacterSummary {
    CharacterSummary {
        id: id.into(),
        name: name.into(),
        name_pl: None,
        name_en: None,
        names: Default::default(),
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
