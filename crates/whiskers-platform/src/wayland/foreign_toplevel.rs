use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use smithay_client_toolkit::reexports::client::{
    Connection, Dispatch, Proxy, QueueHandle, backend::ObjectId, event_created_child,
    globals::GlobalList,
};
use smithay_client_toolkit::reexports::protocols_wlr::foreign_toplevel::v1::client::{
    zwlr_foreign_toplevel_handle_v1::{self, ZwlrForeignToplevelHandleV1},
    zwlr_foreign_toplevel_manager_v1::{self, ZwlrForeignToplevelManagerV1},
};
use whiskers_core::ScreenBounds;

use crate::{
    PET_APP_ID, PET_WINDOW_TITLE,
    wayland_bridge::{BridgeCapabilities, DesktopSnapshot, WaylandDesktopBridge},
};

use super::state::WaylandAppState;

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct ForeignToplevelFields {
    pub(crate) title: String,
    pub(crate) app_id: String,
    pub(crate) fullscreen: bool,
    pub(crate) minimized: bool,
    pub(crate) outputs: Vec<ObjectId>,
}

impl ForeignToplevelFields {
    fn is_own_pet(&self) -> bool {
        self.app_id == PET_APP_ID || self.title == PET_WINDOW_TITLE
    }
}

struct TrackedToplevel {
    handle: ZwlrForeignToplevelHandleV1,
    pending: ForeignToplevelFields,
    committed: ForeignToplevelFields,
}

impl Drop for TrackedToplevel {
    fn drop(&mut self) {
        self.handle.destroy();
    }
}

/// Wayland-side state for the universal `zwlr_foreign_toplevel_management_v1` fallback bridge.
pub(super) struct WlrForeignToplevelState {
    manager: ZwlrForeignToplevelManagerV1,
    toplevels: HashMap<ObjectId, TrackedToplevel>,
    output_bounds: HashMap<ObjectId, ScreenBounds>,
    shared_snapshot: Arc<Mutex<Arc<DesktopSnapshot>>>,
}

impl WlrForeignToplevelState {
    pub(super) fn bind(
        globals: &GlobalList,
        qh: &QueueHandle<WaylandAppState>,
    ) -> Option<(Self, WlrForeignToplevelBridge)> {
        let manager = globals
            .bind::<ZwlrForeignToplevelManagerV1, _, _>(qh, 1..=3, ())
            .ok()?;
        let shared_snapshot = Arc::new(Mutex::new(Arc::new(DesktopSnapshot::default())));
        let bridge = WlrForeignToplevelBridge {
            shared_snapshot: Arc::clone(&shared_snapshot),
        };
        let state = Self {
            manager,
            toplevels: HashMap::new(),
            output_bounds: HashMap::new(),
            shared_snapshot,
        };
        Some((state, bridge))
    }

    pub(super) fn sync_outputs(&mut self, output_bounds: HashMap<ObjectId, ScreenBounds>) {
        self.output_bounds = output_bounds;
        self.publish_snapshot();
    }

    fn publish_snapshot(&self) {
        let snap = build_foreign_toplevel_snapshot(
            self.toplevels.values().map(|t| &t.committed),
            &self.output_bounds,
        );
        if let Ok(mut guard) = self.shared_snapshot.lock() {
            *guard = Arc::new(snap);
        }
    }
}

impl Drop for WlrForeignToplevelState {
    fn drop(&mut self) {
        self.toplevels.clear();
        self.manager.stop();
    }
}

/// Universal Wayland fallback bridge using `zwlr_foreign_toplevel_management_v1`.
///
/// Works on wlroots/Smithay compositors without a dedicated IPC bridge (e.g. COSMIC, River,
/// Labwc, Wayfire) to provide per-monitor fullscreen auto-hide without extra threads or sockets.
pub struct WlrForeignToplevelBridge {
    shared_snapshot: Arc<Mutex<Arc<DesktopSnapshot>>>,
}

impl WaylandDesktopBridge for WlrForeignToplevelBridge {
    fn name(&self) -> &'static str {
        "wlr-foreign-toplevel"
    }

    fn capabilities(&self) -> BridgeCapabilities {
        BridgeCapabilities {
            window_geometry: false,
            fullscreen_detection: true,
            global_cursor: false,
            overview_detection: false,
        }
    }

    fn desktop_snapshot(&mut self) -> Arc<DesktopSnapshot> {
        self.shared_snapshot
            .lock()
            .map(|g| Arc::clone(&g))
            .unwrap_or_else(|_| Arc::new(DesktopSnapshot::default()))
    }
}

pub(crate) fn parse_toplevel_states(raw: &[u8]) -> (bool, bool) {
    let mut fullscreen = false;
    let mut minimized = false;
    for chunk in raw.as_chunks::<4>().0 {
        let val = u32::from_ne_bytes(*chunk);
        if val == zwlr_foreign_toplevel_handle_v1::State::Fullscreen as u32 {
            fullscreen = true;
        } else if val == zwlr_foreign_toplevel_handle_v1::State::Minimized as u32 {
            minimized = true;
        }
    }
    (fullscreen, minimized)
}

pub(crate) fn build_foreign_toplevel_snapshot<'a, I>(
    toplevels: I,
    output_bounds: &HashMap<ObjectId, ScreenBounds>,
) -> DesktopSnapshot
where
    I: IntoIterator<Item = &'a ForeignToplevelFields>,
{
    let mut fullscreen_rects = Vec::new();
    let mut fullscreen_active_any = false;

    for entry in toplevels {
        if entry.is_own_pet() || entry.minimized || !entry.fullscreen {
            continue;
        }

        let mut matched_any_output = false;
        for out_id in &entry.outputs {
            if let Some(&bounds) = output_bounds.get(out_id) {
                if !fullscreen_rects.contains(&bounds) {
                    fullscreen_rects.push(bounds);
                }
                matched_any_output = true;
            }
        }
        if !matched_any_output {
            fullscreen_active_any = true;
        }
    }

    DesktopSnapshot {
        windows: Vec::new(),
        fullscreen_rects,
        fullscreen_active_any,
        overview_active: false,
        primary_output: None,
    }
}

impl Dispatch<ZwlrForeignToplevelManagerV1, ()> for WaylandAppState {
    fn event(
        state: &mut Self,
        _proxy: &ZwlrForeignToplevelManagerV1,
        event: zwlr_foreign_toplevel_manager_v1::Event,
        _data: &(),
        _conn: &Connection,
        _qhandle: &QueueHandle<Self>,
    ) {
        let Some(ft) = state.wlr_foreign_toplevel.as_mut() else {
            return;
        };
        match event {
            zwlr_foreign_toplevel_manager_v1::Event::Toplevel { toplevel } => {
                let id = toplevel.id();
                ft.toplevels.insert(
                    id,
                    TrackedToplevel {
                        handle: toplevel,
                        pending: ForeignToplevelFields::default(),
                        committed: ForeignToplevelFields::default(),
                    },
                );
            }
            zwlr_foreign_toplevel_manager_v1::Event::Finished => {
                ft.toplevels.clear();
                ft.publish_snapshot();
            }
            _ => {}
        }
    }

    event_created_child!(WaylandAppState, ZwlrForeignToplevelManagerV1, [
        zwlr_foreign_toplevel_manager_v1::EVT_TOPLEVEL_OPCODE => (ZwlrForeignToplevelHandleV1, ()),
    ]);
}

impl Dispatch<ZwlrForeignToplevelHandleV1, ()> for WaylandAppState {
    fn event(
        state: &mut Self,
        proxy: &ZwlrForeignToplevelHandleV1,
        event: zwlr_foreign_toplevel_handle_v1::Event,
        _data: &(),
        _conn: &Connection,
        _qhandle: &QueueHandle<Self>,
    ) {
        let Some(ft) = state.wlr_foreign_toplevel.as_mut() else {
            return;
        };
        let id = proxy.id();

        match event {
            zwlr_foreign_toplevel_handle_v1::Event::Title { title } => {
                if let Some(entry) = ft.toplevels.get_mut(&id) {
                    entry.pending.title = title;
                }
            }
            zwlr_foreign_toplevel_handle_v1::Event::AppId { app_id } => {
                if let Some(entry) = ft.toplevels.get_mut(&id) {
                    entry.pending.app_id = app_id;
                }
            }
            zwlr_foreign_toplevel_handle_v1::Event::OutputEnter { output } => {
                if let Some(entry) = ft.toplevels.get_mut(&id) {
                    let oid = output.id();
                    if !entry.pending.outputs.contains(&oid) {
                        entry.pending.outputs.push(oid);
                    }
                }
            }
            zwlr_foreign_toplevel_handle_v1::Event::OutputLeave { output } => {
                if let Some(entry) = ft.toplevels.get_mut(&id) {
                    let oid = output.id();
                    entry.pending.outputs.retain(|existing| existing != &oid);
                }
            }
            zwlr_foreign_toplevel_handle_v1::Event::State { state: raw_state } => {
                if let Some(entry) = ft.toplevels.get_mut(&id) {
                    let (fullscreen, minimized) = parse_toplevel_states(&raw_state);
                    entry.pending.fullscreen = fullscreen;
                    entry.pending.minimized = minimized;
                }
            }
            zwlr_foreign_toplevel_handle_v1::Event::Done => {
                if let Some(entry) = ft.toplevels.get_mut(&id) {
                    entry.committed = entry.pending.clone();
                }
                ft.publish_snapshot();
            }
            zwlr_foreign_toplevel_handle_v1::Event::Closed => {
                ft.toplevels.remove(&id);
                ft.publish_snapshot();
            }
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests;
