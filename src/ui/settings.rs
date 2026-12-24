use super::theme::*;
use super::AppController;
use crate::app_state::{HitAction, HitZone, HotkeyTarget, RectF};
use crate::config::{Config, Hotkey};
use windows::Win32::Graphics::Direct2D::Common::D2D_RECT_F;
use windows::Win32::Graphics::Direct2D::{ID2D1SolidColorBrush, D2D1_ANTIALIAS_MODE_PER_PRIMITIVE};
impl AppController {
    #[allow(clippy::too_many_arguments)]
    pub(super) unsafe fn render_bindings(
        &mut self,
        cfg: &Config,
        top: f32,
        bot: f32,
        well: &ID2D1SolidColorBrush,
        hover: &ID2D1SolidColorBrush,
        line: &ID2D1SolidColorBrush,
        ink: &ID2D1SolidColorBrush,
        ink_sec: &ID2D1SolidColorBrush,
        amber: &ID2D1SolidColorBrush,
        amber_soft: &ID2D1SolidColorBrush,
        red: &ID2D1SolidColorBrush,
    ) {
        let r = &self.renderer;
        let hk_rows_count = 6 + cfg.modes.len();
        let total_h = 136.0 + 188.0 + (34.0 + hk_rows_count as f32 * 30.0) + 162.0;
        let max_scroll = (total_h - (bot - top)).max(0.0);
        self.scroll_bindings = self.scroll_bindings.clamp(0.0, max_scroll);
        let sy = self.scroll_bindings;

        r.rt.PushAxisAlignedClip(
            &D2D_RECT_F {
                left: 0.0,
                top,
                right: WIN_W,
                bottom: bot,
            },
            D2D1_ANTIALIAS_MODE_PER_PRIMITIVE,
        );

        let mut y = top + 10.0 - sy;

        // Hardware volume wheel section (flat hairline section, sliding toggle switch)
        r.text("Hardware volume wheel", RectF::new(PAD_X, y, 300.0, y + 22.0), &r.fmt_body_bold, ink);
        y += 28.0;

        r.text("Hijack keyboard volume wheel/keys", RectF::new(PAD_X, y, 310.0, y + 26.0), &r.fmt_small, ink_sec);
        let int_sw = RectF::new(WIN_W - PAD_X - 36.0, y + 4.0, WIN_W - PAD_X, y + 22.0);
        draw_switch(r, int_sw, cfg.intercept_media_volume, amber, well, line, ink);
        self.hit_zones.push(HitZone {
            rect: RectF::new(PAD_X, y, WIN_W - PAD_X, y + 26.0),
            action: HitAction::ToggleInterceptMedia,
        });
        y += 32.0;

        r.text("Mouse wheel shortcut", RectF::new(PAD_X, y, 220.0, y + 26.0), &r.fmt_small, ink_sec);
        let sm_btn = RectF::new(WIN_W - 178.0, y + 2.0, WIN_W - PAD_X, y + 24.0);
        r.fill_round(sm_btn, RAD_CTRL, if sm_btn.contains(self.hover_x, self.hover_y) { hover } else { well });
        r.stroke_round(sm_btn, RAD_CTRL, line, 1.0);
        r.text(cfg.scroll_modifier.display(), sm_btn, &r.fmt_mono_center, ink);
        self.hit_zones.push(HitZone {
            rect: sm_btn,
            action: HitAction::CycleScrollModifier,
        });
        y += 32.0;

        r.text("Step per notch", RectF::new(PAD_X, y, 200.0, y + 26.0), &r.fmt_small, ink_sec);
        for (i, step) in [2u8, 4, 5, 10].iter().enumerate() {
            let sr = RectF::new(WIN_W - 182.0 + i as f32 * 42.0, y + 2.0, WIN_W - 144.0 + i as f32 * 42.0, y + 24.0);
            let active = cfg.wheel_step == *step;
            r.fill_round(sr, RAD_CTRL, if active { amber_soft } else { well });
            r.stroke_round(sr, RAD_CTRL, if active { amber } else { line }, 1.0);
            r.text(&format!("{step}%"), sr, &r.fmt_mono_center, if active { amber } else { ink_sec });
            self.hit_zones.push(HitZone {
                rect: sr,
                action: HitAction::SetWheelStep(*step),
            });
        }
        y += 36.0;
        r.hline(PAD_X, WIN_W - PAD_X, y, line, 1.0);
        y += 10.0;

        // Dedicated Auto-Trigger Settings section (opt-in!)
        r.text("Auto-trigger settings", RectF::new(PAD_X, y, 300.0, y + 22.0), &r.fmt_body_bold, ink);
        y += 28.0;

        r.text("Enable auto-trigger", RectF::new(PAD_X, y, 290.0, y + 26.0), &r.fmt_small, ink_sec);
        draw_switch(r, RectF::new(WIN_W - PAD_X - 36.0, y + 4.0, WIN_W - PAD_X, y + 22.0), cfg.auto_trigger, amber, well, line, ink);
        self.hit_zones.push(HitZone {
            rect: RectF::new(PAD_X, y, WIN_W - PAD_X, y + 26.0),
            action: HitAction::ToggleAutoTrigger,
        });
        y += 32.0;

        r.text("Wait before switching", RectF::new(PAD_X, y, 220.0, y + 26.0), &r.fmt_small, ink_sec);
        for (i, secs) in [1u8, 2, 3, 5].iter().enumerate() {
            let sr = RectF::new(WIN_W - 182.0 + i as f32 * 42.0, y + 2.0, WIN_W - 144.0 + i as f32 * 42.0, y + 24.0);
            let active = cfg.auto_settings.debounce_secs == *secs;
            r.fill_round(sr, RAD_CTRL, if active { amber_soft } else { well });
            r.stroke_round(sr, RAD_CTRL, if active { amber } else { line }, 1.0);
            r.text(&format!("{secs}s"), sr, &r.fmt_mono_center, if active { amber } else { ink_sec });
            self.hit_zones.push(HitZone {
                rect: sr,
                action: HitAction::SetAutoDebounce(*secs),
            });
        }
        y += 32.0;

        r.text("Restore previous mode on close", RectF::new(PAD_X, y, 290.0, y + 26.0), &r.fmt_small, ink_sec);
        draw_switch(r, RectF::new(WIN_W - PAD_X - 36.0, y + 4.0, WIN_W - PAD_X, y + 22.0), cfg.auto_settings.return_to_previous, amber, well, line, ink);
        self.hit_zones.push(HitZone {
            rect: RectF::new(PAD_X, y, WIN_W - PAD_X, y + 26.0),
            action: HitAction::ToggleAutoReturn,
        });
        y += 32.0;

        r.text("Fallback mode", RectF::new(PAD_X, y, 200.0, y + 26.0), &r.fmt_small, ink_sec);
        let fb_label = cfg
            .auto_settings
            .fallback_mode_id
            .as_deref()
            .and_then(|id| cfg.modes.iter().find(|m| m.id == id))
            .map(|m| m.name.clone())
            .unwrap_or_else(|| "None".to_string());
        let fb_btn = RectF::new(WIN_W - 178.0, y + 2.0, WIN_W - PAD_X, y + 24.0);
        r.fill_round(fb_btn, RAD_CTRL, if fb_btn.contains(self.hover_x, self.hover_y) { hover } else { well });
        r.stroke_round(fb_btn, RAD_CTRL, line, 1.0);
        r.text(&fb_label, fb_btn, &r.fmt_mono_center, ink);
        self.hit_zones.push(HitZone {
            rect: fb_btn,
            action: HitAction::CycleAutoFallback,
        });
        y += 32.0;

        r.text("Trigger priority", RectF::new(PAD_X, y, 200.0, y + 26.0), &r.fmt_small, ink_sec);
        let pr_btn = RectF::new(WIN_W - 178.0, y + 2.0, WIN_W - PAD_X, y + 24.0);
        r.fill_round(pr_btn, RAD_CTRL, if pr_btn.contains(self.hover_x, self.hover_y) { hover } else { well });
        r.stroke_round(pr_btn, RAD_CTRL, line, 1.0);
        r.text(
            if cfg.auto_settings.prefer_focus { "Focus > Running" } else { "Running > Focus" },
            pr_btn,
            &r.fmt_mono_center,
            ink,
        );
        self.hit_zones.push(HitZone {
            rect: pr_btn,
            action: HitAction::ToggleAutoPreferFocus,
        });
        y += 36.0;
        r.hline(PAD_X, WIN_W - PAD_X, y, line, 1.0);
        y += 10.0;

        // Global Hotkeys section
        r.text("Global hotkeys (click to rebind)", RectF::new(PAD_X, y, 340.0, y + 22.0), &r.fmt_body_bold, ink);
        y += 28.0;

        let mut hk_rows: Vec<(String, HotkeyTarget, Option<Hotkey>)> = vec![
            ("Toggle Fader".into(), HotkeyTarget::ToggleMixer, cfg.hotkeys.toggle_mixer.clone()),
            ("Cycle volume mode".into(), HotkeyTarget::CycleMode, cfg.hotkeys.cycle_mode.clone()),
            ("Cycle wheel target".into(), HotkeyTarget::CycleWheelTarget, cfg.hotkeys.cycle_wheel_target.clone()),
            ("Focused app vol +".into(), HotkeyTarget::ActiveVolUp, cfg.hotkeys.active_vol_up.clone()),
            ("Focused app vol -".into(), HotkeyTarget::ActiveVolDown, cfg.hotkeys.active_vol_down.clone()),
            ("Focused app mute".into(), HotkeyTarget::ActiveMute, cfg.hotkeys.active_mute.clone()),
        ];
        for mode in &cfg.modes {
            hk_rows.push((
                format!("Mode: {}", mode.name),
                HotkeyTarget::ModeHotkey(mode.id.clone()),
                mode.hotkey.clone(),
            ));
        }

        for (label, target, hk) in hk_rows {
            r.text(&label, RectF::new(PAD_X, y, 220.0, y + 26.0), &r.fmt_small, ink_sec);
            let recording = self.recording_target.as_ref() == Some(&target);
            let btn = RectF::new(WIN_W - 178.0, y + 2.0, WIN_W - 44.0, y + 24.0);
            r.fill_round(btn, RAD_CTRL, if recording { amber_soft } else { well });
            r.stroke_round(btn, RAD_CTRL, if recording { amber } else { line }, 1.0);
            let txt = if recording {
                "Press combo...".to_string()
            } else {
                hk.as_ref().map(|h| h.display()).unwrap_or_else(|| "Unbound".to_string())
            };
            r.text(&txt, btn, &r.fmt_mono_center, if recording { amber } else { ink });
            self.hit_zones.push(HitZone {
                rect: btn,
                action: HitAction::RecordHotkey(target.clone()),
            });

            let clr = RectF::new(WIN_W - 40.0, y + 2.0, WIN_W - PAD_X, y + 24.0);
            let clr_hov = clr.contains(self.hover_x, self.hover_y);
            if clr_hov {
                r.fill_round(clr, RAD_CTRL, hover);
            }
            icon_close(r, (clr.l + clr.r) * 0.5, (clr.t + clr.b) * 0.5, 3.6, if clr_hov { red } else { ink_sec });
            self.hit_zones.push(HitZone {
                rect: clr,
                action: HitAction::ClearHotkey(target),
            });
            y += 30.0;
        }

        y += 8.0;
        r.hline(PAD_X, WIN_W - PAD_X, y, line, 1.0);
        y += 10.0;

        // Preferences
        r.text("Preferences", RectF::new(PAD_X, y, 200.0, y + 22.0), &r.fmt_body_bold, ink);
        y += 28.0;

        r.text("Smooth 250ms volume fade", RectF::new(PAD_X, y, 290.0, y + 26.0), &r.fmt_small, ink_sec);
        draw_switch(r, RectF::new(WIN_W - PAD_X - 36.0, y + 4.0, WIN_W - PAD_X, y + 22.0), cfg.smooth_fade, amber, well, line, ink);
        self.hit_zones.push(HitZone {
            rect: RectF::new(PAD_X, y, WIN_W - PAD_X, y + 26.0),
            action: HitAction::ToggleSmoothFade,
        });
        y += 32.0;

        r.text("On-screen volume toast (OSD)", RectF::new(PAD_X, y, 290.0, y + 26.0), &r.fmt_small, ink_sec);
        draw_switch(r, RectF::new(WIN_W - PAD_X - 36.0, y + 4.0, WIN_W - PAD_X, y + 22.0), cfg.show_osd, amber, well, line, ink);
        self.hit_zones.push(HitZone {
            rect: RectF::new(PAD_X, y, WIN_W - PAD_X, y + 26.0),
            action: HitAction::ToggleOsd,
        });
        y += 32.0;

        r.text("Launch at Windows startup", RectF::new(PAD_X, y, 290.0, y + 26.0), &r.fmt_small, ink_sec);
        draw_switch(r, RectF::new(WIN_W - PAD_X - 36.0, y + 4.0, WIN_W - PAD_X, y + 22.0), cfg.launch_at_startup, amber, well, line, ink);
        self.hit_zones.push(HitZone {
            rect: RectF::new(PAD_X, y, WIN_W - PAD_X, y + 26.0),
            action: HitAction::ToggleStartup,
        });
        y += 36.0;

        let cfg_btn = RectF::new(PAD_X, y, WIN_W - PAD_X, y + 28.0);
        r.fill_round(cfg_btn, RAD_CTRL, if cfg_btn.contains(self.hover_x, self.hover_y) { hover } else { well });
        r.stroke_round(cfg_btn, RAD_CTRL, line, 1.0);
        r.text("Open config.toml", cfg_btn, &r.fmt_mono_center, ink);
        self.hit_zones.push(HitZone {
            rect: cfg_btn,
            action: HitAction::OpenConfigFile,
        });

        r.rt.PopAxisAlignedClip();
    }
}
