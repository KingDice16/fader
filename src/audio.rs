use crate::config::{pretty_exe_name, VolumeMode};
use crate::smart::{ease_out_cubic, is_browser, resolve_mode_rule};
use std::collections::{BTreeMap, HashMap};
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};
use windows::core::{implement, GUID, Interface, PCWSTR, PWSTR};
use windows::Win32::Devices::FunctionDiscovery::PKEY_Device_FriendlyName;
use windows::Win32::Foundation::{BOOL, CloseHandle, HWND, LPARAM, MAX_PATH, S_OK};
use windows::Win32::Media::Audio::Endpoints::{IAudioEndpointVolume, IAudioMeterInformation};
use windows::Win32::Media::Audio::{
    eCommunications, eConsole, eMultimedia, eRender, AudioSessionStateActive,
    AudioSessionStateExpired, EDataFlow, ERole, IAudioSessionControl2, IAudioSessionEnumerator,
    IAudioSessionManager2, IMMDevice, IMMDeviceEnumerator, IMMNotificationClient,
    IMMNotificationClient_Impl, ISimpleAudioVolume, MMDeviceEnumerator, DEVICE_STATE,
    DEVICE_STATE_ACTIVE,
};
use windows::Win32::UI::Shell::PropertiesSystem::PROPERTYKEY;
use windows::Win32::Storage::FileSystem::FILE_ATTRIBUTE_NORMAL;
use windows::Win32::System::Com::{
    CoCreateInstance, CoInitializeEx, CoTaskMemFree, CoUninitialize, CLSCTX_ALL,
    COINIT_MULTITHREADED, STGM_READ,
};
use windows::Win32::System::Threading::{
    OpenProcess, QueryFullProcessImageNameW, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION,
};
use windows::Win32::UI::Shell::{SHGetFileInfoW, SHFILEINFOW, SHGFI_ICON, SHGFI_SMALLICON};
use windows::Win32::UI::WindowsAndMessaging::{
    DestroyIcon, EnumWindows, GetForegroundWindow, GetWindowTextW, GetWindowThreadProcessId,
    IsWindowVisible, HICON,
};

/// Snapshot of a grouped per-app audio session (multiple tabs/subprocesses merged by exe).
#[derive(Debug, Clone)]
pub struct AppAudioInfo {
    pub key: String, // lowercase exe name (or "__system__" for System Sounds)
    pub exe_name: String,
    pub display_name: String,
    pub exe_path: String,
    pub window_titles: Vec<String>,
    pub volume: f32, // 0.0..=1.0
    pub muted: bool,
    pub peak: f32, // 0.0..=1.0 live meter
    pub is_active_audio: bool,
    pub is_foreground: bool,
    pub icon_raw: isize, // cached HICON cast to isize for Send/Sync
    pub pids: Vec<u32>,
}

#[derive(Debug, Clone)]
pub struct AudioDeviceInfo {
    pub id: String,
    pub name: String,
    pub is_default: bool,
    #[allow(dead_code)]
    pub is_comm: bool,
}

#[derive(Debug, Clone)]
pub struct AudioSnapshot {
    pub master_volume: f32,
    pub master_muted: bool,
    pub master_peak: f32,
    pub device_name: String,
    pub devices: Vec<AudioDeviceInfo>,
    pub foreground_exe: String,
    pub apps: Vec<AppAudioInfo>,
    pub last_error: Option<String>,
}

impl Default for AudioSnapshot {
    fn default() -> Self {
        Self {
            master_volume: 1.0,
            master_muted: false,
            master_peak: 0.0,
            device_name: "Default Output".to_string(),
            devices: Vec::new(),
            foreground_exe: String::new(),
            apps: Vec::new(),
            last_error: None,
        }
    }
}

pub enum AudioCommand {
    SetMasterVolume(f32),
    AdjustMasterVolume(f32),
    ToggleMasterMute,
    #[allow(dead_code)]
    SetMasterMute(bool),
    SetAppVolume { key: String, volume: f32 },
    AdjustAppVolume { key: String, delta: f32 },
    ToggleAppMute { key: String },
    #[allow(dead_code)]
    SetAppMute { key: String, muted: bool },
    SetGroupVolumes(Vec<(String, f32)>),
    ToggleGroupMute { keys: Vec<String> },
    AdjustForegroundVolume { delta: f32 },
    ToggleForegroundMute,
    SetDefaultDevice {
        device_id: String,
        name: String,
    },
    ApplyMode {
        mode: VolumeMode,
        categories: BTreeMap<String, String>,
        quiet: bool,
        smooth_fade: bool,
    },
    ApplyMix {
        targets: Vec<(String, u8, bool)>,
        label: String,
        smooth_fade: bool,
    },
    SetFastPolling(bool),
    ForceRefresh,
    Shutdown,
}

#[derive(Clone)]
pub struct AudioFeedback {
    pub title: String,
    pub subtitle: String,
    pub volume: u8,
    pub muted: bool,
    pub color: Option<(u8, u8, u8)>,
}

pub type FeedbackCallback = Arc<dyn Fn(AudioFeedback) + Send + Sync>;

pub struct AudioHandle {
    tx: Sender<AudioCommand>,
    pub snapshot: Arc<Mutex<AudioSnapshot>>,
    ui_hwnd: isize,
    ui_notify_msg: u32,
}

impl AudioHandle {
    pub fn start(ui_hwnd: isize, ui_notify_msg: u32, on_feedback: FeedbackCallback) -> Self {
        let (tx, rx) = mpsc::channel();
        let wake_tx = tx.clone();
        let snapshot = Arc::new(Mutex::new(AudioSnapshot::default()));
        let snap_worker = Arc::clone(&snapshot);

        thread::Builder::new()
            .name("fader-audio".to_string())
            .spawn(move || {
                audio_worker(rx, wake_tx, snap_worker, ui_hwnd, ui_notify_msg, on_feedback);
            })
            .expect("spawn audio worker");

        Self {
            tx,
            snapshot,
            ui_hwnd,
            ui_notify_msg,
        }
    }

    pub fn send(&self, cmd: AudioCommand) {
        let _ = self.tx.send(cmd);
    }

    pub fn get_snapshot(&self) -> AudioSnapshot {
        self.snapshot.lock().map(|g| g.clone()).unwrap_or_default()
    }

    pub fn set_fast_polling(&self, fast: bool) {
        let _ = self.tx.send(AudioCommand::SetFastPolling(fast));
    }

    pub fn shutdown(&self) {
        let _ = self.tx.send(AudioCommand::Shutdown);
    }

    #[allow(dead_code)]
    pub fn ui_info(&self) -> (isize, u32) {
        (self.ui_hwnd, self.ui_notify_msg)
    }
}

struct ManagedGroup {
    info: AppAudioInfo,
    controls: Vec<ISimpleAudioVolume>,
}

struct FadeJob {
    key: String,
    start: f32,
    target: f32,
    mute_after: bool,
    started_at: Instant,
    duration: Duration,
    controls: Vec<ISimpleAudioVolume>,
}

/// Lock-free COM callback triggered instantly by Windows on headset plug/unplug/default change.
#[implement(IMMNotificationClient)]
struct DeviceNotifier {
    dirty: Arc<AtomicBool>,
    wake_tx: Sender<AudioCommand>,
}

impl DeviceNotifier {
    fn flag(&self) {
        self.dirty.store(true, Ordering::Release);
        let _ = self.wake_tx.send(AudioCommand::ForceRefresh);
    }
}

impl IMMNotificationClient_Impl for DeviceNotifier_Impl {
    fn OnDeviceStateChanged(&self, _id: &PCWSTR, _state: DEVICE_STATE) -> windows::core::Result<()> {
        self.flag();
        Ok(())
    }
    fn OnDeviceAdded(&self, _id: &PCWSTR) -> windows::core::Result<()> {
        self.flag();
        Ok(())
    }
    fn OnDeviceRemoved(&self, _id: &PCWSTR) -> windows::core::Result<()> {
        self.flag();
        Ok(())
    }
    fn OnDefaultDeviceChanged(&self, _flow: EDataFlow, _role: ERole, _id: &PCWSTR) -> windows::core::Result<()> {
        self.flag();
        Ok(())
    }
    fn OnPropertyValueChanged(&self, _id: &PCWSTR, _key: &PROPERTYKEY) -> windows::core::Result<()> {
        self.flag();
        Ok(())
    }
}

struct ComAudio {
    enumerator: IMMDeviceEnumerator,
    notifier: Option<IMMNotificationClient>,
    device_dirty: Arc<AtomicBool>,
    endpoint_vol: Option<IAudioEndpointVolume>,
    endpoint_meter: Option<IAudioMeterInformation>,
    session_mgr: Option<IAudioSessionManager2>,
    comm_session_mgr: Option<IAudioSessionManager2>,
    last_device_id: String,
    last_comm_id: String,
    device_name: String,
    devices: Vec<AudioDeviceInfo>,
    icon_cache: HashMap<String, isize>,
}

impl ComAudio {
    unsafe fn new(wake_tx: Sender<AudioCommand>) -> windows::core::Result<Self> {
        let enumerator: IMMDeviceEnumerator =
            CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
        let device_dirty = Arc::new(AtomicBool::new(false));
        let client: IMMNotificationClient = DeviceNotifier {
            dirty: Arc::clone(&device_dirty),
            wake_tx,
        }
        .into();
        let registered = enumerator
            .RegisterEndpointNotificationCallback(&client)
            .is_ok();
        let mut s = Self {
            enumerator,
            notifier: if registered { Some(client) } else { None },
            device_dirty,
            endpoint_vol: None,
            endpoint_meter: None,
            session_mgr: None,
            comm_session_mgr: None,
            last_device_id: String::new(),
            last_comm_id: String::new(),
            device_name: "Default Output".to_string(),
            devices: Vec::new(),
            icon_cache: HashMap::new(),
        };
        let _ = s.refresh_device();
        Ok(s)
    }

    unsafe fn refresh_device(&mut self) -> windows::core::Result<()> {
        let device: IMMDevice = self
            .enumerator
            .GetDefaultAudioEndpoint(eRender, eMultimedia)?;
        let id_str = device_id(&device);

        let comm_opt = self
            .enumerator
            .GetDefaultAudioEndpoint(eRender, eCommunications)
            .ok()
            .map(|d| (device_id(&d), d));
        let cur_comm_id = comm_opt.as_ref().map(|(id, _)| id.clone()).unwrap_or_default();

        if id_str != self.last_device_id || self.endpoint_vol.is_none() {
            self.endpoint_vol = device
                .Activate::<IAudioEndpointVolume>(CLSCTX_ALL, None)
                .ok();
            self.endpoint_meter = device
                .Activate::<IAudioMeterInformation>(CLSCTX_ALL, None)
                .ok();
            self.session_mgr = device
                .Activate::<IAudioSessionManager2>(CLSCTX_ALL, None)
                .ok();
            self.last_device_id = id_str.clone();
            self.device_name = device_friendly_name(&device);
        }

        if cur_comm_id != self.last_comm_id {
            if !cur_comm_id.is_empty() && cur_comm_id != self.last_device_id {
                self.comm_session_mgr = comm_opt
                    .and_then(|(_, d)| d.Activate::<IAudioSessionManager2>(CLSCTX_ALL, None).ok());
            } else {
                self.comm_session_mgr = None;
            }
            self.last_comm_id = cur_comm_id.clone();
        }

        let mut dev_list = Vec::new();
        if let Ok(col) = self.enumerator.EnumAudioEndpoints(eRender, DEVICE_STATE_ACTIVE) {
            let count = col.GetCount().unwrap_or(0);
            for i in 0..count {
                if let Ok(d) = col.Item(i) {
                    let did = device_id(&d);
                    let name = device_friendly_name(&d);
                    dev_list.push(AudioDeviceInfo {
                        is_default: did == self.last_device_id,
                        is_comm: did == self.last_comm_id,
                        id: did,
                        name,
                    });
                }
            }
        }
        self.devices = dev_list;
        Ok(())
    }

    unsafe fn get_icon(&mut self, exe_path: &str) -> isize {
        if exe_path.is_empty() {
            return 0;
        }
        if let Some(&cached) = self.icon_cache.get(exe_path) {
            return cached;
        }
        let mut wide: Vec<u16> = exe_path.encode_utf16().collect();
        wide.push(0);
        let mut info = SHFILEINFOW::default();
        let res = SHGetFileInfoW(
            PCWSTR(wide.as_ptr()),
            FILE_ATTRIBUTE_NORMAL,
            Some(&mut info),
            std::mem::size_of::<SHFILEINFOW>() as u32,
            SHGFI_ICON | SHGFI_SMALLICON,
        );
        let hicon = if res != 0 && !info.hIcon.is_invalid() {
            info.hIcon.0 as isize
        } else {
            0
        };
        self.icon_cache.insert(exe_path.to_string(), hicon);
        hicon
    }

    unsafe fn enumerate_groups(&mut self, fg_exe_lower: &str) -> Vec<ManagedGroup> {
        let mut by_key: HashMap<String, ManagedGroup> = HashMap::new();
        let mut managers = Vec::with_capacity(2);
        if let Some(m) = self.session_mgr.clone() {
            managers.push(m);
        }
        // Also collect eCommunications sessions (e.g. Discord/Teams calls on a separate headset)
        if let Some(cm) = self.comm_session_mgr.clone() {
            managers.push(cm);
        }

        for mgr in managers {
            let Ok(enumerator): Result<IAudioSessionEnumerator, _> = mgr.GetSessionEnumerator() else {
                continue;
            };
            let Ok(count) = enumerator.GetCount() else {
                continue;
            };

            for i in 0..count {
            let Ok(ctrl) = enumerator.GetSession(i) else {
                continue;
            };
            let Ok(ctrl2) = ctrl.cast::<IAudioSessionControl2>() else {
                continue;
            };
            let Ok(state) = ctrl2.GetState() else {
                continue;
            };
            if state == AudioSessionStateExpired {
                continue;
            }
            let Ok(simple) = ctrl.cast::<ISimpleAudioVolume>() else {
                continue;
            };
            let peak = ctrl
                .cast::<IAudioMeterInformation>()
                .ok()
                .and_then(|m| m.GetPeakValue().ok())
                .unwrap_or(0.0)
                .clamp(0.0, 1.0);
            let vol = simple.GetMasterVolume().unwrap_or(1.0).clamp(0.0, 1.0);
            let muted = simple.GetMute().map(|b| b.as_bool()).unwrap_or(false);
            let is_sys = ctrl2.IsSystemSoundsSession() == S_OK;
            let pid = ctrl2.GetProcessId().unwrap_or(0);

            let (key, exe_name, exe_path, display_name) = if is_sys || pid == 0 {
                (
                    "__system__".to_string(),
                    "System".to_string(),
                    String::new(),
                    "System Sounds".to_string(),
                )
            } else {
                let path = query_process_exe_path(pid).unwrap_or_default();
                let exe = if !path.is_empty() {
                    Path::new(&path)
                        .file_name()
                        .and_then(|s| s.to_str())
                        .unwrap_or("Unknown.exe")
                        .to_string()
                } else {
                    format!("pid-{pid}.exe")
                };
                let raw_session_name = ctrl2
                    .GetDisplayName()
                    .ok()
                    .map(|p| {
                        let s = pwstr_to_string(p);
                        CoTaskMemFree(Some(p.0 as *const _));
                        s
                    })
                    .unwrap_or_default();
                let friendly = resolve_friendly_name(&exe, &raw_session_name);
                (exe.to_ascii_lowercase(), exe, path, friendly)
            };

            let icon_raw = if key == "__system__" {
                0
            } else {
                self.get_icon(&exe_path)
            };
            let is_active_audio = state == AudioSessionStateActive;
            let is_foreground = !fg_exe_lower.is_empty() && key == fg_exe_lower;

            if let Some(group) = by_key.get_mut(&key) {
                group.info.peak = group.info.peak.max(peak);
                group.info.is_active_audio |= is_active_audio;
                group.info.is_foreground |= is_foreground;
                if is_active_audio && group.info.volume == 0.0 && vol > 0.0 {
                    group.info.volume = vol;
                }
                if !group.info.pids.contains(&pid) {
                    group.info.pids.push(pid);
                }
                if group.info.icon_raw == 0 && icon_raw != 0 {
                    group.info.icon_raw = icon_raw;
                }
                group.controls.push(simple);
            } else {
                by_key.insert(
                    key.clone(),
                    ManagedGroup {
                        info: AppAudioInfo {
                            key,
                            exe_name,
                            display_name,
                            exe_path,
                            window_titles: Vec::new(),
                            volume: vol,
                            muted,
                            peak,
                            is_active_audio,
                            is_foreground,
                            icon_raw,
                            pids: vec![pid],
                        },
                        controls: vec![simple],
                    },
                );
            }
        }
        }

        let mut list: Vec<ManagedGroup> = by_key.into_values().collect();
        // Attach visible window titles for browser sessions so `site:<kw>` rules can match.
        let browser_titles = collect_browser_titles(&list);
        for g in &mut list {
            if let Some(titles) = browser_titles.get(&g.info.key) {
                g.info.window_titles = titles.clone();
            }
        }
        // Keep System Sounds at the end, sort foreground + active audio apps cleanly near top.
        list.sort_by(|a, b| {
            let a_sys = a.info.key == "__system__";
            let b_sys = b.info.key == "__system__";
            a_sys
                .cmp(&b_sys)
                .then_with(|| a.info.display_name.to_lowercase().cmp(&b.info.display_name.to_lowercase()))
        });
        list
    }
}

impl Drop for ComAudio {
    fn drop(&mut self) {
        if let Some(client) = self.notifier.take() {
            unsafe {
                let _ = self.enumerator.UnregisterEndpointNotificationCallback(&client);
            }
        }
        for (_, h) in self.icon_cache.drain() {
            if h != 0 {
                unsafe {
                    let _ = DestroyIcon(HICON(h as *mut _));
                }
            }
        }
    }
}

fn audio_worker(
    rx: Receiver<AudioCommand>,
    wake_tx: Sender<AudioCommand>,
    snapshot: Arc<Mutex<AudioSnapshot>>,
    ui_hwnd: isize,
    ui_notify_msg: u32,
    on_feedback: FeedbackCallback,
) {
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        let mut com = match ComAudio::new(wake_tx) {
            Ok(c) => c,
            Err(e) => {
                if let Ok(mut s) = snapshot.lock() {
                    s.last_error = Some(format!("Audio init failed: {e}"));
                }
                CoUninitialize();
                return;
            }
        };

        let mut fast_polling = false;
        let mut last_device_check = Instant::now() - Duration::from_secs(10);
        let mut last_full_refresh = Instant::now() - Duration::from_secs(10);
        let mut cached_groups: Vec<ManagedGroup> = Vec::new();
        let mut cached_fg = String::new();
        let mut active_fades: Vec<FadeJob> = Vec::new();

        loop {
            let poll_interval = if !active_fades.is_empty() {
                Duration::from_millis(16) // ~60 Hz smooth volume ramping during 250ms fade
            } else if fast_polling {
                Duration::from_millis(45) // ~22 Hz smooth meters while flyout is visible
            } else {
                Duration::from_millis(750) // very low idle CPU when hidden in tray
            };

            let mut dirty = false;
            let mut should_exit = false;

            let first = rx.recv_timeout(poll_interval);
            let mut cmds = Vec::new();
            match first {
                Ok(c) => cmds.push(c),
                Err(mpsc::RecvTimeoutError::Timeout) => {}
                Err(mpsc::RecvTimeoutError::Disconnected) => break,
            }
            while let Ok(c) = rx.try_recv() {
                cmds.push(c);
            }

            if !cmds.is_empty() {
                // Ensure we have fresh sessions before applying any command.
                let _ = com.refresh_device();
                cached_fg = foreground_exe_name().to_ascii_lowercase();
                cached_groups = com.enumerate_groups(&cached_fg);
            }

            for cmd in cmds {
                match cmd {
                    AudioCommand::Shutdown => {
                        should_exit = true;
                        break;
                    }
                    AudioCommand::SetFastPolling(fast) => {
                        fast_polling = fast;
                        dirty = true;
                    }
                    AudioCommand::ForceRefresh => {
                        dirty = true;
                    }
                    AudioCommand::SetMasterVolume(v) => {
                        let clamped = v.clamp(0.0, 1.0);
                        if let Some(ep) = &com.endpoint_vol {
                            let _ = ep.SetMasterVolumeLevelScalar(clamped, std::ptr::null());
                            if clamped > 0.0 && ep.GetMute().map(|b| b.as_bool()).unwrap_or(false) {
                                let _ = ep.SetMute(false, std::ptr::null());
                            }
                        }
                        dirty = true;
                    }
                    AudioCommand::AdjustMasterVolume(delta) => {
                        if let Some(ep) = &com.endpoint_vol {
                            let cur = ep.GetMasterVolumeLevelScalar().unwrap_or(0.5);
                            let next = (cur + delta).clamp(0.0, 1.0);
                            let _ = ep.SetMasterVolumeLevelScalar(next, std::ptr::null());
                            let muted = if next > 0.0 && delta > 0.0 {
                                let _ = ep.SetMute(false, std::ptr::null());
                                false
                            } else {
                                ep.GetMute().map(|b| b.as_bool()).unwrap_or(false)
                            };
                            on_feedback(AudioFeedback {
                                title: "Master Output".to_string(),
                                subtitle: "System Output".to_string(),
                                volume: (next * 100.0).round() as u8,
                                muted,
                                color: Some((0xF0, 0xA8, 0x30)),
                            });
                        }
                        dirty = true;
                    }
                    AudioCommand::ToggleMasterMute => {
                        if let Some(ep) = &com.endpoint_vol {
                            let muted = !ep.GetMute().map(|b| b.as_bool()).unwrap_or(false);
                            let _ = ep.SetMute(muted, std::ptr::null());
                            let vol = (ep.GetMasterVolumeLevelScalar().unwrap_or(0.0) * 100.0)
                                .round() as u8;
                            on_feedback(AudioFeedback {
                                title: "Master Output".to_string(),
                                subtitle: if muted { "Muted" } else { "Unmuted" }.to_string(),
                                volume: vol,
                                muted,
                                color: Some((0xF0, 0xA8, 0x30)),
                            });
                        }
                        dirty = true;
                    }
                    AudioCommand::SetMasterMute(muted) => {
                        if let Some(ep) = &com.endpoint_vol {
                            let _ = ep.SetMute(muted, std::ptr::null());
                        }
                        dirty = true;
                    }
                    AudioCommand::SetAppVolume { key, volume } => {
                        active_fades.retain(|f| f.key != key);
                        let clamped = volume.clamp(0.0, 1.0);
                        if let Some(g) = cached_groups.iter().find(|g| g.info.key == key) {
                            for c in &g.controls {
                                let _ = c.SetMasterVolume(clamped, std::ptr::null());
                                if clamped > 0.0
                                    && c.GetMute().map(|b| b.as_bool()).unwrap_or(false)
                                {
                                    let _ = c.SetMute(false, std::ptr::null());
                                }
                            }
                        }
                        dirty = true;
                    }
                    AudioCommand::AdjustAppVolume { key, delta } => {
                        if let Some(g) = cached_groups.iter().find(|g| g.info.key == key) {
                            let next = (g.info.volume + delta).clamp(0.0, 1.0);
                            for c in &g.controls {
                                let _ = c.SetMasterVolume(next, std::ptr::null());
                                if next > 0.0 && delta > 0.0 {
                                    let _ = c.SetMute(false, std::ptr::null());
                                }
                            }
                            let muted = if next > 0.0 && delta > 0.0 {
                                false
                            } else {
                                g.info.muted
                            };
                            on_feedback(AudioFeedback {
                                title: g.info.display_name.clone(),
                                subtitle: "Wheel target".to_string(),
                                volume: (next * 100.0).round() as u8,
                                muted,
                                color: Some((0xF0, 0xA8, 0x30)),
                            });
                        } else {
                            // If pinned app isn't playing right now, notify cleanly.
                            on_feedback(AudioFeedback {
                                title: pretty_exe_name(&key),
                                subtitle: "Not playing audio".to_string(),
                                volume: 0,
                                muted: true,
                                color: Some((148, 163, 184)),
                            });
                        }
                        dirty = true;
                    }
                    AudioCommand::ToggleAppMute { key } => {
                        if let Some(g) = cached_groups.iter().find(|g| g.info.key == key) {
                            let new_mute = !g.info.muted;
                            for c in &g.controls {
                                let _ = c.SetMute(new_mute, std::ptr::null());
                            }
                            on_feedback(AudioFeedback {
                                title: g.info.display_name.clone(),
                                subtitle: if new_mute { "Muted" } else { "Unmuted" }.to_string(),
                                volume: (g.info.volume * 100.0).round() as u8,
                                muted: new_mute,
                                color: Some((16, 185, 129)),
                            });
                        }
                        dirty = true;
                    }
                    AudioCommand::SetAppMute { key, muted } => {
                        if let Some(g) = cached_groups.iter().find(|g| g.info.key == key) {
                            for c in &g.controls {
                                let _ = c.SetMute(muted, std::ptr::null());
                            }
                        }
                        dirty = true;
                    }
                    AudioCommand::AdjustForegroundVolume { delta } => {
                        let fg_key = cached_fg.clone();
                        if let Some(g) = cached_groups.iter().find(|g| g.info.key == fg_key) {
                            let next = (g.info.volume + delta).clamp(0.0, 1.0);
                            for c in &g.controls {
                                let _ = c.SetMasterVolume(next, std::ptr::null());
                                if next > 0.0 && delta > 0.0 {
                                    let _ = c.SetMute(false, std::ptr::null());
                                }
                            }
                            let muted = if next > 0.0 && delta > 0.0 {
                                false
                            } else {
                                g.info.muted
                            };
                            on_feedback(AudioFeedback {
                                title: g.info.display_name.clone(),
                                subtitle: "Focused app".to_string(),
                                volume: (next * 100.0).round() as u8,
                                muted,
                                color: Some((0xF0, 0xA8, 0x30)),
                            });
                        } else if !fg_key.is_empty() {
                            on_feedback(AudioFeedback {
                                title: pretty_exe_name(&fg_key),
                                subtitle: "No audio session".to_string(),
                                volume: 0,
                                muted: true,
                                color: Some((148, 163, 184)),
                            });
                        }
                        dirty = true;
                    }
                    AudioCommand::ToggleForegroundMute => {
                        let fg_key = cached_fg.clone();
                        if let Some(g) = cached_groups.iter().find(|g| g.info.key == fg_key) {
                            let new_mute = !g.info.muted;
                            for c in &g.controls {
                                let _ = c.SetMute(new_mute, std::ptr::null());
                            }
                            on_feedback(AudioFeedback {
                                title: g.info.display_name.clone(),
                                subtitle: if new_mute { "Focused Muted" } else { "Focused Unmuted" }
                                    .to_string(),
                                volume: (g.info.volume * 100.0).round() as u8,
                                muted: new_mute,
                                color: Some((245, 158, 11)),
                            });
                        }
                        dirty = true;
                    }
                    AudioCommand::SetGroupVolumes(pairs) => {
                        for (k, volume) in pairs {
                            active_fades.retain(|f| f.key != k);
                            let clamped = volume.clamp(0.0, 1.0);
                            if let Some(g) = cached_groups.iter().find(|g| g.info.key == k) {
                                for c in &g.controls {
                                    let _ = c.SetMasterVolume(clamped, std::ptr::null());
                                    if clamped > 0.0
                                        && c.GetMute().map(|b| b.as_bool()).unwrap_or(false)
                                    {
                                        let _ = c.SetMute(false, std::ptr::null());
                                    }
                                }
                            }
                        }
                        dirty = true;
                    }
                    AudioCommand::ToggleGroupMute { keys } => {
                        let any_unmuted = keys.iter().any(|k| {
                            cached_groups
                                .iter()
                                .find(|g| &g.info.key == k)
                                .map(|g| !g.info.muted)
                                .unwrap_or(false)
                        });
                        for k in &keys {
                            if let Some(g) = cached_groups.iter().find(|g| &g.info.key == k) {
                                for c in &g.controls {
                                    let _ = c.SetMute(any_unmuted, std::ptr::null());
                                }
                            }
                        }
                        dirty = true;
                    }
                    AudioCommand::SetDefaultDevice { device_id: did, name } => {
                        if set_default_audio_endpoint(&did) {
                            let _ = com.refresh_device();
                            on_feedback(AudioFeedback {
                                title: "Output device".to_string(),
                                subtitle: name,
                                volume: (com
                                    .endpoint_vol
                                    .as_ref()
                                    .and_then(|e| e.GetMasterVolumeLevelScalar().ok())
                                    .unwrap_or(1.0)
                                    * 100.0)
                                    .round() as u8,
                                muted: false,
                                color: Some((0xF0, 0xA8, 0x30)),
                            });
                        }
                        dirty = true;
                    }
                    AudioCommand::ApplyMode {
                        mode,
                        categories,
                        quiet,
                        smooth_fade,
                    } => {
                        if mode.set_master && !quiet {
                            if let Some(ep) = &com.endpoint_vol {
                                let _ = ep.SetMasterVolumeLevelScalar(
                                    (mode.master_volume as f32 / 100.0).clamp(0.0, 1.0),
                                    std::ptr::null(),
                                );
                                let _ = ep.SetMute(mode.master_mute, std::ptr::null());
                            }
                        }
                        let mut applied_count = 0usize;
                        for g in &cached_groups {
                            if g.info.key == "__system__" {
                                continue;
                            }
                            let is_active = !cached_fg.is_empty() && g.info.key == cached_fg;
                            if let Some(rule) = resolve_mode_rule(
                                &mode,
                                &g.info.exe_name,
                                &g.info.exe_path,
                                is_active,
                                &g.info.window_titles,
                                &categories,
                            ) {
                                let target = (rule.volume as f32 / 100.0).clamp(0.0, 1.0);
                                active_fades.retain(|f| f.key != g.info.key);
                                if smooth_fade && (g.info.volume - target).abs() > 0.01 {
                                    // Unmute immediately if fading up so the ramp is audible
                                    if !rule.mute && g.info.muted {
                                        for c in &g.controls {
                                            let _ = c.SetMute(false, std::ptr::null());
                                        }
                                    }
                                    active_fades.push(FadeJob {
                                        key: g.info.key.clone(),
                                        start: g.info.volume,
                                        target,
                                        mute_after: rule.mute,
                                        started_at: Instant::now(),
                                        duration: Duration::from_millis(250),
                                        controls: g.controls.clone(),
                                    });
                                } else {
                                    for c in &g.controls {
                                        let _ = c.SetMasterVolume(target, std::ptr::null());
                                        let _ = c.SetMute(rule.mute, std::ptr::null());
                                    }
                                }
                                applied_count += 1;
                            }
                        }
                        if !quiet {
                            let col = crate::config::parse_hex_color(&mode.color);
                            on_feedback(AudioFeedback {
                                title: format!("Mode: {}", mode.name),
                                subtitle: format!("Updated {} app(s)", applied_count),
                                volume: 100,
                                muted: false,
                                color: Some(col),
                            });
                        }
                        dirty = true;
                    }
                    AudioCommand::ApplyMix {
                        targets,
                        label,
                        smooth_fade,
                    } => {
                        let mut applied_count = 0usize;
                        for (key, vol_pct, mute) in targets {
                            if let Some(g) = cached_groups.iter().find(|g| g.info.key == key) {
                                let target = (vol_pct as f32 / 100.0).clamp(0.0, 1.0);
                                active_fades.retain(|f| f.key != key);
                                if smooth_fade && (g.info.volume - target).abs() > 0.01 {
                                    if !mute && g.info.muted {
                                        for c in &g.controls {
                                            let _ = c.SetMute(false, std::ptr::null());
                                        }
                                    }
                                    active_fades.push(FadeJob {
                                        key,
                                        start: g.info.volume,
                                        target,
                                        mute_after: mute,
                                        started_at: Instant::now(),
                                        duration: Duration::from_millis(250),
                                        controls: g.controls.clone(),
                                    });
                                } else {
                                    for c in &g.controls {
                                        let _ = c.SetMasterVolume(target, std::ptr::null());
                                        let _ = c.SetMute(mute, std::ptr::null());
                                    }
                                }
                                applied_count += 1;
                            }
                        }
                        on_feedback(AudioFeedback {
                            title: label,
                            subtitle: format!("Updated {} app(s)", applied_count),
                            volume: 100,
                            muted: false,
                            color: Some((0xF0, 0xA8, 0x30)),
                        });
                        dirty = true;
                    }
                }
            }

            if should_exit {
                break;
            }

            // Step any active 250ms smooth fade ramps
            if !active_fades.is_empty() {
                let now = Instant::now();
                active_fades.retain(|job| {
                    let t = (now.duration_since(job.started_at).as_secs_f32()
                        / job.duration.as_secs_f32())
                    .clamp(0.0, 1.0);
                    let e = ease_out_cubic(t);
                    let cur = (job.start + (job.target - job.start) * e).clamp(0.0, 1.0);
                    for c in &job.controls {
                        let _ = c.SetMasterVolume(cur, std::ptr::null());
                        if t >= 1.0 && job.mute_after {
                            let _ = c.SetMute(true, std::ptr::null());
                        }
                    }
                    t < 1.0
                });
                dirty = true;
            }

            // Instant refresh on IMMNotificationClient event, plus 10s safety net.
            if com.device_dirty.swap(false, Ordering::AcqRel)
                || last_device_check.elapsed() >= Duration::from_secs(10)
            {
                let _ = com.refresh_device();
                last_device_check = Instant::now();
                dirty = true;
            }

        // 1. Update foreground + enumerate sessions; notify UI periodically even when hidden
        // so auto-trigger and new-session enforcement stay responsive.
        let needs_update = dirty
            || fast_polling
            || last_full_refresh.elapsed() >= Duration::from_millis(750);

            if needs_update {
                cached_fg = foreground_exe_name().to_ascii_lowercase();
                cached_groups = com.enumerate_groups(&cached_fg);
                let master_volume = com
                    .endpoint_vol
                    .as_ref()
                    .and_then(|e| e.GetMasterVolumeLevelScalar().ok())
                    .unwrap_or(1.0)
                    .clamp(0.0, 1.0);
                let master_muted = com
                    .endpoint_vol
                    .as_ref()
                    .and_then(|e| e.GetMute().ok())
                    .map(|b| b.as_bool())
                    .unwrap_or(false);
                let master_peak = com
                    .endpoint_meter
                    .as_ref()
                    .and_then(|m| m.GetPeakValue().ok())
                    .unwrap_or(0.0)
                    .clamp(0.0, 1.0);

                let apps: Vec<AppAudioInfo> =
                    cached_groups.iter().map(|g| g.info.clone()).collect();

                if let Ok(mut s) = snapshot.lock() {
                    s.master_volume = master_volume;
                    s.master_muted = master_muted;
                    s.master_peak = master_peak;
                    s.device_name = com.device_name.clone();
                    s.devices = com.devices.clone();
                    s.foreground_exe = cached_fg.clone();
                    s.apps = apps;
                    s.last_error = None;
                }
                last_full_refresh = Instant::now();

                if ui_hwnd != 0 && needs_update {
                    use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
                    use windows::Win32::UI::WindowsAndMessaging::PostMessageW;
                    let _ = PostMessageW(
                        HWND(ui_hwnd as *mut _),
                        ui_notify_msg,
                        WPARAM(0),
                        LPARAM(0),
                    );
                }
            }
        }

        drop(com);
        CoUninitialize();
    }
}

unsafe fn query_process_exe_path(pid: u32) -> Option<String> {
    let handle = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
    let mut buf = vec![0u16; MAX_PATH as usize * 2];
    let mut size = buf.len() as u32;
    let ok = QueryFullProcessImageNameW(handle, PROCESS_NAME_WIN32, PWSTR(buf.as_mut_ptr()), &mut size);
    let _ = CloseHandle(handle);
    if ok.is_ok() && size > 0 {
        Some(String::from_utf16_lossy(&buf[..size as usize]))
    } else {
        None
    }
}

pub fn foreground_exe_name() -> String {
    unsafe {
        let hwnd = GetForegroundWindow();
        if hwnd.0.is_null() {
            return String::new();
        }
        let mut pid = 0u32;
        GetWindowThreadProcessId(hwnd, Some(&mut pid));
        if pid == 0 {
            return String::new();
        }
        // Ignore our own window so switching inside PulseMix doesn't overwrite target.
        if pid == std::process::id() {
            return String::new();
        }
        if let Some(path) = query_process_exe_path(pid) {
            return Path::new(&path)
                .file_name()
                .and_then(|s| s.to_str())
                .unwrap_or("")
                .to_string();
        }
        String::new()
    }
}

pub fn resolve_friendly_name(exe: &str, raw_session_name: &str) -> String {
    let lower = exe.to_ascii_lowercase();
    match lower.as_str() {
        "spotify.exe" => return "Spotify".to_string(),
        "discord.exe" => return "Discord".to_string(),
        "chrome.exe" => return "Google Chrome".to_string(),
        "msedge.exe" => return "Microsoft Edge".to_string(),
        "firefox.exe" => return "Firefox".to_string(),
        "brave.exe" => return "Brave".to_string(),
        "opera.exe" => return "Opera".to_string(),
        "valorant-win64-shipping.exe" => return "VALORANT".to_string(),
        "league of legends.exe" | "leagueclientux.exe" => return "League of Legends".to_string(),
        "cs2.exe" => return "Counter-Strike 2".to_string(),
        "steam.exe" | "steamwebhelper.exe" => return "Steam".to_string(),
        "obs64.exe" => return "OBS Studio".to_string(),
        "vlc.exe" => return "VLC".to_string(),
        "code.exe" => return "VS Code".to_string(),
        "telegram.exe" => return "Telegram".to_string(),
        "whatsapp.exe" => return "WhatsApp".to_string(),
        "teams.exe" => return "Teams (Classic)".to_string(),
        "ms-teams.exe" => return "Microsoft Teams".to_string(),
        "teamspeak.exe" => return "TeamSpeak".to_string(),
        "ts3client_win64.exe" => return "TeamSpeak 3".to_string(),
        "tslgame.exe" => return "PUBG".to_string(),
        "nvcontainer.exe" => return "NVIDIA".to_string(),
        _ => {}
    }
    if !raw_session_name.is_empty() && !raw_session_name.starts_with('@') {
        return raw_session_name.to_string();
    }
    pretty_exe_name(exe)
}

struct TitleCollectCtx {
    pid_to_key: HashMap<u32, String>,
    fg_hwnd: isize,
    results: HashMap<String, Vec<String>>,
}

unsafe extern "system" fn enum_browser_windows_cb(hwnd: HWND, lparam: LPARAM) -> BOOL {
    if !IsWindowVisible(hwnd).as_bool() {
        return BOOL(1);
    }
    let ctx = &mut *(lparam.0 as *mut TitleCollectCtx);
    let mut pid = 0u32;
    GetWindowThreadProcessId(hwnd, Some(&mut pid));
    if let Some(key) = ctx.pid_to_key.get(&pid) {
        let mut buf = [0u16; 256];
        let len = GetWindowTextW(hwnd, &mut buf);
        if len > 0 {
            let title = String::from_utf16_lossy(&buf[..len as usize]);
            if !title.trim().is_empty() {
                let entry = ctx.results.entry(key.clone()).or_default();
                if hwnd.0 as isize == ctx.fg_hwnd {
                    entry.insert(0, title);
                } else {
                    entry.push(title);
                }
            }
        }
    }
    BOOL(1)
}

unsafe fn collect_browser_titles(groups: &[ManagedGroup]) -> HashMap<String, Vec<String>> {
    let mut pid_to_key = HashMap::new();
    for g in groups {
        if is_browser(&g.info.exe_name) {
            for &pid in &g.info.pids {
                pid_to_key.insert(pid, g.info.key.clone());
            }
        }
    }
    if pid_to_key.is_empty() {
        return HashMap::new();
    }
    let mut ctx = TitleCollectCtx {
        pid_to_key,
        fg_hwnd: GetForegroundWindow().0 as isize,
        results: HashMap::new(),
    };
    let _ = EnumWindows(
        Some(enum_browser_windows_cb),
        LPARAM(&mut ctx as *mut _ as isize),
    );
    ctx.results
}

unsafe fn device_id(device: &IMMDevice) -> String {
    let Ok(id_pwstr) = device.GetId() else {
        return String::new();
    };
    let s = pwstr_to_string(id_pwstr);
    CoTaskMemFree(Some(id_pwstr.0 as *const _));
    s
}

unsafe fn device_friendly_name(device: &IMMDevice) -> String {
    let Ok(store) = device.OpenPropertyStore(STGM_READ) else {
        return "Output Device".to_string();
    };
    let Ok(prop) = store.GetValue(&PKEY_Device_FriendlyName) else {
        return "Output Device".to_string();
    };
    let s = prop.to_string();
    if s.trim().is_empty() {
        "Output Device".to_string()
    } else {
        s
    }
}

/// Switches Windows' default audio output device across Console, Multimedia, and Communications
/// using the standard `IPolicyConfig` COM interface (same mechanism used by EarTrumpet/SoundSwitch).
unsafe fn set_default_audio_endpoint(dev_id: &str) -> bool {
    const CLSID_POLICY_CONFIG: GUID = GUID::from_u128(0x870af99c_171d_4f9e_af0d_e63df40c2bc9);
    const IID_POLICY_CONFIG: GUID = GUID::from_u128(0xf8679f50_850a_41cf_9c72_430f290290c8);

    #[repr(C)]
    struct IPolicyConfigVtbl {
        base: windows::core::IUnknown_Vtbl,
        _get_mix_format: *const std::ffi::c_void,
        _get_device_format: *const std::ffi::c_void,
        _reset_device_format: *const std::ffi::c_void,
        _set_device_format: *const std::ffi::c_void,
        _get_processing_period: *const std::ffi::c_void,
        _set_processing_period: *const std::ffi::c_void,
        _get_share_mode: *const std::ffi::c_void,
        _set_share_mode: *const std::ffi::c_void,
        _get_property_value: *const std::ffi::c_void,
        _set_property_value: *const std::ffi::c_void,
        set_default_endpoint: unsafe extern "system" fn(
            this: *mut std::ffi::c_void,
            wsz_device_id: PCWSTR,
            role: ERole,
        ) -> windows::core::HRESULT,
        _set_endpoint_visibility: *const std::ffi::c_void,
    }

    let mut raw: *mut std::ffi::c_void = std::ptr::null_mut();
    let hr = windows::Win32::System::Com::CoCreateInstance::<_, windows::core::IUnknown>(
        &CLSID_POLICY_CONFIG,
        None,
        CLSCTX_ALL,
    );
    let Ok(unk) = hr else {
        return false;
    };
    if unk.query(&IID_POLICY_CONFIG, &mut raw).is_err() || raw.is_null() {
        return false;
    }

    let vtbl = &**(raw as *const *const IPolicyConfigVtbl);
    let mut wide: Vec<u16> = dev_id.encode_utf16().collect();
    wide.push(0);
    let ptr = PCWSTR(wide.as_ptr());

    let ok1 = (vtbl.set_default_endpoint)(raw, ptr, eConsole).is_ok();
    let ok2 = (vtbl.set_default_endpoint)(raw, ptr, eMultimedia).is_ok();
    let ok3 = (vtbl.set_default_endpoint)(raw, ptr, eCommunications).is_ok();
    let _ = (vtbl.base.Release)(raw);
    ok1 || ok2 || ok3
}

unsafe fn pwstr_to_string(p: PWSTR) -> String {
    if p.0.is_null() {
        return String::new();
    }
    let mut len = 0usize;
    while *p.0.add(len) != 0 {
        len += 1;
    }
    String::from_utf16_lossy(std::slice::from_raw_parts(p.0, len))
}
