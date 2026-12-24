use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fs;
use std::path::PathBuf;

/// Special rule target matching whichever app/game currently owns the foreground window.
pub const TARGET_ACTIVE: &str = "@active";
/// Special rule target matching any running audio app not matched by a more specific rule.
pub const TARGET_OTHERS: &str = "@others";
pub const TARGET_GAME_COMP: &str = "@game_comp";
pub const TARGET_GAME_STORY: &str = "@game_story";
pub const TARGET_MUSIC: &str = "@music";
pub const TARGET_SOCIAL: &str = "@social";
pub const TARGET_CHATTING: &str = "@chatting";
pub const TARGET_BROWSER: &str = "@browser";
pub const SITE_PREFIX: &str = "site:";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TriggerOn {
    Running,
    Focus,
}

impl TriggerOn {
    pub fn toggle(self) -> Self {
        match self {
            TriggerOn::Running => TriggerOn::Focus,
            TriggerOn::Focus => TriggerOn::Running,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ModeTrigger {
    pub target: String,
    #[serde(default = "default_trigger_on")]
    pub on: TriggerOn,
}

fn default_trigger_on() -> TriggerOn {
    TriggerOn::Running
}

impl ModeTrigger {
    pub fn new(target: impl Into<String>, on: TriggerOn) -> Self {
        Self {
            target: target.into(),
            on,
        }
    }
}

/// Linked volume slider group (created via drag-and-drop in the Mixer).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct VolumeGroup {
    pub id: String,
    pub name: String,
    pub members: Vec<String>, // lowercase exe keys
}

/// Learned EMA volume sample for Auto-Mix (`context::exe_lower`).
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct UsageEntry {
    pub avg_volume: f32,
    pub muted_ratio: f32,
    pub samples: u32,
}

/// Dedicated settings controlling opt-in Auto-Trigger behavior.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct AutoSettings {
    /// Seconds to wait before auto-switching (avoids flicker on launchers/alt-tabs).
    pub debounce_secs: u8,
    /// Restore the mode you were using before the trigger app opened.
    pub return_to_previous: bool,
    /// Fallback mode when no trigger matches (used if return_to_previous is off or empty).
    pub fallback_mode_id: Option<String>,
    /// When true, Focus triggers outrank Running triggers.
    pub prefer_focus: bool,
}

impl Default for AutoSettings {
    fn default() -> Self {
        Self {
            debounce_secs: 2,
            return_to_previous: true,
            fallback_mode_id: None,
            prefer_focus: false,
        }
    }
}

/// Studio enamel accent palette choices offered in the custom mode creator.
pub const MODE_COLORS: &[&str] = &[
    "#F0A830", // Studio Amber
    "#E05246", // Signal Red
    "#57B374", // VU Green
    "#D97A4A", // Copper
    "#6A9EC2", // Steel Blue
    "#4CA6A8", // Teal
    "#C96A7A", // Muted Rose
    "#9E9A92", // Graphite Stone
];

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Hotkey {
    pub ctrl: bool,
    pub alt: bool,
    pub shift: bool,
    pub vk: u32,
}

impl Hotkey {
    pub fn new(ctrl: bool, alt: bool, shift: bool, vk: u32) -> Self {
        Self { ctrl, alt, shift, vk }
    }

    pub fn display(&self) -> String {
        if self.vk == 0 {
            return "Unbound".to_string();
        }
        let mut parts = Vec::with_capacity(4);
        if self.ctrl {
            parts.push("Ctrl".to_string());
        }
        if self.alt {
            parts.push("Alt".to_string());
        }
        if self.shift {
            parts.push("Shift".to_string());
        }
        parts.push(vk_to_name(self.vk));
        parts.join("+")
    }

    pub fn matches(&self, ctrl: bool, alt: bool, shift: bool, vk: u32) -> bool {
        self.vk != 0 && self.ctrl == ctrl && self.alt == alt && self.shift == shift && self.vk == vk
    }
}

pub fn vk_to_name(vk: u32) -> String {
    match vk {
        0 => "None".to_string(),
        0x30..=0x39 => ((vk as u8) as char).to_string(),
        0x41..=0x5A => ((vk as u8) as char).to_string(),
        0x60..=0x69 => format!("Num{}", vk - 0x60),
        0x70..=0x87 => format!("F{}", vk - 0x6F),
        0x20 => "Space".to_string(),
        0x21 => "PgUp".to_string(),
        0x22 => "PgDn".to_string(),
        0x23 => "End".to_string(),
        0x24 => "Home".to_string(),
        0x25 => "Left".to_string(),
        0x26 => "Up".to_string(),
        0x27 => "Right".to_string(),
        0x28 => "Down".to_string(),
        0x2D => "Insert".to_string(),
        0x2E => "Delete".to_string(),
        0xBA => ";".to_string(),
        0xBB => "=".to_string(),
        0xBC => ",".to_string(),
        0xBD => "-".to_string(),
        0xBE => ".".to_string(),
        0xBF => "/".to_string(),
        0xC0 => "`".to_string(),
        0xDB => "[".to_string(),
        0xDC => "\\".to_string(),
        0xDD => "]".to_string(),
        0xDE => "'".to_string(),
        0xAD => "VolMute".to_string(),
        0xAE => "VolDown".to_string(),
        0xAF => "VolUp".to_string(),
        _ => format!("0x{:X}", vk),
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum WheelTarget {
    Master,
    ActiveApp,
    App { exe: String, label: String },
}

impl WheelTarget {
    pub fn display_name(&self) -> String {
        match self {
            WheelTarget::Master => "Master Volume".to_string(),
            WheelTarget::ActiveApp => "Focused App".to_string(),
            WheelTarget::App { label, exe } => {
                if label.is_empty() {
                    exe.trim_end_matches(".exe").to_string()
                } else {
                    label.clone()
                }
            }
        }
    }

    pub fn is_app(&self, exe_name: &str) -> bool {
        match self {
            WheelTarget::App { exe, .. } => exe.eq_ignore_ascii_case(exe_name),
            _ => false,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ScrollModifier {
    Off,
    Alt,
    CtrlAlt,
    CtrlShift,
}

impl ScrollModifier {
    pub fn display(self) -> &'static str {
        match self {
            ScrollModifier::Off => "Off",
            ScrollModifier::Alt => "Alt + Scroll",
            ScrollModifier::CtrlAlt => "Ctrl + Alt + Scroll",
            ScrollModifier::CtrlShift => "Ctrl + Shift + Scroll",
        }
    }

    pub fn next(self) -> Self {
        match self {
            ScrollModifier::Off => ScrollModifier::CtrlAlt,
            ScrollModifier::CtrlAlt => ScrollModifier::Alt,
            ScrollModifier::Alt => ScrollModifier::CtrlShift,
            ScrollModifier::CtrlShift => ScrollModifier::Off,
        }
    }

    pub fn matches(self, ctrl: bool, alt: bool, shift: bool) -> bool {
        match self {
            ScrollModifier::Off => false,
            ScrollModifier::Alt => !ctrl && alt && !shift,
            ScrollModifier::CtrlAlt => ctrl && alt && !shift,
            ScrollModifier::CtrlShift => ctrl && !alt && shift,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ModeRule {
    /// Executable name (case-insensitive, e.g. "Spotify.exe"), "@active", or "@others".
    pub target: String,
    /// Optional human-readable label for UI display.
    #[serde(default)]
    pub label: String,
    /// Volume percentage 0..=100.
    pub volume: u8,
    /// Mute state when mode is applied.
    #[serde(default)]
    pub mute: bool,
}

impl ModeRule {
    pub fn new(target: impl Into<String>, label: impl Into<String>, volume: u8, mute: bool) -> Self {
        Self {
            target: target.into(),
            label: label.into(),
            volume: volume.min(100),
            mute,
        }
    }

    pub fn display_label(&self) -> String {
        if let Some(kw) = self.site_keyword() {
            return format!("Site: {}", pretty_exe_name(kw));
        }
        match self.target.to_ascii_lowercase().as_str() {
            TARGET_ACTIVE => return "Focused App (@active)".to_string(),
            TARGET_OTHERS => return "All Other Apps (@others)".to_string(),
            TARGET_GAME_COMP => return "Competitive Games (@game_comp)".to_string(),
            TARGET_GAME_STORY => return "Story Games (@game_story)".to_string(),
            TARGET_MUSIC => return "Music Apps (@music)".to_string(),
            TARGET_SOCIAL => return "Social Apps (@social)".to_string(),
            TARGET_CHATTING => return "Just Chatting (@chatting)".to_string(),
            TARGET_BROWSER => return "Browsers (@browser)".to_string(),
            _ => {}
        }
        if !self.label.is_empty() {
            return self.label.clone();
        }
        pretty_exe_name(&self.target)
    }

    pub fn site_keyword(&self) -> Option<&str> {
        let t = self.target.trim();
        if t.len() >= SITE_PREFIX.len() && t[..SITE_PREFIX.len()].eq_ignore_ascii_case(SITE_PREFIX) {
            Some(t[SITE_PREFIX.len()..].trim())
        } else {
            None
        }
    }

    pub fn is_special(&self) -> bool {
        self.target.starts_with('@') || self.site_keyword().is_some()
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct VolumeMode {
    pub id: String,
    pub name: String,
    #[serde(default = "default_color")]
    pub color: String,
    #[serde(default)]
    pub set_master: bool,
    #[serde(default = "default_master_vol")]
    pub master_volume: u8,
    #[serde(default)]
    pub master_mute: bool,
    #[serde(default)]
    pub hotkey: Option<Hotkey>,
    #[serde(default)]
    pub triggers: Vec<ModeTrigger>,
    #[serde(default)]
    pub rules: Vec<ModeRule>,
}

fn default_color() -> String {
    "#F0A830".to_string()
}

fn default_master_vol() -> u8 {
    100
}

impl VolumeMode {
    /// Resolves the rule matching a given app executable and whether that app is currently focused.
    /// Priority: explicit exe match > `@active` (when focused) > `@others`.
    #[cfg(test)]
    pub fn resolve_rule(&self, exe_name: &str, is_active: bool) -> Option<&ModeRule> {
        let exe_lower = exe_name.to_ascii_lowercase();
        if let Some(exact) = self.rules.iter().find(|r| {
            !r.is_special() && r.target.to_ascii_lowercase() == exe_lower
        }) {
            return Some(exact);
        }
        // Also allow matching without `.exe` suffix for convenience.
        let stem = exe_lower.strip_suffix(".exe").unwrap_or(&exe_lower);
        if let Some(stem_match) = self.rules.iter().find(|r| {
            if r.is_special() {
                return false;
            }
            let t = r.target.to_ascii_lowercase();
            let t_stem = t.strip_suffix(".exe").unwrap_or(&t);
            t_stem == stem
        }) {
            return Some(stem_match);
        }
        if is_active {
            if let Some(active) = self
                .rules
                .iter()
                .find(|r| r.target.eq_ignore_ascii_case(TARGET_ACTIVE))
            {
                return Some(active);
            }
        }
        self.rules
            .iter()
            .find(|r| r.target.eq_ignore_ascii_case(TARGET_OTHERS))
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct GlobalHotkeys {
    pub toggle_mixer: Option<Hotkey>,
    pub cycle_mode: Option<Hotkey>,
    pub cycle_wheel_target: Option<Hotkey>,
    pub active_vol_up: Option<Hotkey>,
    pub active_vol_down: Option<Hotkey>,
    pub active_mute: Option<Hotkey>,
}

impl Default for GlobalHotkeys {
    fn default() -> Self {
        Self {
            toggle_mixer: Some(Hotkey::new(true, true, false, 0x56)), // Ctrl+Alt+V
            cycle_mode: Some(Hotkey::new(true, true, false, 0x4D)),   // Ctrl+Alt+M
            cycle_wheel_target: Some(Hotkey::new(true, true, false, 0x57)), // Ctrl+Alt+W
            active_vol_up: Some(Hotkey::new(true, true, false, 0x26)), // Ctrl+Alt+Up
            active_vol_down: Some(Hotkey::new(true, true, false, 0x28)), // Ctrl+Alt+Down
            active_mute: Some(Hotkey::new(true, true, false, 0x20)),  // Ctrl+Alt+Space
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    pub active_mode_id: Option<String>,
    pub wheel_target: WheelTarget,
    pub wheel_step: u8,
    pub scroll_modifier: ScrollModifier,
    pub intercept_media_volume: bool,
    pub show_osd: bool,
    pub launch_at_startup: bool,
    pub auto_trigger: bool,
    pub auto_apply_on_open: bool,
    pub smooth_fade: bool,
    pub auto_settings: AutoSettings,
    pub hotkeys: GlobalHotkeys,
    pub categories: BTreeMap<String, String>,
    pub groups: Vec<VolumeGroup>,
    pub history: BTreeMap<String, UsageEntry>,
    pub modes: Vec<VolumeMode>,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            active_mode_id: Some("balanced".to_string()),
            wheel_target: WheelTarget::Master,
            wheel_step: 4,
            scroll_modifier: ScrollModifier::CtrlAlt,
            intercept_media_volume: true,
            show_osd: true,
            launch_at_startup: false,
            auto_trigger: false,
            auto_apply_on_open: false,
            smooth_fade: true,
            auto_settings: AutoSettings::default(),
            hotkeys: GlobalHotkeys::default(),
            categories: BTreeMap::new(),
            groups: Vec::new(),
            history: BTreeMap::new(),
            modes: default_modes(),
        }
    }
}

pub fn default_modes() -> Vec<VolumeMode> {
    vec![
        VolumeMode {
            id: "balanced".to_string(),
            name: "Balanced".to_string(),
            color: "#F0A830".to_string(),
            set_master: false,
            master_volume: 100,
            master_mute: false,
            hotkey: Some(Hotkey::new(true, true, false, 0x31)), // Ctrl+Alt+1
            triggers: vec![],
            rules: vec![
                ModeRule::new(TARGET_ACTIVE, "Focused App", 100, false),
                ModeRule::new(TARGET_MUSIC, "Music Apps", 65, false),
                ModeRule::new(TARGET_SOCIAL, "Social Apps", 80, false),
                ModeRule::new(TARGET_BROWSER, "Browsers", 60, false),
                ModeRule::new(TARGET_OTHERS, "All Other Apps", 75, false),
            ],
        },
        VolumeMode {
            id: "competitive".to_string(),
            name: "Competitive".to_string(),
            color: "#E05246".to_string(),
            set_master: false,
            master_volume: 100,
            master_mute: false,
            hotkey: Some(Hotkey::new(true, true, false, 0x32)), // Ctrl+Alt+2
            triggers: vec![ModeTrigger::new(TARGET_GAME_COMP, TriggerOn::Running)],
            rules: vec![
                ModeRule::new(TARGET_GAME_COMP, "Competitive Games", 100, false),
                ModeRule::new(TARGET_ACTIVE, "Focused Game", 100, false),
                ModeRule::new(TARGET_SOCIAL, "Social Apps", 35, false),
                ModeRule::new(TARGET_MUSIC, "Music Apps", 0, true),
                ModeRule::new(TARGET_BROWSER, "Browsers", 15, true),
                ModeRule::new(TARGET_OTHERS, "All Other Apps", 20, false),
            ],
        },
        VolumeMode {
            id: "story".to_string(),
            name: "Story".to_string(),
            color: "#6A9EC2".to_string(),
            set_master: false,
            master_volume: 100,
            master_mute: false,
            hotkey: Some(Hotkey::new(true, true, false, 0x33)), // Ctrl+Alt+3
            triggers: vec![ModeTrigger::new(TARGET_GAME_STORY, TriggerOn::Running)],
            rules: vec![
                ModeRule::new(TARGET_GAME_STORY, "Story Games", 85, false),
                ModeRule::new(TARGET_MUSIC, "Music Apps", 90, false),
                ModeRule::new(TARGET_SOCIAL, "Social Apps", 30, false),
                ModeRule::new(TARGET_BROWSER, "Browsers", 20, true),
                ModeRule::new(TARGET_OTHERS, "All Other Apps", 50, false),
            ],
        },
        VolumeMode {
            id: "chill".to_string(),
            name: "Chill".to_string(),
            color: "#57B374".to_string(),
            set_master: false,
            master_volume: 100,
            master_mute: false,
            hotkey: Some(Hotkey::new(true, true, false, 0x34)), // Ctrl+Alt+4
            triggers: vec![],
            rules: vec![
                ModeRule::new(TARGET_MUSIC, "Music Apps", 100, false),
                ModeRule::new(TARGET_SOCIAL, "Social Apps", 45, false),
                ModeRule::new(TARGET_BROWSER, "Browsers", 45, false),
                ModeRule::new(TARGET_ACTIVE, "Focused App", 50, false),
                ModeRule::new(TARGET_OTHERS, "All Other Apps", 35, false),
            ],
        },
    ]
}

impl Config {
    pub fn config_path() -> PathBuf {
        if let Some(appdata) = std::env::var_os("APPDATA") {
            return PathBuf::from(appdata).join("Fader").join("config.toml");
        }
        PathBuf::from("config.toml")
    }

    pub fn load() -> Self {
        let path = Self::config_path();
        if let Ok(contents) = fs::read_to_string(&path) {
            if let Ok(mut cfg) = toml::from_str::<Config>(&contents) {
                if cfg.wheel_step == 0 {
                    cfg.wheel_step = 4;
                }
                if cfg.wheel_step > 25 {
                    cfg.wheel_step = 25;
                }
                if cfg.modes.is_empty() {
                    cfg.modes = default_modes();
                }
                return cfg;
            }
        }
        let cfg = Self::default();
        let _ = cfg.save();
        cfg
    }

    pub fn save(&self) -> Result<(), String> {
        let path = Self::config_path();
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).map_err(|e| format!("create_dir_all: {e}"))?;
        }
        let body = toml::to_string_pretty(self).map_err(|e| format!("toml encode: {e}"))?;
        fs::write(&path, body).map_err(|e| format!("write config: {e}"))?;
        Ok(())
    }

    pub fn active_mode(&self) -> Option<&VolumeMode> {
        let id = self.active_mode_id.as_deref()?;
        self.modes.iter().find(|m| m.id == id)
    }

    pub fn next_mode_id(&self) -> Option<String> {
        if self.modes.is_empty() {
            return None;
        }
        let idx = self
            .active_mode_id
            .as_deref()
            .and_then(|id| self.modes.iter().position(|m| m.id == id))
            .map(|i| (i + 1) % self.modes.len())
            .unwrap_or(0);
        Some(self.modes[idx].id.clone())
    }

    pub fn unique_mode_id(&self, base_name: &str) -> String {
        let slug: String = base_name
            .to_ascii_lowercase()
            .chars()
            .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
            .collect();
        let slug = slug.trim_matches('-');
        let base = if slug.is_empty() { "mode" } else { slug };
        if !self.modes.iter().any(|m| m.id == base) {
            return base.to_string();
        }
        let mut n = 2;
        loop {
            let candidate = format!("{base}-{n}");
            if !self.modes.iter().any(|m| m.id == candidate) {
                return candidate;
            }
            n += 1;
        }
    }
}

pub fn pretty_exe_name(exe: &str) -> String {
    let raw = exe
        .strip_suffix(".exe")
        .or_else(|| exe.strip_suffix(".EXE"))
        .unwrap_or(exe);
    let cleaned = raw.replace(['_', '-'], " ");
    let mut chars = cleaned.chars();
    match chars.next() {
        Some(first) => format!("{}{}", first.to_ascii_uppercase(), chars.as_str()),
        None => exe.to_string(),
    }
}

pub fn parse_hex_color(hex: &str) -> (u8, u8, u8) {
    let h = hex.trim().trim_start_matches('#');
    if h.len() == 6 {
        if let (Ok(r), Ok(g), Ok(b)) = (
            u8::from_str_radix(&h[0..2], 16),
            u8::from_str_radix(&h[2..4], 16),
            u8::from_str_radix(&h[4..6], 16),
        ) {
            return (r, g, b);
        }
    }
    (0xF0, 0xA8, 0x30)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rule_priority_exact_then_active_then_others() {
        let mode = VolumeMode {
            id: "comp".into(),
            name: "Competitive".into(),
            color: "#EF4444".into(),
            set_master: false,
            master_volume: 100,
            master_mute: false,
            hotkey: None,
            triggers: vec![],
            rules: vec![
                ModeRule::new(TARGET_OTHERS, "Others", 20, false),
                ModeRule::new(TARGET_ACTIVE, "Active", 100, false),
                ModeRule::new("Discord.exe", "Discord", 35, false),
            ],
        };

        // Explicit exe beats @active even when focused
        let r = mode.resolve_rule("discord.exe", true).unwrap();
        assert_eq!(r.volume, 35);

        // Matching without .exe extension also works
        let r = mode.resolve_rule("Discord", false).unwrap();
        assert_eq!(r.volume, 35);

        // Focused unknown game hits @active
        let r = mode.resolve_rule("cs2.exe", true).unwrap();
        assert_eq!(r.volume, 100);

        // Unfocused unknown app falls back to @others
        let r = mode.resolve_rule("chrome.exe", false).unwrap();
        assert_eq!(r.volume, 20);
    }

    #[test]
    fn toml_roundtrip_preserves_config() {
        let cfg = Config::default();
        let encoded = toml::to_string_pretty(&cfg).expect("encode toml");
        let decoded: Config = toml::from_str(&encoded).expect("decode toml");
        assert_eq!(decoded.modes.len(), cfg.modes.len());
        assert_eq!(decoded.active_mode_id, cfg.active_mode_id);
        assert_eq!(decoded.wheel_target, cfg.wheel_target);
        assert_eq!(decoded.modes[1].name, "Competitive");
    }

    #[test]
    fn hotkey_formatting_and_matching() {
        let hk = Hotkey::new(true, true, false, 0x31);
        assert_eq!(hk.display(), "Ctrl+Alt+1");
        assert!(hk.matches(true, true, false, 0x31));
        assert!(!hk.matches(true, false, false, 0x31));
    }

    #[test]
    fn unique_mode_id_avoids_collisions() {
        let cfg = Config::default();
        assert_eq!(cfg.unique_mode_id("Balanced"), "balanced-2");
        assert_eq!(cfg.unique_mode_id("My Night Mode!"), "my-night-mode");
    }

    #[test]
    fn parse_hex_color_works() {
        assert_eq!(parse_hex_color("#EF4444"), (0xEF, 0x44, 0x44));
        assert_eq!(parse_hex_color("10B981"), (0x10, 0xB9, 0x81));
        assert_eq!(parse_hex_color("invalid"), (0xF0, 0xA8, 0x30));
    }

    #[test]
    fn auto_trigger_defaults_off_and_smooth_fade_on() {
        let cfg = Config::default();
        assert!(!cfg.auto_trigger);
        assert!(cfg.smooth_fade);
        assert_eq!(cfg.auto_settings.debounce_secs, 2);
        assert!(cfg.auto_settings.return_to_previous);
    }
}
