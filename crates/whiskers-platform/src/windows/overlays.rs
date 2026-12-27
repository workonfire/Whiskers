use ::windows::Win32::Foundation::{COLORREF, HWND, POINT, SIZE};
use ::windows::Win32::Graphics::Gdi::{
    AC_SRC_ALPHA, AC_SRC_OVER, BI_RGB, BITMAPINFO, BITMAPINFOHEADER, BLENDFUNCTION,
    CreateCompatibleDC, CreateDIBSection, DIB_RGB_COLORS, DeleteDC, DeleteObject, GetDC,
    ReleaseDC, SelectObject,
};
use ::windows::Win32::System::LibraryLoader::GetModuleHandleW;
use ::windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DestroyWindow, SW_HIDE, SW_SHOW, SW_SHOWNOACTIVATE, SWP_NOACTIVATE,
    SWP_NOSIZE, SWP_NOZORDER, SetForegroundWindow, SetWindowPos, ShowWindow, ULW_ALPHA,
    UpdateLayeredWindow, WS_EX_LAYERED, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_EX_TOPMOST,
    WS_EX_TRANSPARENT, WS_POPUP,
};
use ::windows::core::PCWSTR;

use crate::{LASER_OVERLAY_SIZE, PlatformEvent, PopupConfig, laser_dot_bgra_premultiplied};

use super::WindowsPetWindow;
use super::wnd_proc::{ACTIVE_POPUP_HWND, PENDING_EVENTS};

pub(super) struct ActiveWinPopup {
    pub(super) hwnd: HWND,
    pub(super) position: (i32, i32),
    pub(super) width: u32,
    pub(super) height: u32,
}

pub(super) struct ActiveWinLaser {
    pub(super) hwnd: HWND,
    pub(super) last_pos: (i32, i32),
}

/// Uploads a premultiplied pixel buffer to a layered Win32 window via `UpdateLayeredWindow`.
/// When `swap_rb` is `true`, converts RGBA8 -> BGRA8 during the copy.
pub(super) fn upload_layered_window(
    hwnd: HWND,
    pos: (i32, i32),
    width: u32,
    height: u32,
    pixels: &[u8],
    swap_rb: bool,
) {
    let pixel_bytes = (width * height * 4) as usize;
    if pixels.len() < pixel_bytes {
        return;
    }
    unsafe {
        let screen_dc = GetDC(None);
        let mem_dc = CreateCompatibleDC(Some(screen_dc));
        let bmi = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: width as i32,
                biHeight: -(height as i32), // top-down DIB
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB.0,
                ..Default::default()
            },
            ..Default::default()
        };

        let mut bits: *mut std::ffi::c_void = std::ptr::null_mut();
        if let Ok(hbm) = CreateDIBSection(Some(mem_dc), &bmi, DIB_RGB_COLORS, &mut bits, None, 0) {
            if !bits.is_null() {
                let dst = std::slice::from_raw_parts_mut(bits as *mut u8, pixel_bytes);
                if swap_rb {
                    for (src_px, dst_px) in pixels[..pixel_bytes]
                        .chunks_exact(4)
                        .zip(dst.chunks_exact_mut(4))
                    {
                        dst_px[0] = src_px[2];
                        dst_px[1] = src_px[1];
                        dst_px[2] = src_px[0];
                        dst_px[3] = src_px[3];
                    }
                } else {
                    dst.copy_from_slice(&pixels[..pixel_bytes]);
                }

                let old = SelectObject(mem_dc, hbm.into());
                let size = SIZE {
                    cx: width as i32,
                    cy: height as i32,
                };
                let src_pt = POINT { x: 0, y: 0 };
                let dst_pt = POINT { x: pos.0, y: pos.1 };
                let blend = BLENDFUNCTION {
                    BlendOp: AC_SRC_OVER as u8,
                    BlendFlags: 0,
                    SourceConstantAlpha: 255,
                    AlphaFormat: AC_SRC_ALPHA as u8,
                };
                let _ = UpdateLayeredWindow(
                    hwnd,
                    Some(screen_dc),
                    Some(&dst_pt),
                    Some(&size),
                    Some(mem_dc),
                    Some(&src_pt),
                    COLORREF(0),
                    Some(&blend),
                    ULW_ALPHA,
                );
                SelectObject(mem_dc, old);
            }
            let _ = DeleteObject(hbm.into());
        }
        let _ = DeleteDC(mem_dc);
        ReleaseDC(None, screen_dc);
    }
}

impl WindowsPetWindow {
    pub(super) fn destroy_popup_inner(&mut self) {
        if let Some(p) = self.popup.take() {
            ACTIVE_POPUP_HWND.with(|slot| *slot.borrow_mut() = None);
            unsafe {
                let _ = DestroyWindow(p.hwnd);
            }
        }
    }

    pub(super) fn destroy_laser_inner(&mut self) {
        if let Some(l) = self.laser.take() {
            unsafe {
                let _ = ShowWindow(l.hwnd, SW_HIDE);
                let _ = DestroyWindow(l.hwnd);
            }
        }
    }

    pub(super) fn open_popup_impl(&mut self, config: PopupConfig) -> bool {
        self.destroy_popup_inner();
        let class_name: Vec<u16> = "WhiskersPetWindowClass\0".encode_utf16().collect();
        let title: Vec<u16> = "whiskers-quick-menu\0".encode_utf16().collect();
        let Ok(hinstance) = (unsafe { GetModuleHandleW(None) }) else {
            return false;
        };

        let anchor_cx = self.position.0 + config.anchor_x + config.anchor_width / 2;
        let anchor_top = self.position.1 + config.anchor_y;
        let anchor_bottom = anchor_top + config.anchor_height;

        let min_x = self.bounds.x + 6;
        let max_x = (self.bounds.x + self.bounds.width - config.width as i32 - 6).max(min_x);
        let gx = (anchor_cx - (config.width as i32) / 2).clamp(min_x, max_x);

        let above_y = anchor_top - config.height as i32 + 4;
        let below_y = anchor_bottom - 4;
        let gy = if above_y >= self.bounds.y + 6 {
            above_y
        } else {
            let max_y = (self.bounds.y + self.bounds.height - config.height as i32 - 6)
                .max(self.bounds.y + 6);
            below_y.clamp(self.bounds.y + 6, max_y)
        };

        let Ok(hwnd) = (unsafe {
            CreateWindowExW(
                WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_LAYERED,
                PCWSTR(class_name.as_ptr()),
                PCWSTR(title.as_ptr()),
                WS_POPUP,
                gx,
                gy,
                config.width as i32,
                config.height as i32,
                Some(self.hwnd),
                None,
                Some(hinstance.into()),
                None,
            )
        }) else {
            return false;
        };

        ACTIVE_POPUP_HWND.with(|slot| *slot.borrow_mut() = Some(hwnd));
        unsafe {
            let _ = ShowWindow(hwnd, SW_SHOW);
            let _ = SetForegroundWindow(hwnd);
        }

        self.popup = Some(ActiveWinPopup {
            hwnd,
            position: (gx, gy),
            width: config.width,
            height: config.height,
        });
        PENDING_EVENTS.with(|q| {
            q.borrow_mut().push(PlatformEvent::PopupConfigured {
                x: gx - self.position.0,
                y: gy - self.position.1,
                width: config.width,
                height: config.height,
            });
        });
        true
    }

    pub(super) fn set_laser_overlay_impl(&mut self, pos: Option<(i32, i32)>) {
        let Some((gx, gy)) = pos else {
            self.destroy_laser_inner();
            return;
        };

        let half = (LASER_OVERLAY_SIZE / 2) as i32;
        let wx = gx - half;
        let wy = gy - half;

        if let Some(l) = self.laser.as_mut() {
            if l.last_pos != (wx, wy) {
                l.last_pos = (wx, wy);
                unsafe {
                    let _ = SetWindowPos(
                        l.hwnd,
                        None,
                        wx,
                        wy,
                        0,
                        0,
                        SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE,
                    );
                }
            }
            return;
        }

        let class_name: Vec<u16> = "WhiskersPetWindowClass\0".encode_utf16().collect();
        let title: Vec<u16> = "whiskers-laser\0".encode_utf16().collect();
        let Ok(hinstance) = (unsafe { GetModuleHandleW(None) }) else {
            return;
        };
        let Ok(hwnd) = (unsafe {
            CreateWindowExW(
                WS_EX_TOPMOST
                    | WS_EX_TOOLWINDOW
                    | WS_EX_LAYERED
                    | WS_EX_TRANSPARENT
                    | WS_EX_NOACTIVATE,
                PCWSTR(class_name.as_ptr()),
                PCWSTR(title.as_ptr()),
                WS_POPUP,
                wx,
                wy,
                LASER_OVERLAY_SIZE as i32,
                LASER_OVERLAY_SIZE as i32,
                None,
                None,
                Some(hinstance.into()),
                None,
            )
        }) else {
            return;
        };

        let pixels = laser_dot_bgra_premultiplied(LASER_OVERLAY_SIZE);
        upload_layered_window(
            hwnd,
            (wx, wy),
            LASER_OVERLAY_SIZE,
            LASER_OVERLAY_SIZE,
            &pixels,
            false,
        );
        unsafe {
            let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE);
        }

        self.laser = Some(ActiveWinLaser {
            hwnd,
            last_pos: (wx, wy),
        });
    }

    pub(super) fn present_popup_impl(
        &mut self,
        buffer_width: u32,
        buffer_height: u32,
        rgba_premultiplied: &[u8],
    ) {
        let Some(p) = self.popup.as_mut() else {
            return;
        };
        upload_layered_window(
            p.hwnd,
            p.position,
            buffer_width,
            buffer_height,
            rgba_premultiplied,
            true,
        );
        p.width = buffer_width;
        p.height = buffer_height;
    }
}
