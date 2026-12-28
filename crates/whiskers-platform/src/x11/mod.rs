mod monitors;
mod overlays;
mod window_query;

pub(crate) use monitors::query_primary_output_name;

use x11rb::connection::Connection;
use x11rb::protocol::Event;
use x11rb::protocol::randr::{ConnectionExt as RandrExt, NotifyMask};
use x11rb::protocol::shape::{ConnectionExt as ShapeExt, SK, SO};
use x11rb::protocol::xproto::{
    AtomEnum, ClipOrdering, ColormapAlloc, ConfigureWindowAux, ConnectionExt, CreateGCAux,
    CreateWindowAux, EventMask, ImageFormat, PropMode, Rectangle, VisualClass, Visualid,
    WindowClass,
};
use x11rb::rust_connection::RustConnection;
use x11rb::wrapper::ConnectionExt as WrapperExt;
use whiskers_core::{MonitorInfo, ScreenBounds, monitor_at_point, select_monitor};

use crate::{
    BackendKind, InputRect, MouseButton, PET_APP_ID, PET_WINDOW_TITLE, PetWindow, PlatformError,
    PlatformEvent, PopupConfig, WindowPerchAnchor,
};

use self::monitors::query_x11_monitors;
use self::overlays::{ActiveX11Laser, ActiveX11Popup};

pub struct X11PetWindow {
    conn: RustConnection,
    root: u32,
    fallback_screen_size: (i32, i32),
    window: u32,
    gc: u32,
    depth: u8,
    visual: Visualid,
    colormap: u32,
    width: u32,
    height: u32,
    position: (i32, i32),
    bounds: ScreenBounds,
    monitors: Vec<MonitorInfo>,
    preferred_monitor: Option<String>,
    session_monitor_override: Option<String>,
    active_monitor_id: Option<String>,
    wm_delete_window: u32,
    net_active_window: u32,
    net_client_list_stacking: u32,
    last_active_window: Option<u32>,
    candidate_perch_window: Option<(u32, ScreenBounds)>,
    latched_window: Option<u32>,
    latched_anchor: Option<WindowPerchAnchor>,
    last_input_rects: Vec<InputRect>,
    scratch_bgra: Vec<u8>,
    popup: Option<ActiveX11Popup>,
    laser: Option<ActiveX11Laser>,
    pending_events: Vec<PlatformEvent>,
}

impl X11PetWindow {
    pub fn new(
        width: u32,
        height: u32,
        preferred_monitor: Option<String>,
        icon_rgba_premultiplied: Option<(u32, u32, Vec<u8>)>,
    ) -> Result<Self, PlatformError> {
        let (conn, screen_num) = x11rb::connect(None)
            .map_err(|e| PlatformError::X11(format!("X11 connect failed: {e}")))?;
        let screen = &conn.setup().roots[screen_num];
        let root = screen.root;
        let fallback_screen_size = (
            screen.width_in_pixels as i32,
            screen.height_in_pixels as i32,
        );

        let monitors = query_x11_monitors(&conn, root, fallback_screen_size);
        let selected = select_monitor(&monitors, preferred_monitor.as_deref());
        let bounds = selected.map(|m| m.bounds).unwrap_or_else(|| {
            ScreenBounds::new(0, 0, fallback_screen_size.0, fallback_screen_size.1)
        });
        let active_monitor_id = selected.map(|m| m.id.clone());

        tracing::info!(
            monitors = ?monitors,
            selected = ?active_monitor_id,
            bounds = ?bounds,
            "Resolved X11 RandR monitors"
        );

        let _ = conn.randr_select_input(
            root,
            NotifyMask::SCREEN_CHANGE | NotifyMask::OUTPUT_CHANGE | NotifyMask::CRTC_CHANGE,
        );

        let (depth, visual) =
            find_argb_visual(screen).unwrap_or((screen.root_depth, screen.root_visual));

        let colormap = conn
            .generate_id()
            .map_err(|e| PlatformError::X11(e.to_string()))?;
        conn.create_colormap(ColormapAlloc::NONE, colormap, root, visual)
            .map_err(|e| PlatformError::X11(e.to_string()))?;

        let window = conn
            .generate_id()
            .map_err(|e| PlatformError::X11(e.to_string()))?;

        let event_mask = EventMask::EXPOSURE
            | EventMask::BUTTON_PRESS
            | EventMask::BUTTON_RELEASE
            | EventMask::POINTER_MOTION
            | EventMask::STRUCTURE_NOTIFY;

        let win_aux = CreateWindowAux::new()
            .background_pixel(0)
            .border_pixel(0)
            .colormap(colormap)
            .event_mask(event_mask);

        conn.create_window(
            depth,
            window,
            root,
            bounds.x as i16,
            bounds.y as i16,
            width as u16,
            height as u16,
            0,
            WindowClass::INPUT_OUTPUT,
            visual,
            &win_aux,
        )
        .map_err(|e| PlatformError::X11(e.to_string()))?;

        let _ = conn.change_property8(
            PropMode::REPLACE,
            window,
            AtomEnum::WM_NAME,
            AtomEnum::STRING,
            PET_WINDOW_TITLE.as_bytes(),
        );
        let wm_class = format!("{PET_WINDOW_TITLE}\0{PET_APP_ID}\0");
        let _ = conn.change_property8(
            PropMode::REPLACE,
            window,
            AtomEnum::WM_CLASS,
            AtomEnum::STRING,
            wm_class.as_bytes(),
        );
        if let Some((iw, ih, rgba)) = icon_rgba_premultiplied.as_ref() {
            if *iw > 0 && *ih > 0 && rgba.len() == (*iw as usize * *ih as usize * 4) {
                let net_wm_icon = intern(&conn, b"_NET_WM_ICON");
                if net_wm_icon != 0 {
                    let mut data = Vec::with_capacity(2 + (*iw as usize * *ih as usize));
                    data.push(*iw);
                    data.push(*ih);
                    for px in rgba.chunks_exact(4) {
                        let a = px[3] as u32;
                        let (r, g, b) = if a == 0 {
                            (0, 0, 0)
                        } else if a == 255 {
                            (px[0] as u32, px[1] as u32, px[2] as u32)
                        } else {
                            (
                                ((px[0] as u32 * 255 + a / 2) / a).min(255),
                                ((px[1] as u32 * 255 + a / 2) / a).min(255),
                                ((px[2] as u32 * 255 + a / 2) / a).min(255),
                            )
                        };
                        data.push((a << 24) | (r << 16) | (g << 8) | b);
                    }
                    let _ = conn.change_property32(
                        PropMode::REPLACE,
                        window,
                        net_wm_icon,
                        AtomEnum::CARDINAL,
                        &data,
                    );
                }
            }
        }

        let wm_protocols = intern(&conn, b"WM_PROTOCOLS");
        let wm_delete_window = intern(&conn, b"WM_DELETE_WINDOW");
        let net_active_window = intern(&conn, b"_NET_ACTIVE_WINDOW");
        let net_client_list_stacking = intern(&conn, b"_NET_CLIENT_LIST_STACKING");
        if wm_protocols != 0 && wm_delete_window != 0 {
            let _ = conn.change_property32(
                PropMode::REPLACE,
                window,
                wm_protocols,
                AtomEnum::ATOM,
                &[wm_delete_window],
            );
        }

        let motif_hints = intern(&conn, b"_MOTIF_WM_HINTS");
        if motif_hints != 0 {
            let _ = conn.change_property32(
                PropMode::REPLACE,
                window,
                motif_hints,
                motif_hints,
                &[2, 0, 0, 0, 0],
            );
        }

        let net_wm_state = intern(&conn, b"_NET_WM_STATE");
        let states = [
            intern(&conn, b"_NET_WM_STATE_ABOVE"),
            intern(&conn, b"_NET_WM_STATE_STICKY"),
            intern(&conn, b"_NET_WM_STATE_SKIP_TASKBAR"),
            intern(&conn, b"_NET_WM_STATE_SKIP_PAGER"),
        ];
        if net_wm_state != 0 {
            let _ = conn.change_property32(
                PropMode::REPLACE,
                window,
                net_wm_state,
                AtomEnum::ATOM,
                &states,
            );
        }

        let gc = conn
            .generate_id()
            .map_err(|e| PlatformError::X11(e.to_string()))?;
        conn.create_gc(gc, window, &CreateGCAux::new())
            .map_err(|e| PlatformError::X11(e.to_string()))?;

        conn.map_window(window)
            .map_err(|e| PlatformError::X11(e.to_string()))?;
        let _ = conn.flush();

        Ok(Self {
            conn,
            root,
            fallback_screen_size,
            window,
            gc,
            depth,
            visual,
            colormap,
            width,
            height,
            position: (bounds.x, bounds.y),
            bounds,
            monitors,
            preferred_monitor,
            session_monitor_override: None,
            active_monitor_id,
            wm_delete_window,
            net_active_window,
            net_client_list_stacking,
            last_active_window: None,
            candidate_perch_window: None,
            latched_window: None,
            latched_anchor: None,
            last_input_rects: Vec::new(),
            scratch_bgra: vec![0u8; (width * height * 4) as usize],
            popup: None,
            laser: None,
            pending_events: Vec::new(),
        })
    }

    fn effective_target_monitor_id(&self) -> Option<&str> {
        self.session_monitor_override
            .as_deref()
            .or(self.preferred_monitor.as_deref())
    }

    fn refresh_monitors(&mut self) -> bool {
        self.monitors = query_x11_monitors(&self.conn, self.root, self.fallback_screen_size);
        let Some(target) =
            select_monitor(&self.monitors, self.effective_target_monitor_id()).cloned()
        else {
            return false;
        };
        let changed = self.active_monitor_id.as_deref() != Some(target.id.as_str())
            || self.bounds != target.bounds;
        self.active_monitor_id = Some(target.id);
        self.bounds = target.bounds;
        changed
    }

    fn is_own_window(&self, win: u32) -> bool {
        win == self.window
            || self.popup.as_ref().map(|p| p.window == win).unwrap_or(false)
            || self.laser.as_ref().map(|l| l.window == win).unwrap_or(false)
    }
}

impl PetWindow for X11PetWindow {
    fn backend_kind(&self) -> BackendKind {
        BackendKind::X11
    }

    fn screen_bounds(&self) -> ScreenBounds {
        self.bounds
    }

    fn monitors(&self) -> Vec<MonitorInfo> {
        self.monitors.clone()
    }

    fn active_monitor_id(&self) -> Option<String> {
        self.active_monitor_id.clone()
    }

    fn set_preferred_monitor(&mut self, monitor_id: Option<&str>) -> bool {
        self.preferred_monitor = monitor_id.and_then(|raw| {
            let trimmed = raw.trim();
            if trimmed.is_empty()
                || trimmed.eq_ignore_ascii_case("primary")
                || trimmed.eq_ignore_ascii_case("auto")
            {
                None
            } else {
                Some(trimmed.to_string())
            }
        });
        self.session_monitor_override = None;
        self.refresh_monitors()
    }

    fn focus_monitor_at(&mut self, global_x: f32, global_y: f32) -> bool {
        let Some(target) = monitor_at_point(&self.monitors, global_x, global_y).cloned() else {
            return false;
        };
        if self.active_monitor_id.as_deref() == Some(target.id.as_str())
            && self.bounds == target.bounds
        {
            return false;
        }
        self.session_monitor_override = Some(target.id);
        self.active_monitor_id = self.session_monitor_override.clone();
        self.bounds = target.bounds;
        true
    }

    fn can_drag_across_monitors_live(&self) -> bool {
        self.monitors.len() > 1
    }

    fn set_position(&mut self, x: i32, y: i32) {
        if self.position == (x, y) {
            return;
        }
        self.position = (x, y);
        let _ = self
            .conn
            .configure_window(self.window, &ConfigureWindowAux::new().x(x).y(y));
        let _ = self.conn.flush();
    }

    fn resize(&mut self, width: u32, height: u32) {
        if self.width == width && self.height == height {
            return;
        }
        self.width = width;
        self.height = height;
        let _ = self.conn.configure_window(
            self.window,
            &ConfigureWindowAux::new().width(width).height(height),
        );
        self.last_input_rects.clear();
        let _ = self.conn.flush();
    }

    fn present(
        &mut self,
        _logical_width: u32,
        _logical_height: u32,
        buffer_width: u32,
        buffer_height: u32,
        rgba_premultiplied: &[u8],
        input_rects: &[InputRect],
    ) {
        let width = buffer_width;
        let height = buffer_height;
        let pixel_bytes = (width * height * 4) as usize;
        if self.scratch_bgra.len() != pixel_bytes {
            self.scratch_bgra.resize(pixel_bytes, 0);
        }
        for (src, dst) in rgba_premultiplied[..pixel_bytes]
            .chunks_exact(4)
            .zip(self.scratch_bgra.chunks_exact_mut(4))
        {
            dst[0] = src[2];
            dst[1] = src[1];
            dst[2] = src[0];
            dst[3] = src[3];
        }

        if self.last_input_rects != input_rects {
            let rects: Vec<Rectangle> = input_rects
                .iter()
                .map(|r| Rectangle {
                    x: r.x as i16,
                    y: r.y as i16,
                    width: r.width.max(0) as u16,
                    height: r.height.max(0) as u16,
                })
                .collect();
            let _ = self.conn.shape_rectangles(
                SO::SET,
                SK::INPUT,
                ClipOrdering::UNSORTED,
                self.window,
                0,
                0,
                &rects,
            );
            self.last_input_rects.clear();
            self.last_input_rects.extend_from_slice(input_rects);
        }

        let _ = self.conn.put_image(
            ImageFormat::Z_PIXMAP,
            self.window,
            self.gc,
            width.min(self.width) as u16,
            height.min(self.height) as u16,
            0,
            0,
            0,
            self.depth,
            &self.scratch_bgra,
        );
        let _ = self.conn.flush();
    }

    fn poll_events(&mut self) -> Vec<PlatformEvent> {
        let mut out = std::mem::take(&mut self.pending_events);
        while let Ok(Some(ev)) = self.conn.poll_for_event() {
            let popup_win = self.popup.as_ref().map(|p| p.window);
            match ev {
                Event::ButtonPress(e) => {
                    if Some(e.event) == popup_win {
                        let Some(p) = self.popup.as_ref() else {
                            continue;
                        };
                        let inside = e.event_x >= 0
                            && e.event_y >= 0
                            && (e.event_x as u32) < p.width
                            && (e.event_y as u32) < p.height;
                        if !inside {
                            self.destroy_popup_inner();
                            out.push(PlatformEvent::PopupClosed);
                        } else if let Some(btn) = map_x11_button(e.detail) {
                            out.push(PlatformEvent::PopupPointerDown {
                                local_x: e.event_x as f32,
                                local_y: e.event_y as f32,
                                button: btn,
                            });
                        }
                    } else if let Some(btn) = map_x11_button(e.detail) {
                        out.push(PlatformEvent::PointerDown {
                            local_x: e.event_x as f32,
                            local_y: e.event_y as f32,
                            global_x: e.root_x as f32,
                            global_y: e.root_y as f32,
                            button: btn,
                        });
                    }
                }
                Event::ButtonRelease(e) => {
                    if Some(e.event) == popup_win {
                        if let Some(btn) = map_x11_button(e.detail) {
                            out.push(PlatformEvent::PopupPointerUp {
                                local_x: e.event_x as f32,
                                local_y: e.event_y as f32,
                                button: btn,
                            });
                        }
                    } else if let Some(btn) = map_x11_button(e.detail) {
                        out.push(PlatformEvent::PointerUp { button: btn });
                    }
                }
                Event::MotionNotify(e) => {
                    if Some(e.event) == popup_win {
                        out.push(PlatformEvent::PopupPointerMove {
                            local_x: e.event_x as f32,
                            local_y: e.event_y as f32,
                        });
                    } else {
                        out.push(PlatformEvent::PointerMove {
                            local_x: e.event_x as f32,
                            local_y: e.event_y as f32,
                            global_x: e.root_x as f32,
                            global_y: e.root_y as f32,
                        });
                    }
                }
                Event::LeaveNotify(e) if Some(e.event) == popup_win => {
                    out.push(PlatformEvent::PopupPointerLeave);
                }
                Event::KeyPress(e) if Some(e.event) == popup_win => {
                    // X11 keycode 9 is Escape on standard evdev/Xorg layouts.
                    if e.detail == 9 {
                        self.destroy_popup_inner();
                        out.push(PlatformEvent::PopupClosed);
                    }
                }
                Event::ClientMessage(e) => {
                    if e.data.as_data32()[0] == self.wm_delete_window {
                        out.push(PlatformEvent::CloseRequested);
                    }
                }
                Event::RandrScreenChangeNotify(_) | Event::RandrNotify(_) => {
                    if self.refresh_monitors() {
                        out.push(PlatformEvent::ScreenChanged(self.bounds));
                    }
                }
                _ => {}
            }
        }
        out
    }

    fn global_cursor_position(&mut self) -> Option<(f32, f32)> {
        let reply = self.conn.query_pointer(self.root).ok()?.reply().ok()?;
        Some((reply.root_x as f32, reply.root_y as f32))
    }

    fn is_fullscreen_active(&mut self) -> bool {
        self.is_fullscreen_active_impl()
    }

    fn active_window_rect(&mut self) -> Option<ScreenBounds> {
        self.active_window_rect_impl()
    }

    fn perch_window_near(
        &mut self,
        x: i32,
        y: i32,
        _pet_width: u32,
        pet_height: u32,
    ) -> Option<ScreenBounds> {
        self.perch_window_near_impl(x, y, pet_height)
    }

    fn set_window_perch_anchor(&mut self, anchor: Option<WindowPerchAnchor>) {
        self.set_window_perch_anchor_impl(anchor);
    }

    fn open_popup(&mut self, config: PopupConfig) -> bool {
        self.open_popup_impl(config)
    }

    fn set_laser_overlay(&mut self, pos: Option<(i32, i32)>) {
        self.set_laser_overlay_impl(pos);
    }

    fn has_laser_overlay(&self) -> bool {
        self.laser.is_some()
    }

    fn close_popup(&mut self) {
        self.destroy_popup_inner();
    }

    fn is_popup_open(&self) -> bool {
        self.popup.is_some()
    }

    fn popup_ready_to_present(&self) -> bool {
        self.popup.is_some()
    }

    fn present_popup(
        &mut self,
        logical_width: u32,
        logical_height: u32,
        buffer_width: u32,
        buffer_height: u32,
        rgba_premultiplied: &[u8],
    ) {
        self.present_popup_impl(
            logical_width,
            logical_height,
            buffer_width,
            buffer_height,
            rgba_premultiplied,
        );
    }
}

fn find_argb_visual(screen: &x11rb::protocol::xproto::Screen) -> Option<(u8, Visualid)> {
    for depth in &screen.allowed_depths {
        if depth.depth == 32 {
            for v in &depth.visuals {
                if v.class == VisualClass::TRUE_COLOR {
                    return Some((32, v.visual_id));
                }
            }
        }
    }
    None
}

fn intern(conn: &RustConnection, name: &[u8]) -> u32 {
    conn.intern_atom(false, name)
        .ok()
        .and_then(|c| c.reply().ok())
        .map(|r| r.atom)
        .unwrap_or(0)
}

fn map_x11_button(detail: u8) -> Option<MouseButton> {
    match detail {
        1 => Some(MouseButton::Left),
        2 => Some(MouseButton::Middle),
        3 => Some(MouseButton::Right),
        _ => None,
    }
}
