use std::rc::Rc;
use std::time::Duration;

use gtk4::glib;
use gtk4::prelude::*;
use libadwaita as adw;
use whiskers_assets::{CharacterSummary, SkinSummary, category_sort_key};
use whiskers_core::{Language, PetSettings, ShopCategory, ShopItemInfo, ShopTier, TextKey, tr};
use whiskers_ipc::{IpcRequest, IpcResponse};

use super::ShopTab;
use crate::preview_loader::{make_swatch_dot_texture, rgba_to_texture};

const CARD_THUMB_SIZE: u32 = 80;
const ACCESSORY_THUMB_SIZE: u32 = 64;
const SWATCH_DOT_SIZE: u32 = 16;
const HOVER_LEAVE_DEBOUNCE_MS: u64 = 140;

pub(super) struct ShopCard {
    item: ShopItemInfo,
    card_box: gtk4::Box,
    thumb_picture: Option<gtk4::Picture>,
    title_label: gtk4::Label,
    price_label: gtk4::Label,
    button: gtk4::Button,
}

#[derive(Clone, PartialEq, Eq)]
pub(super) struct ThumbRenderKey {
    character_id: String,
    skin_id: String,
    outfit: String,
    color: String,
}

fn tier_card_css_class(tier: ShopTier) -> Option<&'static str> {
    match tier {
        ShopTier::Default => None,
        ShopTier::Common => Some("shop-tier-common"),
        ShopTier::Rare => Some("shop-tier-rare"),
        ShopTier::Epic => Some("shop-tier-epic"),
        ShopTier::Rainbow => Some("shop-tier-rainbow"),
        ShopTier::Shiny => Some("shop-tier-shiny"),
    }
}

pub(super) fn clear_flow_box(flow: &gtk4::FlowBox) {
    while let Some(child) = flow.first_child() {
        flow.remove(&child);
    }
}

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

pub(super) fn make_flow_box() -> gtk4::FlowBox {
    gtk4::FlowBox::builder()
        .selection_mode(gtk4::SelectionMode::None)
        .column_spacing(12)
        .row_spacing(12)
        .min_children_per_line(2)
        .max_children_per_line(3)
        .homogeneous(true)
        .build()
}

impl ShopTab {
    pub(super) fn refresh_card_thumbnails(&self) {
        let (char_id, skin_id) = self.preview_loader.loaded_key();
        let loadout = self.active_loadout.borrow().clone();
        let thumb_key = ThumbRenderKey {
            character_id: char_id,
            skin_id,
            outfit: loadout.outfit.clone(),
            color: loadout.color.clone(),
        };
        if self.last_thumb_key.borrow().as_ref() == Some(&thumb_key) {
            return;
        }

        let assets = self.preview_loader.borrow_assets();
        for card in self.cards.borrow().iter() {
            let Some(ref picture) = card.thumb_picture else {
                continue;
            };
            match card.item.category {
                ShopCategory::Outfit => {
                    let rgba = assets.render_idle_rgba(
                        &card.item.id,
                        "none",
                        &loadout.color,
                        CARD_THUMB_SIZE,
                        CARD_THUMB_SIZE,
                    );
                    let tex = rgba_to_texture(rgba, CARD_THUMB_SIZE, CARD_THUMB_SIZE);
                    picture.set_paintable(Some(&tex));
                }
                ShopCategory::Accessory => {
                    if let Some(rgba) =
                        assets.render_accessory_thumbnail_rgba(&card.item.id, ACCESSORY_THUMB_SIZE)
                    {
                        let tex =
                            rgba_to_texture(rgba, ACCESSORY_THUMB_SIZE, ACCESSORY_THUMB_SIZE);
                        picture.set_paintable(Some(&tex));
                    }
                }
                ShopCategory::Color => {
                    let rgba = assets.render_idle_rgba(
                        &loadout.outfit,
                        "none",
                        &card.item.id,
                        CARD_THUMB_SIZE,
                        CARD_THUMB_SIZE,
                    );
                    let tex = rgba_to_texture(rgba, CARD_THUMB_SIZE, CARD_THUMB_SIZE);
                    picture.set_paintable(Some(&tex));
                }
            }
        }
        *self.last_thumb_key.borrow_mut() = Some(thumb_key);
    }

    pub(super) fn rebuild_catalog_cards(&self, catalog: &[ShopItemInfo], lang: Language) {
        self.cancel_hover_leave_timer();
        clear_flow_box(&self.outfits_flow);
        clear_flow_box(&self.accessories_flow);
        clear_flow_box(&self.colors_flow);
        *self.hovered_item.borrow_mut() = None;
        *self.last_thumb_key.borrow_mut() = None;

        let mut new_cards = Vec::with_capacity(catalog.len());
        let mut has_outfits = false;
        let mut has_accessories = false;
        let mut has_colors = false;

        let assets = self.preview_loader.borrow_assets();

        // Sort items within each category from cheapest (free/default first) to most expensive,
        // preserving manifest order on equal prices.
        let mut sorted_indices: Vec<usize> = (0..catalog.len()).collect();
        sorted_indices.sort_by_key(|&idx| {
            let it = &catalog[idx];
            (it.price, it.effective_tier(), idx)
        });

        for idx in sorted_indices {
            let item = &catalog[idx];
            let tier = item.effective_tier();

            let card_box = gtk4::Box::builder()
                .orientation(gtk4::Orientation::Vertical)
                .spacing(8)
                .halign(gtk4::Align::Fill)
                .valign(gtk4::Align::Fill)
                .build();
            card_box.add_css_class("card");
            card_box.add_css_class("shop-card");
            if let Some(css) = tier_card_css_class(tier) {
                card_box.add_css_class(css);
            }

            // --- Card Thumbnail Stage ---
            let thumb_stage = gtk4::Box::builder()
                .orientation(gtk4::Orientation::Vertical)
                .halign(gtk4::Align::Center)
                .valign(gtk4::Align::Center)
                .build();
            thumb_stage.add_css_class("shop-thumb-stage");
            thumb_stage.set_size_request(
                (CARD_THUMB_SIZE + 8) as i32,
                (CARD_THUMB_SIZE + 8) as i32,
            );

            let thumb_picture = match item.category {
                ShopCategory::Outfit => {
                    let pic = gtk4::Picture::builder()
                        .can_shrink(false)
                        .halign(gtk4::Align::Center)
                        .valign(gtk4::Align::Center)
                        .build();
                    pic.set_size_request(CARD_THUMB_SIZE as i32, CARD_THUMB_SIZE as i32);
                    thumb_stage.append(&pic);
                    Some(pic)
                }
                ShopCategory::Accessory => {
                    if assets.accessories.contains_key(&item.id) {
                        let pic = gtk4::Picture::builder()
                            .can_shrink(false)
                            .halign(gtk4::Align::Center)
                            .valign(gtk4::Align::Center)
                            .vexpand(true)
                            .build();
                        pic.set_size_request(
                            ACCESSORY_THUMB_SIZE as i32,
                            ACCESSORY_THUMB_SIZE as i32,
                        );
                        thumb_stage.append(&pic);
                        Some(pic)
                    } else {
                        let empty_icon = gtk4::Image::builder()
                            .icon_name("action-unavailable-symbolic")
                            .pixel_size(28)
                            .halign(gtk4::Align::Center)
                            .valign(gtk4::Align::Center)
                            .vexpand(true)
                            .build();
                        empty_icon.add_css_class("dim-label");
                        thumb_stage.append(&empty_icon);
                        None
                    }
                }
                ShopCategory::Color => {
                    let pic = gtk4::Picture::builder()
                        .can_shrink(false)
                        .halign(gtk4::Align::Center)
                        .valign(gtk4::Align::Center)
                        .build();
                    pic.set_size_request(CARD_THUMB_SIZE as i32, CARD_THUMB_SIZE as i32);

                    let swatches = assets.color_swatch_rgbs(&item.id);
                    if swatches.is_empty() {
                        thumb_stage.append(&pic);
                    } else {
                        let overlay = gtk4::Overlay::new();
                        overlay.set_child(Some(&pic));

                        let swatch_row = gtk4::Box::builder()
                            .orientation(gtk4::Orientation::Horizontal)
                            .spacing(3)
                            .halign(gtk4::Align::End)
                            .valign(gtk4::Align::End)
                            .margin_end(2)
                            .margin_bottom(2)
                            .build();
                        for rgb in swatches {
                            let dot_tex = make_swatch_dot_texture(rgb, SWATCH_DOT_SIZE);
                            let dot = gtk4::Picture::builder()
                                .paintable(&dot_tex)
                                .can_shrink(false)
                                .build();
                            dot.set_size_request(SWATCH_DOT_SIZE as i32, SWATCH_DOT_SIZE as i32);
                            swatch_row.append(&dot);
                        }
                        overlay.add_overlay(&swatch_row);
                        thumb_stage.append(&overlay);
                    }
                    Some(pic)
                }
            };

            let title_label = gtk4::Label::builder()
                .label(item.display_name(lang))
                .wrap(true)
                .justify(gtk4::Justification::Center)
                .vexpand(true)
                .valign(gtk4::Align::Center)
                .build();
            title_label.add_css_class("heading");

            let price_text = if item.price == 0 {
                "—".to_string()
            } else {
                format!("🐟 {}", item.price)
            };
            let price_label = gtk4::Label::builder().label(&price_text).build();
            price_label.add_css_class("dim-label");

            let button = gtk4::Button::with_label(tr(lang, TextKey::ActionBuy));
            button.set_halign(gtk4::Align::Center);
            {
                let item_id = item.id.clone();
                let category = item.category;
                let settings_state = Rc::clone(&self.settings_state);
                let toast_overlay = self.toast_overlay.clone();
                let on_changed = Rc::clone(&self.on_changed);
                button.connect_clicked(move |_| {
                    let resp = whiskers_ipc::send_request(&IpcRequest::BuyItem {
                        category: Some(category),
                        item_id: item_id.clone(),
                    });
                    if let Ok(IpcResponse::Error { .. }) = resp {
                        let l = settings_state.borrow().language;
                        toast_overlay.add_toast(adw::Toast::new(tr(
                            l,
                            TextKey::ToastNotEnoughCoins,
                        )));
                    }
                    on_changed();
                });
            }

            // --- Hover try-on controller (debounced leave prevents gap flicker between cards) ---
            {
                let motion = gtk4::EventControllerMotion::new();
                let tab_enter = self.clone();
                let item_enter = item.clone();
                motion.connect_enter(move |_, _, _| {
                    tab_enter.cancel_hover_leave_timer();
                    *tab_enter.hovered_item.borrow_mut() = Some(item_enter.clone());
                    let cur_lang = tab_enter.last_lang.get();
                    tab_enter.update_main_preview(cur_lang);
                });

                let tab_leave = self.clone();
                let leave_cat = item.category;
                let leave_id = item.id.clone();
                motion.connect_leave(move |_| {
                    tab_leave.cancel_hover_leave_timer();
                    let tab_timeout = tab_leave.clone();
                    let expected_id = leave_id.clone();
                    let source_id = glib::timeout_add_local_once(
                        Duration::from_millis(HOVER_LEAVE_DEBOUNCE_MS),
                        move || {
                            *tab_timeout.hover_leave_timer.borrow_mut() = None;
                            let should_clear = tab_timeout
                                .hovered_item
                                .borrow()
                                .as_ref()
                                .map(|h| h.category == leave_cat && h.id == expected_id)
                                .unwrap_or(false);
                            if should_clear {
                                *tab_timeout.hovered_item.borrow_mut() = None;
                                let cur_lang = tab_timeout.last_lang.get();
                                tab_timeout.update_main_preview(cur_lang);
                            }
                        },
                    );
                    *tab_leave.hover_leave_timer.borrow_mut() = Some(source_id);
                });
                card_box.add_controller(motion);
            }

            card_box.append(&thumb_stage);
            card_box.append(&title_label);
            card_box.append(&price_label);
            card_box.append(&button);

            match item.category {
                ShopCategory::Outfit => {
                    has_outfits = true;
                    self.outfits_flow.insert(&card_box, -1);
                }
                ShopCategory::Accessory => {
                    has_accessories = true;
                    self.accessories_flow.insert(&card_box, -1);
                }
                ShopCategory::Color => {
                    has_colors = true;
                    self.colors_flow.insert(&card_box, -1);
                }
            }

            new_cards.push(ShopCard {
                item: item.clone(),
                card_box,
                thumb_picture,
                title_label,
                price_label,
                button,
            });
        }
        drop(assets);

        self.outfits_group.set_visible(has_outfits);
        self.accessories_group.set_visible(has_accessories);
        self.colors_group.set_visible(has_colors);
        self.wardrobe_hint_group.set_visible(catalog.is_empty());

        *self.rendered_catalog.borrow_mut() = catalog.to_vec();
        *self.cards.borrow_mut() = new_cards;
        self.refresh_card_thumbnails();
        self.apply_card_economy_states(lang);
    }

    pub(super) fn apply_card_economy_states(&self, lang: Language) {
        let economy = self.last_economy.borrow();
        let connected = self.last_connected.get();
        let char_id = self.settings_state.borrow().character_id.clone();

        for card in self.cards.borrow().iter() {
            card.title_label.set_label(card.item.display_name(lang));

            if let Some(eco) = economy.as_ref() {
                let owned = eco.owns(&char_id, &card.item);
                let equipped = eco.is_equipped(&char_id, &card.item);

                if equipped {
                    card.card_box.add_css_class("shop-card-equipped");
                    card.price_label
                        .set_label(tr(lang, TextKey::BadgeEquipped));
                    card.button.set_label(tr(lang, TextKey::BadgeEquipped));
                    card.button.set_sensitive(false);
                    card.button.remove_css_class("suggested-action");
                } else if owned {
                    card.card_box.remove_css_class("shop-card-equipped");
                    card.price_label.set_label("✓");
                    card.button.set_label(tr(lang, TextKey::ActionEquip));
                    card.button.set_sensitive(connected);
                    card.button.remove_css_class("suggested-action");
                } else {
                    card.card_box.remove_css_class("shop-card-equipped");
                    card.price_label
                        .set_label(&format!("🐟 {}", card.item.price));
                    card.button.set_label(&format!(
                        "{} ({})",
                        tr(lang, TextKey::ActionBuy),
                        card.item.price
                    ));
                    card.button
                        .set_sensitive(connected && eco.fish_coins >= card.item.price);
                    card.button.add_css_class("suggested-action");
                }
            } else {
                card.card_box.remove_css_class("shop-card-equipped");
                card.button.set_sensitive(false);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use whiskers_assets::RenderMode;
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
            render_mode: RenderMode::SpriteSheet,
            supports_wardrobe: false,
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

        let pl_cats = collect_character_categories(&chars, Language::Pl);
        assert_eq!(
            pl_cats.iter().map(|c| (c.id.as_str(), c.label.as_str())).collect::<Vec<_>>(),
            vec![
                ("cats", "Kocie"),
                ("linux_distros", "Dystrybucje Linuksa"),
                ("other", "Kotopodobne"),
            ]
        );

        let en_cats = collect_character_categories(&chars, Language::En);
        assert_eq!(
            en_cats.iter().map(|c| (c.id.as_str(), c.label.as_str())).collect::<Vec<_>>(),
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
}
