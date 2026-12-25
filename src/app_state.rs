use crate::audio::AppAudioInfo;
use crate::config::{Config, Hotkey, ModeRule, ModeTrigger, TriggerOn, VolumeMode, MODE_COLORS};
use windows::core::{w, PCWSTR};
use windows::Win32::System::Registry::{
    RegCloseKey, RegDeleteValueW, RegOpenKeyExW, RegSetValueExW, HKEY, HKEY_CURRENT_USER,
    KEY_SET_VALUE, REG_SZ,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tab {
    Auto,
    Mixer,
    Modes,
    Categories,
    Bindings,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EditorTab {
    Basic,
    Advanced,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HotkeyTarget {
    ToggleMixer,
    CycleMode,
    CycleWheelTarget,
    ActiveVolUp,
    ActiveVolDown,
    ActiveMute,
    ModeHotkey(String),
    EditorHotkey,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TextField {
    None,
    ModeName,
    CustomRuleExe,
    CategoryExe,
    GroupName,
}

#[derive(Debug, Clone)]
pub struct ModeEditor {
    pub is_new: bool,
    pub original_id: Option<String>,
    pub name: String,
    pub color: String,
    pub set_master: bool,
    pub master_volume: u8,
    pub master_mute: bool,
    pub hotkey: Option<Hotkey>,
    pub triggers: Vec<ModeTrigger>,
    pub rules: Vec<ModeRule>,
    pub custom_exe_input: String,
    pub scroll_y: f32,
    pub tab: EditorTab,
}

impl ModeEditor {
    pub fn new_blank() -> Self {
        Self {
            is_new: true,
            original_id: None,
            name: "My Custom Mode".to_string(),
            color: MODE_COLORS[4].to_string(),
            set_master: false,
            master_volume: 100,
            master_mute: false,
            hotkey: None,
            triggers: Vec::new(),
            rules: vec![
                ModeRule::new("@active", "Focused App", 100, false),
                ModeRule::new("@others", "All Other Apps", 50, false),
            ],
            custom_exe_input: String::new(),
            scroll_y: 0.0,
            tab: EditorTab::Basic,
        }
    }

    pub fn from_mode(mode: &VolumeMode) -> Self {
        Self {
            is_new: false,
            original_id: Some(mode.id.clone()),
            name: mode.name.clone(),
            color: mode.color.clone(),
            set_master: mode.set_master,
            master_volume: mode.master_volume,
            master_mute: mode.master_mute,
            hotkey: mode.hotkey.clone(),
            triggers: mode.triggers.clone(),
            rules: mode.rules.clone(),
            custom_exe_input: String::new(),
            scroll_y: 0.0,
            tab: EditorTab::Basic,
        }
    }

    pub fn capture_from_apps(&mut self, apps: &[AppAudioInfo], master_vol: f32, master_muted: bool) {
        self.set_master = false;
        self.master_volume = (master_vol * 100.0).round() as u8;
        self.master_mute = master_muted;
        for app in apps {
            if app.key == "__system__" {
                continue;
            }
            let vol = (app.volume * 100.0).round() as u8;
            if let Some(existing) = self
                .rules
                .iter_mut()
                .find(|r| r.target.eq_ignore_ascii_case(&app.exe_name))
            {
                existing.volume = vol;
                existing.mute = app.muted;
                existing.label = app.display_name.clone();
            } else {
                self.rules.push(ModeRule::new(
                    app.exe_name.clone(),
                    app.display_name.clone(),
                    vol,
                    app.muted,
                ));
            }
        }
    }

    pub fn add_or_update_rule(&mut self, target: &str, label: &str, vol: u8, mute: bool) {
        let t = target.trim();
        if t.is_empty() {
            return;
        }
        if let Some(existing) = self
            .rules
            .iter_mut()
            .find(|r| r.target.eq_ignore_ascii_case(t))
        {
            existing.volume = vol.min(100);
            existing.mute = mute;
            if !label.is_empty() {
                existing.label = label.to_string();
            }
            return;
        }
        self.rules.push(ModeRule::new(t, label, vol, mute));
    }

    pub fn toggle_trigger(&mut self, target: &str) {
        if let Some(pos) = self
            .triggers
            .iter()
            .position(|t| t.target.eq_ignore_ascii_case(target))
        {
            self.triggers.remove(pos);
        } else {
            self.triggers.push(ModeTrigger::new(target, TriggerOn::Running));
        }
    }

    pub fn into_mode(self, cfg: &Config) -> VolumeMode {
        let name = if self.name.trim().is_empty() {
            "Custom Mode".to_string()
        } else {
            self.name.trim().to_string()
        };
        let id = if self.is_new {
            cfg.unique_mode_id(&name)
        } else {
            self.original_id.unwrap_or_else(|| cfg.unique_mode_id(&name))
        };
        VolumeMode {
            id,
            name,
            color: self.color,
            set_master: self.set_master,
            master_volume: self.master_volume.min(100),
            master_mute: self.master_mute,
            hotkey: self.hotkey,
            triggers: self.triggers,
            rules: self.rules,
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct RectF {
    pub l: f32,
    pub t: f32,
    pub r: f32,
    pub b: f32,
}

impl RectF {
    pub fn new(l: f32, t: f32, r: f32, b: f32) -> Self {
        Self { l, t, r, b }
    }

    pub fn contains(&self, x: f32, y: f32) -> bool {
        x >= self.l && x <= self.r && y >= self.t && y <= self.b
    }

    pub fn frac_x(&self, x: f32) -> f32 {
        let w = (self.r - self.l).max(1.0);
        ((x - self.l) / w).clamp(0.0, 1.0)
    }
}

#[derive(Debug, Clone)]
pub enum HitAction {
    Close,
    TogglePin,
    SelectTab(Tab),
    ActivateMode(String),
    NewMode,
    EditMode(String),
    DuplicateMode(String),
    DeleteMode(String),
    SetWheelMaster,
    SetWheelActive,
    ToggleWheelApp { exe: String, label: String },
    MasterMute,
    MasterSlider,
    AppMute(String),
    AppSlider(String),
    AppDragHandle(String),
    CycleAppCategory { exe: String, path: String },
    GroupMute(String),
    GroupSlider(String),
    StartRenameGroup(String),
    SaveGroupToMode(String),
    Ungroup(String),
    ScrollModeStrip(i32),
    QuickAddToMode { exe: String, label: String, vol: u8, mute: bool },
    // Auto tab actions
    ApplyAutoMix,
    ToggleAutoApplyOnOpen,
    ResetHistory,
    ToggleAutoTrigger,
    SetAutoDebounce(u8),
    ToggleAutoReturn,
    CycleAutoFallback,
    ToggleAutoPreferFocus,
    ToggleSmoothFade,
    CycleOutputDevice,
    // Mode Editor actions
    EditorTab(EditorTab),
    EditorCancel,
    EditorSave,
    EditorFocusField(TextField),
    EditorPickColor(String),
    EditorToggleSetMaster,
    EditorMasterSlider,
    EditorMasterMute,
    EditorRecordHotkey,
    EditorClearHotkey,
    EditorCaptureCurrent,
    EditorAddRulePreset { target: String, label: String },
    EditorAddCustomExe,
    EditorToggleTrigger(String),
    EditorCycleTriggerMode(usize),
    EditorRuleSlider(usize),
    EditorRuleMute(usize),
    EditorRuleDelete(usize),
    // Categories tab actions
    SelectCategory(String),
    AssignAppCategory { exe: String, tag: String },
    RemoveAppCategory(String),
    AddCustomCategoryExe,
    // Bindings actions
    ToggleInterceptMedia,
    CycleScrollModifier,
    SetWheelStep(u8),
    ToggleOsd,
    ToggleStartup,
    RecordHotkey(HotkeyTarget),
    ClearHotkey(HotkeyTarget),
    OpenConfigFile,
}

#[derive(Debug, Clone)]
pub struct HitZone {
    pub rect: RectF,
    pub action: HitAction,
}

#[derive(Debug, Clone)]
pub enum DragTarget {
    None,
    MasterSlider(RectF),
    AppSlider { key: String, rect: RectF },
    GroupSlider {
        base_volumes: Vec<(String, f32)>,
        rect: RectF,
    },
    AppRow { key: String },
    EditorMasterSlider(RectF),
    EditorRuleSlider { index: usize, rect: RectF },
}

const RUN_KEY: PCWSTR = w!("Software\\Microsoft\\Windows\\CurrentVersion\\Run");
const VALUE_NAME: PCWSTR = w!("Fader");

pub fn set_launch_at_startup(enabled: bool) {
    unsafe {
        let mut hkey = HKEY::default();
        if RegOpenKeyExW(HKEY_CURRENT_USER, RUN_KEY, 0, KEY_SET_VALUE, &mut hkey).is_err() {
            return;
        }
        if enabled {
            if let Ok(exe) = std::env::current_exe() {
                let path = format!("\"{}\"", exe.to_string_lossy());
                let mut wide: Vec<u16> = path.encode_utf16().collect();
                wide.push(0);
                let bytes = std::slice::from_raw_parts(wide.as_ptr() as *const u8, wide.len() * 2);
                let _ = RegSetValueExW(hkey, VALUE_NAME, 0, REG_SZ, Some(bytes));
            }
        } else {
            let _ = RegDeleteValueW(hkey, VALUE_NAME);
        }
        let _ = RegCloseKey(hkey);
    }
}
