mod auto;
mod categories;
mod mixer;
mod modes;
mod settings;
mod theme;

pub use theme::{WIN_H, WIN_W, WM_INPUT_ACTION};
use theme::*;

use crate::app_state::{
    set_launch_at_startup, DragTarget, HitAction, HitZone, HotkeyTarget, ModeEditor, RectF, Tab,
    TextField,
};
use crate::audio::{
    resolve_friendly_name, AudioCommand, AudioFeedback, AudioHandle,
};
use crate::config::{
    parse_hex_color, Config, Hotkey, VolumeGroup, WheelTarget, SITE_PREFIX, TARGET_SOCIAL,
};
use crate::input::{decode_action, InputAction};
use crate::osd::OsdWindow;
use crate::smart::{
    current_context_key, detect_category, pick_auto_trigger, record_usage_sample,
    scale_group_volumes, suggest_for_app,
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
use windows::Win32::Graphics::Direct2D::Common::D2D1_COLOR_F;
use windows::Win32::Graphics::Dwm::{
    DwmSetWindowAttribute, DWMWA_USE_IMMERSIVE_DARK_MODE, DWMWA_WINDOW_CORNER_PREFERENCE,
    DWMWCP_ROUND,
};
use windows::Win32::Graphics::Gdi::{BeginPaint, EndPaint, HDC, InvalidateRect, PAINTSTRUCT};
use windows::Win32::UI::HiDpi::{GetDpiForSystem, GetDpiForWindow};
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
    pub mode_strip_scroll: f32,
    pub selected_category: String,
    pub cat_exe_input: String,
    pub renaming_group_id: Option<String>,
    pub group_name_input: String,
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
    pub last_drag_samples: Vec<(String, u8, bool)>,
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
                mode_strip_scroll: 0.0,
                selected_category: TARGET_SOCIAL.to_string(),
                cat_exe_input: String::new(),
                renaming_group_id: None,
                group_name_input: String::new(),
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
                last_drag_samples: Vec::new(),
            });

            SetWindowLongPtrW(hwnd, GWLP_USERDATA, Box::into_raw(ctrl) as isize);
            Some(hwnd)
        }
    }

    pub fn show_flyout(&mut self) {
        unsafe {
            let win_dpi = GetDpiForWindow(self.hwnd).max(96) as f32;
            let target_scale = win_dpi / 96.0;
            if (target_scale - self.renderer.scale).abs() > 0.01 {
                if let Ok(new_r) = Renderer::new(target_scale) {
                    self.renderer = new_r;
                }
            }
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
                    let smooth = cfg.smooth_fade;
                    let _ = cfg.save();
                    Some((m, cats, smooth))
                } else {
                    None
                }
            } else {
                None
            }
        };
        if let Some((mode, categories, smooth_fade)) = payload {
            if user_initiated && self.auto_active_mode_id.is_some() {
                // Remember manual choice so auto-trigger won't fight the user until app closes.
                self.auto_manual_hold_id = self.auto_active_mode_id.clone();
            }
            if let Some(audio) = &self.audio {
                audio.send(AudioCommand::ApplyMode {
                    mode,
                    categories,
                    quiet,
                    smooth_fade,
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
                Some((mode, c.categories.clone(), c.smooth_fade))
            });
            if let Some((mode, categories, smooth_fade)) = active {
                if let Some(audio) = &self.audio {
                    audio.send(AudioCommand::ApplyMode {
                        mode,
                        categories,
                        quiet: true,
                        smooth_fade,
                    });
                }
            }
        }

        // 2. Opt-in Auto-trigger mode switching with configurable debounce, fallback, and manual hold.
        let (enabled, debounce_secs, return_prev, fallback_id, trigger_match) = {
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
            let m = pick_auto_trigger(
                &cfg.modes,
                &running,
                &snap.foreground_exe,
                &cfg.categories,
                cfg.auto_settings.prefer_focus,
            )
            .map(|(mode, lbl)| (mode.id.clone(), mode.name.clone(), lbl));
            (
                cfg.auto_trigger,
                cfg.auto_settings.debounce_secs.max(1) as u64,
                cfg.auto_settings.return_to_previous,
                cfg.auto_settings.fallback_mode_id.clone(),
                m,
            )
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
                if self.auto_pending_since.elapsed() >= Duration::from_secs(debounce_secs) {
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
                    let restore_id = if return_prev {
                        self.auto_prev_mode_id.take().or(fallback_id)
                    } else {
                        self.auto_prev_mode_id = None;
                        fallback_id
                    };
                    if let Some(prev_id) = restore_id {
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
        let (targets, ctx_lbl, smooth_fade) = {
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
            (targets, format!("Auto-Mix ({ctx})"), cfg.smooth_fade)
        };
        if let Some(audio) = &self.audio {
            audio.send(AudioCommand::ApplyMix {
                targets,
                label: ctx_lbl,
                smooth_fade,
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
        if self.last_drag_samples.is_empty() {
            return;
        }
        let samples = std::mem::take(&mut self.last_drag_samples);
        let snap = self.audio.as_ref().map(|a| a.get_snapshot()).unwrap_or_default();
        if let Ok(mut cfg) = self.config.lock() {
            let running: Vec<(String, String)> = snap
                .apps
                .iter()
                .filter(|a| a.key != "__system__")
                .map(|a| (a.exe_name.clone(), a.exe_path.clone()))
                .collect();
            let ctx = current_context_key(&running, &cfg.categories);
            for (key, vol, _fallback_mute) in samples {
                if key == "__system__" {
                    continue;
                }
                let real_mute = snap
                    .apps
                    .iter()
                    .find(|a| a.key == key)
                    .map(|a| a.muted)
                    .unwrap_or(false);
                record_usage_sample(&mut cfg, &ctx, &key, vol, real_mute);
            }
            let _ = cfg.save();
        }
    }

    fn commit_group_rename(&mut self) {
        let Some(gid) = self.renaming_group_id.take() else {
            return;
        };
        let new_name = self.group_name_input.trim().to_string();
        if !new_name.is_empty() {
            if let Ok(mut cfg) = self.config.lock() {
                if let Some(g) = cfg.groups.iter_mut().find(|g| g.id == gid) {
                    g.name = new_name;
                    let _ = cfg.save();
                }
            }
        }
        self.group_name_input.clear();
        self.focused_field = TextField::None;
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
                // Record real toggled mute state into Auto-Mix history.
                let snap = self.audio.as_ref().map(|a| a.get_snapshot()).unwrap_or_default();
                if let Some(app) = snap.apps.iter().find(|a| a.key == key) {
                    if app.key != "__system__" {
                        if let Ok(mut cfg) = self.config.lock() {
                            let running: Vec<(String, String)> = snap
                                .apps
                                .iter()
                                .filter(|a| a.key != "__system__")
                                .map(|a| (a.exe_name.clone(), a.exe_path.clone()))
                                .collect();
                            let ctx = current_context_key(&running, &cfg.categories);
                            record_usage_sample(
                                &mut cfg,
                                &ctx,
                                &key,
                                (app.volume * 100.0).round() as u8,
                                !app.muted,
                            );
                            let _ = cfg.save();
                        }
                    }
                }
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
                let muted = self
                    .audio
                    .as_ref()
                    .and_then(|a| {
                        a.get_snapshot()
                            .apps
                            .into_iter()
                            .find(|ap| ap.key == key)
                            .map(|ap| ap.muted && frac <= 0.0)
                    })
                    .unwrap_or(false);
                self.last_drag_samples = vec![(key.clone(), (frac * 100.0).round() as u8, muted)];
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
                let snap = self.audio.as_ref().map(|a| a.get_snapshot()).unwrap_or_default();
                let members: Vec<(String, f32)> = self
                    .config
                    .lock()
                    .ok()
                    .and_then(|c| {
                        c.groups.iter().find(|g| g.id == group_id).map(|g| {
                            g.members
                                .iter()
                                .filter_map(|m| {
                                    snap.apps
                                        .iter()
                                        .find(|a| &a.key == m)
                                        .map(|a| (m.clone(), a.volume))
                                })
                                .collect()
                        })
                    })
                    .unwrap_or_default();
                let frac = zone.rect.frac_x(x);
                let scaled = scale_group_volumes(&members, frac);
                if let Some(a) = &self.audio {
                    a.send(AudioCommand::SetGroupVolumes(scaled.clone()));
                }
                self.last_drag_samples = scaled
                    .iter()
                    .map(|(k, v)| (k.clone(), (v * 100.0).round() as u8, false))
                    .collect();
                self.dragging = DragTarget::GroupSlider {
                    base_volumes: members,
                    rect: zone.rect,
                };
                unsafe {
                    let _ = SetCapture(self.hwnd);
                }
            }
            HitAction::StartRenameGroup(group_id) => {
                if self.renaming_group_id.as_deref() == Some(group_id.as_str()) {
                    self.commit_group_rename();
                } else {
                    let cur_name = self
                        .config
                        .lock()
                        .ok()
                        .and_then(|c| {
                            c.groups
                                .iter()
                                .find(|g| g.id == group_id)
                                .map(|g| g.name.clone())
                        })
                        .unwrap_or_default();
                    self.renaming_group_id = Some(group_id);
                    self.group_name_input = cur_name;
                    self.focused_field = TextField::GroupName;
                    keep_focus = true;
                }
            }
            HitAction::SaveGroupToMode(group_id) => {
                let snap = self.audio.as_ref().map(|a| a.get_snapshot()).unwrap_or_default();
                let mut saved_label = None;
                if let Ok(mut cfg) = self.config.lock() {
                    let g_opt = cfg.groups.iter().find(|g| g.id == group_id).cloned();
                    if let (Some(g), Some(active_id)) = (g_opt, cfg.active_mode_id.clone()) {
                        if let Some(mode) = cfg.modes.iter_mut().find(|m| m.id == active_id) {
                            for m_key in &g.members {
                                if let Some(app) = snap.apps.iter().find(|a| &a.key == m_key) {
                                    let vol = (app.volume * 100.0).round() as u8;
                                    if let Some(r) = mode
                                        .rules
                                        .iter_mut()
                                        .find(|r| r.target.eq_ignore_ascii_case(&app.exe_name))
                                    {
                                        r.volume = vol;
                                        r.mute = app.muted;
                                    } else {
                                        mode.rules.push(crate::config::ModeRule::new(
                                            app.exe_name.clone(),
                                            app.display_name.clone(),
                                            vol,
                                            app.muted,
                                        ));
                                    }
                                }
                            }
                            saved_label = Some((g.name, mode.name.clone()));
                            let _ = cfg.save();
                        }
                    }
                }
                if let Some((gn, mn)) = saved_label {
                    self.push_osd(AudioFeedback {
                        title: format!("Saved to {mn}"),
                        subtitle: gn,
                        volume: 100,
                        muted: false,
                        color: Some(COL_AMBER),
                    });
                }
            }
            HitAction::ScrollModeStrip(dir) => {
                self.mode_strip_scroll = (self.mode_strip_scroll + dir as f32 * 84.0).max(0.0);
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
                let enabled = {
                    let Ok(mut cfg) = self.config.lock() else { return };
                    cfg.auto_trigger = !cfg.auto_trigger;
                    let _ = cfg.save();
                    cfg.auto_trigger
                };
                self.auto_active_mode_id = None;
                self.auto_pending_mode_id = None;
                self.auto_manual_hold_id = None;
                self.push_osd(AudioFeedback {
                    title: if enabled { "Auto-trigger: ON" } else { "Auto-trigger: OFF" }.to_string(),
                    subtitle: "Automatic mode switching".to_string(),
                    volume: 100,
                    muted: false,
                    color: Some(if enabled { COL_AMBER } else { COL_INK_SEC }),
                });
            }
            HitAction::SetAutoDebounce(secs) => {
                if let Ok(mut cfg) = self.config.lock() {
                    cfg.auto_settings.debounce_secs = secs;
                    let _ = cfg.save();
                }
            }
            HitAction::ToggleAutoReturn => {
                if let Ok(mut cfg) = self.config.lock() {
                    cfg.auto_settings.return_to_previous = !cfg.auto_settings.return_to_previous;
                    let _ = cfg.save();
                }
            }
            HitAction::CycleAutoFallback => {
                if let Ok(mut cfg) = self.config.lock() {
                    let cur = cfg.auto_settings.fallback_mode_id.clone();
                    let next = match cur {
                        None => cfg.modes.first().map(|m| m.id.clone()),
                        Some(id) => {
                            let idx = cfg.modes.iter().position(|m| m.id == id);
                            idx.and_then(|i| cfg.modes.get(i + 1).map(|m| m.id.clone()))
                        }
                    };
                    cfg.auto_settings.fallback_mode_id = next;
                    let _ = cfg.save();
                }
            }
            HitAction::ToggleAutoPreferFocus => {
                if let Ok(mut cfg) = self.config.lock() {
                    cfg.auto_settings.prefer_focus = !cfg.auto_settings.prefer_focus;
                    let _ = cfg.save();
                }
            }
            HitAction::ToggleSmoothFade => {
                if let Ok(mut cfg) = self.config.lock() {
                    cfg.smooth_fade = !cfg.smooth_fade;
                    let _ = cfg.save();
                }
            }
            HitAction::CycleOutputDevice => {
                let snap = self.audio.as_ref().map(|a| a.get_snapshot()).unwrap_or_default();
                if snap.devices.len() > 1 {
                    let cur = snap.devices.iter().position(|d| d.is_default).unwrap_or(0);
                    let next = &snap.devices[(cur + 1) % snap.devices.len()];
                    if let Some(a) = &self.audio {
                        a.send(AudioCommand::SetDefaultDevice {
                            device_id: next.id.clone(),
                            name: next.name.clone(),
                        });
                    }
                }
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
                self.last_drag_samples = vec![(key, (frac * 100.0).round() as u8, false)];
            }
            DragTarget::GroupSlider { base_volumes, rect, .. } => {
                let frac = rect.frac_x(x);
                let scaled = scale_group_volumes(&base_volumes, frac);
                if let Some(a) = &self.audio {
                    a.send(AudioCommand::SetGroupVolumes(scaled.clone()));
                }
                self.last_drag_samples = scaled
                    .iter()
                    .map(|(k, v)| (k.clone(), (v * 100.0).round() as u8, false))
                    .collect();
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

            // --- Hardware Scene Bank Strip (scrollable for >4-5 modes, zero dots!) ---
            let bank_y = 44.0;
            let bank_h = 36.0;
            r.fill_rect(RectF::new(1.0, bank_y, WIN_W - 1.0, bank_y + bank_h), &band);

            let modes_area_r = WIN_W - 96.0;
            let slot_w = 82.0f32;
            let total_strip_w = cfg.modes.len() as f32 * slot_w;
            let avail_w = modes_area_r - PAD_X;
            let overflows = total_strip_w > avail_w + 1.0;
            let clip_l = if overflows { PAD_X + 16.0 } else { PAD_X };
            let clip_r = if overflows { modes_area_r - 16.0 } else { modes_area_r };
            let max_strip_scroll = (total_strip_w - (clip_r - clip_l)).max(0.0);
            self.mode_strip_scroll = self.mode_strip_scroll.clamp(0.0, max_strip_scroll);

            if overflows {
                let left_btn = RectF::new(PAD_X - 4.0, bank_y + 4.0, clip_l, bank_y + bank_h - 4.0);
                let right_btn = RectF::new(clip_r, bank_y + 4.0, modes_area_r + 2.0, bank_y + bank_h - 4.0);
                r.text("<", left_btn, &r.fmt_mono_center, if self.mode_strip_scroll > 0.5 { &ink } else { &ink_dim });
                r.text(">", right_btn, &r.fmt_mono_center, if self.mode_strip_scroll < max_strip_scroll - 0.5 { &ink } else { &ink_dim });
                self.hit_zones.push(HitZone {
                    rect: left_btn,
                    action: HitAction::ScrollModeStrip(-1),
                });
                self.hit_zones.push(HitZone {
                    rect: right_btn,
                    action: HitAction::ScrollModeStrip(1),
                });
            }

            let effective_slot_w = if overflows {
                slot_w
            } else {
                (avail_w / cfg.modes.len().max(1) as f32).min(94.0)
            };

            r.rt.PushAxisAlignedClip(
                &windows::Win32::Graphics::Direct2D::Common::D2D_RECT_F {
                    left: clip_l,
                    top: bank_y,
                    right: clip_r,
                    bottom: bank_y + bank_h,
                },
                windows::Win32::Graphics::Direct2D::D2D1_ANTIALIAS_MODE_PER_PRIMITIVE,
            );
            for (i, mode) in cfg.modes.iter().enumerate() {
                let l = clip_l + i as f32 * effective_slot_w - self.mode_strip_scroll;
                let mr = RectF::new(l, bank_y + 2.0, l + effective_slot_w - 4.0, bank_y + bank_h);
                if mr.r < clip_l || mr.l > clip_r {
                    continue;
                }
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
                let hit_l = mr.l.max(clip_l);
                let hit_r = mr.r.min(clip_r);
                if hit_r > hit_l {
                    self.hit_zones.push(HitZone {
                        rect: RectF::new(hit_l, mr.t, hit_r, mr.b),
                        action: HitAction::ActivateMode(mode.id.clone()),
                    });
                }
            }
            r.rt.PopAxisAlignedClip();

            // Explicit opt-in "Auto" toggle pill right in the mode bank strip
            let auto_r = RectF::new(WIN_W - 88.0, bank_y + 6.0, WIN_W - 44.0, bank_y + bank_h - 6.0);
            if cfg.auto_trigger {
                r.fill_round(auto_r, RAD_CTRL, &amber_soft);
                r.stroke_round(auto_r, RAD_CTRL, &amber, 1.0);
            } else if auto_r.contains(self.hover_x, self.hover_y) {
                r.fill_round(auto_r, RAD_CTRL, &hover);
                r.stroke_round(auto_r, RAD_CTRL, &line, 1.0);
            } else {
                r.stroke_round(auto_r, RAD_CTRL, &line, 1.0);
            }
            r.text(
                "Auto",
                auto_r,
                &r.fmt_mono_center,
                if cfg.auto_trigger { &amber } else { &ink_sec },
            );
            self.hit_zones.push(HitZone {
                rect: auto_r,
                action: HitAction::ToggleAutoTrigger,
            });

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
        HitAction::StartRenameGroup(_) => Some("Rename this linked volume group"),
        HitAction::SaveGroupToMode(_) => Some("Save all group member levels to active mode"),
        HitAction::Ungroup(_) => Some("Unlink group back into separate sliders"),
        HitAction::ScrollModeStrip(_) => Some("Scroll through more modes"),
        HitAction::QuickAddToMode { .. } => Some("Save this app's current level to active mode"),
        HitAction::ApplyAutoMix => Some("Apply suggested volumes to open apps"),
        HitAction::ToggleAutoApplyOnOpen => Some("Auto-apply suggestions whenever Fader opens"),
        HitAction::ResetHistory => Some("Clear learned slider habits"),
        HitAction::ToggleAutoTrigger => Some("Toggle automatic mode switching ON/OFF"),
        HitAction::SetAutoDebounce(_) => Some("Delay before auto-switching modes"),
        HitAction::ToggleAutoReturn => Some("Restore previous mode when trigger closes"),
        HitAction::CycleAutoFallback => Some("Fallback mode when no trigger is active"),
        HitAction::ToggleAutoPreferFocus => Some("Choose whether Focus or Running wins ties"),
        HitAction::ToggleSmoothFade => Some("Fade volumes smoothly over 250ms"),
        HitAction::CycleOutputDevice => Some("Click to switch default output device"),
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
                DragTarget::AppSlider { .. } | DragTarget::GroupSlider { .. } => {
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
        0x02E0 /* WM_DPICHANGED */ => {
            let new_dpi = (wparam.0 & 0xFFFF) as f32;
            let new_scale = (new_dpi / 96.0).max(0.75);
            if let Ok(new_r) = Renderer::new(new_scale) {
                ctrl.renderer = new_r;
            }
            let suggested = &*(lparam.0 as *const RECT);
            let _ = SetWindowPos(
                hwnd,
                HWND_TOPMOST,
                suggested.left,
                suggested.top,
                ctrl.renderer.w_px,
                ctrl.renderer.h_px,
                windows::Win32::UI::WindowsAndMessaging::SWP_NOZORDER
                    | windows::Win32::UI::WindowsAndMessaging::SWP_NOACTIVATE,
            );
            let _ = InvalidateRect(hwnd, None, false);
            LRESULT(0)
        }
        WM_MOUSEWHEEL => {
            let delta = ((wparam.0 >> 16) as u16) as i16;
            let step = if delta > 0 { -28.0 } else { 28.0 };
            if ctrl.hover_y >= 44.0 && ctrl.hover_y <= 80.0 {
                ctrl.mode_strip_scroll = (ctrl.mode_strip_scroll + step).max(0.0);
                let _ = InvalidateRect(hwnd, None, false);
                return LRESULT(0);
            }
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
            if vk == VK_RETURN.0 as u32 && ctrl.focused_field == TextField::GroupName {
                ctrl.commit_group_rename();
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
                    TextField::GroupName => {
                        ctrl.group_name_input.pop();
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
                            TextField::GroupName => {
                                if ctrl.group_name_input.len() < 28 {
                                    ctrl.group_name_input.push(ch);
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
