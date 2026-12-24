# Fader

**Fader** is a lightweight Rust Windows app that automatically fades and balances your app volumes based on custom modes—like **Competitive**, **Story**, or **Discord**.

Built as a single **~0.80 MB native executable** with zero Chromium/Electron bloat: pure Rust, Windows Core Audio (WASAPI), Direct2D/DirectWrite, and low-level hardware wheel & hotkey hooks.

<p align="center">
  <img src="docs/screenshots/auto.png" alt="Fader Auto tab" width="260" />
  <img src="docs/screenshots/mixer.png" alt="Fader Mixer view" width="260" />
  <img src="docs/screenshots/mode-editor.png" alt="Fader Custom Mode Editor" width="260" />
</p>

## Why Fader?

- **Tiny & fast:** Single standalone native Windows `.exe` (~0.80 MB), minimal idle CPU, and instant popup response.
- **Smooth 250ms fading:** Mode and Auto-Mix switches smoothly ramp volumes with a cubic ease-out curve (cancelled instantly if you grab a slider).
- **Output Device Switcher & `eCommunications`:** Click the device pill next to **Master Output** to switch Speakers/Headphones across Console, Multimedia, and Communications roles; Discord/Teams calls on a separate headset always appear.
- **Opt-in Auto-Trigger Modes:** Off by default — flip the **Auto** pill in the top strip whenever you want automatic switching, with dedicated settings (wait delay, restore on close, fallback mode, priority) in **Keys**.
- **Smart Categories:** Auto-detects **`@game_comp`** (Valorant, CS2, League, Apex...), **`@game_story`** (known story titles + Steam/Epic/Xbox install-path heuristic), **`@music`** (Spotify, YouTube Music, Apple Music, VLC...), **`@social`** (Discord, Teams, WhatsApp, Telegram...), and **`@browser`**. Click any app's category label to re-categorize it.
- **Browser website rules (`site:`):** Match browser window titles like `site:youtube` so YouTube can play louder than other sites. *(Windows shares one WASAPI session per browser process, so background tabs in the same window share the browser's slider.)*
- **Auto-Trigger Modes:** Automatically switches to **Competitive** or **Story** when a matching game/app launches or gains focus, with 2s debounce, automatic restore on close, manual-override hold, and silent rule enforcement for newly opened apps.
- **Adaptive `Auto` tab:** Opens on a live summary of what's running right now with suggested volumes (Smart defaults at first, then **Learned** from your slider habits via lightweight EMA history—no ML or DB bloat), one-click **Apply mix**, and opt-in **Auto-apply on open**.
- **Drag-and-drop Volume Groups:** Drag any app row by its `⋮⋮` handle onto another app or group row to link them into one shared volume slider (e.g. Spotify + Edge together).
- **No tabbing out:** Hijack your keyboard's physical volume wheel/keys (or use `Ctrl+Alt+Scroll`) to control your **Focused App** or any **Pinned App** mid-game.
- **Custom Mode Creator:** Custom names, studio enamel accents, global hotkeys, **Capture current mix**, `@active`/`@others`/category/`site:` rules, and auto-triggers.
- **Studio-console UI:** Warm matte graphite & Studio Amber faders with calibrated tick marks, live segmented VU peak meters, native app icons, and a click-through **OSD** toast that never steals focus.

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
