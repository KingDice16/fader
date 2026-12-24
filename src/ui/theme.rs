use crate::app_state::RectF;
use windows::core::{w, PCWSTR};
use windows::Win32::Graphics::Direct2D::Common::{
    D2D1_ALPHA_MODE_IGNORE, D2D1_COLOR_F, D2D1_PIXEL_FORMAT, D2D_POINT_2F, D2D_RECT_F,
};
use windows::Win32::Graphics::Direct2D::{
    D2D1CreateFactory, ID2D1DCRenderTarget, ID2D1Factory, ID2D1SolidColorBrush,
    ID2D1StrokeStyle, D2D1_CAP_STYLE_ROUND, D2D1_FACTORY_TYPE_SINGLE_THREADED,
    D2D1_LINE_JOIN_ROUND, D2D1_RENDER_TARGET_PROPERTIES, D2D1_RENDER_TARGET_TYPE_SOFTWARE,
    D2D1_RENDER_TARGET_USAGE_NONE, D2D1_ROUNDED_RECT, D2D1_STROKE_STYLE_PROPERTIES,
};
use windows::Win32::Graphics::DirectWrite::{
    DWriteCreateFactory, IDWriteFactory, IDWriteTextFormat, DWRITE_FACTORY_TYPE_SHARED,
    DWRITE_FONT_STRETCH_NORMAL, DWRITE_FONT_STYLE_NORMAL, DWRITE_FONT_WEIGHT_REGULAR,
    DWRITE_FONT_WEIGHT_SEMI_BOLD, DWRITE_PARAGRAPH_ALIGNMENT_CENTER,
    DWRITE_TEXT_ALIGNMENT_CENTER, DWRITE_TEXT_ALIGNMENT_LEADING, DWRITE_TEXT_ALIGNMENT_TRAILING,
    DWRITE_TRIMMING, DWRITE_TRIMMING_GRANULARITY_CHARACTER, DWRITE_WORD_WRAPPING_NO_WRAP,
};
use windows::Win32::Graphics::Gdi::{
    BitBlt, CreateCompatibleDC, CreateDIBSection, DeleteDC, DeleteObject, SelectObject,
    BITMAPINFO, BITMAPINFOHEADER, BI_RGB, DIB_RGB_COLORS, HBITMAP, HDC, SRCCOPY,
};

pub(crate) const WM_MOUSELEAVE: u32 = 0x02A3;
pub const WM_AUDIO_UPDATED: u32 = 0x8000 + 50;
pub const WM_INPUT_ACTION: u32 = 0x8000 + 51;
pub const WM_OSD_FEEDBACK: u32 = 0x8000 + 52;

pub(crate) const MAIN_CLASS: PCWSTR = w!("FaderFlyoutClass");
pub const WIN_W: f32 = 432.0;
pub const WIN_H: f32 = 620.0;

// Strict corner-radius & spacing tokens (hardware studio console)
pub(crate) const RAD_WINDOW: f32 = 10.0;
pub(crate) const RAD_CTRL: f32 = 6.0;
pub(crate) const PAD_X: f32 = 16.0;

// Warm matte anodized graphite + Studio Amber palette
pub(crate) const COL_BG: (u8, u8, u8) = (0x14, 0x14, 0x12);
pub(crate) const COL_BAND: (u8, u8, u8) = (0x19, 0x19, 0x16);
pub(crate) const COL_WELL: (u8, u8, u8) = (0x1E, 0x1E, 0x1B);
pub(crate) const COL_HOVER: (u8, u8, u8) = (0x28, 0x28, 0x24);
pub(crate) const COL_LINE: (u8, u8, u8) = (0x2D, 0x2C, 0x28);
pub(crate) const COL_TICK: (u8, u8, u8) = (0x4A, 0x48, 0x42);
pub(crate) const COL_INK: (u8, u8, u8) = (0xF2, 0xEF, 0xE9);
pub(crate) const COL_INK_SEC: (u8, u8, u8) = (0xA3, 0x9F, 0x96);
pub(crate) const COL_INK_DIM: (u8, u8, u8) = (0x78, 0x74, 0x6C);
pub(crate) const COL_AMBER: (u8, u8, u8) = (0xF0, 0xA8, 0x30);
pub(crate) const COL_RED: (u8, u8, u8) = (0xE0, 0x52, 0x46);
pub(crate) const COL_GREEN: (u8, u8, u8) = (0x57, 0xB3, 0x74);
pub(crate) const COL_CAP_SOFT: (u8, u8, u8) = (0xD6, 0xD2, 0xC8);

pub(crate) struct IconDrawCmd {
    pub(crate) hicon: isize,
    pub(crate) x: i32,
    pub(crate) y: i32,
    pub(crate) size: i32,
}

pub(crate) struct Renderer {
    _d2d_factory: ID2D1Factory,
    _dwrite: IDWriteFactory,
    pub(crate) rt: ID2D1DCRenderTarget,
    stroke_round: ID2D1StrokeStyle,
    // Strictly 2 weights (Regular, SemiBold) × 4 sizes (16, 13, 11.5, 10.5 mono)
    pub(crate) fmt_title: IDWriteTextFormat,
    pub(crate) fmt_hero_num: IDWriteTextFormat,
    pub(crate) fmt_body: IDWriteTextFormat,
    pub(crate) fmt_body_bold: IDWriteTextFormat,
    pub(crate) fmt_small: IDWriteTextFormat,
    pub(crate) fmt_small_bold: IDWriteTextFormat,
    pub(crate) fmt_small_center: IDWriteTextFormat,
    pub(crate) fmt_mono: IDWriteTextFormat,
    pub(crate) fmt_mono_right: IDWriteTextFormat,
    pub(crate) fmt_mono_center: IDWriteTextFormat,
    pub(crate) mem_dc: HDC,
    pub(crate) dib: HBITMAP,
    pub(crate) w_px: i32,
    pub(crate) h_px: i32,
    pub(crate) scale: f32,
}

impl Renderer {
    pub(crate) unsafe fn new(scale: f32) -> windows::core::Result<Self> {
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

    pub(crate) unsafe fn brush(&self, c: (u8, u8, u8), a: f32) -> ID2D1SolidColorBrush {
        let col = D2D1_COLOR_F {
            r: c.0 as f32 / 255.0,
            g: c.1 as f32 / 255.0,
            b: c.2 as f32 / 255.0,
            a,
        };
        self.rt.CreateSolidColorBrush(&col, None).unwrap()
    }

    pub(crate) unsafe fn fill_rect(&self, r: RectF, brush: &ID2D1SolidColorBrush) {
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

    pub(crate) unsafe fn hline(&self, x1: f32, x2: f32, y: f32, brush: &ID2D1SolidColorBrush, width: f32) {
        self.rt.DrawLine(
            D2D_POINT_2F { x: x1, y },
            D2D_POINT_2F { x: x2, y },
            brush,
            width,
            None,
        );
    }

    pub(crate) unsafe fn line(&self, x1: f32, y1: f32, x2: f32, y2: f32, brush: &ID2D1SolidColorBrush, width: f32) {
        self.rt.DrawLine(
            D2D_POINT_2F { x: x1, y: y1 },
            D2D_POINT_2F { x: x2, y: y2 },
            brush,
            width,
            Some(&self.stroke_round),
        );
    }

    pub(crate) unsafe fn fill_round(&self, r: RectF, rad: f32, brush: &ID2D1SolidColorBrush) {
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

    pub(crate) unsafe fn stroke_round(&self, r: RectF, rad: f32, brush: &ID2D1SolidColorBrush, width: f32) {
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

    pub(crate) unsafe fn fill_circle(&self, cx: f32, cy: f32, rad: f32, brush: &ID2D1SolidColorBrush) {
        let el = windows::Win32::Graphics::Direct2D::D2D1_ELLIPSE {
            point: D2D_POINT_2F { x: cx, y: cy },
            radiusX: rad,
            radiusY: rad,
        };
        self.rt.FillEllipse(&el, brush);
    }

    pub(crate) unsafe fn stroke_circle(&self, cx: f32, cy: f32, rad: f32, brush: &ID2D1SolidColorBrush, width: f32) {
        let el = windows::Win32::Graphics::Direct2D::D2D1_ELLIPSE {
            point: D2D_POINT_2F { x: cx, y: cy },
            radiusX: rad,
            radiusY: rad,
        };
        self.rt.DrawEllipse(&el, brush, width, Some(&self.stroke_round));
    }

    pub(crate) unsafe fn text(&self, s: &str, r: RectF, fmt: &IDWriteTextFormat, brush: &ID2D1SolidColorBrush) {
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

    pub(crate) unsafe fn present(&self, dst_dc: HDC) {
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

pub(crate) unsafe fn icon_close(r: &Renderer, cx: f32, cy: f32, d: f32, col: &ID2D1SolidColorBrush) {
    r.line(cx - d, cy - d, cx + d, cy + d, col, 1.5);
    r.line(cx + d, cy - d, cx - d, cy + d, col, 1.5);
}

pub(crate) unsafe fn icon_plus(r: &Renderer, cx: f32, cy: f32, d: f32, col: &ID2D1SolidColorBrush) {
    r.line(cx - d, cy, cx + d, cy, col, 1.5);
    r.line(cx, cy - d, cx, cy + d, col, 1.5);
}

pub(crate) unsafe fn icon_pin(r: &Renderer, cx: f32, cy: f32, col: &ID2D1SolidColorBrush, filled: bool) {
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

pub(crate) unsafe fn icon_speaker(r: &Renderer, cx: f32, cy: f32, muted: bool, col: &ID2D1SolidColorBrush) {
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

pub(crate) unsafe fn icon_wheel(r: &Renderer, cx: f32, cy: f32, col: &ID2D1SolidColorBrush) {
    // Rotary hardware encoder / scroll dial icon
    r.stroke_circle(cx, cy, 5.5, col, 1.4);
    // Top indicator notch
    r.line(cx, cy - 1.0, cx + 2.6, cy - 3.6, col, 1.5);
    r.fill_circle(cx, cy, 1.2, col);
}

pub(crate) unsafe fn icon_system_bell(r: &Renderer, cx: f32, cy: f32, col: &ID2D1SolidColorBrush) {
    // Clean minimal system bell outline (no boxed "S" tile!)
    r.stroke_circle(cx, cy - 1.2, 4.0, col, 1.3);
    r.line(cx - 5.2, cy + 2.8, cx + 5.2, cy + 2.8, col, 1.4);
    r.fill_circle(cx, cy + 4.7, 1.2, col);
}

pub(crate) unsafe fn icon_pencil(r: &Renderer, cx: f32, cy: f32, col: &ID2D1SolidColorBrush) {
    r.line(cx - 4.0, cy + 4.0, cx + 3.5, cy - 3.5, col, 1.6);
    r.line(cx + 1.8, cy - 5.0, cx + 5.0, cy - 1.8, col, 1.5);
    r.line(cx - 4.8, cy + 4.8, cx - 2.4, cy + 4.4, col, 1.3);
}

pub(crate) unsafe fn icon_trash(r: &Renderer, cx: f32, cy: f32, col: &ID2D1SolidColorBrush) {
    r.line(cx - 4.8, cy - 3.5, cx + 4.8, cy - 3.5, col, 1.4);
    r.line(cx - 1.8, cy - 5.2, cx + 1.8, cy - 5.2, col, 1.3);
    r.stroke_round(RectF::new(cx - 3.5, cy - 3.2, cx + 3.5, cy + 5.0), 1.0, col, 1.3);
    r.line(cx - 1.2, cy - 0.8, cx - 1.2, cy + 3.0, col, 1.1);
    r.line(cx + 1.2, cy - 0.8, cx + 1.2, cy + 3.0, col, 1.1);
}

pub(crate) unsafe fn icon_copy(r: &Renderer, cx: f32, cy: f32, col: &ID2D1SolidColorBrush) {
    r.stroke_round(RectF::new(cx - 4.5, cy - 4.5, cx + 1.5, cy + 2.0), 1.0, col, 1.2);
    r.stroke_round(RectF::new(cx - 1.5, cy - 1.5, cx + 4.5, cy + 4.8), 1.0, col, 1.2);
}

pub(crate) unsafe fn icon_grip(r: &Renderer, cx: f32, cy: f32, col: &ID2D1SolidColorBrush) {
    for row in [-4.0f32, 0.0, 4.0] {
        for dx in [-2.2f32, 2.2] {
            r.fill_circle(cx + dx, cy + row, 1.1, col);
        }
    }
}

/// Hardware studio fader with calibrated tick marks, recessed slot, live segmented VU peak LED bar,
/// and machined rectangular fader cap.
pub(crate) unsafe fn draw_fader(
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
pub(crate) unsafe fn draw_switch(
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

