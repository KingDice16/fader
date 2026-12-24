use crate::config::Config;
use windows::core::w;
use windows::Win32::Foundation::{HWND, POINT};
use windows::Win32::UI::Shell::{
    Shell_NotifyIconW, NIF_ICON, NIF_MESSAGE, NIF_TIP, NIM_ADD, NIM_DELETE, NIM_MODIFY,
    NOTIFYICONDATAW,
};
use windows::Win32::UI::WindowsAndMessaging::{
    AppendMenuW, CreateIconIndirect, CreatePopupMenu, DestroyIcon, DestroyMenu, GetCursorPos,
    SetForegroundWindow, TrackPopupMenu, HICON, ICONINFO, MF_CHECKED, MF_SEPARATOR, MF_STRING,
    MF_UNCHECKED, TPM_BOTTOMALIGN, TPM_LEFTALIGN, TPM_RETURNCMD, TPM_RIGHTBUTTON,
};
use windows::Win32::Graphics::Gdi::{
    CreateBitmap, CreateCompatibleDC, DeleteDC, DeleteObject, GetDC, ReleaseDC,
};

pub const WM_TRAY_ICON: u32 = 0x8000 + 42;
pub const CMD_SHOW_MIXER: u32 = 1001;
pub const CMD_MUTE_MASTER: u32 = 1002;
pub const CMD_OPEN_CONFIG: u32 = 1003;
pub const CMD_TOGGLE_STARTUP: u32 = 1004;
pub const CMD_QUIT: u32 = 1005;
pub const CMD_TOGGLE_AUTO_TRIGGER: u32 = 1006;
pub const CMD_MODE_BASE: u32 = 2000;

pub struct TrayIcon {
    hwnd: HWND,
    hicon: HICON,
    added: bool,
}

impl TrayIcon {
    pub fn new(hwnd: HWND) -> Self {
        let hicon = create_mixer_icon();
        let mut s = Self {
            hwnd,
            hicon,
            added: false,
        };
        s.add("Fader - Audio Mixer");
        s
    }

    #[allow(dead_code)]
    pub fn hicon(&self) -> HICON {
        self.hicon
    }

    fn add(&mut self, tooltip: &str) {
        unsafe {
            let mut nid = NOTIFYICONDATAW::default();
            nid.cbSize = std::mem::size_of::<NOTIFYICONDATAW>() as u32;
            nid.hWnd = self.hwnd;
            nid.uID = 1;
            nid.uFlags = NIF_MESSAGE | NIF_ICON | NIF_TIP;
            nid.uCallbackMessage = WM_TRAY_ICON;
            nid.hIcon = self.hicon;
            write_tip(&mut nid.szTip, tooltip);
            self.added = Shell_NotifyIconW(NIM_ADD, &nid).as_bool();
        }
    }

    pub fn update_tooltip(&self, tooltip: &str) {
        if !self.added {
            return;
        }
        unsafe {
            let mut nid = NOTIFYICONDATAW::default();
            nid.cbSize = std::mem::size_of::<NOTIFYICONDATAW>() as u32;
            nid.hWnd = self.hwnd;
            nid.uID = 1;
            nid.uFlags = NIF_TIP;
            write_tip(&mut nid.szTip, tooltip);
            let _ = Shell_NotifyIconW(NIM_MODIFY, &nid);
        }
    }

    pub fn show_context_menu(&self, cfg: &Config, master_muted: bool) -> Option<u32> {
        unsafe {
            let menu = CreatePopupMenu().ok()?;
            let _ = AppendMenuW(menu, MF_STRING, CMD_SHOW_MIXER as usize, w!("Open Fader"));
            let _ = AppendMenuW(menu, MF_SEPARATOR, 0, None);

            for (i, mode) in cfg.modes.iter().enumerate() {
                let checked = cfg.active_mode_id.as_deref() == Some(mode.id.as_str());
                let label = match &mode.hotkey {
                    Some(hk) if hk.vk != 0 => format!("Mode: {}   ({})", mode.name, hk.display()),
                    _ => format!("Mode: {}", mode.name),
                };
                let mut wide: Vec<u16> = label.encode_utf16().collect();
                wide.push(0);
                let _ = AppendMenuW(
                    menu,
                    MF_STRING | if checked { MF_CHECKED } else { MF_UNCHECKED },
                    (CMD_MODE_BASE + i as u32) as usize,
                    windows::core::PCWSTR(wide.as_ptr()),
                );
            }

            let _ = AppendMenuW(menu, MF_SEPARATOR, 0, None);
            let _ = AppendMenuW(
                menu,
                MF_STRING | if master_muted { MF_CHECKED } else { MF_UNCHECKED },
                CMD_MUTE_MASTER as usize,
                w!("Mute Master Output"),
            );
            let _ = AppendMenuW(
                menu,
                MF_STRING | if cfg.auto_trigger { MF_CHECKED } else { MF_UNCHECKED },
                CMD_TOGGLE_AUTO_TRIGGER as usize,
                w!("Auto-trigger modes"),
            );
            let _ = AppendMenuW(
                menu,
                MF_STRING | if cfg.launch_at_startup { MF_CHECKED } else { MF_UNCHECKED },
                CMD_TOGGLE_STARTUP as usize,
                w!("Launch at Startup"),
            );
            let _ = AppendMenuW(menu, MF_STRING, CMD_OPEN_CONFIG as usize, w!("Open config.toml"));
            let _ = AppendMenuW(menu, MF_SEPARATOR, 0, None);
            let _ = AppendMenuW(menu, MF_STRING, CMD_QUIT as usize, w!("Quit Fader"));

            let mut pt = POINT::default();
            let _ = GetCursorPos(&mut pt);
            let _ = SetForegroundWindow(self.hwnd);
            let cmd = TrackPopupMenu(
                menu,
                TPM_LEFTALIGN | TPM_BOTTOMALIGN | TPM_RIGHTBUTTON | TPM_RETURNCMD,
                pt.x,
                pt.y,
                0,
                self.hwnd,
                None,
            );
            let _ = DestroyMenu(menu);
            if cmd.0 > 0 { Some(cmd.0 as u32) } else { None }
        }
    }
}

impl Drop for TrayIcon {
    fn drop(&mut self) {
        unsafe {
            if self.added {
                let mut nid = NOTIFYICONDATAW::default();
                nid.cbSize = std::mem::size_of::<NOTIFYICONDATAW>() as u32;
                nid.hWnd = self.hwnd;
                nid.uID = 1;
                let _ = Shell_NotifyIconW(NIM_DELETE, &nid);
            }
            if !self.hicon.is_invalid() {
                let _ = DestroyIcon(self.hicon);
            }
        }
    }
}

fn write_tip(buf: &mut [u16; 128], text: &str) {
    buf.fill(0);
    for (i, ch) in text.encode_utf16().take(127).enumerate() {
        buf[i] = ch;
    }
}

/// Procedurally generates a crisp 32x32 3-slider mixer icon for the tray & window.
pub fn create_mixer_icon() -> HICON {
    unsafe {
        let size = 32i32;
        let screen = GetDC(None);
        let mem = CreateCompatibleDC(screen);

        // Build a 32-bit BGRA DIB section directly for crisp alpha transparency.
        let mut pixels = vec![0u32; (size * size) as usize];
        // Rounded dark background tile
        for y in 0..size {
            for x in 0..size {
                let dx = (x as f32 - 15.5).abs();
                let dy = (y as f32 - 15.5).abs();
                let r = 7.0f32;
                let cx = (dx - (15.0 - r)).max(0.0);
                let cy = (dy - (15.0 - r)).max(0.0);
                let dist = (cx * cx + cy * cy).sqrt();
                if dist <= r {
                    let a = ((r - dist).clamp(0.0, 1.0) * 255.0) as u32;
                    pixels[(y * size + x) as usize] = (a << 24) | (0x14 << 16) | (0x14 << 8) | 0x12;
                }
            }
        }

        // Draw 3 warm graphite fader slots with Studio Amber fill & machined ivory caps
        let cols = [
            (8i32, 11i32, 0xFFF0A830u32),  // Studio Amber
            (16i32, 18i32, 0xFFF0A830u32), // Studio Amber
            (24i32, 13i32, 0xFF57B374u32), // VU Green
        ];
        for (cx, knob_y, color) in cols {
            for y in 6..=25 {
                for x in (cx - 1)..=(cx + 1) {
                    if x >= 0 && x < size && y >= 0 && y < size {
                        let c = if y >= knob_y { color } else { 0xFF3A3934 };
                        pixels[(y * size + x) as usize] = c;
                    }
                }
            }
            for y in (knob_y - 2)..=(knob_y + 2) {
                for x in (cx - 3)..=(cx + 3) {
                    if x >= 0 && x < size && y >= 0 && y < size {
                        pixels[(y * size + x) as usize] = 0xFFF2EFE9;
                    }
                }
            }
        }

        let color_bmp = CreateBitmap(
            size,
            size,
            1,
            32,
            Some(pixels.as_ptr() as *const _),
        );
        let mask_bytes = vec![0u8; ((size * size) / 8) as usize];
        let mask_bmp = CreateBitmap(
            size,
            size,
            1,
            1,
            Some(mask_bytes.as_ptr() as *const _),
        );

        let _ = (mem, screen);

        let ii = ICONINFO {
            fIcon: true.into(),
            xHotspot: 0,
            yHotspot: 0,
            hbmMask: mask_bmp,
            hbmColor: color_bmp,
        };
        let hicon = CreateIconIndirect(&ii).unwrap_or_default();
        let _ = DeleteObject(color_bmp);
        let _ = DeleteObject(mask_bmp);
        let _ = DeleteDC(mem);
        ReleaseDC(None, screen);
        hicon
    }
}
