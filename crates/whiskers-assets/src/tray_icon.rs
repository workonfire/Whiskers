use std::path::{Path, PathBuf};

use crate::AssetError;

pub const APP_ICON_NAME: &str = "eu.wzium.Whiskers";
pub const APP_ICON_SYMBOLIC_NAME: &str = "eu.wzium.Whiskers-symbolic";

const APP_ICON_SCALABLE_SVG: &[u8] =
    include_bytes!("../../../assets/icons/hicolor/scalable/apps/eu.wzium.Whiskers.svg");
const APP_ICON_SYMBOLIC_SVG: &[u8] =
    include_bytes!("../../../assets/icons/hicolor/symbolic/apps/eu.wzium.Whiskers-symbolic.svg");

/// Rasterizes the embedded full-color application SVG into a square premultiplied RGBA8 bitmap
/// (used for Wayland `xdg_toplevel_icon_v1` and X11 `_NET_WM_ICON`).
pub fn embedded_app_icon_rgba_premultiplied(size: u32) -> Option<(u32, u32, Vec<u8>)> {
    if size == 0 {
        return None;
    }
    let opt = resvg::usvg::Options::default();
    let tree = resvg::usvg::Tree::from_data(APP_ICON_SCALABLE_SVG, &opt).ok()?;
    let svg_size = tree.size();
    let sx = size as f32 / svg_size.width().max(1.0);
    let sy = size as f32 / svg_size.height().max(1.0);
    let mut pixmap = resvg::tiny_skia::Pixmap::new(size, size)?;
    resvg::render(
        &tree,
        resvg::tiny_skia::Transform::from_scale(sx, sy),
        &mut pixmap.as_mut(),
    );
    Some((size, size, pixmap.take()))
}

/// Rasterizes the embedded symbolic SVG into monochrome StatusNotifierItem ARGB32 pixmaps
/// (32x32 and 64x64) as a crisp fallback for tray hosts that don't resolve `IconName`.
pub fn embedded_tray_icons_argb32() -> Vec<(i32, i32, Vec<u8>)> {
    [32u32, 64u32]
        .into_iter()
        .filter_map(|size| rasterize_symbolic_svg_to_argb32(APP_ICON_SYMBOLIC_SVG, size).ok())
        .collect()
}

/// Returns the first absolute icon-theme search directory that provides our symbolic tray icon.
pub fn tray_icon_theme_path() -> Option<PathBuf> {
    let rel = Path::new("hicolor/symbolic/apps/eu.wzium.Whiskers-symbolic.svg");
    icon_theme_search_dirs()
        .into_iter()
        .find(|dir| dir.join(rel).is_file())
        .map(|dir| dir.canonicalize().unwrap_or(dir))
}

/// Returns candidate icon theme search roots (directories containing `hicolor/`) that exist on disk.
pub fn icon_theme_search_dirs() -> Vec<PathBuf> {
    let mut candidates = vec![PathBuf::from("assets/icons")];
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            candidates.push(dir.join("assets/icons"));
            candidates.push(dir.join("../share/icons"));
            candidates.push(dir.join("../share/Whiskers/assets/icons"));
            candidates.push(dir.join("../../assets/icons"));
        }
    }
    candidates.push(PathBuf::from("/app/share/icons"));
    candidates.push(PathBuf::from("/usr/share/Whiskers/assets/icons"));

    let mut out = Vec::new();
    for dir in candidates {
        if dir.join("hicolor").is_dir() && !out.contains(&dir) {
            out.push(dir);
        }
    }
    out
}

fn rasterize_symbolic_svg_to_argb32(
    bytes: &[u8],
    size: u32,
) -> Result<(i32, i32, Vec<u8>), AssetError> {
    let opt = resvg::usvg::Options::default();
    let tree =
        resvg::usvg::Tree::from_data(bytes, &opt).map_err(|e| AssetError::Svg(e.to_string()))?;

    let svg_size = tree.size();
    let sx = size as f32 / svg_size.width().max(1.0);
    let sy = size as f32 / svg_size.height().max(1.0);
    let mut pixmap = resvg::tiny_skia::Pixmap::new(size, size)
        .ok_or_else(|| AssetError::Svg(format!("invalid tray icon size {size}x{size}")))?;
    resvg::render(
        &tree,
        resvg::tiny_skia::Transform::from_scale(sx, sy),
        &mut pixmap.as_mut(),
    );

    // StatusNotifierItem expects unpremultiplied network-byte-order ARGB32.
    // Tint the symbolic silhouette to light monochrome (#EBEBEB) so fallback pixmaps remain
    // legible on dark top bars/trays when a host doesn't recolor the theme SVG itself.
    const SYMBOLIC_FALLBACK_RGB: u8 = 0xEB;
    let mut argb = Vec::with_capacity((size * size * 4) as usize);
    for px in pixmap.data().chunks_exact(4) {
        let a = px[3];
        if a == 0 {
            argb.extend_from_slice(&[0, 0, 0, 0]);
        } else {
            argb.push(a);
            argb.push(SYMBOLIC_FALLBACK_RGB);
            argb.push(SYMBOLIC_FALLBACK_RGB);
            argb.push(SYMBOLIC_FALLBACK_RGB);
        }
    }

    Ok((size as i32, size as i32, argb))
}
