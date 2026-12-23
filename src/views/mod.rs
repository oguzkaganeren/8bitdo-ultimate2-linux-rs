pub mod macros;
pub mod mapping;
pub mod motion;
pub mod profiles;
pub mod rgb;
pub mod settings;
pub mod stick;
pub mod trigger;
pub mod vibration;

use crate::model::*;
use crate::protocol::ProfileSlot;
use gpui_kit::*;
use std::cell::Cell;
use std::rc::Rc;

/// Resolves the active neon glow color hex for a profile slot, defaulting to Ice Blue (`#5AC8FA`).
pub fn slot_glow_hex(slot: &ProfileSlot) -> u32 {
    let c = slot.led_dynamic_color & 0x00FF_FFFF;
    if c == 0 {
        0x5ac8fa
    } else {
        c
    }
}

/// Subtle tinted divider line color matching the Map HUD panel aesthetic.
pub fn hud_divider(glow_hex: u32) -> Rgba {
    rgba_with_alpha(glow_hex, 42)
}

/// Elevated gaming HUD panel with dark vertical gradient, glowing 1px border,
/// top luminous hairline accent bar, and subtle tactical corner brackets.
pub fn hud_panel(glow_hex: u32) -> Div {
    hud_panel_styled(rgba_with_alpha(glow_hex, 52), glow_hex, 140)
}

/// Variant of `hud_panel` with a custom border color and top accent highlight
/// (e.g. active profile slot or live macro recording state).
pub fn hud_panel_styled(
    border_col: Rgba,
    top_accent_hex: u32,
    top_peak_alpha: u8,
) -> Div {
    let bracket_color = rgba_with_alpha(top_accent_hex, 48);
    div()
        .relative()
        .overflow_hidden()
        .rounded(px(4.0))
        .bg(linear_gradient(
            180.0,
            linear_color_stop(rgba(0x10192be0), 0.0),
            linear_color_stop(rgba(0x0a101ce0), 1.0),
        ))
        .border_1()
        .border_color(border_col)
        // Subtle tactical HUD corner brackets
        .child(
            canvas(
                move |_bounds, _, _| (),
                move |bounds, (), window, _| {
                    let ox = f32::from(bounds.origin.x);
                    let oy = f32::from(bounds.origin.y);
                    let w = f32::from(bounds.size.width);
                    let h = f32::from(bounds.size.height);
                    if w < 24.0 || h < 24.0 {
                        return;
                    }
                    let inset = 3.5f32;
                    let b_len = 9.0f32.min(h * 0.25);
                    for &(cx_b, cy_b, dx, dy) in &[
                        (inset, inset, 1.0, 1.0),
                        (w - inset, inset, -1.0, 1.0),
                        (inset, h - inset, 1.0, -1.0),
                        (w - inset, h - inset, -1.0, -1.0),
                    ] {
                        let mut pb = PathBuilder::stroke(px(1.0));
                        pb.move_to(point(px(ox + cx_b + dx * b_len), px(oy + cy_b)));
                        pb.line_to(point(px(ox + cx_b), px(oy + cy_b)));
                        pb.line_to(point(px(ox + cx_b), px(oy + cy_b + dy * b_len)));
                        if let Ok(path) = pb.build() {
                            window.paint_path(path, bracket_color);
                        }
                    }
                },
            )
            .absolute()
            .inset_0()
            .size_full(),
        )
        // Top glowing hairline accent bar
        .child(
            div()
                .absolute()
                .top(px(0.0))
                .left(px(0.0))
                .w_full()
                .h(px(1.5))
                .bg(linear_gradient(
                    90.0,
                    linear_color_stop(rgba_with_alpha(top_accent_hex, 12), 0.0),
                    linear_color_stop(rgba_with_alpha(top_accent_hex, top_peak_alpha), 0.5),
                )),
        )
}

/// ALL-CAPS micro-header (`10px`, `#64748B`, monospace).
pub fn micro_header(label: impl Into<SharedString>) -> impl IntoElement {
    let text: SharedString = label.into();
    div()
        .text_size(px(10.0))
        .font_family(mono_font())
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(text_muted())
        .child(text)
}

/// Crisp 14x14 thin-stroke (`1.25px`) vector icon for sidebar navigation.
pub fn nav_icon(tab: AppTab, color: Rgba) -> impl IntoElement {
    canvas(
        move |_bounds, _, _| (),
        move |bounds, (), window, _| {
            let ox = f32::from(bounds.origin.x);
            let oy = f32::from(bounds.origin.y);
            let p = |x: f32, y: f32| point(px(ox + x), px(oy + y));

            let stroke = |window: &mut Window, pts: &[(f32, f32)], close: bool| {
                if pts.len() < 2 {
                    return;
                }
                let mut pb = PathBuilder::stroke(px(1.25));
                pb.move_to(p(pts[0].0, pts[0].1));
                for &(x, y) in &pts[1..] {
                    pb.line_to(p(x, y));
                }
                if close {
                    pb.close();
                }
                if let Ok(path) = pb.build() {
                    window.paint_path(path, color);
                }
            };

            let draw_circle = |window: &mut Window, cx: f32, cy: f32, r: f32| {
                let mut pb = PathBuilder::stroke(px(1.25));
                let segs = 16;
                for i in 0..=segs {
                    let a = (i as f32 / segs as f32) * std::f32::consts::TAU;
                    let pt = p(cx + a.cos() * r, cy + a.sin() * r);
                    if i == 0 {
                        pb.move_to(pt);
                    } else {
                        pb.line_to(pt);
                    }
                }
                if let Ok(path) = pb.build() {
                    window.paint_path(path, color);
                }
            };

            match tab {
                AppTab::Mapping => {
                    // Gamepad wireframe outline + D-pad cross + buttons
                    stroke(
                        window,
                        &[
                            (2.0, 4.0),
                            (12.0, 4.0),
                            (13.0, 10.5),
                            (10.5, 11.5),
                            (9.0, 9.0),
                            (5.0, 9.0),
                            (3.5, 11.5),
                            (1.0, 10.5),
                        ],
                        true,
                    );
                    stroke(window, &[(3.5, 6.5), (6.0, 6.5)], false);
                    stroke(window, &[(4.75, 5.25), (4.75, 7.75)], false);
                    stroke(window, &[(9.5, 6.0), (10.5, 6.0)], false);
                    stroke(window, &[(8.5, 7.2), (9.5, 7.2)], false);
                }
                AppTab::Macros => {
                    // Sequential timeline nodes
                    stroke(window, &[(1.5, 5.0), (4.5, 5.0), (4.5, 9.0), (1.5, 9.0)], true);
                    stroke(window, &[(4.5, 7.0), (7.5, 7.0)], false);
                    stroke(window, &[(7.5, 5.0), (10.5, 5.0), (10.5, 9.0), (7.5, 9.0)], true);
                    stroke(window, &[(10.5, 7.0), (13.0, 7.0)], false);
                }
                AppTab::Stick => {
                    // Crosshair radar circle
                    draw_circle(window, 7.0, 7.0, 5.2);
                    stroke(window, &[(7.0, 1.8), (7.0, 12.2)], false);
                    stroke(window, &[(1.8, 7.0), (12.2, 7.0)], false);
                    draw_circle(window, 7.0, 7.0, 1.8);
                }
                AppTab::Trigger => {
                    // Dual vertical travel rails with handles
                    stroke(window, &[(3.0, 2.0), (5.5, 2.0), (5.5, 12.0), (3.0, 12.0)], true);
                    stroke(window, &[(8.5, 2.0), (11.0, 2.0), (11.0, 12.0), (8.5, 12.0)], true);
                    stroke(window, &[(2.0, 6.0), (6.5, 6.0)], false);
                    stroke(window, &[(7.5, 8.5), (12.0, 8.5)], false);
                }
                AppTab::Vibration => {
                    // Center motor core + vibration waves
                    stroke(window, &[(5.5, 4.0), (8.5, 4.0), (8.5, 10.0), (5.5, 10.0)], true);
                    stroke(window, &[(3.2, 4.5), (2.2, 7.0), (3.2, 9.5)], false);
                    stroke(window, &[(10.8, 4.5), (11.8, 7.0), (10.8, 9.5)], false);
                }
                AppTab::Rgb => {
                    // Concentric fire ring
                    draw_circle(window, 7.0, 7.0, 5.2);
                    draw_circle(window, 7.0, 7.0, 2.4);
                }
                AppTab::Motion => {
                    // Dual sparkline waveform
                    stroke(
                        window,
                        &[
                            (1.0, 7.0),
                            (3.5, 7.0),
                            (5.0, 3.0),
                            (7.0, 11.0),
                            (9.0, 5.0),
                            (10.5, 7.0),
                            (13.0, 7.0),
                        ],
                        false,
                    );
                }
                AppTab::Profiles => {
                    // Stacked slot layers
                    stroke(window, &[(2.0, 3.0), (12.0, 3.0)], false);
                    stroke(window, &[(2.0, 7.0), (12.0, 7.0)], false);
                    stroke(window, &[(2.0, 11.0), (12.0, 11.0)], false);
                    stroke(window, &[(2.0, 3.0), (2.0, 11.0)], false);
                }
                AppTab::Settings => {
                    // Hardware chip / diagnostic module
                    stroke(window, &[(3.5, 3.5), (10.5, 3.5), (10.5, 10.5), (3.5, 10.5)], true);
                    stroke(window, &[(5.5, 1.5), (5.5, 3.5)], false);
                    stroke(window, &[(8.5, 1.5), (8.5, 3.5)], false);
                    stroke(window, &[(5.5, 10.5), (5.5, 12.5)], false);
                    stroke(window, &[(8.5, 10.5), (8.5, 12.5)], false);
                    stroke(window, &[(1.5, 5.5), (3.5, 5.5)], false);
                    stroke(window, &[(1.5, 8.5), (3.5, 8.5)], false);
                    stroke(window, &[(10.5, 5.5), (12.5, 5.5)], false);
                    stroke(window, &[(10.5, 8.5), (12.5, 8.5)], false);
                }
            }
        },
    )
    .w(px(14.0))
    .h(px(14.0))
    .flex_shrink_0()
}

/// Reusable compact labeled horizontal slider built with sharp technical primitives.
#[allow(clippy::too_many_arguments)]
pub fn slider_bar(
    id: &'static str,
    label: impl Into<SharedString>,
    value: u32,
    min: u32,
    max: u32,
    value_text: impl Into<SharedString>,
    on_dec: impl Fn(&mut Window, &mut App) + 'static,
    on_inc: impl Fn(&mut Window, &mut App) + 'static,
) -> impl IntoElement {
    let range = max.saturating_sub(min).max(1) as f32;
    let pct = ((value.saturating_sub(min)) as f32 / range).clamp(0.0, 1.0);
    let label_str: SharedString = label.into();
    let val_str: SharedString = value_text.into();
    let dec_id: SharedString = format!("{id}-dec").into();
    let inc_id: SharedString = format!("{id}-inc").into();
    let track_id: SharedString = format!("{id}-track").into();
    let bounds_cell: Rc<Cell<Bounds<Pixels>>> = Rc::new(Cell::new(Bounds::default()));
    let bounds_for_canvas = Rc::clone(&bounds_cell);
    let on_dec = Rc::new(on_dec);
    let on_inc = Rc::new(on_inc);
    let on_dec_track = Rc::clone(&on_dec);
    let on_inc_track = Rc::clone(&on_inc);

    div()
        .flex()
        .flex_col()
        .gap(px(5.0))
        .w_full()
        .child(
            div()
                .flex()
                .flex_row()
                .justify_between()
                .items_center()
                .child(div().text_xs().text_color(text_secondary()).child(label_str))
                .child(
                    div()
                        .text_xs()
                        .font_family(mono_font())
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(accent_blue())
                        .child(val_str),
                ),
        )
        .child(
            div()
                .flex()
                .flex_row()
                .items_center()
                .gap(px(6.0))
                .child(
                    div()
                        .id(dec_id)
                        .w(px(22.0))
                        .h(px(22.0))
                        .rounded(px(2.0))
                        .bg(bg_control())
                        .border_1()
                        .border_color(border_keycap())
                        .flex()
                        .items_center()
                        .justify_center()
                        .cursor_pointer()
                        .hover(|s| s.bg(bg_card_hover()).border_color(accent_blue()))
                        .text_xs()
                        .font_family(mono_font())
                        .text_color(text_primary())
                        .child("-")
                        .on_click(move |_, window, cx| on_dec(window, cx)),
                )
                .child(
                    div()
                        .id(track_id)
                        .flex_1()
                        .h(px(14.0))
                        .flex()
                        .items_center()
                        .cursor_pointer()
                        .relative()
                        .on_mouse_down(MouseButton::Left, move |ev, window, cx| {
                            let b = bounds_cell.get();
                            let w = f32::from(b.size.width).max(1.0);
                            let rel_x = (f32::from(ev.position.x) - f32::from(b.origin.x)) / w;
                            if rel_x < pct {
                                on_dec_track(window, cx);
                            } else {
                                on_inc_track(window, cx);
                            }
                        })
                        .child(
                            div()
                                .w_full()
                                .h(px(6.0))
                                .rounded(px(2.0))
                                .bg(bg_control())
                                .border_1()
                                .border_color(border_subtle())
                                .relative()
                                .overflow_hidden()
                                .child(
                                    div()
                                        .h_full()
                                        .bg(accent_blue())
                                        .w(relative(pct)),
                                ),
                        )
                        .child(
                            canvas(
                                move |bounds, _, _| {
                                    bounds_for_canvas.set(bounds);
                                },
                                |_, (), _, _| {},
                            )
                            .absolute()
                            .size_full(),
                        ),
                )
                .child(
                    div()
                        .id(inc_id)
                        .w(px(22.0))
                        .h(px(22.0))
                        .rounded(px(2.0))
                        .bg(bg_control())
                        .border_1()
                        .border_color(border_keycap())
                        .flex()
                        .items_center()
                        .justify_center()
                        .cursor_pointer()
                        .hover(|s| s.bg(bg_card_hover()).border_color(accent_blue()))
                        .text_xs()
                        .font_family(mono_font())
                        .text_color(text_primary())
                        .child("+")
                        .on_click(move |_, window, cx| on_inc(window, cx)),
                ),
        )
}

/// Direct-scrubbing horizontal slider: clicking anywhere on the track sets the exact value.
pub fn slider_bar_scrub(
    id: &'static str,
    label: impl Into<SharedString>,
    value: u32,
    min: u32,
    max: u32,
    value_text: impl Into<SharedString>,
    on_set: impl Fn(u32, &mut Window, &mut App) + 'static,
) -> impl IntoElement {
    let range = max.saturating_sub(min).max(1) as f32;
    let pct = ((value.saturating_sub(min)) as f32 / range).clamp(0.0, 1.0);
    let label_str: SharedString = label.into();
    let val_str: SharedString = value_text.into();
    let track_id: SharedString = format!("{id}-scrub").into();
    let bounds_cell: Rc<Cell<Bounds<Pixels>>> = Rc::new(Cell::new(Bounds::default()));
    let bounds_for_canvas = Rc::clone(&bounds_cell);
    let on_set = Rc::new(on_set);
    let on_set_track = Rc::clone(&on_set);

    div()
        .flex()
        .flex_col()
        .gap(px(4.0))
        .w_full()
        .child(
            div()
                .flex()
                .flex_row()
                .justify_between()
                .items_center()
                .child(div().text_xs().text_color(text_secondary()).child(label_str))
                .child(
                    div()
                        .text_xs()
                        .font_family(mono_font())
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(accent_blue())
                        .child(val_str),
                ),
        )
        .child(
            div()
                .id(track_id)
                .w_full()
                .h(px(14.0))
                .flex()
                .items_center()
                .cursor_pointer()
                .relative()
                .on_mouse_down(MouseButton::Left, move |ev, window, cx| {
                    let b = bounds_cell.get();
                    let w = f32::from(b.size.width).max(1.0);
                    let ratio = ((f32::from(ev.position.x) - f32::from(b.origin.x)) / w)
                        .clamp(0.0, 1.0);
                    let next = min + (ratio * range).round() as u32;
                    on_set_track(next.clamp(min, max), window, cx);
                })
                .child(
                    div()
                        .w_full()
                        .h(px(6.0))
                        .rounded(px(2.0))
                        .bg(bg_control())
                        .border_1()
                        .border_color(border_subtle())
                        .relative()
                        .overflow_hidden()
                        .child(div().h_full().bg(accent_blue()).w(relative(pct))),
                )
                .child(
                    canvas(
                        move |bounds, _, _| {
                            bounds_for_canvas.set(bounds);
                        },
                        |_, (), _, _| {},
                    )
                    .absolute()
                    .size_full(),
                ),
        )
}

/// Compact technical toggle row with sharp 2px-3px corners and 1px hairline border.
pub fn toggle_row(
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    checked: bool,
    on_toggle: impl Fn(&mut Window, &mut App) + 'static,
) -> impl IntoElement {
    let label_str: SharedString = label.into();
    div()
        .id(id.into())
        .flex()
        .flex_row()
        .items_center()
        .justify_between()
        .w_full()
        .py(px(4.0))
        .cursor_pointer()
        .child(div().text_xs().text_color(text_primary()).child(label_str))
        .child(
            div()
                .w(px(34.0))
                .h(px(18.0))
                .rounded(px(3.0))
                .bg(if checked { accent_blue_dim() } else { bg_control() })
                .border_1()
                .border_color(if checked { accent_blue() } else { border_subtle() })
                .p(px(2.0))
                .flex()
                .items_center()
                .justify_start()
                .child(
                    div()
                        .w(px(12.0))
                        .h(px(12.0))
                        .rounded(px(2.0))
                        .bg(if checked { accent_blue() } else { text_muted() })
                        .ml(if checked { px(16.0) } else { px(0.0) }),
                ),
        )
        .on_click(move |_, window, cx| on_toggle(window, cx))
}
