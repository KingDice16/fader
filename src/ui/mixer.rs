use super::theme::*;
use super::AppController;
use crate::app_state::{DragTarget, HitAction, HitZone, RectF, TextField};
use crate::audio::AudioSnapshot;
use crate::config::{Config, VolumeGroup, WheelTarget};
use crate::smart::detect_category;
use std::collections::HashSet;
use windows::Win32::Graphics::Direct2D::Common::D2D_RECT_F;
use windows::Win32::Graphics::Direct2D::{ID2D1SolidColorBrush, D2D1_ANTIALIAS_MODE_PER_PRIMITIVE};
impl AppController {
    #[allow(clippy::too_many_arguments)]
    pub(super) unsafe fn render_mixer(
        &mut self,
        cfg: &Config,
        snap: &AudioSnapshot,
        top: f32,
        bot: f32,
        band: &ID2D1SolidColorBrush,
        well: &ID2D1SolidColorBrush,
        hover: &ID2D1SolidColorBrush,
        line: &ID2D1SolidColorBrush,
        tick: &ID2D1SolidColorBrush,
        ink: &ID2D1SolidColorBrush,
        ink_sec: &ID2D1SolidColorBrush,
        ink_dim: &ID2D1SolidColorBrush,
        amber: &ID2D1SolidColorBrush,
        amber_soft: &ID2D1SolidColorBrush,
        red: &ID2D1SolidColorBrush,
        red_soft: &ID2D1SolidColorBrush,
        green: &ID2D1SolidColorBrush,
        cap_soft: &ID2D1SolidColorBrush,
    ) {
        let r = &self.renderer;

        // 1. Master Output Strip (subtle recessed band, zero border box)
        let m_h = 74.0;
        r.fill_rect(RectF::new(1.0, top, WIN_W - 1.0, top + m_h), band);

        let mute_r = RectF::new(PAD_X, top + 16.0, PAD_X + 30.0, top + 46.0);
        if snap.master_muted {
            r.fill_round(mute_r, RAD_CTRL, red_soft);
        } else if mute_r.contains(self.hover_x, self.hover_y) {
            r.fill_round(mute_r, RAD_CTRL, hover);
        }
        icon_speaker(
            r,
            (mute_r.l + mute_r.r) * 0.5,
            (mute_r.t + mute_r.b) * 0.5,
            snap.master_muted,
            if snap.master_muted { red } else { ink },
        );
        self.hit_zones.push(HitZone {
            rect: mute_r,
            action: HitAction::MasterMute,
        });

        r.text(
            "Master Output",
            RectF::new(54.0, top + 6.0, 156.0, top + 28.0),
            &r.fmt_body_bold,
            ink,
        );
        // Compact output device switcher button (click to cycle active Speakers/Headphones)
        let dev_label = if snap.device_name.is_empty() {
            "Default device".to_string()
        } else {
            snap.device_name.clone()
        };
        let dev_r = RectF::new(158.0, top + 8.0, WIN_W - 88.0, top + 27.0);
        if snap.devices.len() > 1 {
            r.fill_round(
                dev_r,
                RAD_CTRL,
                if dev_r.contains(self.hover_x, self.hover_y) { hover } else { well },
            );
            r.stroke_round(dev_r, RAD_CTRL, line, 1.0);
            r.text(
                &dev_label,
                RectF::new(dev_r.l + 8.0, dev_r.t, dev_r.r - 8.0, dev_r.b),
                &r.fmt_mono_center,
                ink_sec,
            );
            self.hit_zones.push(HitZone {
                rect: dev_r,
                action: HitAction::CycleOutputDevice,
            });
        } else {
            r.text(
                &dev_label,
                RectF::new(dev_r.l + 4.0, dev_r.t, dev_r.r - 4.0, dev_r.b),
                &r.fmt_mono,
                ink_dim,
            );
        }
        let pct_str = if snap.master_muted {
            "Muted".to_string()
        } else {
            format!("{}%", (snap.master_volume * 100.0).round() as u8)
        };
        r.text(
            &pct_str,
            RectF::new(WIN_W - 96.0, top + 6.0, WIN_W - PAD_X, top + 30.0),
            &r.fmt_hero_num,
            if snap.master_muted { red } else { ink },
        );

        let slider_r = RectF::new(54.0, top + 34.0, WIN_W - PAD_X, top + 58.0);
        draw_fader(
            r,
            slider_r,
            snap.master_volume,
            snap.master_peak,
            snap.master_muted,
            amber,
            ink,
            well,
            tick,
            red,
            green,
            amber,
            true,
        );
        self.hit_zones.push(HitZone {
            rect: slider_r,
            action: HitAction::MasterSlider,
        });

        r.hline(0.0, WIN_W, top + m_h, line, 1.0);

        // 2. Hardware Wheel Target Strip (clean inline selector, hairline below)
        let wy = top + m_h;
        let wh = 36.0;
        icon_wheel(r, PAD_X + 7.0, wy + wh * 0.5, ink_sec);
        r.text("Wheel:", RectF::new(PAD_X + 18.0, wy, PAD_X + 64.0, wy + wh), &r.fmt_small, ink_sec);

        let is_master = matches!(cfg.wheel_target, WheelTarget::Master);
        let is_active_t = matches!(cfg.wheel_target, WheelTarget::ActiveApp);

        let wm_r = RectF::new(82.0, wy + 7.0, 140.0, wy + wh - 7.0);
        if is_master {
            r.fill_round(wm_r, RAD_CTRL, amber_soft);
        } else if wm_r.contains(self.hover_x, self.hover_y) {
            r.fill_round(wm_r, RAD_CTRL, hover);
        }
        r.text("Master", wm_r, &r.fmt_small_center, if is_master { amber } else { ink_sec });
        self.hit_zones.push(HitZone {
            rect: wm_r,
            action: HitAction::SetWheelMaster,
        });

        let wa_r = RectF::new(146.0, wy + 7.0, 214.0, wy + wh - 7.0);
        if is_active_t {
            r.fill_round(wa_r, RAD_CTRL, amber_soft);
        } else if wa_r.contains(self.hover_x, self.hover_y) {
            r.fill_round(wa_r, RAD_CTRL, hover);
        }
        r.text("Focused", wa_r, &r.fmt_small_center, if is_active_t { amber } else { ink_sec });
        self.hit_zones.push(HitZone {
            rect: wa_r,
            action: HitAction::SetWheelActive,
        });

        if let WheelTarget::App { label, .. } = &cfg.wheel_target {
            let wp_r = RectF::new(222.0, wy + 7.0, WIN_W - PAD_X, wy + wh - 7.0);
            r.fill_round(wp_r, RAD_CTRL, amber_soft);
            r.text(
                &format!("{label}  ×"),
                RectF::new(wp_r.l + 8.0, wp_r.t, wp_r.r - 8.0, wp_r.b),
                &r.fmt_small_center,
                amber,
            );
            self.hit_zones.push(HitZone {
                rect: wp_r,
                action: HitAction::SetWheelMaster,
            });
        }

        r.hline(PAD_X, WIN_W - PAD_X, wy + wh, line, 1.0);

        // 3. Linked Volume Groups + Flat Hairline-Separated App Fader Strips
        let list_top = wy + wh;
        let row_h = 72.0;
        let grouped_keys: HashSet<String> = cfg
            .groups
            .iter()
            .flat_map(|g| g.members.iter().cloned())
            .collect();
        let active_groups: Vec<&VolumeGroup> = cfg
            .groups
            .iter()
            .filter(|g| g.members.iter().any(|m| snap.apps.iter().any(|a| &a.key == m)))
            .collect();
        let ungrouped_apps: Vec<_> = snap
            .apps
            .iter()
            .filter(|a| !grouped_keys.contains(&a.key))
            .collect();

        let total_rows = active_groups.len() + ungrouped_apps.len();
        let total_h = total_rows as f32 * row_h;
        let max_scroll = (total_h - (bot - list_top)).max(0.0);
        self.scroll_mixer = self.scroll_mixer.clamp(0.0, max_scroll);
        let dragging_row_key = match &self.dragging {
            DragTarget::AppRow { key } => Some(key.clone()),
            _ => None,
        };

        r.rt.PushAxisAlignedClip(
            &D2D_RECT_F {
                left: 0.0,
                top: list_top,
                right: WIN_W,
                bottom: bot,
            },
            D2D1_ANTIALIAS_MODE_PER_PRIMITIVE,
        );

        if total_rows == 0 {
            r.text(
                "No audio sessions yet. Play audio in Spotify, Discord, or a game.",
                RectF::new(24.0, list_top + 48.0, WIN_W - 24.0, list_top + 88.0),
                &r.fmt_small_center,
                ink_sec,
            );
        }

        let mut row_idx = 0usize;

        // Render linked Volume Group sliders first
        for group in &active_groups {
            let y = list_top + row_idx as f32 * row_h - self.scroll_mixer;
            row_idx += 1;
            if y + row_h < list_top || y > bot {
                continue;
            }
            let row_rect = RectF::new(PAD_X - 4.0, y + 2.0, WIN_W - PAD_X + 4.0, y + row_h - 2.0);
            let is_drop_hov = dragging_row_key.is_some() && row_rect.contains(self.hover_x, self.hover_y);
            if is_drop_hov {
                r.fill_round(row_rect, RAD_CTRL, amber_soft);
                r.stroke_round(row_rect, RAD_CTRL, amber, 1.2);
            }
            self.drop_targets.push((row_rect, format!("group:{}", group.id)));

            // Average volume / peak across active members
            let mut sum_v = 0.0f32;
            let mut max_p = 0.0f32;
            let mut count = 0usize;
            let mut all_muted = true;
            for m in &group.members {
                if let Some(a) = snap.apps.iter().find(|a| &a.key == m) {
                    sum_v += a.volume;
                    max_p = max_p.max(a.peak);
                    all_muted &= a.muted;
                    count += 1;
                }
            }
            let avg_vol = if count > 0 { sum_v / count as f32 } else { 0.0 };

            icon_wheel(r, PAD_X + 12.0, y + 24.0, amber);
            let is_renaming = self.renaming_group_id.as_deref() == Some(group.id.as_str())
                && self.focused_field == TextField::GroupName;
            let name_txt = if is_renaming {
                format!("{}|", self.group_name_input)
            } else {
                group.name.clone()
            };
            let name_r = RectF::new(50.0, y + 7.0, WIN_W - 172.0, y + 26.0);
            if is_renaming {
                r.fill_round(name_r, 4.0, well);
                r.stroke_round(name_r, 4.0, amber, 1.0);
            }
            r.text(
                &name_txt,
                RectF::new(name_r.l + if is_renaming { 4.0 } else { 0.0 }, name_r.t, name_r.r, name_r.b),
                &r.fmt_body_bold,
                ink,
            );
            r.text(
                if is_drop_hov { "Drop to add to group" } else { "Linked group" },
                RectF::new(50.0, y + 22.0, WIN_W - 172.0, y + 36.0),
                &r.fmt_mono,
                amber,
            );

            let can_hit = y + 8.0 >= list_top - 8.0 && y + 32.0 <= bot + 8.0;
            // Save group member levels into active mode (+)
            let save_r = RectF::new(WIN_W - 168.0, y + 8.0, WIN_W - 144.0, y + 30.0);
            if save_r.contains(self.hover_x, self.hover_y) {
                r.fill_round(save_r, RAD_CTRL, hover);
            }
            icon_plus(r, (save_r.l + save_r.r) * 0.5, (save_r.t + save_r.b) * 0.5, 4.0, ink_dim);
            if can_hit {
                self.hit_zones.push(HitZone {
                    rect: save_r,
                    action: HitAction::SaveGroupToMode(group.id.clone()),
                });
            }

            // Rename group (pencil)
            let ren_r = RectF::new(WIN_W - 142.0, y + 8.0, WIN_W - 118.0, y + 30.0);
            if ren_r.contains(self.hover_x, self.hover_y) || is_renaming {
                r.fill_round(ren_r, RAD_CTRL, if is_renaming { amber_soft } else { hover });
            }
            icon_pencil(r, (ren_r.l + ren_r.r) * 0.5, (ren_r.t + ren_r.b) * 0.5, if is_renaming { amber } else { ink_dim });
            if can_hit {
                self.hit_zones.push(HitZone {
                    rect: ren_r,
                    action: HitAction::StartRenameGroup(group.id.clone()),
                });
            }

            let ug_r = RectF::new(WIN_W - 116.0, y + 8.0, WIN_W - 90.0, y + 30.0);
            if ug_r.contains(self.hover_x, self.hover_y) {
                r.fill_round(ug_r, RAD_CTRL, red_soft);
            }
            icon_close(r, (ug_r.l + ug_r.r) * 0.5, (ug_r.t + ug_r.b) * 0.5, 4.0, ink_sec);
            if can_hit {
                self.hit_zones.push(HitZone {
                    rect: ug_r,
                    action: HitAction::Ungroup(group.id.clone()),
                });
            }

            let gm_r = RectF::new(WIN_W - 86.0, y + 8.0, WIN_W - 60.0, y + 30.0);
            if all_muted {
                r.fill_round(gm_r, RAD_CTRL, red_soft);
            }
            icon_speaker(
                r,
                (gm_r.l + gm_r.r) * 0.5,
                (gm_r.t + gm_r.b) * 0.5,
                all_muted,
                if all_muted { red } else { ink_sec },
            );
            if can_hit {
                self.hit_zones.push(HitZone {
                    rect: gm_r,
                    action: HitAction::GroupMute(group.id.clone()),
                });
            }

            let vol_lbl = if all_muted {
                "Mute".to_string()
            } else {
                format!("{}%", (avg_vol * 100.0).round() as u8)
            };
            r.text(
                &vol_lbl,
                RectF::new(WIN_W - 58.0, y + 8.0, WIN_W - PAD_X, y + 30.0),
                &r.fmt_mono_right,
                if all_muted { red } else { ink },
            );

            let s_r = RectF::new(50.0, y + 38.0, WIN_W - PAD_X, y + 62.0);
            draw_fader(r, s_r, avg_vol, max_p, all_muted, amber, ink, well, tick, red, green, amber, true);
            if y + 36.0 >= list_top - 8.0 && y + 62.0 <= bot + 8.0 {
                self.hit_zones.push(HitZone {
                    rect: s_r,
                    action: HitAction::GroupSlider(group.id.clone()),
                });
            }

            if row_idx < total_rows {
                r.hline(50.0, WIN_W - PAD_X, y + row_h, line, 1.0);
            }
        }

        // Render ungrouped apps with drag-to-group handle and clickable category label
        for app in &ungrouped_apps {
            let y = list_top + row_idx as f32 * row_h - self.scroll_mixer;
            row_idx += 1;
            if y + row_h < list_top || y > bot {
                continue;
            }
            let is_bound = cfg.wheel_target.is_app(&app.exe_name);
            let is_sys = app.key == "__system__";
            let row_rect = RectF::new(PAD_X - 4.0, y + 2.0, WIN_W - PAD_X + 4.0, y + row_h - 2.0);
            let is_drop_target = !is_sys
                && dragging_row_key
                    .as_deref()
                    .map(|k| k != app.key)
                    .unwrap_or(false)
                && row_rect.contains(self.hover_x, self.hover_y);
            if is_drop_target {
                r.fill_round(row_rect, RAD_CTRL, amber_soft);
                r.stroke_round(row_rect, RAD_CTRL, amber, 1.2);
            }
            if !is_sys {
                self.drop_targets.push((row_rect, format!("app:{}", app.key)));
            }

            let can_hit = y + 8.0 >= list_top - 8.0 && y + 32.0 <= bot + 8.0;

            // Drag handle (⋮⋮) on left for non-system apps
            if !is_sys {
                let grip_r = RectF::new(4.0, y + 12.0, 20.0, y + 38.0);
                icon_grip(r, 12.0, y + 25.0, if grip_r.contains(self.hover_x, self.hover_y) { ink } else { ink_dim });
                if can_hit {
                    self.hit_zones.push(HitZone {
                        rect: grip_r,
                        action: HitAction::AppDragHandle(app.key.clone()),
                    });
                }
            }

            // Native icon (or clean vector bell for System Sounds)
            let icon_cx = 32.0;
            let icon_cy = y + 25.0;
            if app.icon_raw != 0 {
                if icon_cy - 8.0 >= list_top && icon_cy + 8.0 <= bot {
                    self.icon_cmds.push(IconDrawCmd {
                        hicon: app.icon_raw,
                        x: (icon_cx - 8.0) as i32,
                        y: (icon_cy - 8.0) as i32,
                        size: 16,
                    });
                }
            } else {
                icon_system_bell(r, icon_cx, icon_cy, ink_sec);
            }

            let title_x = 50.0;
            let name_max_r = if is_sys { WIN_W - 104.0 } else { WIN_W - 156.0 };
            r.text(
                &app.display_name,
                RectF::new(title_x, y + 7.0, name_max_r, y + 26.0),
                &r.fmt_body_bold,
                ink,
            );
            if is_drop_target {
                r.text("Drop to link sliders", RectF::new(title_x, y + 22.0, name_max_r, y + 36.0), &r.fmt_mono, amber);
            } else if !is_sys {
                let cat = detect_category(&app.exe_name, &app.exe_path, &cfg.categories);
                let meta = if app.is_foreground {
                    format!("{} · Active", cat.label())
                } else {
                    cat.label().to_string()
                };
                let mw = (meta.len() as f32 * 6.4 + 6.0).min(name_max_r - title_x);
                let mr = RectF::new(title_x, y + 22.0, title_x + mw, y + 36.0);
                r.text(
                    &meta,
                    mr,
                    &r.fmt_mono,
                    if app.is_foreground { amber } else { ink_dim },
                );
                if can_hit {
                    self.hit_zones.push(HitZone {
                        rect: mr,
                        action: HitAction::CycleAppCategory {
                            exe: app.exe_name.clone(),
                            path: app.exe_path.clone(),
                        },
                    });
                }
            }

            if !is_sys {
                let add_r = RectF::new(WIN_W - 144.0, y + 8.0, WIN_W - 120.0, y + 30.0);
                if add_r.contains(self.hover_x, self.hover_y) {
                    r.fill_round(add_r, RAD_CTRL, hover);
                }
                icon_plus(r, (add_r.l + add_r.r) * 0.5, (add_r.t + add_r.b) * 0.5, 4.0, ink_dim);
                if can_hit {
                    self.hit_zones.push(HitZone {
                        rect: add_r,
                        action: HitAction::QuickAddToMode {
                            exe: app.exe_name.clone(),
                            label: app.display_name.clone(),
                            vol: (app.volume * 100.0).round() as u8,
                            mute: app.muted,
                        },
                    });
                }

                let whl_r = RectF::new(WIN_W - 116.0, y + 8.0, WIN_W - 90.0, y + 30.0);
                if is_bound {
                    r.fill_round(whl_r, RAD_CTRL, amber_soft);
                } else if whl_r.contains(self.hover_x, self.hover_y) {
                    r.fill_round(whl_r, RAD_CTRL, hover);
                }
                icon_wheel(
                    r,
                    (whl_r.l + whl_r.r) * 0.5,
                    (whl_r.t + whl_r.b) * 0.5,
                    if is_bound { amber } else { ink_dim },
                );
                if can_hit {
                    self.hit_zones.push(HitZone {
                        rect: whl_r,
                        action: HitAction::ToggleWheelApp {
                            exe: app.exe_name.clone(),
                            label: app.display_name.clone(),
                        },
                    });
                }
            }

            let m_r = RectF::new(WIN_W - 86.0, y + 8.0, WIN_W - 60.0, y + 30.0);
            if app.muted {
                r.fill_round(m_r, RAD_CTRL, red_soft);
            } else if m_r.contains(self.hover_x, self.hover_y) {
                r.fill_round(m_r, RAD_CTRL, hover);
            }
            icon_speaker(
                r,
                (m_r.l + m_r.r) * 0.5,
                (m_r.t + m_r.b) * 0.5,
                app.muted,
                if app.muted { red } else { ink_sec },
            );
            if can_hit {
                self.hit_zones.push(HitZone {
                    rect: m_r,
                    action: HitAction::AppMute(app.key.clone()),
                });
            }

            let vol_lbl = if app.muted {
                "Mute".to_string()
            } else {
                format!("{}%", (app.volume * 100.0).round() as u8)
            };
            r.text(
                &vol_lbl,
                RectF::new(WIN_W - 58.0, y + 8.0, WIN_W - PAD_X, y + 30.0),
                &r.fmt_mono_right,
                if app.muted { red } else { ink },
            );

            let s_r = RectF::new(50.0, y + 38.0, WIN_W - PAD_X, y + 62.0);
            let fader_accent = if is_bound || app.is_foreground { amber } else { cap_soft };
            draw_fader(
                r,
                s_r,
                app.volume,
                app.peak,
                app.muted,
                fader_accent,
                ink,
                well,
                tick,
                red,
                green,
                amber,
                true,
            );
            if y + 36.0 >= list_top - 8.0 && y + 62.0 <= bot + 8.0 {
                self.hit_zones.push(HitZone {
                    rect: s_r,
                    action: HitAction::AppSlider(app.key.clone()),
                });
            }

            if row_idx < total_rows {
                r.hline(50.0, WIN_W - PAD_X, y + row_h, line, 1.0);
            }
        }

        r.rt.PopAxisAlignedClip();
    }

}
