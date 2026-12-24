use crate::app_state::{
    set_launch_at_startup, DragTarget, EditorTab, HitAction, HitZone, HotkeyTarget, ModeEditor,
    RectF, Tab, TextField,
};
use crate::audio::{
    resolve_friendly_name, AudioCommand, AudioFeedback, AudioHandle, AudioSnapshot,
};
use crate::config::{
    parse_hex_color, Config, Hotkey, VolumeGroup, WheelTarget, MODE_COLORS, SITE_PREFIX,
    TARGET_ACTIVE, TARGET_BROWSER, TARGET_CHATTING, TARGET_GAME_COMP, TARGET_GAME_STORY,
    TARGET_MUSIC, TARGET_OTHERS, TARGET_SOCIAL,
};
use crate::input::{decode_action, InputAction};
use crate::osd::OsdWindow;
use crate::smart::{
    builtin_exes, current_context_key, detect_category, pick_auto_trigger, record_usage_sample,
    suggest_for_app, AppCategory,
};
use crate::tray::{
    TrayIcon, CMD_MODE_BASE, CMD_MUTE_MASTER, CMD_OPEN_CONFIG, CMD_QUIT, CMD_SHOW_MIXER,
    CMD_TOGGLE_AUTO_TRIGGER, CMD_TOGGLE_STARTUP, WM_TRAY_ICON,
};
use std::collections::HashSet;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use windows::core::{w, PCWSTR};
use windows::Win32::Foundation::{HINSTANCE, HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows::Win32::Graphics::Direct2D::Common::{
    D2D1_ALPHA_MODE_IGNORE, D2D1_COLOR_F, D2D1_PIXEL_FORMAT, D2D_POINT_2F, D2D_RECT_F,
};
use windows::Win32::Graphics::Direct2D::{
    D2D1CreateFactory, ID2D1DCRenderTarget, ID2D1Factory, ID2D1SolidColorBrush,
    D2D1_ANTIALIAS_MODE_PER_PRIMITIVE, D2D1_CAP_STYLE_ROUND, D2D1_FACTORY_TYPE_SINGLE_THREADED,
    D2D1_LINE_JOIN_ROUND, D2D1_RENDER_TARGET_PROPERTIES, D2D1_RENDER_TARGET_TYPE_SOFTWARE,
    D2D1_RENDER_TARGET_USAGE_NONE, D2D1_ROUNDED_RECT, D2D1_STROKE_STYLE_PROPERTIES,
    ID2D1StrokeStyle,
};
use windows::Win32::Graphics::DirectWrite::{
    DWriteCreateFactory, IDWriteFactory, IDWriteTextFormat, DWRITE_FACTORY_TYPE_SHARED,
    DWRITE_FONT_STRETCH_NORMAL, DWRITE_FONT_STYLE_NORMAL, DWRITE_FONT_WEIGHT_REGULAR,
    DWRITE_FONT_WEIGHT_SEMI_BOLD, DWRITE_PARAGRAPH_ALIGNMENT_CENTER,
    DWRITE_TEXT_ALIGNMENT_CENTER, DWRITE_TEXT_ALIGNMENT_LEADING, DWRITE_TEXT_ALIGNMENT_TRAILING,
    DWRITE_TRIMMING, DWRITE_TRIMMING_GRANULARITY_CHARACTER, DWRITE_WORD_WRAPPING_NO_WRAP,
};
use windows::Win32::Graphics::Dwm::{
    DwmSetWindowAttribute, DWMWA_USE_IMMERSIVE_DARK_MODE, DWMWA_WINDOW_CORNER_PREFERENCE,
    DWMWCP_ROUND,
};
use windows::Win32::Graphics::Gdi::{
    BeginPaint, BitBlt, CreateCompatibleDC, CreateDIBSection, DeleteDC, DeleteObject, EndPaint,
    InvalidateRect, SelectObject, BITMAPINFO, BITMAPINFOHEADER, BI_RGB, DIB_RGB_COLORS, HBITMAP,
    HDC, PAINTSTRUCT, SRCCOPY,
};
use windows::Win32::UI::HiDpi::GetDpiForSystem;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetAsyncKeyState, ReleaseCapture, SetCapture, TrackMouseEvent, TME_LEAVE, TRACKMOUSEEVENT,
    VK_BACK, VK_CONTROL, VK_ESCAPE, VK_MENU, VK_RETURN, VK_SHIFT,
};
use windows::Win32::UI::Shell::ShellExecuteW;
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DrawIconEx, GetWindowLongPtrW, LoadCursorW, PostMessageW,
    PostQuitMessage, RegisterClassW, SetCursor, SetForegroundWindow, SetWindowLongPtrW,
    SetWindowPos, ShowWindow, SystemParametersInfoW, DI_NORMAL, GWLP_USERDATA, HICON,
    HWND_TOPMOST, IDC_ARROW, IDC_HAND, IDC_IBEAM, SPI_GETWORKAREA, SWP_SHOWWINDOW, SW_HIDE,
    SW_SHOWNORMAL, WM_ACTIVATE, WM_CHAR, WM_CLOSE, WM_DESTROY, WM_KEYDOWN, WM_LBUTTONDOWN,
    WM_LBUTTONUP, WM_MOUSEMOVE, WM_MOUSEWHEEL, WM_PAINT, WM_RBUTTONUP, WM_SETCURSOR,
    WM_SYSKEYDOWN, WNDCLASSW, WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_POPUP,
};

const WM_MOUSELEAVE: u32 = 0x02A3;
pub const WM_AUDIO_UPDATED: u32 = 0x8000 + 50;
pub const WM_INPUT_ACTION: u32 = 0x8000 + 51;
pub const WM_OSD_FEEDBACK: u32 = 0x8000 + 52;

const MAIN_CLASS: PCWSTR = w!("FaderFlyoutClass");
pub const WIN_W: f32 = 432.0;
pub const WIN_H: f32 = 620.0;

// Strict corner-radius & spacing tokens (hardware studio console)
const RAD_WINDOW: f32 = 10.0;
const RAD_CTRL: f32 = 6.0;
const PAD_X: f32 = 16.0;

// Warm matte anodized graphite + Studio Amber palette
const COL_BG: (u8, u8, u8) = (0x14, 0x14, 0x12);
const COL_BAND: (u8, u8, u8) = (0x19, 0x19, 0x16);
const COL_WELL: (u8, u8, u8) = (0x1E, 0x1E, 0x1B);
const COL_HOVER: (u8, u8, u8) = (0x28, 0x28, 0x24);
const COL_LINE: (u8, u8, u8) = (0x2D, 0x2C, 0x28);
const COL_TICK: (u8, u8, u8) = (0x4A, 0x48, 0x42);
const COL_INK: (u8, u8, u8) = (0xF2, 0xEF, 0xE9);
const COL_INK_SEC: (u8, u8, u8) = (0xA3, 0x9F, 0x96);
const COL_INK_DIM: (u8, u8, u8) = (0x78, 0x74, 0x6C);
const COL_AMBER: (u8, u8, u8) = (0xF0, 0xA8, 0x30);
const COL_RED: (u8, u8, u8) = (0xE0, 0x52, 0x46);
const COL_GREEN: (u8, u8, u8) = (0x57, 0xB3, 0x74);
const COL_CAP_SOFT: (u8, u8, u8) = (0xD6, 0xD2, 0xC8);

pub(crate) struct IconDrawCmd {
    hicon: isize,
    x: i32,
    y: i32,
    size: i32,
}

pub(crate) struct Renderer {
    _d2d_factory: ID2D1Factory,
    _dwrite: IDWriteFactory,
    rt: ID2D1DCRenderTarget,
    stroke_round: ID2D1StrokeStyle,
    // Strictly 2 weights (Regular, SemiBold) × 4 sizes (16, 13, 11.5, 10.5 mono)
    fmt_title: IDWriteTextFormat,
    fmt_hero_num: IDWriteTextFormat,
    fmt_body: IDWriteTextFormat,
    fmt_body_bold: IDWriteTextFormat,
    fmt_small: IDWriteTextFormat,
    fmt_small_bold: IDWriteTextFormat,
    fmt_small_center: IDWriteTextFormat,
    fmt_mono: IDWriteTextFormat,
    fmt_mono_right: IDWriteTextFormat,
    fmt_mono_center: IDWriteTextFormat,
    mem_dc: HDC,
    dib: HBITMAP,
    w_px: i32,
    h_px: i32,
    scale: f32,
}

impl Renderer {
    unsafe fn new(scale: f32) -> windows::core::Result<Self> {
        let d2d_factory: ID2D1Factory =
            D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, None)?;
        let dwrite: IDWriteFactory = DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED)?;
        let props = D2D1_RENDER_TARGET_PROPERTIES {
            r#type: D2D1_RENDER_TARGET_TYPE_SOFTWARE,
            pixelFormat: D2D1_PIXEL_FORMAT {
                format: windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT_B8G8R8A8_UNORM,
                alphaMode: D2D1_ALPHA_MODE_IGNORE,
            },
            dpiX: 96.0 * scale,
            dpiY: 96.0 * scale,
            usage: D2D1_RENDER_TARGET_USAGE_NONE,
            minLevel: windows::Win32::Graphics::Direct2D::D2D1_FEATURE_LEVEL_DEFAULT,
        };
        let rt = d2d_factory.CreateDCRenderTarget(&props)?;

        let stroke_props = D2D1_STROKE_STYLE_PROPERTIES {
            startCap: D2D1_CAP_STYLE_ROUND,
            endCap: D2D1_CAP_STYLE_ROUND,
            dashCap: D2D1_CAP_STYLE_ROUND,
            lineJoin: D2D1_LINE_JOIN_ROUND,
            ..Default::default()
        };
        let stroke_round = d2d_factory.CreateStrokeStyle(&stroke_props, None)?;

        let make_fmt = |family: PCWSTR,
                        size: f32,
                        weight: windows::Win32::Graphics::DirectWrite::DWRITE_FONT_WEIGHT,
                        align: windows::Win32::Graphics::DirectWrite::DWRITE_TEXT_ALIGNMENT|
         -> windows::core::Result<IDWriteTextFormat> {
            let f = dwrite.CreateTextFormat(
                family,
                None,
                weight,
                DWRITE_FONT_STYLE_NORMAL,
                DWRITE_FONT_STRETCH_NORMAL,
                size,
                w!("en-us"),
            )?;
            let _ = f.SetTextAlignment(align);
            let _ = f.SetParagraphAlignment(DWRITE_PARAGRAPH_ALIGNMENT_CENTER);
            let _ = f.SetWordWrapping(DWRITE_WORD_WRAPPING_NO_WRAP);
            let trim = DWRITE_TRIMMING {
                granularity: DWRITE_TRIMMING_GRANULARITY_CHARACTER,
                delimiter: 0,
                delimiterCount: 0,
            };
            let _ = f.SetTrimming(&trim, None);
            Ok(f)
        };

        let w_px = (WIN_W * scale).round() as i32;
        let h_px = (WIN_H * scale).round() as i32;
        let mem_dc = CreateCompatibleDC(None);
        let bmi = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: w_px,
                biHeight: -h_px,
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB.0,
                ..Default::default()
            },
            ..Default::default()
        };
        let mut bits = std::ptr::null_mut();
        let dib = CreateDIBSection(mem_dc, &bmi, DIB_RGB_COLORS, &mut bits, None, 0)?;
        let _ = SelectObject(mem_dc, dib);

        Ok(Self {
            fmt_title: make_fmt(w!("Segoe UI"), 15.5, DWRITE_FONT_WEIGHT_SEMI_BOLD, DWRITE_TEXT_ALIGNMENT_LEADING)?,
            fmt_hero_num: make_fmt(w!("Consolas"), 16.0, DWRITE_FONT_WEIGHT_SEMI_BOLD, DWRITE_TEXT_ALIGNMENT_TRAILING)?,
            fmt_body: make_fmt(w!("Segoe UI"), 13.0, DWRITE_FONT_WEIGHT_REGULAR, DWRITE_TEXT_ALIGNMENT_LEADING)?,
            fmt_body_bold: make_fmt(w!("Segoe UI"), 13.0, DWRITE_FONT_WEIGHT_SEMI_BOLD, DWRITE_TEXT_ALIGNMENT_LEADING)?,
            fmt_small: make_fmt(w!("Segoe UI"), 11.5, DWRITE_FONT_WEIGHT_REGULAR, DWRITE_TEXT_ALIGNMENT_LEADING)?,
            fmt_small_bold: make_fmt(w!("Segoe UI"), 11.5, DWRITE_FONT_WEIGHT_SEMI_BOLD, DWRITE_TEXT_ALIGNMENT_LEADING)?,
            fmt_small_center: make_fmt(w!("Segoe UI"), 11.5, DWRITE_FONT_WEIGHT_SEMI_BOLD, DWRITE_TEXT_ALIGNMENT_CENTER)?,
            fmt_mono: make_fmt(w!("Consolas"), 10.5, DWRITE_FONT_WEIGHT_REGULAR, DWRITE_TEXT_ALIGNMENT_LEADING)?,
            fmt_mono_right: make_fmt(w!("Consolas"), 11.5, DWRITE_FONT_WEIGHT_SEMI_BOLD, DWRITE_TEXT_ALIGNMENT_TRAILING)?,
            fmt_mono_center: make_fmt(w!("Consolas"), 10.5, DWRITE_FONT_WEIGHT_REGULAR, DWRITE_TEXT_ALIGNMENT_CENTER)?,
            _d2d_factory: d2d_factory,
            _dwrite: dwrite,
            rt,
            stroke_round,
            mem_dc,
            dib,
            w_px,
            h_px,
            scale,
        })
    }

    unsafe fn brush(&self, c: (u8, u8, u8), a: f32) -> ID2D1SolidColorBrush {
        let col = D2D1_COLOR_F {
            r: c.0 as f32 / 255.0,
            g: c.1 as f32 / 255.0,
            b: c.2 as f32 / 255.0,
            a,
        };
        self.rt.CreateSolidColorBrush(&col, None).unwrap()
    }

    unsafe fn fill_rect(&self, r: RectF, brush: &ID2D1SolidColorBrush) {
        self.rt.FillRectangle(
            &D2D_RECT_F {
                left: r.l,
                top: r.t,
                right: r.r,
                bottom: r.b,
            },
            brush,
        );
    }

    unsafe fn hline(&self, x1: f32, x2: f32, y: f32, brush: &ID2D1SolidColorBrush, width: f32) {
        self.rt.DrawLine(
            D2D_POINT_2F { x: x1, y },
            D2D_POINT_2F { x: x2, y },
            brush,
            width,
            None,
        );
    }

    unsafe fn line(&self, x1: f32, y1: f32, x2: f32, y2: f32, brush: &ID2D1SolidColorBrush, width: f32) {
        self.rt.DrawLine(
            D2D_POINT_2F { x: x1, y: y1 },
            D2D_POINT_2F { x: x2, y: y2 },
            brush,
            width,
            Some(&self.stroke_round),
        );
    }

    unsafe fn fill_round(&self, r: RectF, rad: f32, brush: &ID2D1SolidColorBrush) {
        let rr = D2D1_ROUNDED_RECT {
            rect: D2D_RECT_F {
                left: r.l,
                top: r.t,
                right: r.r,
                bottom: r.b,
            },
            radiusX: rad,
            radiusY: rad,
        };
        self.rt.FillRoundedRectangle(&rr, brush);
    }

    unsafe fn stroke_round(&self, r: RectF, rad: f32, brush: &ID2D1SolidColorBrush, width: f32) {
        let rr = D2D1_ROUNDED_RECT {
            rect: D2D_RECT_F {
                left: r.l,
                top: r.t,
                right: r.r,
                bottom: r.b,
            },
            radiusX: rad,
            radiusY: rad,
        };
        self.rt.DrawRoundedRectangle(&rr, brush, width, None);
    }

    unsafe fn fill_circle(&self, cx: f32, cy: f32, rad: f32, brush: &ID2D1SolidColorBrush) {
        let el = windows::Win32::Graphics::Direct2D::D2D1_ELLIPSE {
            point: D2D_POINT_2F { x: cx, y: cy },
            radiusX: rad,
            radiusY: rad,
        };
        self.rt.FillEllipse(&el, brush);
    }

    unsafe fn stroke_circle(&self, cx: f32, cy: f32, rad: f32, brush: &ID2D1SolidColorBrush, width: f32) {
        let el = windows::Win32::Graphics::Direct2D::D2D1_ELLIPSE {
            point: D2D_POINT_2F { x: cx, y: cy },
            radiusX: rad,
            radiusY: rad,
        };
        self.rt.DrawEllipse(&el, brush, width, Some(&self.stroke_round));
    }

    unsafe fn text(&self, s: &str, r: RectF, fmt: &IDWriteTextFormat, brush: &ID2D1SolidColorBrush) {
        let wide: Vec<u16> = s.encode_utf16().collect();
        let rect = D2D_RECT_F {
            left: r.l,
            top: r.t,
            right: r.r,
            bottom: r.b,
        };
        self.rt.DrawText(
            &wide,
            fmt,
            &rect,
            brush,
            windows::Win32::Graphics::Direct2D::D2D1_DRAW_TEXT_OPTIONS_CLIP,
            windows::Win32::Graphics::DirectWrite::DWRITE_MEASURING_MODE_NATURAL,
        );
    }

    unsafe fn present(&self, dst_dc: HDC) {
        let _ = BitBlt(dst_dc, 0, 0, self.w_px, self.h_px, self.mem_dc, 0, 0, SRCCOPY);
    }
}

impl Drop for Renderer {
    fn drop(&mut self) {
        unsafe {
            let _ = DeleteObject(self.dib);
            let _ = DeleteDC(self.mem_dc);
        }
    }
}

// --- Crisp 1.5px stroke vector icons (replacing text boxes & emoji) ---

unsafe fn icon_close(r: &Renderer, cx: f32, cy: f32, d: f32, col: &ID2D1SolidColorBrush) {
    r.line(cx - d, cy - d, cx + d, cy + d, col, 1.5);
    r.line(cx + d, cy - d, cx - d, cy + d, col, 1.5);
}

unsafe fn icon_plus(r: &Renderer, cx: f32, cy: f32, d: f32, col: &ID2D1SolidColorBrush) {
    r.line(cx - d, cy, cx + d, cy, col, 1.5);
    r.line(cx, cy - d, cx, cy + d, col, 1.5);
}

unsafe fn icon_pin(r: &Renderer, cx: f32, cy: f32, col: &ID2D1SolidColorBrush, filled: bool) {
    // Minimal hardware pushpin silhouette
    let top_rect = RectF::new(cx - 3.5, cy - 5.5, cx + 3.5, cy - 4.0);
    r.fill_round(top_rect, 0.75, col);
    let body = RectF::new(cx - 2.3, cy - 4.0, cx + 2.3, cy + 0.5);
    if filled {
        r.fill_round(body, 0.8, col);
    } else {
        r.stroke_round(body, 0.8, col, 1.3);
    }
    r.line(cx - 4.2, cy + 0.5, cx + 4.2, cy + 0.5, col, 1.4);
    r.line(cx, cy + 0.5, cx, cy + 5.5, col, 1.4);
}

unsafe fn icon_speaker(r: &Renderer, cx: f32, cy: f32, muted: bool, col: &ID2D1SolidColorBrush) {
    // Clean geometric speaker cone
    let cone_l = cx - 5.8;
    let body = RectF::new(cone_l, cy - 2.4, cone_l + 3.0, cy + 2.4);
    r.fill_round(body, 0.8, col);
    r.line(cone_l + 2.6, cy - 2.2, cone_l + 6.0, cy - 5.0, col, 1.4);
    r.line(cone_l + 6.0, cy - 5.0, cone_l + 6.0, cy + 5.0, col, 1.4);
    r.line(cone_l + 6.0, cy + 5.0, cone_l + 2.6, cy + 2.2, col, 1.4);
    if muted {
        r.line(cx + 2.5, cy - 2.5, cx + 6.5, cy + 2.5, col, 1.5);
        r.line(cx + 6.5, cy - 2.5, cx + 2.5, cy + 2.5, col, 1.5);
    } else {
        r.line(cx + 2.6, cy - 2.4, cx + 3.4, cy, col, 1.3);
        r.line(cx + 3.4, cy, cx + 2.6, cy + 2.4, col, 1.3);
        r.line(cx + 5.2, cy - 4.3, cx + 6.4, cy, col, 1.3);
        r.line(cx + 6.4, cy, cx + 5.2, cy + 4.3, col, 1.3);
    }
}

unsafe fn icon_wheel(r: &Renderer, cx: f32, cy: f32, col: &ID2D1SolidColorBrush) {
    // Rotary hardware encoder / scroll dial icon
    r.stroke_circle(cx, cy, 5.5, col, 1.4);
    // Top indicator notch
    r.line(cx, cy - 1.0, cx + 2.6, cy - 3.6, col, 1.5);
    r.fill_circle(cx, cy, 1.2, col);
}

unsafe fn icon_system_bell(r: &Renderer, cx: f32, cy: f32, col: &ID2D1SolidColorBrush) {
    // Clean minimal system bell outline (no boxed "S" tile!)
    r.stroke_circle(cx, cy - 1.2, 4.0, col, 1.3);
    r.line(cx - 5.2, cy + 2.8, cx + 5.2, cy + 2.8, col, 1.4);
    r.fill_circle(cx, cy + 4.7, 1.2, col);
}

unsafe fn icon_pencil(r: &Renderer, cx: f32, cy: f32, col: &ID2D1SolidColorBrush) {
    r.line(cx - 4.0, cy + 4.0, cx + 3.5, cy - 3.5, col, 1.6);
    r.line(cx + 1.8, cy - 5.0, cx + 5.0, cy - 1.8, col, 1.5);
    r.line(cx - 4.8, cy + 4.8, cx - 2.4, cy + 4.4, col, 1.3);
}

unsafe fn icon_trash(r: &Renderer, cx: f32, cy: f32, col: &ID2D1SolidColorBrush) {
    r.line(cx - 4.8, cy - 3.5, cx + 4.8, cy - 3.5, col, 1.4);
    r.line(cx - 1.8, cy - 5.2, cx + 1.8, cy - 5.2, col, 1.3);
    r.stroke_round(RectF::new(cx - 3.5, cy - 3.2, cx + 3.5, cy + 5.0), 1.0, col, 1.3);
    r.line(cx - 1.2, cy - 0.8, cx - 1.2, cy + 3.0, col, 1.1);
    r.line(cx + 1.2, cy - 0.8, cx + 1.2, cy + 3.0, col, 1.1);
}

unsafe fn icon_copy(r: &Renderer, cx: f32, cy: f32, col: &ID2D1SolidColorBrush) {
    r.stroke_round(RectF::new(cx - 4.5, cy - 4.5, cx + 1.5, cy + 2.0), 1.0, col, 1.2);
    r.stroke_round(RectF::new(cx - 1.5, cy - 1.5, cx + 4.5, cy + 4.8), 1.0, col, 1.2);
}

unsafe fn icon_grip(r: &Renderer, cx: f32, cy: f32, col: &ID2D1SolidColorBrush) {
    for row in [-4.0f32, 0.0, 4.0] {
        for dx in [-2.2f32, 2.2] {
            r.fill_circle(cx + dx, cy + row, 1.1, col);
        }
    }
}

/// Hardware studio fader with calibrated tick marks, recessed slot, live segmented VU peak LED bar,
/// and machined rectangular fader cap.
unsafe fn draw_fader(
    r: &Renderer,
    rect: RectF,
    value: f32,
    peak: f32,
    muted: bool,
    fill_col: &ID2D1SolidColorBrush,
    cap_col: &ID2D1SolidColorBrush,
    well_col: &ID2D1SolidColorBrush,
    tick_col: &ID2D1SolidColorBrush,
    red_col: &ID2D1SolidColorBrush,
    green_col: &ID2D1SolidColorBrush,
    amber_col: &ID2D1SolidColorBrush,
    show_meter: bool,
) {
    let cap_w = 10.0;
    let cap_h = 14.0;
    let pad = cap_w * 0.5;
    let track_l = rect.l + pad;
    let track_r = rect.r - pad;
    let track_w = (track_r - track_l).max(1.0);
    let mid = (rect.t + rect.b) * 0.5 - if show_meter { 2.0 } else { 0.0 };

    // Calibrated tick marks (0, 25, 50, 75, 100)
    for i in 0..=4 {
        let tx = track_l + track_w * (i as f32 / 4.0);
        let th = if i == 0 || i == 4 { 4.5 } else { 3.0 };
        r.line(tx, mid - 5.0 - th, tx, mid - 5.0, tick_col, 1.0);
    }

    // Recessed fader slot
    r.fill_round(RectF::new(track_l, mid - 2.5, track_r, mid + 2.5), 2.0, well_col);

    // Active fader fill
    let v = value.clamp(0.0, 1.0);
    let cap_x = track_l + track_w * v;
    let active_brush = if muted { red_col } else { fill_col };
    if cap_x > track_l + 1.0 {
        r.fill_round(RectF::new(track_l, mid - 2.5, cap_x, mid + 2.5), 2.0, active_brush);
    }

    // Live segmented VU peak LED bar underneath fader slot
    if show_meter {
        let segs = 26usize;
        let gap = 2.0;
        let seg_w = ((track_w - gap * (segs as f32 - 1.0)) / segs as f32).max(2.0);
        let m_top = mid + 5.5;
        let m_bot = mid + 8.5;
        let lit = if muted {
            0
        } else {
            (peak.clamp(0.0, 1.0) * segs as f32).ceil() as usize
        };
        for i in 0..segs {
            let sx = track_l + i as f32 * (seg_w + gap);
            let col = if i < lit {
                let frac = i as f32 / segs as f32;
                if frac > 0.88 {
                    red_col
                } else if frac > 0.65 {
                    amber_col
                } else {
                    green_col
                }
            } else {
                well_col
            };
            r.fill_rect(RectF::new(sx, m_top, sx + seg_w, m_bot), col);
        }
    }

    // Machined rectangular fader cap with center notch groove
    let cap_r = RectF::new(cap_x - pad, mid - cap_h * 0.5, cap_x + pad, mid + cap_h * 0.5);
    r.fill_round(cap_r, 2.5, if muted { tick_col } else { cap_col });
    let notch_col = if muted { red_col } else { fill_col };
    r.fill_rect(RectF::new(cap_x - 1.0, cap_r.t + 2.5, cap_x + 1.0, cap_r.b - 2.5), notch_col);
}

/// Real sliding pill toggle switch.
unsafe fn draw_switch(
    r: &Renderer,
    rect: RectF,
    on: bool,
    accent: &ID2D1SolidColorBrush,
    well: &ID2D1SolidColorBrush,
    line: &ID2D1SolidColorBrush,
    knob: &ID2D1SolidColorBrush,
) {
    let h = rect.b - rect.t;
    let rad = h * 0.5;
    r.fill_round(rect, rad, if on { accent } else { well });
    if !on {
        r.stroke_round(rect, rad, line, 1.0);
    }
    let kr = rad - 3.0;
    let cx = if on { rect.r - rad } else { rect.l + rad };
    r.fill_circle(cx, rect.t + rad, kr, knob);
}

pub struct AppController {
    pub hwnd: HWND,
    pub renderer: Renderer,
    pub config: Arc<Mutex<Config>>,
    pub audio: Option<AudioHandle>,
    pub tray: Option<TrayIcon>,
    pub osd: Option<OsdWindow>,
    pub recording_flag: Arc<Mutex<bool>>,
    pub pending_feedback: Arc<Mutex<Option<AudioFeedback>>>,
    pub tab: Tab,
    pub pinned: bool,
    pub visible: bool,
    pub scroll_auto: f32,
    pub scroll_mixer: f32,
    pub scroll_modes: f32,
    pub scroll_categories: f32,
    pub scroll_bindings: f32,
    pub selected_category: String,
    pub cat_exe_input: String,
    pub editor: Option<ModeEditor>,
    pub focused_field: TextField,
    pub recording_target: Option<HotkeyTarget>,
    pub hover_x: f32,
    pub hover_y: f32,
    pub tracking_mouse: bool,
    pub dragging: DragTarget,
    pub hit_zones: Vec<HitZone>,
    pub drop_targets: Vec<(RectF, String)>, // (rect, "group:<id>" or "app:<key>")
    pub icon_cmds: Vec<IconDrawCmd>,
    pub seen_sessions: HashSet<String>,
    pub auto_prev_mode_id: Option<String>,
    pub auto_active_mode_id: Option<String>,
    pub auto_manual_hold_id: Option<String>,
    pub auto_pending_mode_id: Option<String>,
    pub auto_pending_since: Instant,
    pub last_drag_sample: Option<(String, u8, bool)>,
}

impl AppController {
    pub fn create(hinstance: HINSTANCE) -> Option<HWND> {
        unsafe {
            let wc = WNDCLASSW {
                lpfnWndProc: Some(main_wnd_proc),
                hInstance: hinstance,
                lpszClassName: MAIN_CLASS,
                hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(),
                ..Default::default()
            };
            let _ = RegisterClassW(&wc);

            let dpi = GetDpiForSystem().max(96) as f32;
            let scale = dpi / 96.0;
            let w_px = (WIN_W * scale).round() as i32;
            let h_px = (WIN_H * scale).round() as i32;

            let hwnd = CreateWindowExW(
                WS_EX_TOPMOST | WS_EX_TOOLWINDOW,
                MAIN_CLASS,
                w!("Fader"),
                WS_POPUP,
                100,
                100,
                w_px,
                h_px,
                None,
                None,
                hinstance,
                None,
            )
            .ok()?;

            let dark = 1i32;
            let _ = DwmSetWindowAttribute(
                hwnd,
                DWMWA_USE_IMMERSIVE_DARK_MODE,
                &dark as *const _ as *const _,
                4,
            );
            let round = DWMWCP_ROUND;
            let _ = DwmSetWindowAttribute(
                hwnd,
                DWMWA_WINDOW_CORNER_PREFERENCE,
                &round as *const _ as *const _,
                std::mem::size_of_val(&round) as u32,
            );

            let renderer = Renderer::new(scale).ok()?;
            let config = Arc::new(Mutex::new(Config::load()));
            let recording_flag = Arc::new(Mutex::new(false));
            let pending_feedback: Arc<Mutex<Option<AudioFeedback>>> = Arc::new(Mutex::new(None));

            let fb_slot = Arc::clone(&pending_feedback);
            let hwnd_raw = hwnd.0 as isize;
            let audio = AudioHandle::start(
                hwnd_raw,
                WM_AUDIO_UPDATED,
                Arc::new(move |fb| {
                    if let Ok(mut g) = fb_slot.lock() {
                        *g = Some(fb);
                    }
                    let _ = PostMessageW(
                        HWND(hwnd_raw as *mut _),
                        WM_OSD_FEEDBACK,
                        WPARAM(0),
                        LPARAM(0),
                    );
                }),
            );

            let tray = TrayIcon::new(hwnd);
            let osd = OsdWindow::create(hinstance);

            let ctrl = Box::new(AppController {
                hwnd,
                renderer,
                config,
                audio: Some(audio),
                tray: Some(tray),
                osd,
                recording_flag,
                pending_feedback,
                tab: Tab::Auto,
                pinned: false,
                visible: false,
                scroll_auto: 0.0,
                scroll_mixer: 0.0,
                scroll_modes: 0.0,
                scroll_categories: 0.0,
                scroll_bindings: 0.0,
                selected_category: TARGET_SOCIAL.to_string(),
                cat_exe_input: String::new(),
                editor: None,
                focused_field: TextField::None,
                recording_target: None,
                hover_x: -100.0,
                hover_y: -100.0,
                tracking_mouse: false,
                dragging: DragTarget::None,
                hit_zones: Vec::new(),
                drop_targets: Vec::new(),
                icon_cmds: Vec::new(),
                seen_sessions: HashSet::new(),
                auto_prev_mode_id: None,
                auto_active_mode_id: None,
                auto_manual_hold_id: None,
                auto_pending_mode_id: None,
                auto_pending_since: Instant::now(),
                last_drag_sample: None,
            });

            SetWindowLongPtrW(hwnd, GWLP_USERDATA, Box::into_raw(ctrl) as isize);
            Some(hwnd)
        }
    }

    pub fn show_flyout(&mut self) {
        unsafe {
            let mut work = RECT::default();
            let _ = SystemParametersInfoW(
                SPI_GETWORKAREA,
                0,
                Some(&mut work as *mut _ as *mut _),
                Default::default(),
            );
            let w_px = self.renderer.w_px;
            let h_px = self.renderer.h_px;
            let margin = (12.0 * self.renderer.scale) as i32;
            let x = (work.right - w_px - margin).max(work.left + margin);
            let y = (work.bottom - h_px - margin).max(work.top + margin);

            let _ = SetWindowPos(self.hwnd, HWND_TOPMOST, x, y, w_px, h_px, SWP_SHOWWINDOW);
            let _ = SetForegroundWindow(self.hwnd);
            self.visible = true;
            if let Some(a) = &self.audio {
                a.set_fast_polling(true);
                a.send(AudioCommand::ForceRefresh);
            }
            let auto_apply = self.config.lock().map(|c| c.auto_apply_on_open).unwrap_or(false);
            if auto_apply {
                self.apply_auto_mix();
            }
            let _ = InvalidateRect(self.hwnd, None, false);
        }
    }

    pub fn hide_flyout(&mut self) {
        unsafe {
            self.visible = false;
            self.focused_field = TextField::None;
            self.set_recording(None);
            self.dragging = DragTarget::None;
            self.hover_x = -100.0;
            self.hover_y = -100.0;
            let _ = ShowWindow(self.hwnd, SW_HIDE);
            if let Some(a) = &self.audio {
                a.set_fast_polling(false);
            }
        }
    }

    pub fn toggle_flyout(&mut self) {
        if self.visible {
            self.hide_flyout();
        } else {
            self.show_flyout();
        }
    }

    fn set_recording(&mut self, target: Option<HotkeyTarget>) {
        self.recording_target = target.clone();
        if let Ok(mut f) = self.recording_flag.lock() {
            *f = target.is_some();
        }
    }

    fn update_tooltip(&self) {
        let (mode_name, target_name, master_pct) = {
            let cfg = self.config.lock().ok();
            let snap = self.audio.as_ref().map(|a| a.get_snapshot()).unwrap_or_default();
            let m = cfg
                .as_ref()
                .and_then(|c| c.active_mode())
                .map(|m| m.name.clone())
                .unwrap_or_else(|| "Custom".to_string());
            let t = cfg
                .as_ref()
                .map(|c| c.wheel_target.display_name())
                .unwrap_or_else(|| "Master".to_string());
            (m, t, (snap.master_volume * 100.0).round() as u8)
        };
        if let Some(tray) = &self.tray {
            tray.update_tooltip(&format!("Fader - {mode_name} {master_pct}% (Wheel: {target_name})"));
        }
    }

    fn push_osd(&self, fb: AudioFeedback) {
        let show = self.config.lock().map(|c| c.show_osd).unwrap_or(true);
        if show {
            if let Some(osd) = &self.osd {
                osd.show(fb);
            }
        }
    }

    fn apply_mode_by_id(&mut self, id: &str) {
        self.apply_mode_internal(id, false, true);
    }

    fn apply_mode_internal(&mut self, id: &str, quiet: bool, user_initiated: bool) {
        let payload = {
            if let Ok(mut cfg) = self.config.lock() {
                if let Some(m) = cfg.modes.iter().find(|m| m.id == id).cloned() {
                    cfg.active_mode_id = Some(m.id.clone());
                    let cats = cfg.categories.clone();
                    let _ = cfg.save();
                    Some((m, cats))
                } else {
                    None
                }
            } else {
                None
            }
        };
        if let Some((mode, categories)) = payload {
            if user_initiated && self.auto_active_mode_id.is_some() {
                // Remember manual choice so auto-trigger won't fight the user until app closes.
                self.auto_manual_hold_id = self.auto_active_mode_id.clone();
            }
            if let Some(audio) = &self.audio {
                audio.send(AudioCommand::ApplyMode {
                    mode,
                    categories,
                    quiet,
                });
            }
            self.update_tooltip();
            unsafe {
                let _ = InvalidateRect(self.hwnd, None, false);
            }
        }
    }

    fn on_audio_tick(&mut self) {
        let snap = self.audio.as_ref().map(|a| a.get_snapshot()).unwrap_or_default();
        let current_keys: HashSet<String> = snap
            .apps
            .iter()
            .filter(|a| a.key != "__system__")
            .map(|a| a.key.clone())
            .collect();

        // 1. New-session enforcement: apply active mode silently to newly opened apps.
        let has_new = !self.seen_sessions.is_empty()
            && current_keys.iter().any(|k| !self.seen_sessions.contains(k));
        self.seen_sessions = current_keys;
        if has_new {
            let active = self.config.lock().ok().and_then(|c| {
                let id = c.active_mode_id.clone()?;
                let mode = c.modes.iter().find(|m| m.id == id).cloned()?;
                Some((mode, c.categories.clone()))
            });
            if let Some((mode, categories)) = active {
                if let Some(audio) = &self.audio {
                    audio.send(AudioCommand::ApplyMode {
                        mode,
                        categories,
                        quiet: true,
                    });
                }
            }
        }

        // 2. Auto-trigger mode switching with 2s debounce, return-to-previous, and manual hold.
        let (enabled, trigger_match) = {
            let Ok(cfg) = self.config.lock() else { return };
            if !cfg.auto_trigger {
                return;
            }
            let running: Vec<(String, String, String)> = snap
                .apps
                .iter()
                .filter(|a| a.key != "__system__")
                .map(|a| (a.exe_name.clone(), a.exe_path.clone(), a.display_name.clone()))
                .collect();
            let m = pick_auto_trigger(&cfg.modes, &running, &snap.foreground_exe, &cfg.categories)
                .map(|(mode, lbl)| (mode.id.clone(), mode.name.clone(), lbl));
            (cfg.auto_trigger, m)
        };
        if !enabled {
            return;
        }

        match trigger_match {
            Some((target_id, target_name, app_lbl)) => {
                // Respect user's manual override while this same trigger stays active.
                if self.auto_manual_hold_id.as_deref() == Some(target_id.as_str()) {
                    return;
                }
                if self.auto_active_mode_id.as_deref() == Some(target_id.as_str()) {
                    self.auto_pending_mode_id = None;
                    return;
                }
                if self.auto_pending_mode_id.as_deref() != Some(target_id.as_str()) {
                    self.auto_pending_mode_id = Some(target_id);
                    self.auto_pending_since = Instant::now();
                    return;
                }
                if self.auto_pending_since.elapsed() >= Duration::from_secs(2) {
                    if self.auto_active_mode_id.is_none() {
                        self.auto_prev_mode_id =
                            self.config.lock().ok().and_then(|c| c.active_mode_id.clone());
                    }
                    self.auto_active_mode_id = Some(target_id.clone());
                    self.auto_manual_hold_id = None;
                    self.auto_pending_mode_id = None;
                    self.apply_mode_internal(&target_id, true, false);
                    self.push_osd(AudioFeedback {
                        title: format!("Auto: {target_name}"),
                        subtitle: app_lbl,
                        volume: 100,
                        muted: false,
                        color: Some(COL_AMBER),
                    });
                }
            }
            None => {
                self.auto_pending_mode_id = None;
                self.auto_manual_hold_id = None;
                if self.auto_active_mode_id.is_some() {
                    self.auto_active_mode_id = None;
                    if let Some(prev_id) = self.auto_prev_mode_id.take() {
                        self.apply_mode_internal(&prev_id, true, false);
                        let prev_name = self
                            .config
                            .lock()
                            .ok()
                            .and_then(|c| c.modes.iter().find(|m| m.id == prev_id).map(|m| m.name.clone()))
                            .unwrap_or_else(|| "Previous".to_string());
                        self.push_osd(AudioFeedback {
                            title: format!("Restored: {prev_name}"),
                            subtitle: "Auto-trigger ended".to_string(),
                            volume: 100,
                            muted: false,
                            color: Some(COL_AMBER),
                        });
                    }
                }
            }
        }
    }

    fn apply_auto_mix(&mut self) {
        let snap = self.audio.as_ref().map(|a| a.get_snapshot()).unwrap_or_default();
        let (targets, ctx_lbl) = {
            let Ok(cfg) = self.config.lock() else { return };
            let running: Vec<(String, String)> = snap
                .apps
                .iter()
                .filter(|a| a.key != "__system__")
                .map(|a| (a.exe_name.clone(), a.exe_path.clone()))
                .collect();
            let ctx = current_context_key(&running, &cfg.categories);
            let mut targets = Vec::new();
            for app in &snap.apps {
                if app.key == "__system__" {
                    continue;
                }
                let cat = detect_category(&app.exe_name, &app.exe_path, &cfg.categories);
                let (vol, mute, _) = suggest_for_app(&cfg, &ctx, &app.key, cat);
                targets.push((app.key.clone(), vol, mute));
            }
            (targets, format!("Auto-Mix ({ctx})"))
        };
        if let Some(audio) = &self.audio {
            audio.send(AudioCommand::ApplyMix {
                targets,
                label: ctx_lbl,
            });
        }
    }

    fn link_apps(&mut self, src_key: &str, target_spec: &str) {
        if src_key == "__system__" {
            return;
        }
        let mut feedback = None;
        if let Ok(mut cfg) = self.config.lock() {
            if let Some(group_id) = target_spec.strip_prefix("group:") {
                // Remove src from any other group first
                for g in &mut cfg.groups {
                    if g.id != group_id {
                        g.members.retain(|m| m != src_key);
                    }
                }
                if let Some(g) = cfg.groups.iter_mut().find(|g| g.id == group_id) {
                    if !g.members.iter().any(|m| m == src_key) {
                        g.members.push(src_key.to_string());
                    }
                    let names: Vec<String> = g
                        .members
                        .iter()
                        .map(|m| resolve_friendly_name(m, ""))
                        .collect();
                    g.name = names.join(" + ");
                    feedback = Some(g.name.clone());
                }
                cfg.groups.retain(|g| g.members.len() >= 2);
            } else if let Some(dst_key) = target_spec.strip_prefix("app:") {
                if dst_key == src_key || dst_key == "__system__" {
                    return;
                }
                for g in &mut cfg.groups {
                    g.members.retain(|m| m != src_key && m != dst_key);
                }
                cfg.groups.retain(|g| g.members.len() >= 2);
                let name = format!(
                    "{} + {}",
                    resolve_friendly_name(src_key, ""),
                    resolve_friendly_name(dst_key, "")
                );
                let id = format!("grp-{}", cfg.groups.len() + 1);
                cfg.groups.push(VolumeGroup {
                    id,
                    name: name.clone(),
                    members: vec![src_key.to_string(), dst_key.to_string()],
                });
                feedback = Some(name);
            }
            let _ = cfg.save();
        }
        if let Some(name) = feedback {
            self.push_osd(AudioFeedback {
                title: "Linked slider".to_string(),
                subtitle: name,
                volume: 100,
                muted: false,
                color: Some(COL_AMBER),
            });
        }
    }

    fn flush_drag_history(&mut self) {
        let Some((key, vol, mute)) = self.last_drag_sample.take() else {
            return;
        };
        if key == "__system__" {
            return;
        }
        let snap = self.audio.as_ref().map(|a| a.get_snapshot()).unwrap_or_default();
        if let Ok(mut cfg) = self.config.lock() {
            let running: Vec<(String, String)> = snap
                .apps
                .iter()
                .filter(|a| a.key != "__system__")
                .map(|a| (a.exe_name.clone(), a.exe_path.clone()))
                .collect();
            let ctx = current_context_key(&running, &cfg.categories);
            record_usage_sample(&mut cfg, &ctx, &key, vol, mute);
            let _ = cfg.save();
        }
    }

    fn cycle_wheel_target(&mut self) {
        let snap = self.audio.as_ref().map(|a| a.get_snapshot()).unwrap_or_default();
        let next = {
            let Ok(mut cfg) = self.config.lock() else {
                return;
            };
            let mut choices = vec![WheelTarget::Master, WheelTarget::ActiveApp];
            for app in &snap.apps {
                if app.key != "__system__" {
                    choices.push(WheelTarget::App {
                        exe: app.exe_name.clone(),
                        label: app.display_name.clone(),
                    });
                }
            }
            let cur_idx = choices.iter().position(|c| *c == cfg.wheel_target);
            let next_idx = cur_idx.map(|i| (i + 1) % choices.len()).unwrap_or(0);
            let next = choices[next_idx].clone();
            cfg.wheel_target = next.clone();
            let _ = cfg.save();
            next
        };
        self.push_osd(AudioFeedback {
            title: format!("Wheel: {}", next.display_name()),
            subtitle: "Hardware volume target".to_string(),
            volume: 100,
            muted: false,
            color: Some(COL_AMBER),
        });
        self.update_tooltip();
        unsafe {
            let _ = InvalidateRect(self.hwnd, None, false);
        }
    }

    fn handle_input_action(&mut self, action: InputAction) {
        let (target, step) = {
            let Ok(cfg) = self.config.lock() else { return };
            (cfg.wheel_target.clone(), cfg.wheel_step as f32 / 100.0)
        };
        match action {
            InputAction::ToggleMixer => self.toggle_flyout(),
            InputAction::CycleMode => {
                let next_id = self.config.lock().ok().and_then(|c| c.next_mode_id());
                if let Some(id) = next_id {
                    self.apply_mode_by_id(&id);
                }
            }
            InputAction::CycleWheelTarget => self.cycle_wheel_target(),
            InputAction::ActivateModeIndex(i) => {
                let id = self
                    .config
                    .lock()
                    .ok()
                    .and_then(|c| c.modes.get(i).map(|m| m.id.clone()));
                if let Some(id) = id {
                    self.apply_mode_by_id(&id);
                }
            }
            InputAction::WheelDelta(dir) => {
                let delta = if dir > 0 { step } else { -step };
                if let Some(audio) = &self.audio {
                    match target {
                        WheelTarget::Master => audio.send(AudioCommand::AdjustMasterVolume(delta)),
                        WheelTarget::ActiveApp => {
                            audio.send(AudioCommand::AdjustForegroundVolume { delta })
                        }
                        WheelTarget::App { exe, .. } => audio.send(AudioCommand::AdjustAppVolume {
                            key: exe.to_ascii_lowercase(),
                            delta,
                        }),
                    }
                }
            }
            InputAction::WheelMute => {
                if let Some(audio) = &self.audio {
                    match target {
                        WheelTarget::Master => audio.send(AudioCommand::ToggleMasterMute),
                        WheelTarget::ActiveApp => audio.send(AudioCommand::ToggleForegroundMute),
                        WheelTarget::App { exe, .. } => audio.send(AudioCommand::ToggleAppMute {
                            key: exe.to_ascii_lowercase(),
                        }),
                    }
                }
            }
            InputAction::ActiveVolUp => {
                if let Some(audio) = &self.audio {
                    audio.send(AudioCommand::AdjustForegroundVolume { delta: step });
                }
            }
            InputAction::ActiveVolDown => {
                if let Some(audio) = &self.audio {
                    audio.send(AudioCommand::AdjustForegroundVolume { delta: -step });
                }
            }
            InputAction::ActiveMute => {
                if let Some(audio) = &self.audio {
                    audio.send(AudioCommand::ToggleForegroundMute);
                }
            }
        }
    }

    fn assign_hotkey(&mut self, target: HotkeyTarget, hk: Option<Hotkey>) {
        {
            let Ok(mut cfg) = self.config.lock() else { return };
            match target {
                HotkeyTarget::ToggleMixer => cfg.hotkeys.toggle_mixer = hk,
                HotkeyTarget::CycleMode => cfg.hotkeys.cycle_mode = hk,
                HotkeyTarget::CycleWheelTarget => cfg.hotkeys.cycle_wheel_target = hk,
                HotkeyTarget::ActiveVolUp => cfg.hotkeys.active_vol_up = hk,
                HotkeyTarget::ActiveVolDown => cfg.hotkeys.active_vol_down = hk,
                HotkeyTarget::ActiveMute => cfg.hotkeys.active_mute = hk,
                HotkeyTarget::ModeHotkey(id) => {
                    if let Some(m) = cfg.modes.iter_mut().find(|m| m.id == id) {
                        m.hotkey = hk;
                    }
                }
                HotkeyTarget::EditorHotkey => {
                    if let Some(ed) = &mut self.editor {
                        ed.hotkey = hk;
                    }
                }
            }
            let _ = cfg.save();
        }
        self.set_recording(None);
        unsafe {
            let _ = InvalidateRect(self.hwnd, None, false);
        }
    }

    fn handle_click(&mut self, x: f32, y: f32) {
        let zones = self.hit_zones.clone();
        let Some(zone) = zones.into_iter().rev().find(|z| z.rect.contains(x, y)) else {
            self.focused_field = TextField::None;
            self.set_recording(None);
            unsafe {
                let _ = InvalidateRect(self.hwnd, None, false);
            }
            return;
        };

        let mut keep_focus = false;
        let mut keep_recording = false;

        match zone.action {
            HitAction::Close => self.hide_flyout(),
            HitAction::TogglePin => self.pinned = !self.pinned,
            HitAction::SelectTab(t) => {
                self.tab = t;
                if t != Tab::Modes {
                    self.focused_field = TextField::None;
                }
            }
            HitAction::ActivateMode(id) => self.apply_mode_by_id(&id),
            HitAction::NewMode => {
                self.tab = Tab::Modes;
                self.editor = Some(ModeEditor::new_blank());
                self.focused_field = TextField::ModeName;
                keep_focus = true;
            }
            HitAction::EditMode(id) => {
                let mode = self
                    .config
                    .lock()
                    .ok()
                    .and_then(|c| c.modes.iter().find(|m| m.id == id).cloned());
                if let Some(m) = mode {
                    self.tab = Tab::Modes;
                    self.editor = Some(ModeEditor::from_mode(&m));
                    self.focused_field = TextField::None;
                }
            }
            HitAction::DuplicateMode(id) => {
                if let Ok(mut cfg) = self.config.lock() {
                    if let Some(src) = cfg.modes.iter().find(|m| m.id == id).cloned() {
                        let new_name = format!("{} Copy", src.name);
                        let new_id = cfg.unique_mode_id(&new_name);
                        cfg.modes.push(crate::config::VolumeMode {
                            id: new_id,
                            name: new_name,
                            hotkey: None,
                            ..src
                        });
                        let _ = cfg.save();
                    }
                }
            }
            HitAction::DeleteMode(id) => {
                if let Ok(mut cfg) = self.config.lock() {
                    if cfg.modes.len() > 1 {
                        cfg.modes.retain(|m| m.id != id);
                        if cfg.active_mode_id.as_deref() == Some(id.as_str()) {
                            cfg.active_mode_id = cfg.modes.first().map(|m| m.id.clone());
                        }
                        let _ = cfg.save();
                    }
                }
            }
            HitAction::SetWheelMaster => {
                if let Ok(mut cfg) = self.config.lock() {
                    cfg.wheel_target = WheelTarget::Master;
                    let _ = cfg.save();
                }
                self.update_tooltip();
            }
            HitAction::SetWheelActive => {
                if let Ok(mut cfg) = self.config.lock() {
                    cfg.wheel_target = WheelTarget::ActiveApp;
                    let _ = cfg.save();
                }
                self.update_tooltip();
            }
            HitAction::ToggleWheelApp { exe, label } => {
                if let Ok(mut cfg) = self.config.lock() {
                    if cfg.wheel_target.is_app(&exe) {
                        cfg.wheel_target = WheelTarget::Master;
                    } else {
                        cfg.wheel_target = WheelTarget::App { exe, label };
                    }
                    let _ = cfg.save();
                }
                self.update_tooltip();
            }
            HitAction::MasterMute => {
                if let Some(a) = &self.audio {
                    a.send(AudioCommand::ToggleMasterMute);
                }
            }
            HitAction::MasterSlider => {
                let frac = zone.rect.frac_x(x);
                if let Some(a) = &self.audio {
                    a.send(AudioCommand::SetMasterVolume(frac));
                }
                self.dragging = DragTarget::MasterSlider(zone.rect);
                unsafe {
                    let _ = SetCapture(self.hwnd);
                }
            }
            HitAction::AppMute(key) => {
                if let Some(a) = &self.audio {
                    a.send(AudioCommand::ToggleAppMute { key });
                }
            }
            HitAction::AppSlider(key) => {
                let frac = zone.rect.frac_x(x);
                if let Some(a) = &self.audio {
                    a.send(AudioCommand::SetAppVolume {
                        key: key.clone(),
                        volume: frac,
                    });
                }
                self.last_drag_sample = Some((key.clone(), (frac * 100.0).round() as u8, false));
                self.dragging = DragTarget::AppSlider {
                    key,
                    rect: zone.rect,
                };
                unsafe {
                    let _ = SetCapture(self.hwnd);
                }
            }
            HitAction::AppDragHandle(key) => {
                self.dragging = DragTarget::AppRow { key };
                unsafe {
                    let _ = SetCapture(self.hwnd);
                }
            }
            HitAction::CycleAppCategory { exe, path } => {
                if let Ok(mut cfg) = self.config.lock() {
                    let cur = detect_category(&exe, &path, &cfg.categories);
                    let next = cur.next();
                    cfg.categories
                        .insert(exe.to_ascii_lowercase(), next.target_tag().to_string());
                    let _ = cfg.save();
                }
            }
            HitAction::GroupMute(group_id) => {
                let keys = self.config.lock().ok().and_then(|c| {
                    c.groups
                        .iter()
                        .find(|g| g.id == group_id)
                        .map(|g| g.members.clone())
                });
                if let Some(keys) = keys {
                    if let Some(a) = &self.audio {
                        a.send(AudioCommand::ToggleGroupMute { keys });
                    }
                }
            }
            HitAction::GroupSlider(group_id) => {
                let members = self
                    .config
                    .lock()
                    .ok()
                    .and_then(|c| {
                        c.groups
                            .iter()
                            .find(|g| g.id == group_id)
                            .map(|g| g.members.clone())
                    })
                    .unwrap_or_default();
                let frac = zone.rect.frac_x(x);
                if let Some(a) = &self.audio {
                    a.send(AudioCommand::SetGroupVolume {
                        keys: members.clone(),
                        volume: frac,
                    });
                }
                self.dragging = DragTarget::GroupSlider {
                    members,
                    rect: zone.rect,
                };
                unsafe {
                    let _ = SetCapture(self.hwnd);
                }
            }
            HitAction::Ungroup(group_id) => {
                if let Ok(mut cfg) = self.config.lock() {
                    cfg.groups.retain(|g| g.id != group_id);
                    let _ = cfg.save();
                }
            }
            HitAction::ApplyAutoMix => self.apply_auto_mix(),
            HitAction::ToggleAutoApplyOnOpen => {
                if let Ok(mut cfg) = self.config.lock() {
                    cfg.auto_apply_on_open = !cfg.auto_apply_on_open;
                    let _ = cfg.save();
                }
            }
            HitAction::ResetHistory => {
                if let Ok(mut cfg) = self.config.lock() {
                    cfg.history.clear();
                    let _ = cfg.save();
                }
                self.push_osd(AudioFeedback {
                    title: "History cleared".to_string(),
                    subtitle: "Using Smart defaults".to_string(),
                    volume: 100,
                    muted: false,
                    color: Some(COL_AMBER),
                });
            }
            HitAction::ToggleAutoTrigger => {
                if let Ok(mut cfg) = self.config.lock() {
                    cfg.auto_trigger = !cfg.auto_trigger;
                    let _ = cfg.save();
                }
                self.auto_active_mode_id = None;
                self.auto_pending_mode_id = None;
                self.auto_manual_hold_id = None;
            }
            HitAction::EditorToggleTrigger(target) => {
                if let Some(ed) = &mut self.editor {
                    ed.toggle_trigger(&target);
                }
            }
            HitAction::EditorCycleTriggerMode(index) => {
                if let Some(ed) = &mut self.editor {
                    if let Some(tr) = ed.triggers.get_mut(index) {
                        tr.on = tr.on.toggle();
                    }
                }
            }
            HitAction::QuickAddToMode {
                exe,
                label,
                vol,
                mute,
            } => {
                let mut saved_name = None;
                if let Ok(mut cfg) = self.config.lock() {
                    if let Some(active_id) = cfg.active_mode_id.clone() {
                        if let Some(mode) = cfg.modes.iter_mut().find(|m| m.id == active_id) {
                            if let Some(rule) = mode
                                .rules
                                .iter_mut()
                                .find(|r| r.target.eq_ignore_ascii_case(&exe))
                            {
                                rule.volume = vol;
                                rule.mute = mute;
                                rule.label = label.clone();
                            } else {
                                mode.rules.push(crate::config::ModeRule::new(
                                    exe,
                                    label.clone(),
                                    vol,
                                    mute,
                                ));
                            }
                            saved_name = Some(mode.name.clone());
                            let _ = cfg.save();
                        }
                    }
                }
                if let Some(mn) = saved_name {
                    self.push_osd(AudioFeedback {
                        title: format!("Saved to {mn}"),
                        subtitle: format!("{label} at {vol}%"),
                        volume: vol,
                        muted: mute,
                        color: Some(COL_AMBER),
                    });
                }
            }
            HitAction::EditorTab(t) => {
                if let Some(ed) = &mut self.editor {
                    ed.tab = t;
                    ed.scroll_y = 0.0;
                }
            }
            HitAction::SelectCategory(tag) => {
                self.selected_category = tag;
                self.scroll_categories = 0.0;
            }
            HitAction::AssignAppCategory { exe, tag } => {
                if let Ok(mut cfg) = self.config.lock() {
                    cfg.categories.insert(exe.to_ascii_lowercase(), tag);
                    let _ = cfg.save();
                }
            }
            HitAction::RemoveAppCategory(exe) => {
                if let Ok(mut cfg) = self.config.lock() {
                    cfg.categories.remove(&exe.to_ascii_lowercase());
                    let _ = cfg.save();
                }
            }
            HitAction::AddCustomCategoryExe => {
                let raw = self.cat_exe_input.trim().to_string();
                if !raw.is_empty() {
                    let exe = if raw.to_ascii_lowercase().ends_with(".exe") {
                        raw.to_ascii_lowercase()
                    } else {
                        format!("{}.exe", raw.to_ascii_lowercase())
                    };
                    if let Ok(mut cfg) = self.config.lock() {
                        cfg.categories.insert(exe, self.selected_category.clone());
                        let _ = cfg.save();
                    }
                    self.cat_exe_input.clear();
                }
            }
            HitAction::EditorCancel => {
                self.editor = None;
                self.focused_field = TextField::None;
            }
            HitAction::EditorSave => {
                if let Some(ed) = self.editor.take() {
                    if let Ok(mut cfg) = self.config.lock() {
                        let new_mode = ed.into_mode(&cfg);
                        if let Some(existing) = cfg.modes.iter_mut().find(|m| m.id == new_mode.id) {
                            *existing = new_mode.clone();
                        } else {
                            cfg.modes.push(new_mode.clone());
                        }
                        cfg.active_mode_id = Some(new_mode.id.clone());
                        let _ = cfg.save();
                    }
                    self.update_tooltip();
                }
                self.focused_field = TextField::None;
            }
            HitAction::EditorFocusField(f) => {
                self.focused_field = f;
                keep_focus = true;
            }
            HitAction::EditorPickColor(c) => {
                if let Some(ed) = &mut self.editor {
                    ed.color = c;
                }
            }
            HitAction::EditorToggleSetMaster => {
                if let Some(ed) = &mut self.editor {
                    ed.set_master = !ed.set_master;
                }
            }
            HitAction::EditorMasterSlider => {
                let pct = (zone.rect.frac_x(x) * 100.0).round() as u8;
                if let Some(ed) = &mut self.editor {
                    ed.master_volume = pct;
                    ed.set_master = true;
                }
                self.dragging = DragTarget::EditorMasterSlider(zone.rect);
                unsafe {
                    let _ = SetCapture(self.hwnd);
                }
            }
            HitAction::EditorMasterMute => {
                if let Some(ed) = &mut self.editor {
                    ed.master_mute = !ed.master_mute;
                    ed.set_master = true;
                }
            }
            HitAction::EditorRecordHotkey => {
                self.set_recording(Some(HotkeyTarget::EditorHotkey));
                keep_recording = true;
            }
            HitAction::EditorClearHotkey => {
                if let Some(ed) = &mut self.editor {
                    ed.hotkey = None;
                }
            }
            HitAction::EditorCaptureCurrent => {
                let snap = self.audio.as_ref().map(|a| a.get_snapshot()).unwrap_or_default();
                if let Some(ed) = &mut self.editor {
                    ed.capture_from_apps(&snap.apps, snap.master_volume, snap.master_muted);
                }
            }
            HitAction::EditorAddRulePreset { target, label } => {
                if let Some(ed) = &mut self.editor {
                    ed.add_or_update_rule(&target, &label, 80, false);
                }
            }
            HitAction::EditorAddCustomExe => {
                if let Some(ed) = &mut self.editor {
                    let raw = ed.custom_exe_input.trim().to_string();
                    if !raw.is_empty() {
                        let target = if raw.starts_with('@')
                            || raw.to_ascii_lowercase().starts_with(SITE_PREFIX)
                            || raw.to_ascii_lowercase().ends_with(".exe")
                        {
                            raw.clone()
                        } else {
                            format!("{raw}.exe")
                        };
                        let label = resolve_friendly_name(&target, "");
                        ed.add_or_update_rule(&target, &label, 70, false);
                        ed.custom_exe_input.clear();
                    }
                }
            }
            HitAction::EditorRuleSlider(index) => {
                let pct = (zone.rect.frac_x(x) * 100.0).round() as u8;
                if let Some(ed) = &mut self.editor {
                    if let Some(rule) = ed.rules.get_mut(index) {
                        rule.volume = pct;
                        if pct > 0 {
                            rule.mute = false;
                        }
                    }
                }
                self.dragging = DragTarget::EditorRuleSlider {
                    index,
                    rect: zone.rect,
                };
                unsafe {
                    let _ = SetCapture(self.hwnd);
                }
            }
            HitAction::EditorRuleMute(index) => {
                if let Some(ed) = &mut self.editor {
                    if let Some(rule) = ed.rules.get_mut(index) {
                        rule.mute = !rule.mute;
                    }
                }
            }
            HitAction::EditorRuleDelete(index) => {
                if let Some(ed) = &mut self.editor {
                    if index < ed.rules.len() {
                        ed.rules.remove(index);
                    }
                }
            }
            HitAction::ToggleInterceptMedia => {
                if let Ok(mut cfg) = self.config.lock() {
                    cfg.intercept_media_volume = !cfg.intercept_media_volume;
                    let _ = cfg.save();
                }
            }
            HitAction::CycleScrollModifier => {
                if let Ok(mut cfg) = self.config.lock() {
                    cfg.scroll_modifier = cfg.scroll_modifier.next();
                    let _ = cfg.save();
                }
            }
            HitAction::SetWheelStep(s) => {
                if let Ok(mut cfg) = self.config.lock() {
                    cfg.wheel_step = s;
                    let _ = cfg.save();
                }
            }
            HitAction::ToggleOsd => {
                if let Ok(mut cfg) = self.config.lock() {
                    cfg.show_osd = !cfg.show_osd;
                    let _ = cfg.save();
                }
            }
            HitAction::ToggleStartup => {
                let next = {
                    let Ok(mut cfg) = self.config.lock() else { return };
                    cfg.launch_at_startup = !cfg.launch_at_startup;
                    let _ = cfg.save();
                    cfg.launch_at_startup
                };
                set_launch_at_startup(next);
            }
            HitAction::RecordHotkey(target) => {
                self.set_recording(Some(target));
                keep_recording = true;
            }
            HitAction::ClearHotkey(target) => {
                self.assign_hotkey(target, None);
            }
            HitAction::OpenConfigFile => {
                open_config_in_editor();
            }
        }

        if !keep_focus {
            self.focused_field = TextField::None;
        }
        if !keep_recording {
            self.set_recording(None);
        }
        unsafe {
            let _ = InvalidateRect(self.hwnd, None, false);
        }
    }

    fn handle_drag(&mut self, x: f32) {
        match self.dragging.clone() {
            DragTarget::None => {}
            DragTarget::MasterSlider(rect) => {
                let frac = rect.frac_x(x);
                if let Some(a) = &self.audio {
                    a.send(AudioCommand::SetMasterVolume(frac));
                }
            }
            DragTarget::AppSlider { key, rect } => {
                let frac = rect.frac_x(x);
                if let Some(a) = &self.audio {
                    a.send(AudioCommand::SetAppVolume {
                        key: key.clone(),
                        volume: frac,
                    });
                }
                self.last_drag_sample = Some((key, (frac * 100.0).round() as u8, false));
            }
            DragTarget::GroupSlider { members, rect, .. } => {
                let frac = rect.frac_x(x);
                if let Some(a) = &self.audio {
                    a.send(AudioCommand::SetGroupVolume {
                        keys: members,
                        volume: frac,
                    });
                }
            }
            DragTarget::AppRow { .. } => {
                unsafe {
                    let _ = InvalidateRect(self.hwnd, None, false);
                }
            }
            DragTarget::EditorMasterSlider(rect) => {
                let pct = (rect.frac_x(x) * 100.0).round() as u8;
                if let Some(ed) = &mut self.editor {
                    ed.master_volume = pct;
                }
                unsafe {
                    let _ = InvalidateRect(self.hwnd, None, false);
                }
            }
            DragTarget::EditorRuleSlider { index, rect } => {
                let pct = (rect.frac_x(x) * 100.0).round() as u8;
                if let Some(ed) = &mut self.editor {
                    if let Some(rule) = ed.rules.get_mut(index) {
                        rule.volume = pct;
                        if pct > 0 {
                            rule.mute = false;
                        }
                    }
                }
                unsafe {
                    let _ = InvalidateRect(self.hwnd, None, false);
                }
            }
        }
    }

    fn render(&mut self, dst_dc: HDC) {
        self.hit_zones.clear();
        self.drop_targets.clear();
        self.icon_cmds.clear();

        let cfg = self.config.lock().map(|c| c.clone()).unwrap_or_default();
        let snap = self.audio.as_ref().map(|a| a.get_snapshot()).unwrap_or_default();

        unsafe {
            let bind_rect = RECT {
                left: 0,
                top: 0,
                right: self.renderer.w_px,
                bottom: self.renderer.h_px,
            };
            let _ = self.renderer.rt.BindDC(self.renderer.mem_dc, &bind_rect);
            self.renderer.rt.BeginDraw();

            let r = &self.renderer;
            let bg = r.brush(COL_BG, 1.0);
            let band = r.brush(COL_BAND, 1.0);
            let well = r.brush(COL_WELL, 1.0);
            let hover = r.brush(COL_HOVER, 1.0);
            let line = r.brush(COL_LINE, 1.0);
            let tick = r.brush(COL_TICK, 1.0);
            let ink = r.brush(COL_INK, 1.0);
            let ink_sec = r.brush(COL_INK_SEC, 1.0);
            let ink_dim = r.brush(COL_INK_DIM, 1.0);
            let amber = r.brush(COL_AMBER, 1.0);
            let amber_soft = r.brush(COL_AMBER, 0.16);
            let red = r.brush(COL_RED, 1.0);
            let red_soft = r.brush(COL_RED, 0.16);
            let green = r.brush(COL_GREEN, 1.0);
            let cap_soft = r.brush(COL_CAP_SOFT, 1.0);

            // Outer matte graphite chassis
            r.rt.Clear(Some(&D2D1_COLOR_F {
                r: COL_BG.0 as f32 / 255.0,
                g: COL_BG.1 as f32 / 255.0,
                b: COL_BG.2 as f32 / 255.0,
                a: 1.0,
            }));
            r.fill_round(RectF::new(0.0, 0.0, WIN_W, WIN_H), RAD_WINDOW, &bg);
            r.stroke_round(RectF::new(0.5, 0.5, WIN_W - 0.5, WIN_H - 0.5), RAD_WINDOW, &line, 1.0);

            // --- Header (44px, clean wordmark, zero redundant pills) ---
            // Compact 3-fader console logo mark
            r.fill_round(RectF::new(16.0, 15.0, 19.0, 29.0), 1.0, &amber);
            r.fill_round(RectF::new(22.0, 12.0, 25.0, 29.0), 1.0, &amber);
            r.fill_round(RectF::new(28.0, 18.0, 31.0, 29.0), 1.0, &ink_sec);
            r.text("Fader", RectF::new(40.0, 10.0, 160.0, 34.0), &r.fmt_title, &ink);

            // Pin vector icon button
            let pin_r = RectF::new(WIN_W - 76.0, 8.0, WIN_W - 46.0, 36.0);
            if self.pinned {
                r.fill_round(pin_r, RAD_CTRL, &amber_soft);
            } else if pin_r.contains(self.hover_x, self.hover_y) {
                r.fill_round(pin_r, RAD_CTRL, &hover);
            }
            icon_pin(
                r,
                (pin_r.l + pin_r.r) * 0.5,
                (pin_r.t + pin_r.b) * 0.5,
                if self.pinned { &amber } else { &ink_sec },
                self.pinned,
            );
            self.hit_zones.push(HitZone {
                rect: pin_r,
                action: HitAction::TogglePin,
            });

            // Truly centered Close vector X button
            let close_r = RectF::new(WIN_W - 42.0, 8.0, WIN_W - 12.0, 36.0);
            if close_r.contains(self.hover_x, self.hover_y) {
                r.fill_round(close_r, RAD_CTRL, &red_soft);
            }
            icon_close(
                r,
                (close_r.l + close_r.r) * 0.5,
                (close_r.t + close_r.b) * 0.5,
                4.8,
                if close_r.contains(self.hover_x, self.hover_y) { &red } else { &ink_sec },
            );
            self.hit_zones.push(HitZone {
                rect: close_r,
                action: HitAction::Close,
            });

            r.hline(0.0, WIN_W, 44.0, &line, 1.0);

            // --- Hardware Scene Bank Strip (ALL modes fit cleanly, underline active, zero dots!) ---
            let bank_y = 44.0;
            let bank_h = 36.0;
            r.fill_rect(RectF::new(1.0, bank_y, WIN_W - 1.0, bank_y + bank_h), &band);

            let modes_avail_w = WIN_W - PAD_X - 44.0;
            let show_count = cfg.modes.len().min(5);
            let slot_w = (modes_avail_w / show_count.max(1) as f32).min(94.0);
            for (i, mode) in cfg.modes.iter().take(show_count).enumerate() {
                let l = PAD_X + i as f32 * slot_w;
                let mr = RectF::new(l, bank_y + 2.0, l + slot_w - 4.0, bank_y + bank_h);
                let is_active = cfg.active_mode_id.as_deref() == Some(mode.id.as_str());
                if !is_active && mr.contains(self.hover_x, self.hover_y) {
                    r.fill_round(RectF::new(mr.l, mr.t + 4.0, mr.r, mr.b - 6.0), RAD_CTRL, &hover);
                }
                let (cr, cg, cb) = parse_hex_color(&mode.color);
                let mc = r.brush((cr, cg, cb), 1.0);
                r.text(
                    &mode.name,
                    RectF::new(mr.l + 2.0, bank_y, mr.r - 2.0, bank_y + bank_h - 2.0),
                    &r.fmt_small_center,
                    if is_active { &ink } else { &ink_sec },
                );
                if is_active {
                    r.fill_rect(RectF::new(mr.l + 10.0, bank_y + bank_h - 2.5, mr.r - 10.0, bank_y + bank_h), &mc);
                }
                self.hit_zones.push(HitZone {
                    rect: mr,
                    action: HitAction::ActivateMode(mode.id.clone()),
                });
            }

            // Clean "+" vector button to create a custom mode
            let add_m_r = RectF::new(WIN_W - 40.0, bank_y + 6.0, WIN_W - 14.0, bank_y + bank_h - 6.0);
            if add_m_r.contains(self.hover_x, self.hover_y) {
                r.fill_round(add_m_r, RAD_CTRL, &hover);
            }
            icon_plus(r, (add_m_r.l + add_m_r.r) * 0.5, (add_m_r.t + add_m_r.b) * 0.5, 4.5, &ink_sec);
            self.hit_zones.push(HitZone {
                rect: add_m_r,
                action: HitAction::NewMode,
            });

            r.hline(0.0, WIN_W, bank_y + bank_h, &line, 1.0);

            // --- Flat Navigation Tabs (underline indicator, zero nested pill box!) ---
            let tab_y = bank_y + bank_h;
            let tab_h = 32.0;
            let tabs = [
                (Tab::Auto, "Auto", 42.0),
                (Tab::Mixer, "Mixer", 46.0),
                (Tab::Modes, "Modes", 50.0),
                (Tab::Categories, "Categories", 72.0),
                (Tab::Bindings, "Keys", 42.0),
            ];
            let mut tx = PAD_X;
            for (t, label, tw) in tabs {
                let tr = RectF::new(tx, tab_y, tx + tw, tab_y + tab_h);
                let active = self.tab == t;
                r.text(
                    label,
                    tr,
                    if active { &r.fmt_small_bold } else { &r.fmt_small },
                    if active { &ink } else { &ink_sec },
                );
                if active {
                    r.fill_rect(RectF::new(tr.l + 2.0, tab_y + tab_h - 2.0, tr.r - 2.0, tab_y + tab_h), &amber);
                }
                self.hit_zones.push(HitZone {
                    rect: tr,
                    action: HitAction::SelectTab(t),
                });
                tx += tw + 14.0;
            }
            r.hline(0.0, WIN_W, tab_y + tab_h, &line, 1.0);

            let content_top = tab_y + tab_h;
            let content_bot = WIN_H - 30.0;

            match self.tab {
                Tab::Auto => {
                    self.render_auto(
                        &cfg,
                        &snap,
                        content_top,
                        content_bot,
                        &band,
                        &well,
                        &hover,
                        &line,
                        &ink,
                        &ink_sec,
                        &ink_dim,
                        &amber,
                        &amber_soft,
                        &red,
                    );
                }
                Tab::Mixer => {
                    self.render_mixer(
                        &cfg,
                        &snap,
                        content_top,
                        content_bot,
                        &band,
                        &well,
                        &hover,
                        &line,
                        &tick,
                        &ink,
                        &ink_sec,
                        &ink_dim,
                        &amber,
                        &amber_soft,
                        &red,
                        &red_soft,
                        &green,
                        &cap_soft,
                    );
                }
                Tab::Modes => {
                    if self.editor.is_some() {
                        self.render_mode_editor(
                            &snap,
                            content_top,
                            content_bot,
                            &well,
                            &hover,
                            &line,
                            &tick,
                            &ink,
                            &ink_sec,
                            &amber,
                            &red,
                            &red_soft,
                            &green,
                            &cap_soft,
                        );
                    } else {
                        self.render_modes_list(
                            &cfg,
                            content_top,
                            content_bot,
                            &hover,
                            &line,
                            &ink,
                            &ink_sec,
                            &ink_dim,
                            &amber,
                            &amber_soft,
                            &red,
                            &red_soft,
                        );
                    }
                }
                Tab::Categories => {
                    self.render_categories(
                        &cfg,
                        &snap,
                        content_top,
                        content_bot,
                        &well,
                        &hover,
                        &line,
                        &ink,
                        &ink_sec,
                        &ink_dim,
                        &amber,
                        &amber_soft,
                        &red,
                        &red_soft,
                    );
                }
                Tab::Bindings => {
                    self.render_bindings(
                        &cfg,
                        content_top,
                        content_bot,
                        &well,
                        &hover,
                        &line,
                        &ink,
                        &ink_sec,
                        &amber,
                        &amber_soft,
                        &red,
                    );
                }
            }

            // --- Footer (clean hairline, friendly app name, clickable wheel status) ---
            let r = &self.renderer;
            r.hline(0.0, WIN_W, WIN_H - 30.0, &line, 1.0);
            let fg_display = if snap.foreground_exe.is_empty() {
                "No focused app".to_string()
            } else {
                format!("Focused: {}", resolve_friendly_name(&snap.foreground_exe, ""))
            };
            r.text(
                &fg_display,
                RectF::new(PAD_X, WIN_H - 28.0, 232.0, WIN_H - 2.0),
                &r.fmt_small,
                &ink_dim,
            );
            let wheel_info = format!("Wheel: {}", cfg.wheel_target.display_name());
            r.text(
                &wheel_info,
                RectF::new(232.0, WIN_H - 28.0, WIN_W - PAD_X, WIN_H - 2.0),
                &r.fmt_mono_right,
                if matches!(cfg.wheel_target, WheelTarget::Master) { &ink_sec } else { &amber },
            );

            // --- Hover Tooltip Pill (crisp brief hint on hovered button/control) ---
            if matches!(self.dragging, DragTarget::None) && self.recording_target.is_none() {
                if let Some(zone) = self
                    .hit_zones
                    .iter()
                    .rev()
                    .find(|z| z.rect.contains(self.hover_x, self.hover_y))
                {
                    if let Some(hint) = hover_hint_for(&zone.action) {
                        let est_w = (hint.len() as f32 * 6.0 + 18.0).clamp(80.0, WIN_W - 24.0);
                        let th = 22.0;
                        let cx = (zone.rect.l + zone.rect.r) * 0.5;
                        let tx = (cx - est_w * 0.5).clamp(10.0, WIN_W - est_w - 10.0);
                        let ty = if zone.rect.t > 56.0 {
                            zone.rect.t - th - 5.0
                        } else {
                            zone.rect.b + 5.0
                        };
                        let tr = RectF::new(tx, ty, tx + est_w, ty + th);
                        let tip_bg = r.brush((0x20, 0x20, 0x1D), 0.97);
                        r.fill_round(tr, 5.0, &tip_bg);
                        r.stroke_round(tr, 5.0, &amber, 0.8);
                        r.text(hint, tr, &r.fmt_small_center, &ink);
                    }
                }
            }

            let _ = self.renderer.rt.EndDraw(None, None);

            // Composite crisp native app icons on top of offscreen DC
            let s = self.renderer.scale;
            for ic in &self.icon_cmds {
                if ic.hicon != 0 {
                    let _ = DrawIconEx(
                        self.renderer.mem_dc,
                        (ic.x as f32 * s) as i32,
                        (ic.y as f32 * s) as i32,
                        HICON(ic.hicon as *mut _),
                        (ic.size as f32 * s) as i32,
                        (ic.size as f32 * s) as i32,
                        0,
                        None,
                        DI_NORMAL,
                    );
                }
            }

            self.renderer.present(dst_dc);
        }
    }

    #[allow(clippy::too_many_arguments)]
    unsafe fn render_auto(
        &mut self,
        cfg: &Config,
        snap: &AudioSnapshot,
        top: f32,
        bot: f32,
        band: &ID2D1SolidColorBrush,
        well: &ID2D1SolidColorBrush,
        hover: &ID2D1SolidColorBrush,
        line: &ID2D1SolidColorBrush,
        ink: &ID2D1SolidColorBrush,
        ink_sec: &ID2D1SolidColorBrush,
        ink_dim: &ID2D1SolidColorBrush,
        amber: &ID2D1SolidColorBrush,
        amber_soft: &ID2D1SolidColorBrush,
        red: &ID2D1SolidColorBrush,
    ) {
        let r = &self.renderer;
        let running: Vec<(String, String)> = snap
            .apps
            .iter()
            .filter(|a| a.key != "__system__")
            .map(|a| (a.exe_name.clone(), a.exe_path.clone()))
            .collect();
        let ctx = current_context_key(&running, &cfg.categories);
        let ctx_title = match ctx.as_str() {
            "comp" => "Competitive session detected",
            "story" => "Story game session detected",
            "music" => "Music session detected",
            "social" => "Social / voice session detected",
            "browser" => "Browser session detected",
            _ => "Desktop mix",
        };

        // Context header band with one-click Apply mix
        let hdr_h = 56.0;
        r.fill_rect(RectF::new(1.0, top, WIN_W - 1.0, top + hdr_h), band);
        r.text(ctx_title, RectF::new(PAD_X, top + 8.0, 290.0, top + 30.0), &r.fmt_body_bold, ink);
        let sub = format!("{} app(s) open", running.len());
        r.text(&sub, RectF::new(PAD_X, top + 28.0, 250.0, top + 46.0), &r.fmt_small, ink_dim);

        let apply_r = RectF::new(WIN_W - 118.0, top + 14.0, WIN_W - PAD_X, top + 42.0);
        r.fill_round(apply_r, RAD_CTRL, amber_soft);
        r.stroke_round(apply_r, RAD_CTRL, amber, 1.0);
        r.text("Apply mix", apply_r, &r.fmt_small_center, amber);
        self.hit_zones.push(HitZone {
            rect: apply_r,
            action: HitAction::ApplyAutoMix,
        });
        r.hline(0.0, WIN_W, top + hdr_h, line, 1.0);

        // Quick toggles row
        let opt_y = top + hdr_h;
        let opt_h = 34.0;
        let sw_r = RectF::new(PAD_X, opt_y + 8.0, PAD_X + 34.0, opt_y + 26.0);
        draw_switch(r, sw_r, cfg.auto_apply_on_open, amber, well, line, ink);
        r.text("Auto-apply on open", RectF::new(PAD_X + 42.0, opt_y, 210.0, opt_y + opt_h), &r.fmt_small, ink_sec);
        self.hit_zones.push(HitZone {
            rect: RectF::new(PAD_X, opt_y, 200.0, opt_y + opt_h),
            action: HitAction::ToggleAutoApplyOnOpen,
        });

        let rst_r = RectF::new(WIN_W - 114.0, opt_y + 6.0, WIN_W - PAD_X, opt_y + opt_h - 6.0);
        if rst_r.contains(self.hover_x, self.hover_y) {
            r.fill_round(rst_r, RAD_CTRL, hover);
        } else {
            r.stroke_round(rst_r, RAD_CTRL, line, 1.0);
        }
        r.text("Reset history", rst_r, &r.fmt_small_center, ink_sec);
        self.hit_zones.push(HitZone {
            rect: rst_r,
            action: HitAction::ResetHistory,
        });
        r.hline(PAD_X, WIN_W - PAD_X, opt_y + opt_h, line, 1.0);

        // Build sorted app list by category
        let mut items: Vec<_> = snap
            .apps
            .iter()
            .filter(|a| a.key != "__system__")
            .map(|a| {
                let cat = detect_category(&a.exe_name, &a.exe_path, &cfg.categories);
                (cat, a)
            })
            .collect();
        items.sort_by_key(|(cat, a)| (cat.sort_rank(), a.display_name.to_ascii_lowercase()));

        let list_top = opt_y + opt_h;
        let row_h = 56.0;
        let max_scroll = (items.len() as f32 * row_h - (bot - list_top)).max(0.0);
        self.scroll_auto = self.scroll_auto.clamp(0.0, max_scroll);

        r.rt.PushAxisAlignedClip(
            &D2D_RECT_F {
                left: 0.0,
                top: list_top,
                right: WIN_W,
                bottom: bot,
            },
            D2D1_ANTIALIAS_MODE_PER_PRIMITIVE,
        );

        if items.is_empty() {
            r.text(
                "Open Spotify, Discord, a browser, or a game to preview smart levels.",
                RectF::new(24.0, list_top + 48.0, WIN_W - 24.0, list_top + 88.0),
                &r.fmt_small_center,
                ink_sec,
            );
        }

        for (i, (cat, app)) in items.iter().enumerate() {
            let y = list_top + i as f32 * row_h - self.scroll_auto;
            if y + row_h < list_top || y > bot {
                continue;
            }
            let (sug_vol, sug_mute, samples) = suggest_for_app(cfg, &ctx, &app.key, *cat);

            if app.icon_raw != 0 && y + 19.0 >= list_top && y + 37.0 <= bot {
                self.icon_cmds.push(IconDrawCmd {
                    hicon: app.icon_raw,
                    x: PAD_X as i32,
                    y: (y + 20.0) as i32,
                    size: 16,
                });
            }

            r.text(
                &app.display_name,
                RectF::new(42.0, y + 6.0, 265.0, y + 28.0),
                &r.fmt_body_bold,
                ink,
            );

            // Clickable category label
            let cat_lbl = cat.label();
            let cw = (cat_lbl.len() as f32 * 6.5 + 12.0).max(52.0);
            let cat_r = RectF::new(42.0, y + 29.0, 42.0 + cw, y + 47.0);
            r.fill_round(cat_r, 4.0, well);
            r.text(cat_lbl, cat_r, &r.fmt_mono_center, ink_sec);
            if y + 29.0 >= list_top - 4.0 && y + 47.0 <= bot + 4.0 {
                self.hit_zones.push(HitZone {
                    rect: cat_r,
                    action: HitAction::CycleAppCategory {
                        exe: app.exe_name.clone(),
                        path: app.exe_path.clone(),
                    },
                });
            }

            let src_txt = if samples >= 3 {
                format!("Learned ({samples})")
            } else {
                "Smart default".to_string()
            };
            r.text(
                &src_txt,
                RectF::new(42.0 + cw + 8.0, y + 29.0, 280.0, y + 47.0),
                &r.fmt_small,
                if samples >= 3 { amber } else { ink_dim },
            );

            // Current -> Suggested readout
            let cur_lbl = if app.muted {
                "Mute".to_string()
            } else {
                format!("{}%", (app.volume * 100.0).round() as u8)
            };
            let sug_lbl = if sug_mute {
                "Mute".to_string()
            } else {
                format!("{sug_vol}%")
            };
            r.text(
                &format!("{cur_lbl} -> {sug_lbl}"),
                RectF::new(WIN_W - 134.0, y + 12.0, WIN_W - PAD_X, y + 40.0),
                &r.fmt_mono_right,
                if sug_mute { red } else { amber },
            );

            if i + 1 < items.len() {
                r.hline(42.0, WIN_W - PAD_X, y + row_h, line, 1.0);
            }
        }

        r.rt.PopAxisAlignedClip();
    }

    #[allow(clippy::too_many_arguments)]
    unsafe fn render_mixer(
        &mut self,
        cfg: &Config,
        snap: &AudioSnapshot,
        top: f32,
        bot: f32,
        band: &ID2D1SolidColorBrush,
        well: &ID2D1SolidColorBrush,
        hover: &ID2D1SolidColorBrush,
        line: &ID2D1SolidColorBrush,
        tick: &ID2D1SolidColorBrush,
        ink: &ID2D1SolidColorBrush,
        ink_sec: &ID2D1SolidColorBrush,
        ink_dim: &ID2D1SolidColorBrush,
        amber: &ID2D1SolidColorBrush,
        amber_soft: &ID2D1SolidColorBrush,
        red: &ID2D1SolidColorBrush,
        red_soft: &ID2D1SolidColorBrush,
        green: &ID2D1SolidColorBrush,
        cap_soft: &ID2D1SolidColorBrush,
    ) {
        let r = &self.renderer;

        // 1. Master Output Strip (subtle recessed band, zero border box)
        let m_h = 74.0;
        r.fill_rect(RectF::new(1.0, top, WIN_W - 1.0, top + m_h), band);

        let mute_r = RectF::new(PAD_X, top + 16.0, PAD_X + 30.0, top + 46.0);
        if snap.master_muted {
            r.fill_round(mute_r, RAD_CTRL, red_soft);
        } else if mute_r.contains(self.hover_x, self.hover_y) {
            r.fill_round(mute_r, RAD_CTRL, hover);
        }
        icon_speaker(
            r,
            (mute_r.l + mute_r.r) * 0.5,
            (mute_r.t + mute_r.b) * 0.5,
            snap.master_muted,
            if snap.master_muted { red } else { ink },
        );
        self.hit_zones.push(HitZone {
            rect: mute_r,
            action: HitAction::MasterMute,
        });

        r.text(
            "Master Output",
            RectF::new(54.0, top + 8.0, 290.0, top + 28.0),
            &r.fmt_body_bold,
            ink,
        );
        let pct_str = if snap.master_muted {
            "Muted".to_string()
        } else {
            format!("{}%", (snap.master_volume * 100.0).round() as u8)
        };
        r.text(
            &pct_str,
            RectF::new(WIN_W - 96.0, top + 6.0, WIN_W - PAD_X, top + 30.0),
            &r.fmt_hero_num,
            if snap.master_muted { red } else { ink },
        );

        let slider_r = RectF::new(54.0, top + 34.0, WIN_W - PAD_X, top + 58.0);
        draw_fader(
            r,
            slider_r,
            snap.master_volume,
            snap.master_peak,
            snap.master_muted,
            amber,
            ink,
            well,
            tick,
            red,
            green,
            amber,
            true,
        );
        self.hit_zones.push(HitZone {
            rect: slider_r,
            action: HitAction::MasterSlider,
        });

        r.hline(0.0, WIN_W, top + m_h, line, 1.0);

        // 2. Hardware Wheel Target Strip (clean inline selector, hairline below)
        let wy = top + m_h;
        let wh = 36.0;
        icon_wheel(r, PAD_X + 7.0, wy + wh * 0.5, ink_sec);
        r.text("Wheel:", RectF::new(PAD_X + 18.0, wy, PAD_X + 64.0, wy + wh), &r.fmt_small, ink_sec);

        let is_master = matches!(cfg.wheel_target, WheelTarget::Master);
        let is_active_t = matches!(cfg.wheel_target, WheelTarget::ActiveApp);

        let wm_r = RectF::new(82.0, wy + 7.0, 140.0, wy + wh - 7.0);
        if is_master {
            r.fill_round(wm_r, RAD_CTRL, amber_soft);
        } else if wm_r.contains(self.hover_x, self.hover_y) {
            r.fill_round(wm_r, RAD_CTRL, hover);
        }
        r.text("Master", wm_r, &r.fmt_small_center, if is_master { amber } else { ink_sec });
        self.hit_zones.push(HitZone {
            rect: wm_r,
            action: HitAction::SetWheelMaster,
        });

        let wa_r = RectF::new(146.0, wy + 7.0, 214.0, wy + wh - 7.0);
        if is_active_t {
            r.fill_round(wa_r, RAD_CTRL, amber_soft);
        } else if wa_r.contains(self.hover_x, self.hover_y) {
            r.fill_round(wa_r, RAD_CTRL, hover);
        }
        r.text("Focused", wa_r, &r.fmt_small_center, if is_active_t { amber } else { ink_sec });
        self.hit_zones.push(HitZone {
            rect: wa_r,
            action: HitAction::SetWheelActive,
        });

        if let WheelTarget::App { label, .. } = &cfg.wheel_target {
            let wp_r = RectF::new(222.0, wy + 7.0, WIN_W - PAD_X, wy + wh - 7.0);
            r.fill_round(wp_r, RAD_CTRL, amber_soft);
            r.text(
                &format!("{label}  ×"),
                RectF::new(wp_r.l + 8.0, wp_r.t, wp_r.r - 8.0, wp_r.b),
                &r.fmt_small_center,
                amber,
            );
            self.hit_zones.push(HitZone {
                rect: wp_r,
                action: HitAction::SetWheelMaster,
            });
        }

        r.hline(PAD_X, WIN_W - PAD_X, wy + wh, line, 1.0);

        // 3. Linked Volume Groups + Flat Hairline-Separated App Fader Strips
        let list_top = wy + wh;
        let row_h = 72.0;
        let grouped_keys: HashSet<String> = cfg
            .groups
            .iter()
            .flat_map(|g| g.members.iter().cloned())
            .collect();
        let active_groups: Vec<&VolumeGroup> = cfg
            .groups
            .iter()
            .filter(|g| g.members.iter().any(|m| snap.apps.iter().any(|a| &a.key == m)))
            .collect();
        let ungrouped_apps: Vec<_> = snap
            .apps
            .iter()
            .filter(|a| !grouped_keys.contains(&a.key))
            .collect();

        let total_rows = active_groups.len() + ungrouped_apps.len();
        let total_h = total_rows as f32 * row_h;
        let max_scroll = (total_h - (bot - list_top)).max(0.0);
        self.scroll_mixer = self.scroll_mixer.clamp(0.0, max_scroll);
        let dragging_row_key = match &self.dragging {
            DragTarget::AppRow { key } => Some(key.clone()),
            _ => None,
        };

        r.rt.PushAxisAlignedClip(
            &D2D_RECT_F {
                left: 0.0,
                top: list_top,
                right: WIN_W,
                bottom: bot,
            },
            D2D1_ANTIALIAS_MODE_PER_PRIMITIVE,
        );

        if total_rows == 0 {
            r.text(
                "No audio sessions yet. Play audio in Spotify, Discord, or a game.",
                RectF::new(24.0, list_top + 48.0, WIN_W - 24.0, list_top + 88.0),
                &r.fmt_small_center,
                ink_sec,
            );
        }

        let mut row_idx = 0usize;

        // Render linked Volume Group sliders first
        for group in &active_groups {
            let y = list_top + row_idx as f32 * row_h - self.scroll_mixer;
            row_idx += 1;
            if y + row_h < list_top || y > bot {
                continue;
            }
            let row_rect = RectF::new(PAD_X - 4.0, y + 2.0, WIN_W - PAD_X + 4.0, y + row_h - 2.0);
            let is_drop_hov = dragging_row_key.is_some() && row_rect.contains(self.hover_x, self.hover_y);
            if is_drop_hov {
                r.fill_round(row_rect, RAD_CTRL, amber_soft);
                r.stroke_round(row_rect, RAD_CTRL, amber, 1.2);
            }
            self.drop_targets.push((row_rect, format!("group:{}", group.id)));

            // Average volume / peak across active members
            let mut sum_v = 0.0f32;
            let mut max_p = 0.0f32;
            let mut count = 0usize;
            let mut all_muted = true;
            for m in &group.members {
                if let Some(a) = snap.apps.iter().find(|a| &a.key == m) {
                    sum_v += a.volume;
                    max_p = max_p.max(a.peak);
                    all_muted &= a.muted;
                    count += 1;
                }
            }
            let avg_vol = if count > 0 { sum_v / count as f32 } else { 0.0 };

            icon_wheel(r, PAD_X + 12.0, y + 24.0, amber);
            r.text(
                &group.name,
                RectF::new(50.0, y + 7.0, WIN_W - 122.0, y + 26.0),
                &r.fmt_body_bold,
                ink,
            );
            r.text(
                if is_drop_hov { "Drop to add to group" } else { "Linked group" },
                RectF::new(50.0, y + 22.0, WIN_W - 122.0, y + 36.0),
                &r.fmt_mono,
                amber,
            );

            let can_hit = y + 8.0 >= list_top - 8.0 && y + 32.0 <= bot + 8.0;
            let ug_r = RectF::new(WIN_W - 116.0, y + 8.0, WIN_W - 90.0, y + 30.0);
            if ug_r.contains(self.hover_x, self.hover_y) {
                r.fill_round(ug_r, RAD_CTRL, red_soft);
            }
            icon_close(r, (ug_r.l + ug_r.r) * 0.5, (ug_r.t + ug_r.b) * 0.5, 4.0, ink_sec);
            if can_hit {
                self.hit_zones.push(HitZone {
                    rect: ug_r,
                    action: HitAction::Ungroup(group.id.clone()),
                });
            }

            let gm_r = RectF::new(WIN_W - 86.0, y + 8.0, WIN_W - 60.0, y + 30.0);
            if all_muted {
                r.fill_round(gm_r, RAD_CTRL, red_soft);
            }
            icon_speaker(
                r,
                (gm_r.l + gm_r.r) * 0.5,
                (gm_r.t + gm_r.b) * 0.5,
                all_muted,
                if all_muted { red } else { ink_sec },
            );
            if can_hit {
                self.hit_zones.push(HitZone {
                    rect: gm_r,
                    action: HitAction::GroupMute(group.id.clone()),
                });
            }

            let vol_lbl = if all_muted {
                "Mute".to_string()
            } else {
                format!("{}%", (avg_vol * 100.0).round() as u8)
            };
            r.text(
                &vol_lbl,
                RectF::new(WIN_W - 58.0, y + 8.0, WIN_W - PAD_X, y + 30.0),
                &r.fmt_mono_right,
                if all_muted { red } else { ink },
            );

            let s_r = RectF::new(50.0, y + 38.0, WIN_W - PAD_X, y + 62.0);
            draw_fader(r, s_r, avg_vol, max_p, all_muted, amber, ink, well, tick, red, green, amber, true);
            if y + 36.0 >= list_top - 8.0 && y + 62.0 <= bot + 8.0 {
                self.hit_zones.push(HitZone {
                    rect: s_r,
                    action: HitAction::GroupSlider(group.id.clone()),
                });
            }

            if row_idx < total_rows {
                r.hline(50.0, WIN_W - PAD_X, y + row_h, line, 1.0);
            }
        }

        // Render ungrouped apps with drag-to-group handle and clickable category label
        for app in &ungrouped_apps {
            let y = list_top + row_idx as f32 * row_h - self.scroll_mixer;
            row_idx += 1;
            if y + row_h < list_top || y > bot {
                continue;
            }
            let is_bound = cfg.wheel_target.is_app(&app.exe_name);
            let is_sys = app.key == "__system__";
            let row_rect = RectF::new(PAD_X - 4.0, y + 2.0, WIN_W - PAD_X + 4.0, y + row_h - 2.0);
            let is_drop_target = !is_sys
                && dragging_row_key
                    .as_deref()
                    .map(|k| k != app.key)
                    .unwrap_or(false)
                && row_rect.contains(self.hover_x, self.hover_y);
            if is_drop_target {
                r.fill_round(row_rect, RAD_CTRL, amber_soft);
                r.stroke_round(row_rect, RAD_CTRL, amber, 1.2);
            }
            if !is_sys {
                self.drop_targets.push((row_rect, format!("app:{}", app.key)));
            }

            let can_hit = y + 8.0 >= list_top - 8.0 && y + 32.0 <= bot + 8.0;

            // Drag handle (⋮⋮) on left for non-system apps
            if !is_sys {
                let grip_r = RectF::new(4.0, y + 12.0, 20.0, y + 38.0);
                icon_grip(r, 12.0, y + 25.0, if grip_r.contains(self.hover_x, self.hover_y) { ink } else { ink_dim });
                if can_hit {
                    self.hit_zones.push(HitZone {
                        rect: grip_r,
                        action: HitAction::AppDragHandle(app.key.clone()),
                    });
                }
            }

            // Native icon (or clean vector bell for System Sounds)
            let icon_cx = 32.0;
            let icon_cy = y + 25.0;
            if app.icon_raw != 0 {
                if icon_cy - 8.0 >= list_top && icon_cy + 8.0 <= bot {
                    self.icon_cmds.push(IconDrawCmd {
                        hicon: app.icon_raw,
                        x: (icon_cx - 8.0) as i32,
                        y: (icon_cy - 8.0) as i32,
                        size: 16,
                    });
                }
            } else {
                icon_system_bell(r, icon_cx, icon_cy, ink_sec);
            }

            let title_x = 50.0;
            let name_max_r = if is_sys { WIN_W - 104.0 } else { WIN_W - 156.0 };
            r.text(
                &app.display_name,
                RectF::new(title_x, y + 7.0, name_max_r, y + 26.0),
                &r.fmt_body_bold,
                ink,
            );
            if is_drop_target {
                r.text("Drop to link sliders", RectF::new(title_x, y + 22.0, name_max_r, y + 36.0), &r.fmt_mono, amber);
            } else if !is_sys {
                let cat = detect_category(&app.exe_name, &app.exe_path, &cfg.categories);
                let meta = if app.is_foreground {
                    format!("{} · Active", cat.label())
                } else {
                    cat.label().to_string()
                };
                let mw = (meta.len() as f32 * 6.4 + 6.0).min(name_max_r - title_x);
                let mr = RectF::new(title_x, y + 22.0, title_x + mw, y + 36.0);
                r.text(
                    &meta,
                    mr,
                    &r.fmt_mono,
                    if app.is_foreground { amber } else { ink_dim },
                );
                if can_hit {
                    self.hit_zones.push(HitZone {
                        rect: mr,
                        action: HitAction::CycleAppCategory {
                            exe: app.exe_name.clone(),
                            path: app.exe_path.clone(),
                        },
                    });
                }
            }

            if !is_sys {
                let add_r = RectF::new(WIN_W - 144.0, y + 8.0, WIN_W - 120.0, y + 30.0);
                if add_r.contains(self.hover_x, self.hover_y) {
                    r.fill_round(add_r, RAD_CTRL, hover);
                }
                icon_plus(r, (add_r.l + add_r.r) * 0.5, (add_r.t + add_r.b) * 0.5, 4.0, ink_dim);
                if can_hit {
                    self.hit_zones.push(HitZone {
                        rect: add_r,
                        action: HitAction::QuickAddToMode {
                            exe: app.exe_name.clone(),
                            label: app.display_name.clone(),
                            vol: (app.volume * 100.0).round() as u8,
                            mute: app.muted,
                        },
                    });
                }

                let whl_r = RectF::new(WIN_W - 116.0, y + 8.0, WIN_W - 90.0, y + 30.0);
                if is_bound {
                    r.fill_round(whl_r, RAD_CTRL, amber_soft);
                } else if whl_r.contains(self.hover_x, self.hover_y) {
                    r.fill_round(whl_r, RAD_CTRL, hover);
                }
                icon_wheel(
                    r,
                    (whl_r.l + whl_r.r) * 0.5,
                    (whl_r.t + whl_r.b) * 0.5,
                    if is_bound { amber } else { ink_dim },
                );
                if can_hit {
                    self.hit_zones.push(HitZone {
                        rect: whl_r,
                        action: HitAction::ToggleWheelApp {
                            exe: app.exe_name.clone(),
                            label: app.display_name.clone(),
                        },
                    });
                }
            }

            let m_r = RectF::new(WIN_W - 86.0, y + 8.0, WIN_W - 60.0, y + 30.0);
            if app.muted {
                r.fill_round(m_r, RAD_CTRL, red_soft);
            } else if m_r.contains(self.hover_x, self.hover_y) {
                r.fill_round(m_r, RAD_CTRL, hover);
            }
            icon_speaker(
                r,
                (m_r.l + m_r.r) * 0.5,
                (m_r.t + m_r.b) * 0.5,
                app.muted,
                if app.muted { red } else { ink_sec },
            );
            if can_hit {
                self.hit_zones.push(HitZone {
                    rect: m_r,
                    action: HitAction::AppMute(app.key.clone()),
                });
            }

            let vol_lbl = if app.muted {
                "Mute".to_string()
            } else {
                format!("{}%", (app.volume * 100.0).round() as u8)
            };
            r.text(
                &vol_lbl,
                RectF::new(WIN_W - 58.0, y + 8.0, WIN_W - PAD_X, y + 30.0),
                &r.fmt_mono_right,
                if app.muted { red } else { ink },
            );

            let s_r = RectF::new(50.0, y + 38.0, WIN_W - PAD_X, y + 62.0);
            let fader_accent = if is_bound || app.is_foreground { amber } else { cap_soft };
            draw_fader(
                r,
                s_r,
                app.volume,
                app.peak,
                app.muted,
                fader_accent,
                ink,
                well,
                tick,
                red,
                green,
                amber,
                true,
            );
            if y + 36.0 >= list_top - 8.0 && y + 62.0 <= bot + 8.0 {
                self.hit_zones.push(HitZone {
                    rect: s_r,
                    action: HitAction::AppSlider(app.key.clone()),
                });
            }

            if row_idx < total_rows {
                r.hline(50.0, WIN_W - PAD_X, y + row_h, line, 1.0);
            }
        }

        r.rt.PopAxisAlignedClip();
    }

    #[allow(clippy::too_many_arguments)]
    unsafe fn render_modes_list(
        &mut self,
        cfg: &Config,
        top: f32,
        bot: f32,
        hover: &ID2D1SolidColorBrush,
        line: &ID2D1SolidColorBrush,
        ink: &ID2D1SolidColorBrush,
        ink_sec: &ID2D1SolidColorBrush,
        ink_dim: &ID2D1SolidColorBrush,
        amber: &ID2D1SolidColorBrush,
        amber_soft: &ID2D1SolidColorBrush,
        red: &ID2D1SolidColorBrush,
        red_soft: &ID2D1SolidColorBrush,
    ) {
        let r = &self.renderer;
        r.text(
            "Volume modes",
            RectF::new(PAD_X, top + 8.0, 240.0, top + 36.0),
            &r.fmt_body_bold,
            ink,
        );
        let new_r = RectF::new(WIN_W - 116.0, top + 10.0, WIN_W - PAD_X, top + 36.0);
        r.fill_round(new_r, RAD_CTRL, amber_soft);
        r.stroke_round(new_r, RAD_CTRL, amber, 1.0);
        r.text("New mode", new_r, &r.fmt_small_center, amber);
        self.hit_zones.push(HitZone {
            rect: new_r,
            action: HitAction::NewMode,
        });
        r.hline(0.0, WIN_W, top + 44.0, line, 1.0);

        let list_top = top + 44.0;
        let row_h = 74.0;
        let max_scroll = (cfg.modes.len() as f32 * row_h - (bot - list_top)).max(0.0);
        self.scroll_modes = self.scroll_modes.clamp(0.0, max_scroll);

        r.rt.PushAxisAlignedClip(
            &D2D_RECT_F {
                left: 0.0,
                top: list_top,
                right: WIN_W,
                bottom: bot,
            },
            D2D1_ANTIALIAS_MODE_PER_PRIMITIVE,
        );

        for (i, mode) in cfg.modes.iter().enumerate() {
            let y = list_top + i as f32 * row_h - self.scroll_modes;
            if y + row_h < list_top || y > bot {
                continue;
            }
            let is_active = cfg.active_mode_id.as_deref() == Some(mode.id.as_str());
            let (cr, cg, cb) = parse_hex_color(&mode.color);
            let mc = r.brush((cr, cg, cb), 1.0);

            // Subtle active marker bar (3px vertical console LED indicator)
            if is_active {
                r.fill_rect(RectF::new(0.0, y + 12.0, 3.0, y + row_h - 12.0), &mc);
            }

            r.text(
                &mode.name,
                RectF::new(PAD_X, y + 10.0, 210.0, y + 32.0),
                &r.fmt_body_bold,
                if is_active { ink } else { ink_sec },
            );

            // Monospace shortcut keycap
            if let Some(hk) = &mode.hotkey {
                if hk.vk != 0 {
                    let hk_txt = hk.display();
                    let kw = (hk_txt.len() as f32 * 6.8 + 12.0).max(52.0);
                    let kr = RectF::new(PAD_X, y + 34.0, PAD_X + kw, y + 52.0);
                    r.stroke_round(kr, 4.0, line, 1.0);
                    r.text(&hk_txt, kr, &r.fmt_mono_center, ink_dim);
                }
            }

            // Plain readable rule summary (no middle-dot soup!)
            let summary: String = mode
                .rules
                .iter()
                .take(3)
                .map(|ru| {
                    let lbl = if ru.target == TARGET_ACTIVE {
                        "Active".to_string()
                    } else if ru.target == TARGET_OTHERS {
                        "Others".to_string()
                    } else {
                        ru.display_label()
                    };
                    if ru.mute {
                        format!("{lbl} Mute")
                    } else {
                        format!("{lbl} {}%", ru.volume)
                    }
                })
                .collect::<Vec<_>>()
                .join(", ");
            let sum_x = if mode.hotkey.as_ref().map(|h| h.vk != 0).unwrap_or(false) {
                PAD_X + 86.0
            } else {
                PAD_X
            };
            r.text(
                &summary,
                RectF::new(sum_x, y + 34.0, WIN_W - PAD_X, y + 54.0),
                &r.fmt_small,
                ink_dim,
            );

            // Right action cluster: Apply / Edit pencil / Duplicate / Trash
            let apply_r = RectF::new(WIN_W - 180.0, y + 10.0, WIN_W - 116.0, y + 32.0);
            if is_active {
                r.fill_round(apply_r, RAD_CTRL, amber_soft);
                r.text("Active", apply_r, &r.fmt_small_center, amber);
            } else {
                if apply_r.contains(self.hover_x, self.hover_y) {
                    r.fill_round(apply_r, RAD_CTRL, hover);
                } else {
                    r.stroke_round(apply_r, RAD_CTRL, line, 1.0);
                }
                r.text("Apply", apply_r, &r.fmt_small_center, ink);
            }
            self.hit_zones.push(HitZone {
                rect: apply_r,
                action: HitAction::ActivateMode(mode.id.clone()),
            });

            let edit_r = RectF::new(WIN_W - 108.0, y + 10.0, WIN_W - 82.0, y + 32.0);
            if edit_r.contains(self.hover_x, self.hover_y) {
                r.fill_round(edit_r, RAD_CTRL, hover);
            }
            icon_pencil(r, (edit_r.l + edit_r.r) * 0.5, (edit_r.t + edit_r.b) * 0.5, ink_sec);
            self.hit_zones.push(HitZone {
                rect: edit_r,
                action: HitAction::EditMode(mode.id.clone()),
            });

            let dup_r = RectF::new(WIN_W - 76.0, y + 10.0, WIN_W - 50.0, y + 32.0);
            if dup_r.contains(self.hover_x, self.hover_y) {
                r.fill_round(dup_r, RAD_CTRL, hover);
            }
            icon_copy(r, (dup_r.l + dup_r.r) * 0.5, (dup_r.t + dup_r.b) * 0.5, ink_sec);
            self.hit_zones.push(HitZone {
                rect: dup_r,
                action: HitAction::DuplicateMode(mode.id.clone()),
            });

            let del_r = RectF::new(WIN_W - 44.0, y + 10.0, WIN_W - PAD_X, y + 32.0);
            let del_hov = del_r.contains(self.hover_x, self.hover_y) && cfg.modes.len() > 1;
            if del_hov {
                r.fill_round(del_r, RAD_CTRL, red_soft);
            }
            icon_trash(
                r,
                (del_r.l + del_r.r) * 0.5,
                (del_r.t + del_r.b) * 0.5,
                if del_hov { red } else { ink_dim },
            );
            if cfg.modes.len() > 1 {
                self.hit_zones.push(HitZone {
                    rect: del_r,
                    action: HitAction::DeleteMode(mode.id.clone()),
                });
            }

            if i + 1 < cfg.modes.len() {
                r.hline(PAD_X, WIN_W - PAD_X, y + row_h, line, 1.0);
            }
        }

        r.rt.PopAxisAlignedClip();
    }

    #[allow(clippy::too_many_arguments)]
    unsafe fn render_categories(
        &mut self,
        cfg: &Config,
        snap: &AudioSnapshot,
        top: f32,
        bot: f32,
        well: &ID2D1SolidColorBrush,
        hover: &ID2D1SolidColorBrush,
        line: &ID2D1SolidColorBrush,
        ink: &ID2D1SolidColorBrush,
        ink_sec: &ID2D1SolidColorBrush,
        ink_dim: &ID2D1SolidColorBrush,
        amber: &ID2D1SolidColorBrush,
        amber_soft: &ID2D1SolidColorBrush,
        red: &ID2D1SolidColorBrush,
        red_soft: &ID2D1SolidColorBrush,
    ) {
        let r = &self.renderer;
        let cats = [
            (TARGET_GAME_COMP, "Comp"),
            (TARGET_GAME_STORY, "Story"),
            (TARGET_MUSIC, "Music"),
            (TARGET_SOCIAL, "Social"),
            (TARGET_CHATTING, "Chatting"),
            (TARGET_BROWSER, "Browser"),
        ];

        // Category selector strip
        let mut px = PAD_X;
        let py = top + 10.0;
        for (tag, short) in cats {
            let pw = (short.len() as f32 * 6.8 + 16.0).max(52.0);
            let pr = RectF::new(px, py, px + pw, py + 24.0);
            let active = self.selected_category.eq_ignore_ascii_case(tag);
            if active {
                r.fill_round(pr, RAD_CTRL, amber_soft);
                r.stroke_round(pr, RAD_CTRL, amber, 1.0);
            } else if pr.contains(self.hover_x, self.hover_y) {
                r.fill_round(pr, RAD_CTRL, hover);
            } else {
                r.stroke_round(pr, RAD_CTRL, line, 1.0);
            }
            r.text(short, pr, &r.fmt_small_center, if active { amber } else { ink_sec });
            self.hit_zones.push(HitZone {
                rect: pr,
                action: HitAction::SelectCategory(tag.to_string()),
            });
            px += pw + 5.0;
        }

        // Custom app.exe input to add directly to selected category
        let in_y = py + 34.0;
        let focused = self.focused_field == TextField::CategoryExe;
        let in_r = RectF::new(PAD_X, in_y, WIN_W - 76.0, in_y + 28.0);
        r.fill_round(in_r, RAD_CTRL, well);
        r.stroke_round(in_r, RAD_CTRL, if focused { amber } else { line }, 1.0);
        let in_txt = if self.cat_exe_input.is_empty() && !focused {
            "Add app (e.g. discord.exe or cs2.exe)".to_string()
        } else if focused {
            format!("{}|", self.cat_exe_input)
        } else {
            self.cat_exe_input.clone()
        };
        r.text(
            &in_txt,
            RectF::new(in_r.l + 10.0, in_r.t, in_r.r - 10.0, in_r.b),
            &r.fmt_mono,
            if self.cat_exe_input.is_empty() && !focused { ink_dim } else { ink },
        );
        self.hit_zones.push(HitZone {
            rect: in_r,
            action: HitAction::EditorFocusField(TextField::CategoryExe),
        });

        let add_r = RectF::new(WIN_W - 70.0, in_y, WIN_W - PAD_X, in_y + 28.0);
        r.fill_round(add_r, RAD_CTRL, amber_soft);
        r.stroke_round(add_r, RAD_CTRL, amber, 1.0);
        r.text("Add", add_r, &r.fmt_small_center, amber);
        self.hit_zones.push(HitZone {
            rect: add_r,
            action: HitAction::AddCustomCategoryExe,
        });

        // Quick-add currently running apps
        let mut qx = PAD_X;
        let qy = in_y + 34.0;
        let mut shown = 0usize;
        for app in &snap.apps {
            if app.key == "__system__" || shown >= 4 {
                continue;
            }
            let cur = detect_category(&app.exe_name, &app.exe_path, &cfg.categories);
            if cur.target_tag().eq_ignore_ascii_case(&self.selected_category) {
                continue;
            }
            let w = (app.display_name.len() as f32 * 6.3 + 22.0).clamp(62.0, 126.0);
            if qx + w > WIN_W - PAD_X {
                break;
            }
            let qr = RectF::new(qx, qy, qx + w, qy + 22.0);
            r.stroke_round(qr, RAD_CTRL, line, 1.0);
            r.text(&format!("+ {}", app.display_name), qr, &r.fmt_small_center, ink_sec);
            self.hit_zones.push(HitZone {
                rect: qr,
                action: HitAction::AssignAppCategory {
                    exe: app.exe_name.clone(),
                    tag: self.selected_category.clone(),
                },
            });
            qx += w + 5.0;
            shown += 1;
        }

        let list_top = if shown > 0 { qy + 30.0 } else { in_y + 38.0 };
        r.hline(PAD_X, WIN_W - PAD_X, list_top, line, 1.0);

        let sel_cat = AppCategory::from_tag(&self.selected_category).unwrap_or(AppCategory::Social);
        let custom_items: Vec<String> = cfg
            .categories
            .iter()
            .filter(|(_, tag)| tag.eq_ignore_ascii_case(&self.selected_category))
            .map(|(exe, _)| exe.clone())
            .collect();
        let builtin_items = builtin_exes(sel_cat);

        let mut rows: Vec<(String, bool)> = Vec::new();
        for exe in custom_items {
            rows.push((exe, true));
        }
        for &exe in builtin_items {
            let overridden_elsewhere = cfg
                .categories
                .get(&exe.to_ascii_lowercase())
                .map(|t| !t.eq_ignore_ascii_case(&self.selected_category))
                .unwrap_or(false);
            if !overridden_elsewhere && !rows.iter().any(|(e, _)| e.eq_ignore_ascii_case(exe)) {
                rows.push((exe.to_string(), false));
            }
        }

        let row_h = 34.0;
        let max_scroll = (rows.len() as f32 * row_h - (bot - list_top - 4.0)).max(0.0);
        self.scroll_categories = self.scroll_categories.clamp(0.0, max_scroll);

        r.rt.PushAxisAlignedClip(
            &D2D_RECT_F {
                left: 0.0,
                top: list_top + 1.0,
                right: WIN_W,
                bottom: bot,
            },
            D2D1_ANTIALIAS_MODE_PER_PRIMITIVE,
        );

        if rows.is_empty() {
            r.text(
                "No apps assigned yet. Add one above.",
                RectF::new(PAD_X, list_top + 24.0, WIN_W - PAD_X, list_top + 52.0),
                &r.fmt_small_center,
                ink_dim,
            );
        }

        for (i, (exe, is_custom)) in rows.iter().enumerate() {
            let y = list_top + 4.0 + i as f32 * row_h - self.scroll_categories;
            if y + row_h < list_top || y > bot {
                continue;
            }
            let friendly = resolve_friendly_name(exe, "");
            r.text(
                &friendly,
                RectF::new(PAD_X, y, 220.0, y + row_h),
                if *is_custom { &r.fmt_body_bold } else { &r.fmt_body },
                if *is_custom { ink } else { ink_sec },
            );
            r.text(
                exe,
                RectF::new(210.0, y, WIN_W - 60.0, y + row_h),
                &r.fmt_mono,
                ink_dim,
            );
            if *is_custom {
                let del_r = RectF::new(WIN_W - 42.0, y + 6.0, WIN_W - PAD_X, y + row_h - 6.0);
                let hov = del_r.contains(self.hover_x, self.hover_y);
                if hov {
                    r.fill_round(del_r, RAD_CTRL, red_soft);
                }
                icon_close(r, (del_r.l + del_r.r) * 0.5, (del_r.t + del_r.b) * 0.5, 3.8, if hov { red } else { ink_sec });
                if y + 6.0 >= list_top - 4.0 && y + row_h <= bot + 4.0 {
                    self.hit_zones.push(HitZone {
                        rect: del_r,
                        action: HitAction::RemoveAppCategory(exe.clone()),
                    });
                }
            } else {
                r.text("built-in", RectF::new(WIN_W - 76.0, y, WIN_W - PAD_X, y + row_h), &r.fmt_mono_right, ink_dim);
            }
            if i + 1 < rows.len() {
                r.hline(PAD_X, WIN_W - PAD_X, y + row_h, line, 1.0);
            }
        }

        r.rt.PopAxisAlignedClip();
    }

    #[allow(clippy::too_many_arguments)]
    unsafe fn render_mode_editor(
        &mut self,
        snap: &AudioSnapshot,
        top: f32,
        bot: f32,
        well: &ID2D1SolidColorBrush,
        hover: &ID2D1SolidColorBrush,
        line: &ID2D1SolidColorBrush,
        tick: &ID2D1SolidColorBrush,
        ink: &ID2D1SolidColorBrush,
        ink_sec: &ID2D1SolidColorBrush,
        amber: &ID2D1SolidColorBrush,
        red: &ID2D1SolidColorBrush,
        red_soft: &ID2D1SolidColorBrush,
        green: &ID2D1SolidColorBrush,
        cap_soft: &ID2D1SolidColorBrush,
    ) {
        let Some(ed) = self.editor.clone() else { return };
        let r = &self.renderer;
        let (cr, cg, cb) = parse_hex_color(&ed.color);
        let mc = r.brush((cr, cg, cb), 1.0);
        let mc_soft = r.brush((cr, cg, cb), 0.18);

        // Header bar
        r.text(
            if ed.is_new { "New mode" } else { "Edit mode" },
            RectF::new(PAD_X, top + 8.0, 150.0, top + 34.0),
            &r.fmt_body_bold,
            ink,
        );
        let cancel_r = RectF::new(WIN_W - 148.0, top + 8.0, WIN_W - 90.0, top + 34.0);
        if cancel_r.contains(self.hover_x, self.hover_y) {
            r.fill_round(cancel_r, RAD_CTRL, hover);
        }
        r.text("Cancel", cancel_r, &r.fmt_small_center, ink_sec);
        self.hit_zones.push(HitZone {
            rect: cancel_r,
            action: HitAction::EditorCancel,
        });

        let save_r = RectF::new(WIN_W - 84.0, top + 8.0, WIN_W - PAD_X, top + 34.0);
        r.fill_round(save_r, RAD_CTRL, &mc_soft);
        r.stroke_round(save_r, RAD_CTRL, &mc, 1.0);
        r.text("Save", save_r, &r.fmt_small_center, ink);
        self.hit_zones.push(HitZone {
            rect: save_r,
            action: HitAction::EditorSave,
        });

        // Basic / Advanced sub-tabs (clean underline)
        let sub_y = top + 38.0;
        let sub_h = 26.0;
        for (i, (et, lbl)) in [(EditorTab::Basic, "Basic"), (EditorTab::Advanced, "Advanced")].iter().enumerate() {
            let sr = RectF::new(PAD_X + i as f32 * 82.0, sub_y, PAD_X + i as f32 * 82.0 + 72.0, sub_y + sub_h);
            let active = ed.tab == *et;
            r.text(lbl, sr, if active { &r.fmt_small_bold } else { &r.fmt_small }, if active { ink } else { ink_sec });
            if active {
                r.fill_rect(RectF::new(sr.l + 4.0, sub_y + sub_h - 2.0, sr.r - 4.0, sub_y + sub_h), &mc);
            }
            self.hit_zones.push(HitZone {
                rect: sr,
                action: HitAction::EditorTab(*et),
            });
        }
        r.hline(PAD_X, WIN_W - PAD_X, sub_y + sub_h, line, 1.0);

        let body_y = sub_y + sub_h + 10.0;
        let rules_top = if ed.tab == EditorTab::Basic {
            // --- BASIC: Simple, casual mode setup ---
            let name_r = RectF::new(PAD_X, body_y, WIN_W - PAD_X, body_y + 30.0);
            let name_focused = self.focused_field == TextField::ModeName;
            r.fill_round(name_r, RAD_CTRL, well);
            r.stroke_round(name_r, RAD_CTRL, if name_focused { &mc } else { line }, 1.0);
            let display_name = if name_focused { format!("{}|", ed.name) } else { ed.name.clone() };
            r.text(&display_name, RectF::new(name_r.l + 10.0, name_r.t, name_r.r - 10.0, name_r.b), &r.fmt_body, ink);
            self.hit_zones.push(HitZone {
                rect: name_r,
                action: HitAction::EditorFocusField(TextField::ModeName),
            });

            let col_y = body_y + 38.0;
            for (i, hex) in MODE_COLORS.iter().enumerate() {
                let cx = PAD_X + 9.0 + i as f32 * 24.0;
                let cy = col_y + 13.0;
                let (sr, sg, sb) = parse_hex_color(hex);
                let sw = r.brush((sr, sg, sb), 1.0);
                r.fill_circle(cx, cy, 7.0, &sw);
                if ed.color.eq_ignore_ascii_case(hex) {
                    r.stroke_circle(cx, cy, 10.0, ink, 1.3);
                }
                self.hit_zones.push(HitZone {
                    rect: RectF::new(cx - 10.0, col_y + 2.0, cx + 10.0, col_y + 24.0),
                    action: HitAction::EditorPickColor((*hex).to_string()),
                });
            }

            let cap_r = RectF::new(WIN_W - 166.0, col_y, WIN_W - PAD_X, col_y + 26.0);
            r.fill_round(cap_r, RAD_CTRL, if cap_r.contains(self.hover_x, self.hover_y) { hover } else { well });
            r.stroke_round(cap_r, RAD_CTRL, line, 1.0);
            r.text("Capture current mix", cap_r, &r.fmt_small_center, ink);
            self.hit_zones.push(HitZone {
                rect: cap_r,
                action: HitAction::EditorCaptureCurrent,
            });

            // Quick-add currently open apps
            let mut qx = PAD_X;
            let qy = col_y + 34.0;
            let mut shown = 0usize;
            for app in &snap.apps {
                if app.key == "__system__" || shown >= 4 {
                    continue;
                }
                if ed.rules.iter().any(|ru| ru.target.eq_ignore_ascii_case(&app.exe_name)) {
                    continue;
                }
                let w = (app.display_name.len() as f32 * 6.4 + 22.0).clamp(62.0, 128.0);
                if qx + w > WIN_W - PAD_X {
                    break;
                }
                let qr = RectF::new(qx, qy, qx + w, qy + 22.0);
                r.stroke_round(qr, RAD_CTRL, line, 1.0);
                r.text(&format!("+ {}", app.display_name), qr, &r.fmt_small_center, ink_sec);
                self.hit_zones.push(HitZone {
                    rect: qr,
                    action: HitAction::EditorAddRulePreset {
                        target: app.exe_name.clone(),
                        label: app.display_name.clone(),
                    },
                });
                qx += w + 5.0;
                shown += 1;
            }
            if shown > 0 { qy + 30.0 } else { col_y + 36.0 }
        } else {
            // --- ADVANCED: Hotkey, Master override, Auto-triggers, Categories & site: rules ---
            let rec_active = self.recording_target == Some(HotkeyTarget::EditorHotkey);
            r.text("Hotkey", RectF::new(PAD_X, body_y, 70.0, body_y + 28.0), &r.fmt_small, ink_sec);
            let hk_r = RectF::new(82.0, body_y, WIN_W - 46.0, body_y + 28.0);
            r.fill_round(hk_r, RAD_CTRL, if rec_active { &mc_soft } else { well });
            r.stroke_round(hk_r, RAD_CTRL, if rec_active { &mc } else { line }, 1.0);
            let hk_label = if rec_active {
                "Press key...".to_string()
            } else {
                ed.hotkey.as_ref().map(|h| h.display()).unwrap_or_else(|| "Set hotkey".to_string())
            };
            r.text(&hk_label, hk_r, &r.fmt_mono_center, if rec_active { &mc } else { ink });
            self.hit_zones.push(HitZone {
                rect: hk_r,
                action: HitAction::EditorRecordHotkey,
            });
            let hk_clr = RectF::new(WIN_W - 42.0, body_y, WIN_W - PAD_X, body_y + 28.0);
            if hk_clr.contains(self.hover_x, self.hover_y) {
                r.fill_round(hk_clr, RAD_CTRL, red_soft);
            }
            icon_close(r, (hk_clr.l + hk_clr.r) * 0.5, (hk_clr.t + hk_clr.b) * 0.5, 4.0, ink_sec);
            self.hit_zones.push(HitZone {
                rect: hk_clr,
                action: HitAction::EditorClearHotkey,
            });

            // Master volume override
            let mst_y = body_y + 36.0;
            let sw_r = RectF::new(PAD_X, mst_y + 6.0, PAD_X + 34.0, mst_y + 24.0);
            draw_switch(r, sw_r, ed.set_master, &mc, well, line, ink);
            r.text("Master", RectF::new(PAD_X + 42.0, mst_y, 110.0, mst_y + 30.0), &r.fmt_small_bold, if ed.set_master { ink } else { ink_sec });
            self.hit_zones.push(HitZone {
                rect: RectF::new(PAD_X, mst_y, 108.0, mst_y + 30.0),
                action: HitAction::EditorToggleSetMaster,
            });

            let m_slider = RectF::new(116.0, mst_y + 6.0, WIN_W - 92.0, mst_y + 24.0);
            let master_disabled = !ed.set_master;
            draw_fader(
                r,
                m_slider,
                ed.master_volume as f32 / 100.0,
                0.0,
                ed.master_mute,
                if master_disabled { tick } else { &mc },
                if master_disabled { ink_sec } else { ink },
                well,
                tick,
                red,
                green,
                amber,
                false,
            );
            self.hit_zones.push(HitZone {
                rect: m_slider,
                action: HitAction::EditorMasterSlider,
            });

            let mm_r = RectF::new(WIN_W - 86.0, mst_y + 4.0, WIN_W - 60.0, mst_y + 26.0);
            icon_speaker(r, (mm_r.l + mm_r.r) * 0.5, (mm_r.t + mm_r.b) * 0.5, ed.master_mute, if ed.master_mute { red } else { ink_sec });
            self.hit_zones.push(HitZone {
                rect: mm_r,
                action: HitAction::EditorMasterMute,
            });
            let ed_master_lbl = if ed.master_mute { "Mute".to_string() } else { format!("{}%", ed.master_volume) };
            r.text(&ed_master_lbl, RectF::new(WIN_W - 58.0, mst_y, WIN_W - PAD_X, mst_y + 30.0), &r.fmt_mono_right, if ed.master_mute { red } else { ink });

            // Auto-triggers
            let tr_y = mst_y + 36.0;
            r.text("Trigger:", RectF::new(PAD_X, tr_y, PAD_X + 52.0, tr_y + 22.0), &r.fmt_mono, ink_sec);
            let mut tx = PAD_X + 56.0;
            for (t_tag, lbl) in [
                (TARGET_GAME_COMP, "Comp"),
                (TARGET_GAME_STORY, "Story"),
                (TARGET_MUSIC, "Music"),
                (TARGET_SOCIAL, "Social"),
                (TARGET_CHATTING, "Chat"),
            ] {
                let active_idx = ed.triggers.iter().position(|t| t.target.eq_ignore_ascii_case(t_tag));
                let label = match active_idx {
                    Some(i) => format!("{}:{}", lbl, if ed.triggers[i].on == crate::config::TriggerOn::Running { "R" } else { "F" }),
                    None => lbl.to_string(),
                };
                let tw = (label.len() as f32 * 6.5 + 12.0).max(44.0);
                if tx + tw > WIN_W - PAD_X {
                    break;
                }
                let tr_r = RectF::new(tx, tr_y, tx + tw, tr_y + 22.0);
                if active_idx.is_some() {
                    r.fill_round(tr_r, RAD_CTRL, &mc_soft);
                    r.stroke_round(tr_r, RAD_CTRL, &mc, 1.0);
                } else {
                    r.stroke_round(tr_r, RAD_CTRL, line, 1.0);
                }
                r.text(&label, tr_r, &r.fmt_mono_center, if active_idx.is_some() { ink } else { ink_sec });
                self.hit_zones.push(HitZone {
                    rect: tr_r,
                    action: match active_idx {
                        Some(i) => HitAction::EditorCycleTriggerMode(i),
                        None => HitAction::EditorToggleTrigger(t_tag.to_string()),
                    },
                });
                tx += tw + 5.0;
            }

            // Custom app / site: rule input
            let add_y = tr_y + 30.0;
            let exe_focused = self.focused_field == TextField::CustomRuleExe;
            let exe_r = RectF::new(PAD_X, add_y, WIN_W - 64.0, add_y + 26.0);
            r.fill_round(exe_r, RAD_CTRL, well);
            r.stroke_round(exe_r, RAD_CTRL, if exe_focused { &mc } else { line }, 1.0);
            let exe_txt = if ed.custom_exe_input.is_empty() && !exe_focused {
                "app.exe or site:youtube".to_string()
            } else if exe_focused {
                format!("{}|", ed.custom_exe_input)
            } else {
                ed.custom_exe_input.clone()
            };
            r.text(&exe_txt, RectF::new(exe_r.l + 8.0, exe_r.t, exe_r.r - 8.0, exe_r.b), &r.fmt_mono, if ed.custom_exe_input.is_empty() && !exe_focused { ink_sec } else { ink });
            self.hit_zones.push(HitZone {
                rect: exe_r,
                action: HitAction::EditorFocusField(TextField::CustomRuleExe),
            });
            let add_btn = RectF::new(WIN_W - 58.0, add_y, WIN_W - PAD_X, add_y + 26.0);
            r.fill_round(add_btn, RAD_CTRL, &mc_soft);
            r.text("Add", add_btn, &r.fmt_small_center, ink);
            self.hit_zones.push(HitZone {
                rect: add_btn,
                action: HitAction::EditorAddCustomExe,
            });

            // Category & website quick chips
            let cat_y = add_y + 32.0;
            let quick_cats = [
                (TARGET_ACTIVE, "@active"),
                (TARGET_OTHERS, "@others"),
                (TARGET_GAME_COMP, "@comp"),
                (TARGET_GAME_STORY, "@story"),
                (TARGET_MUSIC, "@music"),
                (TARGET_SOCIAL, "@social"),
                (TARGET_CHATTING, "@chat"),
                (TARGET_BROWSER, "@web"),
                ("site:youtube", "YouTube"),
            ];
            let mut cx = PAD_X;
            let mut cy = cat_y;
            for (target, short_lbl) in quick_cats {
                let cw = (short_lbl.len() as f32 * 6.4 + 12.0).max(44.0);
                if cx + cw > WIN_W - PAD_X {
                    cx = PAD_X;
                    cy += 26.0;
                }
                let qr = RectF::new(cx, cy, cx + cw, cy + 22.0);
                r.stroke_round(qr, RAD_CTRL, line, 1.0);
                r.text(short_lbl, qr, &r.fmt_mono_center, ink_sec);
                self.hit_zones.push(HitZone {
                    rect: qr,
                    action: HitAction::EditorAddRulePreset {
                        target: target.to_string(),
                        label: short_lbl.to_string(),
                    },
                });
                cx += cw + 5.0;
            }
            cy + 30.0
        };
        r.hline(PAD_X, WIN_W - PAD_X, rules_top - 2.0, line, 1.0);
        let row_h = 54.0;
        let max_scroll = (ed.rules.len() as f32 * row_h - (bot - rules_top)).max(0.0);
        let scroll_y = ed.scroll_y.clamp(0.0, max_scroll);
        if let Some(em) = &mut self.editor {
            em.scroll_y = scroll_y;
        }

        r.rt.PushAxisAlignedClip(
            &D2D_RECT_F {
                left: 0.0,
                top: rules_top,
                right: WIN_W,
                bottom: bot,
            },
            D2D1_ANTIALIAS_MODE_PER_PRIMITIVE,
        );

        for (i, rule) in ed.rules.iter().enumerate() {
            let y = rules_top + i as f32 * row_h - scroll_y;
            if y + row_h < rules_top || y > bot {
                continue;
            }
            r.text(
                &rule.display_label(),
                RectF::new(PAD_X, y + 6.0, WIN_W - 120.0, y + 24.0),
                &r.fmt_small_bold,
                if rule.is_special() { &mc } else { ink },
            );

            let rm_r = RectF::new(WIN_W - 110.0, y + 4.0, WIN_W - 86.0, y + 24.0);
            icon_speaker(
                r,
                (rm_r.l + rm_r.r) * 0.5,
                (rm_r.t + rm_r.b) * 0.5,
                rule.mute,
                if rule.mute { red } else { ink_sec },
            );
            self.hit_zones.push(HitZone {
                rect: rm_r,
                action: HitAction::EditorRuleMute(i),
            });

            let rule_vol_lbl = if rule.mute { "Mute".to_string() } else { format!("{}%", rule.volume) };
            r.text(
                &rule_vol_lbl,
                RectF::new(WIN_W - 84.0, y + 4.0, WIN_W - 44.0, y + 24.0),
                &r.fmt_mono_right,
                if rule.mute { red } else { ink },
            );

            let rd_r = RectF::new(WIN_W - 40.0, y + 4.0, WIN_W - PAD_X, y + 24.0);
            let rd_hov = rd_r.contains(self.hover_x, self.hover_y);
            if rd_hov {
                r.fill_round(rd_r, RAD_CTRL, red_soft);
            }
            icon_trash(r, (rd_r.l + rd_r.r) * 0.5, (rd_r.t + rd_r.b) * 0.5, if rd_hov { red } else { ink_sec });
            self.hit_zones.push(HitZone {
                rect: rd_r,
                action: HitAction::EditorRuleDelete(i),
            });

            let rs_r = RectF::new(PAD_X, y + 26.0, WIN_W - PAD_X, y + 44.0);
            draw_fader(
                r,
                rs_r,
                rule.volume as f32 / 100.0,
                0.0,
                rule.mute,
                if rule.is_special() { &mc } else { cap_soft },
                ink,
                well,
                tick,
                red,
                green,
                amber,
                false,
            );
            self.hit_zones.push(HitZone {
                rect: rs_r,
                action: HitAction::EditorRuleSlider(i),
            });

            if i + 1 < ed.rules.len() {
                r.hline(PAD_X, WIN_W - PAD_X, y + row_h, line, 1.0);
            }
        }

        r.rt.PopAxisAlignedClip();
    }

    #[allow(clippy::too_many_arguments)]
    unsafe fn render_bindings(
        &mut self,
        cfg: &Config,
        top: f32,
        bot: f32,
        well: &ID2D1SolidColorBrush,
        hover: &ID2D1SolidColorBrush,
        line: &ID2D1SolidColorBrush,
        ink: &ID2D1SolidColorBrush,
        ink_sec: &ID2D1SolidColorBrush,
        amber: &ID2D1SolidColorBrush,
        amber_soft: &ID2D1SolidColorBrush,
        red: &ID2D1SolidColorBrush,
    ) {
        let r = &self.renderer;
        let hk_rows_count = 6 + cfg.modes.len();
        let total_h = 136.0 + (34.0 + hk_rows_count as f32 * 30.0) + 158.0;
        let max_scroll = (total_h - (bot - top)).max(0.0);
        self.scroll_bindings = self.scroll_bindings.clamp(0.0, max_scroll);
        let sy = self.scroll_bindings;

        r.rt.PushAxisAlignedClip(
            &D2D_RECT_F {
                left: 0.0,
                top,
                right: WIN_W,
                bottom: bot,
            },
            D2D1_ANTIALIAS_MODE_PER_PRIMITIVE,
        );

        let mut y = top + 10.0 - sy;

        // Hardware volume wheel section (flat hairline section, sliding toggle switch)
        r.text("Hardware volume wheel", RectF::new(PAD_X, y, 300.0, y + 22.0), &r.fmt_body_bold, ink);
        y += 28.0;

        r.text("Hijack keyboard volume wheel/keys", RectF::new(PAD_X, y, 310.0, y + 26.0), &r.fmt_small, ink_sec);
        let int_sw = RectF::new(WIN_W - PAD_X - 36.0, y + 4.0, WIN_W - PAD_X, y + 22.0);
        draw_switch(r, int_sw, cfg.intercept_media_volume, amber, well, line, ink);
        self.hit_zones.push(HitZone {
            rect: RectF::new(PAD_X, y, WIN_W - PAD_X, y + 26.0),
            action: HitAction::ToggleInterceptMedia,
        });
        y += 32.0;

        r.text("Mouse wheel shortcut", RectF::new(PAD_X, y, 220.0, y + 26.0), &r.fmt_small, ink_sec);
        let sm_btn = RectF::new(WIN_W - 178.0, y + 2.0, WIN_W - PAD_X, y + 24.0);
        r.fill_round(sm_btn, RAD_CTRL, if sm_btn.contains(self.hover_x, self.hover_y) { hover } else { well });
        r.stroke_round(sm_btn, RAD_CTRL, line, 1.0);
        r.text(cfg.scroll_modifier.display(), sm_btn, &r.fmt_mono_center, ink);
        self.hit_zones.push(HitZone {
            rect: sm_btn,
            action: HitAction::CycleScrollModifier,
        });
        y += 32.0;

        r.text("Step per notch", RectF::new(PAD_X, y, 200.0, y + 26.0), &r.fmt_small, ink_sec);
        for (i, step) in [2u8, 4, 5, 10].iter().enumerate() {
            let sr = RectF::new(WIN_W - 182.0 + i as f32 * 42.0, y + 2.0, WIN_W - 144.0 + i as f32 * 42.0, y + 24.0);
            let active = cfg.wheel_step == *step;
            r.fill_round(sr, RAD_CTRL, if active { amber_soft } else { well });
            r.stroke_round(sr, RAD_CTRL, if active { amber } else { line }, 1.0);
            r.text(&format!("{step}%"), sr, &r.fmt_mono_center, if active { amber } else { ink_sec });
            self.hit_zones.push(HitZone {
                rect: sr,
                action: HitAction::SetWheelStep(*step),
            });
        }
        y += 36.0;
        r.hline(PAD_X, WIN_W - PAD_X, y, line, 1.0);
        y += 10.0;

        // Global Hotkeys section
        r.text("Global hotkeys (click to rebind)", RectF::new(PAD_X, y, 340.0, y + 22.0), &r.fmt_body_bold, ink);
        y += 28.0;

        let mut hk_rows: Vec<(String, HotkeyTarget, Option<Hotkey>)> = vec![
            ("Toggle Fader".into(), HotkeyTarget::ToggleMixer, cfg.hotkeys.toggle_mixer.clone()),
            ("Cycle volume mode".into(), HotkeyTarget::CycleMode, cfg.hotkeys.cycle_mode.clone()),
            ("Cycle wheel target".into(), HotkeyTarget::CycleWheelTarget, cfg.hotkeys.cycle_wheel_target.clone()),
            ("Focused app vol +".into(), HotkeyTarget::ActiveVolUp, cfg.hotkeys.active_vol_up.clone()),
            ("Focused app vol -".into(), HotkeyTarget::ActiveVolDown, cfg.hotkeys.active_vol_down.clone()),
            ("Focused app mute".into(), HotkeyTarget::ActiveMute, cfg.hotkeys.active_mute.clone()),
        ];
        for mode in &cfg.modes {
            hk_rows.push((
                format!("Mode: {}", mode.name),
                HotkeyTarget::ModeHotkey(mode.id.clone()),
                mode.hotkey.clone(),
            ));
        }

        for (label, target, hk) in hk_rows {
            r.text(&label, RectF::new(PAD_X, y, 220.0, y + 26.0), &r.fmt_small, ink_sec);
            let recording = self.recording_target.as_ref() == Some(&target);
            let btn = RectF::new(WIN_W - 178.0, y + 2.0, WIN_W - 44.0, y + 24.0);
            r.fill_round(btn, RAD_CTRL, if recording { amber_soft } else { well });
            r.stroke_round(btn, RAD_CTRL, if recording { amber } else { line }, 1.0);
            let txt = if recording {
                "Press combo...".to_string()
            } else {
                hk.as_ref().map(|h| h.display()).unwrap_or_else(|| "Unbound".to_string())
            };
            r.text(&txt, btn, &r.fmt_mono_center, if recording { amber } else { ink });
            self.hit_zones.push(HitZone {
                rect: btn,
                action: HitAction::RecordHotkey(target.clone()),
            });

            let clr = RectF::new(WIN_W - 40.0, y + 2.0, WIN_W - PAD_X, y + 24.0);
            let clr_hov = clr.contains(self.hover_x, self.hover_y);
            if clr_hov {
                r.fill_round(clr, RAD_CTRL, hover);
            }
            icon_close(r, (clr.l + clr.r) * 0.5, (clr.t + clr.b) * 0.5, 3.6, if clr_hov { red } else { ink_sec });
            self.hit_zones.push(HitZone {
                rect: clr,
                action: HitAction::ClearHotkey(target),
            });
            y += 30.0;
        }

        y += 8.0;
        r.hline(PAD_X, WIN_W - PAD_X, y, line, 1.0);
        y += 10.0;

        // Preferences
        r.text("Preferences", RectF::new(PAD_X, y, 200.0, y + 22.0), &r.fmt_body_bold, ink);
        y += 28.0;

        r.text("Auto-trigger modes on launch/focus", RectF::new(PAD_X, y, 290.0, y + 26.0), &r.fmt_small, ink_sec);
        draw_switch(r, RectF::new(WIN_W - PAD_X - 36.0, y + 4.0, WIN_W - PAD_X, y + 22.0), cfg.auto_trigger, amber, well, line, ink);
        self.hit_zones.push(HitZone {
            rect: RectF::new(PAD_X, y, WIN_W - PAD_X, y + 26.0),
            action: HitAction::ToggleAutoTrigger,
        });
        y += 32.0;

        r.text("On-screen volume toast (OSD)", RectF::new(PAD_X, y, 290.0, y + 26.0), &r.fmt_small, ink_sec);
        draw_switch(r, RectF::new(WIN_W - PAD_X - 36.0, y + 4.0, WIN_W - PAD_X, y + 22.0), cfg.show_osd, amber, well, line, ink);
        self.hit_zones.push(HitZone {
            rect: RectF::new(PAD_X, y, WIN_W - PAD_X, y + 26.0),
            action: HitAction::ToggleOsd,
        });
        y += 32.0;

        r.text("Launch at Windows startup", RectF::new(PAD_X, y, 290.0, y + 26.0), &r.fmt_small, ink_sec);
        draw_switch(r, RectF::new(WIN_W - PAD_X - 36.0, y + 4.0, WIN_W - PAD_X, y + 22.0), cfg.launch_at_startup, amber, well, line, ink);
        self.hit_zones.push(HitZone {
            rect: RectF::new(PAD_X, y, WIN_W - PAD_X, y + 26.0),
            action: HitAction::ToggleStartup,
        });
        y += 36.0;

        let cfg_btn = RectF::new(PAD_X, y, WIN_W - PAD_X, y + 28.0);
        r.fill_round(cfg_btn, RAD_CTRL, if cfg_btn.contains(self.hover_x, self.hover_y) { hover } else { well });
        r.stroke_round(cfg_btn, RAD_CTRL, line, 1.0);
        r.text("Open config.toml", cfg_btn, &r.fmt_mono_center, ink);
        self.hit_zones.push(HitZone {
            rect: cfg_btn,
            action: HitAction::OpenConfigFile,
        });

        r.rt.PopAxisAlignedClip();
    }
}

fn hover_hint_for(action: &HitAction) -> Option<&'static str> {
    match action {
        HitAction::Close => Some("Hide mixer to tray (Esc)"),
        HitAction::TogglePin => Some("Keep window open when clicking away"),
        HitAction::NewMode => Some("Create a new custom volume mode"),
        HitAction::EditMode(_) => Some("Edit mode settings and volume rules"),
        HitAction::DuplicateMode(_) => Some("Duplicate this mode"),
        HitAction::DeleteMode(_) => Some("Delete this mode"),
        HitAction::SetWheelMaster => Some("Volume wheel controls Master output"),
        HitAction::SetWheelActive => Some("Volume wheel controls focused app"),
        HitAction::ToggleWheelApp { .. } => Some("Bind hardware volume wheel to this app"),
        HitAction::MasterMute => Some("Mute or unmute Master output"),
        HitAction::AppMute(_) => Some("Mute or unmute this app"),
        HitAction::AppDragHandle(_) => Some("Drag onto another app to link sliders"),
        HitAction::CycleAppCategory { .. } => Some("Click to cycle this app's category"),
        HitAction::GroupMute(_) => Some("Mute or unmute all linked apps"),
        HitAction::Ungroup(_) => Some("Unlink group back into separate sliders"),
        HitAction::QuickAddToMode { .. } => Some("Save this app's current level to active mode"),
        HitAction::ApplyAutoMix => Some("Apply suggested volumes to open apps"),
        HitAction::ToggleAutoApplyOnOpen => Some("Auto-apply suggestions whenever Fader opens"),
        HitAction::ResetHistory => Some("Clear learned slider habits"),
        HitAction::ToggleAutoTrigger => Some("Auto-switch modes when trigger apps open"),
        HitAction::EditorCaptureCurrent => Some("Snapshot all running app levels"),
        HitAction::EditorRecordHotkey => Some("Press a key combo to trigger this mode"),
        HitAction::EditorClearHotkey => Some("Remove hotkey binding"),
        HitAction::EditorToggleSetMaster => Some("Also change Master volume for this mode"),
        HitAction::EditorToggleTrigger(_) => Some("Auto-switch to this mode on category"),
        HitAction::EditorCycleTriggerMode(_) => Some("R = when running, F = when focused"),
        HitAction::EditorRuleMute(_) => Some("Mute this rule when mode applies"),
        HitAction::EditorRuleDelete(_) => Some("Remove rule from mode"),
        HitAction::ToggleInterceptMedia => Some("Use keyboard volume wheel for selected target"),
        HitAction::CycleScrollModifier => Some("Shortcut + mouse scroll adjusts wheel target"),
        HitAction::OpenConfigFile => Some("Open config.toml in your default editor"),
        HitAction::RemoveAppCategory(_) => Some("Remove custom category override"),
        _ => None,
    }
}

fn open_config_in_editor() {
    let path = Config::config_path();
    if !path.exists() {
        let _ = Config::default().save();
    }
    let mut wide: Vec<u16> = path.to_string_lossy().encode_utf16().collect();
    wide.push(0);
    unsafe {
        let _ = ShellExecuteW(None, w!("open"), PCWSTR(wide.as_ptr()), None, None, SW_SHOWNORMAL);
    }
}

unsafe fn current_mods() -> (bool, bool, bool) {
    let ctrl = (GetAsyncKeyState(VK_CONTROL.0 as i32) as u16 & 0x8000) != 0;
    let alt = (GetAsyncKeyState(VK_MENU.0 as i32) as u16 & 0x8000) != 0;
    let shift = (GetAsyncKeyState(VK_SHIFT.0 as i32) as u16 & 0x8000) != 0;
    (ctrl, alt, shift)
}

unsafe extern "system" fn main_wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut AppController;
    if ptr.is_null() {
        return DefWindowProcW(hwnd, msg, wparam, lparam);
    }
    let ctrl = &mut *ptr;

    match msg {
        WM_PAINT => {
            let mut ps = PAINTSTRUCT::default();
            let hdc = BeginPaint(hwnd, &mut ps);
            ctrl.render(hdc);
            let _ = EndPaint(hwnd, &ps);
            LRESULT(0)
        }
        WM_AUDIO_UPDATED => {
            ctrl.on_audio_tick();
            if ctrl.visible {
                let _ = InvalidateRect(hwnd, None, false);
            }
            ctrl.update_tooltip();
            LRESULT(0)
        }
        WM_OSD_FEEDBACK => {
            let fb = ctrl.pending_feedback.lock().ok().and_then(|mut g| g.take());
            if let Some(f) = fb {
                ctrl.push_osd(f);
            }
            LRESULT(0)
        }
        WM_INPUT_ACTION => {
            if let Some(act) = decode_action(wparam.0) {
                ctrl.handle_input_action(act);
            }
            LRESULT(0)
        }
        WM_TRAY_ICON => {
            let ev = (lparam.0 & 0xFFFF) as u32;
            if ev == WM_LBUTTONUP {
                ctrl.toggle_flyout();
            } else if ev == WM_RBUTTONUP {
                let cfg = ctrl.config.lock().map(|c| c.clone()).unwrap_or_default();
                let muted = ctrl
                    .audio
                    .as_ref()
                    .map(|a| a.get_snapshot().master_muted)
                    .unwrap_or(false);
                if let Some(cmd) = ctrl.tray.as_ref().and_then(|t| t.show_context_menu(&cfg, muted))
                {
                    match cmd {
                        CMD_SHOW_MIXER => ctrl.show_flyout(),
                        CMD_MUTE_MASTER => {
                            if let Some(a) = &ctrl.audio {
                                a.send(AudioCommand::ToggleMasterMute);
                            }
                        }
                        CMD_TOGGLE_AUTO_TRIGGER => {
                            if let Ok(mut c) = ctrl.config.lock() {
                                c.auto_trigger = !c.auto_trigger;
                                let _ = c.save();
                            }
                            ctrl.auto_active_mode_id = None;
                            ctrl.auto_pending_mode_id = None;
                            ctrl.auto_manual_hold_id = None;
                        }
                        CMD_TOGGLE_STARTUP => {
                            let next = {
                                let Ok(mut c) = ctrl.config.lock() else {
                                    return LRESULT(0);
                                };
                                c.launch_at_startup = !c.launch_at_startup;
                                let _ = c.save();
                                c.launch_at_startup
                            };
                            set_launch_at_startup(next);
                        }
                        CMD_OPEN_CONFIG => open_config_in_editor(),
                        CMD_QUIT => {
                            let _ = PostMessageW(hwnd, WM_CLOSE, WPARAM(0), LPARAM(0));
                        }
                        n if n >= CMD_MODE_BASE => {
                            let idx = (n - CMD_MODE_BASE) as usize;
                            if let Some(mode) = cfg.modes.get(idx) {
                                ctrl.apply_mode_by_id(&mode.id);
                            }
                        }
                        _ => {}
                    }
                }
            }
            LRESULT(0)
        }
        WM_LBUTTONDOWN => {
            let x = ((lparam.0 & 0xFFFF) as i16) as f32 / ctrl.renderer.scale;
            let y = (((lparam.0 >> 16) & 0xFFFF) as i16) as f32 / ctrl.renderer.scale;
            ctrl.handle_click(x, y);
            LRESULT(0)
        }
        WM_LBUTTONUP => {
            let ended_drag = ctrl.dragging.clone();
            ctrl.dragging = DragTarget::None;
            match ended_drag {
                DragTarget::AppRow { key } => {
                    let drop_target = ctrl
                        .drop_targets
                        .iter()
                        .find(|(rect, _)| rect.contains(ctrl.hover_x, ctrl.hover_y))
                        .map(|(_, id)| id.clone());
                    if let Some(target) = drop_target {
                        ctrl.link_apps(&key, &target);
                    }
                    let _ = ReleaseCapture();
                    let _ = InvalidateRect(hwnd, None, false);
                }
                DragTarget::AppSlider { .. } => {
                    ctrl.flush_drag_history();
                    let _ = ReleaseCapture();
                }
                DragTarget::None => {}
                _ => {
                    let _ = ReleaseCapture();
                }
            }
            LRESULT(0)
        }
        WM_MOUSEMOVE => {
            if !ctrl.tracking_mouse {
                let mut tme = TRACKMOUSEEVENT {
                    cbSize: std::mem::size_of::<TRACKMOUSEEVENT>() as u32,
                    dwFlags: TME_LEAVE,
                    hwndTrack: hwnd,
                    dwHoverTime: 0,
                };
                let _ = TrackMouseEvent(&mut tme);
                ctrl.tracking_mouse = true;
            }
            let x = ((lparam.0 & 0xFFFF) as i16) as f32 / ctrl.renderer.scale;
            let y = (((lparam.0 >> 16) & 0xFFFF) as i16) as f32 / ctrl.renderer.scale;
            ctrl.hover_x = x;
            ctrl.hover_y = y;
            if !matches!(ctrl.dragging, DragTarget::None) {
                ctrl.handle_drag(x);
            } else if ctrl.visible {
                let _ = InvalidateRect(hwnd, None, false);
            }
            LRESULT(0)
        }
        WM_MOUSELEAVE => {
            ctrl.tracking_mouse = false;
            ctrl.hover_x = -100.0;
            ctrl.hover_y = -100.0;
            if ctrl.visible {
                let _ = InvalidateRect(hwnd, None, false);
            }
            LRESULT(0)
        }
        WM_SETCURSOR => {
            let cur = if ctrl.hit_zones.iter().any(|z| z.rect.contains(ctrl.hover_x, ctrl.hover_y)) {
                if ctrl.hit_zones.iter().any(|z| {
                    z.rect.contains(ctrl.hover_x, ctrl.hover_y)
                        && matches!(z.action, HitAction::EditorFocusField(_))
                }) {
                    IDC_IBEAM
                } else {
                    IDC_HAND
                }
            } else {
                IDC_ARROW
            };
            let _ = SetCursor(LoadCursorW(None, cur).unwrap_or_default());
            LRESULT(1)
        }
        WM_MOUSEWHEEL => {
            let delta = ((wparam.0 >> 16) as u16) as i16;
            let step = if delta > 0 { -28.0 } else { 28.0 };
            match ctrl.tab {
                Tab::Auto => ctrl.scroll_auto = (ctrl.scroll_auto + step).max(0.0),
                Tab::Mixer => ctrl.scroll_mixer = (ctrl.scroll_mixer + step).max(0.0),
                Tab::Modes => {
                    if let Some(ed) = &mut ctrl.editor {
                        ed.scroll_y = (ed.scroll_y + step).max(0.0);
                    } else {
                        ctrl.scroll_modes = (ctrl.scroll_modes + step).max(0.0);
                    }
                }
                Tab::Categories => {
                    ctrl.scroll_categories = (ctrl.scroll_categories + step).max(0.0);
                }
                Tab::Bindings => ctrl.scroll_bindings = (ctrl.scroll_bindings + step).max(0.0),
            }
            let _ = InvalidateRect(hwnd, None, false);
            LRESULT(0)
        }
        WM_KEYDOWN | WM_SYSKEYDOWN => {
            let vk = wparam.0 as u32;
            if let Some(target) = ctrl.recording_target.clone() {
                if vk == VK_ESCAPE.0 as u32 {
                    ctrl.set_recording(None);
                    let _ = InvalidateRect(hwnd, None, false);
                } else if !matches!(vk, 0x10..=0x12 | 0xA0..=0xA5 | 0x5B | 0x5C) {
                    let (c, a, s) = current_mods();
                    ctrl.assign_hotkey(target, Some(Hotkey::new(c, a, s, vk)));
                }
                return LRESULT(0);
            }
            if vk == VK_ESCAPE.0 as u32 && ctrl.focused_field == TextField::None {
                ctrl.hide_flyout();
                return LRESULT(0);
            }
            if vk == VK_RETURN.0 as u32 && ctrl.focused_field == TextField::CustomRuleExe {
                if let Some(ed) = &mut ctrl.editor {
                    let raw = ed.custom_exe_input.trim().to_string();
                    if !raw.is_empty() {
                        let target = if raw.starts_with('@')
                            || raw.to_ascii_lowercase().starts_with(SITE_PREFIX)
                            || raw.to_ascii_lowercase().ends_with(".exe")
                        {
                            raw.clone()
                        } else {
                            format!("{raw}.exe")
                        };
                        let label = resolve_friendly_name(&target, "");
                        ed.add_or_update_rule(&target, &label, 70, false);
                        ed.custom_exe_input.clear();
                    }
                }
                let _ = InvalidateRect(hwnd, None, false);
                return LRESULT(0);
            }
            if vk == VK_RETURN.0 as u32 && ctrl.focused_field == TextField::CategoryExe {
                let raw = ctrl.cat_exe_input.trim().to_string();
                if !raw.is_empty() {
                    let exe = if raw.to_ascii_lowercase().ends_with(".exe") {
                        raw.to_ascii_lowercase()
                    } else {
                        format!("{}.exe", raw.to_ascii_lowercase())
                    };
                    if let Ok(mut cfg) = ctrl.config.lock() {
                        cfg.categories.insert(exe, ctrl.selected_category.clone());
                        let _ = cfg.save();
                    }
                    ctrl.cat_exe_input.clear();
                }
                let _ = InvalidateRect(hwnd, None, false);
                return LRESULT(0);
            }
            if vk == VK_BACK.0 as u32 && ctrl.focused_field != TextField::None {
                match ctrl.focused_field {
                    TextField::ModeName => {
                        if let Some(ed) = &mut ctrl.editor {
                            ed.name.pop();
                        }
                    }
                    TextField::CustomRuleExe => {
                        if let Some(ed) = &mut ctrl.editor {
                            ed.custom_exe_input.pop();
                        }
                    }
                    TextField::CategoryExe => {
                        ctrl.cat_exe_input.pop();
                    }
                    TextField::None => {}
                }
                let _ = InvalidateRect(hwnd, None, false);
                return LRESULT(0);
            }
            DefWindowProcW(hwnd, msg, wparam, lparam)
        }
        WM_CHAR => {
            if ctrl.focused_field != TextField::None && ctrl.recording_target.is_none() {
                if let Some(ch) = char::from_u32(wparam.0 as u32) {
                    if !ch.is_control() {
                        match ctrl.focused_field {
                            TextField::ModeName => {
                                if let Some(ed) = &mut ctrl.editor {
                                    if ed.name.len() < 28 {
                                        ed.name.push(ch);
                                    }
                                }
                            }
                            TextField::CustomRuleExe => {
                                if let Some(ed) = &mut ctrl.editor {
                                    if ed.custom_exe_input.len() < 40 {
                                        ed.custom_exe_input.push(ch);
                                    }
                                }
                            }
                            TextField::CategoryExe => {
                                if ctrl.cat_exe_input.len() < 40 {
                                    ctrl.cat_exe_input.push(ch);
                                }
                            }
                            TextField::None => {}
                        }
                        let _ = InvalidateRect(hwnd, None, false);
                    }
                }
            }
            LRESULT(0)
        }
        WM_ACTIVATE => {
            let active = (wparam.0 & 0xFFFF) as u32;
            if active == 0 && ctrl.visible && !ctrl.pinned && ctrl.recording_target.is_none() {
                ctrl.hide_flyout();
            }
            LRESULT(0)
        }
        WM_CLOSE => {
            if let Some(a) = ctrl.audio.take() {
                a.shutdown();
            }
            let _ = ctrl.tray.take();
            PostQuitMessage(0);
            LRESULT(0)
        }
        WM_DESTROY => {
            SetWindowLongPtrW(hwnd, GWLP_USERDATA, 0);
            let _ = Box::from_raw(ptr);
            LRESULT(0)
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}
