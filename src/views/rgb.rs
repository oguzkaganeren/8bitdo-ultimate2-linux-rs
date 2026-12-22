use crate::app::UltimateApp;
use crate::model::*;
use crate::protocol::LedTheme;
use crate::views::{micro_header, slider_bar};
use gpui_kit::*;

pub fn render(app: &UltimateApp, cx: &mut Context<UltimateApp>) -> impl IntoElement {
    let slot = app.current_slot();
    let theme = app.config.active_theme;
    let rgb_tab = app.rgb_tab;
    let speed = slot.led_hotwheel_speed as u32;
    let primary_color = match theme {
        LedTheme::Dynamic => slot.led_dynamic_color,
        LedTheme::Hotwheel => slot.led_hotwheel_color,
        LedTheme::Custom => slot.led_custom[0],
        LedTheme::Off => 0x1e293b,
    };

    div()
        .flex()
        .flex_row()
        .gap(px(12.0))
        .w_full()
        .max_w(px(960.0))
        .mx_auto()
        .items_start()
        // Left control panel
        .child(
            div()
                .w(px(320.0))
                .p(px(14.0))
                .rounded(px(4.0))
                .bg(bg_card())
                .border_1()
                .border_color(border_subtle())
                .flex()
                .flex_col()
                .gap(px(12.0))
                // Compact segmented Default | Custom toggle
                .child(
                    div()
                        .w_full()
                        .h(px(26.0))
                        .rounded(px(3.0))
                        .bg(bg_control())
                        .border_1()
                        .border_color(border_subtle())
                        .flex()
                        .flex_row()
                        .overflow_hidden()
                        .child(
                            div()
                                .id("rgb-tab-default")
                                .flex_1()
                                .h_full()
                                .bg(if rgb_tab == RgbModeTab::Default {
                                    accent_blue_dim()
                                } else {
                                    rgba(0x00000000)
                                })
                                .flex()
                                .items_center()
                                .justify_center()
                                .cursor_pointer()
                                .text_size(px(11.0))
                                .font_family(mono_font())
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(if rgb_tab == RgbModeTab::Default {
                                    accent_blue()
                                } else {
                                    text_secondary()
                                })
                                .child("Default")
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.rgb_tab = RgbModeTab::Default;
                                    cx.notify();
                                })),
                        )
                        .child(
                            div()
                                .id("rgb-tab-custom")
                                .flex_1()
                                .h_full()
                                .border_l_1()
                                .border_color(border_subtle())
                                .bg(if rgb_tab == RgbModeTab::Custom {
                                    accent_blue_dim()
                                } else {
                                    rgba(0x00000000)
                                })
                                .flex()
                                .items_center()
                                .justify_center()
                                .cursor_pointer()
                                .text_size(px(11.0))
                                .font_family(mono_font())
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(if rgb_tab == RgbModeTab::Custom {
                                    accent_blue()
                                } else {
                                    text_secondary()
                                })
                                .child("Custom")
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.rgb_tab = RgbModeTab::Custom;
                                    cx.notify();
                                })),
                        ),
                )
                // Effect selector
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(6.0))
                        .child(micro_header("LIGHTING MODE"))
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .gap(px(4.0))
                                .children(
                                    [
                                        LedTheme::Dynamic,
                                        LedTheme::Hotwheel,
                                        LedTheme::Custom,
                                        LedTheme::Off,
                                    ]
                                    .into_iter()
                                    .enumerate()
                                    .map(|(i, t)| {
                                        let active = theme == t;
                                        div()
                                            .id(("led-theme", i))
                                            .h(px(28.0))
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
                                                border_subtle()
                                            })
                                            .cursor_pointer()
                                            .hover(|s| s.border_color(accent_blue()))
                                            .flex()
                                            .flex_row()
                                            .justify_between()
                                            .items_center()
                                            .text_xs()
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
                                            .child(t.label())
                                            .child(if active { "ACTIVE" } else { "" })
                                            .on_click(cx.listener(move |this, _, _, cx| {
                                                this.set_led_theme(t, cx);
                                            }))
                                    }),
                                ),
                        ),
                )
                // Speed slider
                .child(slider_bar(
                    "rgb-speed",
                    "Animation Speed",
                    speed,
                    1,
                    15,
                    format!("{speed}"),
                    {
                        let view = cx.entity().clone();
                        move |_, cx| {
                            view.update(cx, |this, cx| {
                                let s = this.current_slot_mut();
                                s.led_hotwheel_speed = s.led_hotwheel_speed.saturating_sub(1).max(1);
                                this.apply_led_now(cx);
                            });
                        }
                    },
                    {
                        let view = cx.entity().clone();
                        move |_, cx| {
                            view.update(cx, |this, cx| {
                                let s = this.current_slot_mut();
                                s.led_hotwheel_speed = (s.led_hotwheel_speed + 1).min(15);
                                this.apply_led_now(cx);
                            });
                        }
                    },
                ))
                // Color swatches
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(6.0))
                        .child(micro_header("PRESET SWATCHES"))
                        .child(
                            div()
                                .flex()
                                .flex_row()
                                .gap(px(6.0))
                                .flex_wrap()
                                .children(RGB_SWATCHES.iter().enumerate().map(|(i, &col)| {
                                    let sel = primary_color == col;
                                    div()
                                        .id(("swatch", i))
                                        .w(px(26.0))
                                        .h(px(26.0))
                                        .rounded(px(3.0))
                                        .bg(rgb_u32(col))
                                        .border_2()
                                        .border_color(if sel {
                                            text_primary()
                                        } else {
                                            border_subtle()
                                        })
                                        .cursor_pointer()
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            let active = this.config.active_theme;
                                            let s = this.current_slot_mut();
                                            match active {
                                                LedTheme::Dynamic => s.led_dynamic_color = col,
                                                LedTheme::Hotwheel => s.led_hotwheel_color = col,
                                                LedTheme::Custom => s.led_custom = [col; 24],
                                                LedTheme::Off => {
                                                    s.led_dynamic_color = col;
                                                    s.led_custom = [col; 24];
                                                    this.config.active_theme = LedTheme::Dynamic;
                                                }
                                            }
                                            this.apply_led_now(cx);
                                        }))
                                })),
                        ),
                ),
        )
        // Right panel: Fire Ring Live Preview
        .child(
            div()
                .flex_1()
                .p(px(16.0))
                .rounded(px(4.0))
                .bg(bg_card())
                .border_1()
                .border_color(border_subtle())
                .flex()
                .flex_col()
                .items_center()
                .gap(px(16.0))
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
                        .child(micro_header("FIRE RING TELEMETRY PREVIEW"))
                        .child(
                            div()
                                .text_size(px(10.0))
                                .font_family(mono_font())
                                .text_color(accent_blue())
                                .child(format!(
                                    "{} | #{:06X}",
                                    theme.label().to_uppercase(),
                                    primary_color
                                )),
                        ),
                )
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .gap(px(36.0))
                        .py(px(12.0))
                        .items_center()
                        .child(
                            div()
                                .w(px(128.0))
                                .h(px(128.0))
                                .rounded_full()
                                .bg(bg_main())
                                .border_4()
                                .border_color(rgb_u32(primary_color))
                                .flex()
                                .items_center()
                                .justify_center()
                                .child(
                                    div()
                                        .w(px(76.0))
                                        .h(px(76.0))
                                        .rounded_full()
                                        .bg(bg_control())
                                        .border_1()
                                        .border_color(border_controller())
                                        .flex()
                                        .items_center()
                                        .justify_center()
                                        .text_xs()
                                        .font_family(mono_font())
                                        .text_color(text_secondary())
                                        .child("L STICK"),
                                ),
                        )
                        .child(
                            div()
                                .w(px(128.0))
                                .h(px(128.0))
                                .rounded_full()
                                .bg(bg_main())
                                .border_4()
                                .border_color(rgb_u32(primary_color))
                                .flex()
                                .items_center()
                                .justify_center()
                                .child(
                                    div()
                                        .w(px(76.0))
                                        .h(px(76.0))
                                        .rounded_full()
                                        .bg(bg_control())
                                        .border_1()
                                        .border_color(border_controller())
                                        .flex()
                                        .items_center()
                                        .justify_center()
                                        .text_xs()
                                        .font_family(mono_font())
                                        .text_color(text_secondary())
                                        .child("R STICK"),
                                ),
                        ),
                )
                .child(
                    div()
                        .w_full()
                        .flex()
                        .flex_col()
                        .gap(px(6.0))
                        .child(micro_header("24-ZONE LED ARRAY"))
                        .child(
                            div()
                                .flex()
                                .flex_row()
                                .flex_wrap()
                                .gap(px(4.0))
                                .children((0..24usize).map(|i| {
                                    let c = if theme == LedTheme::Off {
                                        0x151c28
                                    } else if theme == LedTheme::Custom {
                                        slot.led_custom[i]
                                    } else {
                                        primary_color
                                    };
                                    div()
                                        .id(("led-dot", i))
                                        .w(px(18.0))
                                        .h(px(18.0))
                                        .rounded(px(2.0))
                                        .bg(rgb_u32(c))
                                        .border_1()
                                        .border_color(border_subtle())
                                })),
                        ),
                ),
        )
}
