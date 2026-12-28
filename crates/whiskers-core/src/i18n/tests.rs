use super::*;
use crate::care::PetSettings;

fn pl() -> Language {
    Language::from_code("pl").expect("po/pl.po should be compiled into whiskers-core")
}

#[test]
fn loads_po_catalogs_and_translates_context_sensitive_keys() {
    let all = Language::all();
    assert!(all.contains(&Language::EN));
    assert!(all.contains(&pl()));
    assert_eq!(Language::EN.code(), "en");
    assert_eq!(Language::EN.display_name(), "English");
    assert_eq!(pl().code(), "pl");
    assert_eq!(pl().display_name(), "Polski");
    assert_eq!(pl().gettext_language(), "pl_PL:pl:C");

    // Same English msgid with different msgctxt translates distinctly in Polish.
    assert_eq!(tr(Language::EN, TextKey::ActionPet), "Pet");
    assert_eq!(tr(Language::EN, TextKey::QuickTilePet), "Pet");
    assert_eq!(tr(pl(), TextKey::ActionPet), "Pogłaszcz");
    assert_eq!(tr(pl(), TextKey::QuickTilePet), "Głaszcz");

    assert_eq!(tr(Language::EN, TextKey::ActionSleep), "Sleep");
    assert_eq!(tr(Language::EN, TextKey::QuickTileSleep), "Sleep");
    assert_eq!(tr(pl(), TextKey::ActionSleep), "Połóż spać");
    assert_eq!(tr(pl(), TextKey::QuickTileSleep), "Śpij");

    assert_eq!(tr(Language::EN, TextKey::SectionSystem), "System");
    assert_eq!(tr(Language::EN, TextKey::LanguageSystemAuto), "System");
    assert_eq!(tr(pl(), TextKey::SectionSystem), "System");
    assert_eq!(tr(pl(), TextKey::LanguageSystemAuto), "Systemowy");

    // Migrated minigame & category strings come from po/pl.po as well.
    assert_eq!(tr(pl(), TextKey::MinigameTimingStop), "Zatrzymaj! (Spacja)");
    assert_eq!(tr(pl(), TextKey::CategoryLinuxDistros), "Dystrybucje Linuksa");
}

#[test]
fn parses_language_codes_and_locales() {
    assert_eq!(Language::default(), Language::EN);
    assert_eq!(Language::from_code("pl"), Some(pl()));
    assert_eq!(Language::from_code("PL_PL"), Some(pl()));
    assert_eq!(Language::from_code("pl_PL.UTF-8"), Some(pl()));
    assert_eq!(Language::from_code("pl-PL"), Some(pl()));
    assert_eq!(Language::from_code("polski"), Some(pl()));
    assert_eq!(Language::from_code("polish"), Some(pl()));
    assert_eq!(Language::from_code("en-US"), Some(Language::EN));
    assert_eq!(Language::from_code("en_GB.utf8@euro"), Some(Language::EN));
    assert_eq!(Language::from_code("en_AU"), Some(Language::EN));
    assert_eq!(Language::from_code("xx"), None);
    assert_eq!(Language::from_code("xx_XX.UTF-8"), None);
    assert_eq!(Language::from_code("C"), None);
    assert_eq!(Language::from_code("C.UTF-8"), None);
    assert_eq!(Language::from_code("POSIX"), None);
    assert_eq!(Language::from_code("   "), None);
}

#[test]
fn language_preference_defaults_to_auto_and_resolves_with_override() {
    assert_eq!(LanguagePreference::default(), LanguagePreference::Auto);
    assert_eq!(
        LanguagePreference::from_code("auto"),
        Some(LanguagePreference::Auto)
    );
    assert_eq!(
        LanguagePreference::from_code("system"),
        Some(LanguagePreference::Auto)
    );
    assert_eq!(
        LanguagePreference::from_code("pl_PL.UTF-8"),
        Some(LanguagePreference::Fixed(pl()))
    );
    assert_eq!(
        LanguagePreference::from_code("en"),
        Some(LanguagePreference::Fixed(Language::EN))
    );
    assert_eq!(LanguagePreference::from_code("xx"), None);

    assert_eq!(
        LanguagePreference::Auto.resolve_with_system(pl()),
        pl()
    );
    assert_eq!(
        LanguagePreference::Auto.resolve_with_system(Language::EN),
        Language::EN
    );
    assert_eq!(
        LanguagePreference::Fixed(pl()).resolve_with_system(Language::EN),
        pl()
    );
    assert_eq!(
        LanguagePreference::Fixed(Language::EN).resolve_with_system(pl()),
        Language::EN
    );
}

#[test]
fn detects_language_from_posix_env_vars_with_gettext_precedence() {
    // Plain LANG
    assert_eq!(
        detect_language_from_env(None, None, None, Some("pl_PL.UTF-8")),
        Some(pl())
    );
    assert_eq!(
        detect_language_from_env(None, None, None, Some("en_GB.UTF-8")),
        Some(Language::EN)
    );
    // Unsupported LANG falls back to None (-> EN at top level)
    assert_eq!(
        detect_language_from_env(None, None, None, Some("xx_XX.UTF-8")),
        None
    );

    // LANGUAGE priority list overrides LANG/LC_MESSAGES/LC_ALL (when non-C)
    assert_eq!(
        detect_language_from_env(Some("pl_PL:pl:en_US"), None, None, Some("en_US.UTF-8")),
        Some(pl())
    );
    assert_eq!(
        detect_language_from_env(Some("xx:yy:pl:en"), None, None, Some("xx_XX.UTF-8")),
        Some(pl())
    );
    // C inside LANGUAGE stops search
    assert_eq!(
        detect_language_from_env(Some("C:pl"), None, None, Some("pl_PL.UTF-8")),
        None
    );

    // LC_MESSAGES overrides LANG; LC_ALL overrides both
    assert_eq!(
        detect_language_from_env(None, None, Some("en_US.UTF-8"), Some("pl_PL.UTF-8")),
        Some(Language::EN)
    );
    assert_eq!(
        detect_language_from_env(
            None,
            Some("pl_PL.UTF-8"),
            Some("en_US.UTF-8"),
            Some("en_US.UTF-8")
        ),
        Some(pl())
    );
    // Explicit unsupported LC_ALL overrides LANG rather than leaking LANG
    assert_eq!(
        detect_language_from_env(None, Some("xx_XX.UTF-8"), None, Some("pl_PL.UTF-8")),
        None
    );

    // Explicit C / POSIX locale disables LANGUAGE per GNU gettext
    assert_eq!(
        detect_language_from_env(Some("pl_PL:pl"), Some("C"), None, Some("pl_PL.UTF-8")),
        None
    );
    assert_eq!(
        detect_language_from_env(Some("pl_PL:pl"), None, Some("POSIX"), Some("pl_PL.UTF-8")),
        None
    );
}

#[test]
fn pet_settings_language_serde_supports_auto_explicit_unknown_and_missing() {
    let default_settings: PetSettings = serde_json::from_str("{}").unwrap();
    assert_eq!(default_settings.language, LanguagePreference::Auto);

    let auto_settings: PetSettings = serde_json::from_str(r#"{"language": "auto"}"#).unwrap();
    assert_eq!(auto_settings.language, LanguagePreference::Auto);

    let pl_settings: PetSettings = serde_json::from_str(r#"{"language": "pl"}"#).unwrap();
    assert_eq!(pl_settings.language, LanguagePreference::Fixed(pl()));

    let en_settings: PetSettings = serde_json::from_str(r#"{"language": "en"}"#).unwrap();
    assert_eq!(
        en_settings.language,
        LanguagePreference::Fixed(Language::EN)
    );

    // Unknown/removed language code falls back gracefully to Auto instead of failing save load.
    let unknown_settings: PetSettings = serde_json::from_str(r#"{"language": "xx"}"#).unwrap();
    assert_eq!(unknown_settings.language, LanguagePreference::Auto);

    let serialized = serde_json::to_string(&default_settings).unwrap();
    assert!(serialized.contains(r#""language":"auto""#));
}

#[test]
fn loads_all_bundled_languages_with_complete_catalogs_and_locale_aliases() {
    let expected = [
        ("en", "English", "en_US:en:C", "en-US"),
        ("de", "Deutsch", "de_DE:de:C", "de_DE.UTF-8"),
        ("es", "Español", "es_ES:es:C", "es-ES"),
        ("fr", "Français", "fr_FR:fr:C", "fr_FR.UTF-8"),
        ("it", "Italiano", "it_IT:it:C", "it_IT.UTF-8"),
        ("ja", "日本語", "ja_JP:ja:C", "ja_JP.UTF-8"),
        ("pl", "Polski", "pl_PL:pl:C", "pl_PL.UTF-8"),
        ("ru", "Русский", "ru_RU:ru:C", "ru_RU.UTF-8"),
        ("zh_CN", "简体中文", "zh_CN:zh:C", "zh_CN.UTF-8"),
    ];

    for (code, display_name, gettext_lang, sample_locale) in expected {
        let lang = Language::from_code(code)
            .unwrap_or_else(|| panic!("expected bundled language '{code}'"));
        assert!(Language::all().contains(&lang));
        assert_eq!(lang.code(), code);
        assert_eq!(lang.display_name(), display_name);
        assert_eq!(lang.gettext_language(), gettext_lang);
        assert_eq!(Language::from_code(sample_locale), Some(lang));
        assert_eq!(Language::from_code(display_name), Some(lang));
        assert!(!tr(lang, TextKey::TabCare).is_empty());
        assert!(!tr(lang, TextKey::TabSettings).is_empty());
        assert!(!tr(lang, TextKey::LanguageSystemAuto).is_empty());
        assert!(!tr(lang, TextKey::QuickTilePet).is_empty());
        assert!(!tr(lang, TextKey::QuickTileSleep).is_empty());
        assert!(!tr(lang, TextKey::UpdateErrorLaunchFailed).is_empty());
    }

    // Simplified Chinese aliases resolve cleanly.
    let zh = Language::from_code("zh_CN").unwrap();
    assert_eq!(Language::from_code("zh"), Some(zh));
    assert_eq!(Language::from_code("zh-CN"), Some(zh));
    assert_eq!(Language::from_code("zh-Hans"), Some(zh));
    assert_eq!(Language::from_code("chinese"), Some(zh));

    // Distinct non-English translations for core tabs across all new languages.
    assert_eq!(tr(Language::from_code("de").unwrap(), TextKey::TabSettings), "Einstellungen");
    assert_eq!(tr(Language::from_code("es").unwrap(), TextKey::TabSettings), "Ajustes");
    assert_eq!(tr(Language::from_code("fr").unwrap(), TextKey::TabSettings), "Paramètres");
    assert_eq!(tr(Language::from_code("it").unwrap(), TextKey::TabSettings), "Impostazioni");
    assert_eq!(tr(Language::from_code("ja").unwrap(), TextKey::TabSettings), "設定");
    assert_eq!(tr(Language::from_code("ru").unwrap(), TextKey::TabSettings), "Настройки");
    assert_eq!(tr(zh, TextKey::TabSettings), "设置");
}
