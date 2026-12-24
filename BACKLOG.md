# Backlog

Living feature & testing backlog for upcoming releases. Move completed items into [CHANGELOG.md](CHANGELOG.md) when releasing a new version tag.

## Testing (Current Build `v0.2.0`)
- [ ] Test live audio playback VU meter segments in Spotify, Discord, and a game.
- [ ] Test keyboard hardware volume wheel hijack on Master, Focused App, and pinned app.
- [ ] Test `Ctrl+Alt+Scroll` mouse wheel shortcut in-game (borderless/fullscreen).
- [ ] Test custom mode creation, `Capture current mix`, and hotkey switching mid-match.
- [ ] Test DPI scaling on 125% / 150% displays and multi-monitor taskbar positions.

## Planned — `v0.3.0` (Smart Automation & Auto-Mix)

### 1. Smart Categories (`@music`, `@social`, `@game_comp`, `@game_story`, `@browser`)
- [ ] Add built-in category tables extending existing `@active`/`@others` rule resolution (no external APIs or deps).
- [ ] `@music`: Spotify, YouTube Music, Apple Music, Tidal, Deezer, VLC, foobar2000, AIMP.
- [ ] `@social`: Discord, Teams, WhatsApp, Telegram, Skype, Slack, Zoom, TeamSpeak, Signal.
- [ ] `@game_comp`: Valorant, CS2/CS:GO, League of Legends, Overwatch, Apex, Fortnite, R6, Dota 2, Rocket League, PUBG, CoD.
- [ ] `@game_story`: known story titles + install-path heuristic (`\steamapps\common\`, `\Epic Games\`, `\XboxGames\`, `\GOG Galaxy\Games\`, `\Games\`) for unlisted games.
- [ ] `@browser`: Chrome, Edge, Firefox, Brave, Opera, Arc.
- [ ] User overrides in `config.toml` (`[categories]`) with 1-click re-categorize on any app row.
- [ ] Rule priority: `Exact exe` > `User category` > `Built-in category / path heuristic` > `@active` > `@others`.
- *(OS note: browser tabs like YouTube Music share one WASAPI session with Chrome/Edge; Windows does not expose per-tab volume natively.)*

### 2. Auto-Trigger Mode
- [ ] Per-mode trigger list matching exe name or category, running inside the existing `audio_worker` loop (no extra service/threads).
- [ ] Trigger type: **On running/launch** (stays active if you alt-tab) or **On focus** (switches when focused).
- [ ] Priority order & conflict resolution (e.g. games outrank music/chat) so two open apps never ping-pong modes.
- [ ] Return-to-previous (or fallback default) mode when the triggering app closes.
- [ ] Manual-override hold: if the user switches modes manually, auto-trigger waits until the triggering app closes or focus leaves.
- [ ] 2–3s debounce for launchers/alt-tabs + OSD toast (`Auto: Competitive (VALORANT)`) + quick tray toggle to pause auto-trigger.
- [ ] Apply active mode rules automatically to newly spawned audio sessions (e.g. launching Discord after enabling Competitive).

### 3. Auto-Mix / Adaptive Front Tab
- [ ] Add an optional front **Auto** tab showing currently running apps grouped by detected category with a suggested volume mix.
- [ ] Lightweight usage learner stored directly in `config.toml` (`[history]` — exponential moving average + sample count per `(context, exe)`, settled 2s after slider drag; no ML/DB deps).
- [ ] Cold-start fallback to Smart Category defaults until enough user samples exist (`>= 3`), with source label (`Smart default` vs `Learned from N sessions`).
- [ ] Preview + one-click **Apply** by default (plus opt-in **Auto-apply on open** setting so users are never surprised).
- [ ] One-click **Reset learned mix** button.

## Next Up (Small Wins / Later)
- [ ] Smooth fade/ramp transitions (e.g. 250ms) when switching modes so audio doesn't jump abruptly.
- [ ] Audio output device switcher directly inside the Mixer header/footer (Headphones vs Speakers).
- [ ] Per-app direct global hotkeys (e.g. dedicated Spotify Vol+/Vol-/Mute regardless of wheel target).
- [ ] Scrollable/overflow mode bank strip for users with >5 custom modes.
- [ ] GitHub Actions workflow to build & attach Windows release `.exe` automatically on `v*` tags.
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
