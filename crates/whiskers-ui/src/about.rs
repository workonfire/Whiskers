use std::cell::RefCell;
use std::rc::Rc;

use gtk4::prelude::*;
use gtk4::{gio, glib};
use libadwaita as adw;
use libadwaita::prelude::*;
use whiskers_core::{Language, PetSettings, TextKey, tr};

const APP_ICON_ID: &str = "eu.wzium.Whiskers";
const APP_VERSION: &str = env!("CARGO_PKG_VERSION");
const APP_AUTHOR: &str = "workonfire";
const APP_DEVELOPER: &str = "workonfire <kolucki62@gmail.com>";
const APP_COPYRIGHT: &str = "© 2026 workonfire";
const APP_REPOSITORY_URL: &str = env!("CARGO_PKG_REPOSITORY");
const APP_ISSUES_URL: &str = "https://github.com/workonfire/Whiskers/issues";

const STACKS_APP_ID: &str = "eu.wzium.Stacks";
const STACKS_APPSTREAM_URI: &str = "appstream:eu.wzium.Stacks";
const STACKS_NAME: &str = "Stacks";
const STACKS_URL: &str = "https://github.com/workonfire/Stacks";

#[derive(Clone)]
pub(crate) struct AboutSection {
    pub(crate) group: adw::PreferencesGroup,
    about_row: adw::ActionRow,
}

impl AboutSection {
    pub(crate) fn build(initial_lang: Language, settings_state: Rc<RefCell<PetSettings>>) -> Self {
        let group = adw::PreferencesGroup::builder()
            .title(glib::markup_escape_text(tr(
                initial_lang,
                TextKey::SectionAbout,
            )))
            .build();

        let app_icon = gtk4::Image::builder()
            .icon_name(APP_ICON_ID)
            .pixel_size(32)
            .valign(gtk4::Align::Center)
            .build();
        let arrow_icon = gtk4::Image::builder()
            .icon_name("go-next-symbolic")
            .valign(gtk4::Align::Center)
            .build();
        arrow_icon.add_css_class("dim-label");

        let about_row = adw::ActionRow::builder()
            .title(tr(initial_lang, TextKey::ActionAbout))
            .subtitle(format!("v{APP_VERSION}"))
            .activatable(true)
            .build();
        about_row.add_prefix(&app_icon);
        about_row.add_suffix(&arrow_icon);
        about_row.connect_activated(move |row| {
            let cur_lang = settings_state.borrow().resolved_language();
            present_about_dialog(row, cur_lang);
        });

        group.add(&about_row);

        Self { group, about_row }
    }

    pub(crate) fn sync(&self, lang: Language) {
        self.group
            .set_title(&glib::markup_escape_text(tr(lang, TextKey::SectionAbout)));
        self.about_row.set_title(tr(lang, TextKey::ActionAbout));
    }
}

pub(crate) fn present_about_dialog(parent: &impl IsA<gtk4::Widget>, lang: Language) {
    crate::locale::apply_gtk_language(lang);

    let about = adw::AboutDialog::builder()
        .application_name(tr(lang, TextKey::AppTitle))
        .application_icon(APP_ICON_ID)
        .version(APP_VERSION)
        .developer_name(APP_AUTHOR)
        .developers([APP_DEVELOPER])
        .copyright(APP_COPYRIGHT)
        .comments(tr(lang, TextKey::AboutSubtitle))
        .website(APP_REPOSITORY_URL)
        .issue_url(APP_ISSUES_URL)
        .license_type(gtk4::License::Gpl30)
        .build();

    // Libadwaita >= 1.10 allows overriding the "Other Apps" section header so it follows
    // Whiskers' in-app language switch; Libadwaita 1.7–1.9 falls back to its built-in title.
    if about.find_property("other-apps-title").is_some() {
        about.set_property("other-apps-title", tr(lang, TextKey::SectionOtherApps));
    }

    about.add_other_app(
        STACKS_APP_ID,
        STACKS_NAME,
        tr(lang, TextKey::OtherAppStacksDescription),
    );

    let parent_win = parent
        .root()
        .and_downcast::<gtk4::Window>()
        .map(|w| w.downgrade());
    about.connect_activate_link(move |dialog, uri| {
        if uri == STACKS_APPSTREAM_URI {
            let win = dialog
                .root()
                .and_downcast::<gtk4::Window>()
                .or_else(|| parent_win.as_ref().and_then(glib::WeakRef::upgrade));
            gtk4::UriLauncher::new(STACKS_URL).launch(win.as_ref(), gio::Cancellable::NONE, |_| {});
            return true;
        }
        false
    });

    about.present(Some(parent));
}
