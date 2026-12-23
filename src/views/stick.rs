use crate::app::{circularity_error_pct, UltimateApp};
use crate::model::*;
use crate::protocol::{
    FEAT_INVERT_LS_X, FEAT_INVERT_LS_Y, FEAT_INVERT_RS_X, FEAT_INVERT_RS_Y, FEAT_SWAP_LS_DPAD,
    FEAT_SWAP_STICKS,
};
use crate::views::{micro_header, slider_bar, toggle_row};
use gpui_kit::*;

/// Applies radial inner deadzone (`start` 0..128) and outer range (`end` 0..128) to normalized stick coords.
pub fn apply_stick_deadzone(norm_x: f32, norm_y: f32, start: u8, end: u8) -> (f32, f32) {
    let r = norm_x.hypot(norm_y);
    let inner = (start as f32 / 128.0).clamp(0.0, 0.95);
    let outer = (end as f32 / 128.0).clamp(inner + 0.05, 1.0);
    if r <= inner || r < 1e-6 {
        return (0.0, 0.0);
    }
    let scaled_r = ((r - inner) / (outer - inner)).clamp(0.0, 1.0);
    let factor = scaled_r / r;
    ((norm_x * factor).clamp(-1.0, 1.0), (norm_y * factor).clamp(-1.0, 1.0))
}

fn stick_radar(
    label: &'static str,
    start: u8,
    end: u8,
    raw_x: u8,
    raw_y: u8,
    trail: Vec<(f32, f32)>,
    circ_err: Option<f32>,
) -> impl IntoElement {
    let outer_size = 172.0f32;
    let end_px = outer_size * (end as f32 / 128.0).clamp(0.15, 1.0);
    let dead_px = outer_size * (start as f32 / 128.0).clamp(0.0, 0.8);
    let norm_x = ((raw_x as f32 - 128.0) / 128.0).clamp(-1.0, 1.0);
    let norm_y = ((raw_y as f32 - 128.0) / 128.0).clamp(-1.0, 1.0);
    let (eff_x, eff_y) = apply_stick_deadzone(norm_x, norm_y, start, end);
    let drift_pct = ((norm_x * norm_x + norm_y * norm_y).sqrt() * 100.0).min(100.0);
    let dot_size = 10.0f32;
    let cx = outer_size / 2.0;
    let cy = outer_size / 2.0;
    let dot_x = cx + norm_x * (cx - 8.0);
    let dot_y = cy + norm_y * (cy - 8.0);
    let eff_dot_x = cx + eff_x * (cx - 8.0);
    let eff_dot_y = cy + eff_y * (cy - 8.0);
    let circ_text = circ_err
        .map(|e| format!("ERR {e:.1}%"))
        .unwrap_or_else(|| "ERR —".to_string());

    div()
        .flex()
        .flex_col()
        .items_center()
        .gap(px(10.0))
        .w_full()
        .child(
            div()
                .w_full()
                .flex()
                .flex_row()
                .justify_between()
                .items_center()
                .pb(px(6.0))
                .border_b_1()
                .border_color(border_subtle())
                .child(micro_header(label))
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .gap(px(8.0))
                        .text_size(px(10.0))
                        .font_family(mono_font())
                        .child(
                            div()
                                .text_color(if circ_err.map(|e| e > 10.0).unwrap_or(false) {
                                    accent_amber()
                                } else {
                                    text_secondary()
                                })
                                .child(circ_text),
                        )
                        .child(
                            div()
                                .text_color(if drift_pct > 5.0 {
                                    accent_amber()
                                } else {
                                    accent_blue()
                                })
                                .child(format!("DRIFT {:.1}%", drift_pct)),
                        ),
                ),
        )
        .child(
            div()
                .w(px(outer_size))
                .h(px(outer_size))
                .rounded_full()
                .bg(bg_main())
                .border_1()
                .border_color(border_controller())
                .relative()
                .flex()
                .items_center()
                .justify_center()
                // 50% reference ring
                .child(
                    div()
                        .absolute()
                        .w(px(outer_size * 0.5))
                        .h(px(outer_size * 0.5))
                        .rounded_full()
                        .border_1()
                        .border_color(border_subtle()),
                )
                // Crosshair hairlines
                .child(
                    div()
                        .absolute()
                        .w_full()
                        .h(px(1.0))
                        .bg(border_subtle()),
                )
                .child(
                    div()
                        .absolute()
                        .h_full()
                        .w(px(1.0))
                        .bg(border_subtle()),
                )
                // Active outer range ring
                .child(
                    div()
                        .w(px(end_px))
                        .h(px(end_px))
                        .rounded_full()
                        .bg(accent_blue_dim())
                        .border_1()
                        .border_color(accent_blue())
                        .flex()
                        .items_center()
                        .justify_center()
                        // Inner deadzone circle
                        .child(
                            div()
                                .w(px(dead_px.max(10.0)))
                                .h(px(dead_px.max(10.0)))
                                .rounded_full()
                                .bg(bg_main())
                                .border_1()
                                .border_color(border_controller_bright()),
                        ),
                )
                // Live crosshair lines tracking cursor
                .child(
                    div()
                        .absolute()
                        .left(px(0.0))
                        .top(px(dot_y))
                        .w_full()
                        .h(px(1.0))
                        .bg(rgba(0x5ac8fa44)),
                )
                .child(
                    div()
                        .absolute()
                        .left(px(dot_x))
                        .top(px(0.0))
                        .h_full()
                        .w(px(1.0))
                        .bg(rgba(0x5ac8fa44)),
                )
                // Circularity trail canvas overlay
                .child(
                    canvas(
                        move |_bounds, _, _| (),
                        move |bounds, (), window, _| {
                            if trail.len() < 2 {
                                return;
                            }
                            let ox = f32::from(bounds.origin.x);
                            let oy = f32::from(bounds.origin.y);
                            let r = (outer_size / 2.0) - 8.0;
                            let mut pb = PathBuilder::stroke(px(1.5));
                            for (i, &(tx, ty)) in trail.iter().enumerate() {
                                let px_x = ox + cx + tx.clamp(-1.0, 1.0) * r;
                                let px_y = oy + cy + ty.clamp(-1.0, 1.0) * r;
                                if i == 0 {
                                    pb.move_to(point(px(px_x), px(px_y)));
                                } else {
                                    pb.line_to(point(px(px_x), px(px_y)));
                                }
                            }
                            if let Ok(path) = pb.build() {
                                window.paint_path(path, rgba(0xf2d675aa));
                            }
                        },
                    )
                    .absolute()
                    .size_full(),
                )
                // Effective post-deadzone output dot (amber ring)
                .child(
                    div()
                        .absolute()
                        .left(px(eff_dot_x - 6.0))
                        .top(px(eff_dot_y - 6.0))
                        .w(px(12.0))
                        .h(px(12.0))
                        .rounded_full()
                        .bg(rgba(0xf2d67544))
                        .border_2()
                        .border_color(accent_amber()),
                )
                // Live raw cursor position dot
                .child(
                    div()
                        .absolute()
                        .left(px(dot_x - dot_size / 2.0))
                        .top(px(dot_y - dot_size / 2.0))
                        .w(px(dot_size))
                        .h(px(dot_size))
                        .rounded_full()
                        .bg(accent_blue())
                        .border_1()
                        .border_color(bg_main()),
                ),
        )
        // Monospace telemetry readout row (raw + post-deadzone effective output)
        .child(
            div()
                .w_full()
                .px(px(10.0))
                .py(px(6.0))
                .rounded(px(2.0))
                .bg(bg_control())
                .border_1()
                .border_color(border_subtle())
                .flex()
                .flex_col()
                .gap(px(2.0))
                .text_size(px(10.0))
                .font_family(mono_font())
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .justify_between()
                        .child(
                            div()
                                .text_color(accent_blue())
                                .child(format!("RAW  X {:+.2} ({raw_x:3})", norm_x)),
                        )
                        .child(
                            div()
                                .text_color(accent_blue())
                                .child(format!("Y {:+.2} ({raw_y:3})", norm_y)),
                        ),
                )
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .justify_between()
                        .child(
                            div()
                                .text_color(accent_amber())
                                .child(format!("OUT  X {:+.2}", eff_x)),
                        )
                        .child(
                            div()
                                .text_color(accent_amber())
                                .child(format!("Y {:+.2}", eff_y)),
                        ),
                ),
        )
}

pub fn render(app: &UltimateApp, cx: &mut Context<UltimateApp>) -> impl IntoElement {
    let slot = app.current_slot();
    let ls_start = slot.ls_start;
    let ls_end = slot.ls_end;
    let rs_start = slot.rs_start;
    let rs_end = slot.rs_end;
    let inv_lx = slot.has_feature(FEAT_INVERT_LS_X);
    let inv_ly = slot.has_feature(FEAT_INVERT_LS_Y);
    let inv_rx = slot.has_feature(FEAT_INVERT_RS_X);
    let inv_ry = slot.has_feature(FEAT_INVERT_RS_Y);
    let swap_sticks = slot.has_feature(FEAT_SWAP_STICKS);
    let swap_dpad = slot.has_feature(FEAT_SWAP_LS_DPAD);
    let live = app.live_state.clone().unwrap_or_default();
    let ls_trail: Vec<(f32, f32)> = app.ls_trail.iter().copied().collect();
    let rs_trail: Vec<(f32, f32)> = app.rs_trail.iter().copied().collect();
    let ls_circ = circularity_error_pct(&app.ls_outer_samples);
    let rs_circ = circularity_error_pct(&app.rs_outer_samples);

    div()
        .flex()
        .flex_col()
        .gap(px(12.0))
        .w_full()
        .max_w(px(960.0))
        .mx_auto()
        // Quick Presets & Circularity Reset Bar
        .child(
            div()
                .px(px(12.0))
                .py(px(8.0))
                .rounded(px(4.0))
                .bg(bg_card())
                .border_1()
                .border_color(border_subtle())
                .flex()
                .flex_row()
                .justify_between()
                .items_center()
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap(px(6.0))
                        .child(micro_header("DEAD ZONE PRESETS:"))
                        .children(
                            [
                                ("DEFAULT (0/128)", 0u8, 128u8),
                                ("FPS TIGHT (4/118)", 4, 118),
                                ("ANTI-DRIFT (10/128)", 10, 128),
                            ]
                            .into_iter()
                            .enumerate()
                            .map(|(i, (lbl, st, en))| {
                                div()
                                    .id(("stick-preset", i))
                                    .h(px(22.0))
                                    .px(px(8.0))
                                    .rounded(px(2.0))
                                    .bg(bg_control())
                                    .border_1()
                                    .border_color(border_keycap())
                                    .cursor_pointer()
                                    .hover(|s| s.border_color(accent_blue()))
                                    .flex()
                                    .items_center()
                                    .text_size(px(10.0))
                                    .font_family(mono_font())
                                    .text_color(text_secondary())
                                    .child(lbl)
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        let s = this.current_slot_mut();
                                        s.ls_start = st;
                                        s.ls_end = en;
                                        s.rs_start = st;
                                        s.rs_end = en;
                                        this.mark_dirty(cx);
                                    }))
                            }),
                        ),
                )
                .child(
                    div()
                        .id("stick-reset-trail")
                        .h(px(22.0))
                        .px(px(9.0))
                        .rounded(px(2.0))
                        .bg(bg_control())
                        .border_1()
                        .border_color(border_keycap())
                        .cursor_pointer()
                        .hover(|s| s.border_color(accent_blue()).text_color(text_primary()))
                        .flex()
                        .items_center()
                        .text_size(px(10.0))
                        .font_family(mono_font())
                        .text_color(accent_blue())
                        .child("RESET CIRCULARITY TRAIL")
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.reset_stick_trails(cx);
                        })),
                ),
        )
        .child(
            div()
                .flex()
                .flex_row()
                .gap(px(12.0))
                // Left TMR stick bento card
                .child(
                    div()
                        .flex_1()
                        .p(px(14.0))
                        .rounded(px(4.0))
                        .bg(bg_card())
                        .border_1()
                        .border_color(border_subtle())
                        .flex()
                        .flex_col()
                        .items_center()
                        .gap(px(12.0))
                        .child(stick_radar(
                            "LEFT TMR STICK",
                            ls_start,
                            ls_end,
                            live.lx,
                            live.ly,
                            ls_trail,
                            ls_circ,
                        ))
                        .child(slider_bar(
                            "ls-dead",
                            "Inner Dead Zone",
                            ls_start as u32,
                            0,
                            64,
                            format!("{ls_start}"),
                            {
                                let view = cx.entity().clone();
                                move |_, cx| {
                                    view.update(cx, |this, cx| {
                                        let s = this.current_slot_mut();
                                        s.ls_start = s.ls_start.saturating_sub(2);
                                        this.mark_dirty(cx);
                                    });
                                }
                            },
                            {
                                let view = cx.entity().clone();
                                move |_, cx| {
                                    view.update(cx, |this, cx| {
                                        let s = this.current_slot_mut();
                                        s.ls_start =
                                            (s.ls_start + 2).min(s.ls_end.saturating_sub(2)).min(64);
                                        this.mark_dirty(cx);
                                    });
                                }
                            },
                        ))
                        .child(slider_bar(
                            "ls-outer",
                            "Outer Range",
                            ls_end as u32,
                            64,
                            128,
                            format!("{ls_end}"),
                            {
                                let view = cx.entity().clone();
                                move |_, cx| {
                                    view.update(cx, |this, cx| {
                                        let s = this.current_slot_mut();
                                        s.ls_end = s.ls_end.saturating_sub(2).max(s.ls_start + 2).max(64);
                                        this.mark_dirty(cx);
                                    });
                                }
                            },
                            {
                                let view = cx.entity().clone();
                                move |_, cx| {
                                    view.update(cx, |this, cx| {
                                        let s = this.current_slot_mut();
                                        s.ls_end = (s.ls_end + 2).min(128);
                                        this.mark_dirty(cx);
                                    });
                                }
                            },
                        )),
                )
                // Right TMR stick bento card
                .child(
                    div()
                        .flex_1()
                        .p(px(14.0))
                        .rounded(px(4.0))
                        .bg(bg_card())
                        .border_1()
                        .border_color(border_subtle())
                        .flex()
                        .flex_col()
                        .items_center()
                        .gap(px(12.0))
                        .child(stick_radar(
                            "RIGHT TMR STICK",
                            rs_start,
                            rs_end,
                            live.rx,
                            live.ry,
                            rs_trail,
                            rs_circ,
                        ))
                        .child(slider_bar(
                            "rs-dead",
                            "Inner Dead Zone",
                            rs_start as u32,
                            0,
                            64,
                            format!("{rs_start}"),
                            {
                                let view = cx.entity().clone();
                                move |_, cx| {
                                    view.update(cx, |this, cx| {
                                        let s = this.current_slot_mut();
                                        s.rs_start = s.rs_start.saturating_sub(2);
                                        this.mark_dirty(cx);
                                    });
                                }
                            },
                            {
                                let view = cx.entity().clone();
                                move |_, cx| {
                                    view.update(cx, |this, cx| {
                                        let s = this.current_slot_mut();
                                        s.rs_start =
                                            (s.rs_start + 2).min(s.rs_end.saturating_sub(2)).min(64);
                                        this.mark_dirty(cx);
                                    });
                                }
                            },
                        ))
                        .child(slider_bar(
                            "rs-outer",
                            "Outer Range",
                            rs_end as u32,
                            64,
                            128,
                            format!("{rs_end}"),
                            {
                                let view = cx.entity().clone();
                                move |_, cx| {
                                    view.update(cx, |this, cx| {
                                        let s = this.current_slot_mut();
                                        s.rs_end = s.rs_end.saturating_sub(2).max(s.rs_start + 2).max(64);
                                        this.mark_dirty(cx);
                                    });
                                }
                            },
                            {
                                let view = cx.entity().clone();
                                move |_, cx| {
                                    view.update(cx, |this, cx| {
                                        let s = this.current_slot_mut();
                                        s.rs_end = (s.rs_end + 2).min(128);
                                        this.mark_dirty(cx);
                                    });
                                }
                            },
                        )),
                ),
        )
        // Axis options bento card
        .child(
            div()
                .p(px(14.0))
                .rounded(px(4.0))
                .bg(bg_card())
                .border_1()
                .border_color(border_subtle())
                .flex()
                .flex_col()
                .gap(px(10.0))
                .child(
                    div()
                        .pb(px(6.0))
                        .border_b_1()
                        .border_color(border_subtle())
                        .child(micro_header("AXIS INVERSION & ROUTING")),
                )
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .gap(px(24.0))
                        .child(
                            div()
                                .flex_1()
                                .flex()
                                .flex_col()
                                .gap(px(4.0))
                                .child(toggle_row("inv-lx", "Invert Left Stick X", inv_lx, {
                                    let view = cx.entity().clone();
                                    move |_, cx| {
                                        view.update(cx, |this, cx| {
                                            this.current_slot_mut()
                                                .set_feature(FEAT_INVERT_LS_X, !inv_lx);
                                            this.mark_dirty(cx);
                                        });
                                    }
                                }))
                                .child(toggle_row("inv-ly", "Invert Left Stick Y", inv_ly, {
                                    let view = cx.entity().clone();
                                    move |_, cx| {
                                        view.update(cx, |this, cx| {
                                            this.current_slot_mut()
                                                .set_feature(FEAT_INVERT_LS_Y, !inv_ly);
                                            this.mark_dirty(cx);
                                        });
                                    }
                                }))
                                .child(toggle_row(
                                    "swap-sticks",
                                    "Swap Left & Right Sticks",
                                    swap_sticks,
                                    {
                                        let view = cx.entity().clone();
                                        move |_, cx| {
                                            view.update(cx, |this, cx| {
                                                this.current_slot_mut()
                                                    .set_feature(FEAT_SWAP_STICKS, !swap_sticks);
                                                this.mark_dirty(cx);
                                            });
                                        }
                                    },
                                )),
                        )
                        .child(
                            div()
                                .flex_1()
                                .flex()
                                .flex_col()
                                .gap(px(4.0))
                                .child(toggle_row("inv-rx", "Invert Right Stick X", inv_rx, {
                                    let view = cx.entity().clone();
                                    move |_, cx| {
                                        view.update(cx, |this, cx| {
                                            this.current_slot_mut()
                                                .set_feature(FEAT_INVERT_RS_X, !inv_rx);
                                            this.mark_dirty(cx);
                                        });
                                    }
                                }))
                                .child(toggle_row("inv-ry", "Invert Right Stick Y", inv_ry, {
                                    let view = cx.entity().clone();
                                    move |_, cx| {
                                        view.update(cx, |this, cx| {
                                            this.current_slot_mut()
                                                .set_feature(FEAT_INVERT_RS_Y, !inv_ry);
                                            this.mark_dirty(cx);
                                        });
                                    }
                                }))
                                .child(toggle_row(
                                    "swap-dpad",
                                    "Swap Left Stick & D-Pad",
                                    swap_dpad,
                                    {
                                        let view = cx.entity().clone();
                                        move |_, cx| {
                                            view.update(cx, |this, cx| {
                                                this.current_slot_mut()
                                                    .set_feature(FEAT_SWAP_LS_DPAD, !swap_dpad);
                                                this.mark_dirty(cx);
                                            });
                                        }
                                    },
                                )),
                        ),
                ),
        )
}
