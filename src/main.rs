#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app_state;
mod audio;
mod config;
mod input;
mod osd;
mod smart;
mod tray;
mod ui;

use input::InputHooks;
use ui::{AppController, WM_INPUT_ACTION};
use windows::core::w;
use windows::Win32::Foundation::{GetLastError, ERROR_ALREADY_EXISTS};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Threading::CreateMutexW;
use windows::Win32::UI::HiDpi::{
    SetProcessDpiAwarenessContext, DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2,
};
use windows::Win32::UI::WindowsAndMessaging::{
    DispatchMessageW, GetMessageW, GetWindowLongPtrW, TranslateMessage, GWLP_USERDATA, MSG,
};

fn main() {
    unsafe {
        // Ensure crisp rendering on HiDPI displays.
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);

        // Single-instance guard so we don't spawn duplicate tray icons/hooks.
        let _mutex = CreateMutexW(None, true, w!("Local\\FaderSingleInstanceMutex"));
        if GetLastError() == ERROR_ALREADY_EXISTS {
            return;
        }

        let hinstance = GetModuleHandleW(None).unwrap_or_default().into();
        let Some(hwnd) = AppController::create(hinstance) else {
            return;
        };

        let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut AppController;
        let _hooks = if !ptr.is_null() {
            let ctrl = &mut *ptr;
            let hooks = InputHooks::install(
                ctrl.config.clone(),
                hwnd.0 as isize,
                WM_INPUT_ACTION,
                ctrl.recording_flag.clone(),
            );
            // Open mixer flyout on initial launch so the user sees it immediately.
            ctrl.show_flyout();
            Some(hooks)
        } else {
            None
        };

        let mut msg = MSG::default();
        while GetMessageW(&mut msg, None, 0, 0).as_bool() {
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }
}
