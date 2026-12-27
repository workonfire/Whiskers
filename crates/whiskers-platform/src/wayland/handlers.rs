use std::time::Instant;

use smithay_client_toolkit::{
    compositor::CompositorHandler,
    delegate_compositor, delegate_keyboard, delegate_layer, delegate_output, delegate_pointer,
    delegate_registry, delegate_seat, delegate_shm, delegate_xdg_popup, delegate_xdg_shell,
    delegate_xdg_window,
    output::{OutputHandler, OutputState},
    registry::{ProvidesRegistryState, RegistryState},
    registry_handlers,
    seat::{
        Capability, SeatHandler, SeatState,
        keyboard::{KeyEvent, KeyboardHandler, Keysym, Modifiers},
        pointer::{BTN_LEFT, BTN_MIDDLE, BTN_RIGHT, PointerEvent, PointerEventKind, PointerHandler},
    },
    shell::{
        wlr_layer::{LayerShellHandler, LayerSurface, LayerSurfaceConfigure},
        xdg::{
            popup::{Popup, PopupConfigure, PopupHandler},
            window::{Window, WindowConfigure, WindowHandler},
        },
    },
    shm::{Shm, ShmHandler},
};
use smithay_client_toolkit::reexports::client::{
    Connection, Dispatch, Proxy, QueueHandle,
    protocol::{wl_keyboard, wl_output, wl_pointer, wl_seat, wl_surface},
};
use smithay_client_toolkit::reexports::protocols::wp::{
    fractional_scale::v1::client::{
        wp_fractional_scale_manager_v1::WpFractionalScaleManagerV1,
        wp_fractional_scale_v1::{self, WpFractionalScaleV1},
    },
    viewporter::client::{wp_viewport::WpViewport, wp_viewporter::WpViewporter},
};
use smithay_client_toolkit::reexports::protocols::xdg::toplevel_icon::v1::client::{
    xdg_toplevel_icon_manager_v1::XdgToplevelIconManagerV1,
    xdg_toplevel_icon_v1::XdgToplevelIconV1,
};

use crate::{MouseButton, PlatformEvent};

use super::overlays::present_laser_buffer;
use super::state::{FractionalScaleTarget, WaylandAppState, WaylandSurfaceMode};

impl CompositorHandler for WaylandAppState {
    fn scale_factor_changed(
        &mut self,
        _conn: &Connection,
        _qh: &QueueHandle<Self>,
        surface: &wl_surface::WlSurface,
        new_factor: i32,
    ) {
        if self.wl_surface() == Some(surface) {
            self.surface_scale = new_factor.clamp(1, 4);
        } else if let Some(popup_state) = self.popup.as_mut() {
            if popup_state.popup.wl_surface() == surface {
                popup_state.integer_scale = Some(new_factor.clamp(1, 4));
            }
        }
    }

    fn transform_changed(
        &mut self,
        _conn: &Connection,
        _qh: &QueueHandle<Self>,
        _surface: &wl_surface::WlSurface,
        _new_transform: wl_output::Transform,
    ) {
    }

    fn frame(
        &mut self,
        _conn: &Connection,
        _qh: &QueueHandle<Self>,
        surface: &wl_surface::WlSurface,
        _time: u32,
    ) {
        if let Some(popup_state) = self.popup.as_mut() {
            if popup_state.popup.wl_surface() == surface {
                popup_state.frame_callback_pending = false;
                return;
            }
        }
        if self.wl_surface() == Some(surface) {
            self.frame_callback_pending = false;
        }
    }

    fn surface_enter(
        &mut self,
        _conn: &Connection,
        _qh: &QueueHandle<Self>,
        _surface: &wl_surface::WlSurface,
        _output: &wl_output::WlOutput,
    ) {
    }

    fn surface_leave(
        &mut self,
        _conn: &Connection,
        _qh: &QueueHandle<Self>,
        _surface: &wl_surface::WlSurface,
        _output: &wl_output::WlOutput,
    ) {
    }
}

impl OutputHandler for WaylandAppState {
    fn output_state(&mut self) -> &mut OutputState {
        &mut self.output_state
    }

    fn new_output(
        &mut self,
        _conn: &Connection,
        _qh: &QueueHandle<Self>,
        _output: wl_output::WlOutput,
    ) {
        self.outputs_dirty = true;
    }

    fn update_output(
        &mut self,
        _conn: &Connection,
        _qh: &QueueHandle<Self>,
        _output: wl_output::WlOutput,
    ) {
        self.outputs_dirty = true;
    }

    fn output_destroyed(
        &mut self,
        _conn: &Connection,
        _qh: &QueueHandle<Self>,
        _output: wl_output::WlOutput,
    ) {
        self.outputs_dirty = true;
    }
}

impl LayerShellHandler for WaylandAppState {
    fn closed(&mut self, _conn: &Connection, _qh: &QueueHandle<Self>, layer: &LayerSurface) {
        if self
            .laser
            .as_ref()
            .map(|l| &l.layer == layer)
            .unwrap_or(false)
        {
            self.laser = None;
            return;
        }
        if matches!(&self.surface_mode, WaylandSurfaceMode::Layer(cur) if cur == layer) {
            self.closed = true;
        }
    }

    fn configure(
        &mut self,
        _conn: &Connection,
        _qh: &QueueHandle<Self>,
        layer: &LayerSurface,
        configure: LayerSurfaceConfigure,
        _serial: u32,
    ) {
        if let Some(laser) = self.laser.as_mut() {
            if &laser.layer == layer {
                laser.configured = true;
                if !laser.presented {
                    present_laser_buffer(laser, &self.compositor_state);
                }
                return;
            }
        }
        if !matches!(&self.surface_mode, WaylandSurfaceMode::Layer(cur) if cur == layer) {
            return;
        }
        if configure.new_size.0 > 0 {
            self.width = configure.new_size.0;
        }
        if configure.new_size.1 > 0 {
            self.height = configure.new_size.1;
        }
        self.configured = true;
    }
}

impl WindowHandler for WaylandAppState {
    fn request_close(&mut self, _conn: &Connection, _qh: &QueueHandle<Self>, _window: &Window) {
        self.closed = true;
    }

    fn configure(
        &mut self,
        _conn: &Connection,
        _qh: &QueueHandle<Self>,
        _window: &Window,
        _configure: WindowConfigure,
        _serial: u32,
    ) {
        self.configured = true;
    }
}

impl PopupHandler for WaylandAppState {
    fn configure(
        &mut self,
        _conn: &Connection,
        _qh: &QueueHandle<Self>,
        popup: &Popup,
        config: PopupConfigure,
    ) {
        let Some(active) = self.popup.as_mut() else {
            return;
        };
        if active.popup != *popup {
            return;
        }
        if config.width > 0 {
            active.width = config.width as u32;
        }
        if config.height > 0 {
            active.height = config.height as u32;
        }
        active.configured = true;
        self.pending_events.push(PlatformEvent::PopupConfigured {
            x: config.position.0,
            y: config.position.1,
            width: active.width,
            height: active.height,
        });
    }

    fn done(&mut self, _conn: &Connection, _qh: &QueueHandle<Self>, popup: &Popup) {
        if self
            .popup
            .as_ref()
            .map(|p| p.popup == *popup)
            .unwrap_or(false)
        {
            self.popup = None;
            self.pending_events.push(PlatformEvent::PopupClosed);
        }
    }
}

impl SeatHandler for WaylandAppState {
    fn seat_state(&mut self) -> &mut SeatState {
        &mut self.seat_state
    }

    fn new_seat(&mut self, _conn: &Connection, _qh: &QueueHandle<Self>, seat: wl_seat::WlSeat) {
        self.active_seat = Some(seat);
    }

    fn new_capability(
        &mut self,
        _conn: &Connection,
        qh: &QueueHandle<Self>,
        seat: wl_seat::WlSeat,
        capability: Capability,
    ) {
        self.active_seat = Some(seat.clone());
        if capability == Capability::Pointer && self.pointer.is_none() {
            if let Ok(ptr) = self.seat_state.get_pointer(qh, &seat) {
                self.pointer = Some(ptr);
            }
        }
        if capability == Capability::Keyboard && self.keyboard.is_none() {
            if let Ok(kbd) = self.seat_state.get_keyboard(qh, &seat, None) {
                self.keyboard = Some(kbd);
            }
        }
    }

    fn remove_capability(
        &mut self,
        _conn: &Connection,
        _qh: &QueueHandle<Self>,
        _seat: wl_seat::WlSeat,
        capability: Capability,
    ) {
        if capability == Capability::Pointer {
            if let Some(ptr) = self.pointer.take() {
                ptr.release();
            }
        }
        if capability == Capability::Keyboard {
            if let Some(kbd) = self.keyboard.take() {
                kbd.release();
            }
        }
    }

    fn remove_seat(&mut self, _conn: &Connection, _qh: &QueueHandle<Self>, _seat: wl_seat::WlSeat) {
    }
}

impl KeyboardHandler for WaylandAppState {
    fn enter(
        &mut self,
        _conn: &Connection,
        _qh: &QueueHandle<Self>,
        _keyboard: &wl_keyboard::WlKeyboard,
        _surface: &wl_surface::WlSurface,
        _serial: u32,
        _raw: &[u32],
        _keysyms: &[Keysym],
    ) {
    }

    fn leave(
        &mut self,
        _conn: &Connection,
        _qh: &QueueHandle<Self>,
        _keyboard: &wl_keyboard::WlKeyboard,
        _surface: &wl_surface::WlSurface,
        _serial: u32,
    ) {
    }

    fn press_key(
        &mut self,
        _conn: &Connection,
        _qh: &QueueHandle<Self>,
        _keyboard: &wl_keyboard::WlKeyboard,
        _serial: u32,
        event: KeyEvent,
    ) {
        if event.keysym == Keysym::Escape && self.popup.take().is_some() {
            self.pending_events.push(PlatformEvent::PopupClosed);
        }
    }

    fn release_key(
        &mut self,
        _conn: &Connection,
        _qh: &QueueHandle<Self>,
        _keyboard: &wl_keyboard::WlKeyboard,
        _serial: u32,
        _event: KeyEvent,
    ) {
    }

    fn update_modifiers(
        &mut self,
        _conn: &Connection,
        _qh: &QueueHandle<Self>,
        _keyboard: &wl_keyboard::WlKeyboard,
        _serial: u32,
        _modifiers: Modifiers,
        _layout: u32,
    ) {
    }
}

impl PointerHandler for WaylandAppState {
    fn pointer_frame(
        &mut self,
        _conn: &Connection,
        _qh: &QueueHandle<Self>,
        _pointer: &wl_pointer::WlPointer,
        events: &[PointerEvent],
    ) {
        for event in events {
            let local_x = event.position.0 as f32;
            let local_y = event.position.1 as f32;

            let is_popup = self
                .popup
                .as_ref()
                .map(|p| p.popup.wl_surface() == &event.surface)
                .unwrap_or(false);

            if is_popup {
                match event.kind {
                    PointerEventKind::Motion { .. } | PointerEventKind::Enter { .. } => {
                        self.pending_events.push(PlatformEvent::PopupPointerMove {
                            local_x,
                            local_y,
                        });
                    }
                    PointerEventKind::Leave { .. } => {
                        self.pending_events.push(PlatformEvent::PopupPointerLeave);
                    }
                    PointerEventKind::Press { button, .. } => {
                        let mapped = match button {
                            BTN_LEFT => Some(MouseButton::Left),
                            BTN_RIGHT => Some(MouseButton::Right),
                            BTN_MIDDLE => Some(MouseButton::Middle),
                            _ => None,
                        };
                        if let Some(btn) = mapped {
                            self.pending_events.push(PlatformEvent::PopupPointerDown {
                                local_x,
                                local_y,
                                button: btn,
                            });
                        }
                    }
                    PointerEventKind::Release { button, .. } => {
                        let mapped = match button {
                            BTN_LEFT => Some(MouseButton::Left),
                            BTN_RIGHT => Some(MouseButton::Right),
                            BTN_MIDDLE => Some(MouseButton::Middle),
                            _ => None,
                        };
                        if let Some(btn) = mapped {
                            self.pending_events.push(PlatformEvent::PopupPointerUp {
                                local_x,
                                local_y,
                                button: btn,
                            });
                        }
                    }
                    PointerEventKind::Axis { .. } => {}
                }
                continue;
            }

            let fallback_global = (
                self.position.0 as f32 + local_x,
                self.position.1 as f32 + local_y,
            );

            match event.kind {
                PointerEventKind::Motion { .. } | PointerEventKind::Enter { .. } => {
                    let (global_x, global_y) = fallback_global;
                    self.pending_events.push(PlatformEvent::PointerMove {
                        local_x,
                        local_y,
                        global_x,
                        global_y,
                    });
                }
                PointerEventKind::Press { button, serial, .. } => {
                    let mapped = match button {
                        BTN_LEFT => Some(MouseButton::Left),
                        BTN_RIGHT => Some(MouseButton::Right),
                        BTN_MIDDLE => Some(MouseButton::Middle),
                        _ => None,
                    };
                    if let Some(btn) = mapped {
                        if btn == MouseButton::Right {
                            self.last_right_press_serial = Some((serial, Instant::now()));
                        }
                        let (global_x, global_y) = if btn == MouseButton::Left {
                            self.gnome_helper
                                .as_mut()
                                .and_then(|h| h.get_cursor_position())
                                .unwrap_or(fallback_global)
                        } else {
                            fallback_global
                        };
                        if btn == MouseButton::Left
                            && self.gnome_helper.is_none()
                            && matches!(self.surface_mode, WaylandSurfaceMode::Xdg(_))
                        {
                            if let (WaylandSurfaceMode::Xdg(window), Some(seat)) =
                                (&self.surface_mode, &self.active_seat)
                            {
                                window.move_(seat, serial);
                            }
                        }
                        self.pending_events.push(PlatformEvent::PointerDown {
                            local_x,
                            local_y,
                            global_x,
                            global_y,
                            button: btn,
                        });
                    }
                }
                PointerEventKind::Release { button, .. } => {
                    let mapped = match button {
                        BTN_LEFT => Some(MouseButton::Left),
                        BTN_RIGHT => Some(MouseButton::Right),
                        BTN_MIDDLE => Some(MouseButton::Middle),
                        _ => None,
                    };
                    if let Some(btn) = mapped {
                        self.pending_events
                            .push(PlatformEvent::PointerUp { button: btn });
                    }
                }
                PointerEventKind::Leave { .. } | PointerEventKind::Axis { .. } => {}
            }
        }
    }
}

impl ShmHandler for WaylandAppState {
    fn shm_state(&mut self) -> &mut Shm {
        &mut self.shm
    }
}

impl Dispatch<WpViewporter, ()> for WaylandAppState {
    fn event(
        _state: &mut Self,
        _proxy: &WpViewporter,
        _event: <WpViewporter as Proxy>::Event,
        _data: &(),
        _conn: &Connection,
        _qhandle: &QueueHandle<Self>,
    ) {
    }
}

impl Dispatch<WpViewport, ()> for WaylandAppState {
    fn event(
        _state: &mut Self,
        _proxy: &WpViewport,
        _event: <WpViewport as Proxy>::Event,
        _data: &(),
        _conn: &Connection,
        _qhandle: &QueueHandle<Self>,
    ) {
    }
}

impl Dispatch<WpFractionalScaleManagerV1, ()> for WaylandAppState {
    fn event(
        _state: &mut Self,
        _proxy: &WpFractionalScaleManagerV1,
        _event: <WpFractionalScaleManagerV1 as Proxy>::Event,
        _data: &(),
        _conn: &Connection,
        _qhandle: &QueueHandle<Self>,
    ) {
    }
}

impl Dispatch<XdgToplevelIconManagerV1, ()> for WaylandAppState {
    fn event(
        _state: &mut Self,
        _proxy: &XdgToplevelIconManagerV1,
        _event: <XdgToplevelIconManagerV1 as Proxy>::Event,
        _data: &(),
        _conn: &Connection,
        _qhandle: &QueueHandle<Self>,
    ) {
    }
}

impl Dispatch<XdgToplevelIconV1, ()> for WaylandAppState {
    fn event(
        _state: &mut Self,
        _proxy: &XdgToplevelIconV1,
        _event: <XdgToplevelIconV1 as Proxy>::Event,
        _data: &(),
        _conn: &Connection,
        _qhandle: &QueueHandle<Self>,
    ) {
    }
}

impl Dispatch<WpFractionalScaleV1, FractionalScaleTarget> for WaylandAppState {
    fn event(
        state: &mut Self,
        _proxy: &WpFractionalScaleV1,
        event: wp_fractional_scale_v1::Event,
        target: &FractionalScaleTarget,
        _conn: &Connection,
        _qhandle: &QueueHandle<Self>,
    ) {
        if let wp_fractional_scale_v1::Event::PreferredScale { scale } = event {
            if scale > 0 {
                let factor = (scale as f32 / 120.0).clamp(1.0, 4.0);
                match target {
                    FractionalScaleTarget::Main => {
                        state.main_fractional_scale = Some(factor);
                    }
                    FractionalScaleTarget::Popup => {
                        if let Some(popup_state) = state.popup.as_mut() {
                            popup_state.fractional_scale = Some(factor);
                        }
                    }
                }
            }
        }
    }
}

impl ProvidesRegistryState for WaylandAppState {
    fn registry(&mut self) -> &mut RegistryState {
        &mut self.registry_state
    }
    registry_handlers![OutputState, SeatState];
}

delegate_compositor!(WaylandAppState);
delegate_output!(WaylandAppState);
delegate_shm!(WaylandAppState);
delegate_seat!(WaylandAppState);
delegate_pointer!(WaylandAppState);
delegate_keyboard!(WaylandAppState);
delegate_layer!(WaylandAppState);
delegate_xdg_shell!(WaylandAppState);
delegate_xdg_window!(WaylandAppState);
delegate_xdg_popup!(WaylandAppState);
delegate_registry!(WaylandAppState);
