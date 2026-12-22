use crate::app::{profiles_dir, UltimateApp};
use crate::model::*;
use crate::protocol::ProfileSlot;
use crate::views::micro_header;
use gpui_kit::*;

pub fn render(app: &UltimateApp, cx: &mut Context<UltimateApp>) -> impl IntoElement {
    let cur = app.config.cur_slot as usize;

    div()
        .flex()
        .flex_col()
        .gap(px(12.0))
        .w_full()
        .max_w(px(960.0))
        .mx_auto()
        // 3 Onboard Profile Cards
        .child(
            div()
                .flex()
                .flex_row()
                .gap(px(12.0))
                .w_full()
                .children((0..3usize).map(|idx| {
                    let slot = &app.config.slots[idx];
                    let is_active = idx == cur;
                    let is_editing = app.editing_profile_idx == Some(idx);
                    let enabled = slot.enabled;
                    let name = slot.name.clone();
                    let edit_buf = app.editing_name_buf.clone();
                    let macro_count = slot
                        .macros
                        .iter()
                        .filter(|m| !m.steps.is_empty() || m.max_steps > 0)
                        .count();
                    let remap_count = (0..22usize)
                        .filter(|&b| {
                            let def = crate::protocol::default_mappings()[b];
                            slot.mappings[b] != def
                        })
                        .count();
                    let other_slots: Vec<usize> = (0..3usize).filter(|&o| o != idx).collect();

                    div()
                        .id(("profile-card", idx))
                        .flex_1()
                        .p(px(14.0))
                        .rounded(px(4.0))
                        .bg(if is_active { bg_card_hover() } else { bg_card() })
                        .border_1()
                        .border_color(if is_active {
                            accent_blue()
                        } else {
                            border_subtle()
                        })
                        .flex()
                        .flex_col()
                        .gap(px(10.0))
                        .cursor_pointer()
                        .hover(|s| s.border_color(accent_blue()))
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.select_profile(idx, cx);
                        }))
                        .child(
                            div()
                                .flex()
                                .flex_row()
                                .justify_between()
                                .items_center()
                                .pb(px(6.0))
                                .border_b_1()
                                .border_color(border_subtle())
                                .child(
                                    div()
                                        .px(px(7.0))
                                        .py(px(2.0))
                                        .rounded(px(2.0))
                                        .bg(if is_active {
                                            accent_blue()
                                        } else {
                                            bg_control()
                                        })
                                        .border_1()
                                        .border_color(if is_active {
                                            accent_blue()
                                        } else {
                                            border_subtle()
                                        })
                                        .text_size(px(10.0))
                                        .font_family(mono_font())
                                        .font_weight(FontWeight::BOLD)
                                        .text_color(if is_active {
                                            bg_main()
                                        } else {
                                            text_secondary()
                                        })
                                        .child(format!("S{}", idx + 1)),
                                )
                                .child(
                                    div()
                                        .text_size(px(10.0))
                                        .font_family(mono_font())
                                        .text_color(if enabled {
                                            accent_blue()
                                        } else {
                                            text_muted()
                                        })
                                        .child(if enabled { "ENABLED" } else { "DISABLED" }),
                                ),
                        )
                        // Profile name (or inline rename editor)
                        .child(if is_editing {
                            div()
                                .flex()
                                .flex_row()
                                .items_center()
                                .justify_between()
                                .gap(px(6.0))
                                .px(px(8.0))
                                .py(px(4.0))
                                .rounded(px(2.0))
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
                                        .id(("profile-rename-ok", idx))
                                        .px(px(6.0))
                                        .py(px(1.0))
                                        .rounded(px(2.0))
                                        .bg(accent_amber())
                                        .text_size(px(9.0))
                                        .font_family(mono_font())
                                        .font_weight(FontWeight::BOLD)
                                        .text_color(bg_main())
                                        .cursor_pointer()
                                        .child("SAVE")
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            cx.stop_propagation();
                                            this.commit_rename_profile(cx);
                                        })),
                                )
                                .into_any_element()
                        } else {
                            div()
                                .flex()
                                .flex_row()
                                .justify_between()
                                .items_center()
                                .child(
                                    div()
                                        .text_sm()
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(text_primary())
                                        .child(name),
                                )
                                .child(
                                    div()
                                        .id(("profile-rename", idx))
                                        .px(px(6.0))
                                        .py(px(2.0))
                                        .rounded(px(2.0))
                                        .bg(bg_control())
                                        .border_1()
                                        .border_color(border_subtle())
                                        .hover(|s| s.border_color(accent_blue()))
                                        .text_size(px(9.0))
                                        .font_family(mono_font())
                                        .text_color(text_muted())
                                        .cursor_pointer()
                                        .child("RENAME")
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            cx.stop_propagation();
                                            this.start_rename_profile(idx, cx);
                                        })),
                                )
                                .into_any_element()
                        })
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .gap(px(4.0))
                                .text_size(px(11.0))
                                .font_family(mono_font())
                                .text_color(text_secondary())
                                .child(format!("REMAPS   {:>2} / 22", remap_count))
                                .child(format!("MACROS   {:>2} / 04", macro_count))
                                .child(format!(
                                    "TRIGGER  L {}–{}%  R {}–{}%",
                                    slot.lt_start_pct(),
                                    slot.lt_end_pct(),
                                    slot.rt_start_pct(),
                                    slot.rt_end_pct()
                                ))
                                .child(format!(
                                    "RUMBLE   L {:3}%   R {:3}%",
                                    (slot.rumble_left * 100.0).round() as u32,
                                    (slot.rumble_right * 100.0).round() as u32
                                )),
                        )
                        // Primary slot actions: Enable/Disable, Reset, Copy
                        .child(
                            div()
                                .flex()
                                .flex_row()
                                .flex_wrap()
                                .gap(px(5.0))
                                .pt(px(8.0))
                                .border_t_1()
                                .border_color(border_subtle())
                                .child(
                                    div()
                                        .id(("profile-toggle", idx))
                                        .h(px(22.0))
                                        .px(px(8.0))
                                        .rounded(px(2.0))
                                        .bg(bg_control())
                                        .border_1()
                                        .border_color(border_subtle())
                                        .hover(|s| s.border_color(accent_blue()))
                                        .flex()
                                        .items_center()
                                        .text_size(px(10.0))
                                        .font_family(mono_font())
                                        .text_color(text_primary())
                                        .cursor_pointer()
                                        .child(if enabled { "DISABLE" } else { "ENABLE" })
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            cx.stop_propagation();
                                            this.config.slots[idx].enabled =
                                                !this.config.slots[idx].enabled;
                                            this.mark_dirty(cx);
                                        })),
                                )
                                .child(
                                    div()
                                        .id(("profile-reset", idx))
                                        .h(px(22.0))
                                        .px(px(8.0))
                                        .rounded(px(2.0))
                                        .bg(bg_control())
                                        .border_1()
                                        .border_color(border_subtle())
                                        .hover(|s| s.border_color(accent_red()))
                                        .flex()
                                        .items_center()
                                        .text_size(px(10.0))
                                        .font_family(mono_font())
                                        .text_color(text_secondary())
                                        .cursor_pointer()
                                        .child("RESET")
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            cx.stop_propagation();
                                            let fresh = ProfileSlot {
                                                name: format!("Profile {}", idx + 1),
                                                ..Default::default()
                                            };
                                            this.config.slots[idx] = fresh;
                                            this.mark_dirty(cx);
                                            this.set_toast(format!("Slot {} reset", idx + 1), cx);
                                        })),
                                )
                                .children(other_slots.into_iter().map(|dst| {
                                    div()
                                        .id(("profile-copy", idx * 10 + dst))
                                        .h(px(22.0))
                                        .px(px(7.0))
                                        .rounded(px(2.0))
                                        .bg(bg_control())
                                        .border_1()
                                        .border_color(border_subtle())
                                        .hover(|s| s.border_color(accent_blue()))
                                        .flex()
                                        .items_center()
                                        .text_size(px(9.0))
                                        .font_family(mono_font())
                                        .text_color(text_muted())
                                        .cursor_pointer()
                                        .child(format!("→S{}", dst + 1))
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            cx.stop_propagation();
                                            this.copy_profile_slot(idx, dst, cx);
                                        }))
                                })),
                        )
                        // JSON Export / Import row
                        .child(
                            div()
                                .flex()
                                .flex_row()
                                .gap(px(5.0))
                                .child(
                                    div()
                                        .id(("profile-export", idx))
                                        .flex_1()
                                        .h(px(22.0))
                                        .rounded(px(2.0))
                                        .bg(bg_control())
                                        .border_1()
                                        .border_color(border_subtle())
                                        .hover(|s| s.border_color(accent_blue()))
                                        .flex()
                                        .items_center()
                                        .justify_center()
                                        .text_size(px(9.0))
                                        .font_family(mono_font())
                                        .text_color(accent_blue())
                                        .cursor_pointer()
                                        .child("EXPORT JSON")
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            cx.stop_propagation();
                                            this.export_profile_json(idx, cx);
                                        })),
                                )
                                .child(
                                    div()
                                        .id(("profile-import", idx))
                                        .flex_1()
                                        .h(px(22.0))
                                        .rounded(px(2.0))
                                        .bg(bg_control())
                                        .border_1()
                                        .border_color(border_subtle())
                                        .hover(|s| s.border_color(accent_amber()))
                                        .flex()
                                        .items_center()
                                        .justify_center()
                                        .text_size(px(9.0))
                                        .font_family(mono_font())
                                        .text_color(text_secondary())
                                        .cursor_pointer()
                                        .child("IMPORT JSON")
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            cx.stop_propagation();
                                            this.import_profile_json(idx, cx);
                                        })),
                                ),
                        )
                })),
        )
        // Hardware mode & JSON path summary bar
        .child(
            div()
                .p(px(14.0))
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
                        .flex_col()
                        .gap(px(4.0))
                        .child(micro_header("ONBOARD MEMORY & BACKUP PATH"))
                        .child(
                            div()
                                .text_xs()
                                .font_family(mono_font())
                                .text_color(text_secondary())
                                .child(format!(
                                    "Mode: {}  |  JSON dir: {}",
                                    match app.config.gamepad_mode {
                                        0 => "Switch",
                                        1 => "Android",
                                        _ => "Windows / XInput",
                                    },
                                    profiles_dir().display()
                                )),
                        ),
                )
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .gap(px(8.0))
                        .child(
                            div()
                                .id("edit-mapping-jump")
                                .h(px(26.0))
                                .px(px(10.0))
                                .rounded(px(2.0))
                                .bg(accent_blue_dim())
                                .border_1()
                                .border_color(accent_blue())
                                .cursor_pointer()
                                .flex()
                                .items_center()
                                .text_size(px(11.0))
                                .font_family(mono_font())
                                .text_color(accent_blue())
                                .child("OPEN MAPPING")
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.active_tab = AppTab::Mapping;
                                    cx.notify();
                                })),
                        )
                        .child(
                            div()
                                .id("save-profiles-btn")
                                .h(px(26.0))
                                .px(px(10.0))
                                .rounded(px(2.0))
                                .bg(if app.dirty { accent_amber() } else { bg_control() })
                                .border_1()
                                .border_color(if app.dirty {
                                    accent_amber()
                                } else {
                                    border_subtle()
                                })
                                .cursor_pointer()
                                .flex()
                                .items_center()
                                .text_size(px(11.0))
                                .font_family(mono_font())
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(if app.dirty { bg_main() } else { text_secondary() })
                                .child("SYNC ALL SLOTS")
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.sync_to_controller(cx);
                                })),
                        ),
                ),
        )
}
