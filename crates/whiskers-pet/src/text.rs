use std::path::Path as FsPath;
#[cfg(target_os = "linux")]
use std::process::Command;
use std::sync::OnceLock;

use ab_glyph::{Font, FontArc, FontVec, GlyphId, PxScale, ScaleFont};
use tiny_skia::{Color, Pixmap};

static SYSTEM_UI_FONTS: OnceLock<(Option<FontArc>, Option<FontArc>)> = OnceLock::new();
static FALLBACK_UI_FONTS: OnceLock<(Vec<FontArc>, Vec<FontArc>)> = OnceLock::new();

/// Lazily loads and caches the system's regular and semibold/bold sans-serif TTF/OTF fonts.
pub(crate) fn system_ui_fonts() -> &'static (Option<FontArc>, Option<FontArc>) {
    SYSTEM_UI_FONTS.get_or_init(load_system_ui_fonts)
}

/// Lazily loads script fallback fonts (e.g. CJK for Japanese/Chinese) only when a glyph is
/// missing from the primary UI font.
fn fallback_ui_fonts() -> &'static (Vec<FontArc>, Vec<FontArc>) {
    FALLBACK_UI_FONTS.get_or_init(load_fallback_ui_fonts)
}

/// Selects the preferred regular or semibold/bold font from the cached system UI fonts.
/// Returns `(font, faux_bold)`.
pub(crate) fn select_font(semi_bold: bool) -> (Option<&'static FontArc>, bool) {
    let (regular, bold) = system_ui_fonts();
    if semi_bold {
        if let Some(bold) = bold.as_ref() {
            return (Some(bold), false);
        }
        return (regular.as_ref(), true);
    }
    (regular.as_ref().or(bold.as_ref()), false)
}

/// Converts a CSS-like em pixel size (`font-size: Npx`) into the vertical line-height
/// scale expected by `ab_glyph::PxScale`, ensuring consistent optical sizing across
/// different system fonts (e.g. Adwaita Sans vs. Noto Sans vs. DejaVu Sans).
pub(crate) fn css_px_to_ab_scale(font: &FontArc, css_px: f32) -> f32 {
    match font.units_per_em() {
        Some(upm) if upm > 0.0 => css_px * (font.height_unscaled() / upm),
        _ => css_px,
    }
}

fn font_height_ratio(font: &FontArc) -> f32 {
    match font.units_per_em() {
        Some(upm) if upm > 0.0 => (font.height_unscaled() / upm).max(0.1),
        _ => 1.0,
    }
}

/// Resolves the best font and optically matched `PxScale` for rendering `ch`.
/// Uses `primary` whenever it contains a glyph for `ch`; otherwise searches lazy
/// fallback fonts (such as Noto Sans CJK / Yu Gothic / Microsoft YaHei).
fn resolve_glyph_font<'a>(
    primary: &'a FontArc,
    ch: char,
    primary_px_size: f32,
) -> (&'a FontArc, GlyphId, PxScale) {
    let base_px = primary_px_size.max(1.0);
    let primary_gid = primary.glyph_id(ch);
    if primary_gid != GlyphId(0) || ch.is_control() {
        return (primary, primary_gid, PxScale::from(base_px));
    }

    let prefer_bold = SYSTEM_UI_FONTS
        .get()
        .and_then(|(_, bold)| bold.as_ref())
        .is_some_and(|bold| std::ptr::eq(bold as *const FontArc, primary as *const FontArc));

    let (regular_fb, bold_fb) = fallback_ui_fonts();
    let ordered_lists: [&[FontArc]; 2] = if prefer_bold {
        [bold_fb.as_slice(), regular_fb.as_slice()]
    } else {
        [regular_fb.as_slice(), bold_fb.as_slice()]
    };

    for list in ordered_lists {
        for fb in list {
            let gid = fb.glyph_id(ch);
            if gid != GlyphId(0) {
                let css_px = base_px / font_height_ratio(primary);
                let matched = (css_px * font_height_ratio(fb)).max(1.0);
                return (fb, gid, PxScale::from(matched));
            }
        }
    }

    (primary, primary_gid, PxScale::from(base_px))
}

/// Measures the horizontal advance width of `text` in pixels at `px_size`.
pub(crate) fn measure_text_px(font: &FontArc, text: &str, px_size: f32) -> f32 {
    let mut width = 0.0f32;
    let mut prev: Option<(*const FontArc, GlyphId)> = None;
    for ch in text.chars() {
        let (active_font, gid, scale) = resolve_glyph_font(font, ch, px_size);
        let scaled = active_font.as_scaled(scale);
        let font_ptr = active_font as *const FontArc;
        if let Some((prev_font, prev_gid)) = prev
            && prev_font == font_ptr
        {
            width += scaled.kern(prev_gid, gid);
        }
        width += scaled.h_advance(gid);
        prev = Some((font_ptr, gid));
    }
    width
}

/// Measures the exact inked bounding box `(min_x, min_y, max_x, max_y)` of `text`
/// in pixel coordinates relative to `(origin_x = 0.0, baseline_y = 0.0)`.
pub(crate) fn measure_text_ink_bounds_px(
    font: &FontArc,
    text: &str,
    px_size: f32,
) -> Option<(f32, f32, f32, f32)> {
    let mut pen_x = 0.0f32;
    let mut prev: Option<(*const FontArc, GlyphId)> = None;
    let mut min_x = f32::INFINITY;
    let mut min_y = f32::INFINITY;
    let mut max_x = f32::NEG_INFINITY;
    let mut max_y = f32::NEG_INFINITY;

    for ch in text.chars() {
        let (active_font, gid, scale) = resolve_glyph_font(font, ch, px_size);
        let scaled = active_font.as_scaled(scale);
        let font_ptr = active_font as *const FontArc;
        if let Some((prev_font, prev_gid)) = prev
            && prev_font == font_ptr
        {
            pen_x += scaled.kern(prev_gid, gid);
        }
        let glyph = gid.with_scale_and_position(scale, ab_glyph::point(pen_x, 0.0));
        if let Some(outlined) = active_font.outline_glyph(glyph) {
            let b = outlined.px_bounds();
            min_x = min_x.min(b.min.x);
            min_y = min_y.min(b.min.y);
            max_x = max_x.max(b.max.x);
            max_y = max_y.max(b.max.y);
        }
        pen_x += scaled.h_advance(gid);
        prev = Some((font_ptr, gid));
    }

    if min_x.is_finite() && max_x.is_finite() && min_y.is_finite() && max_y.is_finite() {
        Some((min_x, min_y, max_x, max_y))
    } else {
        None
    }
}

/// Rasterizes `text` into `pixmap` at pixel coordinates `(origin_x, baseline_y)` using
/// premultiplied alpha src-over blending.
#[allow(clippy::too_many_arguments)]
pub(crate) fn rasterize_text_into(
    pixmap: &mut Pixmap,
    font: &FontArc,
    text: &str,
    origin_x: f32,
    baseline_y: f32,
    px_size: f32,
    color: Color,
    faux_bold: bool,
    faux_bold_offset: f32,
) {
    rasterize_text_impl(
        pixmap,
        font,
        text,
        origin_x,
        baseline_y,
        px_size,
        color,
        faux_bold,
        faux_bold_offset,
        1.0,
    );
}

/// Rasterizes dark-on-light `text` with subtle stem-darkening (`coverage_gamma < 1.0`)
/// so small unhinted glyphs and diacritics remain crisp and readable at low pixel sizes.
#[allow(clippy::too_many_arguments)]
pub(crate) fn rasterize_text_crisp_into(
    pixmap: &mut Pixmap,
    font: &FontArc,
    text: &str,
    origin_x: f32,
    baseline_y: f32,
    px_size: f32,
    color: Color,
    faux_bold: bool,
    faux_bold_offset: f32,
    coverage_gamma: f32,
) {
    rasterize_text_impl(
        pixmap,
        font,
        text,
        origin_x,
        baseline_y,
        px_size,
        color,
        faux_bold,
        faux_bold_offset,
        coverage_gamma.clamp(0.45, 1.0),
    );
}

#[allow(clippy::too_many_arguments)]
fn rasterize_text_impl(
    pixmap: &mut Pixmap,
    font: &FontArc,
    text: &str,
    origin_x: f32,
    baseline_y: f32,
    px_size: f32,
    color: Color,
    faux_bold: bool,
    faux_bold_offset: f32,
    coverage_gamma: f32,
) {
    let cr = (color.red() * 255.0).round() as u8;
    let cg = (color.green() * 255.0).round() as u8;
    let cb = (color.blue() * 255.0).round() as u8;
    let ca = color.alpha();

    let passes: [(f32, f32); 2] = [(0.0, 1.0), (faux_bold_offset, 0.55)];
    let active_passes = if faux_bold { &passes[..] } else { &passes[..1] };

    let pm_w = pixmap.width() as i32;
    let pm_h = pixmap.height() as i32;
    let dst = pixmap.data_mut();
    let origin_x = origin_x.round();
    let baseline_y = baseline_y.round();
    let apply_gamma = (coverage_gamma - 1.0).abs() > 1e-3;

    for &(x_off, alpha_mult) in active_passes {
        let mut pen_x = origin_x + x_off;
        let mut prev: Option<(*const FontArc, GlyphId)> = None;

        for ch in text.chars() {
            let (active_font, gid, px_scale) = resolve_glyph_font(font, ch, px_size);
            let scaled = active_font.as_scaled(px_scale);
            let font_ptr = active_font as *const FontArc;
            if let Some((prev_font, prev_gid)) = prev
                && prev_font == font_ptr
            {
                pen_x += scaled.kern(prev_gid, gid);
            }
            let glyph = gid.with_scale_and_position(px_scale, ab_glyph::point(pen_x, baseline_y));
            if let Some(outlined) = active_font.outline_glyph(glyph) {
                let bounds = outlined.px_bounds();
                let min_x = bounds.min.x.floor() as i32;
                let min_y = bounds.min.y.floor() as i32;
                outlined.draw(|gx, gy, cov| {
                    let px = min_x + gx as i32;
                    let py = min_y + gy as i32;
                    if px < 0 || py < 0 || px >= pm_w || py >= pm_h {
                        return;
                    }
                    let clamped = cov.clamp(0.0, 1.0);
                    if clamped <= 0.002 {
                        return;
                    }
                    let shaped = if apply_gamma {
                        clamped.powf(coverage_gamma)
                    } else {
                        clamped
                    };
                    let a = (shaped * ca * alpha_mult).clamp(0.0, 1.0);
                    if a <= 0.002 {
                        return;
                    }
                    let off = ((py * pm_w + px) * 4) as usize;
                    // Premultiplied alpha src-over blend
                    let sr = cr as f32 * a;
                    let sg = cg as f32 * a;
                    let sb = cb as f32 * a;
                    let inv_a = 1.0 - a;
                    dst[off] = (sr + dst[off] as f32 * inv_a).min(255.0).round() as u8;
                    dst[off + 1] = (sg + dst[off + 1] as f32 * inv_a).min(255.0).round() as u8;
                    dst[off + 2] = (sb + dst[off + 2] as f32 * inv_a).min(255.0).round() as u8;
                    dst[off + 3] = (a * 255.0 + dst[off + 3] as f32 * inv_a)
                        .min(255.0)
                        .round() as u8;
                });
            }
            pen_x += scaled.h_advance(gid);
            prev = Some((font_ptr, gid));
        }
    }
}

fn load_font_file(path: &str, index: u32) -> Option<FontArc> {
    if !FsPath::new(path).exists() {
        return None;
    }
    let bytes = std::fs::read(path).ok()?;
    FontVec::try_from_vec_and_index(bytes, index)
        .ok()
        .map(FontArc::from)
}

fn load_system_ui_fonts() -> (Option<FontArc>, Option<FontArc>) {
    let regular = load_first_font(
        &[
            "/usr/share/fonts/Adwaita/AdwaitaSans-Regular.ttf",
            "/usr/share/fonts/cantarell/Cantarell-Regular.otf",
            "/usr/share/fonts/noto/NotoSans-Regular.ttf",
            "/usr/share/fonts/TTF/DejaVuSans.ttf",
            "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf",
            "/usr/share/fonts/dejavu/DejaVuSans.ttf",
            "/usr/share/fonts/liberation/LiberationSans-Regular.ttf",
            "/usr/share/fonts/truetype/liberation/LiberationSans-Regular.ttf",
            "/usr/share/fonts/gnu-free/FreeSans.ttf",
            "C:\\Windows\\Fonts\\segoeui.ttf",
            "C:\\Windows\\Fonts\\arial.ttf",
        ],
        &["sans-serif:regular"],
    );
    let bold = load_first_font(
        &[
            "/usr/share/fonts/cantarell/Cantarell-Bold.otf",
            "/usr/share/fonts/noto/NotoSans-SemiBold.ttf",
            "/usr/share/fonts/noto/NotoSans-Bold.ttf",
            "/usr/share/fonts/TTF/DejaVuSans-Bold.ttf",
            "/usr/share/fonts/truetype/dejavu/DejaVuSans-Bold.ttf",
            "/usr/share/fonts/dejavu/DejaVuSans-Bold.ttf",
            "/usr/share/fonts/liberation/LiberationSans-Bold.ttf",
            "/usr/share/fonts/truetype/liberation/LiberationSans-Bold.ttf",
            "/usr/share/fonts/gnu-free/FreeSansBold.ttf",
            "C:\\Windows\\Fonts\\seguisb.ttf",
            "C:\\Windows\\Fonts\\segoeuib.ttf",
            "C:\\Windows\\Fonts\\arialbd.ttf",
        ],
        &["sans-serif:semibold", "sans-serif:bold"],
    );

    if regular.is_none() && bold.is_none() {
        tracing::warn!("No system sans-serif font found for speech-bubble text");
    }
    (regular, bold)
}

fn load_fallback_ui_fonts() -> (Vec<FontArc>, Vec<FontArc>) {
    let regular = load_fallback_font_list(
        &[
            "sans-serif:lang=ja:regular",
            "sans-serif:lang=zh-cn:regular",
            "sans-serif:lang=ru:regular",
        ],
        &[
            ("/usr/share/fonts/noto-cjk/NotoSansCJK-Regular.ttc", 0),
            ("/usr/share/fonts/opentype/noto/NotoSansCJK-Regular.ttc", 0),
            ("/usr/share/fonts/google-noto-cjk/NotoSansCJK-Regular.ttc", 0),
            ("/usr/share/fonts/noto/NotoSansJP-Regular.otf", 0),
            ("/usr/share/fonts/noto/NotoSansSC-Regular.otf", 0),
            ("/usr/share/fonts/TTF/DejaVuSans.ttf", 0),
            ("C:\\Windows\\Fonts\\YuGothM.ttc", 0),
            ("C:\\Windows\\Fonts\\msyh.ttc", 0),
            ("C:\\Windows\\Fonts\\meiryo.ttc", 0),
            ("C:\\Windows\\Fonts\\simhei.ttf", 0),
        ],
    );
    let bold = load_fallback_font_list(
        &[
            "sans-serif:lang=ja:bold",
            "sans-serif:lang=zh-cn:bold",
            "sans-serif:lang=ru:bold",
        ],
        &[
            ("/usr/share/fonts/noto-cjk/NotoSansCJK-Bold.ttc", 0),
            ("/usr/share/fonts/opentype/noto/NotoSansCJK-Bold.ttc", 0),
            ("/usr/share/fonts/google-noto-cjk/NotoSansCJK-Bold.ttc", 0),
            ("/usr/share/fonts/noto/NotoSansJP-Bold.otf", 0),
            ("/usr/share/fonts/noto/NotoSansSC-Bold.otf", 0),
            ("/usr/share/fonts/TTF/DejaVuSans-Bold.ttf", 0),
            ("C:\\Windows\\Fonts\\YuGothB.ttc", 0),
            ("C:\\Windows\\Fonts\\msyhbd.ttc", 0),
            ("C:\\Windows\\Fonts\\meiryob.ttc", 0),
        ],
    );
    (regular, bold)
}

fn load_fallback_font_list(fc_patterns: &[&str], static_candidates: &[(&str, u32)]) -> Vec<FontArc> {
    let mut loaded = Vec::new();
    let mut seen: Vec<(String, u32)> = Vec::new();

    #[cfg(target_os = "linux")]
    for pattern in fc_patterns {
        if let Some((path, index)) = fc_match_font(pattern)
            && !seen.iter().any(|(p, i)| p == &path && *i == index)
            && let Some(font) = load_font_file(&path, index)
        {
            seen.push((path, index));
            loaded.push(font);
        }
    }
    let _ = fc_patterns;

    for &(path, index) in static_candidates {
        if !seen.iter().any(|(p, i)| p == path && *i == index)
            && let Some(font) = load_font_file(path, index)
        {
            seen.push((path.to_string(), index));
            loaded.push(font);
        }
    }

    loaded
}

#[cfg(target_os = "linux")]
fn fc_match_font(pattern: &str) -> Option<(String, u32)> {
    let out = Command::new("fc-match")
        .args(["-f", "%{file}\t%{index}", pattern])
        .output()
        .ok()?;
    if !out.status.success() {
        return None;
    }
    let raw = String::from_utf8_lossy(&out.stdout);
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return None;
    }
    let mut parts = trimmed.split('\t');
    let path = parts.next()?.trim().to_string();
    if path.is_empty() {
        return None;
    }
    let index = parts
        .next()
        .and_then(|s| s.trim().parse::<u32>().ok())
        .unwrap_or(0);
    Some((path, index))
}

fn load_first_font(candidates: &[&str], fc_patterns: &[&str]) -> Option<FontArc> {
    for path in candidates {
        if let Some(font) = load_font_file(path, 0) {
            return Some(font);
        }
    }

    #[cfg(target_os = "linux")]
    {
        for pattern in fc_patterns {
            if let Some((path, index)) = fc_match_font(pattern)
                && let Some(font) = load_font_file(&path, index)
            {
                return Some(font);
            }
        }
    }

    let _ = fc_patterns;
    None
}
