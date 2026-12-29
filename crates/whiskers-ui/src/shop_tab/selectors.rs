use whiskers_assets::{CharacterSummary, SkinSummary, category_sort_key};
use whiskers_core::{Language, PetSettings};

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct CharacterCategoryGroup {
    pub id: String,
    pub label: String,
}

pub(super) fn collect_character_categories(
    chars: &[CharacterSummary],
    lang: Language,
) -> Vec<CharacterCategoryGroup> {
    let code = lang.code();
    let mut groups: Vec<CharacterCategoryGroup> = Vec::new();
    for c in chars {
        let cat_id = c.category_id();
        if !groups.iter().any(|g| g.id == cat_id) {
            groups.push(CharacterCategoryGroup {
                id: cat_id.to_string(),
                label: c.display_category(code),
            });
        }
    }
    groups.sort_by(|a, b| {
        category_sort_key(&a.id)
            .cmp(&category_sort_key(&b.id))
            .then_with(|| a.label.cmp(&b.label))
    });
    groups
}

pub(super) fn characters_in_category(
    chars: &[CharacterSummary],
    category_id: &str,
) -> Vec<CharacterSummary> {
    chars
        .iter()
        .filter(|c| c.category_id() == category_id)
        .cloned()
        .collect()
}

pub(super) fn build_category_model(categories: &[CharacterCategoryGroup]) -> gtk4::StringList {
    let refs: Vec<&str> = categories.iter().map(|g| g.label.as_str()).collect();
    gtk4::StringList::new(&refs)
}

pub(super) fn character_dropdown_labels(
    chars: &[CharacterSummary],
    settings: &PetSettings,
    lang: Language,
) -> Vec<String> {
    let code = lang.code();
    chars
        .iter()
        .map(|c| {
            let default_name = c.display_name(code);
            match settings.custom_name(&c.id) {
                Some(custom) if custom != default_name => format!("{custom} ({default_name})"),
                _ => default_name.to_string(),
            }
        })
        .collect()
}

pub(super) fn build_character_model(labels: &[String]) -> gtk4::StringList {
    let refs: Vec<&str> = labels.iter().map(String::as_str).collect();
    gtk4::StringList::new(&refs)
}

pub(super) fn build_skin_model(skins: &[SkinSummary], lang: Language) -> gtk4::StringList {
    let code = lang.code();
    let names: Vec<&str> = skins.iter().map(|s| s.display_name(code)).collect();
    gtk4::StringList::new(&names)
}
