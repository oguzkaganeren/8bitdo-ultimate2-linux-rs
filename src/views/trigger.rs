use crate::app::UltimateApp;
use crate::model::*;
use crate::protocol::{FEAT_SWAP_TRIGGERS, FEAT_TRIGGER_RUMBLE};
use crate::views::{micro_header, slider_bar, toggle_row};
use gpui_kit::*;

pub fn compute_trigger_bar_ratios(start: u8, end: u8) -> (f32, f32) {
    let start_pct = (start.min(98) as f32) / 100.0;
    let end_pct = (end.clamp(start.min(98).saturating_add(1), 100) as f32) / 100.0;
    let max_width = (1.0 - start_pct).max(0.01);
    let width_pct = (end_pct - start_pct).clamp(0.01, max_width);
    (start_pct, width_pct)
}

/// padbench-style vertical Hall Effect travel bar with Min/Max actuation handles and live fill.
fn vertical_travel_bar(
    start: u8,
    end: u8,
    live_raw: u8,
) -> impl IntoElement {
    let bar_h = 164.0f32;
    let (start_r, span_r) = compute_trigger_bar_ratios(start, end);
    let live_pct = ((live_raw as u16 * 100) / 255) as u8;
    let live_h = (live_pct as f32 / 100.0) * bar_h;
    let min_bottom = start_r * bar_h;
    let max_bottom = ((start_r + span_r).min(1.0)) * bar_h;
    let zone_h = (max_bottom - min_bottom).max(2.0);

    div()
        .flex()
        .flex_row()
        .items_center()
        .gap(px(8.0))
        // Scale ticks (100% down to 0%)
        .child(
            div()
                .h(px(bar_h))
                .flex()
                .flex_col()
                .justify_between()
                .items_end()
                .text_size(px(9.0))
                .font_family(mono_font())
                .text_color(text_muted())
                .child("100%")
                .child("75%")
                .child("50%")
                .child("25%")
                .child("0%"),
        )
        // Vertical bar housing
        .child(
            div()
                .w(px(28.0))
                .h(px(bar_h))
                .rounded(px(2.0))
                .bg(bg_main())
                .border_1()
                .border_color(border_subtle())
                .relative()
                // Active configured travel window tint
                .child(
                    div()
                        .absolute()
                        .left(px(0.0))
                        .bottom(px(min_bottom))
                        .w_full()
                        .h(px(zone_h))
                        .bg(accent_blue_dim()),
                )
                // Live Hall Effect actuation fill
                .child(
                    div()
                        .absolute()
                        .left(px(4.0))
                        .bottom(px(0.0))
                        .w(px(18.0))
                        .h(px(live_h))
                        .bg(accent_blue()),
                )
                // Min handle marker
                .child(
                    div()
                        .absolute()
                        .left(px(-4.0))
                        .bottom(px(min_bottom.clamp(0.0, bar_h - 4.0)))
                        .w(px(34.0))
                        .h(px(3.0))
                        .rounded(px(1.0))
                        .bg(accent_amber()),
                )
                // Max handle marker
                .child(
                    div()
                        .absolute()
                        .left(px(-4.0))
                        .bottom(px((max_bottom - 3.0).clamp(0.0, bar_h - 3.0)))
                        .w(px(34.0))
                        .h(px(3.0))
                        .rounded(px(1.0))
                        .bg(accent_blue()),
                ),
        )
}

pub fn render(app: &UltimateApp, cx: &mut Context<UltimateApp>) -> impl IntoElement {
    let slot = app.current_slot();
    let lt_s = slot.lt_start_pct();
    let lt_e = slot.lt_end_pct();
    let rt_s = slot.rt_start_pct();
    let rt_e = slot.rt_end_pct();
    let swap = slot.has_feature(FEAT_SWAP_TRIGGERS);
    let trig_rumble = slot.has_feature(FEAT_TRIGGER_RUMBLE);
    let live = app.live_state.clone().unwrap_or_default();
    let lt_live_pct = ((live.lt as u16 * 100) / 255) as u8;
    let rt_live_pct = ((live.rt as u16 * 100) / 255) as u8;

    div()
        .flex()
        .flex_col()
        .gap(px(12.0))
        .w_full()
        .max_w(px(960.0))
        .mx_auto()
        // Dual Hall Effect Trigger Bento Cards
        .child(
            div()
                .flex()
                .flex_row()
                .gap(px(12.0))
                // Left Trigger Card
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
                                .flex()
                                .flex_row()
                                .justify_between()
                                .items_center()
                                .pb(px(6.0))
                                .border_b_1()
                                .border_color(border_subtle())
                                .child(micro_header(if swap {
                                    "LEFT HALL TRIGGER (SWAPPED -> RT)"
                                } else {
                                    "LEFT HALL TRIGGER (LT / L2)"
                                }))
                                .child(
                                    div()
                                        .text_size(px(11.0))
                                        .font_family(mono_font())
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(accent_blue())
                                        .child(format!("{lt_live_pct:3}%")),
                                ),
                        )
                        .child(
                            div()
                                .flex()
                                .flex_row()
                                .gap(px(18.0))
                                .items_center()
                                .child(vertical_travel_bar(lt_s, lt_e, live.lt))
                                .child(
                                    div()
                                        .flex_1()
                                        .flex()
                                        .flex_col()
                                        .gap(px(12.0))
                                        .child(
                                            div()
                                                .px(px(10.0))
                                                .py(px(6.0))
                                                .rounded(px(2.0))
                                                .bg(bg_control())
                                                .border_1()
                                                .border_color(border_subtle())
                                                .flex()
                                                .flex_row()
                                                .justify_between()
                                                .text_size(px(11.0))
                                                .font_family(mono_font())
                                                .child(
                                                    div()
                                                        .text_color(text_secondary())
                                                        .child(format!("WINDOW {lt_s}%-{lt_e}%")),
                                                )
                                                .child(
                                                    div()
                                                        .text_color(text_muted())
                                                        .child(format!("RAW {:3}/255", live.lt)),
                                                ),
                                        )
                                        .child(slider_bar(
                                            "lt-start",
                                            "Min Threshold (Start)",
                                            lt_s as u32,
                                            0,
                                            95,
                                            format!("{lt_s}%"),
                                            {
                                                let view = cx.entity().clone();
                                                move |_, cx| {
                                                    view.update(cx, |this, cx| {
                                                        let s = this.current_slot_mut();
                                                        s.set_lt_pct(
                                                            s.lt_start_pct().saturating_sub(5),
                                                            s.lt_end_pct(),
                                                        );
                                                        this.mark_dirty(cx);
                                                    });
                                                }
                                            },
                                            {
                                                let view = cx.entity().clone();
                                                move |_, cx| {
                                                    view.update(cx, |this, cx| {
                                                        let s = this.current_slot_mut();
                                                        s.set_lt_pct(
                                                            s.lt_start_pct().saturating_add(5),
                                                            s.lt_end_pct(),
                                                        );
                                                        this.mark_dirty(cx);
                                                    });
                                                }
                                            },
                                        ))
                                        .child(slider_bar(
                                            "lt-end",
                                            "Max Threshold (End)",
                                            lt_e as u32,
                                            5,
                                            100,
                                            format!("{lt_e}%"),
                                            {
                                                let view = cx.entity().clone();
                                                move |_, cx| {
                                                    view.update(cx, |this, cx| {
                                                        let s = this.current_slot_mut();
                                                        s.set_lt_pct(
                                                            s.lt_start_pct(),
                                                            s.lt_end_pct().saturating_sub(5),
                                                        );
                                                        this.mark_dirty(cx);
                                                    });
                                                }
                                            },
                                            {
                                                let view = cx.entity().clone();
                                                move |_, cx| {
                                                    view.update(cx, |this, cx| {
                                                        let s = this.current_slot_mut();
                                                        s.set_lt_pct(
                                                            s.lt_start_pct(),
                                                            s.lt_end_pct().saturating_add(5),
                                                        );
                                                        this.mark_dirty(cx);
                                                    });
                                                }
                                            },
                                        )),
                                ),
                        ),
                )
                // Right Trigger Card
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
                                .flex()
                                .flex_row()
                                .justify_between()
                                .items_center()
                                .pb(px(6.0))
                                .border_b_1()
                                .border_color(border_subtle())
                                .child(micro_header(if swap {
                                    "RIGHT HALL TRIGGER (SWAPPED -> LT)"
                                } else {
                                    "RIGHT HALL TRIGGER (RT / R2)"
                                }))
                                .child(
                                    div()
                                        .text_size(px(11.0))
                                        .font_family(mono_font())
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(accent_blue())
                                        .child(format!("{rt_live_pct:3}%")),
                                ),
                        )
                        .child(
                            div()
                                .flex()
                                .flex_row()
                                .gap(px(18.0))
                                .items_center()
                                .child(vertical_travel_bar(rt_s, rt_e, live.rt))
                                .child(
                                    div()
                                        .flex_1()
                                        .flex()
                                        .flex_col()
                                        .gap(px(12.0))
                                        .child(
                                            div()
                                                .px(px(10.0))
                                                .py(px(6.0))
                                                .rounded(px(2.0))
                                                .bg(bg_control())
                                                .border_1()
                                                .border_color(border_subtle())
                                                .flex()
                                                .flex_row()
                                                .justify_between()
                                                .text_size(px(11.0))
                                                .font_family(mono_font())
                                                .child(
                                                    div()
                                                        .text_color(text_secondary())
                                                        .child(format!("WINDOW {rt_s}%-{rt_e}%")),
                                                )
                                                .child(
                                                    div()
                                                        .text_color(text_muted())
                                                        .child(format!("RAW {:3}/255", live.rt)),
                                                ),
                                        )
                                        .child(slider_bar(
                                            "rt-start",
                                            "Min Threshold (Start)",
                                            rt_s as u32,
                                            0,
                                            95,
                                            format!("{rt_s}%"),
                                            {
                                                let view = cx.entity().clone();
                                                move |_, cx| {
                                                    view.update(cx, |this, cx| {
                                                        let s = this.current_slot_mut();
                                                        s.set_rt_pct(
                                                            s.rt_start_pct().saturating_sub(5),
                                                            s.rt_end_pct(),
                                                        );
                                                        this.mark_dirty(cx);
                                                    });
                                                }
                                            },
                                            {
                                                let view = cx.entity().clone();
                                                move |_, cx| {
                                                    view.update(cx, |this, cx| {
                                                        let s = this.current_slot_mut();
                                                        s.set_rt_pct(
                                                            s.rt_start_pct().saturating_add(5),
                                                            s.rt_end_pct(),
                                                        );
                                                        this.mark_dirty(cx);
                                                    });
                                                }
                                            },
                                        ))
                                        .child(slider_bar(
                                            "rt-end",
                                            "Max Threshold (End)",
                                            rt_e as u32,
                                            5,
                                            100,
                                            format!("{rt_e}%"),
                                            {
                                                let view = cx.entity().clone();
                                                move |_, cx| {
                                                    view.update(cx, |this, cx| {
                                                        let s = this.current_slot_mut();
                                                        s.set_rt_pct(
                                                            s.rt_start_pct(),
                                                            s.rt_end_pct().saturating_sub(5),
                                                        );
                                                        this.mark_dirty(cx);
                                                    });
                                                }
                                            },
                                            {
                                                let view = cx.entity().clone();
                                                move |_, cx| {
                                                    view.update(cx, |this, cx| {
                                                        let s = this.current_slot_mut();
                                                        s.set_rt_pct(
                                                            s.rt_start_pct(),
                                                            s.rt_end_pct().saturating_add(5),
                                                        );
                                                        this.mark_dirty(cx);
                                                    });
                                                }
                                            },
                                        )),
                                ),
                        ),
                ),
        )
        // Trigger Options Bento Panel
        .child(
            div()
                .p(px(14.0))
                .rounded(px(4.0))
                .bg(bg_card())
                .border_1()
                .border_color(border_subtle())
                .flex()
                .flex_col()
                .gap(px(8.0))
                .child(
                    div()
                        .pb(px(6.0))
                        .border_b_1()
                        .border_color(border_subtle())
                        .child(micro_header("TRIGGER HARDWARE OPTIONS")),
                )
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .gap(px(24.0))
                        .child(
                            div().flex_1().child(toggle_row(
                                "swap-lt-rt",
                                "Swap LT and RT (L2 / R2)",
                                swap,
                                {
                                    let view = cx.entity().clone();
                                    move |_, cx| {
                                        view.update(cx, |this, cx| {
                                            this.current_slot_mut()
                                                .set_feature(FEAT_SWAP_TRIGGERS, !swap);
                                            this.mark_dirty(cx);
                                        });
                                    }
                                },
                            )),
                        )
                        .child(
                            div().flex_1().child(toggle_row(
                                "trig-rumble",
                                "Trigger Impulse Rumble",
                                trig_rumble,
                                {
                                    let view = cx.entity().clone();
                                    move |_, cx| {
                                        view.update(cx, |this, cx| {
                                            this.current_slot_mut()
                                                .set_feature(FEAT_TRIGGER_RUMBLE, !trig_rumble);
                                            this.mark_dirty(cx);
                                        });
                                    }
                                },
                            )),
                        ),
                ),
        )
}
