use crate::config::{
    Config, ModeRule, TriggerOn, VolumeMode, TARGET_ACTIVE, TARGET_BROWSER, TARGET_CHATTING,
    TARGET_GAME_COMP, TARGET_GAME_STORY, TARGET_MUSIC, TARGET_OTHERS, TARGET_SOCIAL,
};
use std::collections::BTreeMap;

/// Logical app categories for smart rules, grouping, and Auto-Mix defaults.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum AppCategory {
    GameComp,
    GameStory,
    Music,
    Social,
    JustChatting,
    Browser,
    Other,
}

impl AppCategory {
    pub fn target_tag(self) -> &'static str {
        match self {
            AppCategory::GameComp => TARGET_GAME_COMP,
            AppCategory::GameStory => TARGET_GAME_STORY,
            AppCategory::Music => TARGET_MUSIC,
            AppCategory::Social => TARGET_SOCIAL,
            AppCategory::JustChatting => TARGET_CHATTING,
            AppCategory::Browser => TARGET_BROWSER,
            AppCategory::Other => TARGET_OTHERS,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            AppCategory::GameComp => "Competitive",
            AppCategory::GameStory => "Story Game",
            AppCategory::Music => "Music",
            AppCategory::Social => "Social",
            AppCategory::JustChatting => "Just Chatting",
            AppCategory::Browser => "Browser",
            AppCategory::Other => "Other",
        }
    }

    pub fn from_tag(tag: &str) -> Option<Self> {
        match tag.trim().to_ascii_lowercase().as_str() {
            "@game_comp" | "game_comp" | "competitive" => Some(AppCategory::GameComp),
            "@game_story" | "game_story" | "story" => Some(AppCategory::GameStory),
            "@music" | "music" => Some(AppCategory::Music),
            "@social" | "social" => Some(AppCategory::Social),
            "@chatting" | "chatting" | "just_chatting" => Some(AppCategory::JustChatting),
            "@browser" | "browser" => Some(AppCategory::Browser),
            "@others" | "other" | "others" => Some(AppCategory::Other),
            _ => None,
        }
    }

    pub fn next(self) -> Self {
        match self {
            AppCategory::GameComp => AppCategory::GameStory,
            AppCategory::GameStory => AppCategory::Music,
            AppCategory::Music => AppCategory::Social,
            AppCategory::Social => AppCategory::JustChatting,
            AppCategory::JustChatting => AppCategory::Browser,
            AppCategory::Browser => AppCategory::Other,
            AppCategory::Other => AppCategory::GameComp,
        }
    }

    pub fn sort_rank(self) -> u8 {
        match self {
            AppCategory::GameComp => 0,
            AppCategory::GameStory => 1,
            AppCategory::Music => 2,
            AppCategory::Social => 3,
            AppCategory::JustChatting => 4,
            AppCategory::Browser => 5,
            AppCategory::Other => 6,
        }
    }
}

/// Returns built-in executable names for a category (shown in the Categories tab).
pub fn builtin_exes(cat: AppCategory) -> &'static [&'static str] {
    match cat {
        AppCategory::GameComp => COMP_GAME_EXES,
        AppCategory::GameStory => STORY_GAME_EXES,
        AppCategory::Music => MUSIC_EXES,
        AppCategory::Social => SOCIAL_EXES,
        AppCategory::JustChatting => CHATTING_EXES,
        AppCategory::Browser => BROWSER_EXES,
        AppCategory::Other => &[],
    }
}

const CHATTING_EXES: &[&str] = &[
    "discordptb.exe",
    "guilded.exe",
    "mumble.exe",
    "ventrilo.exe",
];

const MUSIC_EXES: &[&str] = &[
    "spotify.exe",
    "youtubemusic.exe",
    "music.ui.exe",
    "applemusic.exe",
    "tidal.exe",
    "deezer.exe",
    "vlc.exe",
    "foobar2000.exe",
    "aimp.exe",
    "winamp.exe",
    "musicbee.exe",
];

const SOCIAL_EXES: &[&str] = &[
    "discord.exe",
    "teams.exe",
    "ms-teams.exe",
    "whatsapp.exe",
    "telegram.exe",
    "skype.exe",
    "slack.exe",
    "zoom.exe",
    "teamspeak.exe",
    "ts3client_win64.exe",
    "signal.exe",
];

const BROWSER_EXES: &[&str] = &[
    "chrome.exe",
    "msedge.exe",
    "firefox.exe",
    "brave.exe",
    "opera.exe",
    "operagx.exe",
    "vivaldi.exe",
    "arc.exe",
    "zen.exe",
];

const COMP_GAME_EXES: &[&str] = &[
    "valorant-win64-shipping.exe",
    "cs2.exe",
    "csgo.exe",
    "league of legends.exe",
    "overwatch.exe",
    "r5apex.exe",
    "fortniteclient-win64-shipping.exe",
    "rainbowsix.exe",
    "dota2.exe",
    "rocketleague.exe",
    "tslgame.exe",
    "cod.exe",
    "modernwarfare.exe",
    "marvel-win64-shipping.exe",
    "thefinals.exe",
];

const STORY_GAME_EXES: &[&str] = &[
    "witcher3.exe",
    "cyberpunk2077.exe",
    "eldenring.exe",
    "rdr2.exe",
    "bg3.exe",
    "bg3_dx11.exe",
    "gow.exe",
    "gowr.exe",
    "starfield.exe",
    "hades.exe",
    "hades2.exe",
    "alanwake2.exe",
    "sekiro.exe",
    "spiderman.exe",
    "tlou-i.exe",
    "horizonzerodawn.exe",
    "ghostoftsushima.exe",
];

const GAME_PATH_HINTS: &[&str] = &[
    "\\steamapps\\common\\",
    "\\epic games\\",
    "\\xboxgames\\",
    "\\gog galaxy\\games\\",
    "\\games\\",
    "\\riot games\\",
];

pub fn is_browser(exe_name: &str) -> bool {
    let lower = exe_name.to_ascii_lowercase();
    BROWSER_EXES.iter().any(|b| *b == lower)
}

/// Detects an app's category: user override > built-in exe lists > install-path heuristic.
pub fn detect_category(
    exe_name: &str,
    exe_path: &str,
    overrides: &BTreeMap<String, String>,
) -> AppCategory {
    let lower = exe_name.to_ascii_lowercase();
    if let Some(tag) = overrides.get(&lower) {
        if let Some(cat) = AppCategory::from_tag(tag) {
            return cat;
        }
    }
    if COMP_GAME_EXES.contains(&lower.as_str()) {
        return AppCategory::GameComp;
    }
    if STORY_GAME_EXES.contains(&lower.as_str()) {
        return AppCategory::GameStory;
    }
    if MUSIC_EXES.contains(&lower.as_str()) {
        return AppCategory::Music;
    }
    if SOCIAL_EXES.contains(&lower.as_str()) {
        return AppCategory::Social;
    }
    if CHATTING_EXES.contains(&lower.as_str()) {
        return AppCategory::JustChatting;
    }
    if BROWSER_EXES.contains(&lower.as_str()) {
        return AppCategory::Browser;
    }
    let path_lower = exe_path.to_ascii_lowercase();
    if !path_lower.is_empty() && GAME_PATH_HINTS.iter().any(|h| path_lower.contains(h)) {
        return AppCategory::GameStory;
    }
    AppCategory::Other
}

/// Resolves the best rule for an app in a mode.
/// Priority: `site:<kw>` (browsers, matching active window title first) > exact exe >
/// user/built-in category > `@active` > `@others`.
pub fn resolve_mode_rule<'a>(
    mode: &'a VolumeMode,
    exe_name: &str,
    exe_path: &str,
    is_active: bool,
    window_titles: &[String],
    overrides: &BTreeMap<String, String>,
) -> Option<&'a ModeRule> {
    // 1. Browser website rules (`site:youtube`, etc.)
    // shortcut: matches visible browser window titles via EnumWindows; background tabs in the same
    // window share one WASAPI session with the browser in Windows.
    if is_browser(exe_name) && !window_titles.is_empty() {
        for title in window_titles {
            let t_lower = title.to_ascii_lowercase();
            if let Some(site_rule) = mode.rules.iter().find(|r| {
                r.site_keyword()
                    .map(|kw| !kw.is_empty() && t_lower.contains(kw))
                    .unwrap_or(false)
            }) {
                return Some(site_rule);
            }
        }
    }

    let exe_lower = exe_name.to_ascii_lowercase();
    let stem = exe_lower.strip_suffix(".exe").unwrap_or(&exe_lower);

    // 2. Exact exe (or stem without .exe)
    if let Some(exact) = mode.rules.iter().find(|r| {
        if r.is_special() {
            return false;
        }
        let rt = r.target.to_ascii_lowercase();
        rt == exe_lower || rt.strip_suffix(".exe").unwrap_or(&rt) == stem
    }) {
        return Some(exact);
    }

    // 3. Category rule (@game_comp, @game_story, @music, @social, @browser)
    let cat = detect_category(exe_name, exe_path, overrides);
    if cat != AppCategory::Other {
        let cat_tag = cat.target_tag();
        if let Some(cat_rule) = mode
            .rules
            .iter()
            .find(|r| r.target.eq_ignore_ascii_case(cat_tag))
        {
            return Some(cat_rule);
        }
    }

    // 4. Focused window rule
    if is_active {
        if let Some(active) = mode
            .rules
            .iter()
            .find(|r| r.target.eq_ignore_ascii_case(TARGET_ACTIVE))
        {
            return Some(active);
        }
    }

    // 5. Fallback
    mode.rules
        .iter()
        .find(|r| r.target.eq_ignore_ascii_case(TARGET_OTHERS))
}

/// Evaluates whether an auto-trigger mode should activate for the currently running/focused apps.
/// Returns `(mode_id, matched_app_label)` with games prioritized over music/chat.
pub fn pick_auto_trigger<'a>(
    modes: &'a [VolumeMode],
    running_apps: &[(String, String, String)], // (exe_name, exe_path, display_name)
    fg_exe_lower: &str,
    overrides: &BTreeMap<String, String>,
    prefer_focus: bool,
) -> Option<(&'a VolumeMode, String)> {
    let mut best: Option<(u8, &'a VolumeMode, String)> = None;

    for mode in modes {
        for tr in &mode.triggers {
            let t_lower = tr.target.trim().to_ascii_lowercase();
            if t_lower.is_empty() {
                continue;
            }
            for (exe, path, display) in running_apps {
                let exe_l = exe.to_ascii_lowercase();
                if tr.on == TriggerOn::Focus && exe_l != fg_exe_lower {
                    continue;
                }
                let matched = if let Some(cat) = AppCategory::from_tag(&t_lower) {
                    detect_category(exe, path, overrides) == cat
                } else {
                    let stem = exe_l.strip_suffix(".exe").unwrap_or(&exe_l);
                    let t_stem = t_lower.strip_suffix(".exe").unwrap_or(&t_lower);
                    exe_l == t_lower || stem == t_stem
                };
                if !matched {
                    continue;
                }
                let cat = detect_category(exe, path, overrides);
                let mut rank: u8 = if !t_lower.starts_with('@') {
                    4
                } else if cat == AppCategory::GameComp {
                    3
                } else if cat == AppCategory::GameStory {
                    2
                } else {
                    0
                };
                if tr.on == TriggerOn::Focus {
                    rank = if prefer_focus { rank.saturating_add(5) } else { rank.max(1) };
                }
                if best.as_ref().map(|(b_rank, _, _)| rank > *b_rank).unwrap_or(true) {
                    best = Some((rank, mode, display.clone()));
                }
            }
        }
    }

    best.map(|(_, m, lbl)| (m, lbl))
}

/// Cubic ease-out interpolation curve (`0.0..=1.0`) for smooth 250ms volume fades.
pub fn ease_out_cubic(t: f32) -> f32 {
    let x = t.clamp(0.0, 1.0);
    1.0 - (1.0 - x).powi(3)
}

/// Adjusts a linked group's member volumes toward `target` while preserving their relative offsets.
/// Uses the current average volume as the anchor; if all members are at 0%, moves all to `target`.
pub fn scale_group_volumes(members: &[(String, f32)], target: f32) -> Vec<(String, f32)> {
    if members.is_empty() {
        return Vec::new();
    }
    let clamped_target = target.clamp(0.0, 1.0);
    let avg: f32 = members.iter().map(|(_, v)| v.clamp(0.0, 1.0)).sum::<f32>() / members.len() as f32;
    let delta = clamped_target - avg;
    members
        .iter()
        .map(|(k, v)| {
            let next = if avg < 0.005 {
                clamped_target
            } else {
                (v.clamp(0.0, 1.0) + delta).clamp(0.0, 1.0)
            };
            (k.clone(), next)
        })
        .collect()
}

/// Computes the active context string for Auto-Mix history learning based on highest-priority open app.
pub fn current_context_key(
    running_apps: &[(String, String)], // (exe_name, exe_path)
    overrides: &BTreeMap<String, String>,
) -> String {
    let mut best: Option<(u8, &'static str)> = None;
    for (exe, path) in running_apps {
        let cat = detect_category(exe, path, overrides);
        let key = match cat {
            AppCategory::GameComp => "comp",
            AppCategory::GameStory => "story",
            AppCategory::Music => "music",
            AppCategory::Social => "social",
            AppCategory::JustChatting => "chatting",
            AppCategory::Browser => "browser",
            AppCategory::Other => "default",
        };
        let rank = match cat {
            AppCategory::GameComp => 5,
            AppCategory::GameStory => 4,
            AppCategory::Social | AppCategory::JustChatting => 3,
            AppCategory::Music => 2,
            AppCategory::Browser => 1,
            AppCategory::Other => 0,
        };
        if best.map(|(br, _)| rank > br).unwrap_or(true) {
            best = Some((rank, key));
        }
    }
    best.map(|(_, k)| k).unwrap_or("default").to_string()
}

/// Smart category default volume when history has fewer than 3 samples.
pub fn smart_default_mix(context: &str, cat: AppCategory) -> (u8, bool) {
    match (context, cat) {
        ("comp", AppCategory::GameComp) => (100, false),
        ("comp", AppCategory::Social) => (35, false),
        ("comp", AppCategory::Music) => (0, true),
        ("comp", AppCategory::Browser) => (15, true),
        ("comp", _) => (25, false),

        ("story", AppCategory::GameStory) => (85, false),
        ("story", AppCategory::Music) => (85, false),
        ("story", AppCategory::Social) => (30, false),
        ("story", AppCategory::Browser) => (20, true),
        ("story", _) => (50, false),

        ("music", AppCategory::Music) => (90, false),
        ("music", AppCategory::Social) => (50, false),
        ("music", AppCategory::Browser) => (40, false),
        ("music", _) => (60, false),

        (_, AppCategory::Social) | (_, AppCategory::JustChatting) => (75, false),
        (_, AppCategory::Music) => (65, false),
        (_, AppCategory::Browser) => (60, false),
        (_, _) => (75, false),
    }
}

/// Updates an EMA usage sample inside `cfg.history` after the user adjusts an app volume.
pub fn record_usage_sample(cfg: &mut Config, context: &str, exe_lower: &str, vol: u8, muted: bool) {
    let key = format!("{context}::{exe_lower}");
    let entry = cfg.history.entry(key).or_default();
    let v = vol.min(100) as f32;
    if entry.samples == 0 {
        entry.avg_volume = v;
        entry.muted_ratio = if muted { 1.0 } else { 0.0 };
    } else {
        let alpha = 0.35;
        entry.avg_volume = entry.avg_volume * (1.0 - alpha) + v * alpha;
        let m = if muted { 1.0 } else { 0.0 };
        entry.muted_ratio = entry.muted_ratio * (1.0 - alpha) + m * alpha;
    }
    entry.samples = entry.samples.saturating_add(1);
}

/// Suggests `(volume, mute, samples)` for an app in the given context.
pub fn suggest_for_app(
    cfg: &Config,
    context: &str,
    exe_lower: &str,
    cat: AppCategory,
) -> (u8, bool, u32) {
    let key = format!("{context}::{exe_lower}");
    if let Some(h) = cfg.history.get(&key) {
        if h.samples >= 3 {
            return (
                h.avg_volume.round().clamp(0.0, 100.0) as u8,
                h.muted_ratio >= 0.6,
                h.samples,
            );
        }
    }
    let (v, m) = smart_default_mix(context, cat);
    (v, m, 0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::{ModeTrigger, VolumeMode};

    #[test]
    fn category_detection_and_override() {
        let mut overrides = BTreeMap::new();
        assert_eq!(detect_category("Spotify.exe", "", &overrides), AppCategory::Music);
        assert_eq!(detect_category("Discord.exe", "", &overrides), AppCategory::Social);
        assert_eq!(detect_category("VALORANT-Win64-Shipping.exe", "", &overrides), AppCategory::GameComp);
        assert_eq!(
            detect_category("MyIndieGame.exe", "D:\\SteamLibrary\\steamapps\\common\\MyIndie\\MyIndieGame.exe", &overrides),
            AppCategory::GameStory
        );
        overrides.insert("myindiegame.exe".into(), "@game_comp".into());
        assert_eq!(detect_category("MyIndieGame.exe", "", &overrides), AppCategory::GameComp);
    }

    #[test]
    fn site_rule_beats_browser_category() {
        let mode = VolumeMode {
            id: "web".into(),
            name: "Web".into(),
            color: "#F0A830".into(),
            set_master: false,
            master_volume: 100,
            master_mute: false,
            hotkey: None,
            triggers: vec![],
            rules: vec![
                ModeRule::new(TARGET_BROWSER, "Browser", 30, false),
                ModeRule::new("site:youtube", "YouTube", 95, false),
            ],
        };
        let overrides = BTreeMap::new();
        let yt_titles = vec!["Lo-fi Beats - YouTube - Google Chrome".to_string()];
        let r = resolve_mode_rule(&mode, "chrome.exe", "", true, &yt_titles, &overrides).unwrap();
        assert_eq!(r.volume, 95);

        let other_titles = vec!["News - Google Chrome".to_string()];
        let r2 = resolve_mode_rule(&mode, "chrome.exe", "", true, &other_titles, &overrides).unwrap();
        assert_eq!(r2.volume, 30);
    }

    #[test]
    fn auto_trigger_prioritizes_comp_game_over_music() {
        let modes = vec![
            VolumeMode {
                id: "chill".into(),
                name: "Chill".into(),
                color: "#57B374".into(),
                set_master: false,
                master_volume: 100,
                master_mute: false,
                hotkey: None,
                triggers: vec![ModeTrigger::new("@music", TriggerOn::Running)],
                rules: vec![],
            },
            VolumeMode {
                id: "comp".into(),
                name: "Competitive".into(),
                color: "#E05246".into(),
                set_master: false,
                master_volume: 100,
                master_mute: false,
                hotkey: None,
                triggers: vec![ModeTrigger::new("@game_comp", TriggerOn::Running)],
                rules: vec![],
            },
        ];
        let apps = vec![
            ("Spotify.exe".into(), "".into(), "Spotify".into()),
            ("cs2.exe".into(), "".into(), "Counter-Strike 2".into()),
        ];
        let (picked, lbl) = pick_auto_trigger(&modes, &apps, "cs2.exe", &BTreeMap::new(), false).unwrap();
        assert_eq!(picked.id, "comp");
        assert_eq!(lbl, "Counter-Strike 2");
    }

    #[test]
    fn ease_out_cubic_bounds_and_curve() {
        assert_eq!(ease_out_cubic(-1.0), 0.0);
        assert_eq!(ease_out_cubic(0.0), 0.0);
        assert_eq!(ease_out_cubic(1.0), 1.0);
        assert_eq!(ease_out_cubic(2.0), 1.0);
        assert!(ease_out_cubic(0.5) > 0.8);
    }

    #[test]
    fn scale_group_volumes_preserves_relative_offsets() {
        let members = vec![
            ("edge.exe".to_string(), 0.60),
            ("spotify.exe".to_string(), 0.40),
        ];
        // Shift average (0.50) up to 0.70 -> +0.20 each, keeping 0.20 offset
        let out = scale_group_volumes(&members, 0.70);
        assert!((out[0].1 - 0.80).abs() < 0.001);
        assert!((out[1].1 - 0.60).abs() < 0.001);

        // From all zero, move uniformly to target
        let zeroed = vec![("a.exe".to_string(), 0.0), ("b.exe".to_string(), 0.0)];
        let out_z = scale_group_volumes(&zeroed, 0.50);
        assert!((out_z[0].1 - 0.50).abs() < 0.001);
        assert!((out_z[1].1 - 0.50).abs() < 0.001);
    }

    #[test]
    fn history_tracks_real_muted_state() {
        let mut cfg = Config::default();
        record_usage_sample(&mut cfg, "comp", "spotify.exe", 0, true);
        record_usage_sample(&mut cfg, "comp", "spotify.exe", 0, true);
        record_usage_sample(&mut cfg, "comp", "spotify.exe", 0, true);
        let (v, m, n) = suggest_for_app(&cfg, "comp", "spotify.exe", AppCategory::Music);
        assert_eq!(v, 0);
        assert!(m);
        assert_eq!(n, 3);
    }

    #[test]
    fn history_learning_takes_over_after_three_samples() {
        let mut cfg = Config::default();
        assert_eq!(suggest_for_app(&cfg, "comp", "discord.exe", AppCategory::Social).2, 0);
        record_usage_sample(&mut cfg, "comp", "discord.exe", 55, false);
        record_usage_sample(&mut cfg, "comp", "discord.exe", 60, false);
        record_usage_sample(&mut cfg, "comp", "discord.exe", 60, false);
        let (v, m, n) = suggest_for_app(&cfg, "comp", "discord.exe", AppCategory::Social);
        assert_eq!(n, 3);
        assert!(!m);
        assert!((55..=60).contains(&v));
    }
}
