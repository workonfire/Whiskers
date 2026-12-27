#[cfg(test)]
mod tests;

use std::sync::OnceLock;

use serde::{Deserialize, Deserializer, Serialize, Serializer};

include!(concat!(env!("OUT_DIR"), "/i18n_generated.rs"));

/// A supported UI & notification language discovered at build time from `po/*.po`
/// (with English always built in as the default source language).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Language(pub(crate) u16);

impl Default for Language {
    fn default() -> Self {
        Self::EN
    }
}

impl Language {
    /// Built-in English source language (`msgid` fallback).
    pub const EN: Self = Self(0);

    /// Returns all languages available in this build (English first, followed by
    /// all `po/*.po` catalogs in sorted order).
    pub fn all() -> &'static [Self] {
        &ALL_LANGUAGES
    }

    /// Parses a language code, display name, alias, or POSIX/BCP-47 locale string
    /// (e.g. `"pl"`, `"pl_PL.UTF-8"`, `"en-US"`, `"en_GB.utf8@euro"`, `"polski"`).
    /// Returns `None` for unsupported languages or generic `"C"` / `"POSIX"` locales.
    pub fn from_code(code: &str) -> Option<Self> {
        let trimmed = code.trim();
        if trimmed.is_empty() {
            return None;
        }
        let without_modifier = trimmed.split('@').next().unwrap_or(trimmed);
        let without_codeset = without_modifier
            .split('.')
            .next()
            .unwrap_or(without_modifier);
        let normalized = without_codeset.trim().to_ascii_lowercase();
        if normalized.is_empty() || normalized == "c" || normalized == "posix" {
            return None;
        }
        let underscored = normalized.replace('-', "_");

        // 1. Exact code match (e.g. "pl", "en", "pt_br" for `po/pt_BR.po`).
        for (idx, cat) in CATALOGS.iter().enumerate() {
            if cat.code.eq_ignore_ascii_case(&underscored) {
                return Some(Self(idx as u16));
            }
        }

        // 2. Display name or configured alias match (e.g. "polski", "polish", "english").
        for (idx, cat) in CATALOGS.iter().enumerate() {
            if cat.display_name.to_lowercase() == normalized
                || cat.aliases.iter().any(|a| a.eq_ignore_ascii_case(&normalized))
            {
                return Some(Self(idx as u16));
            }
        }

        // 3. Primary language subtag match (e.g. "pl_pl" -> "pl", "en_gb" -> "en").
        let primary = underscored.split('_').next().unwrap_or("");
        if !primary.is_empty() && primary != underscored {
            for (idx, cat) in CATALOGS.iter().enumerate() {
                if cat.code.eq_ignore_ascii_case(primary) {
                    return Some(Self(idx as u16));
                }
            }
            for (idx, cat) in CATALOGS.iter().enumerate() {
                if cat
                    .code
                    .split('_')
                    .next()
                    .map(|p| p.eq_ignore_ascii_case(primary))
                    .unwrap_or(false)
                {
                    return Some(Self(idx as u16));
                }
            }
        }

        None
    }

    pub fn code(self) -> &'static str {
        CATALOGS
            .get(self.0 as usize)
            .map(|c| c.code)
            .unwrap_or("en")
    }

    pub fn display_name(self) -> &'static str {
        CATALOGS
            .get(self.0 as usize)
            .map(|c| c.display_name)
            .unwrap_or("English")
    }

    /// GNU gettext `LANGUAGE` priority list for synchronizing GTK4/Libadwaita dialogs
    /// (e.g. `"pl_PL:pl:C"`, `"en_US:en:C"`).
    pub fn gettext_language(self) -> &'static str {
        CATALOGS
            .get(self.0 as usize)
            .map(|c| c.gettext_language)
            .unwrap_or("en_US:en:C")
    }
}

impl Serialize for Language {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(self.code())
    }
}

impl<'de> Deserialize<'de> for Language {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let raw = String::deserialize(deserializer)?;
        Self::from_code(&raw)
            .ok_or_else(|| serde::de::Error::custom(format!("unsupported language code: {raw}")))
    }
}

/// User-facing language preference stored in settings: either automatic detection
/// from the operating system locale, or an explicit manual override.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum LanguagePreference {
    #[default]
    Auto,
    Fixed(Language),
}

impl LanguagePreference {
    pub fn from_code(code: &str) -> Option<Self> {
        match code.trim().to_ascii_lowercase().as_str() {
            "auto" | "system" | "default" => Some(Self::Auto),
            _ => Language::from_code(code).map(Self::Fixed),
        }
    }

    pub fn code(self) -> &'static str {
        match self {
            Self::Auto => "auto",
            Self::Fixed(lang) => lang.code(),
        }
    }

    /// Resolves this preference into a concrete [`Language`], consulting
    /// [`system_language`] when set to [`Self::Auto`].
    pub fn resolve(self) -> Language {
        self.resolve_with_system(system_language())
    }

    /// Deterministic variant of [`Self::resolve`] using a supplied system language.
    pub fn resolve_with_system(self, system: Language) -> Language {
        match self {
            Self::Auto => system,
            Self::Fixed(lang) => lang,
        }
    }
}

impl From<Language> for LanguagePreference {
    fn from(lang: Language) -> Self {
        Self::Fixed(lang)
    }
}

impl Serialize for LanguagePreference {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(self.code())
    }
}

impl<'de> Deserialize<'de> for LanguagePreference {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let raw = String::deserialize(deserializer)?;
        // Unknown codes (e.g. if a community `.po` file was removed) gracefully fall back to Auto.
        Ok(Self::from_code(&raw).unwrap_or(Self::Auto))
    }
}

static SYSTEM_LANGUAGE: OnceLock<Language> = OnceLock::new();

/// Detects the operating system's preferred UI language once per process,
/// falling back to [`Language::EN`] when unset or unsupported.
///
/// The result is cached on first call so later in-process locale overrides
/// (such as switching GTK/Libadwaita's `LANGUAGE` variable) do not overwrite
/// the originally detected system language.
pub fn system_language() -> Language {
    *SYSTEM_LANGUAGE.get_or_init(detect_system_language_uncached)
}

fn non_empty_trimmed(val: Option<&str>) -> Option<&str> {
    val.map(str::trim).filter(|s| !s.is_empty())
}

fn is_c_or_posix_locale(val: &str) -> bool {
    let trimmed = val.trim();
    trimmed.eq_ignore_ascii_case("C") || trimmed.eq_ignore_ascii_case("POSIX")
}

/// Resolves a supported [`Language`] from POSIX/GNU gettext locale environment variables
/// (`LANGUAGE`, `LC_ALL`, `LC_MESSAGES`, `LANG`), returning `None` if none are set or
/// none match a supported language.
pub fn detect_language_from_env(
    language: Option<&str>,
    lc_all: Option<&str>,
    lc_messages: Option<&str>,
    lang: Option<&str>,
) -> Option<Language> {
    let effective_locale = non_empty_trimmed(lc_all)
        .or_else(|| non_empty_trimmed(lc_messages))
        .or_else(|| non_empty_trimmed(lang));

    // Per GNU gettext rules, an explicit "C" or "POSIX" locale disables `LANGUAGE`.
    if let Some(loc) = effective_locale
        && is_c_or_posix_locale(loc)
    {
        return None;
    }

    if let Some(list) = non_empty_trimmed(language) {
        for entry in list.split(':') {
            let trimmed = entry.trim();
            if is_c_or_posix_locale(trimmed) {
                return None;
            }
            if let Some(parsed) = Language::from_code(trimmed) {
                return Some(parsed);
            }
        }
    }

    effective_locale.and_then(Language::from_code)
}

fn detect_system_language_uncached() -> Language {
    let env_language = std::env::var("LANGUAGE").ok();
    let env_lc_all = std::env::var("LC_ALL").ok();
    let env_lc_messages = std::env::var("LC_MESSAGES").ok();
    let env_lang = std::env::var("LANG").ok();

    let has_any_env = non_empty_trimmed(env_language.as_deref()).is_some()
        || non_empty_trimmed(env_lc_all.as_deref()).is_some()
        || non_empty_trimmed(env_lc_messages.as_deref()).is_some()
        || non_empty_trimmed(env_lang.as_deref()).is_some();

    if let Some(found) = detect_language_from_env(
        env_language.as_deref(),
        env_lc_all.as_deref(),
        env_lc_messages.as_deref(),
        env_lang.as_deref(),
    ) {
        return found;
    }

    #[cfg(windows)]
    if !has_any_env
        && let Some(found) = detect_windows_ui_language()
    {
        return found;
    }

    #[cfg(not(windows))]
    let _ = has_any_env;

    Language::EN
}

#[cfg(windows)]
fn detect_windows_ui_language() -> Option<Language> {
    const MUI_LANGUAGE_NAME: u32 = 0x8;
    const LOCALE_NAME_MAX_LENGTH: usize = 85;

    unsafe extern "system" {
        fn GetUserPreferredUILanguages(
            dw_flags: u32,
            pul_num_languages: *mut u32,
            pwsz_languages_buffer: *mut u16,
            pcch_languages_buffer: *mut u32,
        ) -> i32;
        fn GetUserDefaultLocaleName(lp_locale_name: *mut u16, cch_locale_name: i32) -> i32;
    }

    let mut num_langs: u32 = 0;
    let mut buf_len: u32 = 0;
    // SAFETY: Querying required buffer length with null pointer is documented Win32 API usage.
    let ok = unsafe {
        GetUserPreferredUILanguages(
            MUI_LANGUAGE_NAME,
            &mut num_langs,
            std::ptr::null_mut(),
            &mut buf_len,
        )
    };
    if ok != 0 && buf_len > 1 {
        let mut buf = vec![0u16; buf_len as usize];
        // SAFETY: `buf` has capacity `buf_len` UTF-16 code units as returned above.
        let ok = unsafe {
            GetUserPreferredUILanguages(
                MUI_LANGUAGE_NAME,
                &mut num_langs,
                buf.as_mut_ptr(),
                &mut buf_len,
            )
        };
        if ok != 0 {
            for chunk in buf.split(|&c| c == 0) {
                if chunk.is_empty() {
                    break;
                }
                if let Ok(tag) = String::from_utf16(chunk)
                    && let Some(lang) = Language::from_code(&tag)
                {
                    return Some(lang);
                }
            }
        }
    }

    let mut locale_buf = [0u16; LOCALE_NAME_MAX_LENGTH];
    // SAFETY: `locale_buf` is a writable UTF-16 buffer of `LOCALE_NAME_MAX_LENGTH` code units.
    let len = unsafe { GetUserDefaultLocaleName(locale_buf.as_mut_ptr(), locale_buf.len() as i32) };
    if len > 1 {
        let slice = &locale_buf[..(len as usize).saturating_sub(1)];
        if let Ok(tag) = String::from_utf16(slice) {
            return Language::from_code(&tag);
        }
    }

    None
}

/// Returns the translated string for `(lang, key)`, falling back to English when a
/// catalog omits an entry.
pub fn tr(lang: Language, key: TextKey) -> &'static str {
    let catalog = CATALOGS.get(lang.0 as usize).unwrap_or(&CATALOGS[0]);
    catalog.strings[key as usize]
}
