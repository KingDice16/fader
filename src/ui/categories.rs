use super::theme::*;
use super::AppController;
use crate::app_state::{HitAction, HitZone, RectF, TextField};
use crate::audio::{resolve_friendly_name, AudioSnapshot};
use crate::config::{
    Config, TARGET_BROWSER, TARGET_CHATTING, TARGET_GAME_COMP, TARGET_GAME_STORY, TARGET_MUSIC,
    TARGET_SOCIAL,
};
use crate::smart::{builtin_exes, detect_category, AppCategory};
use windows::Win32::Graphics::Direct2D::Common::D2D_RECT_F;
use windows::Win32::Graphics::Direct2D::{ID2D1SolidColorBrush, D2D1_ANTIALIAS_MODE_PER_PRIMITIVE};
impl AppController {
    #[allow(clippy::too_many_arguments)]
    pub(super) unsafe fn render_categories(
        &mut self,
        cfg: &Config,
        snap: &AudioSnapshot,
        top: f32,
        bot: f32,
        well: &ID2D1SolidColorBrush,
        hover: &ID2D1SolidColorBrush,
        line: &ID2D1SolidColorBrush,
        ink: &ID2D1SolidColorBrush,
        ink_sec: &ID2D1SolidColorBrush,
        ink_dim: &ID2D1SolidColorBrush,
        amber: &ID2D1SolidColorBrush,
        amber_soft: &ID2D1SolidColorBrush,
        red: &ID2D1SolidColorBrush,
        red_soft: &ID2D1SolidColorBrush,
    ) {
        let r = &self.renderer;
        let cats = [
            (TARGET_GAME_COMP, "Comp"),
            (TARGET_GAME_STORY, "Story"),
            (TARGET_MUSIC, "Music"),
            (TARGET_SOCIAL, "Social"),
            (TARGET_CHATTING, "Chatting"),
            (TARGET_BROWSER, "Browser"),
        ];

        // Category selector strip
        let mut px = PAD_X;
        let py = top + 10.0;
        for (tag, short) in cats {
            let pw = (short.len() as f32 * 6.8 + 16.0).max(52.0);
            let pr = RectF::new(px, py, px + pw, py + 24.0);
            let active = self.selected_category.eq_ignore_ascii_case(tag);
            if active {
                r.fill_round(pr, RAD_CTRL, amber_soft);
                r.stroke_round(pr, RAD_CTRL, amber, 1.0);
            } else if pr.contains(self.hover_x, self.hover_y) {
                r.fill_round(pr, RAD_CTRL, hover);
            } else {
                r.stroke_round(pr, RAD_CTRL, line, 1.0);
            }
            r.text(short, pr, &r.fmt_small_center, if active { amber } else { ink_sec });
            self.hit_zones.push(HitZone {
                rect: pr,
                action: HitAction::SelectCategory(tag.to_string()),
            });
            px += pw + 5.0;
        }

        // Custom app.exe input to add directly to selected category
        let in_y = py + 34.0;
        let focused = self.focused_field == TextField::CategoryExe;
        let in_r = RectF::new(PAD_X, in_y, WIN_W - 76.0, in_y + 28.0);
        r.fill_round(in_r, RAD_CTRL, well);
        r.stroke_round(in_r, RAD_CTRL, if focused { amber } else { line }, 1.0);
        let in_txt = if self.cat_exe_input.is_empty() && !focused {
            "Add app (e.g. discord.exe or cs2.exe)".to_string()
        } else if focused {
            format!("{}|", self.cat_exe_input)
        } else {
            self.cat_exe_input.clone()
        };
        r.text(
            &in_txt,
            RectF::new(in_r.l + 10.0, in_r.t, in_r.r - 10.0, in_r.b),
            &r.fmt_mono,
            if self.cat_exe_input.is_empty() && !focused { ink_dim } else { ink },
        );
        self.hit_zones.push(HitZone {
            rect: in_r,
            action: HitAction::EditorFocusField(TextField::CategoryExe),
        });

        let add_r = RectF::new(WIN_W - 70.0, in_y, WIN_W - PAD_X, in_y + 28.0);
        r.fill_round(add_r, RAD_CTRL, amber_soft);
        r.stroke_round(add_r, RAD_CTRL, amber, 1.0);
        r.text("Add", add_r, &r.fmt_small_center, amber);
        self.hit_zones.push(HitZone {
            rect: add_r,
            action: HitAction::AddCustomCategoryExe,
        });

        // Quick-add currently running apps
        let mut qx = PAD_X;
        let qy = in_y + 34.0;
        let mut shown = 0usize;
        for app in &snap.apps {
            if app.key == "__system__" || shown >= 4 {
                continue;
            }
            let cur = detect_category(&app.exe_name, &app.exe_path, &cfg.categories);
            if cur.target_tag().eq_ignore_ascii_case(&self.selected_category) {
                continue;
            }
            let w = (app.display_name.len() as f32 * 6.3 + 22.0).clamp(62.0, 126.0);
            if qx + w > WIN_W - PAD_X {
                break;
            }
            let qr = RectF::new(qx, qy, qx + w, qy + 22.0);
            r.stroke_round(qr, RAD_CTRL, line, 1.0);
            r.text(&format!("+ {}", app.display_name), qr, &r.fmt_small_center, ink_sec);
            self.hit_zones.push(HitZone {
                rect: qr,
                action: HitAction::AssignAppCategory {
                    exe: app.exe_name.clone(),
                    tag: self.selected_category.clone(),
                },
            });
            qx += w + 5.0;
            shown += 1;
        }

        let list_top = if shown > 0 { qy + 30.0 } else { in_y + 38.0 };
        r.hline(PAD_X, WIN_W - PAD_X, list_top, line, 1.0);

        let sel_cat = AppCategory::from_tag(&self.selected_category).unwrap_or(AppCategory::Social);
        let custom_items: Vec<String> = cfg
            .categories
            .iter()
            .filter(|(_, tag)| tag.eq_ignore_ascii_case(&self.selected_category))
            .map(|(exe, _)| exe.clone())
            .collect();
        let builtin_items = builtin_exes(sel_cat);

        let mut rows: Vec<(String, bool)> = Vec::new();
        for exe in custom_items {
            rows.push((exe, true));
        }
        for &exe in builtin_items {
            let overridden_elsewhere = cfg
                .categories
                .get(&exe.to_ascii_lowercase())
                .map(|t| !t.eq_ignore_ascii_case(&self.selected_category))
                .unwrap_or(false);
            if !overridden_elsewhere && !rows.iter().any(|(e, _)| e.eq_ignore_ascii_case(exe)) {
                rows.push((exe.to_string(), false));
            }
        }

        let row_h = 34.0;
        let max_scroll = (rows.len() as f32 * row_h - (bot - list_top - 4.0)).max(0.0);
        self.scroll_categories = self.scroll_categories.clamp(0.0, max_scroll);

        r.rt.PushAxisAlignedClip(
            &D2D_RECT_F {
                left: 0.0,
                top: list_top + 1.0,
                right: WIN_W,
                bottom: bot,
            },
            D2D1_ANTIALIAS_MODE_PER_PRIMITIVE,
        );

        if rows.is_empty() {
            r.text(
                "No apps assigned yet. Add one above.",
                RectF::new(PAD_X, list_top + 24.0, WIN_W - PAD_X, list_top + 52.0),
                &r.fmt_small_center,
                ink_dim,
            );
        }

        for (i, (exe, is_custom)) in rows.iter().enumerate() {
            let y = list_top + 4.0 + i as f32 * row_h - self.scroll_categories;
            if y + row_h < list_top || y > bot {
                continue;
            }
            let friendly = resolve_friendly_name(exe, "");
            r.text(
                &friendly,
                RectF::new(PAD_X, y, 220.0, y + row_h),
                if *is_custom { &r.fmt_body_bold } else { &r.fmt_body },
                if *is_custom { ink } else { ink_sec },
            );
            r.text(
                exe,
                RectF::new(210.0, y, WIN_W - 60.0, y + row_h),
                &r.fmt_mono,
                ink_dim,
            );
            if *is_custom {
                let del_r = RectF::new(WIN_W - 42.0, y + 6.0, WIN_W - PAD_X, y + row_h - 6.0);
                let hov = del_r.contains(self.hover_x, self.hover_y);
                if hov {
                    r.fill_round(del_r, RAD_CTRL, red_soft);
                }
                icon_close(r, (del_r.l + del_r.r) * 0.5, (del_r.t + del_r.b) * 0.5, 3.8, if hov { red } else { ink_sec });
                if y + 6.0 >= list_top - 4.0 && y + row_h <= bot + 4.0 {
                    self.hit_zones.push(HitZone {
                        rect: del_r,
                        action: HitAction::RemoveAppCategory(exe.clone()),
                    });
                }
            } else {
                r.text("built-in", RectF::new(WIN_W - 76.0, y, WIN_W - PAD_X, y + row_h), &r.fmt_mono_right, ink_dim);
            }
            if i + 1 < rows.len() {
                r.hline(PAD_X, WIN_W - PAD_X, y + row_h, line, 1.0);
            }
        }

        r.rt.PopAxisAlignedClip();
    }

}
