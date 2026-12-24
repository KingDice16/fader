use crate::config::{Config, ScrollModifier, WheelTarget};
use std::sync::{Arc, Mutex, OnceLock};
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetAsyncKeyState, VK_CONTROL, VK_MENU, VK_SHIFT, VK_VOLUME_DOWN, VK_VOLUME_MUTE, VK_VOLUME_UP,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CallNextHookEx, PostMessageW, SetWindowsHookExW, UnhookWindowsHookEx, HHOOK,
    KBDLLHOOKSTRUCT, MSLLHOOKSTRUCT, WH_KEYBOARD_LL, WH_MOUSE_LL, WM_KEYDOWN, WM_MOUSEWHEEL,
    WM_SYSKEYDOWN,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InputAction {
    WheelDelta(i32), // +1 up, -1 down
    WheelMute,
    ToggleMixer,
    CycleMode,
    CycleWheelTarget,
    ActiveVolUp,
    ActiveVolDown,
    ActiveMute,
    ActivateModeIndex(usize),
}

struct HookContext {
    config: Arc<Mutex<Config>>,
    ui_hwnd: isize,
    action_msg: u32,
    recording: Arc<Mutex<bool>>,
    kb_hook: Option<isize>,
    mouse_hook: Option<isize>,
}

static HOOK_CTX: OnceLock<Mutex<HookContext>> = OnceLock::new();

pub struct InputHooks {
    installed: bool,
}

impl InputHooks {
    pub fn install(
        config: Arc<Mutex<Config>>,
        ui_hwnd: isize,
        action_msg: u32,
        recording: Arc<Mutex<bool>>,
    ) -> Self {
        let _ = HOOK_CTX.set(Mutex::new(HookContext {
            config,
            ui_hwnd,
            action_msg,
            recording,
            kb_hook: None,
            mouse_hook: None,
        }));

        unsafe {
            let kb = SetWindowsHookExW(WH_KEYBOARD_LL, Some(kb_hook_proc), None, 0).ok();
            let ms = SetWindowsHookExW(WH_MOUSE_LL, Some(mouse_hook_proc), None, 0).ok();
            if let Some(ctx) = HOOK_CTX.get().and_then(|m| m.lock().ok()) {
                let mut ctx = ctx;
                ctx.kb_hook = kb.map(|h| h.0 as isize);
                ctx.mouse_hook = ms.map(|h| h.0 as isize);
            }
            Self {
                installed: kb.is_some() || ms.is_some(),
            }
        }
    }

    #[allow(dead_code)]
    pub fn is_installed(&self) -> bool {
        self.installed
    }
}

impl Drop for InputHooks {
    fn drop(&mut self) {
        if let Some(mut ctx) = HOOK_CTX.get().and_then(|m| m.lock().ok()) {
            unsafe {
                if let Some(h) = ctx.kb_hook.take() {
                    let _ = UnhookWindowsHookEx(HHOOK(h as *mut _));
                }
                if let Some(h) = ctx.mouse_hook.take() {
                    let _ = UnhookWindowsHookEx(HHOOK(h as *mut _));
                }
            }
        }
    }
}

fn modifier_state() -> (bool, bool, bool) {
    unsafe {
        let ctrl = (GetAsyncKeyState(VK_CONTROL.0 as i32) as u16 & 0x8000) != 0;
        let alt = (GetAsyncKeyState(VK_MENU.0 as i32) as u16 & 0x8000) != 0;
        let shift = (GetAsyncKeyState(VK_SHIFT.0 as i32) as u16 & 0x8000) != 0;
        (ctrl, alt, shift)
    }
}

fn encode_action(action: InputAction) -> usize {
    match action {
        InputAction::WheelDelta(d) => {
            if d > 0 { 1 } else { 2 }
        }
        InputAction::WheelMute => 3,
        InputAction::ToggleMixer => 4,
        InputAction::CycleMode => 5,
        InputAction::CycleWheelTarget => 6,
        InputAction::ActiveVolUp => 7,
        InputAction::ActiveVolDown => 8,
        InputAction::ActiveMute => 9,
        InputAction::ActivateModeIndex(i) => 100 + i,
    }
}

pub fn decode_action(code: usize) -> Option<InputAction> {
    match code {
        1 => Some(InputAction::WheelDelta(1)),
        2 => Some(InputAction::WheelDelta(-1)),
        3 => Some(InputAction::WheelMute),
        4 => Some(InputAction::ToggleMixer),
        5 => Some(InputAction::CycleMode),
        6 => Some(InputAction::CycleWheelTarget),
        7 => Some(InputAction::ActiveVolUp),
        8 => Some(InputAction::ActiveVolDown),
        9 => Some(InputAction::ActiveMute),
        n if n >= 100 => Some(InputAction::ActivateModeIndex(n - 100)),
        _ => None,
    }
}

fn dispatch(ui_hwnd: isize, msg: u32, action: InputAction) {
    unsafe {
        let _ = PostMessageW(
            HWND(ui_hwnd as *mut _),
            msg,
            WPARAM(encode_action(action)),
            LPARAM(0),
        );
    }
}

unsafe extern "system" fn kb_hook_proc(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    if code >= 0 {
        let msg = wparam.0 as u32;
        if msg == WM_KEYDOWN || msg == WM_SYSKEYDOWN {
            let kb = &*(lparam.0 as *const KBDLLHOOKSTRUCT);
            let vk = kb.vkCode;

            // Skip pure modifier presses
            let is_mod = matches!(vk, 0x10..=0x12 | 0xA0..=0xA5 | 0x5B | 0x5C);
            if !is_mod {
                if let Some(ctx_mutex) = HOOK_CTX.get() {
                    if let Ok(ctx) = ctx_mutex.try_lock() {
                        let is_recording = ctx
                            .recording
                            .try_lock()
                            .map(|g| *g)
                            .unwrap_or(false);
                        if !is_recording {
                            if let Ok(cfg) = ctx.config.try_lock() {
                                // 1. Hardware media volume keys / keyboard wheel
                                let is_vol_up = vk == VK_VOLUME_UP.0 as u32;
                                let is_vol_down = vk == VK_VOLUME_DOWN.0 as u32;
                                let is_vol_mute = vk == VK_VOLUME_MUTE.0 as u32;
                                if (is_vol_up || is_vol_down || is_vol_mute)
                                    && cfg.intercept_media_volume
                                    && !matches!(cfg.wheel_target, WheelTarget::Master)
                                {
                                    let action = if is_vol_up {
                                        InputAction::WheelDelta(1)
                                    } else if is_vol_down {
                                        InputAction::WheelDelta(-1)
                                    } else {
                                        InputAction::WheelMute
                                    };
                                    dispatch(ctx.ui_hwnd, ctx.action_msg, action);
                                    return LRESULT(1); // Swallow default Windows master volume change
                                }

                                // 2. Global hotkeys
                                let (ctrl, alt, shift) = modifier_state();
                                if let Some(ref hk) = cfg.hotkeys.toggle_mixer {
                                    if hk.matches(ctrl, alt, shift, vk) {
                                        dispatch(ctx.ui_hwnd, ctx.action_msg, InputAction::ToggleMixer);
                                        return LRESULT(1);
                                    }
                                }
                                if let Some(ref hk) = cfg.hotkeys.cycle_mode {
                                    if hk.matches(ctrl, alt, shift, vk) {
                                        dispatch(ctx.ui_hwnd, ctx.action_msg, InputAction::CycleMode);
                                        return LRESULT(1);
                                    }
                                }
                                if let Some(ref hk) = cfg.hotkeys.cycle_wheel_target {
                                    if hk.matches(ctrl, alt, shift, vk) {
                                        dispatch(ctx.ui_hwnd, ctx.action_msg, InputAction::CycleWheelTarget);
                                        return LRESULT(1);
                                    }
                                }
                                if let Some(ref hk) = cfg.hotkeys.active_vol_up {
                                    if hk.matches(ctrl, alt, shift, vk) {
                                        dispatch(ctx.ui_hwnd, ctx.action_msg, InputAction::ActiveVolUp);
                                        return LRESULT(1);
                                    }
                                }
                                if let Some(ref hk) = cfg.hotkeys.active_vol_down {
                                    if hk.matches(ctrl, alt, shift, vk) {
                                        dispatch(ctx.ui_hwnd, ctx.action_msg, InputAction::ActiveVolDown);
                                        return LRESULT(1);
                                    }
                                }
                                if let Some(ref hk) = cfg.hotkeys.active_mute {
                                    if hk.matches(ctrl, alt, shift, vk) {
                                        dispatch(ctx.ui_hwnd, ctx.action_msg, InputAction::ActiveMute);
                                        return LRESULT(1);
                                    }
                                }
                                for (idx, mode) in cfg.modes.iter().enumerate() {
                                    if let Some(ref hk) = mode.hotkey {
                                        if hk.matches(ctrl, alt, shift, vk) {
                                            dispatch(
                                                ctx.ui_hwnd,
                                                ctx.action_msg,
                                                InputAction::ActivateModeIndex(idx),
                                            );
                                            return LRESULT(1);
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }
    CallNextHookEx(None, code, wparam, lparam)
}

unsafe extern "system" fn mouse_hook_proc(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    if code >= 0 && (wparam.0 as u32) == WM_MOUSEWHEEL {
        let (ctrl, alt, shift) = modifier_state();
        if ctrl || alt || shift {
            if let Some(ctx_mutex) = HOOK_CTX.get() {
                if let Ok(ctx) = ctx_mutex.try_lock() {
                    if let Ok(cfg) = ctx.config.try_lock() {
                        if cfg.scroll_modifier != ScrollModifier::Off
                            && cfg.scroll_modifier.matches(ctrl, alt, shift)
                        {
                            let ms = &*(lparam.0 as *const MSLLHOOKSTRUCT);
                            let delta = ((ms.mouseData >> 16) as u16) as i16;
                            if delta != 0 {
                                let dir = if delta > 0 { 1 } else { -1 };
                                dispatch(ctx.ui_hwnd, ctx.action_msg, InputAction::WheelDelta(dir));
                                return LRESULT(1);
                            }
                        }
                    }
                }
            }
        }
    }
    CallNextHookEx(None, code, wparam, lparam)
}
