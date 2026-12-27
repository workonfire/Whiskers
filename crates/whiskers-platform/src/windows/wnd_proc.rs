use std::cell::{Cell, RefCell};

use ::windows::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, WPARAM};
use ::windows::Win32::UI::Input::KeyboardAndMouse::{ReleaseCapture, SetCapture, VK_ESCAPE};
use ::windows::Win32::UI::WindowsAndMessaging::{
    DefWindowProcW, GetCursorPos, WA_INACTIVE, WM_ACTIVATE, WM_CLOSE, WM_DESTROY, WM_DISPLAYCHANGE,
    WM_KEYDOWN, WM_LBUTTONDOWN, WM_LBUTTONUP, WM_MOUSEMOVE, WM_RBUTTONDOWN, WM_RBUTTONUP,
};

use crate::{MouseButton, PlatformEvent};

thread_local! {
    pub(super) static MAIN_PET_HWND: RefCell<Option<HWND>> = const { RefCell::new(None) };
    pub(super) static PENDING_EVENTS: RefCell<Vec<PlatformEvent>> = const { RefCell::new(Vec::new()) };
    pub(super) static ACTIVE_POPUP_HWND: RefCell<Option<HWND>> = const { RefCell::new(None) };
    pub(super) static DISPLAY_CHANGED: Cell<bool> = const { Cell::new(false) };
}

pub(super) unsafe extern "system" fn wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    let local_x = (lparam.0 & 0xFFFF) as i16 as f32;
    let local_y = ((lparam.0 >> 16) & 0xFFFF) as i16 as f32;
    let is_popup = ACTIVE_POPUP_HWND.with(|slot| *slot.borrow() == Some(hwnd));

    if is_popup {
        match msg {
            WM_MOUSEMOVE => {
                PENDING_EVENTS.with(|q| {
                    q.borrow_mut()
                        .push(PlatformEvent::PopupPointerMove { local_x, local_y });
                });
                return LRESULT(0);
            }
            WM_LBUTTONDOWN => {
                PENDING_EVENTS.with(|q| {
                    q.borrow_mut().push(PlatformEvent::PopupPointerDown {
                        local_x,
                        local_y,
                        button: MouseButton::Left,
                    });
                });
                return LRESULT(0);
            }
            WM_LBUTTONUP => {
                PENDING_EVENTS.with(|q| {
                    q.borrow_mut().push(PlatformEvent::PopupPointerUp {
                        local_x,
                        local_y,
                        button: MouseButton::Left,
                    });
                });
                return LRESULT(0);
            }
            WM_RBUTTONDOWN => {
                PENDING_EVENTS.with(|q| {
                    q.borrow_mut().push(PlatformEvent::PopupPointerDown {
                        local_x,
                        local_y,
                        button: MouseButton::Right,
                    });
                });
                return LRESULT(0);
            }
            WM_ACTIVATE if (wparam.0 & 0xFFFF) as u32 == WA_INACTIVE => {
                PENDING_EVENTS.with(|q| q.borrow_mut().push(PlatformEvent::PopupClosed));
                return LRESULT(0);
            }
            WM_KEYDOWN if wparam.0 as u16 == VK_ESCAPE.0 => {
                PENDING_EVENTS.with(|q| q.borrow_mut().push(PlatformEvent::PopupClosed));
                return LRESULT(0);
            }
            WM_DISPLAYCHANGE => {
                DISPLAY_CHANGED.with(|f| f.set(true));
                return LRESULT(0);
            }
            WM_CLOSE | WM_DESTROY => {
                PENDING_EVENTS.with(|q| q.borrow_mut().push(PlatformEvent::PopupClosed));
                return LRESULT(0);
            }
            _ => return unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) },
        }
    }

    let is_main = MAIN_PET_HWND.with(|slot| *slot.borrow() == Some(hwnd));
    if !is_main {
        return unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) };
    }

    let mut pt = POINT::default();
    let _ = unsafe { GetCursorPos(&mut pt) };

    match msg {
        WM_LBUTTONDOWN => {
            unsafe { SetCapture(hwnd) };
            PENDING_EVENTS.with(|q| {
                q.borrow_mut().push(PlatformEvent::PointerDown {
                    local_x,
                    local_y,
                    global_x: pt.x as f32,
                    global_y: pt.y as f32,
                    button: MouseButton::Left,
                });
            });
            LRESULT(0)
        }
        WM_LBUTTONUP => {
            let _ = unsafe { ReleaseCapture() };
            PENDING_EVENTS.with(|q| {
                q.borrow_mut().push(PlatformEvent::PointerUp {
                    button: MouseButton::Left,
                });
            });
            LRESULT(0)
        }
        WM_RBUTTONDOWN => {
            PENDING_EVENTS.with(|q| {
                q.borrow_mut().push(PlatformEvent::PointerDown {
                    local_x,
                    local_y,
                    global_x: pt.x as f32,
                    global_y: pt.y as f32,
                    button: MouseButton::Right,
                });
            });
            LRESULT(0)
        }
        WM_RBUTTONUP => {
            PENDING_EVENTS.with(|q| {
                q.borrow_mut().push(PlatformEvent::PointerUp {
                    button: MouseButton::Right,
                });
            });
            LRESULT(0)
        }
        WM_MOUSEMOVE => {
            PENDING_EVENTS.with(|q| {
                q.borrow_mut().push(PlatformEvent::PointerMove {
                    local_x,
                    local_y,
                    global_x: pt.x as f32,
                    global_y: pt.y as f32,
                });
            });
            LRESULT(0)
        }
        WM_DISPLAYCHANGE => {
            DISPLAY_CHANGED.with(|f| f.set(true));
            LRESULT(0)
        }
        WM_CLOSE | WM_DESTROY => {
            PENDING_EVENTS.with(|q| q.borrow_mut().push(PlatformEvent::CloseRequested));
            LRESULT(0)
        }
        _ => unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) },
    }
}
