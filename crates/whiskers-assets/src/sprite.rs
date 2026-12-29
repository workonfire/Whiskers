use std::fs::File;
use std::io::{BufReader, Cursor, Read};
use std::path::Path;

use crate::AssetError;
use crate::image_decode::{
    decode_png_premultiplied, is_svg_path, parse_svg_tree, render_svg_to_pixmap,
};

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
        if is_svg_path(path) {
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
        let tree = parse_svg_tree(bytes)?;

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

        let pixmap = render_svg_to_pixmap(&tree, out_w, out_h, xf)?;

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
        let (width, height, rgba) = decode_png_premultiplied(reader_src)?;

        let fw = frame_width.max(1).min(width.max(1));
        let fh = frame_height.max(1).min(height.max(1));
        let cols = (width / fw).max(1);
        let frame_count = expected_frames.max(1).min(cols);

        Ok(Self {
            width,
            height,
            frame_width: fw,
            frame_height: fh,
            frame_count,
            rgba_premultiplied: rgba,
        })
    }
}
