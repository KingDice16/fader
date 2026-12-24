use super::theme::*;
use super::AppController;
use crate::app_state::{EditorTab, HitAction, HitZone, HotkeyTarget, RectF, TextField};
use crate::audio::AudioSnapshot;
use crate::config::{
    parse_hex_color, Config, MODE_COLORS, TARGET_ACTIVE, TARGET_BROWSER, TARGET_CHATTING,
    TARGET_GAME_COMP, TARGET_GAME_STORY, TARGET_MUSIC, TARGET_OTHERS, TARGET_SOCIAL,
};
use windows::Win32::Graphics::Direct2D::Common::D2D_RECT_F;
use windows::Win32::Graphics::Direct2D::{ID2D1SolidColorBrush, D2D1_ANTIALIAS_MODE_PER_PRIMITIVE};
impl AppController {
    #[allow(clippy::too_many_arguments)]
    pub(super) unsafe fn render_modes_list(
        &mut self,
        cfg: &Config,
        top: f32,
        bot: f32,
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
        r.text(
            "Volume modes",
            RectF::new(PAD_X, top + 8.0, 240.0, top + 36.0),
            &r.fmt_body_bold,
            ink,
        );
        let new_r = RectF::new(WIN_W - 116.0, top + 10.0, WIN_W - PAD_X, top + 36.0);
        r.fill_round(new_r, RAD_CTRL, amber_soft);
        r.stroke_round(new_r, RAD_CTRL, amber, 1.0);
        r.text("New mode", new_r, &r.fmt_small_center, amber);
        self.hit_zones.push(HitZone {
            rect: new_r,
            action: HitAction::NewMode,
        });
        r.hline(0.0, WIN_W, top + 44.0, line, 1.0);

        let list_top = top + 44.0;
        let row_h = 74.0;
        let max_scroll = (cfg.modes.len() as f32 * row_h - (bot - list_top)).max(0.0);
        self.scroll_modes = self.scroll_modes.clamp(0.0, max_scroll);

        r.rt.PushAxisAlignedClip(
            &D2D_RECT_F {
                left: 0.0,
                top: list_top,
                right: WIN_W,
                bottom: bot,
            },
            D2D1_ANTIALIAS_MODE_PER_PRIMITIVE,
        );

        for (i, mode) in cfg.modes.iter().enumerate() {
            let y = list_top + i as f32 * row_h - self.scroll_modes;
            if y + row_h < list_top || y > bot {
                continue;
            }
            let is_active = cfg.active_mode_id.as_deref() == Some(mode.id.as_str());
            let (cr, cg, cb) = parse_hex_color(&mode.color);
            let mc = r.brush((cr, cg, cb), 1.0);

            // Subtle active marker bar (3px vertical console LED indicator)
            if is_active {
                r.fill_rect(RectF::new(0.0, y + 12.0, 3.0, y + row_h - 12.0), &mc);
            }

            r.text(
                &mode.name,
                RectF::new(PAD_X, y + 10.0, 210.0, y + 32.0),
                &r.fmt_body_bold,
                if is_active { ink } else { ink_sec },
            );

            // Monospace shortcut keycap
            if let Some(hk) = &mode.hotkey {
                if hk.vk != 0 {
                    let hk_txt = hk.display();
                    let kw = (hk_txt.len() as f32 * 6.8 + 12.0).max(52.0);
                    let kr = RectF::new(PAD_X, y + 34.0, PAD_X + kw, y + 52.0);
                    r.stroke_round(kr, 4.0, line, 1.0);
                    r.text(&hk_txt, kr, &r.fmt_mono_center, ink_dim);
                }
            }

            // Plain readable rule summary (no middle-dot soup!)
            let summary: String = mode
                .rules
                .iter()
                .take(3)
                .map(|ru| {
                    let lbl = if ru.target == TARGET_ACTIVE {
                        "Active".to_string()
                    } else if ru.target == TARGET_OTHERS {
                        "Others".to_string()
                    } else {
                        ru.display_label()
                    };
                    if ru.mute {
                        format!("{lbl} Mute")
                    } else {
                        format!("{lbl} {}%", ru.volume)
                    }
                })
                .collect::<Vec<_>>()
                .join(", ");
            let sum_x = if mode.hotkey.as_ref().map(|h| h.vk != 0).unwrap_or(false) {
                PAD_X + 86.0
            } else {
                PAD_X
            };
            r.text(
                &summary,
                RectF::new(sum_x, y + 34.0, WIN_W - PAD_X, y + 54.0),
                &r.fmt_small,
                ink_dim,
            );

            // Right action cluster: Apply / Edit pencil / Duplicate / Trash
            let apply_r = RectF::new(WIN_W - 180.0, y + 10.0, WIN_W - 116.0, y + 32.0);
            if is_active {
                r.fill_round(apply_r, RAD_CTRL, amber_soft);
                r.text("Active", apply_r, &r.fmt_small_center, amber);
            } else {
                if apply_r.contains(self.hover_x, self.hover_y) {
                    r.fill_round(apply_r, RAD_CTRL, hover);
                } else {
                    r.stroke_round(apply_r, RAD_CTRL, line, 1.0);
                }
                r.text("Apply", apply_r, &r.fmt_small_center, ink);
            }
            self.hit_zones.push(HitZone {
                rect: apply_r,
                action: HitAction::ActivateMode(mode.id.clone()),
            });

            let edit_r = RectF::new(WIN_W - 108.0, y + 10.0, WIN_W - 82.0, y + 32.0);
            if edit_r.contains(self.hover_x, self.hover_y) {
                r.fill_round(edit_r, RAD_CTRL, hover);
            }
            icon_pencil(r, (edit_r.l + edit_r.r) * 0.5, (edit_r.t + edit_r.b) * 0.5, ink_sec);
            self.hit_zones.push(HitZone {
                rect: edit_r,
                action: HitAction::EditMode(mode.id.clone()),
            });

            let dup_r = RectF::new(WIN_W - 76.0, y + 10.0, WIN_W - 50.0, y + 32.0);
            if dup_r.contains(self.hover_x, self.hover_y) {
                r.fill_round(dup_r, RAD_CTRL, hover);
            }
            icon_copy(r, (dup_r.l + dup_r.r) * 0.5, (dup_r.t + dup_r.b) * 0.5, ink_sec);
            self.hit_zones.push(HitZone {
                rect: dup_r,
                action: HitAction::DuplicateMode(mode.id.clone()),
            });

            let del_r = RectF::new(WIN_W - 44.0, y + 10.0, WIN_W - PAD_X, y + 32.0);
            let del_hov = del_r.contains(self.hover_x, self.hover_y) && cfg.modes.len() > 1;
            if del_hov {
                r.fill_round(del_r, RAD_CTRL, red_soft);
            }
            icon_trash(
                r,
                (del_r.l + del_r.r) * 0.5,
                (del_r.t + del_r.b) * 0.5,
                if del_hov { red } else { ink_dim },
            );
            if cfg.modes.len() > 1 {
                self.hit_zones.push(HitZone {
                    rect: del_r,
                    action: HitAction::DeleteMode(mode.id.clone()),
                });
            }

            if i + 1 < cfg.modes.len() {
                r.hline(PAD_X, WIN_W - PAD_X, y + row_h, line, 1.0);
            }
        }

        r.rt.PopAxisAlignedClip();
    }


    #[allow(clippy::too_many_arguments)]
    pub(super) unsafe fn render_mode_editor(
        &mut self,
        snap: &AudioSnapshot,
        top: f32,
        bot: f32,
        well: &ID2D1SolidColorBrush,
        hover: &ID2D1SolidColorBrush,
        line: &ID2D1SolidColorBrush,
        tick: &ID2D1SolidColorBrush,
        ink: &ID2D1SolidColorBrush,
        ink_sec: &ID2D1SolidColorBrush,
        amber: &ID2D1SolidColorBrush,
        red: &ID2D1SolidColorBrush,
        red_soft: &ID2D1SolidColorBrush,
        green: &ID2D1SolidColorBrush,
        cap_soft: &ID2D1SolidColorBrush,
    ) {
        let Some(ed) = self.editor.clone() else { return };
        let r = &self.renderer;
        let (cr, cg, cb) = parse_hex_color(&ed.color);
        let mc = r.brush((cr, cg, cb), 1.0);
        let mc_soft = r.brush((cr, cg, cb), 0.18);

        // Header bar
        r.text(
            if ed.is_new { "New mode" } else { "Edit mode" },
            RectF::new(PAD_X, top + 8.0, 150.0, top + 34.0),
            &r.fmt_body_bold,
            ink,
        );
        let cancel_r = RectF::new(WIN_W - 148.0, top + 8.0, WIN_W - 90.0, top + 34.0);
        if cancel_r.contains(self.hover_x, self.hover_y) {
            r.fill_round(cancel_r, RAD_CTRL, hover);
        }
        r.text("Cancel", cancel_r, &r.fmt_small_center, ink_sec);
        self.hit_zones.push(HitZone {
            rect: cancel_r,
            action: HitAction::EditorCancel,
        });

        let save_r = RectF::new(WIN_W - 84.0, top + 8.0, WIN_W - PAD_X, top + 34.0);
        r.fill_round(save_r, RAD_CTRL, &mc_soft);
        r.stroke_round(save_r, RAD_CTRL, &mc, 1.0);
        r.text("Save", save_r, &r.fmt_small_center, ink);
        self.hit_zones.push(HitZone {
            rect: save_r,
            action: HitAction::EditorSave,
        });

        // Basic / Advanced sub-tabs (clean underline)
        let sub_y = top + 38.0;
        let sub_h = 26.0;
        for (i, (et, lbl)) in [(EditorTab::Basic, "Basic"), (EditorTab::Advanced, "Advanced")].iter().enumerate() {
            let sr = RectF::new(PAD_X + i as f32 * 82.0, sub_y, PAD_X + i as f32 * 82.0 + 72.0, sub_y + sub_h);
            let active = ed.tab == *et;
            r.text(lbl, sr, if active { &r.fmt_small_bold } else { &r.fmt_small }, if active { ink } else { ink_sec });
            if active {
                r.fill_rect(RectF::new(sr.l + 4.0, sub_y + sub_h - 2.0, sr.r - 4.0, sub_y + sub_h), &mc);
            }
            self.hit_zones.push(HitZone {
                rect: sr,
                action: HitAction::EditorTab(*et),
            });
        }
        r.hline(PAD_X, WIN_W - PAD_X, sub_y + sub_h, line, 1.0);

        let body_y = sub_y + sub_h + 10.0;
        let rules_top = if ed.tab == EditorTab::Basic {
            // --- BASIC: Simple, casual mode setup ---
            let name_r = RectF::new(PAD_X, body_y, WIN_W - PAD_X, body_y + 30.0);
            let name_focused = self.focused_field == TextField::ModeName;
            r.fill_round(name_r, RAD_CTRL, well);
            r.stroke_round(name_r, RAD_CTRL, if name_focused { &mc } else { line }, 1.0);
            let display_name = if name_focused { format!("{}|", ed.name) } else { ed.name.clone() };
            r.text(&display_name, RectF::new(name_r.l + 10.0, name_r.t, name_r.r - 10.0, name_r.b), &r.fmt_body, ink);
            self.hit_zones.push(HitZone {
                rect: name_r,
                action: HitAction::EditorFocusField(TextField::ModeName),
            });

            let col_y = body_y + 38.0;
            for (i, hex) in MODE_COLORS.iter().enumerate() {
                let cx = PAD_X + 9.0 + i as f32 * 24.0;
                let cy = col_y + 13.0;
                let (sr, sg, sb) = parse_hex_color(hex);
                let sw = r.brush((sr, sg, sb), 1.0);
                r.fill_circle(cx, cy, 7.0, &sw);
                if ed.color.eq_ignore_ascii_case(hex) {
                    r.stroke_circle(cx, cy, 10.0, ink, 1.3);
                }
                self.hit_zones.push(HitZone {
                    rect: RectF::new(cx - 10.0, col_y + 2.0, cx + 10.0, col_y + 24.0),
                    action: HitAction::EditorPickColor((*hex).to_string()),
                });
            }

            let cap_r = RectF::new(WIN_W - 166.0, col_y, WIN_W - PAD_X, col_y + 26.0);
            r.fill_round(cap_r, RAD_CTRL, if cap_r.contains(self.hover_x, self.hover_y) { hover } else { well });
            r.stroke_round(cap_r, RAD_CTRL, line, 1.0);
            r.text("Capture current mix", cap_r, &r.fmt_small_center, ink);
            self.hit_zones.push(HitZone {
                rect: cap_r,
                action: HitAction::EditorCaptureCurrent,
            });

            // Quick-add currently open apps
            let mut qx = PAD_X;
            let qy = col_y + 34.0;
            let mut shown = 0usize;
            for app in &snap.apps {
                if app.key == "__system__" || shown >= 4 {
                    continue;
                }
                if ed.rules.iter().any(|ru| ru.target.eq_ignore_ascii_case(&app.exe_name)) {
                    continue;
                }
                let w = (app.display_name.len() as f32 * 6.4 + 22.0).clamp(62.0, 128.0);
                if qx + w > WIN_W - PAD_X {
                    break;
                }
                let qr = RectF::new(qx, qy, qx + w, qy + 22.0);
                r.stroke_round(qr, RAD_CTRL, line, 1.0);
                r.text(&format!("+ {}", app.display_name), qr, &r.fmt_small_center, ink_sec);
                self.hit_zones.push(HitZone {
                    rect: qr,
                    action: HitAction::EditorAddRulePreset {
                        target: app.exe_name.clone(),
                        label: app.display_name.clone(),
                    },
                });
                qx += w + 5.0;
                shown += 1;
            }
            if shown > 0 { qy + 30.0 } else { col_y + 36.0 }
        } else {
            // --- ADVANCED: Hotkey, Master override, Auto-triggers, Categories & site: rules ---
            let rec_active = self.recording_target == Some(HotkeyTarget::EditorHotkey);
            r.text("Hotkey", RectF::new(PAD_X, body_y, 70.0, body_y + 28.0), &r.fmt_small, ink_sec);
            let hk_r = RectF::new(82.0, body_y, WIN_W - 46.0, body_y + 28.0);
            r.fill_round(hk_r, RAD_CTRL, if rec_active { &mc_soft } else { well });
            r.stroke_round(hk_r, RAD_CTRL, if rec_active { &mc } else { line }, 1.0);
            let hk_label = if rec_active {
                "Press key...".to_string()
            } else {
                ed.hotkey.as_ref().map(|h| h.display()).unwrap_or_else(|| "Set hotkey".to_string())
            };
            r.text(&hk_label, hk_r, &r.fmt_mono_center, if rec_active { &mc } else { ink });
            self.hit_zones.push(HitZone {
                rect: hk_r,
                action: HitAction::EditorRecordHotkey,
            });
            let hk_clr = RectF::new(WIN_W - 42.0, body_y, WIN_W - PAD_X, body_y + 28.0);
            if hk_clr.contains(self.hover_x, self.hover_y) {
                r.fill_round(hk_clr, RAD_CTRL, red_soft);
            }
            icon_close(r, (hk_clr.l + hk_clr.r) * 0.5, (hk_clr.t + hk_clr.b) * 0.5, 4.0, ink_sec);
            self.hit_zones.push(HitZone {
                rect: hk_clr,
                action: HitAction::EditorClearHotkey,
            });

            // Master volume override
            let mst_y = body_y + 36.0;
            let sw_r = RectF::new(PAD_X, mst_y + 6.0, PAD_X + 34.0, mst_y + 24.0);
            draw_switch(r, sw_r, ed.set_master, &mc, well, line, ink);
            r.text("Master", RectF::new(PAD_X + 42.0, mst_y, 110.0, mst_y + 30.0), &r.fmt_small_bold, if ed.set_master { ink } else { ink_sec });
            self.hit_zones.push(HitZone {
                rect: RectF::new(PAD_X, mst_y, 108.0, mst_y + 30.0),
                action: HitAction::EditorToggleSetMaster,
            });

            let m_slider = RectF::new(116.0, mst_y + 6.0, WIN_W - 92.0, mst_y + 24.0);
            let master_disabled = !ed.set_master;
            draw_fader(
                r,
                m_slider,
                ed.master_volume as f32 / 100.0,
                0.0,
                ed.master_mute,
                if master_disabled { tick } else { &mc },
                if master_disabled { ink_sec } else { ink },
                well,
                tick,
                red,
                green,
                amber,
                false,
            );
            self.hit_zones.push(HitZone {
                rect: m_slider,
                action: HitAction::EditorMasterSlider,
            });

            let mm_r = RectF::new(WIN_W - 86.0, mst_y + 4.0, WIN_W - 60.0, mst_y + 26.0);
            icon_speaker(r, (mm_r.l + mm_r.r) * 0.5, (mm_r.t + mm_r.b) * 0.5, ed.master_mute, if ed.master_mute { red } else { ink_sec });
            self.hit_zones.push(HitZone {
                rect: mm_r,
                action: HitAction::EditorMasterMute,
            });
            let ed_master_lbl = if ed.master_mute { "Mute".to_string() } else { format!("{}%", ed.master_volume) };
            r.text(&ed_master_lbl, RectF::new(WIN_W - 58.0, mst_y, WIN_W - PAD_X, mst_y + 30.0), &r.fmt_mono_right, if ed.master_mute { red } else { ink });

            // Auto-triggers
            let tr_y = mst_y + 36.0;
            r.text("Trigger:", RectF::new(PAD_X, tr_y, PAD_X + 52.0, tr_y + 22.0), &r.fmt_mono, ink_sec);
            let mut tx = PAD_X + 56.0;
            for (t_tag, lbl) in [
                (TARGET_GAME_COMP, "Comp"),
                (TARGET_GAME_STORY, "Story"),
                (TARGET_MUSIC, "Music"),
                (TARGET_SOCIAL, "Social"),
                (TARGET_CHATTING, "Chat"),
            ] {
                let active_idx = ed.triggers.iter().position(|t| t.target.eq_ignore_ascii_case(t_tag));
                let label = match active_idx {
                    Some(i) => format!("{}:{}", lbl, if ed.triggers[i].on == crate::config::TriggerOn::Running { "R" } else { "F" }),
                    None => lbl.to_string(),
                };
                let tw = (label.len() as f32 * 6.5 + 12.0).max(44.0);
                if tx + tw > WIN_W - PAD_X {
                    break;
                }
                let tr_r = RectF::new(tx, tr_y, tx + tw, tr_y + 22.0);
                if active_idx.is_some() {
                    r.fill_round(tr_r, RAD_CTRL, &mc_soft);
                    r.stroke_round(tr_r, RAD_CTRL, &mc, 1.0);
                } else {
                    r.stroke_round(tr_r, RAD_CTRL, line, 1.0);
                }
                r.text(&label, tr_r, &r.fmt_mono_center, if active_idx.is_some() { ink } else { ink_sec });
                self.hit_zones.push(HitZone {
                    rect: tr_r,
                    action: match active_idx {
                        Some(i) => HitAction::EditorCycleTriggerMode(i),
                        None => HitAction::EditorToggleTrigger(t_tag.to_string()),
                    },
                });
                tx += tw + 5.0;
            }

            // Custom app / site: rule input
            let add_y = tr_y + 30.0;
            let exe_focused = self.focused_field == TextField::CustomRuleExe;
            let exe_r = RectF::new(PAD_X, add_y, WIN_W - 64.0, add_y + 26.0);
            r.fill_round(exe_r, RAD_CTRL, well);
            r.stroke_round(exe_r, RAD_CTRL, if exe_focused { &mc } else { line }, 1.0);
            let exe_txt = if ed.custom_exe_input.is_empty() && !exe_focused {
                "app.exe or site:youtube".to_string()
            } else if exe_focused {
                format!("{}|", ed.custom_exe_input)
            } else {
                ed.custom_exe_input.clone()
            };
            r.text(&exe_txt, RectF::new(exe_r.l + 8.0, exe_r.t, exe_r.r - 8.0, exe_r.b), &r.fmt_mono, if ed.custom_exe_input.is_empty() && !exe_focused { ink_sec } else { ink });
            self.hit_zones.push(HitZone {
                rect: exe_r,
                action: HitAction::EditorFocusField(TextField::CustomRuleExe),
            });
            let add_btn = RectF::new(WIN_W - 58.0, add_y, WIN_W - PAD_X, add_y + 26.0);
            r.fill_round(add_btn, RAD_CTRL, &mc_soft);
            r.text("Add", add_btn, &r.fmt_small_center, ink);
            self.hit_zones.push(HitZone {
                rect: add_btn,
                action: HitAction::EditorAddCustomExe,
            });

            // Category & website quick chips
            let cat_y = add_y + 32.0;
            let quick_cats = [
                (TARGET_ACTIVE, "@active"),
                (TARGET_OTHERS, "@others"),
                (TARGET_GAME_COMP, "@comp"),
                (TARGET_GAME_STORY, "@story"),
                (TARGET_MUSIC, "@music"),
                (TARGET_SOCIAL, "@social"),
                (TARGET_CHATTING, "@chat"),
                (TARGET_BROWSER, "@web"),
                ("site:youtube", "YouTube"),
            ];
            let mut cx = PAD_X;
            let mut cy = cat_y;
            for (target, short_lbl) in quick_cats {
                let cw = (short_lbl.len() as f32 * 6.4 + 12.0).max(44.0);
                if cx + cw > WIN_W - PAD_X {
                    cx = PAD_X;
                    cy += 26.0;
                }
                let qr = RectF::new(cx, cy, cx + cw, cy + 22.0);
                r.stroke_round(qr, RAD_CTRL, line, 1.0);
                r.text(short_lbl, qr, &r.fmt_mono_center, ink_sec);
                self.hit_zones.push(HitZone {
                    rect: qr,
                    action: HitAction::EditorAddRulePreset {
                        target: target.to_string(),
                        label: short_lbl.to_string(),
                    },
                });
                cx += cw + 5.0;
            }
            cy + 30.0
        };
        r.hline(PAD_X, WIN_W - PAD_X, rules_top - 2.0, line, 1.0);
        let row_h = 54.0;
        let max_scroll = (ed.rules.len() as f32 * row_h - (bot - rules_top)).max(0.0);
        let scroll_y = ed.scroll_y.clamp(0.0, max_scroll);
        if let Some(em) = &mut self.editor {
            em.scroll_y = scroll_y;
        }

        r.rt.PushAxisAlignedClip(
            &D2D_RECT_F {
                left: 0.0,
                top: rules_top,
                right: WIN_W,
                bottom: bot,
            },
            D2D1_ANTIALIAS_MODE_PER_PRIMITIVE,
        );

        for (i, rule) in ed.rules.iter().enumerate() {
            let y = rules_top + i as f32 * row_h - scroll_y;
            if y + row_h < rules_top || y > bot {
                continue;
            }
            r.text(
                &rule.display_label(),
                RectF::new(PAD_X, y + 6.0, WIN_W - 120.0, y + 24.0),
                &r.fmt_small_bold,
                if rule.is_special() { &mc } else { ink },
            );

            let rm_r = RectF::new(WIN_W - 110.0, y + 4.0, WIN_W - 86.0, y + 24.0);
            icon_speaker(
                r,
                (rm_r.l + rm_r.r) * 0.5,
                (rm_r.t + rm_r.b) * 0.5,
                rule.mute,
                if rule.mute { red } else { ink_sec },
            );
            self.hit_zones.push(HitZone {
                rect: rm_r,
                action: HitAction::EditorRuleMute(i),
            });

            let rule_vol_lbl = if rule.mute { "Mute".to_string() } else { format!("{}%", rule.volume) };
            r.text(
                &rule_vol_lbl,
                RectF::new(WIN_W - 84.0, y + 4.0, WIN_W - 44.0, y + 24.0),
                &r.fmt_mono_right,
                if rule.mute { red } else { ink },
            );

            let rd_r = RectF::new(WIN_W - 40.0, y + 4.0, WIN_W - PAD_X, y + 24.0);
            let rd_hov = rd_r.contains(self.hover_x, self.hover_y);
            if rd_hov {
                r.fill_round(rd_r, RAD_CTRL, red_soft);
            }
            icon_trash(r, (rd_r.l + rd_r.r) * 0.5, (rd_r.t + rd_r.b) * 0.5, if rd_hov { red } else { ink_sec });
            self.hit_zones.push(HitZone {
                rect: rd_r,
                action: HitAction::EditorRuleDelete(i),
            });

            let rs_r = RectF::new(PAD_X, y + 26.0, WIN_W - PAD_X, y + 44.0);
            draw_fader(
                r,
                rs_r,
                rule.volume as f32 / 100.0,
                0.0,
                rule.mute,
                if rule.is_special() { &mc } else { cap_soft },
                ink,
                well,
                tick,
                red,
                green,
                amber,
                false,
            );
            self.hit_zones.push(HitZone {
                rect: rs_r,
                action: HitAction::EditorRuleSlider(i),
            });

            if i + 1 < ed.rules.len() {
                r.hline(PAD_X, WIN_W - PAD_X, y + row_h, line, 1.0);
            }
        }

        r.rt.PopAxisAlignedClip();
    }

}
