use std::io::Read;
use std::path::Path;

use crate::AssetError;

pub(crate) fn is_svg_path(path: &Path) -> bool {
    path.extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| e.eq_ignore_ascii_case("svg"))
}

pub(crate) fn parse_svg_tree(bytes: &[u8]) -> Result<resvg::usvg::Tree, AssetError> {
    let opt = resvg::usvg::Options::default();
    resvg::usvg::Tree::from_data(bytes, &opt).map_err(|e| AssetError::Svg(e.to_string()))
}

pub(crate) fn render_svg_to_pixmap(
    tree: &resvg::usvg::Tree,
    width: u32,
    height: u32,
    xf: resvg::tiny_skia::Transform,
) -> Result<resvg::tiny_skia::Pixmap, AssetError> {
    let mut pixmap = resvg::tiny_skia::Pixmap::new(width, height)
        .ok_or_else(|| AssetError::Svg(format!("invalid SVG pixmap size {width}x{height}")))?;
    resvg::render(tree, xf, &mut pixmap.as_mut());
    Ok(pixmap)
}

/// Decodes a PNG stream into `(width, height, premultiplied_rgba8)`.
pub(crate) fn decode_png_premultiplied<R: Read>(
    reader_src: R,
) -> Result<(u32, u32, Vec<u8>), AssetError> {
    let mut decoder = png::Decoder::new(reader_src);
    decoder.set_transformations(png::Transformations::EXPAND | png::Transformations::STRIP_16);
    let mut reader = decoder
        .read_info()
        .map_err(|e| AssetError::Png(e.to_string()))?;
    let mut buf = vec![0u8; reader.output_buffer_size()];
    let info = reader
        .next_frame(&mut buf)
        .map_err(|e| AssetError::Png(e.to_string()))?;
    let raw = &buf[..info.buffer_size()];

    let pixel_count = (info.width as usize) * (info.height as usize);
    let mut rgba = Vec::with_capacity(pixel_count * 4);
    match info.color_type {
        png::ColorType::Rgba => {
            for px in raw.as_chunks::<4>().0 {
                let a = px[3] as u16;
                rgba.push(((px[0] as u16 * a + 127) / 255) as u8);
                rgba.push(((px[1] as u16 * a + 127) / 255) as u8);
                rgba.push(((px[2] as u16 * a + 127) / 255) as u8);
                rgba.push(px[3]);
            }
        }
        png::ColorType::Rgb => {
            for px in raw.as_chunks::<3>().0 {
                rgba.extend_from_slice(&[px[0], px[1], px[2], 255]);
            }
        }
        png::ColorType::GrayscaleAlpha => {
            for px in raw.as_chunks::<2>().0 {
                let a = px[1] as u16;
                let g = ((px[0] as u16 * a + 127) / 255) as u8;
                rgba.extend_from_slice(&[g, g, g, px[1]]);
            }
        }
        png::ColorType::Grayscale => {
            for &g in raw {
                rgba.extend_from_slice(&[g, g, g, 255]);
            }
        }
        other => {
            return Err(AssetError::Png(format!(
                "unsupported decoded PNG color type: {other:?}"
            )));
        }
    }

    Ok((info.width, info.height, rgba))
}
