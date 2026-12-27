mod cards;

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::Once;
use std::sync::mpsc::{self, TryRecvError};
use std::time::{Duration, Instant};

use gtk4::glib;
use gtk4::prelude::*;
use libadwaita as adw;
use libadwaita::prelude::*;
use whiskers_assets::{CharacterSummary, SkinSummary, discover_character_summaries};
use whiskers_core::{
    CharacterLoadout, DEFAULT_CHARACTER_ID, DEFAULT_SKIN_ID, EconomyState, Language, PetSettings,
    ShopCategory, ShopItemInfo, TextKey, sanitize_character_name, tr,
};
use whiskers_ipc::IpcRequest;

use crate::care_tab::format_character_subtitle;
use crate::preview_loader::{PreviewAssetLoader, install_css_provider, rgba_to_texture};
use cards::{
    CharacterCategoryGroup, ShopCard, ThumbRenderKey, build_category_model, build_character_model,
    build_skin_model, character_dropdown_labels, characters_in_category,
    collect_character_categories, make_flow_box,
};

const MAIN_PREVIEW_SIZE: u32 = 160;
const PREVIEW_ANIM_INTERVAL_MS: u64 = 40;
const WARDROBE_CSS: &str = include_str!("styles/wardrobe.css");

static CSS_INIT: Once = Once::new();

fn install_wardrobe_css() {
    CSS_INIT.call_once(|| install_css_provider(WARDROBE_CSS));
}

#[derive(Clone, PartialEq, Eq)]
struct PreviewRenderKey {
    character_id: String,
    skin_id: String,
    outfit: String,
    accessory: String,
    color: String,
}

#[derive(Clone)]
pub struct ShopTab {
    pub root: gtk4::Box,
    // Sticky top preview header
    preview_picture: gtk4::Picture,
    preview_char_label: gtk4::Label,
    preview_skin_label: gtk4::Label,
    preview_status_stack: gtk4::Stack,
    preview_status_pill: gtk4::Label,
    preview_hint_label: gtk4::Label,
    coins_badge: gtk4::Label,
    // Scrollable selectors & shop grid
    character_group: adw::PreferencesGroup,
    category_row: adw::ComboRow,
    character_row: adw::ComboRow,
    skin_row: adw::ComboRow,
    name_row: adw::EntryRow,
    name_reset_btn: gtk4::Button,
    wardrobe_hint_row: adw::ActionRow,
    wardrobe_hint_group: adw::PreferencesGroup,
    characters: Rc<RefCell<Vec<CharacterSummary>>>,
    categories: Rc<RefCell<Vec<CharacterCategoryGroup>>>,
    active_category_chars: Rc<RefCell<Vec<CharacterSummary>>>,
    active_skins: Rc<RefCell<Vec<SkinSummary>>>,
    last_category_labels: Rc<RefCell<Vec<String>>>,
    last_char_labels: Rc<RefCell<Vec<String>>>,
    last_synced_name: Rc<RefCell<(String, Option<String>)>>,
    last_lang: Rc<Cell<Language>>,
    syncing: Rc<Cell<bool>>,
    outfits_group: adw::PreferencesGroup,
    outfits_flow: gtk4::FlowBox,
    accessories_group: adw::PreferencesGroup,
    accessories_flow: gtk4::FlowBox,
    colors_group: adw::PreferencesGroup,
    colors_flow: gtk4::FlowBox,
    rendered_catalog: Rc<RefCell<Vec<ShopItemInfo>>>,
    cards: Rc<RefCell<Vec<ShopCard>>>,
    // Preview asset cache, async loading & hover try-on state
    preview_loader: PreviewAssetLoader,
    pending_selection: Rc<Cell<u32>>,
    active_loadout: Rc<RefCell<CharacterLoadout>>,
    last_economy: Rc<RefCell<Option<EconomyState>>>,
    last_connected: Rc<Cell<bool>>,
    hovered_item: Rc<RefCell<Option<ShopItemInfo>>>,
    hover_leave_timer: Rc<RefCell<Option<glib::SourceId>>>,
    anim_start: Instant,
    anim_timer: Rc<RefCell<Option<glib::SourceId>>>,
    last_preview_key: Rc<RefCell<Option<PreviewRenderKey>>>,
    last_thumb_key: Rc<RefCell<Option<ThumbRenderKey>>>,
    settings_state: Rc<RefCell<PetSettings>>,
    toast_overlay: adw::ToastOverlay,
    on_changed: Rc<dyn Fn()>,
}

impl ShopTab {
    pub fn build(
        initial_lang: Language,
        settings_state: Rc<RefCell<PetSettings>>,
        toast_overlay: adw::ToastOverlay,
        on_changed: Rc<dyn Fn()>,
    ) -> Self {
        install_wardrobe_css();

        let initial_chars: Vec<CharacterSummary> = discover_character_summaries();
        let init_settings = settings_state.borrow().clone();
        let initial_selected_char = initial_chars
            .iter()
            .find(|c| c.id == init_settings.character_id)
            .or_else(|| initial_chars.iter().find(|c| c.id == DEFAULT_CHARACTER_ID))
            .or_else(|| initial_chars.first())
            .cloned();

        let initial_categories = collect_character_categories(&initial_chars, initial_lang);
        let initial_cat_idx = initial_selected_char
            .as_ref()
            .and_then(|ch| {
                initial_categories
                    .iter()
                    .position(|g| g.id == ch.category_id())
            })
            .unwrap_or(0);
        let initial_cat_id = initial_categories
            .get(initial_cat_idx)
            .map(|g| g.id.clone())
            .unwrap_or_default();
        let initial_cat_chars = characters_in_category(&initial_chars, &initial_cat_id);
        let initial_char_idx = initial_selected_char
            .as_ref()
            .and_then(|ch| initial_cat_chars.iter().position(|c| c.id == ch.id))
            .unwrap_or(0);
        let initial_skins: Vec<SkinSummary> = initial_cat_chars
            .get(initial_char_idx)
            .map(|c| c.skins.clone())
            .unwrap_or_default();
        let initial_skin_idx = initial_skins
            .iter()
            .position(|s| s.id == init_settings.skin_id)
            .unwrap_or(0);

        let initial_char_id = initial_cat_chars
            .get(initial_char_idx)
            .map(|c| c.id.clone())
            .unwrap_or_else(|| DEFAULT_CHARACTER_ID.to_string());
        let initial_skin_id = initial_skins
            .get(initial_skin_idx)
            .map(|s| s.id.clone())
            .unwrap_or_else(|| DEFAULT_SKIN_ID.to_string());

        let initial_custom_name = init_settings
            .custom_name(&initial_char_id)
            .map(str::to_string);
        let initial_category_labels: Vec<String> =
            initial_categories.iter().map(|g| g.label.clone()).collect();
        let initial_char_labels =
            character_dropdown_labels(&initial_cat_chars, &init_settings, initial_lang);
        let characters = Rc::new(RefCell::new(initial_chars));
        let categories = Rc::new(RefCell::new(initial_categories));
        let active_category_chars = Rc::new(RefCell::new(initial_cat_chars));
        let active_skins = Rc::new(RefCell::new(initial_skins));
        let last_category_labels = Rc::new(RefCell::new(initial_category_labels));
        let last_char_labels = Rc::new(RefCell::new(initial_char_labels));
        let last_synced_name = Rc::new(RefCell::new((
            initial_char_id.clone(),
            initial_custom_name.clone(),
        )));
        let last_lang = Rc::new(Cell::new(initial_lang));
        let syncing = Rc::new(Cell::new(false));
        let preview_loader = PreviewAssetLoader::new(initial_char_id.clone(), initial_skin_id);
        let pending_selection = Rc::new(Cell::new(0u32));
        let active_loadout = Rc::new(RefCell::new(CharacterLoadout::default()));
        let last_economy: Rc<RefCell<Option<EconomyState>>> = Rc::new(RefCell::new(None));
        let last_connected = Rc::new(Cell::new(false));
        let hovered_item: Rc<RefCell<Option<ShopItemInfo>>> = Rc::new(RefCell::new(None));
        let hover_leave_timer: Rc<RefCell<Option<glib::SourceId>>> = Rc::new(RefCell::new(None));
        let anim_start = Instant::now();
        let anim_timer: Rc<RefCell<Option<glib::SourceId>>> = Rc::new(RefCell::new(None));
        let last_preview_key: Rc<RefCell<Option<PreviewRenderKey>>> = Rc::new(RefCell::new(None));
        let last_thumb_key: Rc<RefCell<Option<ThumbRenderKey>>> = Rc::new(RefCell::new(None));

        // --- Pinned Top Preview Header ---
        let preview_picture = gtk4::Picture::builder()
            .can_shrink(false)
            .halign(gtk4::Align::Center)
            .valign(gtk4::Align::Center)
            .build();
        preview_picture.set_size_request(MAIN_PREVIEW_SIZE as i32, MAIN_PREVIEW_SIZE as i32);

        let preview_stage = gtk4::Box::builder()
            .orientation(gtk4::Orientation::Vertical)
            .halign(gtk4::Align::Center)
            .valign(gtk4::Align::Center)
            .build();
        preview_stage.add_css_class("wardrobe-preview-stage");
        preview_stage.append(&preview_picture);

        let initial_default_char_name = active_category_chars
            .borrow()
            .get(initial_char_idx)
            .map(|c| c.display_name(initial_lang.code()).to_string())
            .unwrap_or_default();
        let initial_char_name = initial_custom_name
            .clone()
            .unwrap_or_else(|| initial_default_char_name.clone());
        let initial_skin_name = active_skins
            .borrow()
            .get(initial_skin_idx)
            .map(|s| s.display_name(initial_lang.code()).to_string())
            .unwrap_or_default();
        let initial_subtitle = format_character_subtitle(
            &initial_default_char_name,
            &initial_char_name,
            &initial_skin_name,
        );

        let preview_char_label = gtk4::Label::builder()
            .label(&initial_char_name)
            .xalign(0.0)
            .wrap(true)
            .build();
        preview_char_label.add_css_class("title-2");

        let preview_skin_label = gtk4::Label::builder()
            .label(&initial_subtitle)
            .xalign(0.0)
            .wrap(true)
            .build();
        preview_skin_label.add_css_class("dim-label");

        let preview_status_pill = gtk4::Label::builder()
            .halign(gtk4::Align::Start)
            .valign(gtk4::Align::Center)
            .ellipsize(gtk4::pango::EllipsizeMode::End)
            .build();
        preview_status_pill.add_css_class("wardrobe-preview-pill");

        let preview_hint_label = gtk4::Label::builder()
            .label(tr(initial_lang, TextKey::PreviewHoverHint))
            .xalign(0.0)
            .valign(gtk4::Align::Center)
            .wrap(true)
            .build();
        preview_hint_label.add_css_class("dim-label");
        preview_hint_label.add_css_class("caption");

        let preview_status_stack = gtk4::Stack::builder()
            .vhomogeneous(true)
            .hhomogeneous(false)
            .transition_type(gtk4::StackTransitionType::Crossfade)
            .transition_duration(120)
            .halign(gtk4::Align::Fill)
            .build();
        preview_status_stack.add_named(&preview_hint_label, Some("hint"));
        preview_status_stack.add_named(&preview_status_pill, Some("preview"));
        preview_status_stack.set_visible_child_name("hint");

        let coins_badge = gtk4::Label::builder()
            .label("🐟 50")
            .halign(gtk4::Align::Start)
            .tooltip_text(tr(initial_lang, TextKey::LabelFishCoins))
            .build();
        coins_badge.add_css_class("wardrobe-coins-pill");

        let preview_meta = gtk4::Box::builder()
            .orientation(gtk4::Orientation::Vertical)
            .spacing(6)
            .valign(gtk4::Align::Center)
            .hexpand(true)
            .build();
        preview_meta.append(&preview_char_label);
        preview_meta.append(&preview_skin_label);
        preview_meta.append(&coins_badge);
        preview_meta.append(&preview_status_stack);

        let preview_card = gtk4::Box::builder()
            .orientation(gtk4::Orientation::Horizontal)
            .spacing(16)
            .margin_top(12)
            .margin_bottom(10)
            .margin_start(16)
            .margin_end(16)
            .build();
        preview_card.add_css_class("card");
        preview_card.add_css_class("wardrobe-preview-bar");
        preview_card.append(&preview_stage);
        preview_card.append(&preview_meta);

        let preview_clamp = adw::Clamp::builder()
            .maximum_size(640)
            .child(&preview_card)
            .build();

        let header_separator = gtk4::Separator::new(gtk4::Orientation::Horizontal);

        // --- Category -> Character -> Skin selector group ---
        let character_group = adw::PreferencesGroup::builder()
            .title(glib::markup_escape_text(tr(
                initial_lang,
                TextKey::SectionCharacter,
            )))
            .build();

        let category_model = build_category_model(&categories.borrow());
        let category_row = adw::ComboRow::builder()
            .title(tr(initial_lang, TextKey::LabelCategory))
            .model(&category_model)
            .selected(initial_cat_idx as u32)
            .build();
        category_row.set_sensitive(categories.borrow().len() > 1);

        let char_model = build_character_model(&last_char_labels.borrow());
        let character_row = adw::ComboRow::builder()
            .title(tr(initial_lang, TextKey::LabelCharacter))
            .model(&char_model)
            .selected(initial_char_idx as u32)
            .build();

        let skin_model = build_skin_model(&active_skins.borrow(), initial_lang);
        let skin_row = adw::ComboRow::builder()
            .title(tr(initial_lang, TextKey::LabelSkin))
            .model(&skin_model)
            .selected(initial_skin_idx as u32)
            .build();
        skin_row.set_sensitive(active_skins.borrow().len() > 1);

        let name_row = adw::EntryRow::builder()
            .title(tr(initial_lang, TextKey::LabelCharacterName))
            .show_apply_button(true)
            .build();
        name_row.set_text(initial_custom_name.as_deref().unwrap_or(""));

        let name_reset_btn = gtk4::Button::builder()
            .icon_name("edit-undo-symbolic")
            .tooltip_text(tr(initial_lang, TextKey::ActionResetName))
            .valign(gtk4::Align::Center)
            .visible(initial_custom_name.is_some())
            .build();
        name_reset_btn.add_css_class("flat");
        name_row.add_suffix(&name_reset_btn);

        character_group.add(&category_row);
        character_group.add(&character_row);
        character_group.add(&skin_row);
        character_group.add(&name_row);

        // --- Optional notice when active character has no wardrobe items ---
        let wardrobe_hint_group = adw::PreferencesGroup::new();
        let wardrobe_hint_row = adw::ActionRow::builder()
            .title(tr(initial_lang, TextKey::WardrobeUnsupportedHint))
            .build();
        wardrobe_hint_row.add_prefix(&gtk4::Image::from_icon_name(
            "dialog-information-symbolic",
        ));
        wardrobe_hint_group.add(&wardrobe_hint_row);
        wardrobe_hint_group.set_visible(false);

        // --- Dynamic Wardrobe & Shop sections ---
        let outfits_group = adw::PreferencesGroup::builder()
            .title(glib::markup_escape_text(tr(
                initial_lang,
                TextKey::SectionShopOutfits,
            )))
            .build();
        let outfits_flow = make_flow_box();
        outfits_group.add(&outfits_flow);

        let accessories_group = adw::PreferencesGroup::builder()
            .title(glib::markup_escape_text(tr(
                initial_lang,
                TextKey::SectionShopAccessories,
            )))
            .build();
        let accessories_flow = make_flow_box();
        accessories_group.add(&accessories_flow);

        let colors_group = adw::PreferencesGroup::builder()
            .title(glib::markup_escape_text(tr(
                initial_lang,
                TextKey::SectionShopColors,
            )))
            .build();
        let colors_flow = make_flow_box();
        colors_group.add(&colors_flow);

        let content = gtk4::Box::builder()
            .orientation(gtk4::Orientation::Vertical)
            .spacing(18)
            .margin_top(14)
            .margin_bottom(24)
            .margin_start(16)
            .margin_end(16)
            .build();
        content.append(&character_group);
        content.append(&wardrobe_hint_group);
        content.append(&outfits_group);
        content.append(&accessories_group);
        content.append(&colors_group);

        let clamp = adw::Clamp::builder()
            .maximum_size(640)
            .child(&content)
            .build();
        let scroll = gtk4::ScrolledWindow::builder()
            .hscrollbar_policy(gtk4::PolicyType::Never)
            .vexpand(true)
            .child(&clamp)
            .build();

        let root = gtk4::Box::builder()
            .orientation(gtk4::Orientation::Vertical)
            .spacing(0)
            .build();
        root.append(&preview_clamp);
        root.append(&header_separator);
        root.append(&scroll);

        let tab = Self {
            root,
            preview_picture,
            preview_char_label,
            preview_skin_label,
            preview_status_stack,
            preview_status_pill,
            preview_hint_label,
            coins_badge,
            character_group,
            category_row: category_row.clone(),
            character_row: character_row.clone(),
            skin_row: skin_row.clone(),
            name_row: name_row.clone(),
            name_reset_btn: name_reset_btn.clone(),
            wardrobe_hint_row,
            wardrobe_hint_group,
            characters,
            categories,
            active_category_chars,
            active_skins,
            last_category_labels,
            last_char_labels,
            last_synced_name,
            last_lang,
            syncing,
            outfits_group,
            outfits_flow,
            accessories_group,
            accessories_flow,
            colors_group,
            colors_flow,
            rendered_catalog: Rc::new(RefCell::new(Vec::new())),
            cards: Rc::new(RefCell::new(Vec::new())),
            preview_loader,
            pending_selection,
            active_loadout,
            last_economy,
            last_connected,
            hovered_item,
            hover_leave_timer,
            anim_start,
            anim_timer,
            last_preview_key,
            last_thumb_key,
            settings_state,
            toast_overlay,
            on_changed,
        };

        // --- Wire Category -> Character -> Skin selectors (non-blocking IPC + async preview load) ---
        {
            let tab_ref = tab.clone();
            category_row.connect_selected_notify(move |row| {
                if tab_ref.syncing.get() {
                    return;
                }
                let chosen_cat_id = {
                    let cats = tab_ref.categories.borrow();
                    let Some(cat) = cats.get(row.selected() as usize) else {
                        return;
                    };
                    cat.id.clone()
                };
                let (new_cat_chars, next_labels, chosen_idx, chosen_char) = {
                    let all_chars = tab_ref.characters.borrow();
                    let filtered = characters_in_category(&all_chars, &chosen_cat_id);
                    if filtered.is_empty() {
                        return;
                    }
                    let st = tab_ref.settings_state.borrow();
                    let labels =
                        character_dropdown_labels(&filtered, &st, st.resolved_language());
                    let idx = filtered
                        .iter()
                        .position(|c| c.id == st.character_id)
                        .unwrap_or(0);
                    let chosen = filtered[idx].clone();
                    (filtered, labels, idx, chosen)
                };

                tab_ref.syncing.set(true);
                *tab_ref.active_category_chars.borrow_mut() = new_cat_chars;
                *tab_ref.last_char_labels.borrow_mut() = next_labels.clone();
                let char_model = build_character_model(&next_labels);
                tab_ref.character_row.set_model(Some(&char_model));
                tab_ref.character_row.set_selected(chosen_idx as u32);
                tab_ref.syncing.set(false);

                tab_ref.apply_user_character_selection(&chosen_char);
            });
        }

        {
            let tab_ref = tab.clone();
            character_row.connect_selected_notify(move |row| {
                if tab_ref.syncing.get() {
                    return;
                }
                let chosen = {
                    let chars = tab_ref.active_category_chars.borrow();
                    let Some(c) = chars.get(row.selected() as usize) else {
                        return;
                    };
                    c.clone()
                };
                tab_ref.apply_user_character_selection(&chosen);
            });
        }

        {
            let tab_ref = tab.clone();
            skin_row.connect_selected_notify(move |row| {
                if tab_ref.syncing.get() {
                    return;
                }
                let (char_id, skin_id, default_char_name, display_name, skin_name) = {
                    let skins = tab_ref.active_skins.borrow();
                    let Some(chosen) = skins.get(row.selected() as usize) else {
                        return;
                    };
                    let st = tab_ref.settings_state.borrow();
                    let lang_code = st.resolved_language().code();
                    let chars = tab_ref.characters.borrow();
                    let default_char_name = chars
                        .iter()
                        .find(|c| c.id == st.character_id)
                        .map(|c| c.display_name(lang_code).to_string())
                        .unwrap_or_else(|| st.character_id.clone());
                    let display_name = st
                        .resolved_character_name(&st.character_id, &default_char_name)
                        .to_string();
                    (
                        st.character_id.clone(),
                        chosen.id.clone(),
                        default_char_name,
                        display_name,
                        chosen.display_name(lang_code).to_string(),
                    )
                };

                let subtitle =
                    format_character_subtitle(&default_char_name, &display_name, &skin_name);
                tab_ref.preview_skin_label.set_label(&subtitle);
                tab_ref
                    .settings_state
                    .borrow_mut()
                    .set_active_character_skin(char_id.clone(), skin_id.clone());

                tab_ref.request_preview_assets(&char_id, &skin_id);
                tab_ref.send_selection_ipc_async(IpcRequest::SelectSkin { skin_id });
            });
        }

        {
            let tab_ref = tab.clone();
            name_row.connect_apply(move |row| {
                if tab_ref.syncing.get() {
                    return;
                }
                let raw = row.text().to_string();
                let clean = sanitize_character_name(&raw);
                let (char_id, lang, had_custom) = {
                    let st = tab_ref.settings_state.borrow();
                    (
                        st.character_id.clone(),
                        st.resolved_language(),
                        st.custom_name(&st.character_id).is_some(),
                    )
                };
                tab_ref
                    .settings_state
                    .borrow_mut()
                    .set_custom_name(&char_id, clean.as_deref());
                *tab_ref.last_synced_name.borrow_mut() = (char_id.clone(), clean.clone());
                let normalized = clean.as_deref().unwrap_or("");
                if row.text().as_str() != normalized {
                    tab_ref.syncing.set(true);
                    row.set_text(normalized);
                    tab_ref.syncing.set(false);
                }
                tab_ref.name_reset_btn.set_visible(clean.is_some());
                let _ = whiskers_ipc::send_request(&IpcRequest::SetCharacterName {
                    character_id: char_id,
                    name: clean.clone(),
                });
                if clean.is_some() {
                    tab_ref
                        .toast_overlay
                        .add_toast(adw::Toast::new(tr(lang, TextKey::ToastNameSaved)));
                } else if had_custom {
                    tab_ref
                        .toast_overlay
                        .add_toast(adw::Toast::new(tr(lang, TextKey::ToastNameReset)));
                }
                (tab_ref.on_changed)();
            });
        }

        {
            let tab_ref = tab.clone();
            name_reset_btn.connect_clicked(move |_| {
                let (char_id, lang) = {
                    let st = tab_ref.settings_state.borrow();
                    (st.character_id.clone(), st.resolved_language())
                };
                tab_ref
                    .settings_state
                    .borrow_mut()
                    .set_custom_name(&char_id, None);
                *tab_ref.last_synced_name.borrow_mut() = (char_id.clone(), None);
                tab_ref.syncing.set(true);
                tab_ref.name_row.set_text("");
                tab_ref.syncing.set(false);
                tab_ref.name_reset_btn.set_visible(false);
                let _ = whiskers_ipc::send_request(&IpcRequest::SetCharacterName {
                    character_id: char_id,
                    name: None,
                });
                tab_ref
                    .toast_overlay
                    .add_toast(adw::Toast::new(tr(lang, TextKey::ToastNameReset)));
                (tab_ref.on_changed)();
            });
        }

        {
            let tab_ref = tab.clone();
            tab.root.connect_map(move |_| {
                tab_ref.tick_animated_previews();
                tab_ref.sync_anim_timer();
            });
        }
        {
            let tab_ref = tab.clone();
            tab.root.connect_unmap(move |_| {
                tab_ref.stop_anim_timer();
            });
        }

        let initial_catalog = tab
            .active_category_chars
            .borrow()
            .get(initial_char_idx)
            .map(|c| c.shop_catalog.clone())
            .unwrap_or_default();
        tab.rebuild_catalog_cards(&initial_catalog, initial_lang);
        tab.update_main_preview(initial_lang);
        tab
    }

    pub(super) fn anim_elapsed_secs(&self) -> f32 {
        self.anim_start.elapsed().as_secs_f32()
    }

    fn current_preview_loadout(&self) -> (String, String, String) {
        let loadout = self.active_loadout.borrow().clone();
        let hovered = self.hovered_item.borrow().clone();
        let mut outfit = loadout.outfit;
        let mut accessory = loadout.accessory;
        let mut color = loadout.color;
        if let Some(ref item) = hovered {
            match item.category {
                ShopCategory::Outfit => outfit = item.id.clone(),
                ShopCategory::Accessory => accessory = item.id.clone(),
                ShopCategory::Color => color = item.id.clone(),
            }
        }
        (outfit, accessory, color)
    }

    fn has_any_animated_preview(&self) -> bool {
        let assets = self.preview_loader.borrow_assets();
        let (outfit, accessory, color) = self.current_preview_loadout();
        assets.loadout_has_animated_tier(&outfit, &accessory, &color)
            || self.has_animated_card_thumbnails(&assets)
    }

    fn stop_anim_timer(&self) {
        if let Some(source_id) = self.anim_timer.borrow_mut().take() {
            source_id.remove();
        }
    }

    pub(super) fn sync_anim_timer(&self) {
        let should_run = self.root.is_mapped() && self.has_any_animated_preview();
        if should_run {
            if self.anim_timer.borrow().is_none() {
                let tab_ref = self.clone();
                let source_id = glib::timeout_add_local(
                    Duration::from_millis(PREVIEW_ANIM_INTERVAL_MS),
                    move || {
                        if !tab_ref.root.is_mapped() || !tab_ref.has_any_animated_preview() {
                            *tab_ref.anim_timer.borrow_mut() = None;
                            return glib::ControlFlow::Break;
                        }
                        tab_ref.tick_animated_previews();
                        glib::ControlFlow::Continue
                    },
                );
                *self.anim_timer.borrow_mut() = Some(source_id);
            }
        } else {
            self.stop_anim_timer();
        }
    }

    fn tick_animated_previews(&self) {
        let t = self.anim_elapsed_secs();
        let assets = self.preview_loader.borrow_assets();
        let (outfit, accessory, color) = self.current_preview_loadout();
        if assets.loadout_has_animated_tier(&outfit, &accessory, &color) {
            let rgba = assets.render_idle_rgba_at(
                &outfit,
                &accessory,
                &color,
                MAIN_PREVIEW_SIZE,
                MAIN_PREVIEW_SIZE,
                t,
            );
            let texture = rgba_to_texture(rgba, MAIN_PREVIEW_SIZE, MAIN_PREVIEW_SIZE);
            self.preview_picture.set_paintable(Some(&texture));
        }
        self.tick_animated_card_thumbnails(&assets, t);
    }

    pub fn has_pending_selection(&self) -> bool {
        self.pending_selection.get() > 0
    }

    fn cancel_hover_leave_timer(&self) {
        if let Some(source_id) = self.hover_leave_timer.borrow_mut().take() {
            source_id.remove();
        }
    }

    fn send_selection_ipc_async(&self, req: IpcRequest) {
        self.pending_selection
            .set(self.pending_selection.get().saturating_add(1));
        let (tx, rx) = mpsc::channel::<()>();
        std::thread::spawn(move || {
            let _ = whiskers_ipc::send_request(&req);
            let _ = tx.send(());
        });

        let pending_selection = Rc::clone(&self.pending_selection);
        let on_changed = Rc::clone(&self.on_changed);
        glib::timeout_add_local(Duration::from_millis(16), move || match rx.try_recv() {
            Ok(()) | Err(TryRecvError::Disconnected) => {
                pending_selection.set(pending_selection.get().saturating_sub(1));
                on_changed();
                glib::ControlFlow::Break
            }
            Err(TryRecvError::Empty) => glib::ControlFlow::Continue,
        });
    }

    fn apply_user_character_selection(&self, chosen: &CharacterSummary) {
        let (char_id, default_char_name, custom_name, target_skin, default_skin, new_skins, new_catalog, lang) = {
            let st = self.settings_state.borrow();
            let lang = st.resolved_language();
            let target_skin = st
                .remembered_skin(&chosen.id)
                .filter(|saved| chosen.skins.iter().any(|s| s.id == *saved))
                .map(str::to_string)
                .unwrap_or_else(|| chosen.default_skin.clone());
            (
                chosen.id.clone(),
                chosen.display_name(lang.code()).to_string(),
                st.custom_name(&chosen.id).map(str::to_string),
                target_skin,
                chosen.default_skin.clone(),
                chosen.skins.clone(),
                chosen.shop_catalog.clone(),
                lang,
            )
        };

        self.syncing.set(true);
        *self.active_skins.borrow_mut() = new_skins.clone();
        let new_model = build_skin_model(&new_skins, lang);
        let sel_skin_idx = new_skins
            .iter()
            .position(|s| s.id == target_skin)
            .or_else(|| new_skins.iter().position(|s| s.id == default_skin))
            .unwrap_or(0);
        let resolved_skin_id = new_skins
            .get(sel_skin_idx)
            .map(|s| s.id.clone())
            .unwrap_or(target_skin);
        let skin_name = new_skins
            .get(sel_skin_idx)
            .map(|s| s.display_name(lang.code()).to_string())
            .unwrap_or_default();
        self.skin_row.set_model(Some(&new_model));
        self.skin_row.set_selected(sel_skin_idx as u32);
        self.skin_row.set_sensitive(new_skins.len() > 1);
        *self.last_synced_name.borrow_mut() = (char_id.clone(), custom_name.clone());
        self.name_row
            .set_text(custom_name.as_deref().unwrap_or(""));
        self.name_reset_btn.set_visible(custom_name.is_some());
        self.syncing.set(false);

        let display_name = custom_name
            .clone()
            .unwrap_or_else(|| default_char_name.clone());
        let subtitle = format_character_subtitle(&default_char_name, &display_name, &skin_name);
        self.preview_char_label.set_label(&display_name);
        self.preview_skin_label.set_label(&subtitle);
        {
            let mut st = self.settings_state.borrow_mut();
            let prev_char = st.character_id.clone();
            let prev_skin = st.skin_id.clone();
            st.remember_skin(&prev_char, &prev_skin);
            st.set_active_character_skin(char_id.clone(), resolved_skin_id.clone());
        }

        // Immediately reflect the target character's remembered wardrobe loadout
        // so the preview & thumbnails never flash the previous character's items.
        if let Some(eco) = self.last_economy.borrow().as_ref() {
            *self.active_loadout.borrow_mut() = eco.loadout(&char_id);
        }

        // Immediately kick off non-blocking preview asset loading and update cards.
        self.request_preview_assets(&char_id, &resolved_skin_id);
        if *self.rendered_catalog.borrow() != new_catalog {
            self.rebuild_catalog_cards(&new_catalog, lang);
        }

        self.send_selection_ipc_async(IpcRequest::SelectCharacter {
            character_id: char_id,
            skin_id: Some(resolved_skin_id),
        });
    }

    /// Re-scans character & skin packs from disk (invoked automatically when opening the tab).
    pub fn refresh_characters(&self) {
        let fresh: Vec<CharacterSummary> = discover_character_summaries();
        let unchanged = {
            let prev = self.characters.borrow();
            prev.len() == fresh.len()
                && prev.iter().zip(fresh.iter()).all(|(a, b)| {
                    a.id == b.id
                        && a.name == b.name
                        && a.category == b.category
                        && a.category_pl == b.category_pl
                        && a.category_en == b.category_en
                        && a.skins.len() == b.skins.len()
                        && a.skins
                            .iter()
                            .zip(b.skins.iter())
                            .all(|(sa, sb)| sa.id == sb.id && sa.name == sb.name)
                })
        };
        if unchanged {
            return;
        }

        let st = self.settings_state.borrow().clone();
        let lang = st.resolved_language();
        let selected_char = fresh
            .iter()
            .find(|c| c.id == st.character_id)
            .or_else(|| fresh.iter().find(|c| c.id == DEFAULT_CHARACTER_ID))
            .or_else(|| fresh.first())
            .cloned();
        let next_cats = collect_character_categories(&fresh, lang);
        let cat_idx = selected_char
            .as_ref()
            .and_then(|ch| next_cats.iter().position(|g| g.id == ch.category_id()))
            .unwrap_or(0);
        let cat_id = next_cats
            .get(cat_idx)
            .map(|g| g.id.clone())
            .unwrap_or_default();
        let cat_chars = characters_in_category(&fresh, &cat_id);
        let char_idx = selected_char
            .as_ref()
            .and_then(|ch| cat_chars.iter().position(|c| c.id == ch.id))
            .unwrap_or(0);
        let skins = cat_chars
            .get(char_idx)
            .map(|c| c.skins.clone())
            .unwrap_or_default();
        let skin_idx = skins
            .iter()
            .position(|s| s.id == st.skin_id)
            .unwrap_or(0);

        self.syncing.set(true);
        *self.characters.borrow_mut() = fresh;
        *self.categories.borrow_mut() = next_cats.clone();
        *self.active_category_chars.borrow_mut() = cat_chars.clone();
        *self.active_skins.borrow_mut() = skins.clone();
        let next_cat_labels: Vec<String> = next_cats.iter().map(|g| g.label.clone()).collect();
        *self.last_category_labels.borrow_mut() = next_cat_labels;
        let cat_model = build_category_model(&next_cats);
        self.category_row.set_model(Some(&cat_model));
        self.category_row.set_selected(cat_idx as u32);
        self.category_row.set_sensitive(next_cats.len() > 1);
        let next_labels = character_dropdown_labels(&cat_chars, &st, lang);
        *self.last_char_labels.borrow_mut() = next_labels.clone();
        let char_model = build_character_model(&next_labels);
        self.character_row.set_model(Some(&char_model));
        self.character_row.set_selected(char_idx as u32);
        let skin_model = build_skin_model(&skins, lang);
        self.skin_row.set_model(Some(&skin_model));
        self.skin_row.set_selected(skin_idx as u32);
        self.skin_row.set_sensitive(skins.len() > 1);
        self.syncing.set(false);
        (self.on_changed)();
    }

    /// Ensures preview assets for `(character_id, skin_id)` are active.
    fn request_preview_assets(&self, character_id: &str, skin_id: &str) {
        if self.preview_loader.loaded_key().0 != character_id {
            self.cancel_hover_leave_timer();
            *self.hovered_item.borrow_mut() = None;
        }
        let tab_ref = self.clone();
        self.preview_loader
            .request(character_id, skin_id, move |char_changed| {
                *tab_ref.last_preview_key.borrow_mut() = None;
                *tab_ref.last_thumb_key.borrow_mut() = None;
                let lang = tab_ref.last_lang.get();
                if char_changed {
                    // Rebuild cards so accessory icons / color swatches match the newly loaded character assets.
                    let catalog = tab_ref.rendered_catalog.borrow().clone();
                    tab_ref.rebuild_catalog_cards(&catalog, lang);
                } else {
                    tab_ref.refresh_card_thumbnails();
                }
                tab_ref.update_main_preview(lang);
            });
    }

    fn update_main_preview(&self, lang: Language) {
        let loadout = self.active_loadout.borrow().clone();
        let hovered = self.hovered_item.borrow().clone();

        let mut outfit = loadout.outfit;
        let mut accessory = loadout.accessory;
        let mut color = loadout.color;

        if let Some(ref item) = hovered {
            match item.category {
                ShopCategory::Outfit => outfit = item.id.clone(),
                ShopCategory::Accessory => accessory = item.id.clone(),
                ShopCategory::Color => color = item.id.clone(),
            }
            self.preview_status_pill.set_label(&format!(
                "{}: {}",
                tr(lang, TextKey::PreviewLabel),
                item.display_name(lang)
            ));
            self.preview_status_stack.set_visible_child_name("preview");
        } else {
            self.preview_hint_label
                .set_label(tr(lang, TextKey::PreviewHoverHint));
            self.preview_status_stack.set_visible_child_name("hint");
        }

        let (char_id, skin_id) = self.preview_loader.loaded_key();
        let render_key = PreviewRenderKey {
            character_id: char_id,
            skin_id,
            outfit: outfit.clone(),
            accessory: accessory.clone(),
            color: color.clone(),
        };
        if self.last_preview_key.borrow().as_ref() == Some(&render_key) {
            return;
        }

        let rgba = self.preview_loader.borrow_assets().render_idle_rgba_at(
            &outfit,
            &accessory,
            &color,
            MAIN_PREVIEW_SIZE,
            MAIN_PREVIEW_SIZE,
            self.anim_elapsed_secs(),
        );
        let texture = rgba_to_texture(rgba, MAIN_PREVIEW_SIZE, MAIN_PREVIEW_SIZE);
        self.preview_picture.set_paintable(Some(&texture));
        *self.last_preview_key.borrow_mut() = Some(render_key);
        self.sync_anim_timer();
    }

    pub fn sync(
        &self,
        lang: Language,
        settings: &PetSettings,
        economy: Option<&EconomyState>,
        live_catalog: Option<&[ShopItemInfo]>,
        connected: bool,
    ) {
        self.character_group.set_title(&glib::markup_escape_text(tr(
            lang,
            TextKey::SectionCharacter,
        )));
        self.category_row
            .set_title(tr(lang, TextKey::LabelCategory));
        self.character_row
            .set_title(tr(lang, TextKey::LabelCharacter));
        self.skin_row.set_title(tr(lang, TextKey::LabelSkin));
        self.name_row
            .set_title(tr(lang, TextKey::LabelCharacterName));
        self.name_reset_btn
            .set_tooltip_text(Some(tr(lang, TextKey::ActionResetName)));
        self.wardrobe_hint_row
            .set_title(tr(lang, TextKey::WardrobeUnsupportedHint));

        self.coins_badge
            .set_tooltip_text(Some(tr(lang, TextKey::LabelFishCoins)));
        self.outfits_group.set_title(&glib::markup_escape_text(tr(
            lang,
            TextKey::SectionShopOutfits,
        )));
        self.accessories_group
            .set_title(&glib::markup_escape_text(tr(
                lang,
                TextKey::SectionShopAccessories,
            )));
        self.colors_group.set_title(&glib::markup_escape_text(tr(
            lang,
            TextKey::SectionShopColors,
        )));

        let lang_changed = self.last_lang.get() != lang;
        if lang_changed {
            self.last_lang.set(lang);
        }

        // Keep Category -> Character -> Skin dropdowns synchronized with live daemon settings & language.
        let all_chars = self.characters.borrow();
        let target_char = all_chars
            .iter()
            .find(|c| c.id == settings.character_id)
            .or_else(|| all_chars.iter().find(|c| c.id == DEFAULT_CHARACTER_ID))
            .or_else(|| all_chars.first())
            .cloned();

        let next_cats = collect_character_categories(&all_chars, lang);
        let next_cat_labels: Vec<String> = next_cats.iter().map(|g| g.label.clone()).collect();
        let cat_labels_changed = *self.last_category_labels.borrow() != next_cat_labels;
        let target_cat_idx = target_char
            .as_ref()
            .and_then(|ch| next_cats.iter().position(|g| g.id == ch.category_id()))
            .unwrap_or(0);
        let target_cat_id = next_cats
            .get(target_cat_idx)
            .map(|g| g.id.clone())
            .unwrap_or_default();
        let cat_changed = self.category_row.selected() != target_cat_idx as u32;

        let next_cat_chars = characters_in_category(&all_chars, &target_cat_id);
        let target_char_idx = target_char
            .as_ref()
            .and_then(|ch| next_cat_chars.iter().position(|c| c.id == ch.id))
            .unwrap_or(0);
        let cat_chars_changed = self.active_category_chars.borrow().len() != next_cat_chars.len()
            || self
                .active_category_chars
                .borrow()
                .iter()
                .zip(next_cat_chars.iter())
                .any(|(a, b)| a.id != b.id);
        let char_changed = cat_chars_changed || self.character_row.selected() != target_char_idx as u32;

        let next_char_labels = character_dropdown_labels(&next_cat_chars, settings, lang);
        let char_labels_changed = *self.last_char_labels.borrow() != next_char_labels;

        self.syncing.set(true);
        if lang_changed || cat_labels_changed {
            *self.categories.borrow_mut() = next_cats.clone();
            *self.last_category_labels.borrow_mut() = next_cat_labels;
            let cat_model = build_category_model(&next_cats);
            self.category_row.set_model(Some(&cat_model));
            self.category_row.set_selected(target_cat_idx as u32);
        } else if cat_changed {
            self.category_row.set_selected(target_cat_idx as u32);
        }
        self.category_row
            .set_sensitive(connected && next_cats.len() > 1);

        if lang_changed || cat_chars_changed || char_labels_changed {
            *self.active_category_chars.borrow_mut() = next_cat_chars.clone();
            *self.last_char_labels.borrow_mut() = next_char_labels.clone();
            let char_model = build_character_model(&next_char_labels);
            self.character_row.set_model(Some(&char_model));
            self.character_row.set_selected(target_char_idx as u32);
        } else if char_changed {
            self.character_row.set_selected(target_char_idx as u32);
        }

        let fallback_catalog = next_cat_chars
            .get(target_char_idx)
            .map(|c| c.shop_catalog.clone())
            .unwrap_or_default();

        let mut resolved_char_id = settings.character_id.clone();
        let mut resolved_skin_id = settings.skin_id.clone();

        if let Some(chosen_char) = next_cat_chars.get(target_char_idx) {
            resolved_char_id = chosen_char.id.clone();
            let default_char_name = chosen_char.display_name(lang.code());
            let display_char_name =
                settings.resolved_character_name(&chosen_char.id, default_char_name);
            self.preview_char_label.set_label(display_char_name);

            let needs_skin_model_rebuild = lang_changed
                || char_changed
                || self.active_skins.borrow().len() != chosen_char.skins.len()
                || self
                    .active_skins
                    .borrow()
                    .iter()
                    .zip(chosen_char.skins.iter())
                    .any(|(a, b)| a.id != b.id);

            let target_skin_idx = chosen_char
                .skins
                .iter()
                .position(|s| s.id == settings.skin_id)
                .or_else(|| {
                    chosen_char
                        .skins
                        .iter()
                        .position(|s| s.id == chosen_char.default_skin)
                })
                .or_else(|| {
                    chosen_char
                        .skins
                        .iter()
                        .position(|s| s.id == DEFAULT_SKIN_ID)
                })
                .unwrap_or(0);

            let skin_name = if let Some(chosen_skin) = chosen_char.skins.get(target_skin_idx) {
                resolved_skin_id = chosen_skin.id.clone();
                chosen_skin.display_name(lang.code())
            } else {
                ""
            };
            let subtitle =
                format_character_subtitle(default_char_name, display_char_name, skin_name);
            self.preview_skin_label.set_label(&subtitle);

            if needs_skin_model_rebuild {
                *self.active_skins.borrow_mut() = chosen_char.skins.clone();
                let skin_model = build_skin_model(&chosen_char.skins, lang);
                self.skin_row.set_model(Some(&skin_model));
                self.skin_row.set_selected(target_skin_idx as u32);
            } else if self.skin_row.selected() != target_skin_idx as u32 {
                self.skin_row.set_selected(target_skin_idx as u32);
            }
            self.skin_row
                .set_sensitive(connected && chosen_char.skins.len() > 1);
        }
        self.character_row
            .set_sensitive(connected && !next_cat_chars.is_empty());

        let live_custom_name = settings
            .custom_name(&resolved_char_id)
            .map(str::to_string);
        let next_name_key = (resolved_char_id.clone(), live_custom_name.clone());
        if *self.last_synced_name.borrow() != next_name_key {
            *self.last_synced_name.borrow_mut() = next_name_key;
            self.name_row
                .set_text(live_custom_name.as_deref().unwrap_or(""));
        }
        self.name_reset_btn.set_visible(live_custom_name.is_some());
        self.name_row.set_sensitive(connected);
        self.syncing.set(false);
        drop(all_chars);

        // Request cached/async idle preview assets whenever active character or skin changes.
        self.request_preview_assets(&resolved_char_id, &resolved_skin_id);

        // Sync active loadout & cached economy snapshot.
        self.last_connected.set(connected);
        *self.last_economy.borrow_mut() = economy.cloned();
        if let Some(eco) = economy {
            self.coins_badge
                .set_label(&format!("🐟 {}", eco.fish_coins));
            *self.active_loadout.borrow_mut() = eco.loadout(&resolved_char_id);
        } else {
            self.coins_badge.set_label("🐟 —");
        }

        // Rebuild dynamic shop cards whenever the active character's catalog changes.
        let effective_catalog: &[ShopItemInfo] = if self.has_pending_selection() {
            &fallback_catalog
        } else {
            live_catalog.unwrap_or(&fallback_catalog)
        };
        let catalog_changed = *self.rendered_catalog.borrow() != effective_catalog;
        if catalog_changed {
            self.rebuild_catalog_cards(effective_catalog, lang);
        } else {
            self.refresh_card_thumbnails();
            self.apply_card_economy_states(lang);
        }

        self.update_main_preview(lang);
    }
}
