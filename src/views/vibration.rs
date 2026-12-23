use crate::app::UltimateApp;
use crate::model::*;
use crate::views::{hud_divider, hud_panel, micro_header, slider_bar, slot_glow_hex};
use gpui_kit::*;

fn motor_gauge(
    pct: u32,
    title: &'static str,
    subtitle: &'static str,
    glow_hex: u32,
) -> impl IntoElement {
    let ring_alpha = if pct == 0 {
        0x18u32
    } else {
        (0x28 + (pct * 0x88) / 100).min(0xB8)
    };
    let outer = 0x5ac8_fa00 | (ring_alpha / 2);
    let inner = 0x5ac8_fa00 | ring_alpha;

    div()
        .w_full()
        .flex()
        .flex_col()
        .items_center()
        .gap(px(10.0))
        .child(
            div()
                .w_full()
                .flex()
                .flex_row()
                .justify_between()
                .items_center()
                .pb(px(6.0))
                .border_b_1()
                .border_color(hud_divider(glow_hex))
                .child(micro_header(title))
                .child(
                    div()
                        .text_size(px(10.0))
                        .font_family(mono_font())
                        .text_color(text_muted())
                        .child(subtitle),
                ),
        )
        .child(
            div()
                .w(px(124.0))
                .h(px(124.0))
                .rounded_full()
                .bg(rgba(outer))
                .border_1()
                .border_color(if pct > 0 { accent_blue() } else { border_subtle() })
                .flex()
                .items_center()
                .justify_center()
                .child(
                    div()
                        .w(px(86.0))
                        .h(px(86.0))
                        .rounded_full()
                        .bg(rgba(inner))
                        .border_1()
                        .border_color(if pct > 0 { accent_blue() } else { border_controller() })
                        .flex()
                        .items_center()
                        .justify_center()
                        .child(
                            div()
                                .w(px(54.0))
                                .h(px(54.0))
                                .rounded_full()
                                .bg(bg_main())
                                .border_1()
                                .border_color(border_subtle())
                                .flex()
                                .items_center()
                                .justify_center()
                                .text_sm()
                                .font_family(mono_font())
                                .font_weight(FontWeight::BOLD)
                                .text_color(if pct > 0 { accent_blue() } else { text_muted() })
                                .child(format!("{pct}%")),
                        ),
                ),
        )
}

pub fn render(app: &UltimateApp, cx: &mut Context<UltimateApp>) -> impl IntoElement {
    let slot = app.current_slot();
    let glow_hex = slot_glow_hex(slot);
    let left_pct = (slot.rumble_left * 100.0).round() as u32;
    let right_pct = (slot.rumble_right * 100.0).round() as u32;
    let t_left = slot.trigger_rumble_left as u32;
    let t_right = slot.trigger_rumble_right as u32;

    div()
        .flex()
        .flex_col()
        .gap(px(12.0))
        .w_full()
        .max_w(px(960.0))
        .mx_auto()
        .child(
            div()
                .flex()
                .flex_row()
                .gap(px(12.0))
                // Left grip motor bento card
                .child(
                    hud_panel(glow_hex)
                        .flex_1()
                        .p(px(14.0))
                        .flex()
                        .flex_col()
                        .items_center()
                        .gap(px(12.0))
                        .child(motor_gauge(
                            left_pct,
                            "LEFT MOTOR (STRONG)",
                            "LOW-FREQ",
                            glow_hex,
                        ))
                        .child(slider_bar(
                            "rumble-l",
                            "Grip Motor Intensity",
                            left_pct,
                            0,
                            100,
                            format!("{left_pct}%"),
                            {
                                let view = cx.entity().clone();
                                move |_, cx| {
                                    view.update(cx, |this, cx| {
                                        let s = this.current_slot_mut();
                                        s.rumble_left = (s.rumble_left - 0.1).max(0.0);
                                        this.mark_dirty(cx);
                                    });
                                }
                            },
                            {
                                let view = cx.entity().clone();
                                move |_, cx| {
                                    view.update(cx, |this, cx| {
                                        let s = this.current_slot_mut();
                                        s.rumble_left = (s.rumble_left + 0.1).min(1.0);
                                        this.mark_dirty(cx);
                                    });
                                }
                            },
                        ))
                        .child(slider_bar(
                            "trum-l",
                            "Left Trigger Impulse",
                            t_left,
                            0,
                            100,
                            format!("{t_left}%"),
                            {
                                let view = cx.entity().clone();
                                move |_, cx| {
                                    view.update(cx, |this, cx| {
                                        let s = this.current_slot_mut();
                                        s.trigger_rumble_left =
                                            s.trigger_rumble_left.saturating_sub(10);
                                        this.mark_dirty(cx);
                                    });
                                }
                            },
                            {
                                let view = cx.entity().clone();
                                move |_, cx| {
                                    view.update(cx, |this, cx| {
                                        let s = this.current_slot_mut();
                                        s.trigger_rumble_left =
                                            (s.trigger_rumble_left + 10).min(100);
                                        this.mark_dirty(cx);
                                    });
                                }
                            },
                        )),
                )
                // Right grip motor bento card
                .child(
                    hud_panel(glow_hex)
                        .flex_1()
                        .p(px(14.0))
                        .flex()
                        .flex_col()
                        .items_center()
                        .gap(px(12.0))
                        .child(motor_gauge(
                            right_pct,
                            "RIGHT MOTOR (FINE)",
                            "HIGH-FREQ",
                            glow_hex,
                        ))
                        .child(slider_bar(
                            "rumble-r",
                            "Grip Motor Intensity",
                            right_pct,
                            0,
                            100,
                            format!("{right_pct}%"),
                            {
                                let view = cx.entity().clone();
                                move |_, cx| {
                                    view.update(cx, |this, cx| {
                                        let s = this.current_slot_mut();
                                        s.rumble_right = (s.rumble_right - 0.1).max(0.0);
                                        this.mark_dirty(cx);
                                    });
                                }
                            },
                            {
                                let view = cx.entity().clone();
                                move |_, cx| {
                                    view.update(cx, |this, cx| {
                                        let s = this.current_slot_mut();
                                        s.rumble_right = (s.rumble_right + 0.1).min(1.0);
                                        this.mark_dirty(cx);
                                    });
                                }
                            },
                        ))
                        .child(slider_bar(
                            "trum-r",
                            "Right Trigger Impulse",
                            t_right,
                            0,
                            100,
                            format!("{t_right}%"),
                            {
                                let view = cx.entity().clone();
                                move |_, cx| {
                                    view.update(cx, |this, cx| {
                                        let s = this.current_slot_mut();
                                        s.trigger_rumble_right =
                                            s.trigger_rumble_right.saturating_sub(10);
                                        this.mark_dirty(cx);
                                    });
                                }
                            },
                            {
                                let view = cx.entity().clone();
                                move |_, cx| {
                                    view.update(cx, |this, cx| {
                                        let s = this.current_slot_mut();
                                        s.trigger_rumble_right =
                                            (s.trigger_rumble_right + 10).min(100);
                                        this.mark_dirty(cx);
                                    });
                                }
                            },
                        )),
                ),
        )
        .child(
            div()
                .flex()
                .flex_row()
                .justify_between()
                .items_center()
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .gap(px(8.0))
                        .child(
                            div()
                                .id("rumble-test-left")
                                .h(px(28.0))
                                .px(px(12.0))
                                .rounded(px(3.0))
                                .bg(bg_control())
                                .border_1()
                                .border_color(border_keycap())
                                .cursor_pointer()
                                .hover(|s| s.border_color(accent_blue()))
                                .flex()
                                .items_center()
                                .text_xs()
                                .font_family(mono_font())
                                .text_color(accent_blue())
                                .child("TEST LEFT")
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.test_rumble(left_pct as u8, 0, cx);
                                })),
                        )
                        .child(
                            div()
                                .id("rumble-test-right")
                                .h(px(28.0))
                                .px(px(12.0))
                                .rounded(px(3.0))
                                .bg(bg_control())
                                .border_1()
                                .border_color(border_keycap())
                                .cursor_pointer()
                                .hover(|s| s.border_color(accent_blue()))
                                .flex()
                                .items_center()
                                .text_xs()
                                .font_family(mono_font())
                                .text_color(accent_blue())
                                .child("TEST RIGHT")
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.test_rumble(0, right_pct as u8, cx);
                                })),
                        )
                        .child(
                            div()
                                .id("rumble-test-both")
                                .h(px(28.0))
                                .px(px(12.0))
                                .rounded(px(3.0))
                                .bg(accent_blue_dim())
                                .border_1()
                                .border_color(accent_blue())
                                .cursor_pointer()
                                .flex()
                                .items_center()
                                .text_xs()
                                .font_family(mono_font())
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(accent_blue())
                                .child("TEST PULSE")
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.test_rumble(left_pct as u8, right_pct as u8, cx);
                                })),
                        ),
                )
                .child(
                    div()
                        .id("rumble-preset-reset")
                        .h(px(28.0))
                        .px(px(14.0))
                        .rounded(px(3.0))
                        .bg(if app.dirty { accent_amber() } else { bg_control() })
                        .border_1()
                        .border_color(if app.dirty { accent_amber() } else { border_keycap() })
                        .cursor_pointer()
                        .hover(|s| s.border_color(accent_blue()))
                        .flex()
                        .items_center()
                        .text_xs()
                        .font_family(mono_font())
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(if app.dirty { bg_main() } else { text_primary() })
                        .child("APPLY VIBRATION")
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.sync_to_controller(cx);
                        })),
                ),
        )
}
