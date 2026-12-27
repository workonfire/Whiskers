use thiserror::Error;

#[derive(Debug, Error)]
pub enum AssetError {
    #[error("Failed to read asset file: {0}")]
    Io(#[from] std::io::Error),
    #[error("Failed to parse TOML manifest: {0}")]
    Toml(#[from] toml::de::Error),
    #[error("Failed to decode PNG sprite sheet: {0}")]
    Png(String),
    #[error("Failed to parse or render SVG sprite sheet: {0}")]
    Svg(String),
}
