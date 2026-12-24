# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

### Planned
- Auto-switch volume mode when specific game executables launch/focus.
- Smooth fade/ramp transitions when switching modes.
- Per-app direct global hotkeys (Vol Up / Vol Down / Mute) independent of the hardware wheel.
- Drag-to-reorder modes & horizontal overflow scroll when more than 5 modes exist.
- GitHub Actions release workflow to publish `.exe` binaries automatically on version tags.

## [0.2.0] - 2026-12-24

### Added
- Renamed project to **Fader** with MIT license, public README, and embedded screenshots.
- Added GitHub-ready `CHANGELOG.md` and `BACKLOG.md` tracking workflow.

### Changed
- Redesigned entire flyout UI, OSD toast, and system tray icon into a warm matte graphite (`#141412`) and Studio Amber (`#F0A830`) hardware-console aesthetic using `unslop-anything` guidelines.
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
