use crate::app::{profiles_dir, UltimateApp};
use crate::model::*;
use crate::presets::{library_dir, BUILTIN_PRESETS};
use crate::protocol::ProfileSlot;
use crate::views::{hud_divider, hud_panel, hud_panel_styled, micro_header, slot_glow_hex};
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::*;

pub fn render(app: &UltimateApp, cx: &mut Context<UltimateApp>) -> impl IntoElement {
    let cur = app.config.cur_slot as usize;
    let glow_hex = slot_glow_hex(app.current_slot());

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

                    let card_glow = slot_glow_hex(slot);
                    if is_active {
                        hud_panel_styled(accent_blue(), card_glow, 200)
                    } else {
                        hud_panel(card_glow)
                    }
                    .id(("profile-card", idx))
                    .flex_1()
                    .p(px(14.0))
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
                            .border_color(hud_divider(card_glow))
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
                                .border_color(hud_divider(card_glow))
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
                                            this.push_undo_snapshot();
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
                                        .id(("profile-save-lib", idx))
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
                                        .child("SAVE TO LIB")
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            cx.stop_propagation();
                                            this.save_slot_to_library(idx, cx);
                                        })),
                                )
                                .child(
                                    div()
                                        .id(("profile-export", idx))
                                        .h(px(22.0))
                                        .px(px(6.0))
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
                                        .text_color(text_secondary())
                                        .cursor_pointer()
                                        .child("EXP")
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            cx.stop_propagation();
                                            this.export_profile_json(idx, cx);
                                        })),
                                )
                                .child(
                                    div()
                                        .id(("profile-import", idx))
                                        .h(px(22.0))
                                        .px(px(6.0))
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
                                        .child("IMP")
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            cx.stop_propagation();
                                            this.import_profile_json(idx, cx);
                                        })),
                                ),
                        )
                })),
        )
        // Quick Genre Presets + Local Unlimited Profile Library
        .child(
            div()
                .flex()
                .flex_row()
                .gap(px(12.0))
                .w_full()
                // Built-in Presets panel
                .child(
                    hud_panel(glow_hex)
                        .flex_1()
                        .p(px(12.0))
                        .flex()
                        .flex_col()
                        .gap(px(8.0))
                        .child(
                            div()
                                .flex()
                                .flex_row()
                                .justify_between()
                                .items_center()
                                .pb(px(6.0))
                                .border_b_1()
                                .border_color(hud_divider(glow_hex))
                                .child(micro_header("BUILT-IN PRESETS"))
                                .child(
                                    div()
                                        .text_size(px(10.0))
                                        .font_family(mono_font())
                                        .text_color(accent_blue())
                                        .child(format!("TARGET: S{}", cur + 1)),
                                ),
                        )
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .gap(px(6.0))
                                .children(BUILTIN_PRESETS.iter().enumerate().map(|(i, p)| {
                                    let pid = p.id;
                                    div()
                                        .id(("preset-apply", i))
                                        .px(px(10.0))
                                        .py(px(6.0))
                                        .rounded(px(3.0))
                                        .bg(bg_control())
                                        .border_1()
                                        .border_color(border_subtle())
                                        .hover(|s| s.border_color(accent_blue()))
                                        .cursor_pointer()
                                        .flex()
                                        .flex_row()
                                        .justify_between()
                                        .items_center()
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            let dst = this.config.cur_slot as usize;
                                            this.apply_builtin_preset(pid, dst, cx);
                                        }))
                                        .child(
                                            div()
                                                .flex()
                                                .flex_col()
                                                .gap(px(1.0))
                                                .child(
                                                    div()
                                                        .text_xs()
                                                        .font_weight(FontWeight::SEMIBOLD)
                                                        .text_color(text_primary())
                                                        .child(p.label),
                                                )
                                                .child(
                                                    div()
                                                        .text_size(px(10.0))
                                                        .text_color(text_muted())
                                                        .child(p.summary),
                                                ),
                                        )
                                        .child(
                                            div()
                                                .text_size(px(10.0))
                                                .font_family(mono_font())
                                                .text_color(accent_blue())
                                                .child("LOAD"),
                                        )
                                })),
                        ),
                )
                // Unlimited Local Profile Library panel
                .child(
                    hud_panel(glow_hex)
                        .flex_1()
                        .p(px(12.0))
                        .flex()
                        .flex_col()
                        .gap(px(8.0))
                        .child(
                            div()
                                .flex()
                                .flex_row()
                                .justify_between()
                                .items_center()
                                .pb(px(6.0))
                                .border_b_1()
                                .border_color(hud_divider(glow_hex))
                                .child(micro_header("LOCAL PROFILE LIBRARY"))
                                .child(
                                    div()
                                        .text_size(px(10.0))
                                        .font_family(mono_font())
                                        .text_color(text_muted())
                                        .child(format!("{} SAVED", app.library_entries.len())),
                                ),
                        )
                        .when(app.library_entries.is_empty(), |el| {
                            el.child(
                                div()
                                    .py(px(16.0))
                                    .text_xs()
                                    .font_family(mono_font())
                                    .text_color(text_muted())
                                    .child(format!(
                                        "No saved library profiles yet. Click SAVE TO LIB on any slot (stored in {}).",
                                        library_dir().display()
                                    )),
                            )
                        })
                        .when(!app.library_entries.is_empty(), |el| {
                            el.child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .gap(px(5.0))
                                    .children(app.library_entries.iter().take(6).enumerate().map(
                                        |(i, entry)| {
                                            let path_load = entry.path.clone();
                                            let path_del = entry.path.clone();
                                            div()
                                                .px(px(8.0))
                                                .py(px(5.0))
                                                .rounded(px(3.0))
                                                .bg(bg_control())
                                                .border_1()
                                                .border_color(border_subtle())
                                                .flex()
                                                .flex_row()
                                                .justify_between()
                                                .items_center()
                                                .child(
                                                    div()
                                                        .text_xs()
                                                        .font_family(mono_font())
                                                        .text_color(text_primary())
                                                        .child(entry.name.clone()),
                                                )
                                                .child(
                                                    div()
                                                        .flex()
                                                        .flex_row()
                                                        .gap(px(4.0))
                                                        .child(
                                                            div()
                                                                .id(("lib-load", i))
                                                                .px(px(7.0))
                                                                .py(px(2.0))
                                                                .rounded(px(2.0))
                                                                .bg(accent_blue_dim())
                                                                .border_1()
                                                                .border_color(accent_blue())
                                                                .cursor_pointer()
                                                                .text_size(px(9.0))
                                                                .font_family(mono_font())
                                                                .text_color(accent_blue())
                                                                .child(format!("→S{}", cur + 1))
                                                                .on_click(cx.listener(
                                                                    move |this, _, _, cx| {
                                                                        let dst = this.config.cur_slot
                                                                            as usize;
                                                                        this.load_library_into_slot(
                                                                            &path_load, dst, cx,
                                                                        );
                                                                    },
                                                                )),
                                                        )
                                                        .child(
                                                            div()
                                                                .id(("lib-del", i))
                                                                .px(px(6.0))
                                                                .py(px(2.0))
                                                                .rounded(px(2.0))
                                                                .bg(bg_card())
                                                                .border_1()
                                                                .border_color(border_subtle())
                                                                .hover(|s| {
                                                                    s.border_color(accent_red())
                                                                })
                                                                .cursor_pointer()
                                                                .text_size(px(9.0))
                                                                .font_family(mono_font())
                                                                .text_color(text_muted())
                                                                .child("×")
                                                                .on_click(cx.listener(
                                                                    move |this, _, _, cx| {
                                                                        this.delete_library_entry(
                                                                            &path_del, cx,
                                                                        );
                                                                    },
                                                                )),
                                                        ),
                                                )
                                        },
                                    )),
                            )
                        }),
                ),
        )
        // Auto-Profile Game Watcher (rules.json + systemd --user + Battery-Reactive RGB)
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
                        .pb(px(6.0))
                        .border_b_1()
                        .border_color(hud_divider(glow_hex))
                        .child(micro_header("AUTO-PROFILE GAME WATCHER (RULES.JSON)"))
                        .child(
                            div()
                                .flex()
                                .flex_row()
                                .items_center()
                                .gap(px(6.0))
                                .child(
                                    div()
                                        .id("watch-bat-rgb-toggle")
                                        .h(px(22.0))
                                        .px(px(8.0))
                                        .rounded(px(2.0))
                                        .bg(if app.watch_config.battery_reactive_rgb {
                                            accent_amber_dim()
                                        } else {
                                            bg_control()
                                        })
                                        .border_1()
                                        .border_color(if app.watch_config.battery_reactive_rgb {
                                            accent_amber()
                                        } else {
                                            border_subtle()
                                        })
                                        .cursor_pointer()
                                        .hover(|s| s.border_color(accent_amber()))
                                        .flex()
                                        .items_center()
                                        .text_size(px(9.0))
                                        .font_family(mono_font())
                                        .text_color(if app.watch_config.battery_reactive_rgb {
                                            accent_amber()
                                        } else {
                                            text_muted()
                                        })
                                        .child(if app.watch_config.battery_reactive_rgb {
                                            format!(
                                                "BAT RGB <= {}%: ON",
                                                app.watch_config.low_battery_threshold
                                            )
                                        } else {
                                            "BAT RGB: OFF".to_string()
                                        })
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            this.toggle_battery_reactive_rgb(cx);
                                        })),
                                )
                                .child(
                                    div()
                                        .id("watch-scan-procs")
                                        .h(px(22.0))
                                        .px(px(8.0))
                                        .rounded(px(2.0))
                                        .bg(bg_control())
                                        .border_1()
                                        .border_color(border_subtle())
                                        .cursor_pointer()
                                        .hover(|s| s.border_color(accent_blue()))
                                        .flex()
                                        .items_center()
                                        .text_size(px(9.0))
                                        .font_family(mono_font())
                                        .text_color(text_secondary())
                                        .child("SCAN APPS")
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            this.refresh_running_processes(cx);
                                        })),
                                )
                                .child(
                                    div()
                                        .id("watch-systemd-toggle")
                                        .h(px(22.0))
                                        .px(px(8.0))
                                        .rounded(px(2.0))
                                        .bg(if app.watch_service_active {
                                            accent_blue_dim()
                                        } else {
                                            bg_control()
                                        })
                                        .border_1()
                                        .border_color(if app.watch_service_active {
                                            accent_blue()
                                        } else {
                                            border_keycap()
                                        })
                                        .cursor_pointer()
                                        .hover(|s| s.border_color(accent_blue()))
                                        .flex()
                                        .items_center()
                                        .text_size(px(9.0))
                                        .font_family(mono_font())
                                        .font_weight(FontWeight::BOLD)
                                        .text_color(if app.watch_service_active {
                                            accent_blue()
                                        } else {
                                            text_primary()
                                        })
                                        .child(if app.watch_service_active {
                                            "DAEMON: ACTIVE"
                                        } else {
                                            "ENABLE DAEMON"
                                        })
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            this.toggle_watch_service(cx);
                                        })),
                                ),
                        ),
                )
                // Add new rule input row
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap(px(6.0))
                        .child(
                            div()
                                .id("watch-rule-input")
                                .flex_1()
                                .h(px(26.0))
                                .px(px(8.0))
                                .rounded(px(2.0))
                                .bg(bg_main())
                                .border_1()
                                .border_color(if app.editing_watch_rule {
                                    accent_amber()
                                } else {
                                    border_subtle()
                                })
                                .cursor_pointer()
                                .flex()
                                .items_center()
                                .text_xs()
                                .font_family(mono_font())
                                .text_color(if app.editing_watch_rule {
                                    accent_amber()
                                } else {
                                    text_muted()
                                })
                                .child(if app.editing_watch_rule {
                                    format!("{}_", app.watch_rule_buf)
                                } else {
                                    "Click to type process name (e.g. eldenring, cyberpunk) + Enter..."
                                        .to_string()
                                })
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.editing_profile_idx = None;
                                    this.editing_macro_idx = None;
                                    this.editing_rgb_hex = false;
                                    this.editing_watch_rule = true;
                                    cx.notify();
                                })),
                        )
                        .child(
                            div()
                                .id("watch-rule-add-btn")
                                .h(px(26.0))
                                .px(px(10.0))
                                .rounded(px(2.0))
                                .bg(accent_blue_dim())
                                .border_1()
                                .border_color(accent_blue())
                                .cursor_pointer()
                                .flex()
                                .items_center()
                                .text_size(px(10.0))
                                .font_family(mono_font())
                                .font_weight(FontWeight::BOLD)
                                .text_color(accent_blue())
                                .child("+ ADD RULE")
                                .on_click(cx.listener(|this, _, _, cx| {
                                    let p = std::mem::take(&mut this.watch_rule_buf);
                                    this.editing_watch_rule = false;
                                    this.add_watch_rule(p, cx);
                                })),
                        ),
                )
                // Quick-pick from scanned running processes
                .when(!app.running_processes.is_empty(), |el| {
                    el.child(
                        div()
                            .flex()
                            .flex_row()
                            .flex_wrap()
                            .gap(px(4.0))
                            .children(app.running_processes.iter().take(12).enumerate().map(
                                |(i, proc_name)| {
                                    let p_clone = proc_name.clone();
                                    div()
                                        .id(("proc-pick", i))
                                        .px(px(6.0))
                                        .py(px(2.0))
                                        .rounded(px(2.0))
                                        .bg(bg_control())
                                        .border_1()
                                        .border_color(border_subtle())
                                        .cursor_pointer()
                                        .hover(|s| s.border_color(accent_blue()))
                                        .text_size(px(9.0))
                                        .font_family(mono_font())
                                        .text_color(text_secondary())
                                        .child(format!("+ {proc_name}"))
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            this.add_watch_rule(p_clone.clone(), cx);
                                        }))
                                },
                            )),
                    )
                })
                // Existing rules list
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(5.0))
                        .children(app.watch_config.rules.iter().enumerate().map(|(i, rule)| {
                            let rgb_lbl = rule
                                .rgb
                                .as_deref()
                                .unwrap_or("keep")
                                .to_ascii_uppercase();
                            let lib_lbl = rule
                                .library_profile
                                .as_deref()
                                .unwrap_or("SLOT ONLY")
                                .to_string();
                            div()
                                .px(px(8.0))
                                .py(px(5.0))
                                .rounded(px(3.0))
                                .bg(bg_control())
                                .border_1()
                                .border_color(border_subtle())
                                .flex()
                                .flex_row()
                                .justify_between()
                                .items_center()
                                .child(
                                    div()
                                        .text_xs()
                                        .font_family(mono_font())
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(text_primary())
                                        .child(rule.process.clone()),
                                )
                                .child(
                                    div()
                                        .flex()
                                        .flex_row()
                                        .items_center()
                                        .gap(px(5.0))
                                        .child(
                                            div()
                                                .id(("rule-slot", i))
                                                .px(px(7.0))
                                                .py(px(2.0))
                                                .rounded(px(2.0))
                                                .bg(accent_blue_dim())
                                                .border_1()
                                                .border_color(accent_blue())
                                                .cursor_pointer()
                                                .text_size(px(9.0))
                                                .font_family(mono_font())
                                                .font_weight(FontWeight::BOLD)
                                                .text_color(accent_blue())
                                                .child(format!("S{}", rule.slot))
                                                .on_click(cx.listener(move |this, _, _, cx| {
                                                    this.cycle_watch_rule_slot(i, cx);
                                                })),
                                        )
                                        .child(
                                            div()
                                                .id(("rule-rgb", i))
                                                .px(px(7.0))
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
                                                .child(format!("RGB:{rgb_lbl}"))
                                                .on_click(cx.listener(move |this, _, _, cx| {
                                                    this.cycle_watch_rule_rgb(i, cx);
                                                })),
                                        )
                                        .child(
                                            div()
                                                .id(("rule-lib", i))
                                                .px(px(7.0))
                                                .py(px(2.0))
                                                .rounded(px(2.0))
                                                .bg(bg_card())
                                                .border_1()
                                                .border_color(border_subtle())
                                                .cursor_pointer()
                                                .hover(|s| s.border_color(accent_amber()))
                                                .text_size(px(9.0))
                                                .font_family(mono_font())
                                                .text_color(if rule.library_profile.is_some() {
                                                    accent_amber()
                                                } else {
                                                    text_muted()
                                                })
                                                .child(format!("LIB:{lib_lbl}"))
                                                .on_click(cx.listener(move |this, _, _, cx| {
                                                    this.cycle_watch_rule_library(i, cx);
                                                })),
                                        )
                                        .child(
                                            div()
                                                .id(("rule-del", i))
                                                .px(px(6.0))
                                                .py(px(2.0))
                                                .rounded(px(2.0))
                                                .bg(bg_card())
                                                .border_1()
                                                .border_color(border_subtle())
                                                .hover(|s| s.border_color(accent_red()))
                                                .cursor_pointer()
                                                .text_size(px(9.0))
                                                .font_family(mono_font())
                                                .text_color(text_muted())
                                                .child("×")
                                                .on_click(cx.listener(move |this, _, _, cx| {
                                                    this.remove_watch_rule(i, cx);
                                                })),
                                        ),
                                )
                        })),
                ),
        )
        // Hardware mode & JSON path summary bar
        .child(
            hud_panel(glow_hex)
                .p(px(14.0))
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
                        .gap(px(6.0))
                        .child(
                            div()
                                .id("backup-all-btn")
                                .h(px(26.0))
                                .px(px(9.0))
                                .rounded(px(2.0))
                                .bg(bg_control())
                                .border_1()
                                .border_color(border_subtle())
                                .hover(|s| s.border_color(accent_blue()))
                                .cursor_pointer()
                                .flex()
                                .items_center()
                                .text_size(px(10.0))
                                .font_family(mono_font())
                                .text_color(text_primary())
                                .child("BACKUP ALL")
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.backup_all_slots(cx);
                                })),
                        )
                        .child(
                            div()
                                .id("restore-all-btn")
                                .h(px(26.0))
                                .px(px(9.0))
                                .rounded(px(2.0))
                                .bg(bg_control())
                                .border_1()
                                .border_color(border_subtle())
                                .hover(|s| s.border_color(accent_amber()))
                                .cursor_pointer()
                                .flex()
                                .items_center()
                                .text_size(px(10.0))
                                .font_family(mono_font())
                                .text_color(text_secondary())
                                .child("RESTORE ALL")
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.restore_all_slots(cx);
                                })),
                        )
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
                                .text_size(px(10.0))
                                .font_family(mono_font())
                                .text_color(accent_blue())
                                .child("MAPPING")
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
                                .text_size(px(10.0))
                                .font_family(mono_font())
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(if app.dirty { bg_main() } else { text_secondary() })
                                .child("SYNC ALL")
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.sync_to_controller(cx);
                                })),
                        ),
                ),
        )
}
