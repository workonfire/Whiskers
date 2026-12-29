use std::cell::{Cell, Ref, RefCell};
use std::collections::HashMap;
use std::rc::Rc;
use std::time::Duration;

use gtk4::glib;
use gtk4::prelude::*;
use whiskers_assets::{CharacterPreviewAssets, load_character_preview_assets};

use crate::gtk_util::spawn_for_ui;

/// Default frame interval for animated Rainbow / Shiny preview canvases.
pub(crate) const PREVIEW_ANIM_INTERVAL_MS: u64 = 40;

/// Cache key identifying a rendered character + skin + wardrobe preview image.
#[derive(Clone, PartialEq, Eq)]
pub(crate) struct PreviewRenderKey {
    pub character_id: String,
    pub skin_id: String,
    pub outfit: String,
    pub accessory: String,
    pub color: String,
}

/// Reusable 40 ms GTK animation timer driver for mapped preview canvases.
#[derive(Clone, Default)]
pub(crate) struct PreviewAnimTimer {
    source: Rc<RefCell<Option<glib::SourceId>>>,
}

impl PreviewAnimTimer {
    pub(crate) fn new() -> Self {
        Self::default()
    }

    pub(crate) fn stop(&self) {
        if let Some(source_id) = self.source.borrow_mut().take() {
            source_id.remove();
        }
    }

    pub(crate) fn sync<W, C, T>(&self, widget: &W, should_animate: C, on_tick: T)
    where
        W: IsA<gtk4::Widget> + Clone + 'static,
        C: Fn() -> bool + 'static,
        T: Fn() + 'static,
    {
        if widget.is_mapped() && should_animate() {
            if self.source.borrow().is_none() {
                let source_slot = Rc::clone(&self.source);
                let widget = widget.clone();
                let source_id = glib::timeout_add_local(
                    Duration::from_millis(PREVIEW_ANIM_INTERVAL_MS),
                    move || {
                        if !widget.is_mapped() || !should_animate() {
                            *source_slot.borrow_mut() = None;
                            return glib::ControlFlow::Break;
                        }
                        on_tick();
                        glib::ControlFlow::Continue
                    },
                );
                *self.source.borrow_mut() = Some(source_id);
            }
        } else {
            self.stop();
        }
    }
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

        let bg_char = target_key.0.clone();
        let bg_skin = target_key.1.clone();
        let loader = self.clone();
        spawn_for_ui(
            16,
            move || load_character_preview_assets(&bg_char, &bg_skin),
            move |res| match res {
                Some(loaded) => {
                    loader
                        .cache
                        .borrow_mut()
                        .insert(target_key.clone(), loaded.clone());
                    if loader.load_gen.get() == generation {
                        *loader.loading_key.borrow_mut() = None;
                        let char_changed = loader.apply_loaded(target_key, loaded);
                        on_loaded(char_changed);
                    }
                }
                None => {
                    if loader.load_gen.get() == generation {
                        *loader.loading_key.borrow_mut() = None;
                    }
                }
            },
        );
    }

    fn apply_loaded(&self, key: (String, String), assets: CharacterPreviewAssets) -> bool {
        let char_changed = self.loaded_key.borrow().0 != key.0;
        *self.assets.borrow_mut() = assets;
        *self.loaded_key.borrow_mut() = key;
        char_changed
    }
}
