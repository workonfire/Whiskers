use thiserror::Error;

#[derive(Debug, Error)]
pub enum AssetError {
    #[error("Failed to read asset file: {0}")]
    Io(#[from] std::io::Error),
    #[error("Failed to parse TOML manifest: {0}")]
    Toml(#[from] toml::de::Error),
    #[error("Unsupported character manifest schema_version {found} (expected {expected})")]
    UnsupportedSchemaVersion { found: u32, expected: u32 },
    #[error("Character '{0}' not found")]
    CharacterNotFound(String),
    #[error("Skin '{skin_id}' not found for character '{character_id}'")]
    SkinNotFound {
        character_id: String,
        skin_id: String,
    },
    #[error("Failed to decode PNG sprite sheet: {0}")]
    Png(String),
    #[error("Failed to parse or render SVG sprite sheet: {0}")]
    Svg(String),
}
