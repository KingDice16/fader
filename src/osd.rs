use crate::audio::AudioFeedback;
use windows::core::{w, PCWSTR};
use windows::Win32::Foundation::{COLORREF, HINSTANCE, HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows::Win32::Graphics::Dwm::{
    DwmSetWindowAttribute, DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_ROUND,
};
use windows::Win32::Graphics::Gdi::{
    BeginPaint, CreatePen, CreateSolidBrush, DeleteObject, DrawTextW, EndPaint, FillRect,
    GetStockObject, InvalidateRect, RoundRect, SelectObject, SetBkMode, SetTextColor, DT_LEFT,
    DT_NOPREFIX, DT_RIGHT, DT_SINGLELINE, DT_VCENTER, FW_NORMAL, FW_SEMIBOLD, NULL_PEN,
    PAINTSTRUCT, PS_SOLID, TRANSPARENT,
};
use windows::Win32::UI::HiDpi::GetDpiForSystem;
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, GetSystemMetrics, GetWindowLongPtrW, KillTimer,
    RegisterClassW, SetLayeredWindowAttributes, SetTimer, SetWindowLongPtrW, SetWindowPos,
    ShowWindow, GWLP_USERDATA, HWND_TOPMOST, LWA_ALPHA, SM_CXSCREEN, SWP_NOACTIVATE,
    SWP_SHOWWINDOW, SW_HIDE, WM_DESTROY, WM_PAINT, WM_TIMER, WNDCLASSW, WS_EX_LAYERED,
    WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_EX_TRANSPARENT, WS_POPUP,
};

const OSD_CLASS: PCWSTR = w!("FaderOSDClass");
const TIMER_HIDE: usize = 1;
const OSD_WIDTH_LOGICAL: i32 = 280;
const OSD_HEIGHT_LOGICAL: i32 = 64;

struct OsdState {
    feedback: AudioFeedback,
    scale: f32,
}

pub struct OsdWindow {
    hwnd: HWND,
}

impl OsdWindow {
    pub fn create(hinstance: HINSTANCE) -> Option<Self> {
        unsafe {
            let wc = WNDCLASSW {
                lpfnWndProc: Some(osd_wnd_proc),
                hInstance: hinstance,
                lpszClassName: OSD_CLASS,
                ..Default::default()
            };
            let _ = RegisterClassW(&wc);

            let dpi = GetDpiForSystem().max(96) as f32;
            let scale = dpi / 96.0;
            let w_px = (OSD_WIDTH_LOGICAL as f32 * scale) as i32;
            let h_px = (OSD_HEIGHT_LOGICAL as f32 * scale) as i32;

            let hwnd = CreateWindowExW(
                WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_TOPMOST | WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW,
                OSD_CLASS,
                w!("Fader OSD"),
                WS_POPUP,
                40,
                40,
                w_px,
                h_px,
                None,
                None,
                hinstance,
                None,
            )
            .ok()?;

            let state = Box::new(OsdState {
                feedback: AudioFeedback {
                    title: "Fader".into(),
                    subtitle: "Ready".into(),
                    volume: 100,
                    muted: false,
                    color: Some((0xF0, 0xA8, 0x30)),
                },
                scale,
            });
            SetWindowLongPtrW(hwnd, GWLP_USERDATA, Box::into_raw(state) as isize);

            let _ = SetLayeredWindowAttributes(hwnd, COLORREF(0), 244, LWA_ALPHA);

            let round = DWMWCP_ROUND;
            let _ = DwmSetWindowAttribute(
                hwnd,
                DWMWA_WINDOW_CORNER_PREFERENCE,
                &round as *const _ as *const _,
                std::mem::size_of_val(&round) as u32,
            );

            Some(Self { hwnd })
        }
    }

    pub fn show(&self, feedback: AudioFeedback) {
        unsafe {
            let ptr = GetWindowLongPtrW(self.hwnd, GWLP_USERDATA) as *mut OsdState;
            if ptr.is_null() {
                return;
            }
            let state = &mut *ptr;
            state.feedback = feedback;

            let scale = state.scale;
            let w_px = (OSD_WIDTH_LOGICAL as f32 * scale) as i32;
            let h_px = (OSD_HEIGHT_LOGICAL as f32 * scale) as i32;
            let screen_w = GetSystemMetrics(SM_CXSCREEN);
            let x = (screen_w - w_px) / 2;
            let y = (32.0 * scale) as i32;

            let _ = SetWindowPos(
                self.hwnd,
                HWND_TOPMOST,
                x,
                y,
                w_px,
                h_px,
                SWP_NOACTIVATE | SWP_SHOWWINDOW,
            );
            let _ = InvalidateRect(self.hwnd, None, true);
            let _ = KillTimer(self.hwnd, TIMER_HIDE);
            let _ = SetTimer(self.hwnd, TIMER_HIDE, 1500, None);
        }
    }

    #[allow(dead_code)]
    pub fn hwnd(&self) -> HWND {
        self.hwnd
    }
}

unsafe extern "system" fn osd_wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match msg {
        WM_TIMER if wparam.0 == TIMER_HIDE => {
            let _ = KillTimer(hwnd, TIMER_HIDE);
            let _ = ShowWindow(hwnd, SW_HIDE);
            LRESULT(0)
        }
        WM_PAINT => {
            let mut ps = PAINTSTRUCT::default();
            let hdc = BeginPaint(hwnd, &mut ps);
            let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *const OsdState;
            if !ptr.is_null() {
                let state = &*ptr;
                let s = state.scale;
                let w = (OSD_WIDTH_LOGICAL as f32 * s) as i32;
                let h = (OSD_HEIGHT_LOGICAL as f32 * s) as i32;

                // Warm matte graphite chassis matching the studio console flyout
                let bg_brush = CreateSolidBrush(rgb(20, 20, 18));
                let border_pen = CreatePen(PS_SOLID, 1, rgb(54, 53, 48));
                let full_rect = RECT { left: 0, top: 0, right: w, bottom: h };
                let _ = FillRect(hdc, &full_rect, bg_brush);

                let old_brush = SelectObject(hdc, bg_brush);
                let old_pen = SelectObject(hdc, border_pen);
                let _ = RoundRect(hdc, 0, 0, w, h, (10.0 * s) as i32, (10.0 * s) as i32);
                SelectObject(hdc, old_brush);
                SelectObject(hdc, old_pen);
                let _ = DeleteObject(border_pen);
                let _ = DeleteObject(bg_brush);

                let (ar, ag, ab) = state.feedback.color.unwrap_or((0xF0, 0xA8, 0x30));
                let accent_color = if state.feedback.muted {
                    rgb(0xE0, 0x52, 0x46)
                } else {
                    rgb(ar, ag, ab)
                };

                let _ = SetBkMode(hdc, TRANSPARENT);
                let font_title = create_font("Segoe UI", (13.5 * s) as i32, FW_SEMIBOLD.0 as i32);
                let font_sub = create_font("Segoe UI", (11.0 * s) as i32, FW_NORMAL.0 as i32);
                let font_pct = create_font("Consolas", (14.5 * s) as i32, FW_SEMIBOLD.0 as i32);

                let old_font = SelectObject(hdc, font_title);
                let _ = SetTextColor(hdc, rgb(0xF2, 0xEF, 0xE9));
                let mut r_title = RECT {
                    left: (16.0 * s) as i32,
                    top: (10.0 * s) as i32,
                    right: w - (76.0 * s) as i32,
                    bottom: (28.0 * s) as i32,
                };
                let mut title_w: Vec<u16> = state.feedback.title.encode_utf16().collect();
                let _ = DrawTextW(hdc, &mut title_w, &mut r_title, DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX);

                SelectObject(hdc, font_sub);
                let _ = SetTextColor(hdc, rgb(0xA3, 0x9F, 0x96));
                let mut r_sub = RECT {
                    left: (16.0 * s) as i32,
                    top: (28.0 * s) as i32,
                    right: w - (76.0 * s) as i32,
                    bottom: (43.0 * s) as i32,
                };
                let mut sub_w: Vec<u16> = state.feedback.subtitle.encode_utf16().collect();
                let _ = DrawTextW(hdc, &mut sub_w, &mut r_sub, DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX);

                SelectObject(hdc, font_pct);
                let _ = SetTextColor(
                    hdc,
                    if state.feedback.muted {
                        rgb(0xE0, 0x52, 0x46)
                    } else {
                        rgb(0xF2, 0xEF, 0xE9)
                    },
                );
                let is_mode = state.feedback.subtitle.starts_with("Updated ");
                let pct_str = if is_mode {
                    "SET".to_string()
                } else if state.feedback.muted {
                    "MUTE".to_string()
                } else {
                    format!("{}%", state.feedback.volume)
                };
                let mut pct_w: Vec<u16> = pct_str.encode_utf16().collect();
                let mut r_pct = RECT {
                    left: w - (74.0 * s) as i32,
                    top: (10.0 * s) as i32,
                    right: w - (16.0 * s) as i32,
                    bottom: (40.0 * s) as i32,
                };
                let _ = DrawTextW(hdc, &mut pct_w, &mut r_pct, DT_RIGHT | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX);

                SelectObject(hdc, old_font);
                let _ = DeleteObject(font_title);
                let _ = DeleteObject(font_sub);
                let _ = DeleteObject(font_pct);

                // Segmented hardware meter fader bar
                let bar_l = (16.0 * s) as i32;
                let bar_r = w - (16.0 * s) as i32;
                let bar_t = (48.0 * s) as i32;
                let bar_b = (54.0 * s) as i32;
                let segs = 24i32;
                let gap = (2.0 * s).max(1.0) as i32;
                let total_w = bar_r - bar_l;
                let seg_w = ((total_w - gap * (segs - 1)) / segs).max(2);
                let lit = ((state.feedback.volume as f32 / 100.0) * segs as f32).round() as i32;

                let null_pen = GetStockObject(NULL_PEN);
                let op = SelectObject(hdc, null_pen);
                let off_brush = CreateSolidBrush(rgb(0x2D, 0x2C, 0x28));
                let on_brush = CreateSolidBrush(accent_color);
                for i in 0..segs {
                    let sx = bar_l + i * (seg_w + gap);
                    let brush = if i < lit { on_brush } else { off_brush };
                    let ob = SelectObject(hdc, brush);
                    let _ = RoundRect(hdc, sx, bar_t, sx + seg_w, bar_b, 2, 2);
                    SelectObject(hdc, ob);
                }
                SelectObject(hdc, op);
                let _ = DeleteObject(off_brush);
                let _ = DeleteObject(on_brush);
            }
            let _ = EndPaint(hwnd, &ps);
            LRESULT(0)
        }
        WM_DESTROY => {
            let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut OsdState;
            if !ptr.is_null() {
                SetWindowLongPtrW(hwnd, GWLP_USERDATA, 0);
                drop(Box::from_raw(ptr));
            }
            LRESULT(0)
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}

fn rgb(r: u8, g: u8, b: u8) -> COLORREF {
    COLORREF((r as u32) | ((g as u32) << 8) | ((b as u32) << 16))
}

unsafe fn create_font(family: &str, height: i32, weight: i32) -> windows::Win32::Graphics::Gdi::HFONT {
    let face: Vec<u16> = format!("{family}\0").encode_utf16().collect();
    let mut name = [0u16; 32];
    for (i, &c) in face.iter().take(32).enumerate() {
        name[i] = c;
    }
    let lf = windows::Win32::Graphics::Gdi::LOGFONTW {
        lfHeight: -height,
        lfWeight: weight,
        lfQuality: windows::Win32::Graphics::Gdi::CLEARTYPE_QUALITY,
        lfFaceName: name,
        ..Default::default()
    };
    windows::Win32::Graphics::Gdi::CreateFontIndirectW(&lf)
}
