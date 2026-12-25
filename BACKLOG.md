# Backlog

Living feature & testing backlog for upcoming releases. Move completed items into [CHANGELOG.md](CHANGELOG.md) when releasing a new version tag.

## Testing (Current Build `v0.5.0`)
- [ ] Test headset plug/unplug instant detection (`IMMNotificationClient`).
- [ ] Test dragging a linked group slider with offset member volumes + renaming a group + saving a group to a mode.
- [ ] Test creating 6+ modes and scrolling the mode bank strip with `<` / `>` or mouse wheel.
- [ ] Test dragging Fader between mixed-DPI monitors (`WM_DPICHANGED`).
- [ ] Test **Output Device Switcher** pill with multiple active outputs (Speakers ↔ Headphones).
- [ ] Test **Smooth 250ms volume fade** when switching modes.

## Later (`v0.6.0+` — Power Features)
- [ ] Per-app direct global hotkeys independent of the hardware wheel target.
- [ ] Auto-ducking (lower music/game automatically when Discord/voice peaks or on push-to-talk).
- [ ] Per-app audio output routing (e.g. Discord on headset, Spotify on speakers).
- [ ] Optional tiny browser extension (Chrome/Edge) for true per-tab audio control.
- [ ] Drop open/idle memory footprint by releasing Direct2D/DIB render buffers when hidden in tray.
- [ ] Windows UI Automation (UIA) accessibility tree + keyboard Tab/Arrow navigation.
- [ ] Right-click context menu on app rows + smooth scrollbars + Light/Studio-Silver theme.
- [ ] Packaging/SmartScreen: installer or `winget` manifest, optional code signing, crash log at `%APPDATA%\Fader\fader.log`.
- [ ] Additional tests covering group merge/unlink, manual-override hold, and config migrations.

## Completed
- [x] Core WASAPI per-app mixer backend (`v0.1.0`)
- [x] Hardware volume wheel & global hotkey hooks (`v0.1.0`)
- [x] Custom Mode Creator + `Capture current mix` + `@active`/`@others` (`v0.1.0`)
- [x] Click-through OSD toast & system tray menu (`v0.1.0`)
- [x] Studio hardware-console UI redesign (`v0.2.0`)
- [x] Renamed to **Fader**, MIT license, screenshots, changelog/backlog (`v0.2.0`)
- [x] Smart Categories (`@game_comp`, `@game_story`, `@music`, `@social`, `@browser`) + 1-click re-categorize (`v0.3.0`)
- [x] Browser website rules (`site:youtube`, etc.) via window-title matching (`v0.3.0`)
- [x] Auto-Trigger Modes + debounce + manual hold + new-session enforcement (`v0.3.0`)
- [x] Adaptive front **Auto** tab with EMA usage learning (`v0.3.0`)
- [x] Drag-and-drop linked Volume Group sliders (`v0.3.0`)
- [x] Hover tooltips on buttons and controls (`v0.3.1`)
- [x] Simplified Mode Maker with `Basic` and `Advanced` tabs (`v0.3.1`)
- [x] Dedicated `Categories` tab with **Just Chatting** category (`v0.3.1`)
- [x] Opt-in Auto-Trigger toggle + dedicated **Auto-trigger settings** (`v0.4.0`)
- [x] Smooth 250ms ease-out volume ramping (`v0.4.0`)
- [x] Output Device Switcher (`IPolicyConfig`) + `eCommunications` session support (`v0.4.0`)
- [x] Split `src/ui.rs` into focused `src/ui/` modules (`v0.4.0`)
- [x] Instant device hot-plug (`IMMNotificationClient`) (`v0.5.0`)
- [x] Fixed history tracking for real mute state & `GroupSlider` drags (`v0.5.0`)
- [x] Dynamic mixed-DPI scaling (`WM_DPICHANGED`) (`v0.5.0`)
- [x] Overflow/scrollable mode bank strip (>5 modes) (`v0.5.0`)
- [x] Richer Volume Groups (offset-preserving scaling, inline rename, save to mode) (`v0.5.0`)
- [x] GitHub Actions CI/CD release workflow (`v0.5.0`)
