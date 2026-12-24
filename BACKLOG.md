# Backlog

Living feature & testing backlog for upcoming releases. Move completed items into [CHANGELOG.md](CHANGELOG.md) when releasing a new version tag.

## Testing (Current Build `v0.2.0`)
- [ ] Test live audio playback VU meter segments in Spotify, Discord, and a game.
- [ ] Test keyboard hardware volume wheel hijack on Master, Focused App, and pinned app.
- [ ] Test `Ctrl+Alt+Scroll` mouse wheel shortcut in-game (borderless/fullscreen).
- [ ] Test custom mode creation, `Capture current mix`, and hotkey switching mid-match.
- [ ] Test DPI scaling on 125% / 150% displays and multi-monitor taskbar positions.

## Next Up
- [ ] Auto-switch volume mode when a specific `.exe` (e.g. `cs2.exe`, `VALORANT-Win64-Shipping.exe`) gains focus or launches.
- [ ] Smooth fade/ramp transitions (e.g. 250ms) when switching modes so audio doesn't jump abruptly.
- [ ] Audio output device switcher directly inside the Mixer header/footer (Headphones vs Speakers).

## Ideas / Later
- [ ] Per-app direct global hotkeys (e.g. dedicated Spotify Vol+/Vol-/Mute regardless of wheel target).
- [ ] Scrollable/overflow mode bank strip for users with >5 custom modes.
- [ ] Windows UI Automation (UIA) accessibility tree for screen reader support.
- [ ] Pure Win32/GDI or shared-surface memory optimization to drop open-flyout WorkingSet below ~15 MB.
- [ ] GitHub Actions workflow to build & attach Windows release `.exe` automatically on `v*` tags.
- [ ] Light/Studio-Silver theme option.

## Completed
- [x] Core WASAPI per-app mixer backend (`v0.1.0`)
- [x] Hardware volume wheel & global hotkey hooks (`v0.1.0`)
- [x] Custom Mode Creator + `Capture current mix` + `@active`/`@others` (`v0.1.0`)
- [x] Click-through OSD toast & system tray menu (`v0.1.0`)
- [x] Studio hardware-console UI redesign via `unslop-anything` (`v0.2.0`)
- [x] Renamed to **Fader**, MIT license, screenshots, changelog/backlog (`v0.2.0`)
