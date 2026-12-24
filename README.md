# Fader

**Fader** is a lightweight Rust Windows app that automatically fades and balances your app volumes based on custom modes—like **Competitive**, **Story**, or **Discord**.

Built as a single **~680 KB native executable** with zero Chromium/Electron bloat: pure Rust, Windows Core Audio (WASAPI), Direct2D/DirectWrite, and low-level hardware wheel & hotkey hooks.

<p align="center">
  <img src="docs/screenshots/mixer.png" alt="Fader Mixer view" width="260" />
  <img src="docs/screenshots/modes.png" alt="Fader Modes view" width="260" />
  <img src="docs/screenshots/mode-editor.png" alt="Fader Custom Mode Editor" width="260" />
</p>

## Why Fader?

- **Tiny & fast:** Single standalone native Windows `.exe` (~0.67 MB), near-zero idle CPU when hidden in the tray, and instant popup response.
- **No tabbing out:** Hijack your keyboard's physical volume wheel/keys (or use `Ctrl+Alt+Scroll`) to control your **Focused App** or any **Pinned App** (like Spotify or Discord) mid-game.
- **Mode presets that fit how you play:**
  - **Balanced** — Everyday listening mix
  - **Competitive** — Focused game at 100%, Discord lowered, Spotify & browser muted
  - **Story** — Game at 85% with Spotify raised for atmospheric sessions
  - **Chill** — Music forward, apps dialed back
- **Custom Mode Creator:** Build your own modes with custom names, enamel color accents, global hotkeys, **Capture current mix** (snapshots every running app in one click), dynamic **`@active`** (focused window) and **`@others`** rules, plus explicit `.exe` rules.
- **Live studio-console UI:** Warm matte graphite & Studio Amber faders with calibrated tick marks, live segmented VU peak meters, native app icons, and a click-through **On-Screen Display (OSD)** toast that never steals focus from fullscreen games.

## Default Hotkeys

Every hotkey can be rebound or cleared in the **Wheel & Keys** tab.

| Action | Default Hotkey |
| --- | --- |
| Toggle Fader flyout | `Ctrl+Alt+V` |
| Cycle volume mode | `Ctrl+Alt+M` |
| Cycle wheel target (`Master` → `Focused` → apps) | `Ctrl+Alt+W` |
| Focused app Volume Up / Down / Mute | `Ctrl+Alt+Up` / `Down` / `Space` |
| Balanced / Competitive / Story / Chill | `Ctrl+Alt+1` / `2` / `3` / `4` |
| Mouse wheel shortcut (adjustable target) | `Ctrl+Alt+Scroll` |

## Configuration

Settings and custom modes are saved automatically as human-readable TOML at:

```text
%APPDATA%\Fader\config.toml
```

You can also open it straight from **Wheel & Keys → Open config.toml** or the system tray right-click menu.

## Build from Source

Requires Windows 10/11 and Rust (`x86_64-pc-windows-gnu` or `x86_64-pc-windows-msvc`).

```powershell
cargo test
cargo build --release
```

## Changelog & Backlog

- See [CHANGELOG.md](CHANGELOG.md) for version history (`Keep a Changelog` + SemVer).
- See [BACKLOG.md](BACKLOG.md) for upcoming features and the active testing checklist.

## License

[MIT](LICENSE)
