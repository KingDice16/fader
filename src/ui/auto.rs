use super::theme::*;
use super::AppController;
use crate::app_state::{HitAction, HitZone, RectF};
use crate::audio::AudioSnapshot;
use crate::config::Config;
use crate::smart::{current_context_key, detect_category, suggest_for_app};
use windows::Win32::Graphics::Direct2D::Common::D2D_RECT_F;
use windows::Win32::Graphics::Direct2D::{ID2D1SolidColorBrush, D2D1_ANTIALIAS_MODE_PER_PRIMITIVE};
impl AppController {
    #[allow(clippy::too_many_arguments)]
    pub(super) unsafe fn render_auto(
        &mut self,
        cfg: &Config,
        snap: &AudioSnapshot,
        top: f32,
        bot: f32,
        band: &ID2D1SolidColorBrush,
        well: &ID2D1SolidColorBrush,
        hover: &ID2D1SolidColorBrush,
        line: &ID2D1SolidColorBrush,
        ink: &ID2D1SolidColorBrush,
        ink_sec: &ID2D1SolidColorBrush,
        ink_dim: &ID2D1SolidColorBrush,
        amber: &ID2D1SolidColorBrush,
        amber_soft: &ID2D1SolidColorBrush,
        red: &ID2D1SolidColorBrush,
    ) {
        let r = &self.renderer;
        let running: Vec<(String, String)> = snap
            .apps
            .iter()
            .filter(|a| a.key != "__system__")
            .map(|a| (a.exe_name.clone(), a.exe_path.clone()))
            .collect();
        let ctx = current_context_key(&running, &cfg.categories);
        let ctx_title = match ctx.as_str() {
            "comp" => "Competitive session detected",
            "story" => "Story game session detected",
            "music" => "Music session detected",
            "social" => "Social / voice session detected",
            "browser" => "Browser session detected",
            _ => "Desktop mix",
        };

        // Context header band with one-click Apply mix
        let hdr_h = 56.0;
        r.fill_rect(RectF::new(1.0, top, WIN_W - 1.0, top + hdr_h), band);
        r.text(ctx_title, RectF::new(PAD_X, top + 8.0, 290.0, top + 30.0), &r.fmt_body_bold, ink);
        let sub = format!("{} app(s) open", running.len());
        r.text(&sub, RectF::new(PAD_X, top + 28.0, 250.0, top + 46.0), &r.fmt_small, ink_dim);

        let apply_r = RectF::new(WIN_W - 118.0, top + 14.0, WIN_W - PAD_X, top + 42.0);
        r.fill_round(apply_r, RAD_CTRL, amber_soft);
        r.stroke_round(apply_r, RAD_CTRL, amber, 1.0);
        r.text("Apply mix", apply_r, &r.fmt_small_center, amber);
        self.hit_zones.push(HitZone {
            rect: apply_r,
            action: HitAction::ApplyAutoMix,
        });
        r.hline(0.0, WIN_W, top + hdr_h, line, 1.0);

        // Quick toggles row
        let opt_y = top + hdr_h;
        let opt_h = 34.0;
        let sw_r = RectF::new(PAD_X, opt_y + 8.0, PAD_X + 34.0, opt_y + 26.0);
        draw_switch(r, sw_r, cfg.auto_apply_on_open, amber, well, line, ink);
        r.text("Auto-apply on open", RectF::new(PAD_X + 42.0, opt_y, 210.0, opt_y + opt_h), &r.fmt_small, ink_sec);
        self.hit_zones.push(HitZone {
            rect: RectF::new(PAD_X, opt_y, 200.0, opt_y + opt_h),
            action: HitAction::ToggleAutoApplyOnOpen,
        });

        let rst_r = RectF::new(WIN_W - 114.0, opt_y + 6.0, WIN_W - PAD_X, opt_y + opt_h - 6.0);
        if rst_r.contains(self.hover_x, self.hover_y) {
            r.fill_round(rst_r, RAD_CTRL, hover);
        } else {
            r.stroke_round(rst_r, RAD_CTRL, line, 1.0);
        }
        r.text("Reset history", rst_r, &r.fmt_small_center, ink_sec);
        self.hit_zones.push(HitZone {
            rect: rst_r,
            action: HitAction::ResetHistory,
        });
        r.hline(PAD_X, WIN_W - PAD_X, opt_y + opt_h, line, 1.0);

        // Build sorted app list by category
        let mut items: Vec<_> = snap
            .apps
            .iter()
            .filter(|a| a.key != "__system__")
            .map(|a| {
                let cat = detect_category(&a.exe_name, &a.exe_path, &cfg.categories);
                (cat, a)
            })
            .collect();
        items.sort_by_key(|(cat, a)| (cat.sort_rank(), a.display_name.to_ascii_lowercase()));

        let list_top = opt_y + opt_h;
        let row_h = 56.0;
        let max_scroll = (items.len() as f32 * row_h - (bot - list_top)).max(0.0);
        self.scroll_auto = self.scroll_auto.clamp(0.0, max_scroll);

        r.rt.PushAxisAlignedClip(
            &D2D_RECT_F {
                left: 0.0,
                top: list_top,
                right: WIN_W,
                bottom: bot,
            },
            D2D1_ANTIALIAS_MODE_PER_PRIMITIVE,
        );

        if items.is_empty() {
            r.text(
                "Open Spotify, Discord, a browser, or a game to preview smart levels.",
                RectF::new(24.0, list_top + 48.0, WIN_W - 24.0, list_top + 88.0),
                &r.fmt_small_center,
                ink_sec,
            );
        }

        for (i, (cat, app)) in items.iter().enumerate() {
            let y = list_top + i as f32 * row_h - self.scroll_auto;
            if y + row_h < list_top || y > bot {
                continue;
            }
            let (sug_vol, sug_mute, samples) = suggest_for_app(cfg, &ctx, &app.key, *cat);

            if app.icon_raw != 0 && y + 19.0 >= list_top && y + 37.0 <= bot {
                self.icon_cmds.push(IconDrawCmd {
                    hicon: app.icon_raw,
                    x: PAD_X as i32,
                    y: (y + 20.0) as i32,
                    size: 16,
                });
            }

            r.text(
                &app.display_name,
                RectF::new(42.0, y + 6.0, 265.0, y + 28.0),
                &r.fmt_body_bold,
                ink,
            );

            // Clickable category label
            let cat_lbl = cat.label();
            let cw = (cat_lbl.len() as f32 * 6.5 + 12.0).max(52.0);
            let cat_r = RectF::new(42.0, y + 29.0, 42.0 + cw, y + 47.0);
            r.fill_round(cat_r, 4.0, well);
            r.text(cat_lbl, cat_r, &r.fmt_mono_center, ink_sec);
            if y + 29.0 >= list_top - 4.0 && y + 47.0 <= bot + 4.0 {
                self.hit_zones.push(HitZone {
                    rect: cat_r,
                    action: HitAction::CycleAppCategory {
                        exe: app.exe_name.clone(),
                        path: app.exe_path.clone(),
                    },
                });
            }

            let src_txt = if samples >= 3 {
                format!("Learned ({samples})")
            } else {
                "Smart default".to_string()
            };
            r.text(
                &src_txt,
                RectF::new(42.0 + cw + 8.0, y + 29.0, 280.0, y + 47.0),
                &r.fmt_small,
                if samples >= 3 { amber } else { ink_dim },
            );

            // Current -> Suggested readout
            let cur_lbl = if app.muted {
                "Mute".to_string()
            } else {
                format!("{}%", (app.volume * 100.0).round() as u8)
            };
            let sug_lbl = if sug_mute {
                "Mute".to_string()
            } else {
                format!("{sug_vol}%")
            };
            r.text(
                &format!("{cur_lbl} -> {sug_lbl}"),
                RectF::new(WIN_W - 134.0, y + 12.0, WIN_W - PAD_X, y + 40.0),
                &r.fmt_mono_right,
                if sug_mute { red } else { amber },
            );

            if i + 1 < items.len() {
                r.hline(42.0, WIN_W - PAD_X, y + row_h, line, 1.0);
            }
        }

        r.rt.PopAxisAlignedClip();
    }

}
