# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

### Planned
- Smooth fade/ramp transitions (e.g. 250ms) when switching modes.
- Audio output device switcher (Headphones vs Speakers) inside the Mixer.
- Per-app direct global hotkeys independent of the hardware wheel.
- Overflow/scrollable mode bank strip for >5 custom modes.
- GitHub Actions workflow to build & attach Windows release `.exe` automatically on `v*` tags.

## [0.5.0] - 2026-12-25

### Added
- **Instant device hot-plug (`IMMNotificationClient`):** Registers a lock-free Windows audio endpoint notification callback so plugging/unplugging a headset or changing the default device refreshes immediately (instead of polling every 3s), with a 10s safety fallback.
- **Richer Volume Groups:** Dragging a linked group slider now preserves relative volume offsets across members (`scale_group_volumes`). Added inline group **rename** (pencil icon → `Enter`) and one-click **save group to active mode** (`+`) directly on group rows.
- **Scrollable mode bank strip:** Supports more than 5 modes cleanly with horizontal clipping, mouse-wheel scrolling over the strip, and `<` / `>` arrows when modes overflow.
- **Dynamic mixed-DPI scaling (`WM_DPICHANGED`):** Rebuilds the Direct2D/DirectWrite renderer at the monitor's exact DPI when moving across monitors or opening the flyout (`GetDpiForWindow`).
- **GitHub Actions CI/CD (`.github/workflows/ci-release.yml`):** Automatically runs `cargo test --locked` and `cargo build --release --locked` on `windows-latest`, and attaches `fader.exe` to GitHub Releases on `v*` tags.
- Added 2 unit tests (`scale_group_volumes_preserves_relative_offsets`, `history_tracks_real_muted_state`) — **13/13 passing**.

### Fixed
- **State/history gaps:** Slider drags now record the app's real `muted` state on release, mute toggles record directly into Auto-Mix history, and `GroupSlider` drags record each member's updated offset-preserved level.

## [0.4.0] - 2026-12-25

### Added
- **Opt-in Auto-Trigger & Dedicated Settings:** Auto-Trigger now defaults to **OFF** (`auto_trigger = false`). Added an explicit **Auto** toggle pill right in the mode bank strip and a dedicated **Auto-trigger settings** section under **Keys**: enable toggle, wait delay (`1s`/`2s`/`3s`/`5s`), restore previous mode on close, fallback mode picker, and priority (`Running > Focus` vs `Focus > Running`).
- **Smooth 250ms Volume Ramping:** Mode and Auto-Mix transitions fade smoothly with a cubic ease-out curve (~60 Hz inside `audio_worker`) instead of snapping instantly. Manual slider drags immediately cancel any running fade on that app. Toggleable via **Smooth 250ms volume fade** in **Keys**.
- **Output Device Switcher & `eCommunications` Support:** Enumerates all active audio outputs via `IPropertyStore` and lets you cycle default Speakers/Headphones across `eConsole`, `eMultimedia`, and `eCommunications` via `IPolicyConfig` right from the **Master Output** header. Also enumerates sessions from the separate default `eCommunications` endpoint so Discord/Teams calls always appear.
- Added 2 unit tests (`auto_trigger_defaults_off_and_smooth_fade_on`, `ease_out_cubic_bounds_and_curve`) — **11/11 passing**.

### Changed
- **Refactored UI architecture:** Split monolithic `src/ui.rs` into focused modules under `src/ui/`: `mod.rs`, `theme.rs`, `auto.rs`, `mixer.rs`, `modes.rs`, `categories.rs`, and `settings.rs`.
- Friendly app names added for `PUBG` (`tslgame.exe`) and `NVIDIA` (`nvcontainer.exe`).

## [0.3.1] - 2026-12-24

### Added
- **Hover Tooltips:** Hovering any button, icon, toggle, or category chip displays a crisp floating hint pill explaining what it does.
- **Simplified Mode Maker (`Basic` | `Advanced`):** Casual options (name, color, `Capture current mix`, running apps, and rule faders) stay up front on **Basic**; power-user options (hotkey recorder, Master override, auto-triggers, category chips, and `site:` rules) live cleanly inside **Advanced**.
- **Dedicated `Categories` Tab:** Browse and customize apps under **Comp**, **Story**, **Music**, **Social**, **Just Chatting** (`@chatting`), and **Browser** — add running apps in one click, type any `app.exe`, or remove custom overrides.

### Fixed
- Friendly app names for WhatsApp, Teams (Classic), and TeamSpeak 3 in the Categories list.

## [0.3.0] - 2026-12-24

### Added
- **Smart Categories (`src/smart.rs`):** Automatic app categorization for `@game_comp`, `@game_story`, `@music`, `@social`, and `@browser`, plus install-path heuristic detection for unlisted games (`\steamapps\common\`, `\Epic Games\`, `\XboxGames\`, `\GOG Galaxy\Games\`, `\Games\`, `\Riot Games\`). Click any app's category label to re-categorize it persistently under `[categories]` in `config.toml`.
- **Browser Website Rules (`site:<keyword>`):** Match visible browser window titles (e.g. `site:youtube`) to apply site-specific volume rules above generic `@browser` rules. Added quick-add chips (`@comp`, `@story`, `@music`, `@social`, `@browser`, `YouTube`) in the Mode Editor.
- **Auto-Trigger Modes & New-Session Enforcement:** Modes can automatically trigger when matching apps/categories are **Running** or **Focused**, with game-over-media priority, 2s debounce, automatic restore of the previous mode when closed, manual-override hold, and silent rule enforcement on newly spawned audio sessions. Toggleable in **Wheel & Keys** and the tray menu.
- **Adaptive `Auto` Front Tab:** Opens on a smart summary showing currently running apps grouped by detected category, with suggested volumes (`Smart default` or `Learned (N)` using lightweight EMA usage history in `[history]`), one-click **Apply mix**, opt-in **Auto-apply on open**, and **Reset history**.
- **Drag-and-Drop Linked Volume Groups:** Drag any app row by its `⋮⋮` handle onto another app or group row to link them into a single shared volume slider with average readout, group mute, and one-click unlink (`×`). Persisted in `[groups]`.
- Added 4 unit tests in `src/smart.rs` covering category detection/overrides, `site:` rule priority, auto-trigger priority, and EMA history learning (9/9 total passing).

### Changed
- Default modes (`Balanced`, `Competitive`, `Story`, `Chill`) now use smart category rules out of the box while remaining backward-compatible with `v0.2.0` configs via `#[serde(default)]`.
- Background audio worker now checks sessions every 750ms while hidden so auto-triggers and new-session enforcement stay active with minimal idle CPU.

## [0.2.0] - 2026-12-24

### Added
- Renamed project to **Fader** with MIT license, public README, and embedded screenshots.
- Added GitHub-ready `CHANGELOG.md` and `BACKLOG.md` tracking workflow.

### Changed
- Redesigned entire flyout UI, OSD toast, and system tray icon into a warm matte graphite (`#141412`) and Studio Amber (`#F0A830`) hardware-console aesthetic.
- Replaced card-per-row bordered boxes and decorative status dots with hairline-separated horizontal fader strips, calibrated tick marks, live segmented VU peak LED bars, and machined rectangular fader caps.
- Replaced text-in-box pseudo-icons (`SPK`, `WHL`, `PIN`, `Dup`, `M`, `S`) with consistent 1.5px stroke Direct2D vector icons.
- Replaced duplicate active-mode pill in the header with a clean single underline scene-bank strip fitting all 4 default modes (`Balanced`, `Competitive`, `Story`, `Chill`).
- Switched shortcut keycaps and percentage readouts to monospace `Consolas` for crisp tabular alignment.
- Updated default mode colors to desaturated studio enamel tones (`#F0A830`, `#E05246`, `#6A9EC2`, `#57B374`).
- Updated `osd.rs` with segmented LED volume bar matching the flyout console.

### Fixed
- Centered the close (`×`) vector icon properly inside its hit zone.
- Added `WM_MOUSELEAVE` tracking via `TrackMouseEvent` so hover tints clear cleanly when leaving the window.
- Footer now resolves friendly application names (e.g. `Microsoft Edge` instead of `Msedge`).
- Disabled `Master` override fader in the Mode Editor now displays neutral graphite instead of mute red.
- Delete and hotkey-clear icons remain neutral gray at rest and turn red only on hover.

## [0.1.0] - 2026-12-24

### Added
- Native Windows Core Audio / WASAPI backend (`src/audio.rs`) with per-app session grouping, master volume/mute, live peak metering, foreground app detection, and cached native app icon extraction.
- System tray icon and right-click context menu (`src/tray.rs`).
- Low-level keyboard and mouse hooks (`src/input.rs`) supporting hardware volume wheel/key hijacking, modifier+scroll volume control, and customizable global hotkeys.
- Click-through, non-activating floating OSD volume/mode overlay (`src/osd.rs`).
- Volume Modes & inline Custom Mode Creator (`src/config.rs`, `src/app_state.rs`, `src/ui.rs`) with `Balanced`, `Competitive`, `Story`, and `Chill` defaults, `Capture current mix`, dynamic `@active`/`@others` rules, and TOML persistence in `%APPDATA%\Fader\config.toml`.
- Unit tests covering rule priority, TOML roundtrip, hotkey formatting/matching, unique mode IDs, and hex color parsing.
