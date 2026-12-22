use crate::app::UltimateApp;
use crate::model::*;
use crate::protocol::{format_keycode, MacroStep};
use crate::views::micro_header;
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::*;

fn step_button_label(bits: u16) -> &'static str {
    match bits {
        0x2000 => "A",
        0x1000 => "B",
        0x0010 => "X",
        0x0020 => "Y",
        0x0400 => "LB",
        0x0800 => "RB",
        0x4000 => "LT",
        0x8000 => "RT",
        0x0002 => "L3",
        0x0004 => "R3",
        0x0200 => "UP",
        0x0100 => "DN",
        0x0080 => "LT",
        0x0040 => "RT",
        _ => "KEY",
    }
}

pub fn render(app: &UltimateApp, cx: &mut Context<UltimateApp>) -> impl IntoElement {
    let slot = app.current_slot();
    let sel_macro = app.selected_macro.min(3);
    let mac = &slot.macros[sel_macro];
    let uniform = mac.uniform_interval;
    let uniform_ms = mac.uniform_ms;
    let is_loop = mac.cycles_num == u32::MAX;
    let mode_label = if is_loop {
        "Loop"
    } else if mac.cycles_num > 1 {
        "Repeat (3x)"
    } else {
        "Single"
    };

    div()
        .flex()
        .flex_row()
        .gap(px(12.0))
        .w_full()
        .max_w(px(960.0))
        .mx_auto()
        // Left column: 4 macro slots
        .child(
            div()
                .w(px(210.0))
                .p(px(12.0))
                .rounded(px(4.0))
                .bg(bg_card())
                .border_1()
                .border_color(border_subtle())
                .flex()
                .flex_col()
                .gap(px(6.0))
                .child(
                    div()
                        .pb(px(6.0))
                        .border_b_1()
                        .border_color(border_subtle())
                        .child(micro_header("MACRO SLOTS (4 MAX)")),
                )
                .children((0..4usize).map(|idx| {
                    let m = &slot.macros[idx];
                    let active = idx == sel_macro;
                    let title = if m.name.trim().is_empty() {
                        format!("Macro {}", idx + 1)
                    } else {
                        m.name.clone()
                    };
                    div()
                        .id(("macro-slot", idx))
                        .px(px(10.0))
                        .py(px(8.0))
                        .rounded(px(3.0))
                        .bg(if active { accent_blue_dim() } else { bg_control() })
                        .border_1()
                        .border_color(if active { accent_blue() } else { border_subtle() })
                        .cursor_pointer()
                        .hover(|s| s.border_color(accent_blue()))
                        .flex()
                        .flex_col()
                        .gap(px(2.0))
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.selected_macro = idx;
                            cx.notify();
                        }))
                        .child(
                            div()
                                .text_xs()
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(if active { accent_blue() } else { text_primary() })
                                .child(title),
                        )
                        .child(
                            div()
                                .text_size(px(10.0))
                                .font_family(mono_font())
                                .text_color(text_muted())
                                .child(format!(
                                    "{} STEPS | {}",
                                    m.steps.len(),
                                    format_keycode(m.key_map)
                                )),
                        )
                })),
        )
        // Right sequencer bento panel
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
                        .pb(px(8.0))
                        .border_b_1()
                        .border_color(border_subtle())
                        .child(
                            div()
                                .flex()
                                .flex_row()
                                .items_center()
                                .gap(px(10.0))
                                .child(
                                    div()
                                        .id("macro-mode-btn")
                                        .h(px(24.0))
                                        .px(px(9.0))
                                        .rounded(px(2.0))
                                        .bg(bg_control())
                                        .border_1()
                                        .border_color(border_subtle())
                                        .cursor_pointer()
                                        .hover(|s| s.border_color(accent_blue()))
                                        .flex()
                                        .items_center()
                                        .text_size(px(11.0))
                                        .font_family(mono_font())
                                        .text_color(accent_blue())
                                        .child(format!("MODE: {mode_label}"))
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            let m = &mut this.current_slot_mut().macros[sel_macro];
                                            m.cycles_num = match m.cycles_num {
                                                1 => 3,
                                                n if n != u32::MAX => u32::MAX,
                                                _ => 1,
                                            };
                                            this.mark_dirty(cx);
                                        })),
                                )
                                .child(
                                    div()
                                        .id("macro-uniform-toggle")
                                        .flex()
                                        .flex_row()
                                        .items_center()
                                        .gap(px(6.0))
                                        .cursor_pointer()
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            let m = &mut this.current_slot_mut().macros[sel_macro];
                                            m.uniform_interval = !m.uniform_interval;
                                            this.mark_dirty(cx);
                                        }))
                                        .child(
                                            div()
                                                .w(px(14.0))
                                                .h(px(14.0))
                                                .rounded(px(2.0))
                                                .bg(if uniform {
                                                    accent_blue()
                                                } else {
                                                    bg_control()
                                                })
                                                .border_1()
                                                .border_color(if uniform {
                                                    accent_blue()
                                                } else {
                                                    border_subtle()
                                                })
                                                .flex()
                                                .items_center()
                                                .justify_center()
                                                .text_size(px(10.0))
                                                .font_weight(FontWeight::BOLD)
                                                .text_color(bg_main())
                                                .child(if uniform { "x" } else { "" }),
                                        )
                                        .child(
                                            div()
                                                .text_xs()
                                                .font_family(mono_font())
                                                .text_color(text_secondary())
                                                .child(format!("Uniform interval: {uniform_ms} ms")),
                                        ),
                                ),
                        )
                        .child(
                            div()
                                .id("macro-clear")
                                .h(px(24.0))
                                .px(px(9.0))
                                .rounded(px(2.0))
                                .bg(bg_control())
                                .border_1()
                                .border_color(border_subtle())
                                .cursor_pointer()
                                .hover(|s| s.border_color(accent_red()).text_color(text_primary()))
                                .flex()
                                .items_center()
                                .text_size(px(10.0))
                                .font_family(mono_font())
                                .text_color(text_secondary())
                                .child("CLEAR STEPS")
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.current_slot_mut().macros[sel_macro].steps.clear();
                                    this.mark_dirty(cx);
                                })),
                        ),
                )
                // Step sequence chain
                .child(
                    div()
                        .min_h(px(150.0))
                        .p(px(12.0))
                        .rounded(px(3.0))
                        .bg(bg_main())
                        .border_1()
                        .border_color(border_subtle())
                        .flex()
                        .flex_row()
                        .flex_wrap()
                        .items_center()
                        .gap_y(px(12.0))
                        .when(mac.steps.is_empty(), |el| {
                            el.child(
                                div()
                                    .text_xs()
                                    .font_family(mono_font())
                                    .text_color(text_muted())
                                    .child("No macro steps recorded. Append inputs from the keycap bar below."),
                            )
                        })
                        .children(mac.steps.iter().enumerate().map(|(i, step)| {
                            let ms = if uniform { uniform_ms } else { step.duration_ms };
                            let is_last = i + 1 == mac.steps.len();
                            div()
                                .flex()
                                .flex_row()
                                .items_center()
                                .child(
                                    div()
                                        .id(("mstep", i))
                                        .min_w(px(34.0))
                                        .h(px(28.0))
                                        .px(px(8.0))
                                        .rounded(px(2.0))
                                        .bg(accent_blue())
                                        .border_1()
                                        .border_color(accent_blue())
                                        .flex()
                                        .items_center()
                                        .justify_center()
                                        .text_xs()
                                        .font_family(mono_font())
                                        .font_weight(FontWeight::BOLD)
                                        .text_color(bg_main())
                                        .cursor_pointer()
                                        .hover(|s| s.bg(accent_red()).border_color(accent_red()))
                                        .child(step_button_label(step.buttons))
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            let steps =
                                                &mut this.current_slot_mut().macros[sel_macro].steps;
                                            if i < steps.len() {
                                                steps.remove(i);
                                                this.mark_dirty(cx);
                                            }
                                        })),
                                )
                                .when(!is_last, |el| {
                                    el.child(
                                        div()
                                            .flex()
                                            .flex_col()
                                            .items_center()
                                            .w(px(42.0))
                                            .child(
                                                div()
                                                    .text_size(px(9.0))
                                                    .font_family(mono_font())
                                                    .text_color(text_secondary())
                                                    .child(format!("{ms}ms")),
                                            )
                                            .child(
                                                div()
                                                    .w(px(34.0))
                                                    .h(px(1.0))
                                                    .bg(border_controller()),
                                            ),
                                    )
                                })
                        })),
                )
                // Quick append keycap bar
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(6.0))
                        .child(micro_header("APPEND STEP (CLICK NODE ABOVE TO REMOVE)"))
                        .child(
                            div()
                                .flex()
                                .flex_row()
                                .flex_wrap()
                                .gap(px(4.0))
                                .children(
                                    [
                                        ("A", 0x2000u16),
                                        ("B", 0x1000),
                                        ("X", 0x0010),
                                        ("Y", 0x0020),
                                        ("LB", 0x0400),
                                        ("RB", 0x0800),
                                        ("LT", 0x4000),
                                        ("RT", 0x8000),
                                        ("UP", 0x0200),
                                        ("DN", 0x0100),
                                        ("LF", 0x0080),
                                        ("RG", 0x0040),
                                    ]
                                    .into_iter()
                                    .enumerate()
                                    .map(|(i, (lbl, bit))| {
                                        div()
                                            .id(("append-m", i))
                                            .h(px(26.0))
                                            .px(px(9.0))
                                            .rounded(px(2.0))
                                            .bg(bg_control())
                                            .border_1()
                                            .border_color(border_keycap())
                                            .cursor_pointer()
                                            .hover(|s| s.border_color(accent_blue()))
                                            .flex()
                                            .items_center()
                                            .text_size(px(11.0))
                                            .font_family(mono_font())
                                            .text_color(text_primary())
                                            .child(format!("+{lbl}"))
                                            .on_click(cx.listener(move |this, _, _, cx| {
                                                let m = &mut this.current_slot_mut().macros
                                                    [sel_macro];
                                                if m.steps.len() < 200 {
                                                    m.steps.push(MacroStep {
                                                        duration_ms: 50,
                                                        buttons: bit,
                                                        ..Default::default()
                                                    });
                                                    this.mark_dirty(cx);
                                                }
                                            }))
                                    }),
                                ),
                        ),
                ),
        )
}
