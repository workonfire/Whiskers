use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::i18n::Language;

/// Localized text field accepting either a plain string or a language-code map
/// (e.g. `name = "pacman -Syu"` or `name = { pl = "Aktualność", en = "Freshness" }`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum LocalizedText {
    Plain(String),
    Map(BTreeMap<String, String>),
}

impl Default for LocalizedText {
    fn default() -> Self {
        Self::Plain(String::new())
    }
}

impl LocalizedText {
    pub fn plain(text: impl Into<String>) -> Self {
        Self::Plain(text.into())
    }

    pub fn en_pl(en: impl Into<String>, pl: impl Into<String>) -> Self {
        let mut map = BTreeMap::new();
        map.insert("en".to_string(), en.into());
        map.insert("pl".to_string(), pl.into());
        Self::Map(map)
    }

    pub fn resolve(&self, lang: Language) -> &str {
        self.resolve_code(lang.code())
    }

    pub fn resolve_code(&self, lang_code: &str) -> &str {
        match self {
            Self::Plain(s) => s.as_str(),
            Self::Map(map) => lookup_lang_map(map, lang_code)
                .or_else(|| map.get("en").map(String::as_str))
                .or_else(|| map.values().next().map(String::as_str))
                .unwrap_or(""),
        }
    }

    pub fn is_empty(&self) -> bool {
        match self {
            Self::Plain(s) => s.trim().is_empty(),
            Self::Map(map) => map.values().all(|v| v.trim().is_empty()),
        }
    }

    /// Canonical English/fallback label useful for deterministic sorting and log output.
    pub fn canonical(&self) -> &str {
        self.resolve_code("en")
    }

    /// Returns `true` when this value provides an explicit non-empty entry for `lang_code`
    /// (or is a plain language-independent string).
    pub fn has_language(&self, lang_code: &str) -> bool {
        match self {
            Self::Plain(s) => !s.trim().is_empty(),
            Self::Map(map) => map
                .get(lang_code)
                .map(|v| !v.trim().is_empty())
                .unwrap_or(false),
        }
    }
}

impl std::fmt::Display for LocalizedText {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.canonical())
    }
}

impl From<&str> for LocalizedText {
    fn from(s: &str) -> Self {
        Self::Plain(s.to_string())
    }
}

impl From<String> for LocalizedText {
    fn from(s: String) -> Self {
        Self::Plain(s)
    }
}

fn lookup_lang_map<'a>(map: &'a BTreeMap<String, String>, lang_code: &str) -> Option<&'a str> {
    if let Some(v) = map.get(lang_code)
        && !v.is_empty()
    {
        return Some(v.as_str());
    }
    let normalized = lang_code.trim().replace('-', "_");
    if let Some((_, v)) = map
        .iter()
        .find(|(k, v)| !v.is_empty() && k.replace('-', "_").eq_ignore_ascii_case(&normalized))
    {
        return Some(v.as_str());
    }
    let primary = normalized.split('_').next().unwrap_or("");
    if !primary.is_empty()
        && !primary.eq_ignore_ascii_case(&normalized)
        && let Some((_, v)) = map
            .iter()
            .find(|(k, v)| !v.is_empty() && k.eq_ignore_ascii_case(primary))
    {
        return Some(v.as_str());
    }
    None
}

/// Lightweight sound identifier covering both built-in lifecycle/system sounds
/// and arbitrary custom character action/mini-game sounds.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(transparent)]
pub struct SoundId(pub String);

impl SoundId {
    pub const HAPPY: &'static str = "happy";
    pub const VOCAL: &'static str = "vocal";
    pub const CHIRP: &'static str = "chirp";
    pub const YAWN: &'static str = "yawn";
    pub const SLEEP_AMBIENT: &'static str = "sleep_ambient";
    pub const SULKING: &'static str = "sulking";
    pub const SURPRISED: &'static str = "surprised";
    pub const MUNCH: &'static str = "munch";
    pub const SLURP: &'static str = "slurp";
    pub const SPLASH: &'static str = "splash";
    pub const BOUNCE: &'static str = "bounce";
    pub const COIN: &'static str = "coin";
    pub const POMODORO_BELL: &'static str = "pomodoro_bell";

    pub const ALL_BUILTIN: [&'static str; 13] = [
        Self::HAPPY,
        Self::VOCAL,
        Self::CHIRP,
        Self::YAWN,
        Self::SLEEP_AMBIENT,
        Self::SULKING,
        Self::SURPRISED,
        Self::MUNCH,
        Self::SLURP,
        Self::SPLASH,
        Self::BOUNCE,
        Self::COIN,
        Self::POMODORO_BELL,
    ];

    pub fn new(id: impl Into<String>) -> Self {
        Self(id.into())
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// Returns `true` if this sound ID is one of the built-in global/voice-profile sounds.
    pub fn is_builtin(&self) -> bool {
        Self::ALL_BUILTIN.contains(&self.0.as_str())
    }

    /// Returns `true` for character voice sounds suppressed under `VoiceProfile::Silent`
    /// unless explicitly provided by the character pack.
    pub fn is_vocal(&self) -> bool {
        matches!(
            self.0.as_str(),
            Self::HAPPY
                | Self::VOCAL
                | Self::CHIRP
                | Self::YAWN
                | Self::SLEEP_AMBIENT
                | Self::SULKING
                | Self::SURPRISED
        )
    }
}

impl From<&str> for SoundId {
    fn from(value: &str) -> Self {
        Self(value.to_string())
    }
}

impl From<String> for SoundId {
    fn from(value: String) -> Self {
        Self(value)
    }
}

/// Returns `true` when a need value (`0.0..=100.0`) displays as 100% (i.e. `>= 99.5`).
pub fn is_need_full(value: f32) -> bool {
    value.clamp(0.0, 100.0).round() as u32 >= 100
}

/// Parses `"#RRGGBB"` into `[r, g, b]`.
pub fn parse_hex_color_rgb(hex: &str) -> Option<[u8; 3]> {
    let s = hex.trim().strip_prefix('#').unwrap_or(hex.trim());
    if s.len() != 6 {
        return None;
    }
    let r = u8::from_str_radix(&s[0..2], 16).ok()?;
    let g = u8::from_str_radix(&s[2..4], 16).ok()?;
    let b = u8::from_str_radix(&s[4..6], 16).ok()?;
    Some([r, g, b])
}
