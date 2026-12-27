use std::cell::{Cell, Ref, RefCell};
use std::collections::HashMap;
use std::rc::Rc;
use std::sync::mpsc::{self, TryRecvError};
use std::time::Duration;

use gtk4::glib;
use whiskers_assets::{CharacterPreviewAssets, load_character_preview_assets};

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
    let s = size.max(4) as usize;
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

    rgba_to_texture(data, size, size)
}

/// Shared non-blocking cache and background loader for character/skin preview assets.
#[derive(Clone)]
pub(crate) struct PreviewAssetLoader {
    assets: Rc<RefCell<CharacterPreviewAssets>>,
    cache: Rc<RefCell<HashMap<(String, String), CharacterPreviewAssets>>>,
    loaded_key: Rc<RefCell<(String, String)>>,
    loading_key: Rc<RefCell<Option<(String, String)>>>,
    load_gen: Rc<Cell<u64>>,
}

impl PreviewAssetLoader {
    pub(crate) fn new(character_id: String, skin_id: String) -> Self {
        let initial_assets = load_character_preview_assets(&character_id, &skin_id);
        let mut initial_cache = HashMap::new();
        initial_cache.insert(
            (character_id.clone(), skin_id.clone()),
            initial_assets.clone(),
        );
        Self {
            assets: Rc::new(RefCell::new(initial_assets)),
            cache: Rc::new(RefCell::new(initial_cache)),
            loaded_key: Rc::new(RefCell::new((character_id, skin_id))),
            loading_key: Rc::new(RefCell::new(None)),
            load_gen: Rc::new(Cell::new(0)),
        }
    }

    pub(crate) fn loaded_key(&self) -> (String, String) {
        self.loaded_key.borrow().clone()
    }

    pub(crate) fn borrow_assets(&self) -> Ref<'_, CharacterPreviewAssets> {
        self.assets.borrow()
    }

    /// Ensures preview assets for `(character_id, skin_id)` are active:
    /// hits the in-memory cache synchronously (0 ms) or loads asynchronously on a background thread.
    /// Calls `on_loaded(char_changed)` on the GTK main loop once the requested assets become active.
    pub(crate) fn request<F>(&self, character_id: &str, skin_id: &str, on_loaded: F)
    where
        F: Fn(bool) + 'static,
    {
        let target_key = (character_id.to_string(), skin_id.to_string());
        if *self.loaded_key.borrow() == target_key {
            return;
        }

        if let Some(cached) = self.cache.borrow().get(&target_key).cloned() {
            *self.loading_key.borrow_mut() = None;
            self.load_gen.set(self.load_gen.get().wrapping_add(1));
            let char_changed = self.apply_loaded(target_key, cached);
            on_loaded(char_changed);
            return;
        }

        if self.loading_key.borrow().as_ref() == Some(&target_key) {
            return;
        }

        let generation = self.load_gen.get().wrapping_add(1);
        self.load_gen.set(generation);
        *self.loading_key.borrow_mut() = Some(target_key.clone());

        let (tx, rx) = mpsc::channel::<CharacterPreviewAssets>();
        let bg_char = target_key.0.clone();
        let bg_skin = target_key.1.clone();
        std::thread::spawn(move || {
            let loaded = load_character_preview_assets(&bg_char, &bg_skin);
            let _ = tx.send(loaded);
        });

        let loader = self.clone();
        glib::timeout_add_local(Duration::from_millis(16), move || match rx.try_recv() {
            Ok(loaded) => {
                loader
                    .cache
                    .borrow_mut()
                    .insert(target_key.clone(), loaded.clone());
                if loader.load_gen.get() == generation {
                    *loader.loading_key.borrow_mut() = None;
                    let char_changed = loader.apply_loaded(target_key.clone(), loaded);
                    on_loaded(char_changed);
                }
                glib::ControlFlow::Break
            }
            Err(TryRecvError::Empty) => glib::ControlFlow::Continue,
            Err(TryRecvError::Disconnected) => {
                if loader.load_gen.get() == generation {
                    *loader.loading_key.borrow_mut() = None;
                }
                glib::ControlFlow::Break
            }
        });
    }

    fn apply_loaded(&self, key: (String, String), assets: CharacterPreviewAssets) -> bool {
        let char_changed = self.loaded_key.borrow().0 != key.0;
        *self.assets.borrow_mut() = assets;
        *self.loaded_key.borrow_mut() = key;
        char_changed
    }
}
