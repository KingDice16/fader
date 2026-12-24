# Fader — unslop-anything Chart

- **Platforms:** Windows 10/11 desktop (native Win32 tray flyout + click-through OSD)
- **Stack:** Rust, `windows` crate 0.58, WASAPI Core Audio, Direct2D/DirectWrite
- **Top tasks:**
  1. Adjust per-app volume or mute without tabbing out of a game.
  2. Switch volume presets (Balanced, Competitive, Story, Chill, or custom modes) or create a custom mode.
  3. Bind the hardware volume wheel (or modifier+scroll) to Master, Focused App, or a pinned app.
- **Brand decisions:**
  - Palette: warm matte graphite (`#141412` chassis, `#1E1E1B` recessed well, `#2D2C28` hairline) with **Studio Amber (`#F0A830`)** as the signature hardware accent.
  - Type: Segoe UI (system) + Consolas (monospace shortcut keycaps & ticks).
  - Signature: horizontal studio fader strips with calibrated tick marks, live segmented VU peak meters, and machined rectangular fader caps — separated by hairlines instead of card-per-row boxes.
  - Red (`#E05246`) strictly signals muted / destructive actions.
- **Accepted exceptions / waivers:**
  - Desktop tool density (compact `432x620` tray flyout) intentionally keeps all controls immediately reachable without deep scrolling.
- **Off limits:**
  - Never steal focus from fullscreen games (OSD stays `WS_EX_NOACTIVATE | WS_EX_TRANSPARENT`).
  - Keep memory footprint small (no Chromium/Electron/GPU framework dependencies).
