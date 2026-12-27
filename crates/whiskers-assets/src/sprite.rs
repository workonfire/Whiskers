use std::fs::File;
use std::io::{BufReader, Cursor, Read};
use std::path::Path;

use crate::AssetError;

/// Decoded premultiplied RGBA8 sprite-sheet ready for blitting into `tiny-skia::Pixmap`.
#[derive(Debug, Clone)]
pub struct SpriteSheet {
    pub width: u32,
    pub height: u32,
    pub frame_width: u32,
    pub frame_height: u32,
    pub frame_count: u32,
    pub rgba_premultiplied: Vec<u8>,
}

impl SpriteSheet {
    /// Loads a sprite sheet from disk, natively supporting `.svg` (via `resvg`) and `.png`.
    pub fn load_path(
        path: &Path,
        frame_width: u32,
        frame_height: u32,
        expected_frames: u32,
    ) -> Result<Self, AssetError> {
        let is_svg = path
            .extension()
            .and_then(|e| e.to_str())
            .map(|e| e.eq_ignore_ascii_case("svg"))
            .unwrap_or(false);
        if is_svg {
            Self::load_svg(path, frame_width, frame_height, expected_frames)
        } else {
            Self::load_png(path, frame_width, frame_height, expected_frames)
        }
    }

    pub fn load_svg(
        path: &Path,
        frame_width: u32,
        frame_height: u32,
        expected_frames: u32,
    ) -> Result<Self, AssetError> {
        let bytes = std::fs::read(path)?;
        Self::load_svg_bytes(&bytes, frame_width, frame_height, expected_frames)
    }

    pub fn load_svg_bytes(
        bytes: &[u8],
        frame_width: u32,
        frame_height: u32,
        expected_frames: u32,
    ) -> Result<Self, AssetError> {
        let opt = resvg::usvg::Options::default();
        let tree = resvg::usvg::Tree::from_data(bytes, &opt)
            .map_err(|e| AssetError::Svg(e.to_string()))?;

        let svg_size = tree.size().to_int_size();
        let target_fw = frame_width.max(1);
        let target_fh = frame_height.max(1);
        let frames = expected_frames.max(1);

        // If the SVG's declared dimensions already match the requested frame grid, rasterize 1:1.
        // Otherwise scale cleanly into `(target_fw * frames, target_fh)`.
        let expected_w = target_fw.saturating_mul(frames);
        let (out_w, out_h, xf) =
            if svg_size.width() == expected_w && svg_size.height() == target_fh {
                (
                    svg_size.width(),
                    svg_size.height(),
                    resvg::tiny_skia::Transform::identity(),
                )
            } else {
                let sx = expected_w as f32 / (svg_size.width().max(1) as f32);
                let sy = target_fh as f32 / (svg_size.height().max(1) as f32);
                (
                    expected_w,
                    target_fh,
                    resvg::tiny_skia::Transform::from_scale(sx, sy),
                )
            };

        let mut pixmap = resvg::tiny_skia::Pixmap::new(out_w, out_h)
            .ok_or_else(|| AssetError::Svg(format!("invalid SVG pixmap size {out_w}x{out_h}")))?;
        resvg::render(&tree, xf, &mut pixmap.as_mut());

        let cols = (out_w / target_fw).max(1);
        let frame_count = frames.min(cols);

        Ok(Self {
            width: out_w,
            height: out_h,
            frame_width: target_fw,
            frame_height: target_fh,
            frame_count,
            rgba_premultiplied: pixmap.take(),
        })
    }

    pub fn load_png(
        path: &Path,
        frame_width: u32,
        frame_height: u32,
        expected_frames: u32,
    ) -> Result<Self, AssetError> {
        let file = File::open(path)?;
        Self::decode_reader(
            BufReader::new(file),
            frame_width,
            frame_height,
            expected_frames,
        )
    }

    pub fn load_png_bytes(
        bytes: &[u8],
        frame_width: u32,
        frame_height: u32,
        expected_frames: u32,
    ) -> Result<Self, AssetError> {
        Self::decode_reader(
            Cursor::new(bytes),
            frame_width,
            frame_height,
            expected_frames,
        )
    }

    fn decode_reader<R: Read>(
        reader_src: R,
        frame_width: u32,
        frame_height: u32,
        expected_frames: u32,
    ) -> Result<Self, AssetError> {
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

        let pixel_count = (info.width * info.height) as usize;
        let mut rgba = Vec::with_capacity(pixel_count * 4);
        match info.color_type {
            png::ColorType::Rgba => {
                for px in raw.chunks_exact(4) {
                    let a = px[3] as u16;
                    rgba.push(((px[0] as u16 * a + 127) / 255) as u8);
                    rgba.push(((px[1] as u16 * a + 127) / 255) as u8);
                    rgba.push(((px[2] as u16 * a + 127) / 255) as u8);
                    rgba.push(px[3]);
                }
            }
            png::ColorType::Rgb => {
                for px in raw.chunks_exact(3) {
                    rgba.extend_from_slice(&[px[0], px[1], px[2], 255]);
                }
            }
            png::ColorType::GrayscaleAlpha => {
                for px in raw.chunks_exact(2) {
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

        let fw = frame_width.max(1).min(info.width.max(1));
        let fh = frame_height.max(1).min(info.height.max(1));
        let cols = (info.width / fw).max(1);
        let frame_count = expected_frames.max(1).min(cols);

        Ok(Self {
            width: info.width,
            height: info.height,
            frame_width: fw,
            frame_height: fh,
            frame_count,
            rgba_premultiplied: rgba,
        })
    }
}
