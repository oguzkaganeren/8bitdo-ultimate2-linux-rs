use crate::app::UltimateApp;
use crate::model::*;
use crate::protocol::{format_keycode, MacroRecord, MacroStep, COMBO_BITS};
use crate::views::{hud_divider, hud_panel, hud_panel_styled, micro_header, slot_glow_hex};
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::*;

#[derive(Clone)]
struct DragPaletteButton {
    label: &'static str,
    bits: u16,
    default_ms: u16,
}

#[derive(Clone)]
struct DragTimelineStep {
    index: usize,
    label: String,
}

struct DragChip {
    label: String,
    accent: Rgba,
}

impl Render for DragChip {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .px(px(10.0))
            .py(px(5.0))
            .rounded(px(3.0))
            .bg(bg_card_hover())
            .border_1()
            .border_color(self.accent)
            .text_xs()
            .font_family(mono_font())
            .font_weight(FontWeight::BOLD)
            .text_color(self.accent)
            .child(self.label.clone())
    }
}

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

const PALETTE_GROUPS: &[(&str, &[(&str, u16)])] = &[
    (
        "FACE",
        &[("A", 0x2000), ("B", 0x1000), ("X", 0x0010), ("Y", 0x0020)],
    ),
    (
        "SHOULDERS",
        &[
            ("LB", 0x0400),
            ("RB", 0x0800),
            ("LT", 0x4000),
            ("RT", 0x8000),
        ],
    ),
    (
        "D-PAD",
        &[
            ("↑", 0x0200),
            ("↓", 0x0100),
            ("←", 0x0080),
            ("→", 0x0040),
        ],
    ),
    (
        "STICKS & MENU",
        &[
            ("L3", 0x0002),
            ("R3", 0x0004),
            ("VW", 0x0008),
            ("MN", 0x0001),
        ],
    ),
];

fn step_button_label(bits: u16) -> String {
    match bits {
        0 => "WAIT".into(),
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
        0x0200 => "↑".into(),
        0x0100 => "↓".into(),
        0x0080 => "←".into(),
        0x0040 => "→".into(),
        0x0008 => "VW".into(),
        0x0001 => "MN".into(),
        other => {
            let mut parts = Vec::new();
            for &(name, bit) in COMBO_BITS {
                if (other as u32 & bit) != 0 {
                    let short = match name {
                        "Up" => "↑",
                        "Down" => "↓",
                        "Left" => "←",
                        "Right" => "→",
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

fn total_duration_ms(mac: &MacroRecord) -> u32 {
    if mac.uniform_interval {
        (mac.steps.len() as u32) * (mac.uniform_ms as u32)
    } else {
        mac.steps.iter().map(|s| s.duration_ms as u32).sum()
    }
}

fn format_duration(ms: u32) -> String {
    if ms >= 1000 {
        format!("{:.2}s", ms as f32 / 1000.0)
    } else {
        format!("{ms}ms")
    }
}

fn step_badge(num: &'static str, title: &'static str) -> impl IntoElement {
    div()
        .flex()
        .flex_row()
        .items_center()
        .gap(px(6.0))
        .child(
            div()
                .w(px(18.0))
                .h(px(18.0))
                .rounded(px(3.0))
                .bg(accent_blue_dim())
                .border_1()
                .border_color(accent_blue())
                .flex()
                .items_center()
                .justify_center()
                .text_size(px(10.0))
                .font_family(mono_font())
                .font_weight(FontWeight::BOLD)
                .text_color(accent_blue())
                .child(num),
        )
        .child(
            div()
                .text_size(px(11.0))
                .font_family(mono_font())
                .font_weight(FontWeight::BOLD)
                .text_color(text_primary())
                .child(title),
        )
}

pub fn render(app: &UltimateApp, cx: &mut Context<UltimateApp>) -> impl IntoElement {
    let slot = app.current_slot();
    let glow_hex = slot_glow_hex(slot);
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
    let is_repeat = !is_loop && mac.cycles_num > 1;
    let is_once = !is_loop && !is_repeat;
    let repeat_count = if is_repeat { mac.cycles_num } else { 3 };
    let total_ms = total_duration_ms(mac);
    let step_count = mac.steps.len();
    let has_trigger = trigger_key != 0;
    let has_steps = step_count > 0;
    let is_renaming = app.editing_macro_idx == Some(sel_macro);
    let edit_buf = app.editing_name_buf.clone();
    let macro_title = if mac.name.trim().is_empty() {
        format!("Macro {}", sel_macro + 1)
    } else {
        mac.name.clone()
    };

    let mode_summary = if is_loop {
        "in a loop".to_string()
    } else if is_repeat {
        format!("{repeat_count}×")
    } else {
        "once".to_string()
    };

    let (status_color, status_bg, status_text) = if has_steps && has_trigger {
        (
            accent_green(),
            accent_green_dim(),
            format!(
                "Ready — Press {} to run {} {} {} ({} total)",
                format_keycode(trigger_key),
                step_count,
                if step_count == 1 { "step" } else { "steps" },
                mode_summary,
                format_duration(total_ms),
            ),
        )
    } else if has_steps && !has_trigger {
        (
            accent_amber(),
            accent_amber_dim(),
            "Missing trigger — Pick a Trigger Button in Step 1 so this macro can run on your controller."
                .to_string(),
        )
    } else if !has_steps && has_trigger {
        (
            accent_blue(),
            accent_blue_dim(),
            format!(
                "Trigger set to {} — Record from controller or click buttons in Step 3 to add steps.",
                format_keycode(trigger_key)
            ),
        )
    } else {
        (
            text_muted(),
            bg_control(),
            "Empty slot — Pick a trigger button, add steps below, then press Apply (Ctrl+S)."
                .to_string(),
        )
    };

    div()
        .flex()
        .flex_row()
        .gap(px(12.0))
        .w_full()
        .max_w(px(980.0))
        .mx_auto()
        // Left column: 4 macro slots + compact quick-start guide
        .child(
            div()
                .w(px(228.0))
                .flex_shrink_0()
                .flex()
                .flex_col()
                .gap(px(10.0))
                // Slots card
                .child(
                    hud_panel(glow_hex)
                        .p(px(12.0))
                        .flex()
                        .flex_col()
                        .gap(px(6.0))
                        .child(
                            div()
                                .pb(px(6.0))
                                .border_b_1()
                                .border_color(hud_divider(glow_hex))
                                .flex()
                                .flex_row()
                                .justify_between()
                                .items_center()
                                .child(micro_header("MACRO SLOTS"))
                                .child(
                                    div()
                                        .text_size(px(10.0))
                                        .font_family(mono_font())
                                        .text_color(text_muted())
                                        .child("4 MAX"),
                                ),
                        )
                        .children((0..4usize).map(|idx| {
                            let m = &slot.macros[idx];
                            let active = idx == sel_macro;
                            let title = if m.name.trim().is_empty() {
                                format!("Macro {}", idx + 1)
                            } else {
                                m.name.clone()
                            };
                            let m_has_steps = !m.steps.is_empty();
                            let m_has_trig = m.key_map != 0;
                            let dot_color = if m_has_steps && m_has_trig {
                                accent_green()
                            } else if m_has_steps || m_has_trig {
                                accent_amber()
                            } else {
                                text_muted()
                            };
                            let dur_str = if m_has_steps {
                                format!("{} steps · {}", m.steps.len(), format_duration(total_duration_ms(m)))
                            } else {
                                "Empty".to_string()
                            };
                            let trig_str = if m_has_trig {
                                format_keycode(m.key_map)
                            } else {
                                "No key".to_string()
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
                                .gap(px(5.0))
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.selected_macro = idx;
                                    this.selected_macro_step = None;
                                    this.editing_macro_idx = None;
                                    cx.notify();
                                }))
                                .child(
                                    div()
                                        .flex()
                                        .flex_row()
                                        .items_center()
                                        .justify_between()
                                        .gap(px(6.0))
                                        .child(
                                            div()
                                                .flex()
                                                .flex_row()
                                                .items_center()
                                                .gap(px(6.0))
                                                .child(
                                                    div()
                                                        .w(px(6.0))
                                                        .h(px(6.0))
                                                        .rounded(px(3.0))
                                                        .bg(dot_color),
                                                )
                                                .child(
                                                    div()
                                                        .text_xs()
                                                        .font_weight(FontWeight::SEMIBOLD)
                                                        .text_color(if active {
                                                            accent_blue()
                                                        } else {
                                                            text_primary()
                                                        })
                                                        .child(title),
                                                ),
                                        )
                                        .child(
                                            div()
                                                .px(px(5.0))
                                                .py(px(1.0))
                                                .rounded(px(2.0))
                                                .bg(if m_has_trig {
                                                    bg_main()
                                                } else {
                                                    rgba(0x00000000)
                                                })
                                                .border_1()
                                                .border_color(if m_has_trig {
                                                    border_subtle()
                                                } else {
                                                    rgba(0x00000000)
                                                })
                                                .text_size(px(9.0))
                                                .font_family(mono_font())
                                                .text_color(if m_has_trig {
                                                    accent_blue()
                                                } else {
                                                    text_muted()
                                                })
                                                .child(trig_str),
                                        ),
                                )
                                .child(
                                    div()
                                        .text_size(px(10.0))
                                        .font_family(mono_font())
                                        .text_color(text_muted())
                                        .child(dur_str),
                                )
                        })),
                )
                // Quick-start guide card
                .child(
                    hud_panel(glow_hex)
                        .p(px(12.0))
                        .flex()
                        .flex_col()
                        .gap(px(8.0))
                        .child(micro_header("HOW IT WORKS"))
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .gap(px(6.0))
                                .children([
                                    ("1", "Pick a Trigger Button."),
                                    ("2", "Record or click buttons below."),
                                    ("3", "Click a step to edit, then Apply (Ctrl+S)."),
                                ].into_iter().map(|(n, desc)| {
                                    div()
                                        .w_full()
                                        .flex()
                                        .flex_row()
                                        .items_start()
                                        .gap(px(6.0))
                                        .child(
                                            div()
                                                .flex_shrink_0()
                                                .text_size(px(10.0))
                                                .font_family(mono_font())
                                                .font_weight(FontWeight::BOLD)
                                                .text_color(accent_blue())
                                                .child(format!("{n}.")),
                                        )
                                        .child(
                                            div()
                                                .flex_1()
                                                .min_w_0()
                                                .text_size(px(11.0))
                                                .text_color(text_secondary())
                                                .child(desc),
                                        )
                                })),
                        ),
                ),
        )
        // Right column: Guided 3-step macro editor
        .child(
            div()
                .flex_1()
                .min_w_0()
                .flex()
                .flex_col()
                .gap(px(10.0))
                // Header + Plain-English Status Summary
                .child(
                    hud_panel(glow_hex)
                        .p(px(14.0))
                        .flex()
                        .flex_col()
                        .gap(px(10.0))
                        .child(
                            div()
                                .flex()
                                .flex_row()
                                .justify_between()
                                .items_center()
                                .gap(px(8.0))
                                .child(if is_renaming {
                                    div()
                                        .flex()
                                        .flex_row()
                                        .items_center()
                                        .gap(px(6.0))
                                        .px(px(8.0))
                                        .py(px(4.0))
                                        .rounded(px(3.0))
                                        .bg(bg_main())
                                        .border_1()
                                        .border_color(accent_amber())
                                        .child(
                                            div()
                                                .text_xs()
                                                .font_family(mono_font())
                                                .text_color(accent_amber())
                                                .child(format!("{edit_buf}_")),
                                        )
                                        .child(
                                            div()
                                                .id("macro-rename-save")
                                                .px(px(7.0))
                                                .py(px(2.0))
                                                .rounded(px(2.0))
                                                .bg(accent_amber())
                                                .cursor_pointer()
                                                .text_size(px(10.0))
                                                .font_family(mono_font())
                                                .font_weight(FontWeight::BOLD)
                                                .text_color(bg_main())
                                                .child("SAVE")
                                                .on_click(cx.listener(|this, _, _, cx| {
                                                    this.commit_rename_macro(cx);
                                                })),
                                        )
                                        .into_any_element()
                                } else {
                                    div()
                                        .flex()
                                        .flex_row()
                                        .items_center()
                                        .gap(px(8.0))
                                        .child(
                                            div()
                                                .text_sm()
                                                .font_weight(FontWeight::BOLD)
                                                .text_color(text_primary())
                                                .child(macro_title),
                                        )
                                        .child(
                                            div()
                                                .id("macro-rename-btn")
                                                .px(px(7.0))
                                                .py(px(2.0))
                                                .rounded(px(2.0))
                                                .bg(bg_control())
                                                .border_1()
                                                .border_color(border_subtle())
                                                .cursor_pointer()
                                                .hover(|s| {
                                                    s.border_color(accent_blue())
                                                        .text_color(text_primary())
                                                })
                                                .text_size(px(10.0))
                                                .font_family(mono_font())
                                                .text_color(text_secondary())
                                                .child("RENAME")
                                                .on_click(cx.listener(move |this, _, _, cx| {
                                                    this.start_rename_macro(sel_macro, cx);
                                                })),
                                        )
                                        .into_any_element()
                                })
                                .child(
                                    div()
                                        .id("macro-save-json")
                                        .h(px(24.0))
                                        .px(px(9.0))
                                        .rounded(px(2.0))
                                        .bg(bg_control())
                                        .border_1()
                                        .border_color(border_subtle())
                                        .cursor_pointer()
                                        .hover(|s| s.border_color(accent_blue()).text_color(accent_blue()))
                                        .flex()
                                        .items_center()
                                        .text_size(px(10.0))
                                        .font_family(mono_font())
                                        .text_color(text_secondary())
                                        .child("SAVE JSON")
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            this.save_current_macro_to_library(cx);
                                        })),
                                )
                                .when(has_steps, |el| {
                                    el.child(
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
                                                s.border_color(accent_red())
                                                    .text_color(accent_red())
                                            })
                                            .flex()
                                            .items_center()
                                            .text_size(px(10.0))
                                            .font_family(mono_font())
                                            .text_color(text_secondary())
                                            .child("CLEAR STEPS")
                                            .on_click(cx.listener(move |this, _, _, cx| {
                                                this.push_undo_snapshot();
                                                this.current_slot_mut().macros[sel_macro]
                                                    .steps
                                                    .clear();
                                                this.selected_macro_step = None;
                                                this.mark_dirty(cx);
                                            })),
                                    )
                                }),
                        )
                        // Plain-English live summary strip
                        .child(
                            div()
                                .px(px(10.0))
                                .py(px(7.0))
                                .rounded(px(3.0))
                                .bg(status_bg)
                                .border_1()
                                .border_color(status_color)
                                .flex()
                                .flex_row()
                                .items_center()
                                .gap(px(8.0))
                                .child(
                                    div()
                                        .w(px(7.0))
                                        .h(px(7.0))
                                        .rounded(px(4.0))
                                        .bg(status_color)
                                        .flex_shrink_0(),
                                )
                                .child(
                                    div()
                                        .flex_1()
                                        .min_w_0()
                                        .text_xs()
                                        .text_color(if has_steps || has_trigger {
                                            text_primary()
                                        } else {
                                            text_secondary()
                                        })
                                        .child(status_text),
                                ),
                        ),
                )
                // STEP 1: Trigger Button & Playback Settings
                .child(
                    hud_panel(glow_hex)
                        .p(px(14.0))
                        .flex()
                        .flex_col()
                        .gap(px(12.0))
                        .child(step_badge("1", "TRIGGER & PLAYBACK"))
                        // Trigger key selector
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .gap(px(6.0))
                                .child(micro_header("RUN MACRO WHEN PRESSING"))
                                .child(
                                    div()
                                        .flex()
                                        .flex_row()
                                        .flex_wrap()
                                        .gap(px(5.0))
                                        .children(MACRO_TRIGGER_KEYS.iter().enumerate().map(
                                            |(i, &(lbl, code))| {
                                                let active = trigger_key == code;
                                                div()
                                                    .id(("macro-trig-key", i))
                                                    .h(px(26.0))
                                                    .px(px(9.0))
                                                    .rounded(px(3.0))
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
                                                        text_secondary()
                                                    })
                                                    .child(lbl)
                                                    .on_click(cx.listener(
                                                        move |this, _, _, cx| {
                                                            this.current_slot_mut().macros
                                                                [sel_macro]
                                                                .key_map = code;
                                                            this.mark_dirty(cx);
                                                        },
                                                    ))
                                            },
                                        )),
                                ),
                        )
                        // Playback Mode & Step Timing side by side
                        .child(
                            div()
                                .pt(px(8.0))
                                .border_t_1()
                                .border_color(hud_divider(glow_hex))
                                .flex()
                                .flex_row()
                                .gap(px(16.0))
                                // Left: Playback Mode segmented control
                                .child(
                                    div()
                                        .flex_1()
                                        .min_w_0()
                                        .flex()
                                        .flex_col()
                                        .gap(px(6.0))
                                        .child(micro_header("HOW IT PLAYS"))
                                        .child(
                                            div()
                                                .flex()
                                                .flex_row()
                                                .items_center()
                                                .gap(px(6.0))
                                                .child(
                                                    div()
                                                        .flex()
                                                        .flex_row()
                                                        .rounded(px(3.0))
                                                        .bg(bg_control())
                                                        .border_1()
                                                        .border_color(border_subtle())
                                                        .overflow_hidden()
                                                        .child(
                                                            div()
                                                                .id("mode-once")
                                                                .h(px(26.0))
                                                                .px(px(10.0))
                                                                .bg(if is_once {
                                                                    accent_blue()
                                                                } else {
                                                                    rgba(0x00000000)
                                                                })
                                                                .cursor_pointer()
                                                                .flex()
                                                                .items_center()
                                                                .text_size(px(11.0))
                                                                .font_family(mono_font())
                                                                .font_weight(if is_once {
                                                                    FontWeight::BOLD
                                                                } else {
                                                                    FontWeight::NORMAL
                                                                })
                                                                .text_color(if is_once {
                                                                    bg_main()
                                                                } else {
                                                                    text_secondary()
                                                                })
                                                                .child("Once")
                                                                .on_click(cx.listener(
                                                                    move |this, _, _, cx| {
                                                                        this.current_slot_mut()
                                                                            .macros[sel_macro]
                                                                            .cycles_num = 1;
                                                                        this.mark_dirty(cx);
                                                                    },
                                                                )),
                                                        )
                                                        .child(
                                                            div()
                                                                .id("mode-repeat")
                                                                .h(px(26.0))
                                                                .px(px(10.0))
                                                                .border_l_1()
                                                                .border_color(border_subtle())
                                                                .bg(if is_repeat {
                                                                    accent_blue()
                                                                } else {
                                                                    rgba(0x00000000)
                                                                })
                                                                .cursor_pointer()
                                                                .flex()
                                                                .items_center()
                                                                .text_size(px(11.0))
                                                                .font_family(mono_font())
                                                                .font_weight(if is_repeat {
                                                                    FontWeight::BOLD
                                                                } else {
                                                                    FontWeight::NORMAL
                                                                })
                                                                .text_color(if is_repeat {
                                                                    bg_main()
                                                                } else {
                                                                    text_secondary()
                                                                })
                                                                .child("Repeat")
                                                                .on_click(cx.listener(
                                                                    move |this, _, _, cx| {
                                                                        let m = &mut this
                                                                            .current_slot_mut()
                                                                            .macros[sel_macro];
                                                                        if m.cycles_num <= 1
                                                                            || m.cycles_num
                                                                                == u32::MAX
                                                                        {
                                                                            m.cycles_num = 3;
                                                                        }
                                                                        this.mark_dirty(cx);
                                                                    },
                                                                )),
                                                        )
                                                        .child(
                                                            div()
                                                                .id("mode-loop")
                                                                .h(px(26.0))
                                                                .px(px(10.0))
                                                                .border_l_1()
                                                                .border_color(border_subtle())
                                                                .bg(if is_loop {
                                                                    accent_blue()
                                                                } else {
                                                                    rgba(0x00000000)
                                                                })
                                                                .cursor_pointer()
                                                                .flex()
                                                                .items_center()
                                                                .text_size(px(11.0))
                                                                .font_family(mono_font())
                                                                .font_weight(if is_loop {
                                                                    FontWeight::BOLD
                                                                } else {
                                                                    FontWeight::NORMAL
                                                                })
                                                                .text_color(if is_loop {
                                                                    bg_main()
                                                                } else {
                                                                    text_secondary()
                                                                })
                                                                .child("Loop")
                                                                .on_click(cx.listener(
                                                                    move |this, _, _, cx| {
                                                                        this.current_slot_mut()
                                                                            .macros[sel_macro]
                                                                            .cycles_num = u32::MAX;
                                                                        this.mark_dirty(cx);
                                                                    },
                                                                )),
                                                        ),
                                                )
                                                .when(is_repeat, |el| {
                                                    el.child(
                                                        div()
                                                            .flex()
                                                            .flex_row()
                                                            .items_center()
                                                            .gap(px(4.0))
                                                            .child(
                                                                div()
                                                                    .id("repeat-dec")
                                                                    .w(px(22.0))
                                                                    .h(px(26.0))
                                                                    .rounded(px(2.0))
                                                                    .bg(bg_control())
                                                                    .border_1()
                                                                    .border_color(border_keycap())
                                                                    .cursor_pointer()
                                                                    .hover(|s| {
                                                                        s.border_color(
                                                                            accent_blue(),
                                                                        )
                                                                    })
                                                                    .flex()
                                                                    .items_center()
                                                                    .justify_center()
                                                                    .text_xs()
                                                                    .font_family(mono_font())
                                                                    .child("-")
                                                                    .on_click(cx.listener(
                                                                        move |this, _, _, cx| {
                                                                            let m = &mut this
                                                                                .current_slot_mut()
                                                                                .macros[sel_macro];
                                                                            m.cycles_num = m
                                                                                .cycles_num
                                                                                .saturating_sub(1)
                                                                                .max(2);
                                                                            this.mark_dirty(cx);
                                                                        },
                                                                    )),
                                                            )
                                                            .child(
                                                                div()
                                                                    .px(px(4.0))
                                                                    .text_xs()
                                                                    .font_family(mono_font())
                                                                    .font_weight(FontWeight::BOLD)
                                                                    .text_color(accent_blue())
                                                                    .child(format!(
                                                                        "{repeat_count}×"
                                                                    )),
                                                            )
                                                            .child(
                                                                div()
                                                                    .id("repeat-inc")
                                                                    .w(px(22.0))
                                                                    .h(px(26.0))
                                                                    .rounded(px(2.0))
                                                                    .bg(bg_control())
                                                                    .border_1()
                                                                    .border_color(border_keycap())
                                                                    .cursor_pointer()
                                                                    .hover(|s| {
                                                                        s.border_color(
                                                                            accent_blue(),
                                                                        )
                                                                    })
                                                                    .flex()
                                                                    .items_center()
                                                                    .justify_center()
                                                                    .text_xs()
                                                                    .font_family(mono_font())
                                                                    .child("+")
                                                                    .on_click(cx.listener(
                                                                        move |this, _, _, cx| {
                                                                            let m = &mut this
                                                                                .current_slot_mut()
                                                                                .macros[sel_macro];
                                                                            m.cycles_num = (m
                                                                                .cycles_num
                                                                                + 1)
                                                                            .min(20);
                                                                            this.mark_dirty(cx);
                                                                        },
                                                                    )),
                                                            ),
                                                    )
                                                }),
                                        )
                                        .child(
                                            div()
                                                .text_size(px(11.0))
                                                .text_color(text_muted())
                                                .child(if is_loop {
                                                    "Loops continuously while triggered."
                                                } else if is_repeat {
                                                    "Plays the full sequence multiple times per press."
                                                } else {
                                                    "Plays the sequence once per press."
                                                }),
                                        ),
                                )
                                // Right: Step Timing segmented control
                                .child(
                                    div()
                                        .flex_1()
                                        .min_w_0()
                                        .flex()
                                        .flex_col()
                                        .gap(px(6.0))
                                        .child(micro_header("STEP TIMING"))
                                        .child(
                                            div()
                                                .flex()
                                                .flex_row()
                                                .items_center()
                                                .gap(px(6.0))
                                                .child(
                                                    div()
                                                        .flex()
                                                        .flex_row()
                                                        .rounded(px(3.0))
                                                        .bg(bg_control())
                                                        .border_1()
                                                        .border_color(border_subtle())
                                                        .overflow_hidden()
                                                        .child(
                                                            div()
                                                                .id("timing-per-step")
                                                                .h(px(26.0))
                                                                .px(px(10.0))
                                                                .bg(if !uniform {
                                                                    accent_blue()
                                                                } else {
                                                                    rgba(0x00000000)
                                                                })
                                                                .cursor_pointer()
                                                                .flex()
                                                                .items_center()
                                                                .text_size(px(11.0))
                                                                .font_family(mono_font())
                                                                .font_weight(if !uniform {
                                                                    FontWeight::BOLD
                                                                } else {
                                                                    FontWeight::NORMAL
                                                                })
                                                                .text_color(if !uniform {
                                                                    bg_main()
                                                                } else {
                                                                    text_secondary()
                                                                })
                                                                .child("Per-Step")
                                                                .on_click(cx.listener(
                                                                    move |this, _, _, cx| {
                                                                        this.current_slot_mut()
                                                                            .macros[sel_macro]
                                                                            .uniform_interval =
                                                                            false;
                                                                        this.mark_dirty(cx);
                                                                    },
                                                                )),
                                                        )
                                                        .child(
                                                            div()
                                                                .id("timing-fixed")
                                                                .h(px(26.0))
                                                                .px(px(10.0))
                                                                .border_l_1()
                                                                .border_color(border_subtle())
                                                                .bg(if uniform {
                                                                    accent_blue()
                                                                } else {
                                                                    rgba(0x00000000)
                                                                })
                                                                .cursor_pointer()
                                                                .flex()
                                                                .items_center()
                                                                .text_size(px(11.0))
                                                                .font_family(mono_font())
                                                                .font_weight(if uniform {
                                                                    FontWeight::BOLD
                                                                } else {
                                                                    FontWeight::NORMAL
                                                                })
                                                                .text_color(if uniform {
                                                                    bg_main()
                                                                } else {
                                                                    text_secondary()
                                                                })
                                                                .child("Fixed Delay")
                                                                .on_click(cx.listener(
                                                                    move |this, _, _, cx| {
                                                                        this.current_slot_mut()
                                                                            .macros[sel_macro]
                                                                            .uniform_interval =
                                                                            true;
                                                                        this.mark_dirty(cx);
                                                                    },
                                                                )),
                                                        ),
                                                )
                                                .when(uniform, |el| {
                                                    el.child(
                                                        div()
                                                            .flex()
                                                            .flex_row()
                                                            .items_center()
                                                            .gap(px(4.0))
                                                            .child(
                                                                div()
                                                                    .id("macro-uniform-dec")
                                                                    .w(px(22.0))
                                                                    .h(px(26.0))
                                                                    .rounded(px(2.0))
                                                                    .bg(bg_control())
                                                                    .border_1()
                                                                    .border_color(border_keycap())
                                                                    .cursor_pointer()
                                                                    .hover(|s| {
                                                                        s.border_color(
                                                                            accent_blue(),
                                                                        )
                                                                    })
                                                                    .flex()
                                                                    .items_center()
                                                                    .justify_center()
                                                                    .text_xs()
                                                                    .font_family(mono_font())
                                                                    .child("-")
                                                                    .on_click(cx.listener(
                                                                        move |this, _, _, cx| {
                                                                            let m = &mut this
                                                                                .current_slot_mut()
                                                                                .macros[sel_macro];
                                                                            m.uniform_ms = m
                                                                                .uniform_ms
                                                                                .saturating_sub(10)
                                                                                .max(10);
                                                                            m.interval_ms =
                                                                                m.uniform_ms as u32;
                                                                            this.mark_dirty(cx);
                                                                        },
                                                                    )),
                                                            )
                                                            .child(
                                                                div()
                                                                    .px(px(4.0))
                                                                    .text_xs()
                                                                    .font_family(mono_font())
                                                                    .font_weight(FontWeight::BOLD)
                                                                    .text_color(accent_blue())
                                                                    .child(format!(
                                                                        "{uniform_ms}ms"
                                                                    )),
                                                            )
                                                            .child(
                                                                div()
                                                                    .id("macro-uniform-inc")
                                                                    .w(px(22.0))
                                                                    .h(px(26.0))
                                                                    .rounded(px(2.0))
                                                                    .bg(bg_control())
                                                                    .border_1()
                                                                    .border_color(border_keycap())
                                                                    .cursor_pointer()
                                                                    .hover(|s| {
                                                                        s.border_color(
                                                                            accent_blue(),
                                                                        )
                                                                    })
                                                                    .flex()
                                                                    .items_center()
                                                                    .justify_center()
                                                                    .text_xs()
                                                                    .font_family(mono_font())
                                                                    .child("+")
                                                                    .on_click(cx.listener(
                                                                        move |this, _, _, cx| {
                                                                            let m = &mut this
                                                                                .current_slot_mut()
                                                                                .macros[sel_macro];
                                                                            m.uniform_ms = (m
                                                                                .uniform_ms
                                                                                + 10)
                                                                            .min(2000);
                                                                            m.interval_ms =
                                                                                m.uniform_ms as u32;
                                                                            this.mark_dirty(cx);
                                                                        },
                                                                    )),
                                                            ),
                                                    )
                                                }),
                                        )
                                        .child(
                                            div()
                                                .text_size(px(11.0))
                                                .text_color(text_muted())
                                                .child(if uniform {
                                                    format!(
                                                        "Every step uses the same {uniform_ms}ms duration."
                                                    )
                                                } else {
                                                    "Each step keeps its own individual duration."
                                                        .to_string()
                                                }),
                                        ),
                                ),
                        ),
                )
                // STEP 2: Sequence Timeline + Live Record
                .child(
                    if recording {
                        hud_panel_styled(accent_red(), 0xef4444, 180)
                    } else {
                        hud_panel(glow_hex)
                    }
                    .p(px(14.0))
                    .flex()
                    .flex_col()
                    .gap(px(10.0))
                        .child(
                            div()
                                .flex()
                                .flex_row()
                                .justify_between()
                                .items_center()
                                .gap(px(8.0))
                                .child(
                                    div()
                                        .flex()
                                        .flex_row()
                                        .items_center()
                                        .gap(px(10.0))
                                        .child(step_badge("2", "SEQUENCE TIMELINE"))
                                        .child(
                                            div()
                                                .px(px(7.0))
                                                .py(px(2.0))
                                                .rounded(px(2.0))
                                                .bg(bg_control())
                                                .border_1()
                                                .border_color(border_subtle())
                                                .text_size(px(10.0))
                                                .font_family(mono_font())
                                                .text_color(text_secondary())
                                                .child(format!(
                                                    "{step_count} / 200 steps · {}",
                                                    format_duration(total_ms)
                                                )),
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
                                                .id("macro-analog-toggle")
                                                .h(px(26.0))
                                                .px(px(8.0))
                                                .rounded(px(3.0))
                                                .bg(if app.macro_record_analog {
                                                    accent_blue_dim()
                                                } else {
                                                    bg_control()
                                                })
                                                .border_1()
                                                .border_color(if app.macro_record_analog {
                                                    accent_blue()
                                                } else {
                                                    border_subtle()
                                                })
                                                .cursor_pointer()
                                                .flex()
                                                .items_center()
                                                .text_size(px(10.0))
                                                .font_family(mono_font())
                                                .text_color(if app.macro_record_analog {
                                                    accent_blue()
                                                } else {
                                                    text_muted()
                                                })
                                                .child(if app.macro_record_analog {
                                                    "ANALOG: ON"
                                                } else {
                                                    "ANALOG: OFF"
                                                })
                                                .on_click(cx.listener(|this, _, _, cx| {
                                                    this.macro_record_analog = !this.macro_record_analog;
                                                    cx.notify();
                                                })),
                                        )
                                        .child(
                                            div()
                                                .id("macro-live-record")
                                                .h(px(26.0))
                                                .px(px(11.0))
                                                .rounded(px(3.0))
                                                .bg(if recording {
                                                    accent_red()
                                                } else {
                                                    rgb(0x2a1418)
                                                })
                                                .border_1()
                                                .border_color(accent_red())
                                                .cursor_pointer()
                                                .flex()
                                                .items_center()
                                                .text_size(px(10.0))
                                                .font_family(mono_font())
                                                .font_weight(FontWeight::BOLD)
                                                .text_color(if recording {
                                                    bg_main()
                                                } else {
                                                    accent_red()
                                                })
                                                .child(if recording {
                                                    "■ STOP RECORDING"
                                                } else {
                                                    "● RECORD FROM CONTROLLER"
                                                })
                                                .on_click(cx.listener(|this, _, _, cx| {
                                                    this.toggle_macro_recording(cx);
                                                })),
                                        ),
                                ),
                        )
                        // Live recording banner
                        .when(recording, |el| {
                            el.child(
                                div()
                                    .px(px(10.0))
                                    .py(px(6.0))
                                    .rounded(px(3.0))
                                    .bg(rgb(0x2a1418))
                                    .border_1()
                                    .border_color(accent_red())
                                    .text_xs()
                                    .font_family(mono_font())
                                    .text_color(accent_red())
                                    .child("● Listening to controller... Press buttons now. Click STOP RECORDING when finished."),
                            )
                        })
                        // Step cards canvas (drop target for palette buttons & step reordering)
                        .child(
                            div()
                                .id("macro-timeline-dropzone")
                                .min_h(px(110.0))
                                .p(px(12.0))
                                .rounded(px(3.0))
                                .bg(bg_main())
                                .border_1()
                                .border_color(if recording {
                                    accent_red()
                                } else {
                                    border_subtle()
                                })
                                .drag_over::<DragPaletteButton>(|s, _, _, _| {
                                    s.border_color(accent_blue()).bg(accent_blue_dim())
                                })
                                .drag_over::<DragTimelineStep>(|s, _, _, _| {
                                    s.border_color(accent_amber())
                                })
                                .on_drop(cx.listener(
                                    move |this, item: &DragPaletteButton, _, cx| {
                                        let m = &mut this.current_slot_mut().macros[sel_macro];
                                        if m.steps.len() < 200 {
                                            let dur = if m.uniform_interval {
                                                m.uniform_ms
                                            } else {
                                                item.default_ms
                                            };
                                            m.steps.push(MacroStep {
                                                duration_ms: dur,
                                                buttons: item.bits,
                                                ..Default::default()
                                            });
                                            this.selected_macro_step = Some(m.steps.len() - 1);
                                            this.mark_dirty(cx);
                                        }
                                    },
                                ))
                                .on_drop(cx.listener(
                                    move |this, item: &DragTimelineStep, _, cx| {
                                        let steps =
                                            &mut this.current_slot_mut().macros[sel_macro].steps;
                                        if item.index < steps.len() && steps.len() > 1 {
                                            let moved = steps.remove(item.index);
                                            steps.push(moved);
                                            this.selected_macro_step = Some(steps.len() - 1);
                                            this.mark_dirty(cx);
                                        }
                                    },
                                ))
                                .flex()
                                .flex_row()
                                .flex_wrap()
                                .items_center()
                                .gap_y(px(10.0))
                                .when(!has_steps, |el| {
                                    el.justify_center().child(
                                        div()
                                            .flex()
                                            .flex_col()
                                            .items_center()
                                            .gap(px(4.0))
                                            .py(px(12.0))
                                            .child(
                                                div()
                                                    .text_xs()
                                                    .font_weight(FontWeight::SEMIBOLD)
                                                    .text_color(text_secondary())
                                                    .child(if recording {
                                                        "Waiting for your first button press..."
                                                    } else {
                                                        "No steps in this macro yet"
                                                    }),
                                            )
                                            .child(
                                                div()
                                                    .text_size(px(11.0))
                                                    .text_color(text_muted())
                                                    .child(if recording {
                                                        "Press any button on your connected controller to capture it automatically."
                                                    } else {
                                                        "Click RECORD above, click buttons in Step 3, or drag buttons straight into this box."
                                                    }),
                                            ),
                                    )
                                })
                                .children(mac.steps.iter().enumerate().map(|(i, step)| {
                                    let ms = if uniform { uniform_ms } else { step.duration_ms };
                                    let is_last = i + 1 == step_count;
                                    let is_sel = sel_step == Some(i);
                                    let is_wait = step.buttons == 0;
                                    let step_lbl = step_button_label(step.buttons);

                                    let (card_bg, card_border, lbl_color) = if is_sel {
                                        (accent_amber_dim(), accent_amber(), accent_amber())
                                    } else if is_wait {
                                        (bg_control(), border_controller(), text_secondary())
                                    } else {
                                        (accent_blue_dim(), accent_blue(), accent_blue())
                                    };

                                    div()
                                        .flex()
                                        .flex_row()
                                        .items_center()
                                        .child(
                                            div()
                                                .id(("mstep", i))
                                                .min_w(px(54.0))
                                                .px(px(9.0))
                                                .py(px(5.0))
                                                .rounded(px(3.0))
                                                .bg(card_bg)
                                                .border_1()
                                                .border_color(card_border)
                                                .cursor_grab()
                                                .hover(|s| s.border_color(accent_amber()))
                                                .on_drag(
                                                    DragTimelineStep {
                                                        index: i,
                                                        label: format!("#{} {}", i + 1, step_lbl),
                                                    },
                                                    |drag, _, _, cx| {
                                                        let label = drag.label.clone();
                                                        cx.new(|_| DragChip {
                                                            label,
                                                            accent: accent_amber(),
                                                        })
                                                    },
                                                )
                                                .drag_over::<DragTimelineStep>(|s, _, _, _| {
                                                    s.border_l_2()
                                                        .border_color(accent_amber())
                                                        .bg(accent_amber_dim())
                                                })
                                                .drag_over::<DragPaletteButton>(|s, _, _, _| {
                                                    s.border_l_2()
                                                        .border_color(accent_green())
                                                        .bg(accent_green_dim())
                                                })
                                                .on_drop(cx.listener(
                                                    move |this,
                                                          item: &DragTimelineStep,
                                                          _,
                                                          cx| {
                                                        cx.stop_propagation();
                                                        let steps = &mut this
                                                            .current_slot_mut()
                                                            .macros[sel_macro]
                                                            .steps;
                                                        if item.index < steps.len()
                                                            && i < steps.len()
                                                            && item.index != i
                                                        {
                                                            let moved = steps.remove(item.index);
                                                            let insert_at = i.min(steps.len());
                                                            steps.insert(insert_at, moved);
                                                            this.selected_macro_step =
                                                                Some(insert_at);
                                                            this.mark_dirty(cx);
                                                        }
                                                    },
                                                ))
                                                .on_drop(cx.listener(
                                                    move |this,
                                                          item: &DragPaletteButton,
                                                          _,
                                                          cx| {
                                                        cx.stop_propagation();
                                                        let m = &mut this
                                                            .current_slot_mut()
                                                            .macros[sel_macro];
                                                        if m.steps.len() < 200 {
                                                            let dur = if m.uniform_interval {
                                                                m.uniform_ms
                                                            } else {
                                                                item.default_ms
                                                            };
                                                            let insert_at = i.min(m.steps.len());
                                                            m.steps.insert(
                                                                insert_at,
                                                                MacroStep {
                                                                    duration_ms: dur,
                                                                    buttons: item.bits,
                                                                    ..Default::default()
                                                                },
                                                            );
                                                            this.selected_macro_step =
                                                                Some(insert_at);
                                                            this.mark_dirty(cx);
                                                        }
                                                    },
                                                ))
                                                .flex()
                                                .flex_col()
                                                .items_center()
                                                .gap(px(2.0))
                                                .on_click(cx.listener(move |this, _, _, cx| {
                                                    if this.selected_macro_step == Some(i) {
                                                        this.selected_macro_step = None;
                                                    } else {
                                                        this.selected_macro_step = Some(i);
                                                    }
                                                    cx.notify();
                                                }))
                                                .child(
                                                    div()
                                                        .text_size(px(9.0))
                                                        .font_family(mono_font())
                                                        .text_color(text_muted())
                                                        .child(format!("#{}", i + 1)),
                                                )
                                                .child(
                                                    div()
                                                        .text_xs()
                                                        .font_family(mono_font())
                                                        .font_weight(FontWeight::BOLD)
                                                        .text_color(lbl_color)
                                                        .child(step_lbl),
                                                )
                                                .child(
                                                    div()
                                                        .text_size(px(9.0))
                                                        .font_family(mono_font())
                                                        .text_color(text_secondary())
                                                        .child(format!("{ms}ms")),
                                                ),
                                        )
                                        .when(!is_last, |el| {
                                            el.child(
                                                div()
                                                    .px(px(5.0))
                                                    .text_xs()
                                                    .font_family(mono_font())
                                                    .text_color(border_controller_bright())
                                                    .child("→"),
                                            )
                                        })
                                })),
                        )
                        // Subtle click-to-edit / drag-to-reorder hint when steps exist
                        .when(has_steps && sel_step.is_none(), |el| {
                            el.child(
                                div()
                                    .text_size(px(11.0))
                                    .text_color(text_muted())
                                    .child("Tip: Drag steps to reorder, drag buttons from Step 3 to insert anywhere, or click a step to edit."),
                            )
                        })
                        // Selected step inspector
                        .when_some(sel_step, |el, step_idx| {
                            let step = &mac.steps[step_idx];
                            let dur = step.duration_ms;
                            let lbl = step_button_label(step.buttons);
                            el.child(
                                div()
                                    .p(px(10.0))
                                    .rounded(px(3.0))
                                    .bg(bg_control())
                                    .border_1()
                                    .border_color(accent_amber())
                                    .flex()
                                    .flex_col()
                                    .gap(px(8.0))
                                    .child(
                                        div()
                                            .flex()
                                            .flex_row()
                                            .justify_between()
                                            .items_center()
                                            .child(
                                                div()
                                                    .text_xs()
                                                    .font_family(mono_font())
                                                    .font_weight(FontWeight::BOLD)
                                                    .text_color(accent_amber())
                                                    .child(format!(
                                                        "EDITING STEP #{} — [{}]",
                                                        step_idx + 1,
                                                        lbl
                                                    )),
                                            )
                                            .child(
                                                div()
                                                    .id("step-close-btn")
                                                    .px(px(6.0))
                                                    .py(px(1.0))
                                                    .rounded(px(2.0))
                                                    .cursor_pointer()
                                                    .hover(|s| s.text_color(text_primary()))
                                                    .text_xs()
                                                    .font_family(mono_font())
                                                    .text_color(text_muted())
                                                    .child("✕")
                                                    .on_click(cx.listener(|this, _, _, cx| {
                                                        this.selected_macro_step = None;
                                                        cx.notify();
                                                    })),
                                            ),
                                    )
                                    .child(
                                        div()
                                            .flex()
                                            .flex_row()
                                            .items_center()
                                            .justify_between()
                                            .gap(px(8.0))
                                            .pt(px(4.0))
                                            .border_t_1()
                                            .border_color(border_subtle())
                                            .child(
                                                div()
                                                    .text_size(px(10.0))
                                                    .font_family(mono_font())
                                                    .text_color(text_secondary())
                                                    .child(format!(
                                                        "ANALOG: LS({},{}) RS({},{}) LT:{} RT:{}",
                                                        step.lx,
                                                        step.ly,
                                                        step.rx,
                                                        step.ry,
                                                        (step.analog_trigger >> 8) as u8,
                                                        (step.analog_trigger & 0xFF) as u8
                                                    )),
                                            )
                                            .child(
                                                div()
                                                    .flex()
                                                    .flex_row()
                                                    .gap(px(4.0))
                                                    .children(
                                                        [
                                                            ("LS↑", 0x7Fu8, 0x00u8),
                                                            ("LS↓", 0x7F, 0xFF),
                                                            ("LS←", 0x00, 0x7F),
                                                            ("LS→", 0xFF, 0x7F),
                                                            ("LS⊙", 0x7F, 0x7F),
                                                        ]
                                                        .iter()
                                                        .enumerate()
                                                        .map(|(di, &(dlbl, dlx, dly))| {
                                                            div()
                                                                .id(("step-ls-dir", di))
                                                                .px(px(6.0))
                                                                .py(px(2.0))
                                                                .rounded(px(2.0))
                                                                .bg(bg_card())
                                                                .border_1()
                                                                .border_color(border_keycap())
                                                                .cursor_pointer()
                                                                .hover(|s| s.border_color(accent_blue()))
                                                                .text_size(px(9.0))
                                                                .font_family(mono_font())
                                                                .text_color(accent_blue())
                                                                .child(dlbl)
                                                                .on_click(cx.listener(
                                                                    move |this, _, _, cx| {
                                                                        this.push_undo_snapshot();
                                                                        if let Some(st) = this
                                                                            .current_slot_mut()
                                                                            .macros[sel_macro]
                                                                            .steps
                                                                            .get_mut(step_idx)
                                                                        {
                                                                            st.lx = dlx;
                                                                            st.ly = dly;
                                                                        }
                                                                        this.mark_dirty(cx);
                                                                    },
                                                                ))
                                                        }),
                                                    ),
                                            ),
                                    )
                                    .when(!app.saved_macros.is_empty(), |el| {
                                        el.child(
                                            div()
                                                .flex()
                                                .flex_row()
                                                .flex_wrap()
                                                .items_center()
                                                .gap(px(4.0))
                                                .child(
                                                    div()
                                                        .text_size(px(9.0))
                                                        .font_family(mono_font())
                                                        .text_color(text_muted())
                                                        .child("IMPORT SAVED:"),
                                                )
                                                .children(app.saved_macros.iter().take(6).enumerate().map(
                                                    |(mi, entry)| {
                                                        let p = entry.path.clone();
                                                        div()
                                                            .id(("macro-lib-import", mi))
                                                            .px(px(6.0))
                                                            .py(px(2.0))
                                                            .rounded(px(2.0))
                                                            .bg(bg_card())
                                                            .border_1()
                                                            .border_color(border_subtle())
                                                            .cursor_pointer()
                                                            .hover(|s| s.border_color(accent_blue()))
                                                            .text_size(px(9.0))
                                                            .font_family(mono_font())
                                                            .text_color(text_secondary())
                                                            .child(entry.name.clone())
                                                            .on_click(cx.listener(
                                                                move |this, _, _, cx| {
                                                                    this.load_macro_into_current(&p, cx);
                                                                },
                                                            ))
                                                    },
                                                )),
                                        )
                                    })
                                    .child(
                                        div()
                                            .flex()
                                            .flex_row()
                                            .justify_between()
                                            .items_center()
                                            .flex_wrap()
                                            .gap(px(8.0))
                                            // Duration controls
                                            .child(if uniform {
                                                div()
                                                    .flex_1()
                                                    .min_w_0()
                                                    .text_size(px(11.0))
                                                    .text_color(text_secondary())
                                                    .child(format!(
                                                        "Fixed Delay ({uniform_ms}ms) is active — switch Step Timing to Per-Step to customize."
                                                    ))
                                                    .into_any_element()
                                            } else {
                                                div()
                                                    .flex()
                                                    .flex_row()
                                                    .items_center()
                                                    .gap(px(5.0))
                                                    .child(
                                                        div()
                                                            .text_xs()
                                                            .text_color(text_secondary())
                                                            .child("Duration:"),
                                                    )
                                                    .children(
                                                        [
                                                            ("-50", -50i32),
                                                            ("-10", -10i32),
                                                        ]
                                                        .into_iter()
                                                        .enumerate()
                                                        .map(|(di, (dlbl, delta))| {
                                                            div()
                                                                .id(("step-dur-sub", di))
                                                                .px(px(7.0))
                                                                .py(px(3.0))
                                                                .rounded(px(2.0))
                                                                .bg(bg_card())
                                                                .border_1()
                                                                .border_color(border_keycap())
                                                                .cursor_pointer()
                                                                .hover(|s| {
                                                                    s.border_color(accent_blue())
                                                                })
                                                                .text_size(px(10.0))
                                                                .font_family(mono_font())
                                                                .child(dlbl)
                                                                .on_click(cx.listener(
                                                                    move |this, _, _, cx| {
                                                                        let steps = &mut this
                                                                            .current_slot_mut()
                                                                            .macros[sel_macro]
                                                                            .steps;
                                                                        if let Some(st) =
                                                                            steps.get_mut(step_idx)
                                                                        {
                                                                            let next = (st
                                                                                .duration_ms
                                                                                as i32
                                                                                + delta)
                                                                                .clamp(10, 5000);
                                                                            st.duration_ms =
                                                                                next as u16;
                                                                            this.mark_dirty(cx);
                                                                        }
                                                                    },
                                                                ))
                                                        }),
                                                    )
                                                    .child(
                                                        div()
                                                            .px(px(6.0))
                                                            .text_xs()
                                                            .font_family(mono_font())
                                                            .font_weight(FontWeight::BOLD)
                                                            .text_color(accent_blue())
                                                            .child(format!("{dur} ms")),
                                                    )
                                                    .children(
                                                        [
                                                            ("+10", 10i32),
                                                            ("+50", 50i32),
                                                        ]
                                                        .into_iter()
                                                        .enumerate()
                                                        .map(|(di, (dlbl, delta))| {
                                                            div()
                                                                .id(("step-dur-add", di))
                                                                .px(px(7.0))
                                                                .py(px(3.0))
                                                                .rounded(px(2.0))
                                                                .bg(bg_card())
                                                                .border_1()
                                                                .border_color(border_keycap())
                                                                .cursor_pointer()
                                                                .hover(|s| {
                                                                    s.border_color(accent_blue())
                                                                })
                                                                .text_size(px(10.0))
                                                                .font_family(mono_font())
                                                                .child(dlbl)
                                                                .on_click(cx.listener(
                                                                    move |this, _, _, cx| {
                                                                        let steps = &mut this
                                                                            .current_slot_mut()
                                                                            .macros[sel_macro]
                                                                            .steps;
                                                                        if let Some(st) =
                                                                            steps.get_mut(step_idx)
                                                                        {
                                                                            let next = (st
                                                                                .duration_ms
                                                                                as i32
                                                                                + delta)
                                                                                .clamp(10, 5000);
                                                                            st.duration_ms =
                                                                                next as u16;
                                                                            this.mark_dirty(cx);
                                                                        }
                                                                    },
                                                                ))
                                                        }),
                                                    )
                                                    .into_any_element()
                                            })
                                            // Order & delete controls
                                            .child(
                                                div()
                                                    .flex()
                                                    .flex_row()
                                                    .items_center()
                                                    .gap(px(5.0))
                                                    .child(
                                                        div()
                                                            .id("step-move-left")
                                                            .px(px(8.0))
                                                            .py(px(3.0))
                                                            .rounded(px(2.0))
                                                            .bg(bg_card())
                                                            .border_1()
                                                            .border_color(border_keycap())
                                                            .cursor_pointer()
                                                            .hover(|s| {
                                                                s.border_color(accent_blue())
                                                            })
                                                            .text_size(px(10.0))
                                                            .font_family(mono_font())
                                                            .text_color(text_primary())
                                                            .child("◀ Move")
                                                            .on_click(cx.listener(
                                                                move |this, _, _, cx| {
                                                                    let steps = &mut this
                                                                        .current_slot_mut()
                                                                        .macros[sel_macro]
                                                                        .steps;
                                                                    if step_idx > 0
                                                                        && step_idx < steps.len()
                                                                    {
                                                                        steps.swap(
                                                                            step_idx - 1,
                                                                            step_idx,
                                                                        );
                                                                        this.selected_macro_step =
                                                                            Some(step_idx - 1);
                                                                        this.mark_dirty(cx);
                                                                    }
                                                                },
                                                            )),
                                                    )
                                                    .child(
                                                        div()
                                                            .id("step-move-right")
                                                            .px(px(8.0))
                                                            .py(px(3.0))
                                                            .rounded(px(2.0))
                                                            .bg(bg_card())
                                                            .border_1()
                                                            .border_color(border_keycap())
                                                            .cursor_pointer()
                                                            .hover(|s| {
                                                                s.border_color(accent_blue())
                                                            })
                                                            .text_size(px(10.0))
                                                            .font_family(mono_font())
                                                            .text_color(text_primary())
                                                            .child("Move ▶")
                                                            .on_click(cx.listener(
                                                                move |this, _, _, cx| {
                                                                    let steps = &mut this
                                                                        .current_slot_mut()
                                                                        .macros[sel_macro]
                                                                        .steps;
                                                                    if step_idx + 1 < steps.len() {
                                                                        steps.swap(
                                                                            step_idx,
                                                                            step_idx + 1,
                                                                        );
                                                                        this.selected_macro_step =
                                                                            Some(step_idx + 1);
                                                                        this.mark_dirty(cx);
                                                                    }
                                                                },
                                                            )),
                                                    )
                                                    .child(
                                                        div()
                                                            .id("step-dup-btn")
                                                            .px(px(8.0))
                                                            .py(px(3.0))
                                                            .rounded(px(2.0))
                                                            .bg(bg_card())
                                                            .border_1()
                                                            .border_color(border_keycap())
                                                            .cursor_pointer()
                                                            .hover(|s| {
                                                                s.border_color(accent_blue())
                                                            })
                                                            .text_size(px(10.0))
                                                            .font_family(mono_font())
                                                            .text_color(accent_blue())
                                                            .child("Duplicate")
                                                            .on_click(cx.listener(
                                                                move |this, _, _, cx| {
                                                                    let steps = &mut this
                                                                        .current_slot_mut()
                                                                        .macros[sel_macro]
                                                                        .steps;
                                                                    if step_idx < steps.len()
                                                                        && steps.len() < 200
                                                                    {
                                                                        let cloned =
                                                                            steps[step_idx].clone();
                                                                        steps.insert(
                                                                            step_idx + 1,
                                                                            cloned,
                                                                        );
                                                                        this.selected_macro_step =
                                                                            Some(step_idx + 1);
                                                                        this.mark_dirty(cx);
                                                                    }
                                                                },
                                                            )),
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
                                                            .child("Delete")
                                                            .on_click(cx.listener(
                                                                move |this, _, _, cx| {
                                                                    let steps = &mut this
                                                                        .current_slot_mut()
                                                                        .macros[sel_macro]
                                                                        .steps;
                                                                    if step_idx < steps.len() {
                                                                        steps.remove(step_idx);
                                                                        this.selected_macro_step =
                                                                            None;
                                                                        this.mark_dirty(cx);
                                                                    }
                                                                },
                                                            )),
                                                    ),
                                            ),
                                    ),
                            )
                        }),
                )
                // STEP 3: Grouped Button Palette + Pause
                .child(
                    hud_panel(glow_hex)
                        .p(px(14.0))
                        .flex()
                        .flex_col()
                        .gap(px(10.0))
                        .child(
                            div()
                                .flex()
                                .flex_row()
                                .justify_between()
                                .items_center()
                                .child(step_badge("3", "ADD STEPS MANUALLY"))
                                .child(
                                    div()
                                        .text_size(px(11.0))
                                        .text_color(text_muted())
                                        .child("Click to append or drag into the timeline"),
                                ),
                        )
                        .child(
                            div()
                                .flex()
                                .flex_row()
                                .flex_wrap()
                                .gap(px(14.0))
                                .children(PALETTE_GROUPS.iter().enumerate().map(
                                    |(gi, &(group_name, buttons))| {
                                        div()
                                            .flex()
                                            .flex_col()
                                            .gap(px(5.0))
                                            .child(micro_header(group_name))
                                            .child(
                                                div()
                                                    .flex()
                                                    .flex_row()
                                                    .gap(px(4.0))
                                                    .children(buttons.iter().enumerate().map(
                                                        |(bi, &(lbl, bit))| {
                                                            div()
                                                                .id(("append-m", gi * 16 + bi))
                                                                .min_w(px(34.0))
                                                                .h(px(28.0))
                                                                .px(px(8.0))
                                                                .rounded(px(3.0))
                                                                .bg(bg_control())
                                                                .border_1()
                                                                .border_color(border_keycap())
                                                                .cursor_grab()
                                                                .hover(|s| {
                                                                    s.bg(bg_card_hover())
                                                                        .border_color(accent_blue())
                                                                        .text_color(accent_blue())
                                                                })
                                                                .on_drag(
                                                                    DragPaletteButton {
                                                                        label: lbl,
                                                                        bits: bit,
                                                                        default_ms: 50,
                                                                    },
                                                                    |drag, _, _, cx| {
                                                                        let label = format!(
                                                                            "+ {}",
                                                                            drag.label
                                                                        );
                                                                        cx.new(|_| DragChip {
                                                                            label,
                                                                            accent: accent_blue(),
                                                                        })
                                                                    },
                                                                )
                                                                .flex()
                                                                .items_center()
                                                                .justify_center()
                                                                .text_xs()
                                                                .font_family(mono_font())
                                                                .font_weight(FontWeight::SEMIBOLD)
                                                                .text_color(text_primary())
                                                                .child(lbl)
                                                                .on_click(cx.listener(
                                                                    move |this, _, _, cx| {
                                                                        let m = &mut this
                                                                            .current_slot_mut()
                                                                            .macros[sel_macro];
                                                                        if m.steps.len() < 200 {
                                                                            let dur = if m
                                                                                .uniform_interval
                                                                            {
                                                                                m.uniform_ms
                                                                            } else {
                                                                                50
                                                                            };
                                                                            m.steps.push(
                                                                                MacroStep {
                                                                                    duration_ms: dur,
                                                                                    buttons: bit,
                                                                                    ..Default::default()
                                                                                },
                                                                            );
                                                                            this.mark_dirty(cx);
                                                                        }
                                                                    },
                                                                ))
                                                        },
                                                    )),
                                            )
                                    },
                                ))
                                // Pause / Wait group
                                .child(
                                    div()
                                        .flex()
                                        .flex_col()
                                        .gap(px(5.0))
                                        .child(micro_header("PAUSE"))
                                        .child(
                                            div()
                                                .id("append-wait")
                                                .h(px(28.0))
                                                .px(px(10.0))
                                                .rounded(px(3.0))
                                                .bg(bg_control())
                                                .border_1()
                                                .border_color(border_controller())
                                                .cursor_grab()
                                                .hover(|s| {
                                                    s.bg(bg_card_hover())
                                                        .border_color(accent_amber())
                                                        .text_color(accent_amber())
                                                })
                                                .on_drag(
                                                    DragPaletteButton {
                                                        label: "WAIT",
                                                        bits: 0,
                                                        default_ms: 100,
                                                    },
                                                    |_, _, _, cx| {
                                                        cx.new(|_| DragChip {
                                                            label: "+ WAIT (100ms)".into(),
                                                            accent: accent_amber(),
                                                        })
                                                    },
                                                )
                                                .flex()
                                                .items_center()
                                                .justify_center()
                                                .text_xs()
                                                .font_family(mono_font())
                                                .text_color(text_secondary())
                                                .child("+ Wait (100ms)")
                                                .on_click(cx.listener(move |this, _, _, cx| {
                                                    let m = &mut this.current_slot_mut().macros
                                                        [sel_macro];
                                                    if m.steps.len() < 200 {
                                                        let dur = if m.uniform_interval {
                                                            m.uniform_ms
                                                        } else {
                                                            100
                                                        };
                                                        m.steps.push(MacroStep {
                                                            duration_ms: dur,
                                                            buttons: 0,
                                                            ..Default::default()
                                                        });
                                                        this.mark_dirty(cx);
                                                    }
                                                })),
                                        ),
                                ),
                        ),
                ),
        )
}
