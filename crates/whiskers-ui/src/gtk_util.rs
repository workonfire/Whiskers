use std::sync::mpsc::{self, TryRecvError};
use std::time::Duration;

use gtk4::glib;
use gtk4::prelude::*;
use whiskers_assets::APP_ICON_NAME;

/// Shared application ID / icon name across `whiskers-ui`.
pub(crate) const APP_ID: &str = APP_ICON_NAME;

/// Registers an application-priority CSS stylesheet on the default display.
pub(crate) fn install_css_provider(css: &str) {
    if let Some(display) = gtk4::gdk::Display::default() {
        let provider = gtk4::CssProvider::new();
        #[allow(deprecated)]
        provider.load_from_data(css);
        gtk4::style_context_add_provider_for_display(
            &display,
            &provider,
            gtk4::STYLE_PROVIDER_PRIORITY_APPLICATION,
        );
    }
}

/// Converts a premultiplied RGBA8 buffer into a GTK `MemoryTexture`.
pub(crate) fn rgba_to_texture(rgba: Vec<u8>, width: u32, height: u32) -> gtk4::gdk::MemoryTexture {
    let bytes = gtk4::glib::Bytes::from_owned(rgba);
    gtk4::gdk::MemoryTexture::new(
        width as i32,
        height as i32,
        gtk4::gdk::MemoryFormat::R8g8b8a8Premultiplied,
        &bytes,
        (width * 4) as usize,
    )
}

/// Renders a crisp circular color-swatch dot with a subtle border as a `MemoryTexture`.
pub(crate) fn make_swatch_dot_texture(rgb: [u8; 3], size: u32) -> gtk4::gdk::MemoryTexture {
    let dim = size.max(4);
    let s = dim as usize;
    let mut data = vec![0u8; s * s * 4];
    let center = (s as f32 - 1.0) * 0.5;
    let outer_r = (s as f32) * 0.5 - 0.4;
    let inner_r = outer_r - 1.5;

    for y in 0..s {
        for x in 0..s {
            let dx = x as f32 - center;
            let dy = y as f32 - center;
            let dist = (dx * dx + dy * dy).sqrt();
            let off = (y * s + x) * 4;
            if dist <= inner_r {
                data[off] = rgb[0];
                data[off + 1] = rgb[1];
                data[off + 2] = rgb[2];
                data[off + 3] = 255;
            } else if dist <= outer_r {
                let alpha = ((outer_r - dist) / 1.5).clamp(0.0, 1.0);
                let a = (alpha * 220.0).round() as u8;
                let border_v = ((255.0 * (a as f32 / 255.0)).round()) as u8;
                data[off] = border_v;
                data[off + 1] = border_v;
                data[off + 2] = border_v;
                data[off + 3] = a;
            }
        }
    }

    rgba_to_texture(data, dim, dim)
}

/// Removes all direct children from a `gtk4::Box`.
pub(crate) fn clear_box_children(container: &gtk4::Box) {
    while let Some(child) = container.first_child() {
        container.remove(&child);
    }
}

/// Runs `work` on a background OS thread and delivers the result back onto the GTK main loop.
pub(crate) fn spawn_for_ui<T, W, D>(poll_ms: u64, work: W, on_done: D)
where
    T: Send + 'static,
    W: FnOnce() -> T + Send + 'static,
    D: FnOnce(Option<T>) + 'static,
{
    let (tx, rx) = mpsc::channel::<T>();
    std::thread::spawn(move || {
        let _ = tx.send(work());
    });
    let mut on_done = Some(on_done);
    glib::timeout_add_local(Duration::from_millis(poll_ms), move || match rx.try_recv() {
        Ok(val) => {
            if let Some(cb) = on_done.take() {
                cb(Some(val));
            }
            glib::ControlFlow::Break
        }
        Err(TryRecvError::Empty) => glib::ControlFlow::Continue,
        Err(TryRecvError::Disconnected) => {
            if let Some(cb) = on_done.take() {
                cb(None);
            }
            glib::ControlFlow::Break
        }
    });
}

/// Formats the character subtitle line shown under hero/preview cards.
pub(crate) fn format_character_subtitle(
    default_name: &str,
    display_name: &str,
    skin_name: &str,
) -> String {
    if display_name != default_name {
        if skin_name.is_empty() {
            default_name.to_string()
        } else {
            format!("{default_name} · {skin_name}")
        }
    } else {
        skin_name.to_string()
    }
}

#[cfg(test)]
mod tests {
    use gtk4::prelude::TextureExt;

    use super::{format_character_subtitle, make_swatch_dot_texture};

    #[test]
    fn make_swatch_dot_texture_clamps_small_sizes_consistently() {
        let zero = make_swatch_dot_texture([255, 80, 40], 0);
        assert_eq!((zero.width(), zero.height()), (4, 4));

        let tiny = make_swatch_dot_texture([255, 80, 40], 2);
        assert_eq!((tiny.width(), tiny.height()), (4, 4));

        let normal = make_swatch_dot_texture([40, 180, 255], 12);
        assert_eq!((normal.width(), normal.height()), (12, 12));
    }

    #[test]
    fn formats_character_subtitle_with_and_without_custom_name() {
        assert_eq!(
            format_character_subtitle("Kotek", "Kotek", "Domyślna"),
            "Domyślna"
        );
        assert_eq!(
            format_character_subtitle("Kotek", "Mruczek", "Domyślna"),
            "Kotek · Domyślna"
        );
        assert_eq!(format_character_subtitle("Kotek", "Mruczek", ""), "Kotek");
    }
}
