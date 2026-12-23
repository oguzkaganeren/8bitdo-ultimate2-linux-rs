use crate::app::UltimateApp;
use crate::model::*;
use crate::views::{micro_header, slider_bar};
use gpui_kit::*;

fn sparkline_panel(
    title: &'static str,
    scale_label: &'static str,
    samples: Vec<[f32; 3]>,
    max_abs: f32,
) -> impl IntoElement {
    let latest = samples.last().copied().unwrap_or([0.0, 0.0, 0.0]);

    div()
        .flex_1()
        .p(px(12.0))
        .rounded(px(4.0))
        .bg(bg_card())
        .border_1()
        .border_color(border_subtle())
        .flex()
        .flex_col()
        .gap(px(8.0))
        .child(
            div()
                .flex()
                .flex_row()
                .justify_between()
                .items_center()
                .child(micro_header(title))
                .child(
                    div()
                        .text_size(px(10.0))
                        .font_family(mono_font())
                        .text_color(text_muted())
                        .child(scale_label),
                ),
        )
        .child(
            div()
                .w_full()
                .h(px(74.0))
                .rounded(px(2.0))
                .bg(bg_main())
                .border_1()
                .border_color(border_subtle())
                .relative()
                .child(
                    canvas(
                        move |_bounds, _, _| (),
                        move |bounds, (), window, _| {
                            let ox = f32::from(bounds.origin.x);
                            let oy = f32::from(bounds.origin.y);
                            let w = f32::from(bounds.size.width).max(1.0);
                            let h = f32::from(bounds.size.height).max(1.0);
                            let mid_y = oy + h * 0.5;

                            // Zero datum line
                            let mut zero = PathBuilder::stroke(px(1.0));
                            zero.move_to(point(px(ox), px(mid_y)));
                            zero.line_to(point(px(ox + w), px(mid_y)));
                            if let Ok(p) = zero.build() {
                                window.paint_path(p, border_subtle());
                            }

                            let colors = [accent_blue(), accent_amber(), text_secondary()];
                            let n = samples.len().max(2);
                            for axis in 0..3 {
                                let mut pb = PathBuilder::stroke(px(1.25));
                                for (i, sample) in samples.iter().enumerate() {
                                    let x = ox + (i as f32 / (n - 1) as f32) * w;
                                    let norm = (sample[axis] / max_abs).clamp(-1.0, 1.0);
                                    let y = mid_y - norm * (h * 0.42);
                                    if i == 0 {
                                        pb.move_to(point(px(x), px(y)));
                                    } else {
                                        pb.line_to(point(px(x), px(y)));
                                    }
                                }
                                if let Ok(p) = pb.build() {
                                    window.paint_path(p, colors[axis]);
                                }
                            }
                        },
                    )
                    .size_full(),
                ),
        )
        .child(
            div()
                .flex()
                .flex_row()
                .justify_between()
                .text_size(px(10.0))
                .font_family(mono_font())
                .child(
                    div()
                        .text_color(accent_blue())
                        .child(format!("X {:+.1}", latest[0])),
                )
                .child(
                    div()
                        .text_color(accent_amber())
                        .child(format!("Y {:+.1}", latest[1])),
                )
                .child(
                    div()
                        .text_color(text_secondary())
                        .child(format!("Z {:+.1}", latest[2])),
                ),
        )
}

fn tilt_horizon_panel(latest_accel: [f32; 3]) -> impl IntoElement {
    let ax = latest_accel[0];
    let ay = latest_accel[1];
    let az = latest_accel[2];
    let roll_rad = ax.atan2(az.hypot(ay).max(0.001));
    let pitch_rad = ay.atan2(az.hypot(ax).max(0.001));
    let roll_deg = roll_rad.to_degrees().clamp(-90.0, 90.0);
    let pitch_deg = pitch_rad.to_degrees().clamp(-90.0, 90.0);

    div()
        .w(px(164.0))
        .p(px(12.0))
        .rounded(px(4.0))
        .bg(bg_card())
        .border_1()
        .border_color(border_subtle())
        .flex()
        .flex_col()
        .gap(px(8.0))
        .child(
            div()
                .flex()
                .flex_row()
                .justify_between()
                .items_center()
                .child(micro_header("TILT"))
                .child(
                    div()
                        .text_size(px(10.0))
                        .font_family(mono_font())
                        .text_color(text_muted())
                        .child("2D HORIZON"),
                ),
        )
        .child(
            div()
                .w_full()
                .h(px(74.0))
                .rounded(px(2.0))
                .bg(bg_main())
                .border_1()
                .border_color(border_subtle())
                .relative()
                .child(
                    canvas(
                        move |_bounds, _, _| (),
                        move |bounds, (), window, _| {
                            let ox = f32::from(bounds.origin.x);
                            let oy = f32::from(bounds.origin.y);
                            let w = f32::from(bounds.size.width).max(1.0);
                            let h = f32::from(bounds.size.height).max(1.0);
                            let cx = ox + w * 0.5;
                            let cy = oy + h * 0.5;

                            // Static center reticle
                            let mut ret = PathBuilder::stroke(px(1.0));
                            ret.move_to(point(px(cx - 10.0), px(cy)));
                            ret.line_to(point(px(cx + 10.0), px(cy)));
                            ret.move_to(point(px(cx), px(cy - 6.0)));
                            ret.line_to(point(px(cx), px(cy + 6.0)));
                            if let Ok(p) = ret.build() {
                                window.paint_path(p, border_controller());
                            }

                            // Tilted horizon line
                            let pitch_off = (pitch_deg / 60.0).clamp(-1.0, 1.0) * (h * 0.34);
                            let half_len = w * 0.38;
                            let dx = half_len * roll_rad.cos();
                            let dy = half_len * roll_rad.sin();
                            let mut hor = PathBuilder::stroke(px(2.0));
                            hor.move_to(point(px(cx - dx), px(cy + pitch_off - dy)));
                            hor.line_to(point(px(cx + dx), px(cy + pitch_off + dy)));
                            if let Ok(p) = hor.build() {
                                window.paint_path(p, accent_blue());
                            }
                        },
                    )
                    .size_full(),
                ),
        )
        .child(
            div()
                .flex()
                .flex_row()
                .justify_between()
                .text_size(px(10.0))
                .font_family(mono_font())
                .child(
                    div()
                        .text_color(accent_blue())
                        .child(format!("R {:+.0}°", roll_deg)),
                )
                .child(
                    div()
                        .text_color(accent_amber())
                        .child(format!("P {:+.0}°", pitch_deg)),
                ),
        )
}

pub fn render(app: &UltimateApp, cx: &mut Context<UltimateApp>) -> impl IntoElement {
    let slot = app.current_slot();
    let sens = slot.sixaxis_sensitivity as u32;
    let dead = slot.sixaxis_dead_comp as u32;
    let key = slot.sixaxis_key;
    let mode = slot.sixaxis_trigger_mode;
    let mapping = slot.sixaxis_mapping_type;

    let gyro_samples: Vec<[f32; 3]> = app
        .imu_history
        .iter()
        .map(|s| [s[0], s[1], s[2]])
        .collect();
    let accel_samples: Vec<[f32; 3]> = app
        .imu_history
        .iter()
        .map(|s| [s[3], s[4], s[5]])
        .collect();

    div()
        .flex()
        .flex_col()
        .gap(px(12.0))
        .w_full()
        .max_w(px(960.0))
        .mx_auto()
        // Honest IMU telemetry source banner + optional stick-derived graph preview toggle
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
                        .text_size(px(10.0))
                        .font_family(mono_font())
                        .text_color(if app.imu_live_hardware {
                            accent_blue()
                        } else {
                            text_secondary()
                        })
                        .child(if app.imu_live_hardware {
                            "TELEMETRY SOURCE: LIVE HARDWARE 6-AXIS IMU (DINPUT) — Streaming real gyroscope & accelerometer."
                        } else if app.imu_simulate {
                            "TELEMETRY SOURCE: STICK-DERIVED PREVIEW (SIMULATED) — Onboard gyro settings below write to flash."
                        } else {
                            "TELEMETRY SOURCE: RAW IMU NOT STREAMED OVER XINPUT — Switch to DInput/BT for live IMU or toggle preview."
                        }),
                )
                .child(
                    div()
                        .id("imu-sim-toggle")
                        .h(px(22.0))
                        .px(px(9.0))
                        .rounded(px(2.0))
                        .bg(if app.imu_simulate {
                            accent_amber_dim()
                        } else {
                            bg_control()
                        })
                        .border_1()
                        .border_color(if app.imu_simulate {
                            accent_amber()
                        } else {
                            border_keycap()
                        })
                        .cursor_pointer()
                        .hover(|s| s.border_color(accent_blue()))
                        .flex()
                        .items_center()
                        .text_size(px(10.0))
                        .font_family(mono_font())
                        .text_color(if app.imu_simulate {
                            accent_amber()
                        } else {
                            text_secondary()
                        })
                        .child(if app.imu_simulate {
                            "SIM PREVIEW: ON"
                        } else {
                            "SIM PREVIEW: OFF"
                        })
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.imu_simulate = !this.imu_simulate;
                            cx.notify();
                        })),
                ),
        )
        // Live Dual Sparklines + 2D Tilt Horizon
        .child(
            div()
                .flex()
                .flex_row()
                .gap(px(12.0))
                .child(sparkline_panel("GYROSCOPE (DEG/S)", "+/-250", gyro_samples, 250.0))
                .child(sparkline_panel(
                    "ACCELEROMETER (G)",
                    "+/-2.0G",
                    accel_samples.clone(),
                    2.0,
                ))
                .child(tilt_horizon_panel(
                    accel_samples.last().copied().unwrap_or([0.0, 0.0, 1.0]),
                )),
        )
        // Configuration Bento Row
        .child(
            div()
                .flex()
                .flex_row()
                .gap(px(12.0))
                // Left: Tuning & Modes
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
                        .gap(px(12.0))
                        .child(
                            div()
                                .pb(px(6.0))
                                .border_b_1()
                                .border_color(border_subtle())
                                .child(micro_header("6-AXIS RESPONSE & ROUTING")),
                        )
                        .child(slider_bar(
                            "gyro-sens",
                            "Sensitivity",
                            sens,
                            1,
                            10,
                            format!("{sens}"),
                            {
                                let view = cx.entity().clone();
                                move |_, cx| {
                                    view.update(cx, |this, cx| {
                                        let s = this.current_slot_mut();
                                        s.sixaxis_sensitivity =
                                            s.sixaxis_sensitivity.saturating_sub(1).max(1);
                                        this.mark_dirty(cx);
                                    });
                                }
                            },
                            {
                                let view = cx.entity().clone();
                                move |_, cx| {
                                    view.update(cx, |this, cx| {
                                        let s = this.current_slot_mut();
                                        s.sixaxis_sensitivity =
                                            (s.sixaxis_sensitivity + 1).min(10);
                                        this.mark_dirty(cx);
                                    });
                                }
                            },
                        ))
                        .child(slider_bar(
                            "gyro-dead",
                            "Dead Zone Compensation",
                            dead,
                            0,
                            100,
                            format!("{dead}%"),
                            {
                                let view = cx.entity().clone();
                                move |_, cx| {
                                    view.update(cx, |this, cx| {
                                        let s = this.current_slot_mut();
                                        s.sixaxis_dead_comp =
                                            s.sixaxis_dead_comp.saturating_sub(5);
                                        this.mark_dirty(cx);
                                    });
                                }
                            },
                            {
                                let view = cx.entity().clone();
                                move |_, cx| {
                                    view.update(cx, |this, cx| {
                                        let s = this.current_slot_mut();
                                        s.sixaxis_dead_comp =
                                            (s.sixaxis_dead_comp + 5).min(100);
                                        this.mark_dirty(cx);
                                    });
                                }
                            },
                        ))
                        .child(
                            div()
                                .flex()
                                .flex_row()
                                .gap(px(8.0))
                                .pt(px(4.0))
                                .child(
                                    div()
                                        .id("gyro-trig-mode")
                                        .flex_1()
                                        .px(px(10.0))
                                        .py(px(8.0))
                                        .rounded(px(3.0))
                                        .bg(bg_control())
                                        .border_1()
                                        .border_color(border_subtle())
                                        .cursor_pointer()
                                        .hover(|s| s.border_color(accent_blue()))
                                        .flex()
                                        .flex_row()
                                        .justify_between()
                                        .items_center()
                                        .text_xs()
                                        .child(
                                            div()
                                                .text_color(text_secondary())
                                                .child("Trigger Mode"),
                                        )
                                        .child(
                                            div()
                                                .font_family(mono_font())
                                                .font_weight(FontWeight::SEMIBOLD)
                                                .text_color(accent_blue())
                                                .child(if mode == 0 { "Hold" } else { "Toggle" }),
                                        )
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            let s = this.current_slot_mut();
                                            s.sixaxis_trigger_mode =
                                                if s.sixaxis_trigger_mode == 0 { 1 } else { 0 };
                                            this.mark_dirty(cx);
                                        })),
                                )
                                .child(
                                    div()
                                        .id("gyro-map-type")
                                        .flex_1()
                                        .px(px(10.0))
                                        .py(px(8.0))
                                        .rounded(px(3.0))
                                        .bg(bg_control())
                                        .border_1()
                                        .border_color(border_subtle())
                                        .cursor_pointer()
                                        .hover(|s| s.border_color(accent_blue()))
                                        .flex()
                                        .flex_row()
                                        .justify_between()
                                        .items_center()
                                        .text_xs()
                                        .child(
                                            div()
                                                .text_color(text_secondary())
                                                .child("Target"),
                                        )
                                        .child(
                                            div()
                                                .font_family(mono_font())
                                                .font_weight(FontWeight::SEMIBOLD)
                                                .text_color(accent_blue())
                                                .child(if mapping == 0 {
                                                    "Right Stick"
                                                } else {
                                                    "Left Stick"
                                                }),
                                        )
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            let s = this.current_slot_mut();
                                            s.sixaxis_mapping_type =
                                                if s.sixaxis_mapping_type == 0 { 1 } else { 0 };
                                            this.mark_dirty(cx);
                                        })),
                                ),
                        ),
                )
                // Right: Activation Key keycap matrix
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
                        .gap(px(10.0))
                        .child(
                            div()
                                .pb(px(6.0))
                                .border_b_1()
                                .border_color(border_subtle())
                                .child(micro_header("ACTIVATION KEY")),
                        )
                        .child(
                            div()
                                .flex()
                                .flex_row()
                                .flex_wrap()
                                .gap(px(5.0))
                                .children(GYRO_ACTIVATION_KEYS.iter().enumerate().map(
                                    |(i, &(lbl, code))| {
                                        let active = key == code;
                                        div()
                                            .id(("gyro-key", i))
                                            .h(px(26.0))
                                            .px(px(10.0))
                                            .rounded(px(2.0))
                                            .bg(if active {
                                                accent_blue()
                                            } else {
                                                bg_control()
                                            })
                                            .border_1()
                                            .border_color(if active {
                                                accent_blue()
                                            } else {
                                                border_keycap()
                                            })
                                            .cursor_pointer()
                                            .hover(|s| s.border_color(accent_blue()))
                                            .flex()
                                            .items_center()
                                            .text_size(px(11.0))
                                            .font_family(mono_font())
                                            .font_weight(if active {
                                                FontWeight::BOLD
                                            } else {
                                                FontWeight::NORMAL
                                            })
                                            .text_color(if active {
                                                bg_main()
                                            } else {
                                                text_primary()
                                            })
                                            .child(lbl)
                                            .on_click(cx.listener(move |this, _, _, cx| {
                                                this.current_slot_mut().sixaxis_key = code;
                                                this.mark_dirty(cx);
                                            }))
                                    },
                                )),
                        ),
                ),
        )
}
