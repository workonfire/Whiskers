mod widgets;

use std::cell::{Cell, RefCell};
use std::ops::Deref;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::Once;
use std::time::Instant;

use gtk4::glib;
use gtk4::prelude::*;
use libadwaita as adw;
use libadwaita::prelude::*;
use whiskers_assets::{CharacterSummary, discover_character_summaries};
use whiskers_core::{
    ActionGroupStyle, ActionMode, CareSchema, CharacterLoadout, Language, MAX_CHARACTER_NAME_LEN,
    PetSettings, PetState, TextKey, sanitize_character_name, tr,
};
use whiskers_ipc::{IpcRequest, IpcResponse, PetSnapshot};

use crate::gtk_util::{clear_box_children, install_css_provider, rgba_to_texture};
use crate::preview_loader::{PreviewAnimTimer, PreviewAssetLoader, PreviewRenderKey};
use widgets::{
    ActionTile, NeedCard, ResolvedCharacterMeta, StripTile, apply_declarative_icon,
    find_character_care_schema, format_action_full_reason, format_action_subtitle,
    format_action_tooltip, resolve_character_meta, resolve_need_status,
};

const HERO_PORTRAIT_SIZE: u32 = 84;
const CARE_CSS: &str = include_str!("styles/care.css");

static CSS_INIT: Once = Once::new();

fn install_care_css() {
    CSS_INIT.call_once(|| install_css_provider(CARE_CSS));
}

#[derive(Clone, PartialEq)]
struct DynamicSchemaKey {
    character_id: String,
    language: Language,
    schema: CareSchema,
    root_dir: Option<PathBuf>,
}

impl DynamicSchemaKey {
    fn matches(
        &self,
        char_id: &str,
        lang: Language,
        schema: &CareSchema,
        char_root: Option<&Path>,
    ) -> bool {
        self.character_id == char_id
            && self.language == lang
            && self.root_dir.as_deref() == char_root
            && self.schema == *schema
    }
}

#[derive(Clone)]
struct DynamicNeedEntry {
    need_id: String,
    card: NeedCard,
}

#[derive(Clone)]
struct DynamicTileEntry {
    action_id: String,
    tile: ActionTile,
    icon_is_active: Cell<bool>,
}

#[derive(Clone)]
pub struct CareTab {
    inner: Rc<CareTabInner>,
}

impl Deref for CareTab {
    type Target = CareTabInner;

    fn deref(&self) -> &Self::Target {
        &self.inner
    }
}

pub struct CareTabInner {
    pub root: gtk4::ScrolledWindow,
    // Hero card
    portrait_picture: gtk4::Picture,
    hero_name_label: gtk4::Label,
    hero_skin_label: gtk4::Label,
    rename_btn: gtk4::MenuButton,
    rename_title_label: gtk4::Label,
    rename_reset_btn: gtk4::Button,
    rename_save_btn: gtk4::Button,
    hero_state_pill: gtk4::Label,
    hero_coins_pill: gtk4::Label,
    hero_wellbeing_pill: gtk4::Label,
    hide_btn: gtk4::Button,
    // Dynamic needs & named action groups
    needs_group: adw::PreferencesGroup,
    needs_grid: gtk4::Grid,
    action_groups_box: gtk4::Box,
    dynamic_needs: RefCell<Vec<DynamicNeedEntry>>,
    dynamic_strip_tiles: RefCell<Vec<StripTile>>,
    dynamic_action_tiles: RefCell<Vec<DynamicTileEntry>>,
    built_schema_key: RefCell<Option<DynamicSchemaKey>>,
    on_changed: Rc<dyn Fn()>,
    // Fixed Desktop toy tiles (Laser, Yarn Ball, Cardboard Box)
    toys_group: adw::PreferencesGroup,
    laser_tile: ActionTile,
    ball_tile: ActionTile,
    box_tile: ActionTile,
    // Internal state & async portrait cache
    last_lang: Cell<Language>,
    characters: RefCell<Vec<CharacterSummary>>,
    preview_loader: PreviewAssetLoader,
    active_loadout: RefCell<CharacterLoadout>,
    anim_start: Instant,
    anim_timer: PreviewAnimTimer,
    last_render_key: RefCell<Option<PreviewRenderKey>>,
}

struct RenamePopoverWidgets {
    popover: gtk4::Popover,
    btn: gtk4::MenuButton,
    title_label: gtk4::Label,
    entry: gtk4::Entry,
    reset_btn: gtk4::Button,
    save_btn: gtk4::Button,
}

struct HeroCardWidgets {
    card: gtk4::Box,
    portrait_picture: gtk4::Picture,
    name_label: gtk4::Label,
    skin_label: gtk4::Label,
    state_pill: gtk4::Label,
    coins_pill: gtk4::Label,
    wellbeing_pill: gtk4::Label,
    hide_btn: gtk4::Button,
}

struct ToysSectionWidgets {
    group: adw::PreferencesGroup,
    laser_tile: ActionTile,
    ball_tile: ActionTile,
    box_tile: ActionTile,
}

fn build_rename_popover(lang: Language, init_meta: &ResolvedCharacterMeta) -> RenamePopoverWidgets {
    let title_label = gtk4::Label::builder()
        .label(tr(lang, TextKey::ActionRenameCharacter))
        .xalign(0.0)
        .build();
    title_label.add_css_class("heading");

    let entry = gtk4::Entry::builder()
        .max_length(MAX_CHARACTER_NAME_LEN as i32)
        .width_chars(22)
        .placeholder_text(&init_meta.default_name)
        .text(init_meta.custom_name.as_deref().unwrap_or(""))
        .build();

    let reset_btn = gtk4::Button::builder()
        .label(tr(lang, TextKey::ActionResetName))
        .visible(init_meta.custom_name.is_some())
        .build();

    let save_btn = gtk4::Button::builder()
        .label(tr(lang, TextKey::ActionSave))
        .build();
    save_btn.add_css_class("suggested-action");

    let actions = gtk4::Box::builder()
        .orientation(gtk4::Orientation::Horizontal)
        .spacing(8)
        .halign(gtk4::Align::End)
        .build();
    actions.append(&reset_btn);
    actions.append(&save_btn);

    let rename_box = gtk4::Box::builder()
        .orientation(gtk4::Orientation::Vertical)
        .spacing(10)
        .margin_top(6)
        .margin_bottom(6)
        .margin_start(6)
        .margin_end(6)
        .build();
    rename_box.append(&title_label);
    rename_box.append(&entry);
    rename_box.append(&actions);

    let popover = gtk4::Popover::builder().child(&rename_box).build();

    let btn = gtk4::MenuButton::builder()
        .icon_name("document-edit-symbolic")
        .tooltip_text(tr(lang, TextKey::ActionRenameCharacter))
        .valign(gtk4::Align::Center)
        .popover(&popover)
        .build();
    btn.add_css_class("flat");
    btn.add_css_class("circular");
    btn.add_css_class("care-rename-btn");

    RenamePopoverWidgets {
        popover,
        btn,
        title_label,
        entry,
        reset_btn,
        save_btn,
    }
}

fn build_hero_card(
    lang: Language,
    init_meta: &ResolvedCharacterMeta,
    rename_btn: &gtk4::MenuButton,
) -> HeroCardWidgets {
    let portrait_picture = gtk4::Picture::builder()
        .can_shrink(false)
        .halign(gtk4::Align::Center)
        .valign(gtk4::Align::Center)
        .build();
    portrait_picture.set_size_request(HERO_PORTRAIT_SIZE as i32, HERO_PORTRAIT_SIZE as i32);

    let portrait_stage = gtk4::Box::builder()
        .orientation(gtk4::Orientation::Vertical)
        .halign(gtk4::Align::Center)
        .valign(gtk4::Align::Center)
        .build();
    portrait_stage.add_css_class("care-portrait-stage");
    portrait_stage.append(&portrait_picture);

    let name_label = gtk4::Label::builder()
        .label(&init_meta.display_name)
        .xalign(0.0)
        .ellipsize(gtk4::pango::EllipsizeMode::End)
        .build();
    name_label.add_css_class("title-2");

    let skin_label = gtk4::Label::builder()
        .label(&init_meta.subtitle)
        .xalign(0.0)
        .valign(gtk4::Align::Baseline)
        .ellipsize(gtk4::pango::EllipsizeMode::End)
        .visible(!init_meta.subtitle.is_empty())
        .build();
    skin_label.add_css_class("dim-label");
    skin_label.add_css_class("caption");

    let title_line = gtk4::Box::builder()
        .orientation(gtk4::Orientation::Horizontal)
        .spacing(6)
        .build();
    title_line.append(&name_label);
    title_line.append(rename_btn);
    title_line.append(&skin_label);

    let state_pill = gtk4::Label::builder()
        .label("—")
        .halign(gtk4::Align::Start)
        .ellipsize(gtk4::pango::EllipsizeMode::End)
        .build();
    state_pill.add_css_class("care-state-pill");

    let coins_pill = gtk4::Label::builder()
        .label("🐟 —")
        .halign(gtk4::Align::Start)
        .tooltip_text(tr(lang, TextKey::LabelFishCoins))
        .build();
    coins_pill.add_css_class("care-meta-pill");
    coins_pill.add_css_class("numeric");

    let wellbeing_pill = gtk4::Label::builder()
        .label("♥ —")
        .halign(gtk4::Align::Start)
        .ellipsize(gtk4::pango::EllipsizeMode::End)
        .build();
    wellbeing_pill.add_css_class("care-meta-pill");
    wellbeing_pill.add_css_class("numeric");

    let pills_row = gtk4::Box::builder()
        .orientation(gtk4::Orientation::Horizontal)
        .spacing(6)
        .build();
    pills_row.append(&coins_pill);
    pills_row.append(&wellbeing_pill);

    let hero_meta = gtk4::Box::builder()
        .orientation(gtk4::Orientation::Vertical)
        .spacing(6)
        .valign(gtk4::Align::Center)
        .hexpand(true)
        .build();
    hero_meta.append(&title_line);
    hero_meta.append(&state_pill);
    hero_meta.append(&pills_row);

    let hide_btn = gtk4::Button::builder()
        .icon_name("view-conceal-symbolic")
        .tooltip_text(tr(lang, TextKey::ActionHide))
        .valign(gtk4::Align::Start)
        .build();
    hide_btn.add_css_class("circular");
    hide_btn.add_css_class("flat");

    let card = gtk4::Box::builder()
        .orientation(gtk4::Orientation::Horizontal)
        .spacing(16)
        .build();
    card.add_css_class("card");
    card.add_css_class("care-hero-card");
    card.append(&portrait_stage);
    card.append(&hero_meta);
    card.append(&hide_btn);

    HeroCardWidgets {
        card,
        portrait_picture,
        name_label,
        skin_label,
        state_pill,
        coins_pill,
        wellbeing_pill,
        hide_btn,
    }
}

fn build_toys_section(lang: Language, on_changed: &Rc<dyn Fn()>) -> ToysSectionWidgets {
    let group = adw::PreferencesGroup::builder()
        .title(glib::markup_escape_text(tr(lang, TextKey::SectionToys)))
        .build();

    let laser_tile = ActionTile::build(
        "find-location-symbolic",
        tr(lang, TextKey::QuickTileLaser),
        tr(lang, TextKey::ToyStatusInactive),
    );
    let ball_tile = ActionTile::build(
        "applications-games-symbolic",
        tr(lang, TextKey::QuickTileYarn),
        tr(lang, TextKey::ActionThrowBall),
    );
    let box_tile = ActionTile::build(
        "package-x-generic-symbolic",
        tr(lang, TextKey::QuickTileBox),
        tr(lang, TextKey::ActionBoxOn),
    );

    let toys_box = gtk4::Box::builder()
        .orientation(gtk4::Orientation::Horizontal)
        .spacing(10)
        .homogeneous(true)
        .build();
    toys_box.append(&laser_tile.button);
    toys_box.append(&ball_tile.button);
    toys_box.append(&box_tile.button);
    group.add(&toys_box);

    let wire_toy = |button: &gtk4::Button, req: IpcRequest| {
        let on_changed = Rc::clone(on_changed);
        button.connect_clicked(move |_| {
            let _ = whiskers_ipc::send_request(&req);
            on_changed();
        });
    };
    wire_toy(&laser_tile.button, IpcRequest::ToggleLaser);
    wire_toy(&ball_tile.button, IpcRequest::ToggleBall);
    wire_toy(&box_tile.button, IpcRequest::ToggleBox);

    ToysSectionWidgets {
        group,
        laser_tile,
        ball_tile,
        box_tile,
    }
}

fn sync_toy_tile(
    tile: &ActionTile,
    active: bool,
    active_sub: &str,
    inactive_sub: &str,
    active_tip: &str,
    inactive_tip: &str,
) {
    tile.set_active(active);
    tile.sub_label
        .set_label(if active { active_sub } else { inactive_sub });
    tile.button
        .set_tooltip_text(Some(if active { active_tip } else { inactive_tip }));
}

impl CareTab {
    pub fn build(
        initial_lang: Language,
        settings_state: Rc<RefCell<PetSettings>>,
        toast_overlay: adw::ToastOverlay,
        preview_loader: PreviewAssetLoader,
        on_changed: Rc<dyn Fn()>,
    ) -> Self {
        install_care_css();

        let initial_chars = discover_character_summaries();
        let init_settings = settings_state.borrow().clone();
        let init_meta = resolve_character_meta(&initial_chars, &init_settings, initial_lang);

        let rename = build_rename_popover(initial_lang, &init_meta);
        let hero = build_hero_card(initial_lang, &init_meta, &rename.btn);

        let needs_group = adw::PreferencesGroup::builder()
            .title(glib::markup_escape_text(tr(
                initial_lang,
                TextKey::SectionNeeds,
            )))
            .build();
        let needs_grid = gtk4::Grid::builder()
            .column_homogeneous(true)
            .row_homogeneous(true)
            .column_spacing(10)
            .row_spacing(10)
            .build();
        needs_group.add(&needs_grid);

        let action_groups_box = gtk4::Box::builder()
            .orientation(gtk4::Orientation::Vertical)
            .spacing(18)
            .build();

        let toys = build_toys_section(initial_lang, &on_changed);

        {
            let on_changed = Rc::clone(&on_changed);
            hero.hide_btn.connect_clicked(move |_| {
                let _ = whiskers_ipc::send_request(&IpcRequest::ToggleHidden);
                on_changed();
            });
        }

        let content = gtk4::Box::builder()
            .orientation(gtk4::Orientation::Vertical)
            .spacing(18)
            .margin_top(16)
            .margin_bottom(24)
            .margin_start(16)
            .margin_end(16)
            .build();
        content.append(&hero.card);
        content.append(&needs_group);
        content.append(&action_groups_box);
        content.append(&toys.group);

        let clamp = adw::Clamp::builder()
            .maximum_size(640)
            .child(&content)
            .build();
        let root = gtk4::ScrolledWindow::builder()
            .hscrollbar_policy(gtk4::PolicyType::Never)
            .child(&clamp)
            .build();

        let tab = Self {
            inner: Rc::new(CareTabInner {
                root,
                portrait_picture: hero.portrait_picture,
                hero_name_label: hero.name_label,
                hero_skin_label: hero.skin_label,
                rename_btn: rename.btn,
                rename_title_label: rename.title_label,
                rename_reset_btn: rename.reset_btn,
                rename_save_btn: rename.save_btn,
                hero_state_pill: hero.state_pill,
                hero_coins_pill: hero.coins_pill,
                hero_wellbeing_pill: hero.wellbeing_pill,
                hide_btn: hero.hide_btn,
                needs_group,
                needs_grid,
                action_groups_box,
                dynamic_needs: RefCell::new(Vec::new()),
                dynamic_strip_tiles: RefCell::new(Vec::new()),
                dynamic_action_tiles: RefCell::new(Vec::new()),
                built_schema_key: RefCell::new(None),
                on_changed,
                toys_group: toys.group,
                laser_tile: toys.laser_tile,
                ball_tile: toys.ball_tile,
                box_tile: toys.box_tile,
                last_lang: Cell::new(initial_lang),
                characters: RefCell::new(initial_chars),
                preview_loader,
                active_loadout: RefCell::new(CharacterLoadout::default()),
                anim_start: Instant::now(),
                anim_timer: PreviewAnimTimer::new(),
                last_render_key: RefCell::new(None),
            }),
        };

        tab.wire_rename_popover(
            &rename.popover,
            &rename.entry,
            settings_state,
            toast_overlay,
        );

        {
            let tab_ref = tab.clone();
            tab.root.connect_map(move |_| {
                tab_ref.tick_animated_portrait();
                tab_ref.sync_anim_timer();
            });
        }
        {
            let tab_ref = tab.clone();
            tab.root.connect_unmap(move |_| {
                tab_ref.stop_anim_timer();
            });
        }

        {
            let chars = tab.characters.borrow();
            let default_schema = CareSchema::default();
            let init_schema =
                find_character_care_schema(&chars, &init_meta.char_id).unwrap_or(&default_schema);
            tab.ensure_dynamic_widgets(
                &init_meta.char_id,
                initial_lang,
                init_schema,
                init_meta.root_dir.as_deref(),
            );
        }
        tab.render_portrait();
        tab
    }

    fn wire_rename_popover(
        &self,
        popover: &gtk4::Popover,
        entry: &gtk4::Entry,
        settings_state: Rc<RefCell<PetSettings>>,
        toast_overlay: adw::ToastOverlay,
    ) {
        {
            let tab = self.clone();
            let settings_state = Rc::clone(&settings_state);
            let entry = entry.clone();
            popover.connect_show(move |_| {
                let st = settings_state.borrow().clone();
                let meta =
                    resolve_character_meta(&tab.characters.borrow(), &st, st.resolved_language());
                entry.set_text(meta.custom_name.as_deref().unwrap_or(""));
                entry.set_placeholder_text(Some(&meta.default_name));
                tab.rename_reset_btn.set_visible(meta.custom_name.is_some());
                entry.grab_focus();
                entry.select_region(0, -1);
            });
        }

        let commit_rename: Rc<dyn Fn(Option<String>)> = {
            let tab = self.clone();
            let popover = popover.clone();
            Rc::new(move |new_name: Option<String>| {
                let (char_id, lang, had_custom) = {
                    let st = settings_state.borrow();
                    let resolved_lang = st.resolved_language();
                    let meta =
                        resolve_character_meta(&tab.characters.borrow(), &st, resolved_lang);
                    (meta.char_id, resolved_lang, meta.custom_name.is_some())
                };
                let clean = new_name.as_deref().and_then(sanitize_character_name);
                settings_state
                    .borrow_mut()
                    .set_custom_name(&char_id, clean.as_deref());
                let _ = whiskers_ipc::send_request(&IpcRequest::SetCharacterName {
                    character_id: char_id,
                    name: clean.clone(),
                });
                popover.popdown();
                if clean.is_some() {
                    toast_overlay.add_toast(adw::Toast::new(tr(lang, TextKey::ToastNameSaved)));
                } else if had_custom {
                    toast_overlay.add_toast(adw::Toast::new(tr(lang, TextKey::ToastNameReset)));
                }
                (tab.on_changed)();
            })
        };

        {
            let commit = Rc::clone(&commit_rename);
            let entry = entry.clone();
            self.rename_save_btn.connect_clicked(move |_| {
                commit(Some(entry.text().to_string()));
            });
        }
        {
            let commit = Rc::clone(&commit_rename);
            entry.connect_activate(move |entry| {
                commit(Some(entry.text().to_string()));
            });
        }
        {
            let commit = Rc::clone(&commit_rename);
            self.rename_reset_btn.connect_clicked(move |_| {
                commit(None);
            });
        }
    }

    pub fn refresh_characters(&self) {
        let fresh = discover_character_summaries();
        *self.characters.borrow_mut() = fresh;
    }

    fn ensure_dynamic_widgets(
        &self,
        char_id: &str,
        lang: Language,
        schema: &CareSchema,
        char_root: Option<&Path>,
    ) {
        if self
            .built_schema_key
            .borrow()
            .as_ref()
            .is_some_and(|k| k.matches(char_id, lang, schema, char_root))
        {
            return;
        }
        let desired_key = DynamicSchemaKey {
            character_id: char_id.to_string(),
            language: lang,
            schema: schema.clone(),
            root_dir: char_root.map(PathBuf::from),
        };

        while let Some(child) = self.needs_grid.first_child() {
            self.needs_grid.remove(&child);
        }
        clear_box_children(&self.action_groups_box);
        self.dynamic_needs.borrow_mut().clear();
        self.dynamic_strip_tiles.borrow_mut().clear();
        self.dynamic_action_tiles.borrow_mut().clear();

        // 1. Rebuild 2-column Needs cards
        self.needs_group.set_visible(!schema.needs.is_empty());
        for (idx, need) in schema.needs.iter().enumerate() {
            let card = NeedCard::build_for_need(need, lang, char_root);
            let col = (idx % 2) as i32;
            let row = (idx / 2) as i32;
            self.needs_grid.attach(&card.root, col, row, 1, 1);
            self.dynamic_needs.borrow_mut().push(DynamicNeedEntry {
                need_id: need.id.clone(),
                card,
            });
        }

        // 2. Rebuild Named Action Groups (`Strip` or `Tiles`)
        for group in &schema.action_groups {
            let actions: Vec<_> = schema.actions_in_group(&group.id).collect();
            if actions.is_empty() {
                continue;
            }
            let pref_group = adw::PreferencesGroup::builder()
                .title(glib::markup_escape_text(group.title.resolve(lang)))
                .build();

            match group.style {
                ActionGroupStyle::Strip => {
                    let strip_box = gtk4::Box::builder()
                        .orientation(gtk4::Orientation::Horizontal)
                        .spacing(8)
                        .homogeneous(true)
                        .build();

                    for action in actions {
                        let tile = StripTile::build_for_action(action, schema, lang, char_root);
                        self.wire_action_button(&tile.button, &action.id, lang);
                        strip_box.append(&tile.button);
                        self.dynamic_strip_tiles.borrow_mut().push(tile);
                    }
                    pref_group.add(&strip_box);
                }
                ActionGroupStyle::Tiles => {
                    let rows_box = gtk4::Box::builder()
                        .orientation(gtk4::Orientation::Vertical)
                        .spacing(10)
                        .build();

                    for chunk in actions.chunks(4) {
                        let row = gtk4::Box::builder()
                            .orientation(gtk4::Orientation::Horizontal)
                            .spacing(10)
                            .homogeneous(true)
                            .build();

                        for action in chunk {
                            let tile =
                                ActionTile::build_for_action(action, schema, lang, char_root);
                            self.wire_action_button(&tile.button, &action.id, lang);
                            row.append(&tile.button);
                            self.dynamic_action_tiles.borrow_mut().push(DynamicTileEntry {
                                action_id: action.id.clone(),
                                tile,
                                icon_is_active: Cell::new(false),
                            });
                        }
                        rows_box.append(&row);
                    }
                    pref_group.add(&rows_box);
                }
            }

            self.action_groups_box.append(&pref_group);
        }

        *self.built_schema_key.borrow_mut() = Some(desired_key);
    }

    fn wire_action_button(&self, button: &gtk4::Button, action_id: &str, lang: Language) {
        let action_id = action_id.to_string();
        let tab = self.clone();
        button.connect_clicked(move |_| {
            let resp = whiskers_ipc::send_request(&IpcRequest::TriggerAction {
                action_id: action_id.clone(),
            });
            if let Ok(IpcResponse::MinigameStarted {
                session_token,
                action_id: started_action,
                minigame,
                ..
            }) = resp
            {
                let parent = tab
                    .root
                    .root()
                    .and_then(|r| r.downcast::<gtk4::Window>().ok());
                let schema = tab
                    .built_schema_key
                    .borrow()
                    .as_ref()
                    .map(|k| k.schema.clone())
                    .unwrap_or_default();
                crate::minigames::open_minigame_window(
                    parent.as_ref(),
                    session_token,
                    started_action,
                    minigame,
                    schema,
                    lang,
                    Rc::clone(&tab.on_changed),
                );
            }
            (tab.on_changed)();
        });
    }

    pub fn sync(&self, lang: Language, settings: &PetSettings, snap: Option<&PetSnapshot>) {
        if self.last_lang.get() != lang {
            self.last_lang.set(lang);
            self.sync_translations(lang);
        }

        let chars = self.characters.borrow();
        let meta = resolve_character_meta(&chars, settings, lang);
        self.hero_name_label.set_label(&meta.display_name);
        self.hero_skin_label.set_label(&meta.subtitle);
        self.hero_skin_label.set_visible(!meta.subtitle.is_empty());

        let default_schema = CareSchema::default();
        let active_schema: &CareSchema = snap
            .filter(|s| !s.care_schema.is_empty())
            .map(|s| &s.care_schema)
            .or_else(|| find_character_care_schema(&chars, &meta.char_id))
            .unwrap_or(&default_schema);
        self.ensure_dynamic_widgets(
            &meta.char_id,
            lang,
            active_schema,
            meta.root_dir.as_deref(),
        );

        let tab_ref = self.clone();
        self.preview_loader
            .request(&meta.char_id, &meta.skin_id, move |_| {
                *tab_ref.last_render_key.borrow_mut() = None;
                tab_ref.render_portrait();
            });

        if let Some(s) = snap {
            *self.active_loadout.borrow_mut() = s.economy.loadout(&meta.char_id);
            self.render_portrait();
            self.sync_connected(lang, s, active_schema, meta.root_dir.as_deref());
        } else {
            self.render_portrait();
            self.sync_disconnected();
        }
    }

    fn sync_translations(&self, lang: Language) {
        self.needs_group.set_title(&glib::markup_escape_text(tr(
            lang,
            TextKey::SectionNeeds,
        )));
        self.toys_group.set_title(&glib::markup_escape_text(tr(
            lang,
            TextKey::SectionToys,
        )));
        self.hero_coins_pill
            .set_tooltip_text(Some(tr(lang, TextKey::LabelFishCoins)));

        self.laser_tile
            .title_label
            .set_label(tr(lang, TextKey::QuickTileLaser));
        self.ball_tile
            .title_label
            .set_label(tr(lang, TextKey::QuickTileYarn));
        self.box_tile
            .title_label
            .set_label(tr(lang, TextKey::QuickTileBox));

        self.rename_btn
            .set_tooltip_text(Some(tr(lang, TextKey::ActionRenameCharacter)));
        self.rename_title_label
            .set_label(tr(lang, TextKey::ActionRenameCharacter));
        self.rename_reset_btn
            .set_label(tr(lang, TextKey::ActionResetName));
        self.rename_save_btn
            .set_label(tr(lang, TextKey::ActionSave));
    }

    fn sync_connected(
        &self,
        lang: Language,
        s: &PetSnapshot,
        schema: &CareSchema,
        char_root: Option<&std::path::Path>,
    ) {
        let active_sustained_id = s.active_sustained_action.as_deref();
        let active_sustained_spec = active_sustained_id.and_then(|id| schema.find_action(id));

        // Hero state pill & semantic accent
        self.hero_state_pill
            .set_label(&s.state.display_label(lang, schema));
        self.hero_state_pill
            .remove_css_class("care-state-pill-accent");
        self.hero_state_pill
            .remove_css_class("care-state-pill-warn");

        let any_need_low = schema.needs.iter().any(|n| {
            let val = s.needs.get(&n.id).copied().unwrap_or(n.initial);
            val < n.warn_below
        });
        if matches!(s.state, PetState::Sulking) || any_need_low {
            self.hero_state_pill.add_css_class("care-state-pill-warn");
        } else if active_sustained_id.is_some()
            || matches!(
                s.state,
                PetState::FocusWorking
                    | PetState::ListeningMusic
                    | PetState::ChasingLaser
                    | PetState::ChasingBall
                    | PetState::ActionPlaying { .. }
            )
        {
            self.hero_state_pill
                .add_css_class("care-state-pill-accent");
        }

        // Shared Fish Coins & overall wellbeing across all character needs
        self.hero_coins_pill
            .set_label(&format!("🐟 {}", s.economy.fish_coins));
        let overall = if schema.needs.is_empty() {
            100u32
        } else {
            let sum: f32 = schema
                .needs
                .iter()
                .map(|n| s.needs.get(&n.id).copied().unwrap_or(n.initial))
                .sum();
            (sum / schema.needs.len() as f32).clamp(0.0, 100.0).round() as u32
        };
        let wellbeing_key = if overall >= 80 {
            TextKey::WellbeingGreat
        } else if overall >= 60 {
            TextKey::WellbeingGood
        } else if overall >= 40 {
            TextKey::WellbeingOkay
        } else {
            TextKey::WellbeingNeedsCare
        };
        self.hero_wellbeing_pill
            .set_label(&format!("♥ {}% · {}", overall, tr(lang, wellbeing_key)));

        // Hide / Show quick button
        if s.hidden {
            self.hide_btn.set_icon_name("view-reveal-symbolic");
            self.hide_btn
                .set_tooltip_text(Some(tr(lang, TextKey::ActionShow)));
            self.hide_btn.add_css_class("care-hide-btn-active");
        } else {
            self.hide_btn.set_icon_name("view-conceal-symbolic");
            self.hide_btn
                .set_tooltip_text(Some(tr(lang, TextKey::ActionHide)));
            self.hide_btn.remove_css_class("care-hide-btn-active");
        }

        // Update dynamic NeedCards
        for entry in self.dynamic_needs.borrow().iter() {
            if let Some(need) = schema.find_need(&entry.need_id) {
                let val = s.needs.get(&need.id).copied().unwrap_or(need.initial);
                let status = resolve_need_status(need, val, active_sustained_spec, lang);
                let critical = (need.warn_below - 5.0).clamp(10.0, 25.0);
                let warn = (need.warn_below + 20.0).clamp(40.0, 60.0);
                entry.card.set_value(val, &status, warn, critical);
            }
        }

        self.set_interactive_sensitive(true);

        // Update Strip tiles (per-action cooldown & 100% full-need gating)
        for tile in self.dynamic_strip_tiles.borrow().iter() {
            let cd = s.action_cooldowns.get(&tile.action_id).copied().unwrap_or(0);
            let full_reason = schema
                .find_action(&tile.action_id)
                .and_then(|act| format_action_full_reason(act, schema, &s.needs, lang));
            tile.set_availability(cd, full_reason.as_deref());
        }

        // Update Action tiles (cooldowns, 100% full-need gating & ToggleState active state)
        for entry in self.dynamic_action_tiles.borrow().iter() {
            let Some(action) = schema.find_action(&entry.action_id) else {
                continue;
            };
            let is_active = action.mode == ActionMode::ToggleState
                && active_sustained_id == Some(action.id.as_str());
            let tip = format_action_tooltip(action, schema, lang);
            if entry.icon_is_active.get() != is_active {
                entry.icon_is_active.set(is_active);
                if is_active {
                    apply_declarative_icon(
                        &entry.tile.icon,
                        action
                            .active_gtk_icon
                            .as_deref()
                            .or(action.gtk_icon.as_deref()),
                        action.active_icon.as_deref().or(action.icon.as_deref()),
                        char_root,
                        22,
                    );
                } else {
                    apply_declarative_icon(
                        &entry.tile.icon,
                        action.gtk_icon.as_deref(),
                        action.icon.as_deref(),
                        char_root,
                        22,
                    );
                }
            }
            if is_active {
                entry
                    .tile
                    .title_label
                    .set_label(action.display_active_name(lang));
                entry.tile.clear_cooldown_style();
                let sub = format_action_subtitle(action, schema, lang, true);
                entry.tile.sub_label.set_label(&sub);
                entry.tile.button.set_tooltip_text(if tip.is_empty() {
                    None
                } else {
                    Some(tip.as_str())
                });
                entry.tile.set_active(true);
                entry.tile.button.set_sensitive(true);
            } else {
                entry.tile.title_label.set_label(action.name.resolve(lang));
                entry.tile.set_active(false);
                let cd = s.action_cooldowns.get(&action.id).copied().unwrap_or(0);
                let sub = format_action_subtitle(action, schema, lang, false);
                let full_reason = format_action_full_reason(action, schema, &s.needs, lang);
                entry
                    .tile
                    .set_availability(cd, full_reason.as_deref(), &sub, &tip);
            }
        }

        // Toys active states (Laser, Yarn Ball, Cardboard Box)
        sync_toy_tile(
            &self.laser_tile,
            s.toys.laser_active,
            tr(lang, TextKey::ToyStatusActive),
            tr(lang, TextKey::ToyStatusInactive),
            tr(lang, TextKey::ActionLaserOff),
            tr(lang, TextKey::ActionLaserOn),
        );
        sync_toy_tile(
            &self.ball_tile,
            s.toys.ball_active,
            tr(lang, TextKey::ToyStatusOnDesktop),
            tr(lang, TextKey::ActionThrowBall),
            tr(lang, TextKey::ActionRemoveBall),
            tr(lang, TextKey::ActionThrowBall),
        );
        sync_toy_tile(
            &self.box_tile,
            s.toys.box_active,
            tr(lang, TextKey::ToyStatusOnDesktop),
            tr(lang, TextKey::ActionBoxOn),
            tr(lang, TextKey::ActionBoxOff),
            tr(lang, TextKey::ActionBoxOn),
        );
    }

    fn sync_disconnected(&self) {
        self.hero_state_pill.set_label("—");
        self.hero_state_pill
            .remove_css_class("care-state-pill-accent");
        self.hero_state_pill
            .remove_css_class("care-state-pill-warn");
        self.hero_coins_pill.set_label("🐟 —");
        self.hero_wellbeing_pill.set_label("♥ —");
        self.hide_btn.remove_css_class("care-hide-btn-active");

        for entry in self.dynamic_needs.borrow().iter() {
            entry.card.set_disconnected();
        }
        for tile in self.dynamic_strip_tiles.borrow().iter() {
            tile.clear_cooldown_style();
        }
        for entry in self.dynamic_action_tiles.borrow().iter() {
            entry.tile.clear_cooldown_style();
            entry.tile.set_active(false);
        }
        self.laser_tile.set_active(false);
        self.ball_tile.set_active(false);
        self.box_tile.set_active(false);

        self.set_interactive_sensitive(false);
    }

    fn set_interactive_sensitive(&self, sensitive: bool) {
        self.rename_btn.set_sensitive(sensitive);
        self.hide_btn.set_sensitive(sensitive);
        for tile in self.dynamic_strip_tiles.borrow().iter() {
            tile.button.set_sensitive(sensitive);
        }
        for entry in self.dynamic_action_tiles.borrow().iter() {
            entry.tile.button.set_sensitive(sensitive);
        }
        self.laser_tile.button.set_sensitive(sensitive);
        self.ball_tile.button.set_sensitive(sensitive);
        self.box_tile.button.set_sensitive(sensitive);
    }

    fn has_animated_portrait(&self) -> bool {
        let loadout = self.active_loadout.borrow();
        self.preview_loader
            .borrow_assets()
            .loadout_has_animated_tier(&loadout.outfit, &loadout.accessory, &loadout.color)
    }

    fn stop_anim_timer(&self) {
        self.anim_timer.stop();
    }

    fn sync_anim_timer(&self) {
        let check_tab = self.clone();
        let tick_tab = self.clone();
        self.anim_timer.sync(
            &self.root,
            move || check_tab.has_animated_portrait(),
            move || tick_tab.tick_animated_portrait(),
        );
    }

    fn tick_animated_portrait(&self) {
        let loadout = self.active_loadout.borrow().clone();
        let assets = self.preview_loader.borrow_assets();
        if !assets.loadout_has_animated_tier(&loadout.outfit, &loadout.accessory, &loadout.color) {
            return;
        }
        let rgba = assets.render_idle_rgba_at(
            &loadout.outfit,
            &loadout.accessory,
            &loadout.color,
            HERO_PORTRAIT_SIZE,
            HERO_PORTRAIT_SIZE,
            self.anim_start.elapsed().as_secs_f32(),
        );
        let tex = rgba_to_texture(rgba, HERO_PORTRAIT_SIZE, HERO_PORTRAIT_SIZE);
        self.portrait_picture.set_paintable(Some(&tex));
    }

    fn render_portrait(&self) {
        let (char_id, skin_id) = self.preview_loader.loaded_key();
        let loadout = self.active_loadout.borrow().clone();
        let key = PreviewRenderKey {
            character_id: char_id,
            skin_id,
            outfit: loadout.outfit.clone(),
            accessory: loadout.accessory.clone(),
            color: loadout.color.clone(),
        };
        if self.last_render_key.borrow().as_ref() == Some(&key) {
            return;
        }
        let rgba = self.preview_loader.borrow_assets().render_idle_rgba_at(
            &key.outfit,
            &key.accessory,
            &key.color,
            HERO_PORTRAIT_SIZE,
            HERO_PORTRAIT_SIZE,
            self.anim_start.elapsed().as_secs_f32(),
        );
        let tex = rgba_to_texture(rgba, HERO_PORTRAIT_SIZE, HERO_PORTRAIT_SIZE);
        self.portrait_picture.set_paintable(Some(&tex));
        *self.last_render_key.borrow_mut() = Some(key);
        self.sync_anim_timer();
    }
}
