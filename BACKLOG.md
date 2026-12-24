# Backlog

Living feature & testing backlog for upcoming releases. Move completed items into [CHANGELOG.md](CHANGELOG.md) when releasing a new version tag.

## Testing (Current Build `v0.3.0`)
- [ ] Test Auto-Trigger switching on Competitive/Story games and restore-on-close behavior.
- [ ] Test `site:youtube` rule in Chrome/Edge alongside other open browser sites.
- [ ] Test dragging one app row onto another to link a Volume Group slider and unlinking it.
- [ ] Test **Auto** tab suggestions after 3+ slider adjustments (`Learned (3+)`).
- [ ] Test keyboard hardware volume wheel hijack and `Ctrl+Alt+Scroll` in-game.
- [ ] Test DPI scaling on 125% / 150% displays and multi-monitor taskbar positions.

## Next Up (`v0.4.0`)
- [ ] **Opt-in Auto-Trigger UX & dedicated settings:**
  - Do **not** auto-switch everything silently on startup by default (`auto_trigger = false` by default).
  - Make **Auto** an explicit on/off toggle button in the header/mode strip **or** a dedicated fixed **`Auto`** mode you switch onto intentionally.
  - Add a dedicated **Auto Settings** section in Settings (`Keys` → renamed/split or Settings area): default fallback mode, debounce delay, trigger priority (Running vs Focus), return-to-previous toggle, and per-mode trigger enable/disable.
- [ ] Smooth fade/ramp transitions (e.g. 250ms) when switching modes so audio doesn't jump abruptly.
- [ ] Audio output device switcher directly inside the Mixer header/footer (Headphones vs Speakers).
- [ ] Per-app direct global hotkeys (e.g. dedicated Spotify Vol+/Vol-/Mute regardless of wheel target).
- [ ] Scrollable/overflow mode bank strip for users with >5 custom modes.
- [ ] GitHub Actions workflow to build & attach Windows release `.exe` automatically on `v*` tags.

## Ideas / Later
- [ ] Windows UI Automation (UIA) accessibility tree for screen reader support.
- [ ] Memory optimization pass on open-flyout WorkingSet.
- [ ] Light/Studio-Silver theme option.

## Completed
- [x] Core WASAPI per-app mixer backend (`v0.1.0`)
- [x] Hardware volume wheel & global hotkey hooks (`v0.1.0`)
- [x] Custom Mode Creator + `Capture current mix` + `@active`/`@others` (`v0.1.0`)
- [x] Click-through OSD toast & system tray menu (`v0.1.0`)
- [x] Studio hardware-console UI redesign via `unslop-anything` (`v0.2.0`)
- [x] Renamed to **Fader**, MIT license, screenshots, changelog/backlog (`v0.2.0`)
- [x] Smart Categories (`@game_comp`, `@game_story`, `@music`, `@social`, `@browser`) + 1-click re-categorize (`v0.3.0`)
- [x] Browser website rules (`site:youtube`, etc.) via window-title matching (`v0.3.0`)
- [x] Auto-Trigger Modes + 2s debounce + manual hold + new-session enforcement (`v0.3.0`)
- [x] Adaptive front **Auto** tab with EMA usage learning (`v0.3.0`)
- [x] Drag-and-drop linked Volume Group sliders (`v0.3.0`)
- [x] Hover tooltips on buttons and controls (`v0.3.1`)
- [x] Simplified Mode Maker with `Basic` and `Advanced` tabs (`v0.3.1`)
- [x] Dedicated `Categories` tab with **Just Chatting** category (`v0.3.1`)
