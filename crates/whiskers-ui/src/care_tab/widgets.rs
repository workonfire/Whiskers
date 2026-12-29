use std::path::Path;

use gtk4::prelude::*;
use whiskers_assets::{CharacterSummary, LoadedIcon};
use whiskers_core::{
    ActionSpec, CareSchema, DEFAULT_CHARACTER_ID, DEFAULT_SKIN_ID, Language, NeedSpec, PetSettings,
    TextKey, tr,
};

use crate::gtk_util::{format_character_subtitle, rgba_to_texture};

/// Maps built-in declarative icon keys to crisp Adwaita symbolic icon names.
pub(super) fn fallback_gtk_icon_name(icon_key: Option<&str>) -> &'static str {
    match icon_key.unwrap_or("") {
        "hunger" => "emoji-food-symbolic",
        "energy" => "battery-full-symbolic",
        "mood" | "heart" => "emote-love-symbolic",
        "hygiene" | "brush" | "sparkle" | "star" => "starred-symbolic",
        "moon" => "weather-clear-night-symbolic",
        "sun" => "weather-clear-symbolic",
        "bath" => "weather-showers-symbolic",
        "update" | "refresh" | "sync" => "software-update-available-symbolic",
        "terminal" | "shell" | "code" => "utilities-terminal-symbolic",
        "network" | "mirror" | "globe" => "network-wired-symbolic",
        "trash" | "clean" | "cache" | "broom" => "user-trash-symbolic",
        "book" | "wiki" | "docs" => "accessories-dictionary-symbolic",
        "package" | "pkg" | "crate" => "package-x-generic-symbolic",
        "wrench" | "tool" | "config" => "emblem-system-symbolic",
        "shield" | "security" => "security-high-symbolic",
        "cpu" | "compile" => "computer-symbolic",
        "gamepad" | "minigame" | "game" => "applications-games-symbolic",
        "warning" | "alert" => "dialog-warning-symbolic",
        _ => "starred-symbolic",
    }
}

/// Applies either a character-bundled SVG/PNG icon file, an explicit GTK symbolic icon name,
/// or a built-in fallback symbolic icon onto `image`.
pub(super) fn apply_declarative_icon(
    image: &gtk4::Image,
    gtk_icon: Option<&str>,
    icon_key: Option<&str>,
    char_root: Option<&Path>,
    pixel_size: i32,
) {
    if let Some(key) = icon_key
        && let Some(root) = char_root
    {
        let lower = key.to_ascii_lowercase();
        let looks_like_path =
            key.contains('/') || lower.ends_with(".svg") || lower.ends_with(".png");
        if looks_like_path {
            let full = root.join(key);
            if full.is_file()
                && let Ok(loaded) = LoadedIcon::load_path(&full, (pixel_size.max(16) * 2) as u32)
            {
                let tex = rgba_to_texture(loaded.rgba_premultiplied, loaded.width, loaded.height);
                image.set_paintable(Some(&tex));
                image.set_pixel_size(pixel_size);
                return;
            }
        }
    }
    let name = gtk_icon.unwrap_or_else(|| fallback_gtk_icon_name(icon_key));
    image.set_icon_name(Some(name));
    image.set_pixel_size(pixel_size);
}

#[derive(Clone)]
pub(super) struct NeedCard {
    pub(super) root: gtk4::Box,
    pub(super) icon: gtk4::Image,
    pct_label: gtk4::Label,
    bar: gtk4::ProgressBar,
    status_label: gtk4::Label,
}

impl NeedCard {
    pub(super) fn build_for_need(need: &NeedSpec, lang: Language, char_root: Option<&Path>) -> Self {
        let icon = gtk4::Image::builder()
            .pixel_size(16)
            .valign(gtk4::Align::Center)
            .build();
        apply_declarative_icon(
            &icon,
            need.gtk_icon.as_deref(),
            need.icon.as_deref(),
            char_root,
            16,
        );
        icon.add_css_class("dim-label");

        let title_label = gtk4::Label::builder()
            .label(need.name.resolve(lang))
            .xalign(0.0)
            .hexpand(true)
            .ellipsize(gtk4::pango::EllipsizeMode::End)
            .build();
        title_label.add_css_class("heading");

        let pct_label = gtk4::Label::builder().label("—").xalign(1.0).build();
        pct_label.add_css_class("numeric");
        pct_label.add_css_class("heading");

        let header = gtk4::Box::builder()
            .orientation(gtk4::Orientation::Horizontal)
            .spacing(8)
            .build();
        header.append(&icon);
        header.append(&title_label);
        header.append(&pct_label);

        let bar = gtk4::ProgressBar::builder()
            .show_text(false)
            .valign(gtk4::Align::Center)
            .build();
        bar.add_css_class("care-need-bar");

        let status_label = gtk4::Label::builder()
            .label("—")
            .xalign(0.0)
            .ellipsize(gtk4::pango::EllipsizeMode::End)
            .build();
        status_label.add_css_class("caption");
        status_label.add_css_class("dim-label");

        let root = gtk4::Box::builder()
            .orientation(gtk4::Orientation::Vertical)
            .spacing(8)
            .hexpand(true)
            .build();
        root.add_css_class("card");
        root.add_css_class("care-need-card");
        root.append(&header);
        root.append(&bar);
        root.append(&status_label);

        Self {
            root,
            icon,
            pct_label,
            bar,
            status_label,
        }
    }

    pub(super) fn set_value(
        &self,
        value: f32,
        status_text: &str,
        warn_threshold: f32,
        critical_threshold: f32,
    ) {
        let clamped = value.clamp(0.0, 100.0);
        self.bar.set_fraction((clamped / 100.0) as f64);
        self.pct_label
            .set_label(&format!("{}%", clamped.round() as u32));
        self.status_label.set_label(status_text);

        self.bar.remove_css_class("need-warn");
        self.bar.remove_css_class("need-critical");
        self.status_label.remove_css_class("care-need-status-warn");
        self.status_label
            .remove_css_class("care-need-status-critical");
        self.icon.remove_css_class("care-need-status-warn");
        self.icon.remove_css_class("care-need-status-critical");

        if clamped < critical_threshold {
            self.bar.add_css_class("need-critical");
            self.status_label.add_css_class("care-need-status-critical");
            self.icon.add_css_class("care-need-status-critical");
            self.status_label.remove_css_class("dim-label");
            self.icon.remove_css_class("dim-label");
        } else if clamped < warn_threshold {
            self.bar.add_css_class("need-warn");
            self.status_label.add_css_class("care-need-status-warn");
            self.icon.add_css_class("care-need-status-warn");
            self.status_label.remove_css_class("dim-label");
            self.icon.remove_css_class("dim-label");
        } else {
            self.status_label.add_css_class("dim-label");
            self.icon.add_css_class("dim-label");
        }
    }

    pub(super) fn set_disconnected(&self) {
        self.bar.set_fraction(0.0);
        self.pct_label.set_label("—");
        self.status_label.set_label("—");
        self.bar.remove_css_class("need-warn");
        self.bar.remove_css_class("need-critical");
        self.status_label.remove_css_class("care-need-status-warn");
        self.status_label
            .remove_css_class("care-need-status-critical");
        self.icon.remove_css_class("care-need-status-warn");
        self.icon.remove_css_class("care-need-status-critical");
        self.status_label.add_css_class("dim-label");
        self.icon.add_css_class("dim-label");
    }
}

#[derive(Clone)]
pub(super) struct StripTile {
    pub(super) action_id: String,
    pub(super) normal_hint: String,
    pub(super) normal_tooltip: String,
    pub(super) button: gtk4::Button,
    pub(super) hint_label: gtk4::Label,
}

impl StripTile {
    pub(super) fn build_for_action(
        action: &ActionSpec,
        schema: &CareSchema,
        lang: Language,
        char_root: Option<&Path>,
    ) -> Self {
        let normal_hint = format_action_primary_hint(action, schema);
        let tile_content = gtk4::Box::builder()
            .orientation(gtk4::Orientation::Vertical)
            .spacing(3)
            .halign(gtk4::Align::Center)
            .valign(gtk4::Align::Center)
            .build();

        if let Some(emoji) = action.emoji.as_deref() {
            let emoji_lbl = gtk4::Label::new(Some(emoji));
            emoji_lbl.add_css_class("care-food-emoji");
            tile_content.append(&emoji_lbl);
        } else {
            let img = gtk4::Image::builder()
                .pixel_size(22)
                .halign(gtk4::Align::Center)
                .build();
            apply_declarative_icon(
                &img,
                action.gtk_icon.as_deref(),
                action.icon.as_deref(),
                char_root,
                22,
            );
            tile_content.append(&img);
        }

        let name_label = gtk4::Label::builder()
            .label(action.name.resolve(lang))
            .ellipsize(gtk4::pango::EllipsizeMode::End)
            .build();
        name_label.add_css_class("care-tile-title");
        tile_content.append(&name_label);

        let hint_label = gtk4::Label::builder()
            .label(&normal_hint)
            .ellipsize(gtk4::pango::EllipsizeMode::End)
            .build();
        hint_label.add_css_class("care-tile-sub");
        hint_label.add_css_class("dim-label");
        hint_label.add_css_class("numeric");
        tile_content.append(&hint_label);

        let normal_tooltip = format_action_tooltip(action, schema, lang);
        let button = gtk4::Button::builder()
            .child(&tile_content)
            .tooltip_text(&normal_tooltip)
            .hexpand(true)
            .build();
        button.add_css_class("card");
        button.add_css_class("care-food-tile");

        Self {
            action_id: action.id.clone(),
            normal_hint,
            normal_tooltip,
            button,
            hint_label,
        }
    }

    pub(super) fn set_availability(&self, remaining_secs: u32, full_reason: Option<&str>) {
        if remaining_secs > 0 {
            self.hint_label.set_label(&format!("⏳ {remaining_secs} s"));
            self.button.set_tooltip_text(Some(&self.normal_tooltip));
            self.button.add_css_class("care-tile-cooldown");
            self.button.set_sensitive(false);
        } else if let Some(reason) = full_reason {
            self.hint_label.set_label("✓ 100%");
            self.button.set_tooltip_text(Some(reason));
            self.button.add_css_class("care-tile-cooldown");
            self.button.set_sensitive(false);
        } else {
            self.hint_label.set_label(&self.normal_hint);
            self.button.set_tooltip_text(Some(&self.normal_tooltip));
            self.button.remove_css_class("care-tile-cooldown");
            self.button.set_sensitive(true);
        }
    }

    pub(super) fn clear_cooldown_style(&self) {
        self.hint_label.set_label(&self.normal_hint);
        self.button.set_tooltip_text(Some(&self.normal_tooltip));
        self.button.remove_css_class("care-tile-cooldown");
    }
}

#[derive(Clone)]
pub(super) struct ActionTile {
    pub(super) button: gtk4::Button,
    pub(super) icon: gtk4::Image,
    pub(super) title_label: gtk4::Label,
    pub(super) sub_label: gtk4::Label,
}

impl ActionTile {
    pub(super) fn build(icon_name: &str, title: &str, subtitle: &str) -> Self {
        let icon = gtk4::Image::builder()
            .icon_name(icon_name)
            .pixel_size(22)
            .halign(gtk4::Align::Center)
            .build();

        Self::build_with_icon(icon, title, subtitle)
    }

    pub(super) fn build_for_action(
        action: &ActionSpec,
        schema: &CareSchema,
        lang: Language,
        char_root: Option<&Path>,
    ) -> Self {
        let icon = gtk4::Image::builder()
            .pixel_size(22)
            .halign(gtk4::Align::Center)
            .build();
        apply_declarative_icon(
            &icon,
            action.gtk_icon.as_deref(),
            action.icon.as_deref(),
            char_root,
            22,
        );
        let subtitle = format_action_subtitle(action, schema, lang, false);
        let tile = Self::build_with_icon(icon, action.name.resolve(lang), &subtitle);
        let tip = format_action_tooltip(action, schema, lang);
        if !tip.is_empty() {
            tile.button.set_tooltip_text(Some(&tip));
        }
        tile
    }

    fn build_with_icon(icon: gtk4::Image, title: &str, subtitle: &str) -> Self {
        let title_label = gtk4::Label::builder()
            .label(title)
            .halign(gtk4::Align::Center)
            .ellipsize(gtk4::pango::EllipsizeMode::End)
            .build();
        title_label.add_css_class("care-tile-title");

        let sub_label = gtk4::Label::builder()
            .label(subtitle)
            .halign(gtk4::Align::Center)
            .ellipsize(gtk4::pango::EllipsizeMode::End)
            .build();
        sub_label.add_css_class("care-tile-sub");
        sub_label.add_css_class("dim-label");

        let content = gtk4::Box::builder()
            .orientation(gtk4::Orientation::Vertical)
            .spacing(4)
            .halign(gtk4::Align::Center)
            .valign(gtk4::Align::Center)
            .build();
        content.append(&icon);
        content.append(&title_label);
        content.append(&sub_label);

        let button = gtk4::Button::builder().child(&content).hexpand(true).build();
        button.add_css_class("card");
        button.add_css_class("care-action-tile");

        Self {
            button,
            icon,
            title_label,
            sub_label,
        }
    }

    pub(super) fn set_active(&self, active: bool) {
        if active {
            self.button.add_css_class("care-tile-active");
            self.sub_label.remove_css_class("dim-label");
        } else {
            self.button.remove_css_class("care-tile-active");
            self.sub_label.add_css_class("dim-label");
        }
    }

    pub(super) fn set_availability(
        &self,
        remaining_secs: u32,
        full_reason: Option<&str>,
        normal_subtitle: &str,
        normal_tooltip: &str,
    ) {
        let tip = if normal_tooltip.is_empty() {
            None
        } else {
            Some(normal_tooltip)
        };
        if remaining_secs > 0 {
            self.sub_label.set_label(&format!("⏳ {remaining_secs} s"));
            self.sub_label.add_css_class("numeric");
            self.button.set_tooltip_text(tip);
            self.button.add_css_class("care-tile-cooldown");
            self.button.set_sensitive(false);
        } else if let Some(reason) = full_reason {
            self.sub_label.set_label("✓ 100%");
            self.sub_label.add_css_class("numeric");
            self.button.set_tooltip_text(Some(reason));
            self.button.add_css_class("care-tile-cooldown");
            self.button.set_sensitive(false);
        } else {
            self.sub_label.set_label(normal_subtitle);
            self.sub_label.remove_css_class("numeric");
            self.button.set_tooltip_text(tip);
            self.button.remove_css_class("care-tile-cooldown");
            self.button.set_sensitive(true);
        }
    }

    pub(super) fn clear_cooldown_style(&self) {
        self.sub_label.remove_css_class("numeric");
        self.button.remove_css_class("care-tile-cooldown");
    }
}

pub(super) struct ResolvedCharacterMeta {
    pub(super) char_id: String,
    pub(super) skin_id: String,
    pub(super) default_name: String,
    pub(super) display_name: String,
    pub(super) custom_name: Option<String>,
    pub(super) subtitle: String,
    pub(super) root_dir: Option<std::path::PathBuf>,
}

pub(super) fn find_character_care_schema<'a>(
    chars: &'a [CharacterSummary],
    char_id: &str,
) -> Option<&'a CareSchema> {
    chars
        .iter()
        .find(|c| c.id == char_id)
        .or_else(|| chars.iter().find(|c| c.id == DEFAULT_CHARACTER_ID))
        .or_else(|| chars.first())
        .map(|c| &c.care_schema)
}

pub(super) fn resolve_character_meta(
    chars: &[CharacterSummary],
    settings: &PetSettings,
    lang: Language,
) -> ResolvedCharacterMeta {
    let char_summary = chars
        .iter()
        .find(|c| c.id == settings.character_id)
        .or_else(|| chars.iter().find(|c| c.id == DEFAULT_CHARACTER_ID))
        .or_else(|| chars.first());

    let Some(c) = char_summary else {
        let default_name = settings.character_id.clone();
        let custom_name = settings
            .custom_name(&settings.character_id)
            .map(str::to_string);
        let display_name = custom_name.clone().unwrap_or_else(|| default_name.clone());
        let subtitle = format_character_subtitle(&default_name, &display_name, "");
        return ResolvedCharacterMeta {
            char_id: settings.character_id.clone(),
            skin_id: settings.skin_id.clone(),
            default_name,
            display_name,
            custom_name,
            subtitle,
            root_dir: None,
        };
    };

    let skin_summary = c
        .skins
        .iter()
        .find(|s| s.id == settings.skin_id)
        .or_else(|| c.skins.iter().find(|s| s.id == c.default_skin))
        .or_else(|| c.skins.iter().find(|s| s.id == DEFAULT_SKIN_ID))
        .or_else(|| c.skins.first());

    let skin_id = skin_summary
        .map(|s| s.id.clone())
        .unwrap_or_else(|| settings.skin_id.clone());
    let skin_name = skin_summary
        .map(|s| s.display_name(lang.code()).to_string())
        .unwrap_or_default();

    let default_name = c.display_name(lang.code()).to_string();
    let custom_name = settings.custom_name(&c.id).map(str::to_string);
    let display_name = custom_name.clone().unwrap_or_else(|| default_name.clone());
    let subtitle = format_character_subtitle(&default_name, &display_name, &skin_name);

    ResolvedCharacterMeta {
        char_id: c.id.clone(),
        skin_id,
        default_name,
        display_name,
        custom_name,
        subtitle,
        root_dir: c.root_dir.clone(),
    }
}

/// Resolves localized status copy for a need card (recharging during a sustained state, or low/mid/high).
pub(super) fn resolve_need_status(
    need: &NeedSpec,
    value: f32,
    active_sustained: Option<&ActionSpec>,
    lang: Language,
) -> String {
    if let Some(sust) = active_sustained
        && sust.per_sec_effects.get(&need.id).copied().unwrap_or(0.0) > 0.0
    {
        if let Some(sub) = sust.active_subtitle.as_ref().filter(|t| !t.is_empty()) {
            return sub.resolve(lang).to_string();
        }
        return tr(lang, TextKey::NeedStatusRecharging).to_string();
    }
    let critical = (need.warn_below - 5.0).clamp(10.0, 25.0);
    let mid = (need.warn_below + 20.0).clamp(40.0, 60.0);
    if value < critical {
        need.status_low
            .as_ref()
            .filter(|t| !t.is_empty())
            .map(|t| t.resolve(lang).to_string())
            .unwrap_or_else(|| tr(lang, TextKey::WellbeingNeedsCare).to_string())
    } else if value < mid {
        need.status_mid
            .as_ref()
            .filter(|t| !t.is_empty())
            .map(|t| t.resolve(lang).to_string())
            .unwrap_or_else(|| tr(lang, TextKey::WellbeingOkay).to_string())
    } else {
        need.status_high
            .as_ref()
            .filter(|t| !t.is_empty())
            .map(|t| t.resolve(lang).to_string())
            .unwrap_or_else(|| tr(lang, TextKey::WellbeingGood).to_string())
    }
}

/// Builds a concise primary stat hint (e.g. `"+12 🍽"` or `"+24 📦"`) for compact `Strip` tiles.
pub(super) fn format_action_primary_hint(action: &ActionSpec, schema: &CareSchema) -> String {
    if action.mode == whiskers_core::ActionMode::Minigame {
        return "🎮".to_string();
    }
    // Pick the largest positive effect (ties broken by declaration order in `schema.needs`).
    let mut best: Option<(&NeedSpec, f32)> = None;
    for need in &schema.needs {
        if let Some(&delta) = action.effects.get(&need.id)
            && delta > 0.0
            && best.map(|(_, b)| delta > b).unwrap_or(true)
        {
            best = Some((need, delta));
        }
    }
    if let Some((need, delta)) = best {
        let icon = need.emoji.as_deref().unwrap_or("★");
        return format!("+{} {icon}", delta.round() as i32);
    }
    String::new()
}

/// Resolves the subtitle displayed under a `Tiles` action button.
pub(super) fn format_action_subtitle(
    action: &ActionSpec,
    schema: &CareSchema,
    lang: Language,
    active: bool,
) -> String {
    if active {
        if let Some(sub) = action.active_subtitle.as_ref().filter(|t| !t.is_empty()) {
            return sub.resolve(lang).to_string();
        }
        return action.display_active_name(lang).to_string();
    }
    if let Some(sub) = action.subtitle.as_ref().filter(|t| !t.is_empty()) {
        return sub.resolve(lang).to_string();
    }
    if action.mode == whiskers_core::ActionMode::Minigame {
        return tr(lang, TextKey::CareActionSubMinigame).to_string();
    }
    let hint = format_action_primary_hint(action, schema);
    if !hint.is_empty() {
        return hint;
    }
    String::new()
}

/// Builds a human-readable tooltip listing the action's custom description or all need deltas.
pub(super) fn format_action_tooltip(
    action: &ActionSpec,
    schema: &CareSchema,
    lang: Language,
) -> String {
    if let Some(tip) = action.tooltip.as_ref().filter(|t| !t.is_empty()) {
        return tip.resolve(lang).to_string();
    }
    let mut parts = Vec::new();
    for need in &schema.needs {
        if let Some(&delta) = action.effects.get(&need.id)
            && delta.abs() >= 0.5
        {
            let sign = if delta > 0.0 { "+" } else { "" };
            parts.push(format!(
                "{sign}{} {}",
                delta.round() as i32,
                need.display_short_name(lang).to_lowercase()
            ));
        }
    }
    if parts.is_empty() {
        action.name.resolve(lang).to_string()
    } else {
        format!("{} · {}", action.name.resolve(lang), parts.join(", "))
    }
}

/// Returns a localized tooltip explaining why `action` is blocked when its target need(s)
/// are already at 100%, or `None` when the action is not blocked by full needs.
pub(super) fn format_action_full_reason(
    action: &ActionSpec,
    schema: &CareSchema,
    needs: &std::collections::BTreeMap<String, f32>,
    lang: Language,
) -> Option<String> {
    let blocking = schema.blocking_full_needs(action, needs);
    if blocking.is_empty() {
        return None;
    }
    let names: Vec<&str> = blocking.iter().map(|n| n.name.resolve(lang)).collect();
    let joined = names.join(", ");
    Some(tr(lang, TextKey::CareNeedAlreadyFull).replace("{need}", &joined))
}

#[cfg(test)]
mod tests;
