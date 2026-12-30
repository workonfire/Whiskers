use std::collections::{HashMap, HashSet};
use std::fs::File;
use std::io::BufReader;
use std::path::Path;

use whiskers_core::{CareSchema, MinigameConfig};

use crate::AssetError;
use crate::image_decode::{
    decode_png_premultiplied, is_svg_path, parse_svg_tree, render_svg_to_pixmap,
};

/// Default rasterization size (in pixels) for character-bundled SVG icons.
pub const DEFAULT_ICON_PX: u32 = 32;

/// Decoded premultiplied RGBA8 icon bitmap ready for blitting in `QuickMenuBubble` or GTK4.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LoadedIcon {
    pub width: u32,
    pub height: u32,
    pub rgba_premultiplied: Vec<u8>,
}

impl LoadedIcon {
    /// Loads an icon from disk, supporting `.svg` (rasterized to `target_px×target_px`) and `.png`.
    pub fn load_path(path: &Path, target_px: u32) -> Result<Self, AssetError> {
        if is_svg_path(path) {
            let bytes = std::fs::read(path)?;
            Self::load_svg_bytes(&bytes, target_px)
        } else {
            Self::load_png(path)
        }
    }

    pub fn load_svg_bytes(bytes: &[u8], target_px: u32) -> Result<Self, AssetError> {
        let tree = parse_svg_tree(bytes)?;

        let size = target_px.max(8);
        let svg_w = tree.size().width().max(1.0);
        let svg_h = tree.size().height().max(1.0);
        let scale = (size as f32 / svg_w).min(size as f32 / svg_h);
        let dx = (size as f32 - svg_w * scale) * 0.5;
        let dy = (size as f32 - svg_h * scale) * 0.5;

        let xf = resvg::tiny_skia::Transform::from_scale(scale, scale).post_translate(dx, dy);
        let pixmap = render_svg_to_pixmap(&tree, size, size, xf)?;

        Ok(Self {
            width: size,
            height: size,
            rgba_premultiplied: pixmap.take(),
        })
    }

    pub fn load_png(path: &Path) -> Result<Self, AssetError> {
        let file = File::open(path)?;
        let (width, height, rgba_premultiplied) = decode_png_premultiplied(BufReader::new(file))?;
        Ok(Self {
            width,
            height,
            rgba_premultiplied,
        })
    }
}

/// Collection of custom icons bundled with a character/skin pack (`icons/*.svg`, `icons/*.png`,
/// or explicit relative paths referenced by `[[needs]]`, `[[actions]]`, and `[[minigames]]`).
#[derive(Debug, Clone, Default)]
pub struct CharacterIcons {
    pub by_key: HashMap<String, LoadedIcon>,
}

impl CharacterIcons {
    pub fn is_empty(&self) -> bool {
        self.by_key.is_empty()
    }

    pub fn get(&self, key: &str) -> Option<&LoadedIcon> {
        self.by_key.get(key).or_else(|| {
            let trimmed = key.trim_start_matches("./");
            self.by_key.get(trimmed)
        })
    }

    pub fn load_from_dir(char_dir: &Path, skin_dir: Option<&Path>, schema: &CareSchema) -> Self {
        let mut by_key = HashMap::new();

        // 1. Load all explicitly referenced relative icon paths from CareSchema.
        let mut refs = HashSet::new();
        for need in &schema.needs {
            if let Some(icon) = &need.icon {
                refs.insert(icon.clone());
            }
        }
        for action in &schema.actions {
            if let Some(icon) = &action.icon {
                refs.insert(icon.clone());
            }
            if let Some(icon) = &action.active_icon {
                refs.insert(icon.clone());
            }
        }
        for mg in &schema.minigames {
            match &mg.config {
                MinigameConfig::WhackTargets { params } => {
                    for item in params.good_items.iter().chain(params.bad_items.iter()) {
                        if let Some(icon) = &item.icon {
                            refs.insert(icon.clone());
                        }
                    }
                }
                MinigameConfig::CatchDrop { params } => {
                    for item in params.good_items.iter().chain(params.bad_items.iter()) {
                        if let Some(icon) = &item.icon {
                            refs.insert(icon.clone());
                        }
                    }
                }
                MinigameConfig::MemoryMatch { params } => {
                    for item in &params.items {
                        if let Some(icon) = &item.icon {
                            refs.insert(icon.clone());
                        }
                    }
                }
                MinigameConfig::CupShuffle { params } => {
                    if let Some(item) = &params.target_item
                        && let Some(icon) = &item.icon
                    {
                        refs.insert(icon.clone());
                    }
                }
                MinigameConfig::TimingBar { .. }
                | MinigameConfig::CommandType { .. }
                | MinigameConfig::SequenceRepeat { .. }
                | MinigameConfig::PetZone { .. } => {}
            }
        }

        for rel in refs {
            if !looks_like_icon_path(&rel) {
                continue;
            }
            let candidate = skin_dir
                .map(|d| d.join(&rel))
                .filter(|p| p.is_file())
                .or_else(|| {
                    let p = char_dir.join(&rel);
                    p.is_file().then_some(p)
                });
            if let Some(path) = candidate
                && let Ok(loaded) = LoadedIcon::load_path(&path, DEFAULT_ICON_PX)
            {
                by_key.insert(rel, loaded);
            }
        }

        // 2. Also scan convention `icons/` folders (character first, then skin overrides).
        scan_icons_dir(&char_dir.join("icons"), &mut by_key);
        if let Some(sdir) = skin_dir {
            scan_icons_dir(&sdir.join("icons"), &mut by_key);
        }

        Self { by_key }
    }

    pub fn merge_from(&mut self, other: CharacterIcons) {
        for (k, v) in other.by_key {
            self.by_key.insert(k, v);
        }
    }
}

fn looks_like_icon_path(key: &str) -> bool {
    let lower = key.to_ascii_lowercase();
    key.contains('/') || lower.ends_with(".svg") || lower.ends_with(".png")
}

fn scan_icons_dir(icons_dir: &Path, out: &mut HashMap<String, LoadedIcon>) {
    let Ok(entries) = std::fs::read_dir(icons_dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if !path.is_file() {
            continue;
        }
        let ext = path.extension().and_then(|e| e.to_str()).unwrap_or("");
        if !ext.eq_ignore_ascii_case("svg") && !ext.eq_ignore_ascii_case("png") {
            continue;
        }
        let Ok(loaded) = LoadedIcon::load_path(&path, DEFAULT_ICON_PX) else {
            continue;
        };
        if let Some(fname) = path.file_name().and_then(|s| s.to_str()) {
            out.insert(format!("icons/{fname}"), loaded.clone());
        }
        if let Some(stem) = path.file_stem().and_then(|s| s.to_str()) {
            // Prefer SVG over PNG when both exist for the same stem.
            if ext.eq_ignore_ascii_case("svg") || !out.contains_key(stem) {
                out.insert(stem.to_string(), loaded);
            }
        }
    }
}
