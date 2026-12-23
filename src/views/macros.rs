use crate::app::UltimateApp;
use crate::model::*;
use crate::protocol::{format_keycode, MacroStep, COMBO_BITS};
use crate::views::micro_header;
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::*;

const MACRO_TRIGGER_KEYS: &[(&str, u32)] = &[
    ("None", 0x0000_0000),
    ("P1 (PR)", 0x0200_0000),
    ("P2 (PL)", 0x0400_0000),
    ("P3 (L4)", 0x0020_0000),
    ("P4 (R4)", 0x4000_0000),
    ("LB", 0x0000_0400),
    ("RB", 0x0000_0800),
    ("L3", 0x0000_0002),
    ("R3", 0x0000_0004),
];

fn step_button_label(bits: u16) -> String {
    match bits {
        0x2000 => "A".into(),
        0x1000 => "B".into(),
        0x0010 => "X".into(),
        0x0020 => "Y".into(),
        0x0400 => "LB".into(),
        0x0800 => "RB".into(),
        0x4000 => "LT".into(),
        0x8000 => "RT".into(),
        0x0002 => "L3".into(),
        0x0004 => "R3".into(),
        0x0200 => "UP".into(),
        0x0100 => "DN".into(),
        0x0080 => "LF".into(),
        0x0040 => "RG".into(),
        0x0008 => "VW".into(),
        0x0001 => "MN".into(),
        other => {
            let mut parts = Vec::new();
            for &(name, bit) in COMBO_BITS {
                if (other as u32 & bit) != 0 {
                    let short = match name {
                        "Up" => "UP",
                        "Down" => "DN",
                        "Left" => "LF",
                        "Right" => "RG",
                        "Select" => "VW",
                        "Start" => "MN",
                        s => s,
                    };
                    parts.push(short);
                }
            }
            if parts.is_empty() {
                "KEY".into()
            } else {
                parts.join("+")
            }
        }
    }
}

pub fn render(app: &UltimateApp, cx: &mut Context<UltimateApp>) -> impl IntoElement {
    let slot = app.current_slot();
    let sel_macro = app.selected_macro.min(3);
    let mac = &slot.macros[sel_macro];
    let uniform = mac.uniform_interval;
    let uniform_ms = mac.uniform_ms;
    let trigger_key = mac.key_map;
    let recording = app.recording_macro;
    let sel_step = app
        .selected_macro_step
        .filter(|&i| i < mac.steps.len());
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
                            this.selected_macro_step = None;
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
                // Top toolbar: Mode, Uniform interval (+/-), Live Record, Clear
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
                                .gap(px(8.0))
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
                                        .gap(px(5.0))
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
                                                .child(format!("Uniform {uniform_ms}ms")),
                                        ),
                                )
                                .child(
                                    div()
                                        .id("macro-uniform-dec")
                                        .w(px(20.0))
                                        .h(px(20.0))
                                        .rounded(px(2.0))
                                        .bg(bg_control())
                                        .border_1()
                                        .border_color(border_keycap())
                                        .cursor_pointer()
                                        .hover(|s| s.border_color(accent_blue()))
                                        .flex()
                                        .items_center()
                                        .justify_center()
                                        .text_xs()
                                        .font_family(mono_font())
                                        .child("-")
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            let m = &mut this.current_slot_mut().macros[sel_macro];
                                            m.uniform_ms = m.uniform_ms.saturating_sub(10).max(10);
                                            m.interval_ms = m.uniform_ms as u32;
                                            this.mark_dirty(cx);
                                        })),
                                )
                                .child(
                                    div()
                                        .id("macro-uniform-inc")
                                        .w(px(20.0))
                                        .h(px(20.0))
                                        .rounded(px(2.0))
                                        .bg(bg_control())
                                        .border_1()
                                        .border_color(border_keycap())
                                        .cursor_pointer()
                                        .hover(|s| s.border_color(accent_blue()))
                                        .flex()
                                        .items_center()
                                        .justify_center()
                                        .text_xs()
                                        .font_family(mono_font())
                                        .child("+")
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            let m = &mut this.current_slot_mut().macros[sel_macro];
                                            m.uniform_ms = (m.uniform_ms + 10).min(2000);
                                            m.interval_ms = m.uniform_ms as u32;
                                            this.mark_dirty(cx);
                                        })),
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
                                        .id("macro-live-record")
                                        .h(px(24.0))
                                        .px(px(9.0))
                                        .rounded(px(2.0))
                                        .bg(if recording {
                                            accent_red()
                                        } else {
                                            bg_control()
                                        })
                                        .border_1()
                                        .border_color(if recording {
                                            accent_red()
                                        } else {
                                            border_subtle()
                                        })
                                        .cursor_pointer()
                                        .hover(|s| s.border_color(accent_red()))
                                        .flex()
                                        .items_center()
                                        .text_size(px(10.0))
                                        .font_family(mono_font())
                                        .font_weight(FontWeight::BOLD)
                                        .text_color(if recording {
                                            bg_main()
                                        } else {
                                            text_primary()
                                        })
                                        .child(if recording { "● STOP REC" } else { "● LIVE REC" })
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            this.toggle_macro_recording(cx);
                                        })),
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
                                        .hover(|s| {
                                            s.border_color(accent_red()).text_color(text_primary())
                                        })
                                        .flex()
                                        .items_center()
                                        .text_size(px(10.0))
                                        .font_family(mono_font())
                                        .text_color(text_secondary())
                                        .child("CLEAR")
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            this.current_slot_mut().macros[sel_macro].steps.clear();
                                            this.selected_macro_step = None;
                                            this.mark_dirty(cx);
                                        })),
                                ),
                        ),
                )
                // Trigger key assignment row
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap(px(6.0))
                        .flex_wrap()
                        .child(micro_header("TRIGGER KEY:"))
                        .children(MACRO_TRIGGER_KEYS.iter().enumerate().map(|(i, &(lbl, code))| {
                            let active = trigger_key == code;
                            div()
                                .id(("macro-trig-key", i))
                                .h(px(22.0))
                                .px(px(7.0))
                                .rounded(px(2.0))
                                .bg(if active { accent_blue() } else { bg_control() })
                                .border_1()
                                .border_color(if active { accent_blue() } else { border_keycap() })
                                .cursor_pointer()
                                .hover(|s| s.border_color(accent_blue()))
                                .flex()
                                .items_center()
                                .text_size(px(10.0))
                                .font_family(mono_font())
                                .font_weight(if active {
                                    FontWeight::BOLD
                                } else {
                                    FontWeight::NORMAL
                                })
                                .text_color(if active { bg_main() } else { text_secondary() })
                                .child(lbl)
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.current_slot_mut().macros[sel_macro].key_map = code;
                                    this.mark_dirty(cx);
                                }))
                        })),
                )
                // Step sequence chain
                .child(
                    div()
                        .min_h(px(136.0))
                        .p(px(12.0))
                        .rounded(px(3.0))
                        .bg(bg_main())
                        .border_1()
                        .border_color(if recording {
                            accent_red()
                        } else {
                            border_subtle()
                        })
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
                                    .child(if recording {
                                        "Listening... Press buttons on your controller to record steps."
                                    } else {
                                        "No macro steps recorded. Use LIVE REC or append inputs below."
                                    }),
                            )
                        })
                        .children(mac.steps.iter().enumerate().map(|(i, step)| {
                            let ms = if uniform { uniform_ms } else { step.duration_ms };
                            let is_last = i + 1 == mac.steps.len();
                            let is_sel = sel_step == Some(i);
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
                                        .bg(if is_sel {
                                            accent_amber()
                                        } else {
                                            accent_blue()
                                        })
                                        .border_1()
                                        .border_color(if is_sel {
                                            accent_amber()
                                        } else {
                                            accent_blue()
                                        })
                                        .flex()
                                        .items_center()
                                        .justify_center()
                                        .text_xs()
                                        .font_family(mono_font())
                                        .font_weight(FontWeight::BOLD)
                                        .text_color(bg_main())
                                        .cursor_pointer()
                                        .child(step_button_label(step.buttons))
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            this.selected_macro_step = Some(i);
                                            cx.notify();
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
                // Selected step timing & delete inspector
                .when_some(sel_step, |el, step_idx| {
                    let step = &mac.steps[step_idx];
                    let dur = step.duration_ms;
                    let lbl = step_button_label(step.buttons);
                    el.child(
                        div()
                            .px(px(10.0))
                            .py(px(7.0))
                            .rounded(px(3.0))
                            .bg(bg_control())
                            .border_1()
                            .border_color(accent_amber())
                            .flex()
                            .flex_row()
                            .justify_between()
                            .items_center()
                            .child(
                                div()
                                    .flex()
                                    .flex_row()
                                    .items_center()
                                    .gap(px(8.0))
                                    .child(
                                        div()
                                            .text_xs()
                                            .font_family(mono_font())
                                            .font_weight(FontWeight::BOLD)
                                            .text_color(accent_amber())
                                            .child(format!("STEP #{} [{}]", step_idx + 1, lbl)),
                                    )
                                    .child(
                                        div()
                                            .text_xs()
                                            .font_family(mono_font())
                                            .text_color(text_secondary())
                                            .child(format!("Duration: {dur} ms")),
                                    )
                                    .child(
                                        div()
                                            .id("step-dur-dec")
                                            .px(px(7.0))
                                            .py(px(2.0))
                                            .rounded(px(2.0))
                                            .bg(bg_card())
                                            .border_1()
                                            .border_color(border_keycap())
                                            .cursor_pointer()
                                            .hover(|s| s.border_color(accent_blue()))
                                            .text_xs()
                                            .font_family(mono_font())
                                            .child("-10ms")
                                            .on_click(cx.listener(move |this, _, _, cx| {
                                                let steps = &mut this.current_slot_mut().macros
                                                    [sel_macro]
                                                    .steps;
                                                if let Some(st) = steps.get_mut(step_idx) {
                                                    st.duration_ms =
                                                        st.duration_ms.saturating_sub(10).max(10);
                                                    this.mark_dirty(cx);
                                                }
                                            })),
                                    )
                                    .child(
                                        div()
                                            .id("step-dur-inc")
                                            .px(px(7.0))
                                            .py(px(2.0))
                                            .rounded(px(2.0))
                                            .bg(bg_card())
                                            .border_1()
                                            .border_color(border_keycap())
                                            .cursor_pointer()
                                            .hover(|s| s.border_color(accent_blue()))
                                            .text_xs()
                                            .font_family(mono_font())
                                            .child("+10ms")
                                            .on_click(cx.listener(move |this, _, _, cx| {
                                                let steps = &mut this.current_slot_mut().macros
                                                    [sel_macro]
                                                    .steps;
                                                if let Some(st) = steps.get_mut(step_idx) {
                                                    st.duration_ms =
                                                        (st.duration_ms + 10).min(5000);
                                                    this.mark_dirty(cx);
                                                }
                                            })),
                                    ),
                            )
                            .child(
                                div()
                                    .flex()
                                    .flex_row()
                                    .items_center()
                                    .gap(px(5.0))
                                    .child(
                                        div()
                                            .id("step-move-left")
                                            .px(px(7.0))
                                            .py(px(3.0))
                                            .rounded(px(2.0))
                                            .bg(bg_card())
                                            .border_1()
                                            .border_color(border_keycap())
                                            .cursor_pointer()
                                            .hover(|s| s.border_color(accent_blue()))
                                            .text_size(px(10.0))
                                            .font_family(mono_font())
                                            .text_color(text_primary())
                                            .child("◀")
                                            .on_click(cx.listener(move |this, _, _, cx| {
                                                let steps = &mut this.current_slot_mut().macros
                                                    [sel_macro]
                                                    .steps;
                                                if step_idx > 0 && step_idx < steps.len() {
                                                    steps.swap(step_idx - 1, step_idx);
                                                    this.selected_macro_step = Some(step_idx - 1);
                                                    this.mark_dirty(cx);
                                                }
                                            })),
                                    )
                                    .child(
                                        div()
                                            .id("step-move-right")
                                            .px(px(7.0))
                                            .py(px(3.0))
                                            .rounded(px(2.0))
                                            .bg(bg_card())
                                            .border_1()
                                            .border_color(border_keycap())
                                            .cursor_pointer()
                                            .hover(|s| s.border_color(accent_blue()))
                                            .text_size(px(10.0))
                                            .font_family(mono_font())
                                            .text_color(text_primary())
                                            .child("▶")
                                            .on_click(cx.listener(move |this, _, _, cx| {
                                                let steps = &mut this.current_slot_mut().macros
                                                    [sel_macro]
                                                    .steps;
                                                if step_idx + 1 < steps.len() {
                                                    steps.swap(step_idx, step_idx + 1);
                                                    this.selected_macro_step = Some(step_idx + 1);
                                                    this.mark_dirty(cx);
                                                }
                                            })),
                                    )
                                    .child(
                                        div()
                                            .id("step-dup-btn")
                                            .px(px(7.0))
                                            .py(px(3.0))
                                            .rounded(px(2.0))
                                            .bg(bg_card())
                                            .border_1()
                                            .border_color(border_keycap())
                                            .cursor_pointer()
                                            .hover(|s| s.border_color(accent_blue()))
                                            .text_size(px(10.0))
                                            .font_family(mono_font())
                                            .text_color(accent_blue())
                                            .child("DUP")
                                            .on_click(cx.listener(move |this, _, _, cx| {
                                                let steps = &mut this.current_slot_mut().macros
                                                    [sel_macro]
                                                    .steps;
                                                if step_idx < steps.len() && steps.len() < 200 {
                                                    let cloned = steps[step_idx].clone();
                                                    steps.insert(step_idx + 1, cloned);
                                                    this.selected_macro_step = Some(step_idx + 1);
                                                    this.mark_dirty(cx);
                                                }
                                            })),
                                    )
                                    .child(
                                        div()
                                            .id("step-delete-btn")
                                            .px(px(8.0))
                                            .py(px(3.0))
                                            .rounded(px(2.0))
                                            .bg(rgb(0x2a1418))
                                            .border_1()
                                            .border_color(accent_red())
                                            .cursor_pointer()
                                            .text_size(px(10.0))
                                            .font_family(mono_font())
                                            .font_weight(FontWeight::BOLD)
                                            .text_color(accent_red())
                                            .child("DELETE")
                                            .on_click(cx.listener(move |this, _, _, cx| {
                                                let steps = &mut this.current_slot_mut().macros
                                                    [sel_macro]
                                                    .steps;
                                                if step_idx < steps.len() {
                                                    steps.remove(step_idx);
                                                    this.selected_macro_step = None;
                                                    this.mark_dirty(cx);
                                                }
                                            })),
                                    ),
                            ),
                    )
                })
                // Quick append keycap bar
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(6.0))
                        .child(micro_header("APPEND STEP (CLICK A NODE ABOVE TO EDIT TIMING OR DELETE)"))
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
                                        ("L3", 0x0002),
                                        ("R3", 0x0004),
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
                                                    let dur = if m.uniform_interval {
                                                        m.uniform_ms
                                                    } else {
                                                        50
                                                    };
                                                    m.steps.push(MacroStep {
                                                        duration_ms: dur,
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
