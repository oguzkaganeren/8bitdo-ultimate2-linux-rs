use crate::app::UltimateApp;
use crate::model::*;
use crate::protocol::LedTheme;
use crate::views::{
    hud_divider, hud_panel, micro_header, slider_bar, slider_bar_scrub, slot_glow_hex,
};
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::*;

fn rainbow_24() -> [u32; 24] {
    std::array::from_fn(|i| {
        let h = (i as f32 / 24.0) * 6.0;
        let x = 1.0 - ((h % 2.0) - 1.0).abs();
        let (r, g, b) = match h as u32 {
            0 => (1.0, x, 0.0),
            1 => (x, 1.0, 0.0),
            2 => (0.0, 1.0, x),
            3 => (0.0, x, 1.0),
            4 => (x, 0.0, 1.0),
            _ => (1.0, 0.0, x),
        };
        (((r * 255.0) as u32) << 16) | (((g * 255.0) as u32) << 8) | ((b * 255.0) as u32)
    })
}

fn dual_tone_24(left: u32, right: u32) -> [u32; 24] {
    std::array::from_fn(|i| if i < 12 { left } else { right })
}

fn lerp_rgb(c1: u32, c2: u32, t: f32) -> u32 {
    let t = t.clamp(0.0, 1.0);
    let r1 = ((c1 >> 16) & 0xFF) as f32;
    let g1 = ((c1 >> 8) & 0xFF) as f32;
    let b1 = (c1 & 0xFF) as f32;
    let r2 = ((c2 >> 16) & 0xFF) as f32;
    let g2 = ((c2 >> 8) & 0xFF) as f32;
    let b2 = (c2 & 0xFF) as f32;
    let r = (r1 + (r2 - r1) * t).round().clamp(0.0, 255.0) as u32;
    let g = (g1 + (g2 - g1) * t).round().clamp(0.0, 255.0) as u32;
    let b = (b1 + (b2 - b1) * t).round().clamp(0.0, 255.0) as u32;
    (r << 16) | (g << 8) | b
}

fn gradient_24(start: u32, end: u32) -> [u32; 24] {
    std::array::from_fn(|i| lerp_rgb(start, end, i as f32 / 23.0))
}

fn active_editable_color(app: &UltimateApp) -> u32 {
    if app.rgb_tab == RgbModeTab::Custom {
        return app.rgb_brush_color;
    }
    let slot = app.current_slot();
    match (app.config.active_theme, app.rgb_edit_bg) {
        (LedTheme::Dynamic, false) => slot.led_dynamic_color,
        (LedTheme::Dynamic, true) => slot.led_dynamic_bg,
        (LedTheme::Hotwheel, false) => slot.led_hotwheel_color,
        (LedTheme::Hotwheel, true) => slot.led_hotwheel_bg,
        (LedTheme::Custom, _) => app.rgb_brush_color,
        (LedTheme::Off, _) => slot.led_dynamic_color,
    }
}

fn apply_color_change(this: &mut UltimateApp, col: u32, cx: &mut Context<UltimateApp>) {
    let col = col & 0x00FF_FFFF;
    if this.rgb_tab == RgbModeTab::Custom {
        this.rgb_brush_color = col;
        cx.notify();
        return;
    }
    let active = this.config.active_theme;
    let edit_bg = this.rgb_edit_bg;
    if active == LedTheme::Custom {
        this.rgb_brush_color = col;
    }
    let s = this.current_slot_mut();
    match (active, edit_bg) {
        (LedTheme::Dynamic, false) => s.led_dynamic_color = col,
        (LedTheme::Dynamic, true) => s.led_dynamic_bg = col,
        (LedTheme::Hotwheel, false) => s.led_hotwheel_color = col,
        (LedTheme::Hotwheel, true) => s.led_hotwheel_bg = col,
        (LedTheme::Custom, _) => s.led_custom = [col; 24],
        (LedTheme::Off, _) => {
            s.led_dynamic_color = col;
            this.config.active_theme = LedTheme::Dynamic;
        }
    }
    this.apply_led_now(cx);
}

pub fn render(app: &UltimateApp, cx: &mut Context<UltimateApp>) -> impl IntoElement {
    let slot = app.current_slot();
    let glow_hex = slot_glow_hex(slot);
    let theme = app.config.active_theme;
    let rgb_tab = app.rgb_tab;
    let speed = slot.led_hotwheel_speed as u32;
    let edit_col = active_editable_color(app);
    let r_ch = (edit_col >> 16) & 0xFF;
    let g_ch = (edit_col >> 8) & 0xFF;
    let b_ch = edit_col & 0xFF;

    let left_ring_color = match theme {
        LedTheme::Dynamic => slot.led_dynamic_color,
        LedTheme::Hotwheel => slot.led_hotwheel_color,
        LedTheme::Custom => slot.led_custom[0],
        LedTheme::Off => 0x1e293b,
    };
    let right_ring_color = match theme {
        LedTheme::Dynamic => slot.led_dynamic_bg,
        LedTheme::Hotwheel => slot.led_hotwheel_bg,
        LedTheme::Custom => slot.led_custom[12],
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
            hud_panel(glow_hex)
                .w(px(330.0))
                .p(px(14.0))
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
                                .child("Effects")
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.rgb_tab = RgbModeTab::Default;
                                    if this.config.active_theme == LedTheme::Custom {
                                        this.set_led_theme(LedTheme::Dynamic, cx);
                                    } else {
                                        cx.notify();
                                    }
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
                                .child("24-LED Painter")
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.rgb_tab = RgbModeTab::Custom;
                                    this.set_led_theme(LedTheme::Custom, cx);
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
                                                this.rgb_tab = if t == LedTheme::Custom {
                                                    RgbModeTab::Custom
                                                } else {
                                                    RgbModeTab::Default
                                                };
                                                this.set_led_theme(t, cx);
                                            }))
                                    }),
                                ),
                        ),
                )
                // Primary | Background color channel target (in Effects mode)
                .child(if rgb_tab == RgbModeTab::Default {
                    div()
                        .flex()
                        .flex_row()
                        .gap(px(6.0))
                        .child(
                            div()
                                .id("rgb-target-fg")
                                .flex_1()
                                .h(px(24.0))
                                .rounded(px(2.0))
                                .bg(if !app.rgb_edit_bg {
                                    accent_blue_dim()
                                } else {
                                    bg_control()
                                })
                                .border_1()
                                .border_color(if !app.rgb_edit_bg {
                                    accent_blue()
                                } else {
                                    border_subtle()
                                })
                                .cursor_pointer()
                                .flex()
                                .items_center()
                                .justify_center()
                                .text_size(px(10.0))
                                .font_family(mono_font())
                                .text_color(if !app.rgb_edit_bg {
                                    accent_blue()
                                } else {
                                    text_secondary()
                                })
                                .child("PRIMARY COLOR")
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.rgb_edit_bg = false;
                                    cx.notify();
                                })),
                        )
                        .child(
                            div()
                                .id("rgb-target-bg")
                                .flex_1()
                                .h(px(24.0))
                                .rounded(px(2.0))
                                .bg(if app.rgb_edit_bg {
                                    accent_blue_dim()
                                } else {
                                    bg_control()
                                })
                                .border_1()
                                .border_color(if app.rgb_edit_bg {
                                    accent_blue()
                                } else {
                                    border_subtle()
                                })
                                .cursor_pointer()
                                .flex()
                                .items_center()
                                .justify_center()
                                .text_size(px(10.0))
                                .font_family(mono_font())
                                .text_color(if app.rgb_edit_bg {
                                    accent_blue()
                                } else {
                                    text_secondary()
                                })
                                .child("BACKGROUND COLOR")
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.rgb_edit_bg = true;
                                    cx.notify();
                                })),
                        )
                        .into_any_element()
                } else {
                    div()
                        .px(px(8.0))
                        .py(px(5.0))
                        .rounded(px(2.0))
                        .bg(bg_control())
                        .border_1()
                        .border_color(border_subtle())
                        .flex()
                        .flex_row()
                        .justify_between()
                        .items_center()
                        .child(micro_header("BRUSH COLOR (CLICK LEDS ON RIGHT)"))
                        .child(
                            div()
                                .w(px(16.0))
                                .h(px(16.0))
                                .rounded(px(2.0))
                                .bg(rgb_u32(app.rgb_brush_color))
                                .border_1()
                                .border_color(text_primary()),
                        )
                        .into_any_element()
                })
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
                // RGB Direct-Scrub Channel Mixers
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(6.0))
                        .child(micro_header(format!("CUSTOM MIXER (#{:06X})", edit_col)))
                        .child(slider_bar_scrub(
                            "rgb-r",
                            "Red",
                            r_ch,
                            0,
                            255,
                            format!("{r_ch}"),
                            {
                                let view = cx.entity().clone();
                                move |v, _, cx| {
                                    view.update(cx, |this, cx| {
                                        let cur = active_editable_color(this);
                                        let next = ((v & 0xFF) << 16) | (cur & 0x0000_FFFF);
                                        apply_color_change(this, next, cx);
                                    });
                                }
                            },
                        ))
                        .child(slider_bar_scrub(
                            "rgb-g",
                            "Green",
                            g_ch,
                            0,
                            255,
                            format!("{g_ch}"),
                            {
                                let view = cx.entity().clone();
                                move |v, _, cx| {
                                    view.update(cx, |this, cx| {
                                        let cur = active_editable_color(this);
                                        let next = (cur & 0x00FF_00FF) | ((v & 0xFF) << 8);
                                        apply_color_change(this, next, cx);
                                    });
                                }
                            },
                        ))
                        .child(slider_bar_scrub(
                            "rgb-b",
                            "Blue",
                            b_ch,
                            0,
                            255,
                            format!("{b_ch}"),
                            {
                                let view = cx.entity().clone();
                                move |v, _, cx| {
                                    view.update(cx, |this, cx| {
                                        let cur = active_editable_color(this);
                                        let next = (cur & 0x00FF_FF00) | (v & 0xFF);
                                        apply_color_change(this, next, cx);
                                    });
                                }
                            },
                        )),
                )
                // HEX input + Favorite Swatches
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap(px(6.0))
                        .child(
                            div()
                                .id("rgb-hex-input")
                                .flex_1()
                                .h(px(26.0))
                                .px(px(8.0))
                                .rounded(px(3.0))
                                .bg(bg_main())
                                .border_1()
                                .border_color(if app.editing_rgb_hex {
                                    accent_amber()
                                } else {
                                    border_subtle()
                                })
                                .cursor_pointer()
                                .flex()
                                .flex_row()
                                .items_center()
                                .justify_between()
                                .text_xs()
                                .font_family(mono_font())
                                .text_color(if app.editing_rgb_hex {
                                    accent_amber()
                                } else {
                                    text_primary()
                                })
                                .child(if app.editing_rgb_hex {
                                    format!("#{}_", app.rgb_hex_buf)
                                } else {
                                    format!("#{edit_col:06X}")
                                })
                                .child(
                                    div()
                                        .text_size(px(9.0))
                                        .text_color(text_muted())
                                        .child(if app.editing_rgb_hex { "ENTER" } else { "EDIT HEX" }),
                                )
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.start_edit_rgb_hex(edit_col, cx);
                                })),
                        )
                        .child(
                            div()
                                .id("rgb-fav-toggle")
                                .h(px(26.0))
                                .px(px(9.0))
                                .rounded(px(3.0))
                                .bg(if app.rgb_favorites.contains(&edit_col) {
                                    accent_amber_dim()
                                } else {
                                    bg_control()
                                })
                                .border_1()
                                .border_color(if app.rgb_favorites.contains(&edit_col) {
                                    accent_amber()
                                } else {
                                    border_subtle()
                                })
                                .cursor_pointer()
                                .hover(|s| s.border_color(accent_amber()))
                                .flex()
                                .items_center()
                                .text_size(px(10.0))
                                .font_family(mono_font())
                                .text_color(if app.rgb_favorites.contains(&edit_col) {
                                    accent_amber()
                                } else {
                                    text_secondary()
                                })
                                .child(if app.rgb_favorites.contains(&edit_col) {
                                    "★ SAVED"
                                } else {
                                    "☆ FAV"
                                })
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.toggle_rgb_favorite(edit_col, cx);
                                })),
                        ),
                )
                // Preset swatches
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
                                    let sel = edit_col == col;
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
                                            apply_color_change(this, col, cx);
                                        }))
                                })),
                        ),
                )
                // Custom favorite swatches (if any saved)
                .when(!app.rgb_favorites.is_empty(), |el| {
                    el.child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(6.0))
                            .child(micro_header("SAVED FAVORITES"))
                            .child(
                                div()
                                    .flex()
                                    .flex_row()
                                    .gap(px(6.0))
                                    .flex_wrap()
                                    .children(app.rgb_favorites.iter().enumerate().map(
                                        |(i, &col)| {
                                            let sel = edit_col == col;
                                            div()
                                                .id(("fav-swatch", i))
                                                .w(px(22.0))
                                                .h(px(22.0))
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
                                                    apply_color_change(this, col, cx);
                                                }))
                                        },
                                    )),
                            ),
                    )
                }),
        )
        // Right panel: Fire Ring Live Preview & Interactive 24-LED Zone Painter
        .child(
            hud_panel(glow_hex)
                .flex_1()
                .p(px(16.0))
                .flex()
                .flex_col()
                .items_center()
                .gap(px(14.0))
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
                        .child(micro_header("FIRE RING TELEMETRY PREVIEW"))
                        .child(
                            div()
                                .text_size(px(10.0))
                                .font_family(mono_font())
                                .text_color(accent_blue())
                                .child(format!(
                                    "{} | #{:06X}",
                                    theme.label().to_uppercase(),
                                    edit_col
                                )),
                        ),
                )
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .gap(px(36.0))
                        .py(px(10.0))
                        .items_center()
                        .child(
                            div()
                                .w(px(128.0))
                                .h(px(128.0))
                                .rounded_full()
                                .bg(bg_main())
                                .border_4()
                                .border_color(rgb_u32(left_ring_color))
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
                                .border_color(rgb_u32(right_ring_color))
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
                // Interactive 24-LED Zone Array
                .child(
                    div()
                        .w_full()
                        .flex()
                        .flex_col()
                        .gap(px(8.0))
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .gap(px(6.0))
                                .child(micro_header("24-ZONE LED ARRAY (CLICK ANY LED TO PAINT)"))
                                .child(
                                    div()
                                        .flex()
                                        .flex_row()
                                        .flex_wrap()
                                        .gap(px(5.0))
                                        .child(
                                            div()
                                                .id("led-rot-left")
                                                .px(px(6.0))
                                                .py(px(2.0))
                                                .rounded(px(2.0))
                                                .bg(bg_control())
                                                .border_1()
                                                .border_color(border_keycap())
                                                .cursor_pointer()
                                                .hover(|s| s.border_color(accent_blue()))
                                                .text_size(px(9.0))
                                                .font_family(mono_font())
                                                .text_color(text_secondary())
                                                .child("◀")
                                                .on_click(cx.listener(|this, _, _, cx| {
                                                    this.rotate_custom_leds(-1, cx);
                                                })),
                                        )
                                        .child(
                                            div()
                                                .id("led-rot-right")
                                                .px(px(6.0))
                                                .py(px(2.0))
                                                .rounded(px(2.0))
                                                .bg(bg_control())
                                                .border_1()
                                                .border_color(border_keycap())
                                                .cursor_pointer()
                                                .hover(|s| s.border_color(accent_blue()))
                                                .text_size(px(9.0))
                                                .font_family(mono_font())
                                                .text_color(text_secondary())
                                                .child("▶")
                                                .on_click(cx.listener(|this, _, _, cx| {
                                                    this.rotate_custom_leds(1, cx);
                                                })),
                                        )
                                        .child(
                                            div()
                                                .id("led-mirror-toggle")
                                                .px(px(7.0))
                                                .py(px(2.0))
                                                .rounded(px(2.0))
                                                .bg(if app.rgb_mirror_mode {
                                                    accent_blue_dim()
                                                } else {
                                                    bg_control()
                                                })
                                                .border_1()
                                                .border_color(if app.rgb_mirror_mode {
                                                    accent_blue()
                                                } else {
                                                    border_keycap()
                                                })
                                                .cursor_pointer()
                                                .hover(|s| s.border_color(accent_blue()))
                                                .text_size(px(9.0))
                                                .font_family(mono_font())
                                                .text_color(if app.rgb_mirror_mode {
                                                    accent_blue()
                                                } else {
                                                    text_muted()
                                                })
                                                .child(if app.rgb_mirror_mode {
                                                    "MIRROR: ON"
                                                } else {
                                                    "MIRROR"
                                                })
                                                .on_click(cx.listener(|this, _, _, cx| {
                                                    this.rgb_mirror_mode = !this.rgb_mirror_mode;
                                                    cx.notify();
                                                })),
                                        )
                                        .child(
                                            div()
                                                .id("led-preset-gradient")
                                                .px(px(7.0))
                                                .py(px(2.0))
                                                .rounded(px(2.0))
                                                .bg(bg_control())
                                                .border_1()
                                                .border_color(border_keycap())
                                                .cursor_pointer()
                                                .hover(|s| s.border_color(accent_blue()))
                                                .text_size(px(9.0))
                                                .font_family(mono_font())
                                                .text_color(accent_blue())
                                                .child("GRADIENT")
                                                .on_click(cx.listener(|this, _, _, cx| {
                                                    let c1 = this.rgb_brush_color;
                                                    let c2 = this.current_slot().led_dynamic_bg;
                                                    this.current_slot_mut().led_custom =
                                                        gradient_24(c1, c2);
                                                    this.config.active_theme = LedTheme::Custom;
                                                    this.rgb_tab = RgbModeTab::Custom;
                                                    this.apply_led_now(cx);
                                                })),
                                        )
                                        .child(
                                            div()
                                                .id("led-preset-fill")
                                                .px(px(7.0))
                                                .py(px(2.0))
                                                .rounded(px(2.0))
                                                .bg(bg_control())
                                                .border_1()
                                                .border_color(border_keycap())
                                                .cursor_pointer()
                                                .hover(|s| s.border_color(accent_blue()))
                                                .text_size(px(9.0))
                                                .font_family(mono_font())
                                                .text_color(text_secondary())
                                                .child("FILL")
                                                .on_click(cx.listener(|this, _, _, cx| {
                                                    let c = this.rgb_brush_color;
                                                    this.current_slot_mut().led_custom = [c; 24];
                                                    this.config.active_theme = LedTheme::Custom;
                                                    this.rgb_tab = RgbModeTab::Custom;
                                                    this.apply_led_now(cx);
                                                })),
                                        )
                                        .child(
                                            div()
                                                .id("led-preset-rainbow")
                                                .px(px(7.0))
                                                .py(px(2.0))
                                                .rounded(px(2.0))
                                                .bg(bg_control())
                                                .border_1()
                                                .border_color(border_keycap())
                                                .cursor_pointer()
                                                .hover(|s| s.border_color(accent_blue()))
                                                .text_size(px(9.0))
                                                .font_family(mono_font())
                                                .text_color(accent_blue())
                                                .child("RAINBOW")
                                                .on_click(cx.listener(|this, _, _, cx| {
                                                    this.current_slot_mut().led_custom = rainbow_24();
                                                    this.config.active_theme = LedTheme::Custom;
                                                    this.rgb_tab = RgbModeTab::Custom;
                                                    this.apply_led_now(cx);
                                                })),
                                        )
                                        .child(
                                            div()
                                                .id("led-preset-dual")
                                                .px(px(7.0))
                                                .py(px(2.0))
                                                .rounded(px(2.0))
                                                .bg(bg_control())
                                                .border_1()
                                                .border_color(border_keycap())
                                                .cursor_pointer()
                                                .hover(|s| s.border_color(accent_blue()))
                                                .text_size(px(9.0))
                                                .font_family(mono_font())
                                                .text_color(accent_amber())
                                                .child("DUAL-TONE")
                                                .on_click(cx.listener(|this, _, _, cx| {
                                                    this.current_slot_mut().led_custom =
                                                        dual_tone_24(0x5ac8fa, 0xf2d675);
                                                    this.config.active_theme = LedTheme::Custom;
                                                    this.rgb_tab = RgbModeTab::Custom;
                                                    this.apply_led_now(cx);
                                                })),
                                        )
                                        .child(
                                            div()
                                                .id("led-preset-clear")
                                                .px(px(7.0))
                                                .py(px(2.0))
                                                .rounded(px(2.0))
                                                .bg(bg_control())
                                                .border_1()
                                                .border_color(border_keycap())
                                                .cursor_pointer()
                                                .hover(|s| s.border_color(accent_red()))
                                                .text_size(px(9.0))
                                                .font_family(mono_font())
                                                .text_color(text_muted())
                                                .child("OFF")
                                                .on_click(cx.listener(|this, _, _, cx| {
                                                    this.current_slot_mut().led_custom = [0; 24];
                                                    this.config.active_theme = LedTheme::Custom;
                                                    this.rgb_tab = RgbModeTab::Custom;
                                                    this.apply_led_now(cx);
                                                })),
                                        ),
                                ),
                        )
                        .child(
                            div()
                                .flex()
                                .flex_row()
                                .flex_wrap()
                                .gap(px(5.0))
                                .children((0..24usize).map(|i| {
                                    let c = if theme == LedTheme::Off {
                                        0x151c28
                                    } else if theme == LedTheme::Custom {
                                        slot.led_custom[i]
                                    } else if i < 12 {
                                        left_ring_color
                                    } else {
                                        right_ring_color
                                    };
                                    div()
                                        .id(("led-dot", i))
                                        .w(px(24.0))
                                        .h(px(24.0))
                                        .rounded(px(3.0))
                                        .bg(rgb_u32(c))
                                        .border_1()
                                        .border_color(border_subtle())
                                        .cursor_pointer()
                                        .hover(|s| s.border_color(text_primary()))
                                        .flex()
                                        .items_center()
                                        .justify_center()
                                        .text_size(px(8.0))
                                        .font_family(mono_font())
                                        .text_color(rgba(0x0b0e14aa))
                                        .child(format!("{:02}", i + 1))
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            let brush = this.rgb_brush_color;
                                            let mirror = this.rgb_mirror_mode;
                                            let leds = &mut this.current_slot_mut().led_custom;
                                            leds[i] = brush;
                                            if mirror {
                                                leds[(i + 12) % 24] = brush;
                                            }
                                            this.config.active_theme = LedTheme::Custom;
                                            this.rgb_tab = RgbModeTab::Custom;
                                            this.apply_led_now(cx);
                                        }))
                                })),
                        ),
                ),
        )
}
